//! The unchanged Source lawn photograph; one shared retained mip chain.
use crate::tunnel_materials::TextureChain;
use anyhow::{Result, ensure};
pub const FILE: &str = "grass-blades.webp";
pub const ENCODED: usize = 229754;
pub const MIP_BYTES: usize = 2796204;
// 16MiB prepaid cold ceiling includes encoded input, pinned WebP scratch,
// RGBA conversion, retained complete mip chain and shader/handle metadata.
pub const COLD_CPU_BYTES: usize = 16 * 1024 * 1024;
pub struct Prepared {
    pub(super) chain: TextureChain,
}
impl Prepared {
    pub fn decode(raw: &[u8]) -> Result<Self> {
        ensure!(
            raw.len() == ENCODED
                && crate::canonical_hash::sha256(raw)
                    == [
                        0xa7, 0x76, 0xc9, 0x16, 0xde, 0x5b, 0x5e, 0x31, 0x32, 0x16, 0x44, 0x35,
                        0xec, 0xfd, 0xb4, 0x49, 0xf3, 0x50, 0xdc, 0xc3, 0x29, 0x5b, 0xe7, 0xf4,
                        0xb2, 0xc5, 0x4b, 0xf5, 0xe4, 0x75, 0xed, 0x2b
                    ],
            "Source grass photograph authentication"
        );
        let chain = TextureChain::decode_webp(raw, 1024)?;
        ensure!(
            chain.levels[0].width == 1024
                && chain.levels[0].height == 512
                && chain.bytes() == MIP_BYTES,
            "Source grass photograph/mips"
        );
        Ok(Self { chain })
    }
    pub fn retained_bytes(&self) -> usize {
        std::mem::size_of::<Self>()
            + self.chain.levels.capacity()
                * std::mem::size_of::<crate::tunnel_materials::MipLevel>()
            + self
                .chain
                .levels
                .iter()
                .map(|p| p.rgba.capacity())
                .sum::<usize>()
    }
}
