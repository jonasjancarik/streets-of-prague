//! Source Standard granite tread/rail/kerb shading. Existing actual ground
//! controls/weather/light/DFG only; no texture, clock, physics or mover.
use anyhow::{Context, Result};
// Three simultaneously owned shader strings (source/replacement/compiled input),
// plus the two added opaque pipeline handles. Actual driver code is opaque.
pub const CPU_ALLOWANCE_BYTES: usize = 3
    * (include_str!("surface_sheen.wgsl").len()
        + include_str!("kerb_stone.wgsl").len()
        + include_str!("../../../shaders/avatar.wgsl").len())
    + 4 * std::mem::size_of::<wgpu::RenderPipeline>();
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
        "{}\n{}\n{}",
        &source[start..end],
        include_str!("surface_sheen.wgsl")
            .replace("__LAMP_MIRROR_LOW__", &crate::source_mirror::LAMP_MIRROR[0].to_string())
            .replace("__LAMP_MIRROR_HIGH__", &crate::source_mirror::LAMP_MIRROR[1].to_string()),
        include_str!("kerb_stone.wgsl")
    ))
}
