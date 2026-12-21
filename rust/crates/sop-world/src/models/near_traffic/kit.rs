//! Racks, winter wheels, stickers, lettering and other things owners add, fitted to the
//! finished bodies by `assets/cars/kit.py`. They sit between a body's metal and its glass,
//! so they share its draw; the vertex shader folds away what a car does not carry.
use super::{CLASSES, NearTrafficVertex, PreparedNearTraffic, Surface, hash_text, sha256};
use anyhow::{Context, Result, ensure};
use std::io::Read;

const SIZE: usize = 3174020;
const DIGEST: &str = "bb22e376026987d03ff6f9c50290e4ac7d0ed27cc79ca8c7d63351ea0262eedf";
/// Numbered 1 to this; `painted` holds 16 times the number.
pub const PARTS: u32 = 15;

fn count(data: &mut &[u8]) -> Result<usize> {
    let (n, rest) = data.split_first_chunk::<4>().context("short car kit")?;
    *data = rest;
    Ok(u32::from_le_bytes(*n) as usize)
}

impl PreparedNearTraffic {
    /// Add the kit to every road body. The formed sedan and coupe draw only this part of
    /// their page here (see `Body::kit`).
    pub fn with_kit(mut self) -> Result<Self> {
        let mut raw = Vec::new();
        raw.try_reserve_exact(SIZE + 1)?;
        flate2::read::GzDecoder::new(
            &include_bytes!("../../../../../assets/street-kit-v1.bin.gz")[..],
        )
        .take(SIZE as u64 + 1)
        .read_to_end(&mut raw)?;
        ensure!(
            raw.len() == SIZE && sha256(&raw) == hash_text(DIGEST)?,
            "car kit identity"
        );
        let mut data = raw.strip_prefix(b"SOPKIT01").context("car kit format")?;
        for (body, class) in self.bodies.iter_mut().zip(CLASSES) {
            ensure!(body.class == class && body.kit.is_empty(), "car kit order");
            let (n, m) = (count(&mut data)?, count(&mut data)?);
            ensure!(n <= 16384 && m <= 65536 && m.is_multiple_of(3), "car kit size");
            let (rows, rest) = data.split_at_checked(n * 52).context("short car kit")?;
            let (index, rest) = rest.split_at_checked(m * 4).context("short car kit")?;
            data = rest;
            let first = body.vertices.len() as u32;
            body.vertices.reserve_exact(n);
            for row in rows.as_chunks::<52>().0 {
                let v: NearTrafficVertex = bytemuck::pod_read_unaligned(row);
                let part = (v.painted / 16.).floor() as u32;
                ensure!(
                    v.position.iter().chain(&v.normal).all(|x| x.is_finite())
                        && v.color.iter().all(|x| (0.0..=1.).contains(x))
                        && (1..=PARTS).contains(&part)
                        && matches!(v.painted % 16., 0. | 0.0625 | 0.125 | 0.1875 | 0.25)
                        && ((-1.0..0.).contains(&v.hinge[2])
                            || matches!(v.hinge[2], 0. | 1. | 2. | 3. | 4.)),
                    "car kit vertex"
                );
                body.vertices.push(v);
            }
            let metal = body
                .draws
                .iter_mut()
                .find(|d| d.surface == Surface::Opaque)
                .context("car body metal")?;
            ensure!(metal.indices.start == 0, "car kit follows the metal");
            let at = metal.indices.end;
            metal.indices.end += m as u32;
            body.kit = at..at + m as u32;
            for d in &mut body.draws {
                if d.surface == Surface::Glazing {
                    ensure!(d.indices.start == at, "car glass follows the metal");
                    d.indices = d.indices.start + m as u32..d.indices.end + m as u32;
                }
            }
            let mut added = Vec::with_capacity(m);
            for i in index.as_chunks::<4>().0 {
                let i = u32::from_le_bytes(*i);
                ensure!((i as usize) < n, "car kit index");
                added.push(first + i);
            }
            body.indices.reserve_exact(m);
            body.indices.splice(at as usize..at as usize, added);
        }
        ensure!(data.is_empty(), "car kit leftovers");
        // The ten fitted shells and the sedan and coupe base pages take 23,672,200 bytes
        // (street.rs); the kit adds SIZE less its headers.
        ensure!(
            self.retained_bytes() <= 28 * 1024 * 1024,
            "road bodies with kit retained budget"
        );
        Ok(self)
    }
}
