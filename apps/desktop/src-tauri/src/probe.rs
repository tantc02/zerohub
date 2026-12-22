//! Asks a server whether it is what the user thinks, before a network is added. Runs in the app
//! and not in the helper, so that no answer from an unknown address is parsed as administrator.

use std::time::Duration;

use anyhow::{Context, Result, ensure};
use tonic::codegen::http::uri::PathAndQuery;
use tonic::transport::{ClientTlsConfig, Endpoint};
use tonic_prost::ProstCodec;
use zerohub_core::model::Provider;

const TIMEOUT: Duration = Duration::from_secs(10);

/// The part of `management.ServerKeyResponse` that matters here.
#[derive(Clone, PartialEq, prost::Message)]
struct ServerKey {
    #[prost(string, tag = "1")]
    key: String,
}

/// Fails unless a server of `provider` answers at `url`, a validated address.
pub async fn check(provider: Provider, url: &str) -> Result<()> {
    match provider {
        Provider::Netbird => tokio::time::timeout(TIMEOUT, netbird(url)).await.context("no answer")?,
    }
}

async fn netbird(url: &str) -> Result<()> {
    let mut endpoint = Endpoint::from_shared(url.to_owned())?;
    if url.starts_with("https:") {
        endpoint = endpoint.tls_config(ClientTlsConfig::new().with_native_roots())?;
    }
    let mut grpc = tonic::client::Grpc::new(endpoint.connect().await?).max_decoding_message_size(16 << 10);
    grpc.ready().await?;
    let path = PathAndQuery::from_static("/management.ManagementService/GetServerKey");
    let codec: ProstCodec<(), ServerKey> = ProstCodec::default();
    let answer = grpc.unary(tonic::Request::new(()), path, codec).await?;
    ensure!(!answer.into_inner().key.is_empty(), "the server sent no key");
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn refuses_a_web_server() {
        use tokio::io::{AsyncReadExt, AsyncWriteExt};
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let url = format!("http://{}", listener.local_addr().unwrap());
        tokio::spawn(async move {
            while let Ok((mut stream, _)) = listener.accept().await {
                let _ = stream.read(&mut [0; 256]).await;
                let _ = stream.write_all(b"HTTP/1.1 200 OK\r\ncontent-length: 2\r\n\r\nhi").await;
            }
        });
        assert!(check(Provider::Netbird, &url).await.is_err());
    }

    /// `ZEROHUB_PROBE=https://… cargo test -p zerohub-desktop -- --ignored --nocapture`
    #[tokio::test]
    #[ignore = "needs a server"]
    async fn real_servers() {
        for url in std::env::var("ZEROHUB_PROBE").unwrap().split(',') {
            let start = std::time::Instant::now();
            let result = check(Provider::Netbird, url).await;
            println!("{url}: {result:?} in {:?}", start.elapsed());
        }
    }
}
