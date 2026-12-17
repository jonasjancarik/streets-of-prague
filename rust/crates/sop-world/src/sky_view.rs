//! Source map/skyView.ts: how much of the sky each ground spot sees (the "sky
//! view factor"), baked once for a tile in its worker. One implementation is
//! shared by the ground's sky-view map (ground_relief) and the walls' share
//! (building_shell::sky), so the two never part.
//!
//! A height field of the terrain plus the grounded buildings of the tile and
//! its neighbours is marched in 16 directions from each 1 m texel; the highest
//! angle to the skyline in a direction gives cos² of it, and the mean of those
//! is the ground's factor. Roofs (field above the land) see the whole sky.
use crate::{bounded::World, building_shell::Shape};
use anyhow::{Result, ensure};
use std::mem::size_of;

/// skyView.ts SKY_STEP: metres a texel of the ground's texture.
pub const STEP: f64 = 1.;
/// skyView.ts SKY_MARGIN: how far beyond the tile the neighbours' buildings count.
pub const MARGIN: usize = 60;
const DIRS: usize = 16;
/// Distances along a ray, closer together near the start.
const REACH: [f64; 15] = [
    1.5, 3., 4.5, 6., 8., 10., 13., 16., 20., 25., 30., 37., 45., 52., 60.,
];
/// Ordinary private field allowance already included in the shell bound.
pub const SCRATCH_LIMIT: usize = 2 * 1024 * 1024;

/// The tile's sky-view texels, `n` x `n` over [x0, y0, x0 + n, y0 + n].
pub struct Field {
    pub n: usize,
    pub texels: Vec<u8>,
}
impl Field {
    pub fn retained_bytes(&self) -> usize {
        size_of::<Self>() + self.texels.capacity()
    }
    /// skyView.ts `at`: bilinear over texel centres, clamped to the tile.
    pub fn at(&self, corner: [f64; 2], x: f64, y: f64) -> f64 {
        let n = self.n;
        let u = (x - corner[0] - 0.5).clamp(0., n as f64 - 1.001);
        let v = (y - corner[1] - 0.5).clamp(0., n as f64 - 1.001);
        let i = u.floor() as usize;
        let j = v.floor() as usize;
        let fu = u - i as f64;
        let fv = v - j as f64;
        let read = |i, j| f64::from(self.texels[j * n + i]);
        ((read(i, j) * (1. - fu) + read(i + 1, j) * fu) * (1. - fv)
            + (read(i, j + 1) * (1. - fu) + read(i + 1, j + 1) * fu) * fv)
            / 255.
    }
}
/// Texels across a tile of this box (skyView.ts `n`).
pub fn extent(r#box: [f64; 4]) -> Result<usize> {
    ensure!(
        r#box.iter().all(|v| v.is_finite()) && r#box[2] > r#box[0] && r#box[3] > r#box[1],
        "sky view actual tile box"
    );
    let n = ((r#box[2] - r#box[0]).max(r#box[3] - r#box[1]) / STEP).ceil() as usize;
    ensure!((2..=1024).contains(&n), "sky view actual tile domain");
    Ok(n)
}
/// Bytes of the temporary land/field scratch plus the texels for this box.
pub fn scratch_bytes(r#box: [f64; 4]) -> Result<usize> {
    let n = extent(r#box)?;
    let w = n + 2 * MARGIN;
    Ok(w * w * 8 + n * n)
}
// At most one crossing per edge. A single reusable scanline is
// released before allocating texels. Unstable sorting needs no heap
// scratch and ties in a list of scalar crossings are interchangeable.
fn crossing_capacity(bounds: [f64; 4], shapes: &[Shape]) -> Result<usize> {
    let mut peak = 0;
    for shape in shapes.iter().filter(|s| s.casts_into(bounds)) {
        let edges = shape
            .rings
            .iter()
            .try_fold(0usize, |n, ring| n.checked_add(ring.len()))
            .ok_or_else(|| anyhow::anyhow!("sky edge count overflow"))?;
        peak = peak.max(edges);
    }
    Ok(peak)
}
pub(crate) fn scratch_for(bounds: [f64; 4], shapes: &[Shape]) -> Result<usize> {
    let n = extent(bounds)?;
    let scan = crossing_capacity(bounds, shapes)?
        .checked_mul(size_of::<f64>())
        .ok_or_else(|| anyhow::anyhow!("sky scanline overflow"))?;
    scratch_bytes(bounds)?
        .checked_add(scan.saturating_sub(n * n))
        .ok_or_else(|| anyhow::anyhow!("sky field scratch overflow"))
}
/// The tile's own ground under the field: Source passes the plain lattice
/// (heightSampler without labels), which `HeightGrid::sample` is.
pub(crate) fn field(
    world: &World,
    shapes: &[Shape],
    charge: &mut dyn FnMut(u64) -> Result<()>,
) -> Result<Field> {
    let tile = &world.tiles[0];
    let b = tile.metadata.r#box;
    let n = extent(b)?;
    let w = n + 2 * MARGIN;
    let ox = b[0] - MARGIN as f64;
    let oy = b[1] - MARGIN as f64;
    let terrain = |x: f64, y: f64| tile.grid.sample(x - b[0], y - b[1]);
    let mut land = Vec::new();
    land.try_reserve_exact(w * w)?;
    for j in 0..w {
        charge(w as u64)?;
        for i in 0..w {
            land.push(terrain(ox + i as f64 + 0.5, oy + j as f64 + 0.5) as f32);
        }
    }
    let mut field = Vec::new();
    field.try_reserve_exact(w * w)?;
    field.extend_from_slice(&land);
    let mut xs = Vec::new();
    xs.try_reserve_exact(crossing_capacity(b, shapes)?)?;
    for s in shapes.iter().filter(|s| s.casts_into(b)) {
        let Some(r) = s.rings.first().filter(|r| !r.is_empty()) else {
            continue;
        };
        // Each building stands on the lowest ground under its outline.
        let top = r
            .iter()
            .map(|p| terrain(p[0], p[1]))
            .fold(f64::INFINITY, f64::min)
            + s.h;
        let lo = r.iter().map(|p| p[1]).fold(f64::INFINITY, f64::min);
        let hi = r.iter().map(|p| p[1]).fold(f64::NEG_INFINITY, f64::max);
        let j0 = ((lo - oy).floor().max(0.) as usize).min(w);
        let j1 = ((hi - oy).floor().max(-1.) as isize).min(w as isize - 1);
        if j1 < j0 as isize {
            continue;
        }
        for j in j0..=j1 as usize {
            let y = oy + j as f64 + 0.5;
            xs.clear();
            for r in &s.rings {
                if r.is_empty() {
                    continue;
                }
                charge(r.len() as u64)?;
                let mut k = r.len() - 1;
                for i in 0..r.len() {
                    let p = r[i];
                    let q = r[k];
                    if (p[1] > y) != (q[1] > y) {
                        xs.push(p[0] + (y - p[1]) / (q[1] - p[1]) * (q[0] - p[0]));
                    }
                    k = i;
                }
            }
            xs.sort_unstable_by(f64::total_cmp);
            for pair in xs.as_chunks::<2>().0 {
                let i0 = ((pair[0] - ox - 0.5).ceil().max(0.) as usize).min(w);
                let i1 = ((pair[1] - ox - 0.5).floor().max(-1.) as isize).min(w as isize - 1);
                for i in i0..w {
                    if i as isize > i1 {
                        break;
                    }
                    field[j * w + i] = field[j * w + i].max(top as f32);
                    charge(1)?;
                }
            }
        }
    }
    drop(xs);
    let mut rays = [[0isize; REACH.len()]; DIRS];
    for (k, ray) in rays.iter_mut().enumerate() {
        let t = (k as f64 + 0.5) * std::f64::consts::TAU / DIRS as f64;
        for (s, d) in REACH.iter().enumerate() {
            ray[s] = (0.5 + t.sin() * d / STEP).floor() as isize * w as isize
                + (0.5 + t.cos() * d / STEP).floor() as isize;
        }
    }

    let mut texels = Vec::new();
    texels.try_reserve_exact(n * n)?;
    texels.resize(n * n, 0u8);
    for j in 0..n {
        charge((n * DIRS * REACH.len()) as u64)?;
        for i in 0..n {
            let c = (j + MARGIN) * w + i + MARGIN;
            // On a roof (or wherever the field stands above the land) the whole sky is in view.
            if field[c] > land[c] + 0.5 {
                texels[j * n + i] = 255;
                continue;
            }
            let z0 = f64::from(land[c]) + 0.3;
            let mut sum = 0.;
            for ray in &rays {
                let mut t = 0f64;
                for (s, &offset) in ray.iter().enumerate() {
                    t = t.max((f64::from(field[(c as isize + offset) as usize]) - z0) / REACH[s]);
                }
                sum += 1. / (1. + t * t);
            }
            texels[j * n + i] = (255. * sum / DIRS as f64 + 0.5).floor() as u8;
        }
    }
    Ok(Field { n, texels })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn scanline_peak_includes_holes_and_reuses_space_across_shapes_and_texels() {
        let building = || {
            serde_json::from_str::<Shape>(
                r#"{"h":3,"rings":[[[0,0],[1,0],[1,1],[0,1]],[[0.1,0.1],[0.2,0.2],[0.2,0.1]]]}"#,
            )
            .unwrap()
        };
        let shapes = [building(), building()];
        let small = [0., 0., 4., 4.];
        assert_eq!(
            scratch_for(small, &shapes).unwrap(),
            scratch_bytes(small).unwrap() - 16 + 7 * 8
        );
        let ordinary = [0., 0., 250., 250.];
        assert_eq!(
            scratch_for(ordinary, &shapes).unwrap(),
            scratch_bytes(ordinary).unwrap()
        );
    }
}
