use anyhow::{Context, Result, ensure};
use sop_world::{AssetSource, MAX_ASSET_BYTES, validate_path};
use std::path::PathBuf;
use tokio::io::AsyncReadExt;
#[path = "assets/retry.rs"]
pub(crate) mod retry;
#[path = "assets/countryside.rs"]
mod countryside;
#[path="assets/dynamic_country.rs"]
pub(crate) mod dynamic_country;

pub(crate) async fn cache_bytes(path: &std::path::Path, limit: usize) -> Result<Vec<u8>> {
    let mut file = tokio::fs::File::open(path)
        .await
        .with_context(|| format!("read optional source cache {}", path.display()))?;
    let metadata = file.metadata().await?;
    ensure!(
        metadata.is_file() && metadata.len() <= limit as u64,
        "source cache file budget"
    );
    let mut bytes = Vec::new();
    bytes.try_reserve_exact(metadata.len() as usize)?;
    bytes.resize(metadata.len() as usize, 0);
    file.read_exact(&mut bytes).await?;
    let mut trailing = [0];
    ensure!(
        file.read(&mut trailing).await? == 0,
        "source cache grew during bounded read"
    );
    Ok(bytes)
}

// An HTTP failure can contain a nested NotFound from the resolver.
// Only a response from the server establishes a missing remote asset.
pub(crate) fn missing(error: &anyhow::Error, forbidden_is_absent: bool) -> bool {
    if let Some(http) = error.chain().find_map(|e| e.downcast_ref::<reqwest::Error>()) {
        return http.status() == Some(reqwest::StatusCode::NOT_FOUND)
            || (forbidden_is_absent && http.status() == Some(reqwest::StatusCode::FORBIDDEN));
    }
    error.chain().any(|e| e.downcast_ref::<std::io::Error>()
        .is_some_and(|e| e.kind() == std::io::ErrorKind::NotFound))
}

#[derive(Clone)]
pub enum Assets {
    Local(PathBuf),
    Http {
        base: reqwest::Url,
        client: reqwest::Client,
    },
    Country(Box<countryside::Country>),
    Dynamic(std::sync::Arc<dynamic_country::Dynamic>),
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
                client: sop_native::http_client()
                    .timeout(std::time::Duration::from_secs(30))
                    .build()?,
            })
        } else {
            Ok(Self::Local(location.into()))
        }
    }
}
// The delivered player uses the original public tree. Packages contain
// the pinned files at their canonical names. A checkout keeps both versions.
fn local_asset(root: &std::path::Path, path: &str) -> PathBuf {
    if matches!(path,
    "cars.glb"
    |     "cloud-bank.webp"
    |     "coupe-street.glb"
    |     "estate-street.glb"
    |     "fantova.glb"
    |     "furniture-surfaces.webp"
    |     "hatch-street.glb"
    |     "jan-hus.glb"
    |     "mala-strana-nicholas.glb"
    |     "national-theatre.glb"
    |     "old-town-mikulas.glb"
    |     "old-town-radnice.glb"
    |     "old-town-sloup.glb"
    |     "old-town-tyn.glb"
    |     "pickup-street.glb"
    |     "police-street.glb"
    |     "police_city-street.glb"
    |     "rocketbox/actions.bin"
    |     "sedan-street.glb"
    |     "shop-displays.webp"
    |     "street-facade-masks.webp"
    |     "street-fences.webp"
    |     "suv-street.glb"
    |     "taxi-street.glb"
    |     "van-street.glb"
    ) && root.join("e0af0444").is_dir() {
        return root.join("e0af0444").join(path);
    }
    root.join(path)
}
impl AssetSource for Assets {
    fn countryside(&self)->Option<std::sync::Arc<sop_world::countryside::Extent>>{match self{Self::Country(c)=>Some(c.extent.clone()),Self::Dynamic(d)=>Some(d.extent.clone()),_=>None}}
    async fn read_optional(&self, path: &str) -> Result<Option<Vec<u8>>> {
        match self.read(path).await {
            // Only the original Prague catalogue can use this supplemental
            // print set. A fresh map already carries its own names and ordinals.
            Ok(bytes) if path == "shops.json" && matches!(self, Self::Local(_) | Self::Http { .. })
                && bytes.len() == 382073
                && sop_world::asset_hash::sha256(&bytes) == sop_world::asset_hash::digest(
                    b"ae7579c553e4c1e91faf1ddfe4efed6407996ac25de3b3097486925f3544ac27"
                ) => {
                match self.read_bounded("native-frontage-art/shops-e0af0444.json", 627643).await {
                    Ok(catalogue) => {
                        ensure!(sop_world::asset_hash::sha256(&catalogue) == sop_world::asset_hash::digest(
                            b"e18f60927df0a70fc106978c5ee71f17d1b53544e945f59e3d49282137c00afe"
                        ), "Prague shop supplement does not match the pinned print set");
                        Ok(Some(catalogue))
                    }
                    Err(error) if missing(&error, false) => Ok(Some(bytes)),
                    Err(error) => Err(error),
                }
            }
            Ok(bytes) => Ok(Some(bytes)),
            Err(error) if missing(&error, false) => Ok(None),
            Err(error) => Err(error),
        }
    }
    async fn read(&self, path: &str) -> Result<Vec<u8>> {
        self.read_bounded(path, MAX_ASSET_BYTES).await
    }
}
impl Assets {
    /// A cold subsystem may admit less than the general world-asset byte limit.
    pub async fn read_bounded(&self, path: &str, limit: usize) -> Result<Vec<u8>> {
        ensure!(
            limit <= MAX_ASSET_BYTES || (path == "road-fit.json" && limit <= sop_world::road_surfaces::SURVEY_LIMIT),
            "asset byte limit exceeds world budget"
        );
        validate_path(path)?;
        let mut bytes = Vec::new();
        match self {
            Self::Country(country)=>return Box::pin(country.read_bounded(path,limit)).await,
            Self::Dynamic(country)=>return Box::pin(country.read_bounded(path,limit)).await,
            Self::Local(root) => {
                let mut file = tokio::fs::File::open(local_asset(root, path))
                    .await
                    .with_context(|| format!("read {}", local_asset(root, path).display()))?;
                if path.ends_with(".glb") {
                    // Multiple landmark models share one encoded-input loan.
                    // Geometric Vec growth can exceed it even when the complete
                    // set fits. Size against the opened file and reject changes.
                    let len = usize::try_from(file.metadata().await?.len())?;
                    ensure!(len <= limit, "asset exceeds byte budget: {path}");
                    bytes.try_reserve_exact(len)?;
                    bytes.resize(len, 0);
                    file.read_exact(&mut bytes).await?;
                    ensure!(file.read(&mut [0]).await? == 0, "model grew during read: {path}");
                } else {
                    file.take((limit + 1) as u64).read_to_end(&mut bytes).await?;
                }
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
                // Retain reqwest's typed 404 above for read_optional. A final
                // redirect or cache validation reply has no usable asset here.
                ensure!(response.status() == reqwest::StatusCode::OK, "GET {url}: {}", response.status());
                if let Some(length) = response.content_length() {
                    ensure!(
                        length <= limit as u64,
                        "HTTP asset exceeds byte budget: {url}"
                    );
                    if path.ends_with(".glb") {
                        bytes.try_reserve_exact(usize::try_from(length)?)?;
                    }
                }
                while let Some(chunk) = response.chunk().await? {
                    ensure!(
                        bytes
                            .len()
                            .checked_add(chunk.len())
                            .is_some_and(|n| n <= limit),
                        "HTTP asset exceeds byte budget: {url}"
                    );
                    bytes.extend_from_slice(&chunk);
                }
            }
        }
        ensure!(bytes.len() <= limit, "asset exceeds byte budget: {path}");
        tracing::debug!(path, bytes = bytes.len(), "asset read");
        Ok(bytes)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tokio::io::AsyncWriteExt;
    #[tokio::test]
    async fn local_models_use_their_encoded_length_within_the_limit() -> Result<()> {
        let root = std::env::temp_dir();
        let name = format!("sop-model-{}-{}.glb", std::process::id(),
            std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH)?.as_nanos());
        let file = root.join(&name);
        let source = Assets::Local(root);
        let data = vec![37u8; 65539];
        let mut writer = tokio::fs::File::create_new(&file).await?;
        writer.write_all(&data).await?;
        writer.flush().await?;
        drop(writer);
        let short = source.read_bounded(&name, data.len() - 1).await;
        let exact = source.read_bounded(&name, data.len()).await;
        tokio::fs::remove_file(file).await?;
        assert!(short.is_err());
        let bytes = exact?;
        assert_eq!(bytes.capacity(), data.len());
        assert_eq!(bytes, data);
        Ok(())
    }
    #[tokio::test]
    async fn real_http_request_and_status_error() -> Result<()> {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await?;
        let source = Assets::new(&format!("http://{}/data", listener.local_addr()?))?;
        let server = tokio::spawn(async move {
            for status in [
                "200 OK",
                "404 Not Found",
                "404 Not Found",
                "503 Service Unavailable",
                "304 Not Modified",
                "300 Multiple Choices",
                "206 Partial Content",
                "204 No Content",
                "200 OK",
            ] {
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
        assert!(source.read_optional("index.json").await?.is_none());
        assert!(source.read_optional("index.json").await.is_err());
        assert!(source.read_optional("index.json").await.is_err());
        assert!(source.read("index.json").await.is_err());
        assert!(source.read_optional("index.json").await.is_err());
        assert!(source.read_optional("index.json").await.is_err());
        assert!(source.read_bounded("index.json", 1).await.is_err());
        let local = Assets::Local(PathBuf::from(env!("CARGO_MANIFEST_DIR")));
        assert!(local.read_bounded("Cargo.toml", 1).await.is_err());
        assert!(
            local
                .read_optional("missing-optional-manifest.json")
                .await?
                .is_none()
        );
        assert!(local.read_optional("../Cargo.toml").await.is_err());
        server.await?;
        Ok(())
    }
}
