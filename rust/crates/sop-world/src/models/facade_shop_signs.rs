//! Canonical Source shopLetters canvas, cold worker decode only.
use crate::asset_hash::sha256;
use anyhow::{Result, ensure};
use serde::Deserialize;
use std::{io::Read, mem::size_of};
mod descriptor {
    include!("shop_signs_descriptor.rs");
}
pub use descriptor::{CACHE_SHA256, SOURCE_SHA256, WORDS};
const CACHE: &[u8] = include_bytes!("../../../../assets/facade-shop-signs-v1.bin");
pub const WIDTH: u32 = 512;
pub const HEIGHT: u32 = 2048;
pub const LEVELS: u32 = 12;
pub const BASE_BYTES: usize = 4194304;
pub const GPU_BYTES: u64 = 5592412;
pub const PREPARATION_BYTES: usize = 10 * 1024 * 1024;
#[derive(Deserialize)]
struct Meta {
    version: u32,
    width: u32,
    height: u32,
    words: Vec<String>,
    colour: String,
    flip: bool,
    premultiply: bool,
    anisotropy: u32,
    encoded_bytes: usize,
}
pub struct PreparedShopSigns {
    rgba: Vec<u8>,
}
impl PreparedShopSigns {
    pub fn encoded() -> &'static [u8] {
        CACHE
    }
    pub fn embedded() -> Result<Self> {
        Self::decode(CACHE)
    }
    pub fn decode(bytes: &[u8]) -> Result<Self> {
        ensure!(
            bytes.len() <= 256 * 1024 && bytes.len() >= 44 && sha256(bytes) == CACHE_SHA256,
            "canonical shop sign length/hash"
        );
        let end = bytes.len() - 32;
        ensure!(
            &bytes[..8] == b"SOPSIGN1" && sha256(&bytes[..end]) == bytes[end..],
            "shop sign header/checksum"
        );
        let len = u32::from_le_bytes(bytes[8..12].try_into()?) as usize;
        ensure!(len <= 16384 && 12 + len <= end, "shop sign metadata bounds");
        ensure!(
            BASE_BYTES + bytes.len() + len <= PREPARATION_BYTES,
            "shop sign cold buffer cap"
        );
        let meta: Meta = serde_json::from_slice(&bytes[12..12 + len])?;
        ensure!(
            meta.version == 1
                && meta.width == WIDTH
                && meta.height == HEIGHT
                && meta.words.len() == 32
                && meta.words.iter().zip(WORDS).all(|(a, b)| a == b)
                && meta.colour.is_empty()
                && meta.flip
                && !meta.premultiply
                && meta.anisotropy == 4
                && meta.encoded_bytes == end - 12 - len,
            "shop sign source profile"
        );
        let encoded = &bytes[12 + len..end];
        let mut d = flate2::read::ZlibDecoder::new(encoded);
        let mut rgba = Vec::new();
        rgba.try_reserve_exact(BASE_BYTES)?;
        rgba.resize(BASE_BYTES, 0);
        d.read_exact(&mut rgba)?;
        ensure!(
            d.read(&mut [0u8; 1])? == 0
                && d.total_in() as usize == encoded.len()
                && sha256(&rgba) == descriptor::RGBA_SHA256,
            "shop sign complete source pixels"
        );
        Ok(Self { rgba })
    }
    pub fn rgba(&self) -> &[u8] {
        &self.rgba
    }
    pub fn retained_cpu_bytes(&self) -> usize {
        size_of::<Self>() + self.rgba.capacity()
    }
}
