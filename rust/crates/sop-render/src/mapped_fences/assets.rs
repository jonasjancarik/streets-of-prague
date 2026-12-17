//! Canonical authored Source photographs and original Canvas atlas mip chains.
use crate::tunnel_materials::TextureChain;
use anyhow::{Result, ensure};
use sop_world::models::mapped_fences::{ATLASES, PreparedAtlases};
pub const FILES: [(&str, usize, &str, (u32, u32)); 3] = [
    (
        "street-fences.webp",
        180564,
        "c2b718ac12ac6aef203b60a87f8a8583e953e77ef33e7d6ed92779189aed2cb2",
        (768, 1536),
    ),
    (
        "hedge-face.webp",
        244302,
        "0982372c76341e33ea54522f3de16e66bc4ee65de03880bf5e201d7d2e38b654",
        (1024, 1024),
    ),
    (
        "hedge-leaves.webp",
        180532,
        "ca8bbe6aad7ebb5a7333e95db3f4bebd87ff225fdd96445e78380e234dbf8947",
        (768, 768),
    ),
];
pub struct Prepared {
    pub(super) chains: Vec<TextureChain>,
    pub gpu_bytes: u64,
}
impl Prepared {
    pub fn decode(files: [&[u8]; 3]) -> Result<Self> {
        let atlas = PreparedAtlases::prepare()?;
        let mut chains = Vec::new();
        chains.try_reserve_exact(8)?;
        for a in ATLASES {
            let p = atlas.picture(a);
            chains.push(TextureChain::from_rgba(
                p.width,
                p.height,
                atlas.rgba(a).to_vec(),
                1536,
            )?);
        }
        for (raw, (_, len, sha, size)) in files.into_iter().zip(FILES) {
            ensure!(
                raw.len() == len
                    && crate::canonical_hash::sha256(raw)
                        .iter()
                        .map(|b| format!("{b:02x}"))
                        .collect::<String>()
                        == sha,
                "mapped fence canonical photograph"
            );
            let chain = TextureChain::decode_webp(raw, 1536)?;
            ensure!(
                (chain.levels[0].width, chain.levels[0].height) == size,
                "mapped fence photograph dimensions"
            );
            chains.push(chain);
        }
        let gpu_bytes = chains.iter().map(|c| c.bytes() as u64).sum();
        ensure!(
            gpu_bytes <= 16 * 1024 * 1024,
            "mapped fence shared image cap"
        );
        Ok(Self { chains, gpu_bytes })
    }
    pub fn retained_bytes(&self) -> usize {
        std::mem::size_of::<Self>()
            + self.chains.capacity() * std::mem::size_of::<TextureChain>()
            + self
                .chains
                .iter()
                .map(|c| {
                    c.levels.capacity() * std::mem::size_of::<crate::tunnel_materials::MipLevel>()
                        + c.levels.iter().map(|p| p.rgba.capacity()).sum::<usize>()
                })
                .sum::<usize>()
    }
}
