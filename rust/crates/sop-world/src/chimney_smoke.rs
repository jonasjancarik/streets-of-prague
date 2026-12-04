//! src/map/roofClutter.ts smokingChimneys + src/chimneySmoke.ts immutable puffs.
//! This creates no chimney geometry, collision, actor, clock or gameplay draws.
use crate::IprCounts;
use anyhow::{Context, Result, ensure};
use std::mem::size_of;
/// Decode only the authenticated IPR extent without read_to_end's geometric
/// spare capacity, which can exceed the tiny tile's already-paid envelope.
pub(crate) fn decode_ipr(bytes: &[u8], limit: usize) -> Result<Vec<u8>> {
    use std::io::Read;
    ensure!(
        bytes.len() <= crate::MAX_ASSET_BYTES && limit <= crate::MAX_ASSET_BYTES,
        "chimney encoded/decoded IPR envelope"
    );
    if !bytes.starts_with(&[0x1f, 0x8b, 8]) {
        ensure!(
            bytes.len() <= limit,
            "chimney decoded IPR exceeds declared extent"
        );
        return Ok(bytes.to_vec());
    }
    let capacity = limit
        .checked_add(1)
        .context("chimney IPR decode extent overflow")?;
    let mut out = Vec::new();
    out.try_reserve_exact(capacity)?;
    out.resize(capacity, 0);
    let mut decoder = flate2::read::GzDecoder::new(bytes);
    let mut written = 0;
    loop {
        let count = decoder
            .read(&mut out[written..])
            .context("invalid chimney gzip payload")?;
        if count == 0 {
            break;
        }
        written += count;
        ensure!(
            written <= limit,
            "chimney decoded IPR exceeds declared extent"
        );
    }
    out.truncate(written);
    Ok(out)
}
pub const PUFFS: usize = 10;
pub const LIFE: f64 = 5.5;
pub const RISE: f64 = 0.9;
pub const REACH: f32 = 30.;
pub const ROWS_PER_PART: usize = 4 * 1024 * 1024 / 20;
pub fn page_metadata_bytes(rows: usize) -> usize {
    1024 + rows.div_ceil(ROWS_PER_PART) * 128
}
#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
pub struct Puff {
    pub from: [f32; 3],
    pub seed: [f32; 2],
}
const _: () = assert!(size_of::<Puff>() == 20);
pub struct Prepared {
    pub puffs: Vec<Puff>,
    pub bounds: [[f32; 3]; 2],
    pub sites: u32,
    pub digest: [u8; 32],
    pub raw_digest: [u8; 32],
}
struct Input<'a> {
    raw: &'a [u8],
    triangles: usize,
    material: usize,
    corner: [f64; 2],
    excluded: &'a [u32],
}
impl Input<'_> {
    fn kept(&self, t: usize) -> bool {
        self.excluded.binary_search(&(t as u32)).is_err()
    }
    fn material(&self, t: usize) -> u8 {
        self.raw[self.material + t] & 15
    }
    fn coordinate(&self, t: usize, v: usize) -> f32 {
        let word = i16::from_le_bytes(
            self.raw[8 + t * 18 + v * 2..10 + t * 18 + v * 2]
                .try_into()
                .unwrap(),
        ) as f64
            / 100.;
        match v % 3 {
            0 => (self.corner[0] + word) as f32,
            1 => word as f32,
            _ => -(self.corner[1] + word) as f32,
        }
    }
    /// Reordering extras preserves original order. Non-extra triangles do not
    /// split a chimney run; a kept roof-window triangle does, exactly as Source.
    fn sites(&self, mut visit: impl FnMut([f32; 3]) -> Result<()>) -> Result<()> {
        let mut t = 0;
        while t < self.triangles {
            if !self.kept(t) || self.material(t) != 11 {
                t += 1;
                continue;
            }
            let start = t;
            let mut run = 0;
            while t < self.triangles {
                if self.kept(t) {
                    let m = self.material(t);
                    if m == 10 {
                        break;
                    }
                    if m == 11 {
                        run += 1;
                    }
                }
                t += 1;
            }
            if run % 20 != 0 {
                continue;
            }
            let mut ordinal = 0;
            for face in start..t {
                if !self.kept(face) || self.material(face) != 11 {
                    continue;
                }
                if ordinal % 20 == 18 {
                    // Source averages Float32 corners in JS, hashes before writing its top
                    // into the new Float32Array, then adds the authored0.4m flue lift.
                    let x = (f64::from(self.coordinate(face, 0))
                        + f64::from(self.coordinate(face, 6)))
                        * 0.5;
                    let z = (f64::from(self.coordinate(face, 2))
                        + f64::from(self.coordinate(face, 8)))
                        * 0.5;
                    let s = ((x * 10. + 0.5).floor() * 12.9898
                        + (z * 10. + 0.5).floor() * 78.233
                        + 9. * 37.719)
                        .sin()
                        * 43758.5453;
                    if s - s.floor() < 0.2 {
                        visit([
                            x as f32,
                            (f64::from(self.coordinate(face, 1)) + 0.4) as f32,
                            z as f32,
                        ])?;
                    }
                }
                ordinal += 1;
            }
        }
        Ok(())
    }
}
impl Prepared {
    pub fn prepare(
        raw: &[u8],
        corner: [f64; 2],
        counts: &IprCounts,
        excluded: &[u32],
        available: usize,
    ) -> Result<Self> {
        ensure!(
            raw.len() >= 8
                && raw.len() <= crate::MAX_ASSET_BYTES
                && corner.into_iter().all(f64::is_finite),
            "chimney actual IPR input envelope"
        );
        let triangles = u32::from_le_bytes(raw[..4].try_into()?) as usize;
        ensure!(
            triangles <= raw.len() / 18,
            "chimney declared positions exceed actual input"
        );
        ensure!(
            triangles == counts.triangles as usize
                && u32::from_le_bytes(raw[4..8].try_into()?) == counts.buildings,
            "chimney actual IPR/header ownership"
        );
        let color = 8usize
            .checked_add(
                triangles
                    .checked_mul(18)
                    .context("chimney positions overflow")?,
            )
            .context("chimney IPR offset")?
            .checked_add(3)
            .context("chimney alignment")?
            & !3;
        let material = color
            .checked_add(
                triangles
                    .checked_mul(3)
                    .context("chimney colour overflow")?,
            )
            .context("chimney material offset")?;
        ensure!(
            raw.len() == material || raw.len() == material + triangles,
            "chimney actual IPR layout"
        );
        ensure!(
            excluded.windows(2).all(|p| p[0] < p[1])
                && excluded.iter().all(|p| (*p as usize) < triangles),
            "chimney exact sorted hidden original parents"
        );
        let raw_digest = crate::asset_hash::sha256(raw);
        let input = Input {
            raw,
            triangles,
            material,
            corner,
            excluded,
        };
        let mut sites = 0usize;
        if raw.len() > material {
            input.sites(|_| {
                sites += 1;
                Ok(())
            })?;
        }
        let count = sites
            .checked_mul(PUFFS)
            .context("chimney puff count overflow")?;
        let bytes = count
            .checked_mul(size_of::<Puff>())
            .and_then(|n| n.checked_add(size_of::<Self>() + 16 + page_metadata_bytes(count)))
            .context("chimney retained bytes overflow")?;
        ensure!(
            bytes <= available && count <= u32::MAX as usize,
            "chimney actual remaining worker/packet allowance"
        );
        let mut puffs = Vec::new();
        puffs.try_reserve_exact(count)?;
        ensure!(
            puffs.capacity() == count,
            "chimney exact immutable capacity"
        );
        let mut bounds = [[f32::INFINITY; 3], [f32::NEG_INFINITY; 3]];
        // Cosmetic per-prepared-tile seed replaces Source Math.random. The admitted
        // immutable rows survive recovery; no session/gameplay RNG is consumed.
        let mut random = u32::from_le_bytes(raw_digest[..4].try_into()?).max(1);
        let mut draw = || {
            random ^= random << 13;
            random ^= random >> 17;
            random ^= random << 5;
            f64::from(random) / 4294967296.
        };
        if raw.len() > material {
            input.sites(|from| {
                let own = draw();
                let phase = draw();
                for j in 0..PUFFS {
                    puffs.push(Puff {
                        from,
                        seed: [own as f32, (phase + j as f64 / PUFFS as f64) as f32],
                    });
                }
                for a in 0..3 {
                    bounds[0][a] = bounds[0][a].min(from[a]);
                    bounds[1][a] = bounds[1][a].max(from[a]);
                }
                Ok(())
            })?;
        }
        ensure!(puffs.len() == count, "chimney complete source selection");
        if count == 0 {
            bounds = [[0.; 3]; 2];
        } else {
            for a in 0..3 {
                bounds[0][a] -= REACH;
                bounds[1][a] += REACH;
            }
        }
        let digest = crate::asset_hash::sha256(bytemuck::cast_slice(&puffs));
        Ok(Self {
            puffs,
            bounds,
            sites: sites as u32,
            digest,
            raw_digest,
        })
    }
    pub fn retained_bytes(&self) -> usize {
        size_of::<Self>()
            + self.puffs.capacity() * size_of::<Puff>()
            + 16
            + page_metadata_bytes(self.puffs.len())
    }
    pub fn gpu_bytes(&self) -> usize {
        self.puffs.len() * size_of::<Puff>()
    }
    pub fn upload_parts(&self) -> usize {
        self.puffs.len().div_ceil(ROWS_PER_PART)
    }
    pub fn part(&self, ordinal: usize) -> Result<&[Puff]> {
        self.puffs
            .chunks(ROWS_PER_PART)
            .nth(ordinal)
            .context("chimney actual upload part")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[ignore = "requires the actual Prague tile assets"]
    fn small_actual_ipr_decode_preserves_recipe_within_paid_capacity() -> Result<()> {
        let data = std::env::var_os("SOP_CHIMNEY_DATA")
            .map(std::path::PathBuf::from)
            .unwrap_or_else(|| {
                std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                    .join("../../../public/data/praha_now/tiles")
            });
        let meta: serde_json::Value =
            serde_json::from_slice(&std::fs::read(data.join("49_60.json"))?)?;
        let counts: IprCounts = serde_json::from_value(meta["ipr"].clone())?;
        let triangles = counts.triangles as usize;
        let limit = ((triangles * 18 + 11) & !3) + triangles * 4;
        let encoded = std::fs::read(data.join("49_60.ipr.bin.gz"))?;
        let previous = crate::unpack(&encoded)?;
        let raw = decode_ipr(&encoded, limit)?;
        assert_eq!(raw, previous);
        assert!(raw.capacity() <= limit.max(64) * 2);
        let before = Prepared::prepare(&previous, [0., 0.], &counts, &[], crate::MAX_ASSET_BYTES)?;
        let after = Prepared::prepare(&raw, [0., 0.], &counts, &[], crate::MAX_ASSET_BYTES)?;
        assert_eq!(
            (after.digest, after.raw_digest, after.sites),
            (before.digest, before.raw_digest, before.sites)
        );
        assert!(decode_ipr(&encoded, raw.len() - 1).is_err());
        let mut corrupt = encoded;
        let crc = corrupt.len() - 8;
        corrupt[crc] ^= 1;
        assert!(decode_ipr(&corrupt, limit).is_err());
        eprintln!(
            "actual49_60 decoded={} old_capacity={} bounded_capacity={} limit={limit}",
            raw.len(),
            previous.capacity(),
            raw.capacity()
        );
        Ok(())
    }
}
