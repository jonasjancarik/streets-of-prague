//! Source river.ts openWater: even/odd rings, with a strict five-metre weir gap.
use crate::bounded::Polygon;
use anyhow::{Result, ensure};
struct Water {
    bounds: [f64; 4],
    rings: Polygon,
}
#[derive(Default)]
pub struct WaterSurface {
    water: Vec<Water>,
    weirs: Vec<Vec<[f64; 2]>>,
}
impl WaterSurface {
    pub fn new(polygons: &[Polygon], weirs: &[Vec<[f64; 2]>]) -> Result<Self> {
        let points = polygons.iter().flatten().map(Vec::len).sum::<usize>()
            + weirs.iter().map(Vec::len).sum::<usize>();
        ensure!(
            points <= crate::MAX_ASSET_BYTES / 16,
            "water point budget exceeded"
        );
        ensure!(
            polygons
                .iter()
                .flatten()
                .flatten()
                .chain(weirs.iter().flatten())
                .flatten()
                .all(|p| p.is_finite()),
            "nonfinite water position"
        );
        let mut water = Vec::with_capacity(polygons.len());
        for rings in polygons {
            let mut bounds = [
                f64::INFINITY,
                f64::INFINITY,
                f64::NEG_INFINITY,
                f64::NEG_INFINITY,
            ];
            for &[x, y] in rings.first().into_iter().flatten() {
                bounds[0] = bounds[0].min(x);
                bounds[1] = bounds[1].min(y);
                bounds[2] = bounds[2].max(x);
                bounds[3] = bounds[3].max(y);
            }
            water.push(Water {
                bounds,
                rings: rings.clone(),
            });
        }
        Ok(Self {
            water,
            weirs: weirs.to_vec(),
        })
    }
    pub fn at(&self, x: f64, y: f64) -> bool {
        if !x.is_finite() || !y.is_finite() {
            return false;
        }
        for w in &self.water {
            let [a, b, c, d] = w.bounds;
            if x < a || y < b || x > c || y > d {
                continue;
            }
            let mut inside = false;
            for r in &w.rings {
                inside ^= crate::bounded::in_ring(r, x, y);
            }
            if !inside {
                continue;
            }
            for w in &self.weirs {
                for pair in w.windows(2) {
                    let [[ax, ay], [bx, by]] = [pair[0], pair[1]];
                    let dx = bx - ax;
                    let dy = by - ay;
                    let length = dx * dx + dy * dy;
                    let k = (((x - ax) * dx + (y - ay) * dy)
                        / if length == 0. { 1. } else { length })
                    .clamp(0., 1.);
                    if (x - ax - dx * k).hypot(y - ay - dy * k) < 5. {
                        return false;
                    }
                }
            }
            return true;
        }
        false
    }
    pub fn retained_bytes(&self) -> usize {
        self.water.capacity() * std::mem::size_of::<Water>()
            + self
                .water
                .iter()
                .map(|w| {
                    w.rings.capacity() * std::mem::size_of::<Vec<[f64; 2]>>()
                        + w.rings.iter().map(|r| r.capacity() * 16).sum::<usize>()
                })
                .sum::<usize>()
            + self.weirs.capacity() * std::mem::size_of::<Vec<[f64; 2]>>()
            + self.weirs.iter().map(|r| r.capacity() * 16).sum::<usize>()
    }
}
