use std::os::unix::fs::{MetadataExt, PermissionsExt};
use std::path::Path;
use std::process::Command;

use anyhow::{Context, Result, bail, ensure};
use zerohub_core::provider::{Binary, Paths};

const LABEL: &str = "dev.zerohub.helper";
const PLIST: &str = "/Library/LaunchDaemons/dev.zerohub.helper.plist";
const BINARY: &str = "/Library/PrivilegedHelperTools/dev.zerohub.helper";
/// The NetBird build that comes with ZeroHub, copied next to the helper.
const BUNDLED: &str = "/Library/PrivilegedHelperTools/dev.zerohub.netbird";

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

/// The NetBird that comes with ZeroHub, and never an installed one: this runs as root, and
/// administrators can replace what is in /Applications without a password.
pub fn client_binary() -> Result<Binary> {
    let path = Path::new(BUNDLED);
    ensure!(path.is_file(), "NetBird is missing, install ZeroHub again");
    for part in [path, path.parent().unwrap_or(Path::new("/"))] {
        let meta = std::fs::metadata(part)?;
        ensure!(
            meta.uid() == 0 && meta.mode() & 0o022 == 0,
            "{} can be changed without administrator rights",
            part.display()
        );
    }
    Ok(Binary { path: path.to_owned(), bundled: true })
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

/// Copies a program to a place only root can change. Written under a new name and renamed:
/// macOS kills a program whose file changes in place.
fn install_program(from: &Path, to: &str) -> Result<()> {
    let new = format!("{to}.new");
    match std::fs::remove_file(&new) {
        Err(e) if e.kind() != std::io::ErrorKind::NotFound => return Err(e.into()),
        _ => {}
    }
    std::fs::copy(from, &new).with_context(|| format!("copy {}", from.display()))?;
    std::os::unix::fs::chown(&new, Some(0), Some(0))?;
    std::fs::set_permissions(&new, std::fs::Permissions::from_mode(0o755))?;
    std::fs::rename(&new, to)?;
    Ok(())
}

fn launchctl(args: &[&str]) -> Result<()> {
    let out = Command::new("/bin/launchctl").args(args).output()?;
    if !out.status.success() {
        bail!("launchctl {}: {}", args[0], String::from_utf8_lossy(&out.stderr).trim());
    }
    Ok(())
}

fn copy_client() -> Result<()> {
    std::fs::create_dir_all("/Library/PrivilegedHelperTools")?;
    install_program(&std::env::current_exe()?.with_file_name("netbird"), BUNDLED)?;
    client_binary().map(drop)
}

/// Puts the NetBird build in place without touching the rest.
pub fn install_client() -> Result<()> {
    ensure!(is_root(), "this needs administrator rights, run it with sudo");
    copy_client()?;
    // Without a helper there is nothing to restart yet.
    if Path::new(PLIST).exists() { restart() } else { Ok(()) }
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

pub fn install(owner: &str) -> Result<()> {
    let owner: u32 = owner.parse().context("--owner must be a user id")?;
    prepare()?;
    copy_client()?;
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
    for file in [PLIST, BINARY, BUNDLED, zerohub_core::ipc::HELPER_ADDR] {
        match std::fs::remove_file(file) {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => return Err(e).with_context(|| file.to_owned()),
            _ => {}
        }
    }
    println!("removed; networks are kept in {}", paths().state.display());
    Ok(())
}
