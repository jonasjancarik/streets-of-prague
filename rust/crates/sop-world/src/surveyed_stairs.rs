//! Source map/stairs.ts surveyedStairGeometry, prepared once per loaded tile.
//! The native caller supplies its actual ground heights; no terrain is flattened.
#[cfg(not(target_arch="wasm32"))]
pub(crate) mod mapped;
use anyhow::{Result, ensure};
use serde::{Deserialize, Serialize};
use std::mem::size_of;
const BYTES: usize = 128 * 1024 * 1024;
pub(crate) const SOURCE_PREPARATION_BYTES:usize=32*1024*1024;
const WORK: usize = 100_000_000;
#[derive(Debug, Deserialize, Serialize)]
pub struct Flight {
    pub t: Vec<Vec<f64>>,
    pub n: Vec<Vec<f64>>,
}
#[derive(Default, Serialize, Deserialize)]
pub struct Arrays {
    pub position: Vec<[f32; 3]>,
    pub normal: Vec<[f32; 3]>,
    pub index: Vec<u32>,
    pub track_coord: Vec<f32>,
}
#[derive(Default, Serialize, Deserialize)]
pub struct Prepared {
    pub body: Arrays,
    pub edges: Arrays,
}
impl Prepared{pub(crate) fn retained_bytes(&self)->usize{size_of::<Self>()+[&self.body,&self.edges].into_iter().map(|a|a.position.capacity()*12+a.normal.capacity()*12+a.index.capacity()*4+a.track_coord.capacity()*4).sum::<usize>()}}
fn vector<T>(n: usize) -> Result<Vec<T>> {
    let mut v = Vec::new();
    v.try_reserve_exact(n)?;
    Ok(v)
}
impl Arrays {
    fn new(vertices: usize, indices: usize, track: bool) -> Result<Self> {
        Ok(Self {
            position: vector(vertices)?,
            normal: vector(vertices)?,
            index: vector(indices)?,
            track_coord: vector(if track { vertices } else { 0 })?,
        })
    }
    fn face(
        &mut self,
        p: &[[f64; 3]],
        n: [f64; 3],
        stone: Option<(usize, [f64; 2], [f64; 2])>,
        emit: &mut impl FnMut([[f64; 3]; 3], [f64; 3]) -> Result<()>,
    ) -> Result<()> {
        let offset = self.position.len() as u32;
        for &[x, h, y] in p {
            self.position.push([x as f32, h as f32, -y as f32]);
            self.normal.push([n[0] as f32, n[1] as f32, -n[2] as f32]);
            if let Some((step, m, a)) = stone {
                let across = (x - m[0]) * a[0] + (y - m[1]) * a[1];
                self.track_coord
                    .push((step as f64 * 16. + 8. + across.clamp(-7.9, 7.9)) as f32);
            }
        }
        let [a, b, c] = [p[0], p[1], p[2]];
        let u = [b[0] - a[0], b[1] - a[1], -(b[2] - a[2])];
        let v = [c[0] - a[0], c[1] - a[1], -(c[2] - a[2])];
        let cross = [
            u[1] * v[2] - u[2] * v[1],
            u[2] * v[0] - u[0] * v[2],
            u[0] * v[1] - u[1] * v[0],
        ];
        let flip = cross[0] * n[0] + cross[1] * n[1] - cross[2] * n[2] < 0.;
        for k in 1..p.len() - 1 {
            let ids = if flip { [0, k + 1, k] } else { [0, k, k + 1] };
            emit(ids.map(|i| [p[i][0], p[i][2], p[i][1]]), [n[0], n[2], n[1]])?;
            self.index.extend(ids.map(|i| offset + i as u32));
        }
        Ok(())
    }
    pub fn mesh(&self, color: [u8; 3]) -> Result<crate::Mesh> {
        ensure!(
            self.position.len() == self.normal.len(),
            "stair normal count"
        );
        ensure!(self.track_coord.is_empty() || self.track_coord.len() == self.position.len(), "stair stone coordinate count");
        let mut mesh = crate::Mesh::default();
        mesh.vertices.try_reserve_exact(self.index.len())?;
        let color = color.map(crate::linear);
        for &i in &self.index {
            let i = i as usize;
            ensure!(i < self.position.len(), "stair index range");
            mesh.vertices.push(crate::Vertex {
                position: self.position[i],
                normal: self.normal[i],
                color,
                // Source packed granite coordinate; the nose overlay has none.
                uv: [self.track_coord.get(i).copied().unwrap_or(0.), 0.],
            });
        }
        if !self.track_coord.is_empty() && !mesh.vertices.is_empty() {
            mesh.materials.try_reserve_exact(1)?;
            mesh.materials.push(crate::MaterialRange { vertices: 0..mesh.vertices.len(), family: crate::MaterialFamily::GraniteTread });
        }
        Ok(mesh)
    }
}

/// Bounds cover input rows, triangulation work, all output arrays, expanded
/// native Mesh copies and temporary ring/height/triangulation buffers together.
/// Certified nonfinite height samples follow the source's finite guards.
/// A provider failure aborts unpublished output; it is never a zero-ground guess.
pub fn prepare(
    flights: &[Flight],
    reference: f64,
    height: impl FnMut(f64, f64) -> Result<f64>,
) -> Result<Prepared> {
    prepare_inner(flights, reference, height, |_, _| Ok(()), BYTES)
}
/// Cold source triangle visitor before Float32 output, sharing every authored
/// face and final winding decision with the ordinary renderer path. The caller
/// must charge retained visitor output separately; errors abort the candidate.
pub(crate) fn prepare_with_source(
    flights: &[Flight],
    reference: f64,
    height: impl FnMut(f64, f64) -> Result<f64>,
    emit: impl FnMut([[f64; 3]; 3], [f64; 3]) -> Result<()>,
) -> Result<Prepared> {
    prepare_inner(flights, reference, height, emit, SOURCE_PREPARATION_BYTES)
}
fn prepare_inner(
    flights: &[Flight],
    reference: f64,
    mut height: impl FnMut(f64, f64) -> Result<f64>,
    mut emit: impl FnMut([[f64; 3]; 3], [f64; 3]) -> Result<()>,
    byte_limit: usize,
) -> Result<Prepared> {
    ensure!(
        reference.is_finite() && reference.abs() <= 1e6 && flights.len() <= 4096,
        "stair input bounds"
    );
    let (mut points, mut treads, mut vertices, mut indices, mut work, mut input_bytes) =
        (0usize, 0usize, 0usize, 0usize, 0usize, size_of_val(flights));
    for flight in flights {
        ensure!(
            flight.t.len() <= 4096 && flight.n.len() <= 4096,
            "stair flight bounds"
        );
        work += flight.n.len() * flight.t.len() + flight.t.len() * 5;
        ensure!(work <= WORK, "stair height matching budget");
        treads += flight.t.len();
        input_bytes += (flight.t.capacity() + flight.n.capacity()) * size_of::<Vec<f64>>();
        for (rows, body) in [(&flight.t, true), (&flight.n, false)] {
            for row in rows {
                ensure!(
                    !row.is_empty()
                        && row.len() % 2 == 1
                        && row.len() <= 1025
                        && row.iter().all(|v| v.is_finite() && v.abs() <= 1e6),
                    "malformed surveyed stair row"
                );
                let n = (row.len() - 1) / 2;
                points += n;
                input_bytes += row.capacity() * 8;
                vertices += if body { n * 7 } else { n * 4 };
                indices += if body { n * 9 } else { n * 6 };
                work += n * n * 16 + n * 64 + 1;
                ensure!(
                    points <= 262144 && treads <= 65536 && work <= WORK,
                    "stair work/count budget"
                );
            }
        }
    }
    let peak = input_bytes
        + vertices * 28
        + indices * 4
        + indices * size_of::<crate::Vertex>()
        + size_of::<crate::MaterialRange>()
        + points * 512
        + treads * 64;
    ensure!(
        peak <= byte_limit && vertices <= 4_000_000 && indices <= 12_000_000,
        "stair byte budget"
    );
    // Each output has the combined upper bound. Charge both reservations.
    ensure!(
        peak + vertices * 28 + indices * 4 <= byte_limit,
        "stair output capacity budget"
    );
    let mut out = Prepared {
        body: Arrays::new(vertices, indices, true)?,
        edges: Arrays::new(vertices, indices, false)?,
    };
    let mut axis = [1., 0.];
    for flight in flights {
        let mut rings = vector::<Vec<[f64; 2]>>(flight.t.len())?;
        let (mut need, mut lift, mut tops, mut middles) = (
            vector(flight.t.len())?,
            vector(flight.t.len())?,
            vector(flight.t.len())?,
            vector(flight.t.len())?,
        );
        for row in &flight.t {
            let mut ring = vector((row.len() - 1) / 2)?;
            for p in row[1..].as_chunks::<2>().0 {
                ring.push([p[0], p[1]]);
            }
            let mut g = f64::NEG_INFINITY;
            for &[x, y] in &ring {
                let h = height(x, y)?;
                if h.is_finite() {
                    g = g.max(h);
                }
            }
            need.push(if g.is_finite() {
                g + 0.02 - (row[0] - reference)
            } else {
                0.
            });
            let mut m = [0., 0.];
            for p in &ring {
                m[0] += p[0] / ring.len() as f64;
                m[1] += p[1] / ring.len() as f64;
            }
            middles.push(m);
            rings.push(ring);
        }
        for k in 0..need.len() {
            let mut sum = 0.;
            let mut n = 0;
            for v in &need[k.saturating_sub(2)..=(k + 2).min(need.len() - 1)] {
                sum += v;
                n += 1;
            }
            let v = (sum / n as f64).max(need[k]);
            lift.push(v);
            tops.push(flight.t[k][0] - reference + v);
        }
        for (k, ring) in rings.iter().enumerate() {
            if ring.len() < 3 {
                continue;
            }
            let top = tops[k];
            let mut longest = 0.;
            let mut area = 0.;
            for i in 0..ring.len() {
                let j = if i == 0 { ring.len() - 1 } else { i - 1 };
                let dx = ring[i][0] - ring[j][0];
                let dy = ring[i][1] - ring[j][1];
                let l = crate::source_math::hypot2(dx, dy);
                if l > longest {
                    longest = l;
                    axis = [dx / l, dy / l];
                }
                area += ring[j][0] * ring[i][1] - ring[i][0] * ring[j][1];
            }
            let stone = Some((k, middles[k], axis));
            let end = ring.len() - usize::from(ring.first() == ring.last());
            let mut flat = vector::<f64>(end * 2)?;
            for p in &ring[..end] {
                flat.extend_from_slice(p);
            }
            let tri = earcutr::earcut(&flat, &[], 2)
                .map_err(|e| anyhow::anyhow!("stair triangulation: {e:?}"))?;
            ensure!(
                tri.len() <= ring.len() * 3 && tri.iter().all(|&v| v < end),
                "stair triangulation bounds"
            );
            for t in tri.as_chunks::<3>().0 {
                let p = [t[0], t[1], t[2]].map(|v| [ring[v][0], top, ring[v][1]]);
                out.body.face(&p, [0., 1., 0.], stone, &mut emit)?;
            }
            let mut bottom = vector(ring.len())?;
            for &[x, y] in ring {
                let g = height(x, y)?;
                bottom.push(if g.is_finite() { g.min(top) - 0.005 } else { top - 0.3 });
            }
            for i in 0..ring.len() {
                let j = if i == 0 { ring.len() - 1 } else { i - 1 };
                let [ax, ay] = ring[j];
                let [bx, by] = ring[i];
                let l = crate::source_math::hypot2(bx - ax, by - ay);
                if l < 1e-3 {
                    continue;
                }
                let n = if area > 0. {
                    [(by - ay) / l, 0., (ax - bx) / l]
                } else {
                    [(ay - by) / l, 0., (bx - ax) / l]
                };
                out.body.face(
                    &[
                        [ax, top, ay],
                        [bx, top, by],
                        [bx, bottom[i], by],
                        [ax, bottom[j], ay],
                    ],
                    n,
                    stone,
                    &mut emit,
                )?;
            }
        }
        for nose in &flight.n {
            let mut best = 0.;
            let mut distance = f64::INFINITY;
            for (k, tread) in flight.t.iter().enumerate() {
                let d = ((tread[0] - reference) - (nose[0] - reference)).abs();
                if d < distance {
                    distance = d;
                    best = lift[k];
                }
            }
            let h = nose[0] - reference + best + 0.004;
            for i in 1..(nose.len() - 1) / 2 {
                let [ax, ay] = [nose[1 + (i - 1) * 2], nose[2 + (i - 1) * 2]];
                let [bx, by] = [nose[1 + i * 2], nose[2 + i * 2]];
                let l = crate::source_math::hypot2(bx - ax, by - ay);
                if l < 1e-3 {
                    continue;
                }
                let ox = -(by - ay) / l * 0.03;
                let oy = (bx - ax) / l * 0.03;
                out.edges.face(
                    &[
                        [ax + ox, h, ay + oy],
                        [bx + ox, h, by + oy],
                        [bx - ox, h, by - oy],
                        [ax - ox, h, ay - oy],
                    ],
                    [0., 1., 0.],
                    None,
                    &mut emit,
                )?;
            }
        }
    }
    ensure!(
        out.body
            .position
            .iter()
            .chain(&out.edges.position)
            .flatten()
            .all(|v| v.is_finite()),
        "nonfinite native stair geometry"
    );
    Ok(out)
}

#[cfg(test)]
mod material_tests {
    #[test]
    fn authentic_packed_coordinates_keep_vertices_and_nose_distinct() {
        let mut arrays = super::Arrays {
            position: vec![[0., 1., 0.], [1., 1., 0.], [0., 1., 1.]],
            normal: vec![[0., 1., 0.]; 3], index: vec![0, 1, 2], track_coord: vec![23., 24., 25.],
        };
        let granite = arrays.mesh([0xac, 0xa5, 0x96]).unwrap();
        assert_eq!(granite.materials.len(), 1);
        assert_eq!(granite.materials[0].family, crate::MaterialFamily::GraniteTread);
        assert_eq!(granite.materials[0].vertices, 0..3);
        for (i, vertex) in granite.vertices.iter().enumerate() {
            assert_eq!(vertex.position, arrays.position[i]); assert_eq!(vertex.normal, arrays.normal[i]);
            assert_eq!(vertex.uv, [arrays.track_coord[i], 0.]);
        }
        arrays.track_coord.clear();
        let nose = arrays.mesh([0xbd, 0xb6, 0xa8]).unwrap();
        assert!(nose.materials.is_empty());
        for (a, b) in granite.vertices.iter().zip(nose.vertices) { assert_eq!(a.position, b.position); assert_eq!(a.normal, b.normal); }
        arrays.track_coord.push(23.);
        assert!(arrays.mesh([0xac, 0xa5, 0x96]).is_err());
    }
}
