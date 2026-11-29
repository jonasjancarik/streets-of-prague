use anyhow::{Context, Result, ensure};
use sop_world::{AssetSource, MAX_ASSET_BYTES, validate_path};
use std::path::PathBuf;
use tokio::io::AsyncReadExt;

pub enum Assets {
    Local(PathBuf),
    Http {
        base: reqwest::Url,
        client: reqwest::Client,
    },
}
impl Assets {
    pub fn new(location: &str) -> Result<Self> {
        if location.starts_with("http://") || location.starts_with("https://") {
            let base = reqwest::Url::parse(&format!("{}/", location.trim_end_matches('/')))?;
            ensure!(
                base.query().is_none() && base.fragment().is_none(),
                "data URL must have no query or fragment"
            );
            Ok(Self::Http {
                base,
                client: reqwest::Client::builder()
                    .timeout(std::time::Duration::from_secs(30))
                    .build()?,
            })
        } else {
            Ok(Self::Local(location.into()))
        }
    }
}
impl AssetSource for Assets {
    async fn read(&self, path: &str) -> Result<Vec<u8>> {
        validate_path(path)?;
        let mut bytes = Vec::new();
        match self {
            Self::Local(root) => {
                let mut file = tokio::fs::File::open(root.join(path))
                    .await
                    .with_context(|| format!("read {}", root.join(path).display()))?
                    .take((MAX_ASSET_BYTES + 1) as u64);
                file.read_to_end(&mut bytes).await?;
            }
            Self::Http { base, client } => {
                let url = base.join(path)?;
                let mut response = client
                    .get(url.clone())
                    .send()
                    .await
                    .with_context(|| format!("GET {url}"))?
                    .error_for_status()
                    .with_context(|| format!("GET {url}"))?;
                if let Some(length) = response.content_length() {
                    ensure!(
                        length <= MAX_ASSET_BYTES as u64,
                        "HTTP asset exceeds byte budget: {url}"
                    );
                }
                while let Some(chunk) = response.chunk().await? {
                    ensure!(
                        bytes.len() + chunk.len() <= MAX_ASSET_BYTES,
                        "HTTP asset exceeds byte budget: {url}"
                    );
                    bytes.extend_from_slice(&chunk);
                }
            }
        }
        ensure!(
            bytes.len() <= MAX_ASSET_BYTES,
            "asset exceeds byte budget: {path}"
        );
        tracing::debug!(path, bytes = bytes.len(), "asset read");
        Ok(bytes)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tokio::io::AsyncWriteExt;
    #[tokio::test]
    async fn real_http_request_and_status_error() -> Result<()> {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await?;
        let source = Assets::new(&format!("http://{}/data", listener.local_addr()?))?;
        let server = tokio::spawn(async move {
            for status in ["200 OK", "404 Not Found"] {
                let (mut stream, _) = listener.accept().await.unwrap();
                let mut request = [0; 2048];
                let n = stream.read(&mut request).await.unwrap();
                assert!(
                    std::str::from_utf8(&request[..n])
                        .unwrap()
                        .starts_with("GET /data/index.json HTTP/1.1")
                );
                stream.write_all(format!("HTTP/1.1 {status}\r\nContent-Length: 2\r\nConnection: close\r\n\r\n{{}}").as_bytes()).await.unwrap();
            }
        });
        assert_eq!(source.read("index.json").await?, b"{}");
        assert!(
            source
                .read("index.json")
                .await
                .unwrap_err()
                .to_string()
                .contains("index.json")
        );
        server.await?;
        Ok(())
    }
}
