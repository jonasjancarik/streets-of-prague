//! Source graphics.ts samples: Off is a physical one-sample render pass; 4x
//! requests four compatible samples throughout the installed Source picture.
//! This is independent of shadow-map sampling and physical HUD output.
use anyhow::{Result, bail};
mod pipeline;
pub(crate) use pipeline::{
    Pipeline, create, create_depth_reader, create_with_alpha, create_world, fixed, raw,
};
#[cfg(not(target_arch = "wasm32"))]
mod transaction;
#[cfg(not(target_arch = "wasm32"))]
pub(crate) mod visit;
#[cfg(not(target_arch = "wasm32"))]
pub use transaction::{Candidate, Invoice};
/// Existing complete Source vectors: eight mapped-fence designs and eight
/// tram-surface kinds with their normal/top-only variants. Their constructors
/// reserve/check exactly these capacities before creating any pipeline.
#[cfg(not(target_arch = "wasm32"))]
pub const HEAP_PIPELINE_SLOTS: usize = 8 + 16;
#[cfg(not(target_arch = "wasm32"))]
pub const PIPELINE_CPU_DELTA: usize =
    std::mem::size_of::<Pipeline>() - std::mem::size_of::<wgpu::RenderPipeline>();
#[cfg(not(target_arch = "wasm32"))]
pub const COLD_RECIPE_CPU_BYTES: usize =
    (<crate::Renderer as visit::Visit>::STATIC_SLOTS + HEAP_PIPELINE_SLOTS) * PIPELINE_CPU_DELTA;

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
    }
}
