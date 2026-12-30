//! Fitted street paving. New maps carry this directly in their tile JSON.
//! For the published, terrain-paired maps, read only the matching tile's
//! correction made by pipeline/pack_street_paving.py. An edited road outline
//! or a different ring order invalidates that correction.
use crate::{TileMetadata, bounded::Polygon};
use anyhow::{Context, Result, ensure};
use serde::Deserialize;
use std::io::Read;

#[derive(Debug, Deserialize)]
pub struct Paving {
    /// Whole degrees across each sett polygon. The second half turn denotes
    /// fan setts; -1 lets the renderer measure an unlabelled island itself.
    pub lay: Vec<i16>,
    /// Endpoints of real asphalt/granite contacts, in local map metres.
    pub joints: Vec<[f64; 4]>,
}

impl Paving {
    fn validate(&self, count: usize, [w, s, e, n]: [f64; 4]) -> Result<()> {
        ensure!(
            self.lay.len() == count
                && count <= 4096
                && self.lay.iter().all(|a| (-1..360).contains(a)),
            "invalid street laying frames"
        );
        ensure!(
            self.joints.len() <= 512
                && self.joints.iter().all(|&[x, y, a, b]| {
                    [x, a].iter().all(|p| (w - 0.1..=e + 0.1).contains(p))
                        && [y, b].iter().all(|p| (s - 0.1..=n + 0.1).contains(p))
                        && (a - x).hypot(b - y) > 0.3
                }),
            "invalid paving contacts"
        );
        Ok(())
    }
}

impl TileMetadata {
    pub(crate) fn paving_joints(&self) -> &[[f64; 4]] {
        self.street_paving.as_ref().map_or(&[], |p| &p.joints)
    }

    pub(crate) fn sett_lay(&self, index: usize) -> Option<i16> {
        self.street_paving
            .as_ref()?
            .lay
            .get(index)
            .copied()
            .filter(|&a| a >= 0)
    }
}

const BANK: &[u8] = include_bytes!("../../../assets/street-paving-v1.bin");
const ENTRY: usize = 24;
const MAX_PATCH: usize = 256 * 1024;
const MAX_POINTS: usize = 32 * 1024;

fn fingerprint(tile: &TileMetadata) -> Option<[u8; 16]> {
    let mut bytes = Vec::new();
    for i in [tile.i, tile.j] {
        bytes.extend(i.to_le_bytes());
    }
    for name in ["road", "sett"] {
        let polys = tile.roads.get(name).map_or(&[][..], Vec::as_slice);
        bytes.extend((polys.len() as u32).to_le_bytes());
        for poly in polys {
            bytes.extend((poly.len() as u32).to_le_bytes());
            for ring in poly {
                if bytes.len() / 8 + ring.len() > MAX_POINTS {
                    return None;
                }
                bytes.extend((ring.len() as u32).to_le_bytes());
                for &p in ring.iter().flatten() {
                    let fixed = (p * 100_000.).round_ties_even();
                    if !p.is_finite() || fixed.abs() > i32::MAX as f64 {
                        return None;
                    }
                    bytes.extend((fixed as i32).to_le_bytes());
                }
            }
        }
    }
    crate::asset_hash::sha256(&bytes)[..16].try_into().ok()
}

fn lookup(key: &[u8; 16]) -> Option<&'static [u8]> {
    let count = u32::from_le_bytes(BANK[4..8].try_into().ok()?) as usize;
    let (entries, _) = BANK.get(8..8 + count * ENTRY)?.as_chunks::<ENTRY>();
    let index = entries.binary_search_by(|row| row[..16].cmp(key)).ok()?;
    let row = entries[index];
    let start = u32::from_le_bytes(row[16..20].try_into().ok()?) as usize;
    let size = u32::from_le_bytes(row[20..].try_into().ok()?) as usize;
    BANK.get(start..start.checked_add(size)?)
}

// Each pair walks a run of original survey points forward or backward.
type Runs = Vec<Vec<Vec<(usize, i32)>>>;
#[derive(Deserialize)]
struct Replacement {
    road: Runs,
    sett: Runs,
}
#[derive(Deserialize)]
struct Patch {
    paving: Paving,
    #[serde(default)]
    added: Vec<[f64; 2]>,
    roads: Option<Replacement>,
}

fn expand(polys: Runs, points: &[[f64; 2]], remaining: &mut usize) -> Result<Vec<Polygon>> {
    polys
        .into_iter()
        .map(|poly| {
            poly.into_iter()
                .map(|runs| {
                    let mut ring = Vec::new();
                    for (start, count) in runs {
                        let len = count.unsigned_abs() as usize;
                        *remaining = remaining.checked_sub(len).context("paving point budget")?;
                        let first = if count < 0 {
                            (start + 1).checked_sub(len).context("paving start")?
                        } else {
                            start
                        };
                        let span = points
                            .get(first..first + len)
                            .context("paving run outside survey")?;
                        if count < 0 {
                            ring.extend(span.iter().rev().copied());
                        } else {
                            ring.extend_from_slice(span);
                        }
                    }
                    ensure!(ring.len() >= 3, "short paving ring");
                    Ok(ring)
                })
                .collect()
        })
        .collect()
}

pub(crate) fn fit(tile: &mut TileMetadata) -> Result<()> {
    if let Some(paving) = &tile.street_paving {
        return paving.validate(tile.roads.get("sett").map_or(0, Vec::len), tile.r#box);
    }
    if !tile.roads.contains_key("road") && !tile.roads.contains_key("sett") {
        return Ok(());
    }
    let Some(blob) = fingerprint(tile).as_ref().and_then(lookup) else {
        return Ok(());
    };
    let mut raw = Vec::new();
    flate2::read::ZlibDecoder::new(blob)
        .take(MAX_PATCH as u64 + 1)
        .read_to_end(&mut raw)?;
    ensure!(raw.len() <= MAX_PATCH, "oversize paving patch");
    let patch: Patch = serde_json::from_slice(&raw)?;
    if let Some(new) = patch.roads {
        let mut points = Vec::new();
        for name in ["road", "sett"] {
            if let Some(source) = tile.roads.get(name) {
                points.extend(source.iter().flatten().flatten().copied());
            }
        }
        points.extend(patch.added);
        let mut remaining = MAX_POINTS;
        let road = expand(new.road, &points, &mut remaining)?;
        let sett = expand(new.sett, &points, &mut remaining)?;
        patch.paving.validate(sett.len(), tile.r#box)?;
        tile.roads.insert("road".into(), road);
        tile.roads.insert("sett".into(), sett);
    } else {
        patch
            .paving
            .validate(tile.roads.get("sett").map_or(0, Vec::len), tile.r#box)?;
    }
    tile.street_paving = Some(Box::new(patch.paving));
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_recut_or_reordered_source_never_gets_a_stale_patch() {
        let mut tile: TileMetadata = serde_json::from_value(serde_json::json!({
            "i": 0, "j": 0, "box": [0,0,20,20],
            "roads":{"road":[[[[0,0],[0,20],[20,20],[20,0]]]]}
        }))
        .unwrap();
        let original = fingerprint(&tile).unwrap();
        tile.roads.get_mut("road").unwrap()[0][0][0][0] += 0.01;
        assert_ne!(fingerprint(&tile).unwrap(), original);
        fit(&mut tile).unwrap();
        assert!(tile.street_paving.is_none());
        assert_eq!(tile.roads["road"][0][0][0], [0.01, 0.]);
    }

    #[test]
    fn source_order_and_budget_of_packed_runs() -> Result<()> {
        let points = [[0., 0.], [1., 0.], [1., 1.], [0., 1.]];
        let runs = vec![vec![vec![(0, 1), (3, -3)]]];
        let p = expand(runs.clone(), &points, &mut 4)?;
        assert_eq!(p[0][0], [points[0], points[3], points[2], points[1]]);
        assert!(expand(runs, &points, &mut 3).is_err());
        assert!(expand(vec![vec![vec![(0, -4)]]], &points, &mut 4).is_err());
        Ok(())
    }

    #[test]
    fn baked_frames_and_contact_lengths_are_checked() {
        let mut p = Paving {
            lay: vec![181],
            joints: vec![[1., 0., 1., 9.]],
        };
        let bounds = [0., 0., 10., 10.];
        assert!(p.validate(1, bounds).is_ok());
        assert!(p.validate(0, bounds).is_err());
        p.lay[0] = 360;
        assert!(p.validate(1, bounds).is_err());
        p.lay[0] = -1;
        p.joints[0][3] = 0.;
        assert!(p.validate(1, bounds).is_err());
        p.joints[0][3] = 100.;
        assert!(p.validate(1, bounds).is_err());
    }

    #[test]
    fn compatibility_table_is_sorted_and_all_entries_decode() -> Result<()> {
        assert_eq!(&BANK[..4], b"STP1");
        let count = u32::from_le_bytes(BANK[4..8].try_into()?) as usize;
        let mut previous = None;
        for row in BANK[8..8 + count * ENTRY].chunks_exact(ENTRY) {
            let key: [u8; 16] = row[..16].try_into()?;
            assert!(previous.is_none_or(|k| k < key));
            previous = Some(key);
            let mut raw = Vec::new();
            flate2::read::ZlibDecoder::new(lookup(&key).unwrap()).read_to_end(&mut raw)?;
            assert!(raw.len() <= MAX_PATCH);
            let patch: Patch = serde_json::from_slice(&raw)?;
            if let Some(new) = patch.roads {
                assert_eq!(new.sett.len(), patch.paving.lay.len());
            }
            patch
                .paving
                .validate(patch.paving.lay.len(), [-25000., -25000., 25000., 25000.])?;
        }
        Ok(())
    }
}
