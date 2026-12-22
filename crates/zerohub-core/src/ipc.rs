//! The connection to the helper: one JSON object per line in each direction.

use std::path::Path;

use anyhow::{Context, Result, bail};
use tokio::io::{AsyncBufReadExt, AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt, BufReader};

use crate::model::{Request, Response};

pub const MAX_REQUEST: u64 = 64 << 10;

#[cfg(unix)]
pub const HELPER_ADDR: &str = "/var/run/zerohub.sock";
#[cfg(windows)]
pub const HELPER_ADDR: &str = r"\\.\pipe\ProtectedPrefix\Administrators\zerohub-helper";

#[cfg(windows)]
pub(crate) async fn open_pipe(path: &str) -> std::io::Result<tokio::net::windows::named_pipe::NamedPipeClient> {
    const ERROR_PIPE_BUSY: i32 = 231;
    let mut tries = 0;
    loop {
        match tokio::net::windows::named_pipe::ClientOptions::new().open(path) {
            Err(e) if e.raw_os_error() == Some(ERROR_PIPE_BUSY) && tries < 50 => {
                tries += 1;
                tokio::time::sleep(std::time::Duration::from_millis(50)).await;
            }
            other => return other,
        }
    }
}

/// Sends one request to the helper at `addr`.
pub async fn call(addr: &str, request: &Request) -> Result<Response> {
    #[cfg(unix)]
    let stream = tokio::net::UnixStream::connect(addr).await;
    #[cfg(windows)]
    let stream = open_pipe(addr).await;
    exchange(stream.context("the ZeroHub helper is not running")?, request).await
}

async fn exchange(stream: impl AsyncRead + AsyncWrite + Unpin, request: &Request) -> Result<Response> {
    let mut stream = BufReader::new(stream);
    write_line(stream.get_mut(), request).await?;
    let mut line = String::new();
    if stream.read_line(&mut line).await? == 0 {
        bail!("the helper closed the connection; is this user allowed to control it?");
    }
    Ok(serde_json::from_str(&line)?)
}

pub async fn read_request(stream: &mut (impl AsyncRead + Unpin)) -> Result<Request> {
    let mut line = String::new();
    BufReader::new(stream.take(MAX_REQUEST)).read_line(&mut line).await?;
    serde_json::from_str(&line).context("invalid request")
}

pub async fn write_line(stream: &mut (impl AsyncWrite + Unpin), value: &impl serde::Serialize) -> Result<()> {
    let mut data = serde_json::to_vec(value)?;
    data.push(b'\n');
    stream.write_all(&data).await?;
    stream.flush().await?;
    Ok(())
}

/// Replaces a file atomically, readable by its owner only.
pub fn write_private(path: &Path, data: &[u8]) -> Result<()> {
    use std::io::Write;
    let tmp = path.with_extension("tmp");
    let mut opts = std::fs::OpenOptions::new();
    opts.write(true).create(true).truncate(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut opts, 0o600);
    let mut file = opts.open(&tmp).with_context(|| format!("write {}", tmp.display()))?;
    file.write_all(data)?;
    file.sync_all()?;
    std::fs::rename(&tmp, path).with_context(|| format!("write {}", path.display()))
}

/// The id of the current user as the helper expects it: a uid, or a SID on Windows.
#[cfg(unix)]
pub fn current_owner() -> Result<String> {
    // SAFETY: getuid has no preconditions.
    Ok(unsafe { libc::getuid() }.to_string())
}

#[cfg(windows)]
pub fn current_owner() -> Result<String> {
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    let out = std::process::Command::new(r"C:\Windows\System32\whoami.exe")
        .args(["/user", "/fo", "csv", "/nh"])
        .creation_flags(CREATE_NO_WINDOW)
        .output()?;
    let text = String::from_utf8_lossy(&out.stdout).into_owned();
    let sid = text.trim().rsplit(',').next().unwrap_or_default().trim_matches('"').to_owned();
    validate_sid(&sid)?;
    Ok(sid)
}

/// The SID becomes part of an access rule and of a command line, so it must be nothing else.
#[cfg(windows)]
pub fn validate_sid(sid: &str) -> Result<()> {
    let digits = sid.strip_prefix("S-1-").context("the owner must be a user SID")?;
    anyhow::ensure!(digits.bytes().all(|b| b.is_ascii_digit() || b == b'-'), "the owner must be a user SID");
    Ok(())
}
