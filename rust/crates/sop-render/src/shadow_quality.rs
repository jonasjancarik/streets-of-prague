//! Immutable Source graphics.ts shadow request. Admission/cold preparation only.
//! No preference owner, clock, actor or per-frame manager.
use anyhow::{Result, ensure};
#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize)]
pub struct Quality {
    pub sun_size: u32,
    pub sun_blur: f32,
    pub sun_every_frame: bool,
    pub lamp_size: u32,
    pub lamp_level: u8,
    pub soft: bool,
}
impl Default for Quality {
    fn default() -> Self {
        Self {
            sun_size: 2048,
            sun_blur: 1.,
            sun_every_frame: false,
            lamp_size: 2048,
            lamp_level: 2,
            soft: false,
        }
    }
}
impl Quality {
    pub fn validate(self) -> Result<()> {
        ensure!(
            matches!(self.sun_size, 512 | 1024 | 2048 | 4096 | 8192)
                && matches!(self.lamp_size, 1024 | 2048)
                && self.lamp_level <= 3
                && self.sun_blur.is_finite()
                && (0. ..=8.).contains(&self.sun_blur),
            "Source shadow size/radius request unsupported"
        );
        ensure!(
            !self.soft || !cfg!(target_arch = "wasm32"),
            "Source Ultra depth-search filter is not yet admitted on the browser host"
        );
        Ok(())
    }
    pub const fn sun_texture_bytes(self) -> u64 {
        self.sun_size as u64 * self.sun_size as u64 * 4
    }
    pub const fn lamp_texture_bytes(self) -> u64 {
        lamp_texture_bytes(self.lamp_size)
    }
    pub const fn gpu_allowance_bytes(self) -> u64 {
        crate::sun_shadows::GPU_ALLOWANCE_BYTES - crate::sun_shadows::TEXTURE_BYTES
            + self.sun_texture_bytes()
            + crate::lamp_shadows::GPU_ALLOWANCE_BYTES
            - crate::street_lamps::MAP_BYTES
            + self.lamp_texture_bytes()
    }
}
pub const fn lamp_texture_bytes(size: u32) -> u64 {
    (2 * size as u64 * size as u64
        + (size as u64 / 4) * (size as u64 / 4)
        + size as u64 * (size as u64 / 2))
        * 8
}
/// Bounded cold parse/entry-point inspection plus source/candidate strings.
/// Only Ultra uses it; no retained pixel data or extra GPU resource.
pub const SHADER_CPU_BYTES: usize = 512 * 1024;
mod soft;
mod maps;
pub use maps::{Prepared as PreparedShadowMaps,Publication as ShadowPublication,unacknowledged};
pub(crate) use soft::adapt;
impl crate::Renderer {
    /// Before dependent Source kits: the same request is retained on this owner
    /// for all subsequent shader preparations and renderer-only recovery.
    pub fn configure_shadow_quality(&mut self, quality: Quality) -> Result<()> {
        quality.validate()?;
        ensure!(
            self.shared_atmosphere.is_none() && self.source_scene.is_none(),
            "shadow filter must be selected before preparing Source material kits"
        );
        self.shadow_quality = quality;
        Ok(())
    }
    pub fn shadow_quality(&self) -> Quality {
        self.shadow_quality
    }
}
