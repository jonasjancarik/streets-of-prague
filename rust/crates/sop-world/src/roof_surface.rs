//! Source roofSurface.ts lookup over the same Float32 world positions as rendering.
//! Prepared off-thread; queries allocate nothing and own no resident tile references.
use anyhow::{Result, ensure};
use std::collections::BTreeMap;
const CELL: f64 = 12.;
const MAX_REFERENCES: usize = 256 * 1024;
#[derive(Default)]
pub struct RoofSurface {
    triangles: Vec<[[f32; 3]; 3]>,
    bins: BTreeMap<i64, Vec<u32>>,
}
fn cell(x: f64) -> i64 {
    (x / CELL).floor() as i64
}
fn key(u: i64, v: i64) -> i64 {
    // Retain source numeric-key semantics, including its deliberate aliasing.
    u * 65536 + v
}
impl RoofSurface {
    /// The source excludes material 10 roof windows and 11 chimneys from support.
    /// This covers raw IPR faces; generated facade/roof details and landmarks are
    /// added by their future builders, rather than treating earth as a roof.
    pub fn ipr(mesh: &crate::Mesh, bytes: &[u8]) -> Result<Self> {
        let triangles = mesh.vertices.len() / 3;
        ensure!(
            mesh.vertices.len().is_multiple_of(3)
                && mesh.vertices.len() <= crate::MAX_ASSET_BYTES / 12,
            "roof position budget exceeded"
        );
        let colors = (8 + triangles * 18 + 3) & !3;
        let legacy = colors + triangles * 3;
        ensure!(
            bytes.len() == legacy || bytes.len() == legacy + triangles,
            "invalid IPR support payload"
        );
        let material = (bytes.len() > legacy).then(|| &bytes[legacy..]);
        let positions: Vec<_> = mesh
            .vertices
            .as_chunks::<3>()
            .0
            .iter()
            .enumerate()
            .filter(|(i, _)| material.is_none_or(|m| !matches!(m[*i] & 15, 10 | 11)))
            .flat_map(|(_, tri)| tri.iter().map(|v| v.position))
            .collect();
        Self::new(&positions)
    }
    pub fn new(positions: &[[f32; 3]]) -> Result<Self> {
        ensure!(
            positions.len().is_multiple_of(3),
            "incomplete roof triangles"
        );
        ensure!(
            std::mem::size_of_val(positions) <= crate::MAX_ASSET_BYTES,
            "roof position budget exceeded"
        );
        ensure!(
            positions
                .iter()
                .flatten()
                .all(|p| p.is_finite() && p.abs() <= 1e9),
            "invalid roof world position"
        );
        let mut this = Self::default();
        let mut references = 0usize;
        for tri in positions.as_chunks::<3>().0 {
            let [a, b, c] = tri.map(|p| [p[0] as f64, -(p[2] as f64)]);
            if (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0]) <= 1e-7 {
                continue;
            }
            let lo = [
                cell(a[0].min(b[0]).min(c[0])),
                cell(a[1].min(b[1]).min(c[1])),
            ];
            let hi = [
                cell(a[0].max(b[0]).max(c[0])),
                cell(a[1].max(b[1]).max(c[1])),
            ];
            let n = ((hi[0] - lo[0] + 1) as usize).checked_mul((hi[1] - lo[1] + 1) as usize);
            references = references.saturating_add(n.unwrap_or(usize::MAX));
            ensure!(
                references <= MAX_REFERENCES,
                "roof bin reference budget exceeded"
            );
            let id = this.triangles.len() as u32;
            this.triangles.push(*tri);
            for u in lo[0]..=hi[0] {
                for v in lo[1]..=hi[1] {
                    this.bins.entry(key(u, v)).or_default().push(id);
                }
            }
        }
        Ok(this)
    }
    pub fn at(&self, x: f64, y: f64) -> f64 {
        if !x.is_finite() || !y.is_finite() || x.abs() > 1e9 || y.abs() > 1e9 {
            return f64::NEG_INFINITY;
        }
        let Some(bin) = self.bins.get(&key(cell(x), cell(y))) else {
            return f64::NEG_INFINITY;
        };
        let mut h = f64::NEG_INFINITY;
        for &i in bin {
            let p = self.triangles[i as usize].map(|v| v.map(f64::from));
            let dx = x - p[0][0];
            let dy = y + p[0][2];
            let ux = p[1][0] - p[0][0];
            let uy = p[0][2] - p[1][2];
            let vx = p[2][0] - p[0][0];
            let vy = p[0][2] - p[2][2];
            let det = ux * vy - uy * vx;
            if det.abs() < 1e-7 {
                continue;
            }
            let u = (dx * vy - dy * vx) / det;
            let v = (ux * dy - uy * dx) / det;
            if u >= 0. && v >= 0. && u + v <= 1. {
                h = h.max(p[0][1] + u * (p[1][1] - p[0][1]) + v * (p[2][1] - p[0][1]));
            }
        }
        h
    }
    /// Conservative tree-node allowance plus actual retained vector capacities.
    pub fn retained_bytes(&self) -> usize {
        self.triangles.capacity() * std::mem::size_of::<[[f32; 3]; 3]>()
            + self.bins.len() * 128
            + self.bins.values().map(|v| v.capacity() * 4).sum::<usize>()
    }
}
