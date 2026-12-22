//! Accepts requests from the user who installed ZeroHub, and from administrators.

use std::sync::Arc;
use std::time::Duration;

use anyhow::Result;
use tokio::io::{AsyncRead, AsyncWrite};
use zerohub_core::ipc::{read_request, write_line};
use zerohub_core::model::{Fault, Response};

use crate::manager::Manager;

async fn serve(mut stream: impl AsyncRead + AsyncWrite + Unpin, manager: Arc<Manager>) -> Result<()> {
    let response = match tokio::time::timeout(Duration::from_secs(10), read_request(&mut stream)).await? {
        Ok(request) => manager.handle(request).await,
        Err(e) => Response::Error { problem: Fault::problem_of(&e), message: format!("{e:#}") },
    };
    write_line(&mut stream, &response).await
}

#[cfg(unix)]
pub async fn listen(addr: &str, owner: &str, manager: Arc<Manager>) -> Result<()> {
    use anyhow::Context;
    use std::os::unix::fs::PermissionsExt;

    let owner: u32 = owner.parse().context("--owner must be a user id")?;
    match std::fs::remove_file(addr) {
        Err(e) if e.kind() != std::io::ErrorKind::NotFound => return Err(e).context("remove old socket"),
        _ => {}
    }
    let listener = tokio::net::UnixListener::bind(addr).with_context(|| format!("listen on {addr}"))?;
    // Open to all, because the check below also covers a user who is not in any useful group.
    std::fs::set_permissions(addr, std::fs::Permissions::from_mode(0o666))?;
    loop {
        let (stream, _) = match listener.accept().await {
            Ok(accepted) => accepted,
            Err(e) => {
                eprintln!("accept: {e}");
                tokio::time::sleep(Duration::from_millis(200)).await;
                continue;
            }
        };
        match stream.peer_cred() {
            Ok(peer) if peer.uid() == 0 || peer.uid() == owner => {
                let manager = manager.clone();
                tokio::spawn(async move {
                    if let Err(e) = serve(stream, manager).await {
                        eprintln!("client: {e:#}");
                    }
                });
            }
            Ok(peer) => eprintln!("refused uid {}", peer.uid()),
            Err(e) => eprintln!("peer credentials: {e}"),
        }
    }
}

#[cfg(windows)]
pub async fn listen(addr: &str, owner: &str, manager: Arc<Manager>) -> Result<()> {
    use tokio::net::windows::named_pipe::ServerOptions;

    let security = crate::platform::PipeSecurity::for_owner(owner)?;
    let create = |first: bool| {
        // SAFETY: the attributes stay valid for the whole call, `security` outlives it.
        unsafe {
            ServerOptions::new()
                .first_pipe_instance(first)
                .reject_remote_clients(true)
                .create_with_security_attributes_raw(addr, security.attributes())
        }
    };
    let mut server = create(true)?;
    loop {
        let connected = server.connect().await;
        // The next instance exists before this one is used, so clients always find one.
        let stream = std::mem::replace(&mut server, create(false)?);
        if let Err(e) = connected {
            eprintln!("accept: {e}");
            continue;
        }
        let manager = manager.clone();
        tokio::spawn(async move {
            if let Err(e) = serve(stream, manager).await {
                eprintln!("client: {e:#}");
            }
        });
    }
}
