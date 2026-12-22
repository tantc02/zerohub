use std::os::unix::fs::{MetadataExt, OpenOptionsExt, PermissionsExt};
use std::path::{Path, PathBuf};
use std::process::Command;

use anyhow::{Context, Result, bail, ensure};
use zerohub_core::model::Choice;
use zerohub_core::provider::Paths;
use zerohub_core::provider::netbird::installed::{self, MIN_INSTALLED};

const LABEL: &str = "dev.zerohub.helper";
const PLIST: &str = "/Library/LaunchDaemons/dev.zerohub.helper.plist";
const BINARY: &str = "/Library/PrivilegedHelperTools/dev.zerohub.helper";
/// The NetBird build that comes with ZeroHub, copied next to the helper.
const MANAGED: &str = "/Library/PrivilegedHelperTools/dev.zerohub.netbird";
/// A copy of the NetBird the user installed.
const INSTALLED: &str = "/Library/PrivilegedHelperTools/dev.zerohub.netbird-installed";
const MAX_PROGRAM: u64 = 512 << 20;

pub fn paths() -> Paths {
    Paths { state: "/Library/Application Support/ZeroHub".into(), run: "/var/run/zerohub".into() }
}

pub fn prepare() -> Result<()> {
    ensure!(is_root(), "this needs administrator rights, run it with sudo");
    let paths = paths();
    for dir in [&paths.state, &paths.run] {
        std::fs::create_dir_all(dir)?;
        // The daemons' sockets are world-writable; this keeps everyone but the helper out.
        std::fs::set_permissions(dir, std::fs::Permissions::from_mode(0o700))?;
    }
    Ok(())
}

fn is_root() -> bool {
    // SAFETY: geteuid has no preconditions.
    unsafe { libc::geteuid() == 0 }
}

pub fn client_file(choice: Choice) -> Option<PathBuf> {
    match choice {
        Choice::Managed => Some(MANAGED.into()),
        Choice::Installed => Some(INSTALLED.into()),
        Choice::Off => None,
    }
}

/// Everything here runs as root, so only root may be able to change it.
fn trusted(path: &str) -> Result<PathBuf> {
    let path = Path::new(path);
    ensure!(path.is_file(), "NetBird is missing");
    for part in [path, path.parent().unwrap_or(Path::new("/"))] {
        let meta = std::fs::metadata(part)?;
        ensure!(
            meta.uid() == 0 && meta.mode() & 0o022 == 0,
            "{} can be changed without administrator rights",
            part.display()
        );
    }
    Ok(path.to_owned())
}

/// The program for `choice` if it is in place and safe to start.
pub fn ready_client(choice: Choice) -> Option<PathBuf> {
    trusted(client_file(choice)?.to_str()?).ok()
}

pub fn managed_client() -> Result<PathBuf> {
    trusted(MANAGED)
}

/// The user's own NetBird, but never the file itself: administrator accounts can replace what is
/// in /Applications without a password. A copy only root can change is checked and then used.
/// A copy without NetBird's signature gets there with [`install_client`] only.
pub fn installed_client() -> Result<PathBuf> {
    let mut problem = None;
    for place in installed::places().iter().map(Path::new).filter(|p| p.is_file()) {
        match follow(place) {
            Ok(()) => {
                problem = None;
                break;
            }
            Err(e) => problem = Some(e),
        }
    }
    // Without a new one the last copy goes on, also after the user removed theirs.
    trusted(INSTALLED).map_err(|missing| problem.unwrap_or(missing))
}

/// Takes over `place` if it changed since the last copy and NetBird signed it.
fn follow(place: &Path) -> Result<()> {
    let stamp = |p: &Path| p.metadata().and_then(|m| Ok((m.modified()?, m.len()))).ok();
    if stamp(place) == stamp(Path::new(INSTALLED)) {
        return Ok(());
    }
    take(place, INSTALLED, |copy| {
        ensure!(installed::is_official(copy), "{} is not signed by NetBird", place.display());
        Ok(())
    })
}

/// Copies the user's NetBird and puts it to use if `check` accepts the copy.
fn take(place: &Path, to: &str, check: impl FnOnce(&Path) -> Result<()>) -> Result<()> {
    let new = copy_program(place, to)?;
    let result = check(&new).and_then(|()| {
        let version = installed::version(&new).context("NetBird does not start")?;
        ensure!(installed::is_at_least(&version, MIN_INSTALLED), "NetBird {version} is too old, ZeroHub needs {MIN_INSTALLED}");
        Ok(std::fs::rename(&new, to)?)
    });
    if result.is_err() {
        let _ = std::fs::remove_file(&new);
    }
    result
}

pub fn remove_client(choice: Choice) -> Result<()> {
    client_file(choice).map_or(Ok(()), |file| remove(&file))
}

fn remove(file: &Path) -> Result<()> {
    match std::fs::remove_file(file) {
        Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e).with_context(|| format!("remove {}", file.display())),
        _ => Ok(()),
    }
}

pub fn hostname() -> String {
    let out = Command::new("/bin/hostname").arg("-s").output();
    let name = out.map(|o| String::from_utf8_lossy(&o.stdout).trim().to_owned()).unwrap_or_default();
    if name.is_empty() { "mac".into() } else { name }
}

pub async fn stop_signal() {
    use tokio::signal::unix::{SignalKind, signal};
    let mut term = signal(SignalKind::terminate()).expect("signal handler");
    tokio::select! {
        _ = term.recv() => {}
        _ = tokio::signal::ctrl_c() => {}
    }
}

pub fn dev_addr(dir: &Path) -> String {
    dir.join("helper.sock").display().to_string()
}

pub fn refuse_admin() -> Result<()> {
    ensure!(!is_root(), "do not run dev mode as root");
    Ok(())
}

/// Copies a program next to `to`, where only root can change it, and returns the new file. The
/// caller renames it: macOS kills a program whose file changes in place.
fn copy_program(from: &Path, to: &str) -> Result<PathBuf> {
    let new = PathBuf::from(format!("{to}.new"));
    remove(&new)?;
    // Not blocking, in case someone put a pipe there.
    let mut source = std::fs::File::options().read(true).custom_flags(libc::O_NONBLOCK).open(from)
        .with_context(|| format!("open {}", from.display()))?;
    let meta = source.metadata()?;
    ensure!(meta.is_file() && meta.len() <= MAX_PROGRAM, "{} is not a program", from.display());
    let mut copy = std::fs::File::options().write(true).create_new(true).mode(0o600).open(&new)?;
    std::io::copy(&mut std::io::Read::take(&mut source, MAX_PROGRAM), &mut copy).with_context(|| format!("copy {}", from.display()))?;
    std::os::unix::fs::fchown(&copy, Some(0), Some(0))?;
    copy.set_permissions(std::fs::Permissions::from_mode(0o755))?;
    // Tells later whether the original changed.
    copy.set_modified(meta.modified()?)?;
    Ok(new)
}

fn install_program(from: &Path, to: &str) -> Result<()> {
    std::fs::rename(copy_program(from, to)?, to)?;
    Ok(())
}

fn launchctl(args: &[&str]) -> Result<()> {
    let out = Command::new("/bin/launchctl").args(args).output()?;
    if !out.status.success() {
        bail!("launchctl {}: {}", args[0], String::from_utf8_lossy(&out.stderr).trim());
    }
    Ok(())
}

fn copy_client(choice: Choice) -> Result<()> {
    std::fs::create_dir_all("/Library/PrivilegedHelperTools")?;
    match choice {
        Choice::Managed => install_program(&std::env::current_exe()?.with_file_name("netbird"), MANAGED),
        Choice::Installed => {
            let (place, _) = installed::find().context("NetBird is not installed")?;
            // The administrator just agreed to run it, whoever signed it.
            take(&place, INSTALLED, |_| Ok(()))
        }
        Choice::Off => Ok(()),
    }
}

/// Puts a NetBird in place without touching the rest.
pub fn install_client(choice: Option<Choice>) -> Result<()> {
    ensure!(is_root(), "this needs administrator rights, run it with sudo");
    let choice = choice.context("which client?")?;
    let update = client_file(choice).is_some_and(|f| f.exists());
    copy_client(choice)?;
    // Networks that already run on it move to the new version.
    if update && Path::new(PLIST).exists() { restart() } else { Ok(()) }
}

pub fn restart() -> Result<()> {
    ensure!(is_root(), "this needs administrator rights, run it with sudo");
    if launchctl(&["kickstart", "-k", &format!("system/{LABEL}")]).is_ok() {
        return Ok(());
    }
    // Not loaded, for example after someone booted it out.
    launchctl(&["enable", &format!("system/{LABEL}")])?;
    launchctl(&["bootstrap", "system", PLIST])
}

pub fn install(owner: &str, client: Option<Choice>) -> Result<()> {
    let owner: u32 = owner.parse().context("--owner must be a user id")?;
    prepare()?;
    if let Some(choice) = client {
        copy_client(choice)?;
    }
    std::fs::create_dir_all("/Library/PrivilegedHelperTools")?;
    let exe = std::env::current_exe()?;
    let _ = launchctl(&["bootout", &format!("system/{LABEL}")]);
    install_program(&exe, BINARY)?;
    let plist = format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0"><dict>
<key>Label</key><string>{LABEL}</string>
<key>ProgramArguments</key><array>
<string>{BINARY}</string><string>run</string><string>--owner</string><string>{owner}</string>
</array>
<key>RunAtLoad</key><true/>
<key>KeepAlive</key><true/>
<key>ExitTimeOut</key><integer>30</integer>
<key>StandardErrorPath</key><string>/Library/Logs/ZeroHub.log</string>
<key>StandardOutPath</key><string>/Library/Logs/ZeroHub.log</string>
</dict></plist>
"#
    );
    std::fs::write(PLIST, plist)?;
    std::fs::set_permissions(PLIST, std::fs::Permissions::from_mode(0o644))?;
    // The old service may still be stopping its clients.
    let mut tries = 0;
    while let Err(e) = launchctl(&["bootstrap", "system", PLIST]) {
        tries += 1;
        ensure!(tries < 40, e);
        std::thread::sleep(std::time::Duration::from_millis(500));
    }
    println!("ZeroHub helper is running");
    Ok(())
}

pub fn uninstall() -> Result<()> {
    ensure!(is_root(), "this needs administrator rights, run it with sudo");
    let _ = launchctl(&["bootout", &format!("system/{LABEL}")]);
    for file in [PLIST, BINARY, MANAGED, INSTALLED, zerohub_core::ipc::HELPER_ADDR] {
        remove(Path::new(file))?;
    }
    println!("removed; networks are kept in {}", paths().state.display());
    Ok(())
}
