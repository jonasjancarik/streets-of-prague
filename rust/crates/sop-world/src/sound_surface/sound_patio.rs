use super::{Error, Polygon, Result, SoundTile, distance, in_ring};
use std::collections::BTreeMap;
pub(super) fn hash(s: &str) -> f64 {
    let mut h = 2166136261u32;
    for u in s.encode_utf16() {
        h ^= u32::from(u);
        h = h.wrapping_mul(16777619);
    }
    f64::from(h % 100000) / 100000.0
}
pub(super) fn patios(tile: &SoundTile) -> Result<Vec<Polygon>> {
    let mut by_id = BTreeMap::new();
    for (i, b) in tile.buildings.iter().enumerate() {
        if let Some(id) = b.id.as_deref().filter(|s| !s.is_empty()) {
            by_id.insert(id, i);
        }
    }
    let mut out = Vec::new();
    let mut work = 0usize;
    for plot in &tile.plots {
        let Some(gate) = &plot.gate else { continue };
        let Some(&own) = by_id.get(plot.b.as_str()) else {
            continue;
        };
        let ring = &tile.buildings[own].rings[0];
        if ring.len() < 3 || hash(&format!("{}/patio", plot.b)) > 0.65 {
            continue;
        }
        let (mut cx, mut cy) = (0.0, 0.0);
        for p in ring {
            cx += p[0];
            cy += p[1];
        }
        cx /= ring.len() as f64;
        cy /= ring.len() as f64;
        let gx = gate[0] - cx;
        let gy = gate[1] - cy;
        let gl = distance(gx, gy);
        let gl = if gl == 0.0 { 1.0 } else { gl };
        let mut best = None;
        let mut best_dot = 0.3;
        for i in 0..ring.len() {
            let a = ring[i];
            let b = ring[(i + 1) % ring.len()];
            let len = distance(b[0] - a[0], b[1] - a[1]);
            if len < 4.0 {
                continue;
            }
            let mut nx = (b[1] - a[1]) / len;
            let mut ny = -(b[0] - a[0]) / len;
            if nx * ((a[0] + b[0]) / 2.0 - cx) + ny * ((a[1] + b[1]) / 2.0 - cy) < 0.0 {
                nx = -nx;
                ny = -ny;
            }
            let away = -(nx * gx + ny * gy) / gl;
            if away > best_dot {
                best_dot = away;
                best = Some((a, b, nx, ny));
            }
        }
        let Some((a, b, nx, ny)) = best else { continue };
        let len = distance(b[0] - a[0], b[1] - a[1]);
        let half = (len * 0.7).min(8.0) / 2.0;
        let ux = (b[0] - a[0]) / len;
        let uy = (b[1] - a[1]) / len;
        let mx = (a[0] + b[0]) / 2.0 + nx * 0.05;
        let my = (a[1] + b[1]) / 2.0 + ny * 0.05;
        let quad = vec![
            [mx - ux * half, my - uy * half],
            [mx + ux * half, my + uy * half],
            [mx + ux * half + nx * 3.0, my + uy * half + ny * 3.0],
            [mx - ux * half + nx * 3.0, my - uy * half + ny * 3.0],
        ];
        let probes = [
            quad[0],
            quad[1],
            quad[2],
            quad[3],
            [mx + nx * 3.0 / 2.0, my + ny * 3.0 / 2.0],
        ];
        let mut inside = true;
        for p in probes {
            work = work.saturating_add(plot.ring.len());
            if work > 16_777_216 {
                return Err(Error::Limit);
            }
            if !in_ring(p[0], p[1], &plot.ring) {
                inside = false;
                break;
            }
        }
        if !inside {
            continue;
        }
        let mut blocked = false;
        for (i, b) in tile.buildings.iter().enumerate() {
            if i == own {
                continue;
            }
            for p in probes {
                work = work.saturating_add(b.rings[0].len());
                if work > 16_777_216 {
                    return Err(Error::Limit);
                }
                if in_ring(p[0], p[1], &b.rings[0]) {
                    blocked = true;
                    break;
                }
            }
            if blocked {
                break;
            }
        }
        if !blocked {
            out.push(vec![quad]);
        }
    }
    Ok(out)
}
