//! Canonical Source metro entrance geometry and independently compressed prints.
//! Decoding is cold/worker work. This module creates neither entrances nor rides.
use super::ModelIdentity;
use crate::{asset_hash::sha256, metro_markers::Catalogue};
use anyhow::{Context, Result, ensure};
use serde::Deserialize;
use std::{io::Read, mem::size_of, ops::Range, sync::Arc};
mod descriptor {
    include!("metro_markers_descriptor.rs");
}
mod rail_descriptor {
    include!("rail_markers_descriptor.rs");
}
mod december_rail {
    include!("rail_dec19_descriptor.rs");
    pub const CACHE: &[u8] = include_bytes!("../../../../assets/rail-markers-dec19.bin");
}
const RAIL_CACHE: &[u8] = include_bytes!("../../../../assets/rail-markers-v1.bin");
const CACHE: &[u8] = include_bytes!("../../../../assets/metro-markers-v1.bin");
pub const GENERIC_PRINTS: usize = 6;
pub const DETAIL_SLOTS: usize = 8;
pub const PRINT_LAYERS: usize = GENERIC_PRINTS + DETAIL_SLOTS;
pub const MAX_CPU_BYTES: usize = 40 * 1024 * 1024;
#[repr(C)]
#[derive(Clone, Copy, Debug, bytemuck::Pod, bytemuck::Zeroable)]
pub struct Vertex {
    pub position: [f32; 3],
    pub normal: [f32; 3],
    pub color: [f32; 3],
    pub uv: [f32; 2],
    pub role: u32,
}
#[derive(Deserialize)]
struct Image {
    width: u32,
    height: u32,
    offset: usize,
    bytes: usize,
    sha256: String,
}
#[derive(Deserialize)]
struct Generic {
    images: [usize; 2],
}
#[derive(Deserialize)]
struct Detail {
    station: usize,
    generic: usize,
    images: [usize; 2],
    icon: usize,
}
#[derive(Deserialize)]
struct Icon {
    image: usize,
}
#[derive(Deserialize)]
struct Span {
    first: u32,
    count: u32,
}
#[derive(Deserialize)]
struct Meta {
    version: u32,
    print_sha256: String,
    geometry_bytes: usize,
    vertices: usize,
    indices: usize,
    ranges: Vec<Span>,
    generic: Vec<Generic>,
    detail: Vec<Detail>,
    icons: Vec<Icon>,
    textures: Vec<Image>,
}
pub struct Texture {
    rgba: Vec<u8>,
    pub width: u32,
    pub height: u32,
}
impl Texture {
    pub fn rgba(&self) -> &[u8] {
        &self.rgba
    }
    pub fn mip_levels(&self) -> u32 {
        32 - self.width.max(self.height).leading_zeros()
    }
    pub fn gpu_bytes(&self) -> u64 {
        (0..self.mip_levels())
            .map(|l| u64::from((self.width >> l).max(1)) * u64::from((self.height >> l).max(1)) * 4)
            .sum()
    }
}
struct Picture {
    owner: ModelIdentity,
    station: Option<usize>,
    generic: usize,
    textures: [Texture; 2],
}
#[derive(Clone)]
pub struct Print(Arc<Picture>);
impl Print {
    /// Two canonical RGBA8 Canvas pixel payloads, excluding all slot/Arc headers.
    pub const fn pixel_bytes_bound()->usize{2*256*656*4}
    /// Two canonical RGBA8 Canvas images and their actual Arc payload/header.
    /// The caller also pays the existing zlib decoder's bounded cold scratch.
    pub const fn retained_bytes_bound()->usize{
        size_of::<Picture>()+2*size_of::<usize>()+Self::pixel_bytes_bound()
    }
    pub fn station(&self) -> Option<usize> {
        self.0.station
    }
    pub fn generic(&self) -> usize {
        self.0.generic
    }
    pub fn textures(&self) -> &[Texture; 2] {
        &self.0.textures
    }
    pub fn retained_bytes(&self) -> usize {
        size_of::<Picture>()
            + self
                .0
                .textures
                .iter()
                .map(|t| t.rgba.capacity())
                .sum::<usize>()
    }
}
struct Bank {
    cache: &'static [u8],
    identity: ModelIdentity,
    meta: Meta,
    payload: usize,
    vertices: Vec<Vertex>,
    indices: Vec<u32>,
    ranges: [Range<u32>; 4],
    generic: Vec<Print>,
    icons: Vec<Texture>,
}
#[derive(Clone)]
pub struct PreparedMetroMarkers(Arc<Bank>);
fn hash(text: &str) -> Result<[u8; 32]> {
    ensure!(text.len() == 64, "metro hash length");
    let mut out = [0; 32];
    for (i, v) in out.iter_mut().enumerate() {
        *v = u8::from_str_radix(&text[i * 2..i * 2 + 2], 16).context("metro SHA")?;
    }
    Ok(out)
}
fn decode(cache: &[u8], meta: &Meta, payload: usize, id: usize) -> Result<Texture> {
    let t = meta.textures.get(id).context("metro image id")?;
    ensure!(
        matches!((t.width, t.height), (256, 656) | (64, 64)),
        "metro image dimensions"
    );
    let start = payload
        .checked_add(t.offset)
        .context("metro image overflow")?;
    let end = start.checked_add(t.bytes).context("metro image overflow")?;
    let encoded = cache.get(start..end).context("metro image range")?;
    let size = t.width as usize * t.height as usize * 4;
    // The immutable encoded slice already implements BufRead. Keep the same
    // decoder/checks without read::ZlibDecoder's redundant32KiB input buffer.
    let mut decoder = flate2::bufread::ZlibDecoder::new(encoded);
    let mut rgba = vec![0; size];
    decoder.read_exact(&mut rgba)?;
    let mut extra = [0];
    ensure!(
        decoder.read(&mut extra)? == 0
            && decoder.total_in() == encoded.len() as u64
            && sha256(&rgba) == hash(&t.sha256)?,
        "metro image complete/hash"
    );
    Ok(Texture {
        rgba,
        width: t.width,
        height: t.height,
    })
}
fn picture(
    cache: &[u8],
    meta: &Meta,
    payload: usize,
    owner: ModelIdentity,
    station: Option<usize>,
    generic: usize,
    ids: [usize; 2],
) -> Result<Print> {
    Ok(Print(Arc::new(Picture {
        owner,
        station,
        generic,
        textures: [
            decode(cache, meta, payload, ids[0])?,
            decode(cache, meta, payload, ids[1])?,
        ],
    })))
}
impl PreparedMetroMarkers {
    pub fn canonical(catalogue: &Catalogue) -> Result<Self> {
        let (cache, cache_digest, print_digest, generics, icon_count) =
            if catalogue.print_hash() == december_rail::PRINT_SHA256 {
                (december_rail::CACHE, december_rail::CACHE_SHA256, december_rail::PRINT_SHA256, 18, 4)
            } else if catalogue.print_hash() == rail_descriptor::PRINT_SHA256 {
                (RAIL_CACHE, rail_descriptor::CACHE_SHA256, rail_descriptor::PRINT_SHA256, 18, 4)
            } else {
                (CACHE, descriptor::CACHE_SHA256, descriptor::PRINT_SHA256, GENERIC_PRINTS, 3)
            };
        ensure!(
            catalogue.print_hash() == print_digest,
            "metro catalogue print profile unavailable"
        );
        ensure!(
            cache.len() <= 4 * 1024 * 1024
                && cache.len() > 44
                && sha256(cache) == cache_digest
                && &cache[..8] == b"SOPMETR1",
            "metro canonical asset identity"
        );
        let n = u32::from_le_bytes(cache[8..12].try_into().unwrap()) as usize;
        ensure!(
            n <= 256 * 1024 && 12 + n < cache.len() - 32,
            "metro metadata bounds"
        );
        ensure!(
            sha256(&cache[..cache.len() - 32]) == cache[cache.len() - 32..],
            "metro payload hash"
        );
        let meta: Meta = serde_json::from_slice(&cache[12..12 + n])?;
        ensure!(
            meta.version == 1
                && hash(&meta.print_sha256)? == catalogue.print_hash()
                && meta.vertices == 532
                && meta.indices == 918
                && meta.geometry_bytes == 29208
                && meta.ranges.len() == 4
                && meta.generic.len() == generics
                && meta.detail.len() == catalogue.stations().len()
                && meta.icons.len() == icon_count
                && meta.textures.len() == 2 * (generics + meta.detail.len()) + icon_count,
            "metro canonical source counts"
        );
        let payload = 12 + n;
        let geometry = &cache[payload..payload + meta.geometry_bytes];
        let split = meta.vertices * 48;
        let vertices: Vec<Vertex> = geometry[..split]
            .as_chunks::<48>()
            .0
            .iter()
            .map(|p| bytemuck::pod_read_unaligned(p))
            .collect();
        let indices: Vec<u32> = geometry[split..]
            .as_chunks::<4>()
            .0
            .iter()
            .map(|p| u32::from_le_bytes(*p))
            .collect();
        ensure!(
            vertices.iter().all(|v| v
                .position
                .into_iter()
                .chain(v.normal)
                .chain(v.color)
                .chain(v.uv)
                .all(f32::is_finite)
                && v.role < 4)
                && indices.iter().all(|&i| (i as usize) < vertices.len()),
            "metro finite/index geometry"
        );
        let mut end = 0;
        let mut ranges = std::array::from_fn(|_| 0..0);
        for (i, r) in meta.ranges.iter().enumerate() {
            ensure!(
                r.first == end && r.count > 0 && r.count % 3 == 0,
                "metro part spans"
            );
            end = r.first.checked_add(r.count).context("metro span")?;
            ranges[i] = r.first..end;
        }
        ensure!(end == indices.len() as u32, "metro complete parts");
        let identity = ModelIdentity(Arc::new(()));
        let generic = meta
            .generic
            .iter()
            .enumerate()
            .map(|(i, g)| picture(cache, &meta, payload, identity.clone(), None, i, g.images))
            .collect::<Result<Vec<_>>>()?;
        let icons = meta
            .icons
            .iter()
            .map(|i| decode(cache, &meta, payload, i.image))
            .collect::<Result<Vec<_>>>()?;
        for (i, d) in meta.detail.iter().enumerate() {
            ensure!(
                d.station == i && d.generic < generics && d.icon < icon_count,
                "metro station mapping"
            );
        }
        let out = Self(Arc::new(Bank {
            cache,
            identity,
            meta,
            payload,
            vertices,
            indices,
            ranges,
            generic,
            icons,
        }));
        ensure!(
            out.retained_bytes() + DETAIL_SLOTS * (256 * 656 * 8 + 256) < MAX_CPU_BYTES,
            "metro retained decoding cap"
        );
        Ok(out)
    }
    pub fn check_catalogue(&self, catalogue: &Catalogue) -> Result<()> {
        ensure!(
            catalogue.print_hash() == hash(&self.0.meta.print_sha256)?,
            "metro catalogue mismatch"
        );
        Ok(())
    }
    pub fn station_print(&self, station: usize) -> Result<Print> {
        let d = self
            .0
            .meta
            .detail
            .get(station)
            .context("metro station id")?;
        picture(
            self.0.cache,
            &self.0.meta,
            self.0.payload,
            self.identity(),
            Some(station),
            d.generic,
            d.images,
        )
    }
    pub fn generic_for(&self, station: usize) -> Result<usize> {
        Ok(self
            .0
            .meta
            .detail
            .get(station)
            .context("metro station")?
            .generic)
    }
    pub fn icon_for(&self, station: usize) -> Result<usize> {
        Ok(self
            .0
            .meta
            .detail
            .get(station)
            .context("metro station")?
            .icon)
    }
    pub fn generic(&self) -> &[Print] {
        &self.0.generic
    }
    pub fn icons(&self) -> &[Texture] {
        &self.0.icons
    }
    pub fn vertices(&self) -> &[Vertex] {
        &self.0.vertices
    }
    pub fn indices(&self) -> &[u32] {
        &self.0.indices
    }
    pub fn ranges(&self) -> &[Range<u32>; 4] {
        &self.0.ranges
    }
    pub fn identity(&self) -> ModelIdentity {
        self.0.identity.clone()
    }
    pub fn owns(&self, id: &ModelIdentity) -> bool {
        self.0.identity.same_asset(id)
    }
    pub fn owns_print(&self, p: &Print) -> bool {
        self.owns(&p.0.owner)
    }
    pub fn retained_bytes(&self) -> usize {
        size_of::<Bank>()
            + 16
            + self.0.cache.len()
            + self.0.meta.print_sha256.capacity()
            + self.0.vertices.capacity() * 48
            + self.0.indices.capacity() * 4
            + self
                .0
                .generic
                .iter()
                .map(Print::retained_bytes)
                .sum::<usize>()
            + self
                .0
                .icons
                .iter()
                .map(|t| t.rgba.capacity())
                .sum::<usize>()
            + self.0.meta.textures.capacity() * size_of::<Image>()
            + self
                .0
                .meta
                .textures
                .iter()
                .map(|i| i.sha256.capacity())
                .sum::<usize>()
            + self.0.meta.detail.capacity() * size_of::<Detail>()
            + self.0.meta.generic.capacity() * size_of::<Generic>()
            + self.0.meta.icons.capacity() * size_of::<Icon>()
            + self.0.meta.ranges.capacity() * size_of::<Span>()
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn authentic_geometry_prints_and_lazy_station_owner() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../../public/data/centrum_now");
        let index = Arc::new(
            crate::MapIndex::decode(&std::fs::read(root.join("index.json")).unwrap()).unwrap(),
        );
        let catalogue =
            Catalogue::decode(index, &std::fs::read(root.join("metro.json")).unwrap()).unwrap();
        let p = PreparedMetroMarkers::canonical(&catalogue).unwrap();
        assert_eq!(p.vertices().len(), 532);
        assert_eq!(p.indices().len(), 918);
        let y = p
            .vertices()
            .iter()
            .map(|v| v.position[1])
            .fold(f32::NEG_INFINITY, f32::max);
        assert!((y - 3.261).abs() < 0.00001);
        for i in 0..catalogue.stations().len() {
            let picture = p.station_print(i).unwrap();
            assert_eq!(picture.station(), Some(i));
            assert!(p.owns_print(&picture));
            assert!(
                picture
                    .textures()
                    .iter()
                    .all(|t| t.rgba().len() == 256 * 656 * 4)
            );
        }
        let other = PreparedMetroMarkers::canonical(&catalogue).unwrap();
        assert!(!other.owns(&p.identity()));
        assert!(p.retained_bytes() < 9 * 1024 * 1024);
        assert!(p.station_print(999).is_err());
    }
}
