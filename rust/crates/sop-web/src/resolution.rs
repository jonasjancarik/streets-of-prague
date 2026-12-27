//! Browser platform input into the shared Source world-resolution policy.
use anyhow::{Context, Result};
use sop_render::{render_resolution::Resolution, source_scene::SourceExtent};
pub(super) fn initial() -> Result<Resolution> {
    let window = web_sys::window().context("actual Sharpness window")?;
    let search = window
        .location()
        .search()
        .map_err(|e| anyhow::anyhow!("Source dpr query: {e:?}"))?;
    let query = web_sys::UrlSearchParams::new_with_str(&search)
        .map_err(|e| anyhow::anyhow!("Source dpr query: {e:?}"))?;
    let fixed = query
        .get("dpr")
        .map(|raw| {
            if raw.trim().is_empty() {
                Ok(0.)
            } else {
                raw.trim()
                    .parse::<f64>()
                    .context("Source dpr numeric override")
            }
        })
        .transpose()?;
    let store = crate::host::WebStorage(window.local_storage().ok().flatten());
    let prefs = sop_app::persistence::graphics::GraphicsPrefs::load(&store);
    // Unknown/invalid saved Custom stays opaque; historical default draws at
    // up to2 until the user supplies a valid accepted edit. Never rewrite it.
    let max = prefs.effective().map_or(2., |g| g.max_ratio);
    Ok(Resolution::new(max, fixed)?.with_scale(sop_app::persistence::graphics::scale_percent(prefs.render_scale)))
}
pub(super) fn device_ratio() -> Result<f64> {
    let ratio = web_sys::window()
        .context("actual Sharpness window")?
        .device_pixel_ratio();
    anyhow::ensure!(ratio.is_finite() && ratio > 0., "actual window pixel ratio");
    Ok(ratio)
}
pub(super) fn extent(
    resolution: Resolution,
    width: u32,
    height: u32,
) -> Result<(SourceExtent, f64)> {
    let ratio = device_ratio()?;
    Ok((
        resolution.extent(SourceExtent::new(width, height)?, ratio)?,
        ratio,
    ))
}
