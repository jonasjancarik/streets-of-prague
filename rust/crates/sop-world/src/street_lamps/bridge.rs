//! Lamp-relevant Source statues.ts placeBridge/bridgeLamp data. No statue,
//! bridge geometry, support, physics or map-owner mutation is produced here.
use crate::{MapIndex, asset_hash::sha256};
use anyhow::{Context, Result, ensure};
use serde::Deserialize;
use std::{
    mem::size_of,
    sync::{Arc, Weak},
};
pub type Point = [f64; 2];
const RAW: &[u8] = include_bytes!("../../../../../src/charlesBridge.json");
pub const PREPARATION_BYTES: usize = 256 * 1024;
#[derive(Deserialize)]
struct Data {
    piers: Vec<RawPier>,
}
#[derive(Deserialize)]
struct RawPier {
    base: [Point; 2],
    outline: Vec<Point>,
    #[serde(default)]
    cut: bool,
}
#[derive(Clone, Copy, Debug)]
pub struct Pier {
    pub base: [Point; 2],
    pub out: Point,
    pub cutter: Option<[Point; 4]>,
}
pub struct Parapet {
    pub line: Vec<Point>,
    pub out: Point,
}
pub struct Bridge {
    index: Weak<MapIndex>,
    pub piers: Vec<Pier>,
    pub parapets: [Parapet; 2],
    pub bounds: [f64; 4],
    source: [u8; 32],
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Placement {
    Unchanged,
    Suppressed,
    Parapet(Point),
}
fn norm(p: Point) -> f64 {
    p[0].hypot(p[1])
}
impl Bridge {
    pub fn prepare(index: &Arc<MapIndex>) -> Result<Option<Self>> {
        ensure!(RAW.len() <= 32768, "Charles lamp source encoded cap");
        let data: Data = serde_json::from_slice(RAW)?;
        ensure!(
            data.piers.len() == 30
                && data.piers.iter().map(|p| p.outline.len()).sum::<usize>() == 143,
            "Charles actual complete pier inventory"
        );
        let b = index
            .bbox_wgs84
            .context("Charles lamp geographic map bounds missing")?;
        let first = data.piers.first().context("Charles source empty")?.base[0];
        if !(first[0] > b[0] && first[0] < b[2] && first[1] > b[1] && first[1] < b[3]) {
            return Ok(None);
        }
        let projection = index.projection()?;
        let project = |p: Point| projection.to_local(p[0], p[1]);
        let mut piers = Vec::new();
        piers.try_reserve_exact(data.piers.len())?;
        let mut bounds = [
            f64::INFINITY,
            f64::INFINITY,
            f64::NEG_INFINITY,
            f64::NEG_INFINITY,
        ];
        let mut points = 0;
        for p in &data.piers {
            ensure!(
                p.outline.len() >= 3 && p.outline.len() <= 32,
                "Charles pier outline bound"
            );
            points += p.outline.len();
            ensure!(points <= 1024, "Charles pier point bound");
            let a = project(p.base[0])?;
            let z = project(p.base[1])?;
            let len = norm([z[0] - a[0], z[1] - a[1]]);
            ensure!(
                len.is_finite() && len > 0. && len < 100.,
                "Charles authored base length"
            );
            let u = [(z[0] - a[0]) / len, (z[1] - a[1]) / len];
            let mut outline = Vec::new();
            outline.try_reserve_exact(p.outline.len())?;
            for &q in &p.outline {
                let q = project(q)?;
                bounds[0] = bounds[0].min(q[0]);
                bounds[1] = bounds[1].min(q[1]);
                bounds[2] = bounds[2].max(q[0]);
                bounds[3] = bounds[3].max(q[1]);
                outline.push(q);
            }
            let centre = [
                outline.iter().map(|p| p[0]).sum::<f64>() / outline.len() as f64,
                outline.iter().map(|p| p[1]).sum::<f64>() / outline.len() as f64,
            ];
            let sign = if (centre[0] - a[0]) * (-u[1]) + (centre[1] - a[1]) * u[0] > 0. {
                1.
            } else {
                -1.
            };
            let out = [-u[1] * sign, u[0] * sign];
            let reach = outline
                .iter()
                .map(|q| (q[0] - a[0]) * out[0] + (q[1] - a[1]) * out[1])
                .fold(f64::NEG_INFINITY, f64::max)
                + 0.5;
            let cutter = p.cut.then_some([
                [a[0] - u[0] * 0.2, a[1] - u[1] * 0.2],
                [z[0] + u[0] * 0.2, z[1] + u[1] * 0.2],
                [
                    z[0] + u[0] * 0.2 + out[0] * reach,
                    z[1] + u[1] * 0.2 + out[1] * reach,
                ],
                [
                    a[0] - u[0] * 0.2 + out[0] * reach,
                    a[1] - u[1] * 0.2 + out[1] * reach,
                ],
            ]);
            piers.push(Pier {
                base: [a, z],
                out,
                cutter,
            });
        }
        let reference = piers[0].out;
        let mut parapets: [Parapet; 2] = std::array::from_fn(|i| Parapet {
            line: Vec::new(),
            out: reference.map(|n| n * if i == 0 { 1. } else { -1. }),
        });
        for (side, parapet) in parapets.iter_mut().enumerate() {
            parapet.line.try_reserve_exact(60)?;
            let sign = if side == 0 { 1. } else { -1. };
            for p in &piers {
                if (p.out[0] * reference[0] + p.out[1] * reference[1]) * sign > 0. {
                    parapet.line.extend_from_slice(&p.base);
                }
            }
            ensure!(
                parapet.line.len() >= 2 && parapet.line.len() <= 60,
                "Charles actual parapet guides"
            );
            parapet.line.sort_by(|a, b| {
                (-a[0] * reference[1] + a[1] * reference[0])
                    .total_cmp(&(-b[0] * reference[1] + b[1] * reference[0]))
            });
        }
        bounds = [
            bounds[0] - 18.,
            bounds[1] - 18.,
            bounds[2] + 18.,
            bounds[3] + 18.,
        ];
        let result = Self {
            index: Arc::downgrade(index),
            piers,
            parapets,
            bounds,
            source: sha256(
                &RAW.iter()
                    .copied()
                    .filter(|b| *b != b'\r')
                    .collect::<Vec<_>>(),
            ),
        };
        ensure!(
            result.retained_bytes() + RAW.len() + points * 32 + 32768 <= PREPARATION_BYTES,
            "Charles lamp source retained/decode/sort envelope"
        );
        Ok(Some(result))
    }
    pub fn owns(&self, index: &Arc<MapIndex>) -> bool {
        self.index.ptr_eq(&Arc::downgrade(index))
    }
    pub fn source_hash(&self) -> [u8; 32] {
        self.source
    }
    pub fn retained_bytes(&self) -> usize {
        size_of::<Self>()
            + size_of::<MapIndex>()
            + 16
            + self.piers.capacity() * size_of::<Pier>()
            + self
                .parapets
                .iter()
                .map(|p| p.line.capacity() * size_of::<Point>())
                .sum::<usize>()
    }
    pub fn overlaps(&self, b: [f64; 4]) -> bool {
        b[0] <= self.bounds[2]
            && b[2] >= self.bounds[0]
            && b[1] <= self.bounds[3]
            && b[3] >= self.bounds[1]
    }
    pub fn place(&self, p: Point, flood: bool) -> Result<Placement> {
        self.place_counted(p, flood, &mut 0)
    }
    pub fn place_counted(&self, p: Point, flood: bool, work: &mut u64) -> Result<Placement> {
        let charge = |w: &mut u64| -> Result<()> {
            *w = w
                .checked_add(1)
                .context("Charles placement work overflow")?;
            ensure!(*w <= 20_000_000, "Charles placement work cap");
            Ok(())
        };
        charge(work)?;
        ensure!(
            self.index.strong_count() > 0,
            "Charles lamp map owner retired"
        );
        ensure!(
            p.into_iter().all(f64::is_finite),
            "Charles actual lamp point"
        );
        if !self.overlaps([p[0], p[1], p[0], p[1]]) {
            return Ok(Placement::Unchanged);
        }
        if flood {
            for pier in &self.piers {
                charge(work)?;
                if pier.cutter.is_some()
                    && norm([
                        p[0] - (pier.base[0][0] + pier.base[1][0]) * 0.5,
                        p[1] - (pier.base[0][1] + pier.base[1][1]) * 0.5,
                    ]) < 16.
                {
                    return Ok(Placement::Suppressed);
                }
            }
            return Ok(Placement::Unchanged);
        }
        let mut best = 2.5;
        let mut result = Placement::Unchanged;
        for parapet in &self.parapets {
            for line in parapet.line.windows(2) {
                charge(work)?;
                let a = line[0];
                let b = line[1];
                let d = [b[0] - a[0], b[1] - a[1]];
                let len2 = d[0] * d[0] + d[1] * d[1];
                if len2 == 0. {
                    continue;
                }
                let u = ((p[0] - a[0]) * d[0] + (p[1] - a[1]) * d[1]) / len2;
                if !(0. ..=1.).contains(&u) {
                    continue;
                }
                let q = [a[0] + d[0] * u, a[1] + d[1] * u];
                let distance = norm([p[0] - q[0], p[1] - q[1]]);
                if distance >= best {
                    continue;
                }
                let len = len2.sqrt();
                let mut n = [-d[1] / len, d[0] / len];
                if n[0] * parapet.out[0] + n[1] * parapet.out[1] < 0. {
                    n = n.map(|v| -v);
                }
                best = distance;
                result = Placement::Parapet([q[0] - n[0] * 0.175, q[1] - n[1] * 0.175]);
            }
        }
        Ok(result)
    }
    pub fn on_charles(&self, p: Point, edge: Point, bounds: [f64; 4]) -> bool {
        for side in &self.parapets {
            for line in side.line.windows(2) {
                let a = line[0];
                let b = line[1];
                if a[0].max(b[0]) < bounds[0] - 3.
                    || a[0].min(b[0]) > bounds[2] + 3.
                    || a[1].max(b[1]) < bounds[1] - 3.
                    || a[1].min(b[1]) > bounds[3] + 3.
                {
                    continue;
                }
                let d = [b[0] - a[0], b[1] - a[1]];
                let len2 = d[0] * d[0] + d[1] * d[1];
                let dot = edge[0] * d[0] + edge[1] * d[1];
                if dot * dot < 0.65 * (edge[0] * edge[0] + edge[1] * edge[1]) * len2 {
                    continue;
                }
                let t = (((p[0] - a[0]) * d[0] + (p[1] - a[1]) * d[1])
                    / if len2 == 0. { 1. } else { len2 })
                .clamp(0., 1.);
                if (p[0] - a[0] - t * d[0]).powi(2) + (p[1] - a[1] - t * d[1]).powi(2) < 2.5 * 2.5 {
                    return true;
                }
            }
        }
        false
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    #[ignore = "actual local Ujezd/Praha survey; CPU only"]
    fn actual_source_praha_relocation_and_ujezd_absence() -> Result<()> {
        use std::{io::Read, path::PathBuf};
        let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../public/data");
        for (area, expected) in [("ujezd", (0, 0)), ("praha", (33, 9))] {
            let index = Arc::new(MapIndex::decode(&std::fs::read(
                root.join(format!("{area}_now/index.json")),
            )?)?);
            let bridge = Bridge::prepare(&index)?;
            let file = std::fs::File::open(root.join(format!("{area}_now/lamps.bin.gz")))?;
            let mut decoder = flate2::read::GzDecoder::new(file);
            let mut raw = Vec::new();
            decoder.read_to_end(&mut raw)?;
            let n = u32::from_le_bytes(raw[..4].try_into()?) as usize;
            assert_eq!(raw.len(), 4 + n * 9);
            let mut relocated = 0;
            let mut suppressed = 0;
            for i in 0..n {
                let k = raw[4 + n * 8 + i];
                if [5, 6].contains(&k) {
                    continue;
                }
                let p = std::array::from_fn(|j| {
                    f32::from_le_bytes(
                        raw[4 + i * 8 + j * 4..8 + i * 8 + j * 4]
                            .try_into()
                            .unwrap(),
                    ) as f64
                });
                if let Some(b) = &bridge {
                    match b.place(p, k == 4)? {
                        Placement::Parapet(q) => {
                            assert!(q.into_iter().all(f64::is_finite));
                            relocated += 1;
                        }
                        Placement::Suppressed => suppressed += 1,
                        _ => (),
                    }
                }
            }
            assert_eq!((relocated, suppressed), expected);
            eprintln!(
                "{area} realSource bridge={},33/9 counters={relocated}/{suppressed},retained={}",
                bridge.is_some(),
                bridge.as_ref().map_or(0, Bridge::retained_bytes)
            );
        }
        Ok(())
    }
}
