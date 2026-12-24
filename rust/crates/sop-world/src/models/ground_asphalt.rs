//! Genuine Source asphalt scan and canonical Source GRIT; worker-only preparation.
use crate::asset_hash::sha256;
use anyhow::{Result, ensure};
use std::{io::Read, mem::size_of};
mod descriptor {
    include!("ground_grit_descriptor.rs");
}
pub use descriptor::{CACHE_SHA256 as GRIT_SHA256, PRODUCER_SHA256, SOURCE_SHA256};
const GRIT: &[u8] = include_bytes!("../../../../assets/ground-grit-v1.bin");
pub const WIDTH: u32 = 1024;
pub const LEVELS: u32 = 11;
pub const SCAN_ENCODED_BYTES: usize = 479190;
pub const SCAN_SHA256: [u8; 32] = [
    0xca, 0xf2, 0xdb, 0xab, 0xd1, 0x05, 0xca, 0x20, 0x94, 0x6e, 0xa8, 0xeb, 0x4d, 0x0a, 0x42, 0x0c,
    0x81, 0xda, 0x8b, 0xed, 0x70, 0xb6, 0x9d, 0x3d, 0x10, 0x0c, 0xe1, 0xe9, 0x3a, 0xc1, 0xef, 0x30,
];
pub const SCAN_BYTES: usize = 1024 * 1024 * 4;
pub const GRIT_BYTES: usize = 1024 * 1024 * 2;
/// Two sheets of four channels: the lawn (sop-render native_asphalt/assets.rs) shares them.
pub const GPU_BYTES: u64 = 11184808;
/// Initial explicit envelope; actual requested-allocation test authenticates this profile.
pub const PREPARATION_BYTES: usize = 14 * 1024 * 1024;
pub struct Prepared {
    grit: Vec<u8>,
}
impl Prepared {
    pub fn embedded() -> Result<Self> {
        ensure!(
            GRIT.len() <= 2 * 1024 * 1024 && sha256(GRIT) == GRIT_SHA256,
            "canonical Source GRIT hash/cap"
        );
        let end = GRIT.len() - 32;
        let n = u32::from_le_bytes(GRIT[8..12].try_into()?) as usize;
        ensure!(
            &GRIT[..8] == b"SOPGRIT1"
                && n <= 4096
                && 12 + n < end
                && sha256(&GRIT[..end]) == GRIT[end..],
            "Source GRIT framing"
        );
        let meta: serde_json::Value = serde_json::from_slice(&GRIT[12..12 + n])?;
        ensure!(
            meta["version"] == 1
                && meta["width"] == WIDTH
                && meta["height"] == WIDTH
                && meta["channels"] == 2
                && meta["metres"] == 512
                && meta["flip_y"] == false
                && meta["colour"] == ""
                && meta["encoded_bytes"] == end - 12 - n,
            "Source GRIT profile"
        );
        let mut d = flate2::read::ZlibDecoder::new(&GRIT[12 + n..end]);
        let mut grit = Vec::new();
        grit.try_reserve_exact(GRIT_BYTES)?;
        grit.resize(GRIT_BYTES, 0);
        d.read_exact(&mut grit)?;
        ensure!(
            d.read(&mut [0])? == 0
                && d.total_in() as usize == end - 12 - n
                && sha256(&grit) == descriptor::RAW_SHA256,
            "complete Source GRIT pixels"
        );
        drop(d);
        drop(meta);
        Ok(Self { grit })
    }
    pub fn grit(&self) -> &[u8] {
        &self.grit
    }
    pub fn retained_bytes(&self) -> usize {
        size_of::<Self>() + self.grit.capacity()
    }
}
