//! Racks, winter wheels, stickers, lettering and other things owners add, fitted to the
//! finished bodies by `assets/cars/kit.py`. They sit between a body's metal and its glass,
//! so they share its draw; the vertex shader folds away what a car does not carry.
use super::{CLASSES, NearTrafficVertex, PreparedNearTraffic, Surface, hash_text, sha256};
use anyhow::{Context, Result, ensure};
use std::io::Read;

const SIZE: usize = 3771004;
const DIGEST: &str = "c6551340100db58fe0f913269c9f60dc5f40a15c2b77799aeba5ca0033e52436";
/// Numbered 1 to this; `painted` holds 16 times the number.
pub const PARTS: u32 = 15;

fn count(data: &mut &[u8]) -> Result<usize> {
    let (n, rest) = data.split_first_chunk::<4>().context("short car kit")?;
    *data = rest;
    Ok(u32::from_le_bytes(*n) as usize)
}

/// One body's kit: its vertices go to `vertices`, and the indices that reach them come back.
fn read(data: &mut &[u8], vertices: &mut Vec<NearTrafficVertex>) -> Result<Vec<u32>> {
    let (n, m) = (count(data)?, count(data)?);
    ensure!(n <= 16384 && m <= 65536 && m.is_multiple_of(3), "car kit size");
    let (rows, rest) = data.split_at_checked(n * 52).context("short car kit")?;
    let (index, rest) = rest.split_at_checked(m * 4).context("short car kit")?;
    *data = rest;
    let first = vertices.len() as u32;
    vertices.reserve_exact(n);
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
        vertices.push(v);
    }
    let mut indices = Vec::with_capacity(m);
    for i in index.as_chunks::<4>().0 {
        let i = u32::from_le_bytes(*i);
        ensure!((i as usize) < n, "car kit index");
        indices.push(first + i);
    }
    Ok(indices)
}

impl PreparedNearTraffic {
    /// Add the kit to every road body, and the older hatch and estate with their own. The
    /// formed sedan and coupe draw only this part of their page here (see `Body::kit`).
    pub fn with_kit(mut self, cars: &[u8]) -> Result<Self> {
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
            let added = read(&mut data, &mut body.vertices)?;
            let m = added.len() as u32;
            let metal = body
                .draws
                .iter_mut()
                .find(|d| d.surface == Surface::Opaque)
                .context("car body metal")?;
            ensure!(metal.indices.start == 0, "car kit follows the metal");
            let at = metal.indices.end;
            metal.indices.end += m;
            body.kit = at..at + m;
            for d in &mut body.draws {
                if d.surface == Surface::Glazing {
                    ensure!(d.indices.start == at, "car glass follows the metal");
                    d.indices = d.indices.start + m..d.indices.end + m;
                }
            }
            body.indices.reserve_exact(m as usize);
            body.indices.splice(at as usize..at as usize, added);
        }
        for old in Self::older_forms(cars)? {
            self.older(old, &mut data)?;
        }
        ensure!(data.is_empty(), "car kit leftovers");
        // The ten fitted shells and the sedan and coupe base pages take 23,672,200 bytes
        // (street.rs); the kit adds SIZE less its headers, the two older shells 3.1 MB.
        ensure!(
            self.retained_bytes() <= 30 * 1024 * 1024,
            "road bodies with kit retained budget"
        );
        Ok(self)
    }

    /// The hatch and estate of about 2000 (assets/cars/vima_old.py, avanta_old.py) stand on
    /// the later ones' wheels and cabin, so only their shells join the page.
    fn older(&mut self, old: super::Body, data: &mut &[u8]) -> Result<()> {
        let body = self
            .bodies
            .iter_mut()
            .find(|b| b.class == old.class)
            .context("older body class")?;
        ensure!(
            body.old.is_none()
                && old.wheel_mounts == body.wheel_mounts
                && old.cabin_layout == body.cabin_layout,
            "older body changes chassis"
        );
        let shared = |v: &NearTrafficVertex| v.hinge[2] < 0. || v.hinge[2] == 13.;
        let mut parts = body
            .vertices
            .iter()
            .enumerate()
            .filter(|(_, v)| v.painted < 16. && shared(v))
            .map(|(i, v)| (i as u32, *v))
            .collect::<Vec<_>>()
            .into_iter();
        let mut place = Vec::with_capacity(old.vertices.len());
        for v in &old.vertices {
            if shared(v) {
                let (at, same) = parts.next().context("older body wheels and cabin")?;
                ensure!(
                    same.position == v.position && same.hinge == v.hinge && same.painted == v.painted,
                    "older body wheels and cabin"
                );
                place.push(at);
            } else {
                place.push(body.vertices.len() as u32);
                body.vertices.push(*v);
            }
        }
        ensure!(parts.next().is_none(), "older body wheels and cabin");
        let place = &place;
        let group = |surface| {
            let d = old.draws.iter().find(|d| d.surface == surface).context("older body surface")?;
            let indices = &old.indices[d.indices.start as usize..d.indices.end as usize];
            Ok::<_, anyhow::Error>(indices.iter().map(move |&i| place[i as usize]))
        };
        let start = body.indices.len() as u32;
        body.indices.extend(group(Surface::Opaque)?);
        let kit = read(data, &mut body.vertices)?;
        body.indices.extend(kit);
        let glass = body.indices.len() as u32;
        body.indices.extend(group(Surface::Glazing)?);
        body.old = Some([start..glass, glass..body.indices.len() as u32]);
        body.vertices.shrink_to_fit();
        body.indices.shrink_to_fit();
        Ok(())
    }
}
