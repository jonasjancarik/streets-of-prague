//! Browser fetch adapter and executable shared Rust walking/driving host.
#[cfg(target_arch = "wasm32")]
mod audio;
#[cfg(target_arch = "wasm32")]
mod gpu;
#[cfg(target_arch = "wasm32")]
mod host;
#[cfg(target_arch = "wasm32")]
mod session;
#[cfg(target_arch = "wasm32")]
mod settings;
#[cfg(target_arch = "wasm32")]
mod browser {
    use anyhow::{Result, anyhow, ensure};
    use sop_world::{AssetSource, MAX_ASSET_BYTES, validate_path};
    use wasm_bindgen::{JsCast, prelude::*};
    use wasm_bindgen_futures::JsFuture;
    pub struct FetchAssets(pub String);
    impl AssetSource for FetchAssets {
        async fn read(&self, path: &str) -> Result<Vec<u8>> {
            validate_path(path)?;
            let url = format!("{}/{path}", self.0.trim_end_matches('/'));
            let window = web_sys::window().ok_or_else(|| anyhow!("no browser window"))?;
            let response: web_sys::Response = JsFuture::from(window.fetch_with_str(&url))
                .await
                .map_err(|e| anyhow!("fetch {url}: {e:?}"))?
                .dyn_into()
                .map_err(|_| anyhow!("invalid fetch response"))?;
            ensure!(response.ok(), "GET {url}: HTTP {}", response.status());
            let Some(body) = response.body() else {
                return Ok(Vec::new());
            };
            let reader: web_sys::ReadableStreamDefaultReader = body
                .get_reader()
                .dyn_into()
                .map_err(|e| anyhow!("response reader {url}: {e:?}"))?;
            // Cancel/release even when the requesting Rust future is dropped.
            let reader = AssetReader(reader);
            let mut out = Vec::new();
            loop {
                let part: web_sys::ReadableStreamReadResult = JsFuture::from(reader.0.read())
                    .await
                    .map_err(|e| anyhow!("read {url}: {e:?}"))?
                    .unchecked_into();
                if part.get_done() == Some(true) {
                    return Ok(out);
                }
                let chunk: js_sys::Uint8Array = part
                    .get_value()
                    .dyn_into()
                    .map_err(|e| anyhow!("invalid asset chunk {url}: {e:?}"))?;
                let length = out
                    .len()
                    .checked_add(chunk.length() as usize)
                    .filter(|&n| n <= MAX_ASSET_BYTES)
                    .ok_or_else(|| anyhow!("asset exceeds byte budget: {url}"))?;
                if length > out.capacity() {
                    let capacity = length
                        .max(out.capacity().saturating_mul(2))
                        .min(MAX_ASSET_BYTES);
                    out.try_reserve_exact(capacity - out.len())
                        .map_err(|e| anyhow!("asset allocation {url}: {e}"))?;
                }
                let previous = out.len();
                out.resize(length, 0);
                chunk.copy_to(&mut out[previous..]);
            }
        }
    }
    // The browser may have queued network data; never retain its reader after
    // completion, oversize/error refusal or cancellation of the owning request.
    struct AssetReader(web_sys::ReadableStreamDefaultReader);
    impl Drop for AssetReader {
        fn drop(&mut self) {
            let reader = self.0.clone();
            let cancelled = reader.cancel();
            reader.release_lock();
            wasm_bindgen_futures::spawn_local(async move {
                let _ = JsFuture::from(cancelled).await;
            });
        }
    }
    #[wasm_bindgen]
    pub async fn inspect_tile(base: String, i: u32, j: u32) -> Result<String, JsValue> {
        let scene = sop_app::load_scene(&FetchAssets(base), i, j)
            .await
            .map_err(|e| JsValue::from_str(&format!("{e:#}")))?;
        Ok(format!(
            "{} {i}_{j}: {} terrain, {} IPR triangles",
            scene.index.area, scene.terrain_triangles, scene.building_triangles
        ))
    }
}
