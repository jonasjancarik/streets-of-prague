//! src/map/powerGrid.ts. Surveyed transmission is scenery only. A span
//! always uses both original towers, including on tiles containing neither.
use crate::{AssetSource, MapIndex, Mesh, Vertex, render_roles, streaming::TileId};
use anyhow::{Context, Result, ensure};
use glam::{DVec3, Vec3};
use serde::Deserialize;
use std::{collections::BTreeMap, mem::size_of};

type Tower = [f64; 5];
type Span = (usize, usize, f64, f64);
#[derive(Debug, Deserialize)]
struct Tile {
    t: Vec<usize>,
    w: Vec<Span>,
}
#[derive(Deserialize)]
struct Survey {
    area: String,
    built: String,
    towers: Vec<Tower>,
    tiles: BTreeMap<String, Tile>,
}
#[derive(Debug)]
pub(crate) struct Grid {
    towers: Vec<Tower>,
    tiles: Vec<(TileId, Tile)>,
}

pub(super) async fn fetch(source: &impl AssetSource, index: &MapIndex) -> Option<Grid> {
    // Same optional survey policy as tiles.ts. Never combine vintages.
    let bytes = source.read("power.json").await.ok()?;
    Grid::decode(&bytes, &index.area, &index.built).ok()
}
impl Grid {
    fn decode(bytes: &[u8], area: &str, built: &str) -> Result<Self> {
        ensure!(
            bytes.len() <= 4 * 1024 * 1024,
            "transmission transport bound"
        );
        let s: Survey = serde_json::from_slice(bytes)?;
        ensure!(
            s.area == area && s.built == built,
            "transmission survey mismatch"
        );
        ensure!(
            s.towers
                .iter()
                .all(|t| t.iter().all(|x| x.is_finite()) && (8.0..=85.).contains(&t[3])),
            "invalid surveyed tower"
        );
        let mut tiles = Vec::new();
        tiles.try_reserve_exact(s.tiles.len())?;
        let n = s.towers.len();
        for (key, tile) in s.tiles {
            let (i, j) = key.split_once('_').context("transmission tile key")?;
            let id = TileId(i.parse()?, j.parse()?);
            ensure!(
                tile.t.iter().all(|&id| id < n)
                    && tile.w.iter().all(|&(a, b, x, y)| a < n
                        && b < n
                        && a != b
                        && x >= 0.
                        && x < y
                        && y <= 1.),
                "invalid transmission reference"
            );
            tiles.push((id, tile));
        }
        tiles.sort_unstable_by_key(|r| r.0);
        ensure!(
            tiles.windows(2).all(|p| p[0].0 != p[1].0),
            "duplicate transmission tile"
        );
        Ok(Self {
            towers: s.towers,
            tiles,
        })
    }
    pub(super) fn retained_bytes(&self) -> usize {
        size_of::<Self>()
            + self.towers.capacity() * size_of::<Tower>()
            + self.tiles.capacity() * size_of::<(TileId, Tile)>()
            + self
                .tiles
                .iter()
                .map(|(_, tile)| {
                    tile.t.capacity() * size_of::<usize>() + tile.w.capacity() * size_of::<Span>()
                })
                .sum::<usize>()
    }

    pub(super) fn prepare(
        &self,
        id: TileId,
        datum: f64,
        ground: impl Fn(f64, f64) -> f64,
        available: usize,
        cancelled: impl Fn() -> bool,
    ) -> Result<Mesh> {
        let Ok(at) = self.tiles.binary_search_by_key(&id, |r| r.0) else {
            return Ok(Mesh::default());
        };
        let tile = &self.tiles[at].1;
        let mut rods = 0usize;
        let length = |a: usize, b: usize| {
            (self.towers[b][0] - self.towers[a][0]).hypot(self.towers[b][1] - self.towers[a][1])
        };
        let divisions = |d: f64, x: f64, y: f64| (d * (y - x) / 9.).ceil().max(1.) as usize;
        for &i in &tile.t {
            rods += 16 * stages(self.towers[i][3]) + 10;
        }
        for &(a, b, x, y) in &tile.w {
            let n = divisions(length(a, b), x, y);
            ensure!(n <= 65536, "pathological transmission span");
            rods = rods.checked_add(n * 3).context("transmission span work")?;
        }
        let count = rods.checked_mul(24).context("transmission vertices")?;
        ensure!(
            rods <= 65536
                && count * size_of::<Vertex>() + size_of::<render_roles::Range>() <= available,
            "transmission worker capacity"
        );
        let mut mesh = Mesh::default();
        mesh.vertices.try_reserve_exact(count)?;
        let color = [118, 124, 124].map(crate::linear);
        for &i in &tile.t {
            ensure!(!cancelled(), "transmission cancelled");
            let tower = self.towers[i];
            let h = tower[3];
            let pt = |a, b, z| point(tower, a, b, z, datum);
            let ring = |t: f64| {
                let half = h * (0.10 * (1. - t) + 0.026);
                CORNERS.map(|[s, q]| pt(s * half, q * half, t * h))
            };
            let mut below = ring(0.);
            for p in &mut below {
                let z = ground(p.x, -p.z);
                if z.is_finite() {
                    p.y = z;
                }
            }
            let n = stages(h);
            for j in 1..=n {
                let top = ring(0.88 * j as f64 / n as f64);
                for k in 0..4 {
                    let next = (k + 1) % 4;
                    rod(&mut mesh, below[k], top[k], 0.075, color)?;
                    rod(&mut mesh, top[k], top[next], 0.045, color)?;
                    rod(&mut mesh, below[k], top[next], 0.036, color)?;
                    rod(&mut mesh, below[next], top[k], 0.036, color)?;
                }
                below = top;
            }
            let left = pt(0., -arm(h), h * 0.86);
            let right = pt(0., arm(h), h * 0.86);
            let head = pt(0., 0., h);
            rod(&mut mesh, left, right, 0.09, color)?;
            for p in [left, right].into_iter().chain(below) {
                rod(&mut mesh, p, head, 0.055, color)?;
            }
            for side in [-1., 0., 1.] {
                let u = side * arm(h);
                rod(
                    &mut mesh,
                    pt(0., u, h * 0.86),
                    pt(0., u, h * 0.81),
                    0.04,
                    color,
                )?;
            }
        }
        for &(a, b, start, end) in &tile.w {
            let from = self.towers[a];
            let to = self.towers[b];
            let d = length(a, b);
            let sag = (d * 0.034).min(14.);
            let n = divisions(d, start, end);
            for side in [-1., 0., 1.] {
                let attachment = |tower: Tower| {
                    let h = tower[3];
                    let (s, c) = tower[4].sin_cos();
                    let sign = if c * (to[0] - from[0]) + s * (to[1] - from[1]) >= 0. {
                        1.
                    } else {
                        -1.
                    };
                    point(tower, 0., sign * side * arm(h), h * 0.81, datum)
                };
                let p = attachment(from);
                let q = attachment(to);
                let at = |t: f64| p + (q - p) * t - DVec3::Y * (4. * sag * t * (1. - t));
                let mut prev = at(start);
                for k in 1..=n {
                    if k % 128 == 1 {
                        ensure!(!cancelled(), "transmission cancelled");
                    }
                    let next = at(start + (end - start) * k as f64 / n as f64);
                    rod(&mut mesh, prev, next, 0.033, color)?;
                    prev = next;
                }
            }
        }
        render_roles::mark(&mut mesh, render_roles::Role::Transmission)?;
        ensure!(
            crate::pavement_laying::mesh_bytes(&mesh) <= available,
            "transmission allocation"
        );
        Ok(mesh)
    }
}
const CORNERS: [[f64; 2]; 4] = [[1., 1.], [-1., 1.], [-1., -1.], [1., -1.]];
fn stages(h: f64) -> usize {
    (h / 5.).ceil() as usize
}
fn arm(h: f64) -> f64 {
    (h * 0.18).min(6.)
}
fn point([x, y, z, _, angle]: Tower, a: f64, b: f64, h: f64, datum: f64) -> DVec3 {
    let (s, c) = angle.sin_cos();
    DVec3::new(x + c * a - s * b, z - datum + h, -(y + s * a + c * b))
}

// THREE.computeVertexNormals first quantizes positions, then adds face
// normals through the shared eight vertices. Expand only after accumulation.
fn rod(mesh: &mut Mesh, a: DVec3, b: DVec3, r: f64, color: [f32; 3]) -> Result<()> {
    let Some(axis) = (b - a).try_normalize() else {
        ensure!(a == b, "invalid transmission axis");
        return Ok(());
    };
    let u = if axis.y.abs() < 0.9 {
        DVec3::Y
    } else {
        DVec3::X
    }
    .cross(axis)
    .normalize()
        * r;
    let v = axis.cross(u);
    let pos: [Vec3; 8] = std::array::from_fn(|i| {
        let [s, t] = CORNERS[i % 4];
        ([a, b][i / 4] + u * s + v * t).as_vec3()
    });
    ensure!(
        pos.iter().all(|p| p.is_finite()),
        "nonfinite transmission rod"
    );
    let mut normals = [Vec3::ZERO; 8];
    let indices = |k: usize| {
        let j = (k + 1) % 4;
        [k, j, j + 4, k, j + 4, k + 4]
    };
    for k in 0..4 {
        for &[x, y, z] in indices(k).as_chunks::<3>().0 {
            let ab = pos[x].as_dvec3() - pos[y].as_dvec3();
            let cb = pos[z].as_dvec3() - pos[y].as_dvec3();
            let face = cb.cross(ab);
            for j in [x, y, z] {
                normals[j] = (normals[j].as_dvec3() + face).as_vec3();
            }
        }
    }
    let normals = normals.map(|n| n.as_dvec3().normalize_or_zero().as_vec3().to_array());
    for k in 0..4 {
        for j in indices(k) {
            mesh.vertices.push(Vertex {
                position: pos[j].to_array(),
                normal: normals[j],
                color,
                uv: [0.; 2],
            });
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    const RAW:&[u8]=br#"{"area":"praha","built":"a","towers":[[0,0,180,10,0],[90,0,180,10,0]],"tiles":{"0_0":{"t":[0],"w":[[0,1,0,0.5]]},"1_0":{"t":[],"w":[[0,1,0.5,1]]}}}"#;
    #[test]
    fn slope_does_not_move_attachments_or_clipped_sag() {
        let grid = Grid::decode(RAW, "praha", "a").unwrap();
        let tile = |i, h| {
            grid.prepare(TileId(i, 0), 180., |_, _| h, 4 << 20, || false)
                .unwrap()
        };
        let first = tile(0, 0.);
        let second = tile(1, 0.);
        let raised = tile(0, 2.);
        let tower = (2 * 16 + 10) * 24;
        assert_eq!(first.vertices.len(), tower + 3 * 5 * 24);
        assert_eq!(second.vertices.len(), 3 * 5 * 24);
        assert_ne!(first.vertices[0].position, raised.vertices[0].position);
        for (a, b) in first.vertices[tower..]
            .iter()
            .zip(&raised.vertices[tower..])
        {
            assert_eq!(a.position, b.position);
        }
        // Each cropped rod has its own orientation. Compare ring centres.
        let centre = |m: &Mesh, at: usize, high: bool| {
            let ids = if high { [5, 2, 8, 14] } else { [0, 1, 7, 13] };
            ids.map(|i| Vec3::from_array(m.vertices[at + i].position))
                .into_iter()
                .sum::<Vec3>()
                / 4.
        };
        for s in 0..3 {
            let end = centre(&first, tower + (s * 5 + 4) * 24, true);
            let start = centre(&second, s * 5 * 24, false);
            assert!(end.distance(start) < 1e-5);
            assert!((end.y - (8.1 - 90. * 0.034)).abs() < 1e-5);
        }
        assert_eq!(first.render_roles[0].role, render_roles::Role::Transmission);
        assert!(
            grid.prepare(TileId(0, 0), 180., |_, _| 0., 1, || false)
                .is_err()
        );
        assert!(
            grid.prepare(TileId(0, 0), 180., |_, _| 0., 4 << 20, || true)
                .is_err()
        );
        assert!(Grid::decode(RAW, "praha", "b").is_err());
    }
}
