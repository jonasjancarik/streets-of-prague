//! Source graphics.ts samples: Off is a physical one-sample render pass; 4x
//! requests four compatible samples throughout the installed Source picture.
//! This is independent of shadow-map sampling and physical HUD output.
use anyhow::{Result, bail};
mod pipeline;
pub(crate) mod street_variants;
pub(crate) const fn probe_scratch_bytes()->usize{pipeline::SCRATCH_BYTES}
pub(crate) use pipeline::{
    Pipeline, create, create_fixed, create_depth_reader, create_with_alpha, create_world, fixed, raw,
};
#[cfg(not(target_arch = "wasm32"))]
mod transaction;
#[cfg(not(target_arch = "wasm32"))]
mod ahead;
#[cfg(not(target_arch = "wasm32"))]
pub use ahead::Ahead;
pub(crate) mod visit;
#[cfg(not(target_arch="wasm32"))]
pub(crate) use pipeline::RECIPE_ALLOCATION_BYTES;
#[cfg(not(target_arch = "wasm32"))]
pub use transaction::{Candidate, Invoice,OwnedPreparation,OwnedInvoice,OwnedPrepared,OwnedAcknowledgement,OwnedCandidate,OwnedRetirement,OwnedPublication};
#[cfg(not(target_arch = "wasm32"))]
pub(crate) use transaction::Configuration;
/// Existing complete Source vectors: five pipelines for eight fence designs, the platform tram-surface
/// variants and (Native only) thirteen authenticated civilian sibling owners.
/// Constructors reserve/check these exact capacities; the typed donor count
/// includes its optional inline slots just like the primary Renderer census.
#[cfg(not(target_arch="wasm32"))]
const DONOR_HEAP_PIPELINE_SLOTS:usize=crate::city_avatars::DONOR_HEAP_PIPELINE_SLOTS;
#[cfg(target_arch="wasm32")]
const DONOR_HEAP_PIPELINE_SLOTS:usize=0;
pub const HEAP_PIPELINE_SLOTS: usize = crate::mapped_fences::PIPELINE_COUNT + crate::static_tram::PIPELINE_COUNT + DONOR_HEAP_PIPELINE_SLOTS;
pub const PIPELINE_CPU_DELTA: usize =
    std::mem::size_of::<Pipeline>() - std::mem::size_of::<wgpu::RenderPipeline>()
    +std::mem::align_of::<u64>().saturating_sub(std::mem::align_of::<Pipeline>());
/// One small retained wrapper plus its immutable descriptor and Arc counters.
/// Pipeline clones share this allocation; the cold census conservatively pays
/// one descriptor per possible installed slot before any kit is constructed.
pub const PIPELINE_RECIPE_CPU_BYTES: usize = PIPELINE_CPU_DELTA + pipeline::RECIPE_ALLOCATION_BYTES;
// Charge every native compiler lane and two fixed slot
// buffers. Pavement and landmarks can share the lanes. At most 24 single slots
// or eight pairs. The browser continues to build on one owner.
#[cfg(not(target_arch="wasm32"))]
pub(crate) const STREET_SCRATCH: usize = (street_variants::LANES-1) * pipeline::SCRATCH_BYTES
    + std::mem::size_of::<[std::sync::OnceLock<Pipeline>;24]>()
    + std::mem::size_of::<[Pipeline;24]>()
    + std::mem::size_of::<[std::sync::OnceLock<[Pipeline;2]>;8]>()
    + std::mem::size_of::<[[Pipeline;2];8]>()
    + street_variants::LANES * 1024; // join handles, error-scope results and queue metadata
#[cfg(target_arch="wasm32")]
pub(crate) const STREET_SCRATCH: usize = 0;
pub const COLD_RECIPE_CPU_BYTES: usize = (<crate::Renderer as visit::Visit>::STATIC_SLOTS
    + HEAP_PIPELINE_SLOTS)
    * PIPELINE_RECIPE_CPU_BYTES
    + pipeline::SCRATCH_BYTES + STREET_SCRATCH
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
            use super::visit::Visit;
            // Same actual typed capacity as prepare_source_civilian_donor_headers,
            // without a GPU or fabricated Ready owner. Reserved Option slots
            // have exactly the real owner's STATIC_SLOTS even before insertion.
            fn reserved<T:Visit>(count:usize)->usize{
                let mut slots:Vec<Option<T>>=Vec::new();slots.try_reserve_exact(count).unwrap();
                assert_eq!(slots.capacity(),count);slots.heap_slots()
            }
            let donors=reserved::<crate::city_avatars::ReadyCityAvatars>(crate::city_avatars::DONORS-1);
            assert_eq!(donors,crate::city_avatars::DONOR_HEAP_PIPELINE_SLOTS);
            // Native tram surfaces include EndCurtain, PathBorder and solid track.
            assert_eq!(crate::mapped_fences::PIPELINE_COUNT, 5);
            assert_eq!(crate::static_tram::PIPELINE_COUNT, 11);
            assert_eq!(HEAP_PIPELINE_SLOTS,reserved::<crate::sun_shadows::Pipeline>(5)+reserved::<Pipeline>(11)+donors);
            assert_eq!(HEAP_PIPELINE_SLOTS,107,"16 surface +13*7 real donor owner slots");
            // The complete installed Renderer no longer embeds every recipe's
            // descriptor arrays in its constructor or async-return value.
            assert!(std::mem::size_of::<Pipeline>() <= 4 * std::mem::size_of::<usize>());
            assert!(PIPELINE_RECIPE_CPU_BYTES > PIPELINE_CPU_DELTA);
            assert_eq!(
                COLD_RECIPE_CPU_BYTES,
                (<crate::Renderer as visit::Visit>::STATIC_SLOTS + HEAP_PIPELINE_SLOTS)
                    * PIPELINE_RECIPE_CPU_BYTES
                    + pipeline::SCRATCH_BYTES + STREET_SCRATCH
                    + crate::shadow_quality::portable::OWNER_CPU_BYTES
                    + std::mem::size_of::<wgpu::RenderPipeline>()
            );
            println!("complete AA cold CPU={}B; heap slots={HEAP_PIPELINE_SLOTS}, donor slots={donors}, per-slot={}B",COLD_RECIPE_CPU_BYTES,PIPELINE_RECIPE_CPU_BYTES);
        }
    }
}
