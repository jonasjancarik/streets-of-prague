//! Explicit opt-in loopback test adapter; Rust owns commands and simulation state.
use anyhow::Result;
use tokio::io::{AsyncBufReadExt, AsyncReadExt, AsyncWriteExt};
use winit::event_loop::EventLoopProxy;
#[path = "test_server/encoding.rs"]
mod encoding;
pub async fn serve(port: u16, proxy: EventLoopProxy<crate::Event>) -> Result<()> {
    let listener = tokio::net::TcpListener::bind((std::net::Ipv4Addr::LOCALHOST, port)).await?;
    tracing::info!(
        port = listener.local_addr()?.port(),
        "native test API listening"
    );
    loop {
        let (stream, _) = listener.accept().await?;
        let proxy = proxy.clone();
        tokio::spawn(async move {
            let (read, mut write) = stream.into_split();
            let mut input = String::new();
            let mut reader = tokio::io::BufReader::new(read.take(1_048_576));
            if reader.read_line(&mut input).await.is_err() {
                return;
            }
            let response = match serde_json::from_str::<sop_app::mvp::Command>(&input) {
                Ok(command) => {
                    let (send, recv) = tokio::sync::oneshot::channel();
                    if proxy
                        .send_event(crate::Event::Command(command, send))
                        .is_err()
                    {
                        return;
                    }
                    match tokio::time::timeout(std::time::Duration::from_secs(15), recv).await {
                        Ok(Ok(value)) => value,
                        _ => serde_json::json!({"error":"command timeout"}),
                    }
                }
                Err(error) => serde_json::json!({"error":error.to_string()}),
            };
            let _ = write.write_all(&encoding::response(&response)).await;
        });
    }
}
