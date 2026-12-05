//! Source Standard granite tread/rail/kerb shading. Existing actual ground
//! controls/weather/light/DFG only; no texture, clock, physics or mover.
use anyhow::{Context, Result};
pub const CPU_ALLOWANCE_BYTES: usize = 3
    * (include_str!("surface_sheen.wgsl").len()
        + include_str!("../../../shaders/avatar.wgsl").len())
    + 2 * std::mem::size_of::<wgpu::RenderPipeline>();
/// Reuse the already-qualified immutable Standard GGX implementation. Frozen
/// avatar bytes and their own source-light adapter remain unchanged.
pub(crate) fn shader() -> Result<String> {
    let source = include_str!("../../../shaders/avatar.wgsl");
    let start = source
        .find("fn ggx_brdf(")
        .context("surface shared GGX start")?;
    let end = source[start..]
        .find("fn standard_light(")
        .context("surface shared GGX end")?
        + start;
    Ok(format!(
        "{}\n{}",
        &source[start..end],
        include_str!("surface_sheen.wgsl")
    ))
}
