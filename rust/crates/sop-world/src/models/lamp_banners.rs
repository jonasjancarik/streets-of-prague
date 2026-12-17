//! Authenticated actual Source banner geometry and whole CPU Canvas artwork.
//! No font/glyph library, map placements, runtime clock or physics authority.
use crate::asset_hash::sha256;
use anyhow::{Context as _, Result, ensure};
use std::{io::Read, mem::size_of};
#[path = "lamp_banners_descriptor.rs"]
mod descriptor;
const ENCODED: &[u8] = include_bytes!("../../../../assets/lamp-banners-v2.bin.gz");
pub const CAPACITY: usize = 4000;
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct Banner {
    pub matrix: u32,
    pub design: u8,
    pub part: u8,
}
const _: () = assert!(size_of::<Banner>() == 8);
pub const GEOMETRY_BYTES: usize = 4 * 408 * 44;
pub const WIDTH: u32 = 1024;
pub const HEIGHT: u32 = 750;
pub const PREPARATION_BYTES: usize = 12 * 1024 * 1024;
#[repr(C)]
#[derive(Clone, Copy, Debug, bytemuck::Pod, bytemuck::Zeroable)]
pub struct Vertex {
    pub position: [f32; 3],
    pub normal: [f32; 3],
    pub colour: [f32; 3],
    pub uv: [f32; 2],
}
const _: () = assert!(size_of::<Vertex>() == 44);
#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct Part {
    design: usize,
    vertices: usize,
    offset: usize,
    bytes: usize,
    bounds: [[f32; 3]; 2],
    sha256: String,
}
#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct Metadata {
    format: u32,
    source: std::collections::BTreeMap<String, String>,
    three: String,
    width: u32,
    height: u32,
    colour: String,
    flip_y: bool,
    anisotropy: u32,
    parts: Vec<Part>,
    rgba_offset: usize,
    rgba_bytes: usize,
    rgba_sha256: String,
}
pub struct Prepared {
    raw: Vec<u8>,
    rgba: std::ops::Range<usize>,
    vertices: Vec<Vertex>,
    bytes: usize,
}
impl Prepared {
    pub fn prepare() -> Result<Self> {
        Self::decode(ENCODED)
    }
    pub fn decode(encoded: &[u8]) -> Result<Self> {
        ensure!(
            encoded.len() == descriptor::ENCODED_BYTES
                && hex(&sha256(encoded)) == descriptor::ENCODED_HASH,
            "actual Source banner encoded identity"
        );
        ensure!(
            descriptor::RAW_BYTES + 1 + GEOMETRY_BYTES + encoded.len() + 65536 + 64 * 1024
                < PREPARATION_BYTES,
            "banner bounded cold decode envelope"
        );
        let mut raw = Vec::new();
        raw.try_reserve_exact(descriptor::RAW_BYTES + 1)?;
        ensure!(raw.capacity()==descriptor::RAW_BYTES+1,"banner exact raw capacity");
        flate2::read::GzDecoder::new(encoded)
            .take((descriptor::RAW_BYTES + 1) as u64)
            .read_to_end(&mut raw)?;
        ensure!(
            raw.len() == descriptor::RAW_BYTES
                && hex(&sha256(&raw)) == descriptor::RAW_HASH
                && &raw[..8] == b"SOPBNR02",
            "actual complete Source banner raw identity"
        );
        let n = u32::from_le_bytes(raw[8..12].try_into().unwrap()) as usize;
        ensure!(n <= 4096 && 12 + n <= raw.len(), "banner metadata bound");
        let m: Metadata = serde_json::from_slice(&raw[12..12 + n])?;
        ensure!(
            m.format == 2
                && m.three == "187"
                && m.source.len() == 2
                && m.source.values().all(|s| s.len() == 64)
                && m.width == WIDTH
                && m.height == HEIGHT
                && m.colour == "srgb"
                && m.flip_y
                && m.anisotropy == 8
                && m.parts.len() == 4
                && m.rgba_offset == GEOMETRY_BYTES
                && m.rgba_bytes == (3 * WIDTH * HEIGHT * 4) as usize
                && m.rgba_sha256 == descriptor::RGBA_HASH,
            "complete Source banner metadata recipe"
        );
        let start = 12 + n;
        let rgba = start + m.rgba_offset..raw.len();
        ensure!(
            rgba.len() == m.rgba_bytes
                && hex(&sha256(&raw[rgba.clone()])) == m.rgba_sha256
                && raw[rgba.clone()]
                    .as_chunks::<4>()
                    .0
                    .iter()
                    .all(|p| p[3] == 255),
            "complete opaque Source atlas"
        );
        let mut vertices = Vec::new();
        vertices.try_reserve_exact(4 * 408)?;
        ensure!(vertices.capacity()==4*408,"banner exact vertex capacity");
        for (design, part) in m.parts.iter().enumerate() {
            ensure!(
                part.design == design
                    && part.vertices == 408
                    && part.offset == design * 408 * 44
                    && part.bytes == 408 * 44
                    && part.bounds.iter().flatten().all(|n| n.is_finite()),
                "every Source banner part/order/bounds"
            );
            let bytes = raw
                .get(start + part.offset..start + part.offset + part.bytes)
                .context("complete banner geometry range")?;
            ensure!(
                hex(&sha256(bytes)) == part.sha256,
                "actual banner geometry identity"
            );
            for b in bytes.as_chunks::<44>().0 {
                let f = std::array::from_fn::<_, 11, _>(|i| {
                    f32::from_le_bytes(b[i * 4..i * 4 + 4].try_into().unwrap())
                });
                ensure!(
                    f.iter().all(|n| n.is_finite()),
                    "finite Source banner attributes"
                );
                vertices.push(Vertex {
                    position: f[..3].try_into().unwrap(),
                    normal: f[3..6].try_into().unwrap(),
                    colour: f[6..9].try_into().unwrap(),
                    uv: f[9..].try_into().unwrap(),
                });
            }
        }
        let bytes = size_of::<Self>() + raw.capacity() + vertices.capacity() * 44 + 32;
        ensure!(
            bytes < PREPARATION_BYTES,
            "retained banner model asset envelope"
        );
        Ok(Self {
            raw,
            rgba,
            vertices,
            bytes,
        })
    }
    pub fn vertices(&self) -> &[Vertex] {
        &self.vertices
    }
    pub fn rgba(&self) -> &[u8] {self.prints()[0]}
    pub fn prints(&self)->[&[u8];3]{
        let pixels=&self.raw[self.rgba.clone()];let size=(WIDTH*HEIGHT*4)as usize;
        std::array::from_fn(|i|&pixels[i*size..(i+1)*size])
    }
    pub fn retained_bytes(&self) -> usize {
        self.bytes
    }
    pub fn preparation_bytes() -> usize {
        descriptor::RAW_BYTES
            + 1
            + GEOMETRY_BYTES
            + ENCODED.len()
            + 65536
            + 64 * 1024
            + size_of::<Self>()
            + 32
    }
    pub fn encoded_sha256() -> &'static str {
        descriptor::ENCODED_HASH
    }
}
fn hex(b: &[u8; 32]) -> String {
    b.iter().map(|n| format!("{n:02x}")).collect()
}
/// Source lampBanners.bannerSeason, in the baked atlas order.
pub fn phase(day:f64)->usize{
    if day>=330.||day<=6.{2}else if (121.0..=273.0).contains(&day){0}else{1}
}
/// Source120m stretch/design policy. No new RNG or timer.
pub fn at(x: f64, y: f64) -> Option<u8> {
    if !x.is_finite() || !y.is_finite() {
        return None;
    }
    let i = (x / 120.).floor();
    let j = (y / 120.).floor();
    let h = |n: f64| {
        let s = (i * 127.1 + j * 311.7 + n * 74.7).sin() * 43758.5453;
        s - s.floor()
    };
    (h(1.) < 0.36).then(|| (h(2.) * 4.).floor() as u8)
}
pub fn texture_bytes() -> u64 {
    let (mut w, mut h) = (WIDTH, HEIGHT);
    let mut n = 0;
    loop {
        n += u64::from(w) * u64::from(h) * 4;
        if w == 1 && h == 1 {
            break;
        }
        w = (w / 2).max(1);
        h = (h / 2).max(1);
    }
    n
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn authentic_whole_banner_assets_and_lamp_policy() {
        let s = Prepared::prepare().unwrap();
        assert_eq!(s.vertices().len(), 1632);
        assert_eq!(s.rgba().len(), 3072000);
        assert_eq!([6.,7.,120.,121.,273.,274.,329.,330.].map(phase),[2,1,1,0,0,1,1,2]);
        assert_ne!(s.prints()[0],s.prints()[1]);assert_ne!(s.prints()[1],s.prints()[2]);
        assert_eq!(at(-4.8743920326, -186.678344727), None);
        assert_eq!(at(-9.3907289505, -89.384925842), Some(2));
        assert!(Prepared::decode(&ENCODED[..ENCODED.len() - 1]).is_err());
        eprintln!(
            "Source banners retained={} cold={} texture={} geometry={}",
            s.retained_bytes(),
            Prepared::preparation_bytes(),
            texture_bytes(),
            GEOMETRY_BYTES
        );
    }
}
