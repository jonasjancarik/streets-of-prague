//! Canonical Source stonesData/stonesTexture, worker-only preparation.
use crate::asset_hash::sha256;
use anyhow::{Result, ensure};
use std::{io::Read, mem::size_of};
mod descriptor {
    include!("pavement_stones_descriptor.rs");
}
pub use descriptor::{CACHE_SHA256, PRODUCER_SHA256, SOURCE_SHA256};
const STONES: &[u8] = include_bytes!("../../../../assets/pavement-stones-v1.bin");
pub const WIDTH: u32 = 1024;
pub const BASE_BYTES: usize = 4 * 1024 * 1024;
pub struct Prepared {
    rgba: Vec<u8>,
}
impl Prepared {
    pub fn embedded() -> Result<Self> {
        ensure!(
            STONES.len() <= 2 * 1024 * 1024 && sha256(STONES) == CACHE_SHA256,
            "canonical Source pavement stones hash/cap"
        );
        let end = STONES.len() - 32;
        let n = u32::from_le_bytes(STONES[8..12].try_into()?) as usize;
        ensure!(
            &STONES[..8] == b"SOPMOSA1"
                && n <= 4096
                && 12 + n < end
                && sha256(&STONES[..end]) == STONES[end..],
            "Source pavement stones framing"
        );
        let meta: serde_json::Value = serde_json::from_slice(&STONES[12..12 + n])?;
        ensure!(
            meta["version"] == 1
                && meta["width"] == WIDTH
                && meta["height"] == WIDTH
                && meta["channels"] == 4
                && meta["metres"] == 2
                && meta["scale"] == 1.25
                && meta["anisotropy"] == 8
                && meta["flip_y"] == false
                && meta["colour"] == ""
                && meta["encoded_bytes"] == end - 12 - n,
            "Source pavement stones profile"
        );
        let mut d = flate2::read::ZlibDecoder::new(&STONES[12 + n..end]);
        let mut rgba = Vec::new();
        rgba.try_reserve_exact(BASE_BYTES)?;
        rgba.resize(BASE_BYTES, 0);
        d.read_exact(&mut rgba)?;
        ensure!(
            d.read(&mut [0])? == 0
                && d.total_in() as usize == end - 12 - n
                && sha256(&rgba) == descriptor::RAW_SHA256,
            "complete Source pavement stones pixels"
        );
        drop(d);
        drop(meta);
        Ok(Self { rgba })
    }
    pub fn rgba(&self) -> &[u8] {
        &self.rgba
    }
    pub fn retained_bytes(&self) -> usize {
        size_of::<Self>() + self.rgba.capacity()
    }
}
