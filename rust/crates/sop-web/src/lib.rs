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
            let buffer = JsFuture::from(
                response
                    .array_buffer()
                    .map_err(|e| anyhow!("response buffer: {e:?}"))?,
            )
            .await
            .map_err(|e| anyhow!("read {url}: {e:?}"))?;
            let bytes = js_sys::Uint8Array::new(&buffer);
            ensure!(
                bytes.length() as usize <= MAX_ASSET_BYTES,
                "asset exceeds byte budget: {url}"
            );
            Ok(bytes.to_vec())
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
