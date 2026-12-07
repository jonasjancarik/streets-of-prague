//! Source graphics.ts samples: Off is a physical one-sample render pass; 4x
//! requests four compatible samples throughout the installed Source picture.
//! This is independent of shadow-map sampling and physical HUD output.
use anyhow::{Result, bail};
mod pipeline;
pub(crate) const fn probe_scratch_bytes()->usize{pipeline::SCRATCH_BYTES}
pub(crate) use pipeline::{
    Pipeline, create, create_fixed, create_depth_reader, create_with_alpha, create_world, fixed, raw,
};
#[cfg(not(target_arch = "wasm32"))]
mod transaction;
pub(crate) mod visit;
#[cfg(not(target_arch="wasm32"))]
pub(crate) use pipeline::RECIPE_ALLOCATION_BYTES;
#[cfg(not(target_arch = "wasm32"))]
pub use transaction::{Candidate, Invoice};
#[cfg(not(target_arch = "wasm32"))]
pub(crate) use transaction::Configuration;
/// Existing complete Source vectors: eight mapped-fence designs and eight
/// tram-surface kinds with their normal/top-only variants. Their constructors
/// reserve/check exactly these capacities before creating any pipeline.
pub const HEAP_PIPELINE_SLOTS: usize = 8 + 16;
pub const PIPELINE_CPU_DELTA: usize =
    std::mem::size_of::<Pipeline>() - std::mem::size_of::<wgpu::RenderPipeline>()
    +std::mem::align_of::<u64>().saturating_sub(std::mem::align_of::<Pipeline>());
/// One small retained wrapper plus its immutable descriptor and Arc counters.
/// Pipeline clones share this allocation; the cold census conservatively pays
/// one descriptor per possible installed slot before any kit is constructed.
pub const PIPELINE_RECIPE_CPU_BYTES: usize = PIPELINE_CPU_DELTA + pipeline::RECIPE_ALLOCATION_BYTES;
pub const COLD_RECIPE_CPU_BYTES: usize = (<crate::Renderer as visit::Visit>::STATIC_SLOTS
    + HEAP_PIPELINE_SLOTS)
    * PIPELINE_RECIPE_CPU_BYTES
    + pipeline::SCRATCH_BYTES
    + crate::shadow_quality::portable::OWNER_CPU_BYTES
    // Installed raw handle of the actual LandUse reveal slot. The existing
    // per-slot wrapper/Recipe quote and live candidate census pay the rest.
    + std::mem::size_of::<wgpu::RenderPipeline>();

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Choice {
    Off,
    #[default]
    Msaa4,
}
impl Choice {
    pub fn from_source(samples: u32) -> Result<Self> {
        match samples {
            0 => Ok(Self::Off),
            4 => Ok(Self::Msaa4),
            _ => bail!("unsupported Source antialiasing request; previous kept"),
        }
    }
    pub const fn source_samples(self) -> u32 {
        match self {
            Self::Off => 0,
            Self::Msaa4 => 4,
        }
    }
    pub const fn physical_samples(self) -> u32 {
        match self {
            Self::Off => 1,
            Self::Msaa4 => 4,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn source_off_is_one_physical_sample_and_four_remains_four() {
        assert_eq!(Choice::default(), Choice::Msaa4);
        for (source, physical) in [(0, 1), (4, 4)] {
            let choice = Choice::from_source(source).unwrap();
            assert_eq!(choice.source_samples(), source);
            assert_eq!(choice.physical_samples(), physical);
        }
        for source in [1, 2, 8, u32::MAX] {
            assert!(Choice::from_source(source).is_err());
        }
        #[cfg(not(target_arch = "wasm32"))]
        {
            // The complete installed Renderer no longer embeds every recipe's
            // descriptor arrays in its constructor or async-return value.
            assert!(std::mem::size_of::<Pipeline>() <= 4 * std::mem::size_of::<usize>());
            assert!(PIPELINE_RECIPE_CPU_BYTES > PIPELINE_CPU_DELTA);
            assert_eq!(
                COLD_RECIPE_CPU_BYTES,
                (<crate::Renderer as visit::Visit>::STATIC_SLOTS + HEAP_PIPELINE_SLOTS)
                    * PIPELINE_RECIPE_CPU_BYTES
                    + pipeline::SCRATCH_BYTES
                    + crate::shadow_quality::portable::OWNER_CPU_BYTES
                    + std::mem::size_of::<wgpu::RenderPipeline>()
            );
        }
    }
}
