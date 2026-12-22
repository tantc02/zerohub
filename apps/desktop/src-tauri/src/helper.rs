//! Talks to the privileged helper, and installs it.

use std::path::PathBuf;
use std::time::Duration;

use anyhow::{Context, Result, bail, ensure};
use zerohub_core::ipc;
use zerohub_core::model::{Overview, Request, Response};

/// Removing a network waits for its server, and logins wait for a browser code.
const TIMEOUT: Duration = Duration::from_secs(90);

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
        Response::Error { message } => bail!(message),
        response => Ok(response),
    }
}

pub enum Seen {
    Ready(Box<Overview>),
    Missing,
    /// Another version than this app, and possibly another protocol.
    Outdated,
}

pub async fn look() -> Seen {
    match ipc::call(&addr(), &Request::Overview).await {
        Ok(Response::Overview { overview }) if overview.helper_version == env!("CARGO_PKG_VERSION") => {
            Seen::Ready(overview)
        }
        Ok(_) => Seen::Outdated,
        Err(e) if e.is::<serde_json::Error>() => Seen::Outdated,
        Err(_) => Seen::Missing,
    }
}

/// Whether a helper ran here before: its directory outlives the program.
pub fn was_installed() -> bool {
    let dir = if cfg!(windows) { r"C:\ProgramData\ZeroHub" } else { "/Library/Application Support/ZeroHub" };
    std::path::Path::new(dir).is_dir()
}

fn program() -> Result<PathBuf> {
    let path = std::env::current_exe()?.with_file_name(if cfg!(windows) { "zerohub-helper.exe" } else { "zerohub-helper" });
    ensure!(path.is_file(), "{} is missing, install ZeroHub again", path.display());
    Ok(path)
}

/// Asks for an administrator and installs the helper for the current user. Blocks.
pub fn install() -> Result<()> {
    run_as_admin(&program()?, &ipc::current_owner()?)
}

#[cfg(target_os = "macos")]
fn run_as_admin(program: &std::path::Path, owner: &str) -> Result<()> {
    // The path travels as an argument, so nothing in it can become part of the script.
    let out = std::process::Command::new("/usr/bin/osascript")
        .args(["-e", "on run argv"])
        .args(["-e", "do shell script quoted form of item 1 of argv & \" install --owner \" & quoted form of item 2 of argv with administrator privileges"])
        .args(["-e", "end run"])
        .arg(program)
        .arg(owner)
        .output()?;
    ensure!(out.status.success(), "The helper was not installed: {}", String::from_utf8_lossy(&out.stderr).trim());
    Ok(())
}

#[cfg(windows)]
fn run_as_admin(program: &std::path::Path, owner: &str) -> Result<()> {
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::Win32::Foundation::CloseHandle;
    use windows_sys::Win32::System::Threading::{GetExitCodeProcess, WaitForSingleObject};
    use windows_sys::Win32::UI::Shell::{SEE_MASK_NOCLOSEPROCESS, SHELLEXECUTEINFOW, ShellExecuteExW};
    use windows_sys::Win32::UI::WindowsAndMessaging::SW_HIDE;

    // `current_owner` only returns a SID, which needs no quoting.
    let wide = |s: &std::ffi::OsStr| s.encode_wide().chain([0]).collect::<Vec<u16>>();
    let (verb, file) = (wide("runas".as_ref()), wide(program.as_os_str()));
    let args = wide(format!("install --owner {owner}").as_ref());
    // SAFETY: the strings outlive the call, and the process handle is closed once.
    let code = unsafe {
        let mut info: SHELLEXECUTEINFOW = std::mem::zeroed();
        info.cbSize = size_of::<SHELLEXECUTEINFOW>() as u32;
        info.fMask = SEE_MASK_NOCLOSEPROCESS;
        info.lpVerb = verb.as_ptr();
        info.lpFile = file.as_ptr();
        info.lpParameters = args.as_ptr();
        info.nShow = SW_HIDE;
        ensure!(ShellExecuteExW(&mut info) != 0, "The helper was not installed: {}", std::io::Error::last_os_error());
        let mut code = 1;
        WaitForSingleObject(info.hProcess, 60_000);
        GetExitCodeProcess(info.hProcess, &mut code);
        CloseHandle(info.hProcess);
        code
    };
    ensure!(code == 0, "The helper was not installed (code {code})");
    Ok(())
}
