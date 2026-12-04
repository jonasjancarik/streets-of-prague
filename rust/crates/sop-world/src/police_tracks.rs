//! Source Trams.trackNear's immutable raw line segments, without timetable actors.
use crate::{MapIndex, asset_hash::sha256};
use anyhow::{Result, ensure};
use std::{
    mem::size_of,
    sync::{Arc, Weak},
};
pub const READ_BYTES: usize = 1024 * 1024;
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
    /// ignores unused timetable/text fields. A point needs >=5 input bytes;
    /// input, <=2N+4/line Vec capacity, exact output and one Vec growth overlap
    /// together fit32MiB under the checked1MiB encoded bound, before allocation.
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
                && n <= READ_BYTES / 5,
            "actual complete Source track geometry"
        );
        let mut segments = Vec::new();
        segments.try_reserve_exact(n)?;
        ensure!(
            segments.capacity() == n,
            "actual Source track segment allocation"
        );
        for line in &parsed.lines {
            segments.extend(line.pts.windows(2).map(|p| [p[0], p[1]]));
        }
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
/// SAME Source narrow predicate; the20m JS hash only accelerates this test.
pub fn near_segment(point: [f64; 2], radius: f64, a: [f64; 2], b: [f64; 2]) -> bool {
    let u = [b[0] - a[0], b[1] - a[1]];
    let d = u[0] * u[0] + u[1] * u[1];
    let d = if d == 0. { 1. } else { d };
    let t = (((point[0] - a[0]) * u[0] + (point[1] - a[1]) * u[1]) / d).clamp(0., 1.);
    (a[0] + u[0] * t - point[0]).hypot(a[1] + u[1] * t - point[1]) < radius
}
