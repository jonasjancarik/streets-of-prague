//! Actual canonical Source pixels shared by bounded portable material hosts.
//! This cold owner has no clock, device, world registry or draw manager.
use anyhow::{Result, ensure};
use sop_world::AssetSource;
pub struct Prepared {
    pub sky: crate::sky_admission::CanonicalSkyTextures,
    pub plaster: crate::building_plaster_base::CanonicalPlasterBase,
    pub displays: crate::display_textures::CanonicalDisplayTextures,
    pub atlas: crate::facade_atlas::CanonicalFacadeAtlas,
    pub asphalt: crate::native_asphalt::assets::Prepared,
    pub pavement: crate::pavement_assets::Prepared,
    pub setts: crate::native_setts::assets::Prepared,
    pub passages: crate::native_passages::assets::Prepared,
}
// Net fixed content increase over the previous two separately paid stock
// copies. Do not consume any of the streaming cache reserved for live pages.
pub const STOCK_CPU_DELTA: usize = crate::display_textures::BASE_BYTES - 7_864_320 - 4_194_304 - std::mem::size_of::<Vec<u8>>();
pub const STOCK_GPU_DELTA: usize = (crate::display_textures::GPU_TEXTURE_BYTES + crate::native_passages::assets::GPU_BYTES - 10_485_744 - 11_184_968) as usize;
const _: () = assert!(crate::display_textures::CANONICAL_DECODE_REGRESSION_BYTES + crate::facade_atlas::BASE_BYTES <= crate::facade_atlas::CANONICAL_SOURCE_PREPARATION_BYTES);
pub const META_CPU_BYTES: usize = 4 * 1024 * 1024;
pub const GPU_PREPARATION_CPU_BYTES: usize = 32 * 1024 * 1024;
pub const TUNNEL_GPU_BYTES: u64 = 8_388_600;
pub const CANOPY_GPU_BYTES: u64 = 4_160;
impl Prepared {
    pub fn validate_tunnels(encoded: &[Vec<u8>; 2]) -> Result<()> {
        let profiles = [
            (
                19188,
                crate::canonical_hash::digest(
                    b"51f819bd44431aeca9288899407eb45eb1e4416e9bbec7f5a6418de7187687e0",
                ),
            ),
            (
                22224,
                crate::canonical_hash::digest(
                    b"d6d474d599901b324a88490d9f202074e7b69fbdf8879a40422948d0228f9510",
                ),
            ),
        ];
        for (bytes, (size, hash)) in encoded.iter().zip(profiles) {
            ensure!(
                bytes.len() == size && crate::canonical_hash::sha256(bytes) == hash,
                "portable canonical Source tunnel input"
            );
        }
        Ok(())
    }

    /// Sequential decode keeps the full144-layer atlas and preceding actual
    /// retained inputs inside the caller's single prepaid cold envelope.
    pub async fn fetch(assets: &impl AssetSource, max_dimension: u32) -> Result<Self> {
        crate::facade_atlas::CanonicalFacadeAtlas::validate_source_preparation()?;
        let sky = crate::sky_admission::CanonicalSkyTextures::decode(
            &assets.read("cloud-bank.webp").await?,
            max_dimension,
        )?;
        let plaster = crate::building_plaster_base::CanonicalPlasterBase::decode(
            &assets.read("street-plaster.webp").await?,
            max_dimension,
        )?;
        let atlas = crate::facade_atlas::CanonicalFacadeAtlas::decode_source(
            &assets.read("facades.webp").await?,
            &assets.read("facades-mask.webp").await?,
        )?;
        let displays = crate::display_textures::CanonicalDisplayTextures::decode(
            &assets.read("shop-displays.webp").await?,
            &assets.read("reflections.webp").await?,
            max_dimension,
        )?;
        let asphalt = crate::native_asphalt::assets::Prepared::decode(
            &assets.read("street-asphalt.webp").await?,
        )?;
        let pavement = crate::pavement_assets::Prepared::decode(
            &assets.read("street-mosaic.webp").await?,
            &assets.read("street-mosaic-relief.webp").await?,
        )?;
        let setts = crate::native_setts::assets::Prepared::decode(
            &assets.read("street-setts.webp").await?,
        )?;
        // Last: authenticated passage finishes fit below the earlier facade decode
        // peak, with every preceding family's pixels still retained and paid.
        let passages = crate::native_passages::assets::Prepared::decode(
            &assets.read("passage-finishes.webp").await?,
        )?;
        Ok(Self {
            sky,
            plaster,
            displays,
            atlas,
            asphalt,
            pavement,
            setts,
            passages,
        })
    }
    pub fn retained_bytes(&self) -> usize {
        std::mem::size_of::<Self>() + self.sky.retained_cpu_bytes()
            - std::mem::size_of_val(&self.sky)
            + self.plaster.retained_cpu_bytes()
            - std::mem::size_of_val(&self.plaster)
            + self.displays.retained_cpu_bytes()
            - std::mem::size_of_val(&self.displays)
            + self.atlas.retained_cpu_bytes()
            - std::mem::size_of_val(&self.atlas)
            + self.asphalt.retained_bytes()
            - std::mem::size_of_val(&self.asphalt)
            + self.pavement.retained_bytes()
            - std::mem::size_of_val(&self.pavement)
            + self.setts.retained_bytes()
            - std::mem::size_of_val(&self.setts)
            + self.passages.retained_bytes()
    }
    /// Actual canonical atlas/reader invoice plus preceding retained pixels;
    /// the historical256MiB atlas and384MiB worker categories stay unchanged.
    /// Every canonical input is authenticated before its decoder allocates.
    pub fn cold_bound() -> usize {
        crate::facade_atlas::CANONICAL_SOURCE_PREPARATION_BYTES
            + crate::sky_textures::BANK_BYTES
            + crate::building_plaster_base::BASE_BYTES
            // Decode stock after the atlas. Its decoder plus retained atlas
            // pixels fits inside the same sequential allocation.
    }
    /// Fixed material buffers/textures plus full atmosphere map allowance.
    /// Actual HDR target, foreground and page owners are charged separately.
    pub fn gpu_bound() -> u64 {
        crate::shared_lighting::LightingBytes::SOURCE.total()
            + crate::shared_atmosphere::AtmosphereBytes::SOURCE.total()
            + crate::building_plaster_base::MIP_BYTES
            + crate::native_stone::UNIFORM_BYTES
            + crate::native_stone::TAG_BYTES
            + crate::shop_signs::GPU_BYTES
            + crate::native_display::FRONT_BYTES
            + crate::native_display::LAYER_BYTES
            + crate::display_textures::GPU_TEXTURE_BYTES
            + crate::native_display::FRAME_UPLOAD_BYTES
            + crate::facade_atlas::GPU_BYTES
            + crate::facade_tables::TABLE_BYTES
            + crate::native_windows::FRAME_UPLOAD_BYTES
            + crate::native_asphalt::GPU_BYTES
            + crate::native_pavement::GPU_BYTES
            + crate::native_setts::GPU_BYTES
            + 48
            + crate::shelter_chips::BUFFER_BYTES
            + TUNNEL_GPU_BYTES
            + CANOPY_GPU_BYTES
            + crate::native_passages::assets::GPU_BYTES
            + crate::source_mirror::GROUND_RETAINED_BYTES
    }
    pub fn upload_overlap_bound() -> u64 {
        crate::facade_atlas::BASE_BYTES as u64
    }
}
