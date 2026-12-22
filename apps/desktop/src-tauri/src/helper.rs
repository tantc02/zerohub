//! Talks to the privileged helper, and installs it.

use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::{Duration, SystemTime};

use anyhow::{Context, Result, bail, ensure};
use zerohub_core::ipc;
use zerohub_core::model::{Fault, Overview, Request, Response};
use zerohub_core::provider::netbird;

/// Removing a network waits for its server, and logins wait for a browser code.
const TIMEOUT: Duration = Duration::from_secs(90);
/// An overview is answered from memory.
const LOOK_TIMEOUT: Duration = Duration::from_secs(10);

fn addr() -> String {
    // Lets a debug build use `zerohub-helper dev`. Not in releases: the environment must not
    // decide who gets a setup key.
    #[cfg(debug_assertions)]
    if let Ok(addr) = std::env::var("ZEROHUB_HELPER_ADDR") {
        return addr;
    }
    ipc::HELPER_ADDR.into()
}

pub async fn call(request: Request) -> Result<Response> {
    let answer = tokio::time::timeout(TIMEOUT, ipc::call(&addr(), &request)).await;
    match answer.context("The helper did not answer")?? {
        Response::Error { problem, message } => bail!(Fault { problem, message }),
        response => Ok(response),
    }
}

pub enum Seen {
    Ready(Box<Overview>),
    /// Not running, or not installed.
    Silent,
    /// Another version than this app, and possibly another protocol.
    Outdated,
}

pub async fn look() -> Seen {
    let Ok(answer) = tokio::time::timeout(LOOK_TIMEOUT, ipc::call(&addr(), &Request::Overview)).await else {
        return Seen::Silent;
    };
    match answer {
        Ok(Response::Overview { overview }) if overview.helper_version == env!("CARGO_PKG_VERSION") => {
            Seen::Ready(overview)
        }
        Ok(_) => Seen::Outdated,
        Err(e) if e.is::<serde_json::Error>() => Seen::Outdated,
        Err(_) => Seen::Silent,
    }
}

/// Where the helper lives once it is installed.
#[cfg(target_os = "macos")]
const HELPER: &str = "/Library/PrivilegedHelperTools/dev.zerohub.helper";
#[cfg(target_os = "macos")]
const CLIENT: &str = "/Library/PrivilegedHelperTools/dev.zerohub.netbird";

/// A development helper needs no installation.
fn is_dev() -> bool {
    addr() != ipc::HELPER_ADDR
}

/// Whether the service is registered, running or not.
#[cfg(target_os = "macos")]
pub fn is_installed() -> bool {
    is_dev() || [HELPER, "/Library/LaunchDaemons/dev.zerohub.helper.plist"].iter().all(|f| Path::new(f).is_file())
}

#[cfg(windows)]
pub fn is_installed() -> bool {
    use windows_sys::Win32::System::Services::{
        CloseServiceHandle, OpenSCManagerW, OpenServiceW, SC_MANAGER_CONNECT, SERVICE_QUERY_STATUS,
    };
    let name: Vec<u16> = "ZeroHubHelper".encode_utf16().chain([0]).collect();
    // SAFETY: `name` is null-terminated and outlives the calls, each handle is closed once.
    is_dev() || unsafe {
        let manager = OpenSCManagerW(std::ptr::null(), std::ptr::null(), SC_MANAGER_CONNECT);
        if manager.is_null() {
            return false;
        }
        let service = OpenServiceW(manager, name.as_ptr(), SERVICE_QUERY_STATUS);
        let found = !service.is_null();
        if found {
            CloseServiceHandle(service);
        }
        CloseServiceHandle(manager);
        found
    }
}

/// The NetBird build the helper runs.
fn client() -> Result<PathBuf> {
    #[cfg(target_os = "macos")]
    return Ok(CLIENT.into());
    #[cfg(windows)]
    return sibling("netbird");
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ClientStatus {
    #[default]
    Ready,
    Missing,
    Outdated,
}

/// Looks at the client again only when its file changed, because that starts it.
pub fn client_status() -> ClientStatus {
    static SEEN: Mutex<Option<(SystemTime, ClientStatus)>> = Mutex::new(None);
    if is_dev() {
        return ClientStatus::Ready;
    }
    let found = client().ok().and_then(|path| Some((path.metadata().ok()?.modified().ok()?, path)));
    let Some((changed, path)) = found else { return ClientStatus::Missing };
    let mut seen = SEEN.lock().unwrap_or_else(|p| p.into_inner());
    if let Some((at, status)) = *seen
        && at == changed
    {
        return status;
    }
    let mut command = std::process::Command::new(path);
    #[cfg(windows)]
    std::os::windows::process::CommandExt::creation_flags(&mut command, 0x0800_0000); // CREATE_NO_WINDOW
    let supported = command.arg("version").output().is_ok_and(|o| netbird::is_supported(&String::from_utf8_lossy(&o.stdout)));
    let status = if supported { ClientStatus::Ready } else { ClientStatus::Outdated };
    *seen = Some((changed, status));
    status
}

/// A program that comes with the app.
fn sibling(name: &str) -> Result<PathBuf> {
    let path = std::env::current_exe()?.with_file_name(format!("{name}{}", std::env::consts::EXE_SUFFIX));
    ensure!(path.is_file(), "{} is missing, install ZeroHub again", path.display());
    Ok(path)
}

/// The administrator prompt was dismissed.
#[derive(Debug)]
pub struct Denied;

impl std::fmt::Display for Denied {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("permission was not given")
    }
}

impl std::error::Error for Denied {}

/// Asks for an administrator and installs the helper for the current user, together with the
/// NetBird build, so that one prompt is enough. Blocks, as do the next two.
pub fn install() -> Result<()> {
    // `current_owner` returns a user id or a SID, which need no quoting.
    run_as_admin(&sibling("zerohub-helper")?, &["install", "--owner", &ipc::current_owner()?])
}

pub fn install_client() -> Result<()> {
    run_as_admin(&sibling("zerohub-helper")?, &["install-client"])
}

/// Uses the installed copy, which only administrators can change.
pub fn restart() -> Result<()> {
    #[cfg(target_os = "macos")]
    let program = PathBuf::from(HELPER);
    #[cfg(windows)]
    let program = sibling("zerohub-helper")?;
    run_as_admin(&program, &["restart"])
}

#[cfg(target_os = "macos")]
fn run_as_admin(program: &Path, args: &[&str]) -> Result<()> {
    // Everything travels as an argument, so nothing in it can become part of the script.
    let out = std::process::Command::new("/usr/bin/osascript")
        .args(["-e", "on run argv", "-e", "set command to \"\"", "-e", "repeat with part in argv"])
        .args(["-e", "set command to command & quoted form of (contents of part) & \" \"", "-e", "end repeat"])
        .args(["-e", "do shell script command with administrator privileges", "-e", "end run"])
        .arg(program)
        .args(args)
        .output()?;
    let error = String::from_utf8_lossy(&out.stderr);
    // userCanceledErr, in every language.
    ensure!(!error.contains("(-128)"), Denied);
    ensure!(out.status.success(), "{}", error.trim());
    Ok(())
}

#[cfg(windows)]
fn run_as_admin(program: &Path, args: &[&str]) -> Result<()> {
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::Win32::Foundation::{CloseHandle, ERROR_CANCELLED};
    use windows_sys::Win32::System::Threading::{GetExitCodeProcess, WaitForSingleObject};
    use windows_sys::Win32::UI::Shell::{SEE_MASK_NOCLOSEPROCESS, SHELLEXECUTEINFOW, ShellExecuteExW};
    use windows_sys::Win32::UI::WindowsAndMessaging::SW_HIDE;

    let wide = |s: &std::ffi::OsStr| s.encode_wide().chain([0]).collect::<Vec<u16>>();
    let (verb, file) = (wide("runas".as_ref()), wide(program.as_os_str()));
    let args = wide(args.join(" ").as_ref());
    // SAFETY: the strings outlive the call, and the process handle is closed once.
    let code = unsafe {
        let mut info: SHELLEXECUTEINFOW = std::mem::zeroed();
        info.cbSize = size_of::<SHELLEXECUTEINFOW>() as u32;
        info.fMask = SEE_MASK_NOCLOSEPROCESS;
        info.lpVerb = verb.as_ptr();
        info.lpFile = file.as_ptr();
        info.lpParameters = args.as_ptr();
        info.nShow = SW_HIDE;
        if ShellExecuteExW(&mut info) == 0 {
            let error = std::io::Error::last_os_error();
            ensure!(error.raw_os_error() != Some(ERROR_CANCELLED as i32), Denied);
            return Err(error.into());
        }
        let mut code = 1;
        WaitForSingleObject(info.hProcess, 60_000);
        GetExitCodeProcess(info.hProcess, &mut code);
        CloseHandle(info.hProcess);
        code
    };
    ensure!(code == 0, "the helper ended with code {code}");
    Ok(())
}
