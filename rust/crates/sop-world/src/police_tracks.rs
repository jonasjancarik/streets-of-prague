//! Source Trams.trackNear's immutable raw line segments, without timetable actors.
use crate::{MapIndex, asset_hash::sha256};
use anyhow::{Result, ensure};
use std::{
    mem::size_of,
    sync::{Arc, Weak},
};
/// The surveyed curves of December 23 take 3.4 MB for 170,000 segments, 45,600 of them different.
pub const READ_BYTES: usize = 4 * 1024 * 1024;
const MAX_SEGMENTS: usize = 262_144;
pub const PREPARATION_BYTES: usize = 32 * 1024 * 1024;
#[derive(serde::Deserialize)]
struct Document {
    lines: Vec<Line>,
}
#[derive(serde::Deserialize)]
struct Line {
    pts: Vec<[f64; 2]>,
}
pub struct PreparedTracks {
    map: Weak<MapIndex>,
    hash: [u8; 32],
    segments: Vec<[[f64; 2]; 2]>,
}
impl PreparedTracks {
    /// Caller holds PREPARATION_BYTES before decode. Typed points-only serde
    /// ignores unused timetable/text fields. A point needs >=6 input bytes, so the
    /// points of 4 MiB (<=2N Vec capacity, 32 bytes each) with the input fit 32 MiB,
    /// and so do MAX_SEGMENTS of 32 bytes beside their points. Lines share most of
    /// their track: each stretch is kept once.
    pub fn prepare(map: &Arc<MapIndex>, bytes: &[u8]) -> Result<Self> {
        ensure!(bytes.len() <= READ_BYTES, "Source track encoded envelope");
        let parsed: Document = serde_json::from_slice(bytes)?;
        let n = parsed
            .lines
            .iter()
            .map(|l| l.pts.len().saturating_sub(1))
            .sum::<usize>();
        ensure!(
            parsed.lines.len() <= 512
                && parsed
                    .lines
                    .iter()
                    .all(|l| l.pts.len() <= 16384 && l.pts.iter().flatten().all(|v| v.is_finite()))
                && n <= MAX_SEGMENTS,
            "actual complete Source track geometry"
        );
        let mut segments = Vec::new();
        segments.try_reserve_exact(n)?;
        ensure!(
            segments.capacity() == n,
            "actual Source track segment allocation"
        );
        for line in &parsed.lines {
            segments.extend(line.pts.windows(2).map(|p| {
                if order(&p[0], &p[1]).is_le() { [p[0], p[1]] } else { [p[1], p[0]] }
            }));
        }
        drop(parsed);
        segments.sort_unstable_by(|a, b| order(&a[0], &b[0]).then_with(|| order(&a[1], &b[1])));
        segments.dedup();
        segments.shrink_to_fit();
        Ok(Self {
            map: Arc::downgrade(map),
            hash: sha256(bytes),
            segments,
        })
    }
    pub fn owns_map(&self, map: &Arc<MapIndex>) -> bool {
        self.map.upgrade().is_some_and(|p| Arc::ptr_eq(&p, map))
    }
    pub fn source_hash(&self) -> [u8; 32] {
        self.hash
    }
    pub fn segments(&self) -> usize {
        self.segments.len()
    }
    pub fn retained_bytes(&self) -> usize {
        size_of::<Self>() + self.segments.capacity() * size_of::<[[f64; 2]; 2]>()
    }
    pub fn near(&self, point: [f64; 2], radius: f64) -> Result<bool> {
        ensure!(
            point.into_iter().chain([radius]).all(f64::is_finite) && (0. ..=16.).contains(&radius),
            "Source track query"
        );
        Ok(self
            .segments
            .iter()
            .any(|s| near_segment(point, radius, s[0], s[1])))
    }
}
fn order(a: &[f64; 2], b: &[f64; 2]) -> std::cmp::Ordering {
    a[0].total_cmp(&b[0]).then(a[1].total_cmp(&b[1]))
}
/// SAME Source narrow predicate; the20m JS hash only accelerates this test.
pub fn near_segment(point: [f64; 2], radius: f64, a: [f64; 2], b: [f64; 2]) -> bool {
    // Most of the city is nowhere near: a box test first, a millimetre wide of the answer.
    let reach = radius + 0.001;
    if (0..2).any(|i| point[i] < a[i].min(b[i]) - reach || point[i] > a[i].max(b[i]) + reach) {
        return false;
    }
    let u = [b[0] - a[0], b[1] - a[1]];
    let d = u[0] * u[0] + u[1] * u[1];
    let d = if d == 0. { 1. } else { d };
    let t = (((point[0] - a[0]) * u[0] + (point[1] - a[1]) * u[1]) / d).clamp(0., 1.);
    (a[0] + u[0] * t - point[0]).hypot(a[1] + u[1] * t - point[1]) < radius
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_box_test_never_changes_the_answer() {
        let plain = |p: [f64; 2], radius: f64, a: [f64; 2], b: [f64; 2]| {
            let u = [b[0] - a[0], b[1] - a[1]];
            let d = u[0] * u[0] + u[1] * u[1];
            let d = if d == 0. { 1. } else { d };
            let t = (((p[0] - a[0]) * u[0] + (p[1] - a[1]) * u[1]) / d).clamp(0., 1.);
            (a[0] + u[0] * t - p[0]).hypot(a[1] + u[1] * t - p[1]) < radius
        };
        let mut seed = 7u64;
        let mut next = |span: f64| {
            seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
            ((seed >> 33) as f64 / 2f64.powi(31) - 0.5) * span
        };
        let mut hits = 0;
        for _ in 0..200_000 {
            let a = [next(40.), next(40.)];
            let b = [a[0] + next(20.), a[1] + next(20.)];
            let (p, radius) = ([next(40.), next(40.)], next(32.).abs());
            assert_eq!(near_segment(p, radius, a, b), plain(p, radius, a, b));
            hits += usize::from(plain(p, radius, a, b));
        }
        assert!((20_000..180_000).contains(&hits));
    }
}
