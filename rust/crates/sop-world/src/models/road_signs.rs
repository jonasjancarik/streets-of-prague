//! Authenticated original Source whole-Canvas sign art. The live catalogue
//! keeps its own original prefix/order/cutoff; only GPU UVs use the bank cells.
use crate::asset_hash::sha256;
use anyhow::{Context, Result, ensure};
use flate2::bufread::GzDecoder;
use serde::Deserialize;
use std::{io::Read, mem::size_of, sync::Arc};
mod survey {
    include!("road_signs_survey.rs");
}
mod descriptor {
    include!("road_signs_descriptor.rs");
}
static META: &[u8] = include_bytes!("../../../../assets/road-signs-v1.json.gz");
static PIXELS: &[u8] = include_bytes!("../../../../assets/road-sign-pixels-v1.bin");
const META_LIMIT: usize = 8 * 1024 * 1024;
const IMAGE_LIMIT: usize = 32 * 1024 * 1024;
pub const COLD_METADATA_BYTES: usize = 32 * 1024 * 1024;
pub const COLD_IMAGE_BYTES: usize = IMAGE_LIMIT + 256 * 1024;
#[derive(Deserialize)]
struct Metadata {
    format: String,
    pixels_sha256: String,
    pixels_bytes: usize,
    images: Vec<ImageRecipe>,
    maps: Vec<MapRecipe>,
}
#[derive(Deserialize)]
struct ImageRecipe {
    kind: String,
    width: usize,
    height: usize,
    offset: usize,
    encoded: usize,
    bytes: usize,
    sha256: String,
}
#[derive(Deserialize)]
struct DirectionRecipe {
    ids: Vec<u32>,
    faces: usize,
    image: usize,
}
#[derive(Deserialize)]
struct MapRecipe {
    area: String,
    source: String,
    index: String,
    original_names: usize,
    names: Vec<String>,
    cols: usize,
    base: usize,
    emissive: usize,
    directions: Vec<DirectionRecipe>,
}
fn hash(text: &str) -> Result<[u8; 32]> {
    ensure!(text.len() == 64, "sign bank digest length");
    let mut out = [0; 32];
    for (i, p) in text.as_bytes().as_chunks::<2>().0.iter().enumerate() {
        let digit = |b: u8| match b {
            b'0'..=b'9' => Some(b - b'0'),
            b'a'..=b'f' => Some(b - b'a' + 10),
            _ => None,
        };
        out[i] = 16 * digit(p[0]).context("sign bank digest digit")?
            + digit(p[1]).context("sign bank digest digit")?;
    }
    Ok(out)
}
/// Cold metadata is decoded once per actual map-source owner, not each tile.
/// Encoded bytes, every String/Vec capacity and each escaping Arc remain charged.
pub struct Bank {
    data: Metadata,
    retained: usize,
}
pub struct Map {
    source: [u8; 32],
    bank: Arc<Bank>,
    ordinal: usize,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Role {
    Base,
    Emissive,
    Direction,
}
pub struct Image {
    pub role: Role,
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
}
impl Image {
    pub fn retained_bytes(&self) -> usize {
        size_of::<Self>() + self.rgba.capacity()
    }
    pub fn gpu_bytes(&self) -> u64 {
        (0..32 - self.width.max(self.height).leading_zeros())
            .map(|l| u64::from((self.width >> l).max(1)) * u64::from((self.height >> l).max(1)) * 4)
            .sum()
    }
}
impl Bank {
    pub fn decode(available: usize, cancel: &dyn Fn() -> bool) -> Result<Arc<Self>> {
        ensure!(
            available >= COLD_METADATA_BYTES && !cancel(),
            "sign bank prepaid cold metadata/cancel"
        );
        ensure!(
            META.len() <= 1024 * 1024 && PIXELS.len() <= 32 * 1024 * 1024,
            "sign encoded bank bounds"
        );
        ensure!(
            sha256(META) == descriptor::META_SHA && sha256(PIXELS) == descriptor::PIXELS_SHA,
            "sign immutable encoded bank identity"
        );
        let mut decoder = GzDecoder::new(META);
        let mut raw = Vec::new();
        decoder
            .by_ref()
            .take((META_LIMIT + 1) as u64)
            .read_to_end(&mut raw)?;
        ensure!(
            raw.len() <= META_LIMIT && decoder.get_ref().is_empty() && !cancel(),
            "sign metadata inflate/EOF/cancel"
        );
        let data: Metadata = serde_json::from_slice(&raw)?;
        ensure!(
            data.format == "SourceRoadSigns1" && data.maps.len() == 3 && data.images.len() <= 4096,
            "sign bank format/count"
        );
        ensure!(
            data.pixels_bytes == PIXELS.len()
                && hash(&data.pixels_sha256)? == descriptor::PIXELS_SHA,
            "sign bank pixel owner"
        );
        let mut end = 0;
        for i in &data.images {
            ensure!(!cancel(), "sign bank cancelled");
            ensure!(
                i.width > 0
                    && i.height > 0
                    && i.width <= 4096
                    && i.height <= 4096
                    && i.width.checked_mul(i.height).and_then(|n| n.checked_mul(4))
                        == Some(i.bytes)
                    && i.bytes <= IMAGE_LIMIT,
                "sign image dimensions before allocation"
            );
            ensure!(
                i.offset == end && i.encoded > 0,
                "sign image contiguous ownership"
            );
            end = end
                .checked_add(i.encoded)
                .context("sign image range overflow")?;
            ensure!(end <= PIXELS.len(), "sign image range");
            hash(&i.sha256)?;
            ensure!(
                ["base", "emissive", "direction"].contains(&i.kind.as_str()),
                "sign image original role"
            );
        }
        ensure!(end == PIXELS.len(), "sign whole pixel bank coverage");
        for m in &data.maps {
            ensure!(
                m.cols > 0
                    && m.cols <= 32
                    && m.original_names <= m.names.len()
                    && m.names.len() + 1 < m.cols * m.cols
                    && m.names.len() <= 4096
                    && m.names.iter().all(|n| n.len() <= 4096),
                "sign fixed catalogue bounds"
            );
            hash(&m.source)?;
            hash(&m.index)?;
            let base = data.images.get(m.base).context("sign base recipe")?;
            let emissive = data
                .images
                .get(m.emissive)
                .context("sign emissive recipe")?;
            ensure!(
                base.kind == "base"
                    && emissive.kind == "emissive"
                    && base.width == m.cols * 128
                    && base.height == base.width
                    && emissive.width == base.width
                    && emissive.height == base.height,
                "sign original whole traffic atlases"
            );
            ensure!(m.directions.len() <= 16384, "sign direction recipes");
            for d in &m.directions {
                ensure!(
                    !d.ids.is_empty()
                        && d.ids.len() <= 16384
                        && d.ids.windows(2).all(|p| p[0] < p[1]),
                    "sign original ordered direction subset"
                );
                ensure!(
                    data.images
                        .get(d.image)
                        .is_some_and(|i| i.kind == "direction" && i.width == 1024)
                        && d.faces <= 131072,
                    "sign direction image/layout"
                );
            }
        }
        let retained = size_of::<Self>()
            + META.len()
            + PIXELS.len()
            + data.format.capacity()
            + data.pixels_sha256.capacity()
            + data.images.capacity() * size_of::<ImageRecipe>()
            + data
                .images
                .iter()
                .map(|i| i.kind.capacity() + i.sha256.capacity())
                .sum::<usize>()
            + data.maps.capacity() * size_of::<MapRecipe>()
            + data
                .maps
                .iter()
                .map(|m| {
                    m.area.capacity()
                        + m.source.capacity()
                        + m.index.capacity()
                        + m.names.capacity() * size_of::<String>()
                        + m.names.iter().map(String::capacity).sum::<usize>()
                        + m.directions.capacity() * size_of::<DirectionRecipe>()
                        + m.directions
                            .iter()
                            .map(|d| d.ids.capacity() * 4)
                            .sum::<usize>()
                })
                .sum::<usize>();
        ensure!(
            retained + raw.capacity() + 256 * 1024 <= available,
            "sign actual metadata overlap charge"
        );
        Ok(Arc::new(Self { data, retained }))
    }
    pub fn retained_bytes(&self) -> usize {
        self.retained
    }
    pub fn for_source(
        self: &Arc<Self>,
        source: [u8; 32],
        index: [u8; 32],
        catalogue: &crate::sign_placement::Catalogue,
    ) -> Result<Arc<Map>> {
        let art = if source == survey::SURVEY { survey::ART } else { source };
        let ordinal = self
            .data
            .maps
            .iter()
            .position(|m| hash(&m.source).ok() == Some(art))
            .context("actual traffic-sign source has no production art bank")?;
        let m = &self.data.maps[ordinal];
        ensure!(
            (hash(&m.index)? == index || (source == survey::SURVEY && [super::BETA_INDEX,super::DEC19_INDEX,super::DEC23_INDEX].contains(&index)))
                && m.original_names == catalogue.names().len()
                && m.names[..m.original_names] == *catalogue.names()
                && m.cols == catalogue.cols(),
            "sign bank original catalogue prefix/columns mismatch"
        );
        Ok(Arc::new(Map {
            source,
            bank: self.clone(),
            ordinal,
        }))
    }
}
impl Map {
    pub fn source_digest(&self) -> [u8; 32] {
        self.source
    }
    pub fn area(&self) -> &str {
        &self.bank.data.maps[self.ordinal].area
    }
    pub fn cols(&self) -> usize {
        self.bank.data.maps[self.ordinal].cols
    }
    pub fn names(&self) -> &[String] {
        &self.bank.data.maps[self.ordinal].names
    }
    pub fn retained_bytes(&self) -> usize {
        size_of::<Self>() + 2 * size_of::<usize>() + self.bank.retained_bytes()
    }
    /// Original source-index order stays live. This mapping changes only which
    /// authentic whole-bank cell the GPU samples; no cell is approximated.
    pub fn mapping(
        &self,
        live: &crate::sign_placement::Catalogue,
        available: usize,
    ) -> Result<Vec<u32>> {
        let m = &self.bank.data.maps[self.ordinal];
        ensure!(
            live.cols() == m.cols && live.names().len() + 1 < m.cols * m.cols,
            "sign live fixed columns/cutoff"
        );
        ensure!(
            (live.names().len() + 1) * 4 + size_of::<Vec<u32>>() <= available,
            "sign UV mapping prepayment"
        );
        let mut out = Vec::new();
        out.try_reserve_exact(live.names().len() + 1)?;
        out.push(0);
        for name in live.names() {
            out.push(u32::try_from(
                m.names
                    .iter()
                    .position(|n| n == name)
                    .context("actual live sign name missing authentic bank artwork")?
                    + 1,
            )?);
        }
        Ok(out)
    }
    pub fn remap_uv(&self, uv: [f32; 2], mapping: &[u32]) -> Result<[f32; 2]> {
        ensure!(
            uv.into_iter()
                .all(|v| v.is_finite() && (0. ..=1.).contains(&v)),
            "sign finite original UV"
        );
        let cols = self.cols() as f64;
        let x = f64::from(uv[0]) * cols;
        let y = (1. - f64::from(uv[1])) * cols;
        let (cx, cy) = (x.floor(), y.floor());
        ensure!(
            cx >= 0. && cy >= 0. && cx < cols && cy < cols,
            "sign original cell UV extent"
        );
        let cell = mapping
            .get(cy as usize * self.cols() + cx as usize)
            .context("sign original UV points beyond live catalogue")?;
        Ok([
            ((f64::from(*cell) % cols + x - cx) / cols) as f32,
            (1. - ((f64::from(*cell) / cols).floor() + y - cy) / cols) as f32,
        ])
    }
    pub fn image_bound(&self, role: Role, ids: &[u32]) -> Result<Option<(u32, u32, usize)>> {
        let Some(i) = self.recipe(role, ids)? else {
            return Ok(None);
        };
        Ok(Some((
            i.width as u32,
            i.height as u32,
            size_of::<Image>() + i.bytes,
        )))
    }
    fn recipe(&self, role: Role, ids: &[u32]) -> Result<Option<&ImageRecipe>> {
        let m = &self.bank.data.maps[self.ordinal];
        let i = match role {
            Role::Base => m.base,
            Role::Emissive => m.emissive,
            Role::Direction => {
                if ids.is_empty() {
                    return Ok(None);
                }
                m.directions
                    .iter()
                    .find(|r| r.ids == ids)
                    .context("actual direction subset missing original full-layout atlas")?
                    .image
            }
        };
        Ok(Some(&self.bank.data.images[i]))
    }
    pub fn image(
        &self,
        role: Role,
        ids: &[u32],
        available: usize,
        cancel: &dyn Fn() -> bool,
    ) -> Result<Option<Image>> {
        let Some(r) = self.recipe(role, ids)? else {
            return Ok(None);
        };
        ensure!(
            r.bytes + size_of::<Image>() + 256 * 1024 <= available && !cancel(),
            "sign image actual prepaid decode/cancel"
        );
        let encoded = &PIXELS[r.offset..r.offset + r.encoded];
        let mut decoder = GzDecoder::new(encoded);
        let mut rgba = Vec::new();
        rgba.try_reserve_exact(r.bytes)?;
        let mut chunk = [0; 16384];
        loop {
            ensure!(!cancel(), "sign image cancelled during inflate");
            let n = decoder.read(&mut chunk)?;
            if n == 0 {
                break;
            }
            ensure!(rgba.len() + n <= r.bytes, "sign exact image inflate bound");
            rgba.extend_from_slice(&chunk[..n]);
        }
        ensure!(
            rgba.len() == r.bytes
                && decoder.get_ref().is_empty()
                && sha256(&rgba) == hash(&r.sha256)?
                && !cancel(),
            "sign actual Canvas pixel/EOF identity"
        );
        Ok(Some(Image {
            role,
            width: r.width as u32,
            height: r.height as u32,
            rgba,
        }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sign_placement::{Catalogue, Limits};
    #[test]
    fn actual_source_sign_art_bank_and_live_catalogue_indirection() -> Result<()> {
        assert!(Bank::decode(COLD_METADATA_BYTES - 1, &|| false).is_err());
        assert!(Bank::decode(COLD_METADATA_BYTES, &|| true).is_err());
        let bank = Bank::decode(COLD_METADATA_BYTES, &|| false)?;
        for recipe in &bank.data.maps {
            let mut names = Vec::new();
            for name in &recipe.names[..recipe.original_names] {
                names.push(name.clone());
            }
            let mut live = Catalogue::new(names, recipe.cols, Limits::default())
                .map_err(|e| anyhow::anyhow!("{e:?}"))?;
            assert!(
                bank.for_source(hash(&recipe.source)?, [0; 32], &live)
                    .is_err()
            );
            let art = bank.for_source(hash(&recipe.source)?, hash(&recipe.index)?, &live)?;
            assert_eq!(
                art.mapping(&live, 4096)?,
                (0..=recipe.original_names as u32).collect::<Vec<_>>()
            );
            if hash(&recipe.source)? == survey::ART {
                let updated = bank.for_source(survey::SURVEY, hash(&recipe.index)?, &live)?;
                assert_eq!(updated.source_digest(), survey::SURVEY);
                assert_eq!(updated.mapping(&live,4096)?,art.mapping(&live,4096)?);
                assert!(bank.for_source(survey::SURVEY,[0;32],&live).is_err());
                let beta = bank.for_source(survey::SURVEY,crate::models::BETA_INDEX,&live)?;
                assert_eq!(beta.mapping(&live,4096)?,art.mapping(&live,4096)?);
                assert!(bank.for_source(survey::ART,crate::models::BETA_INDEX,&live).is_err());
            }
            // Actual live Source name append order may differ from the production art
            // catalogue. The original source indices/cutoff and the art names both survive.
            for name in recipe.names[recipe.original_names..].iter().rev() {
                assert!(
                    live.index(name)
                        .map_err(|e| anyhow::anyhow!("{e:?}"))?
                        .is_some()
                );
            }
            let mapping = art.mapping(&live, 4096)?;
            assert_eq!(mapping.len(), recipe.names.len() + 1);
            assert!(art.mapping(&live, 0).is_err());
            for (cell, name) in live.names().iter().enumerate() {
                assert_eq!(recipe.names[mapping[cell + 1] as usize - 1], *name);
            }
            let cols = recipe.cols as f64;
            for (cell, &dest) in mapping.iter().enumerate() {
                let uv = [
                    ((cell % recipe.cols) as f64 + 0.5) as f32 / cols as f32,
                    1. - ((cell / recipe.cols) as f64 + 0.5) as f32 / cols as f32,
                ];
                let mapped = art.remap_uv(uv, &mapping)?;
                let expected = [
                    ((dest as usize % recipe.cols) as f64 + 0.5) / cols,
                    1. - ((dest as usize / recipe.cols) as f64 + 0.5) / cols,
                ];
                assert!(
                    mapped
                        .into_iter()
                        .zip(expected)
                        .all(|(a, b)| (f64::from(a) - b).abs() < 2e-7)
                );
            }
            assert!(art.remap_uv([f32::NAN, 0.5], &mapping).is_err());
            for role in [Role::Base, Role::Emissive] {
                let bound = art.image_bound(role, &[])?.unwrap();
                assert!(
                    art.image(role, &[], bound.2 + 256 * 1024 - 1, &|| false)
                        .is_err()
                );
                let image = art.image(role, &[], COLD_IMAGE_BYTES, &|| false)?.unwrap();
                assert_eq!(
                    (image.width, image.height),
                    (recipe.cols as u32 * 128, recipe.cols as u32 * 128)
                );
                assert!(image.gpu_bytes() >= image.rgba.len() as u64);
            }
            assert!(art.image_bound(Role::Direction, &[])?.is_none());
            if let Some(first) = recipe.directions.first() {
                let image = art
                    .image(Role::Direction, &first.ids, COLD_IMAGE_BYTES, &|| false)?
                    .unwrap();
                assert_eq!(image.width, 1024);
                assert_eq!(
                    image.rgba.len(),
                    image.width as usize * image.height as usize * 4
                );
                assert!(
                    art.image(Role::Direction, &first.ids, COLD_IMAGE_BYTES, &|| true)
                        .is_err()
                );
            }
        }
        Ok(())
    }
}
