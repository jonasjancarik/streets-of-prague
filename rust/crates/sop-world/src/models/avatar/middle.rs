//! Source streetCrowd.ts. Static UV/index words followed by delta-coded
//! half-float position and octahedral-normal rows shared by the 14 identities.
use super::{AvatarChoice, AvatarWardrobe, CATALOGUE};
use anyhow::{Context, Result, ensure};
use serde::Deserialize;
use std::io::Read;

#[derive(Clone, Copy, Deserialize)]
pub struct Clip {
    pub row: u32,
    pub frames: u32,
    pub duration: f64,
}
#[derive(Deserialize)]
pub struct Motions {
    pub idle: Clip,
    pub walk: Clip,
    pub jog: Clip,
    pub run: Clip,
}
#[derive(Deserialize)]
pub struct Model {
    pub name: String,
    pub vertices: usize,
    pub uv: usize,
    pub index: usize,
    pub indices: usize,
    pub clips: Motions,
}
#[derive(Deserialize)]
struct Header {
    version: u32,
    width: usize,
    height: usize,
    poses: usize,
    models: Vec<Model>,
}
pub struct Atlas {
    pub width: u32,
    pub height: u32,
    pub geometry: Vec<u8>,
    pub texels: Vec<u8>,
    pub members: Vec<(Model, AvatarWardrobe)>,
}
impl Atlas {
    pub fn decode(bytes: &[u8]) -> Result<Self> {
        const LIMIT: usize = 6 * 1024 * 1024;
        ensure!(bytes.len() <= 3 * 1024 * 1024, "street crowd encoded size");
        let mut raw = Vec::new();
        raw.try_reserve_exact(LIMIT + 1)?;
        flate2::read::GzDecoder::new(bytes)
            .take((LIMIT + 1) as u64)
            .read_to_end(&mut raw)?;
        ensure!(
            (4..=LIMIT).contains(&raw.len()),
            "street crowd decoded size"
        );
        let n = u32::from_le_bytes(raw[..4].try_into()?) as usize;
        ensure!(
            n <= 65536 && n.is_multiple_of(2) && 4 + n <= raw.len(),
            "street crowd header size"
        );
        let h: Header = serde_json::from_slice(&raw[4..4 + n])?;
        ensure!(
            h.version == 1
                && h.models.len() == CATALOGUE.len()
                && (1..=1024).contains(&h.width)
                && (1..=1024).contains(&h.height)
                && h.poses <= 131072,
            "street crowd version/catalogue"
        );
        let (geometry, poses) = raw[4 + n..]
            .split_at_checked(h.poses * 2)
            .context("street crowd geometry span")?;
        let stride = h.width * 8;
        ensure!(
            poses.len() == h.height * stride,
            "street crowd texture span"
        );
        let mut members = Vec::with_capacity(CATALOGUE.len());
        for (i, m) in h.models.into_iter().enumerate() {
            ensure!(
                m.name == CATALOGUE[i]
                    && (1..=h.width).contains(&m.vertices)
                    && m.uv <= h.poses
                    && m.vertices * 2 <= h.poses - m.uv
                    && m.index <= h.poses
                    && m.indices <= h.poses - m.index
                    && m.indices > 0
                    && m.indices.is_multiple_of(3),
                "street crowd model {i}"
            );
            ensure!(
                geometry[m.index * 2..][..m.indices * 2]
                    .as_chunks::<2>()
                    .0
                    .iter()
                    .all(|p| usize::from(u16::from_le_bytes([p[0], p[1]])) < m.vertices),
                "street crowd index {i}"
            );
            for c in [m.clips.idle, m.clips.walk, m.clips.jog, m.clips.run] {
                ensure!(
                    c.frames > 0
                        && c.row
                            .checked_add(c.frames)
                            .is_some_and(|r| r <= h.height as u32)
                        && c.duration.is_finite()
                        && c.duration > 0.,
                    "street crowd clip {i}"
                );
            }
            members.push((m, AvatarWardrobe::prepare(AvatarChoice::new(i as u8)?)?));
        }
        let mut texels = poses.to_vec();
        for row in 1..h.height {
            let (before, tail) = texels.split_at_mut(row * stride);
            let previous = &before[before.len() - stride..];
            for (word, delta) in previous
                .as_chunks::<2>()
                .0
                .iter()
                .zip(tail[..stride].as_chunks_mut::<2>().0.iter_mut())
            {
                let value = u16::from_le_bytes([word[0], word[1]])
                    .wrapping_add(u16::from_le_bytes([delta[0], delta[1]]));
                delta.copy_from_slice(&value.to_le_bytes());
            }
        }
        ensure!(
            texels
                .as_chunks::<2>()
                .0
                .iter()
                .all(|p| u16::from_le_bytes([p[0], p[1]]) & 0x7c00 != 0x7c00),
            "nonfinite crowd texel"
        );
        Ok(Self {
            width: h.width as u32,
            height: h.height as u32,
            geometry: geometry.to_vec(),
            texels,
            members,
        })
    }
}
