//! Source ground.ts polygon triangulation and edge subdivision, before draping.
//! Keep double coordinates until the final Float32 upload; normals are explicitly
//! upward, as in the reference, rather than recomputed from each terrain ear.
use crate::{Mesh, Vertex, bounded::Polygon};
use anyhow::{Result, ensure};
use std::collections::HashMap;

const MAX_VERTICES: usize = 1_048_576;
const MAX_INDICES: usize = 6_291_456;

/// Split shared edges in the same order for indexed surfaces and
/// double-precision collision faces. Each midpoint belongs to edge i..i+1.
pub(crate) fn split_triangle<T: Copy>(
    [a, b, c]: [T; 3],
    mids: [Option<T>; 3],
    mut emit: impl FnMut([T; 3]) -> Result<()>,
) -> Result<()> {
    let mut send = |points: &[T]| -> Result<()> {
        for &face in points.as_chunks::<3>().0 {
            emit(face)?;
        }
        Ok(())
    };
    match mids {
        [Some(x), Some(y), Some(z)] => send(&[a, x, z, x, b, y, z, y, c, x, y, z]),
        [Some(x), Some(y), None] => send(&[x, b, y, a, x, y, a, y, c]),
        [None, Some(y), Some(z)] => send(&[y, c, z, a, b, y, a, y, z]),
        [Some(x), None, Some(z)] => send(&[a, x, z, x, b, c, x, c, z]),
        [Some(x), None, None] => send(&[a, x, c, x, b, c]),
        [None, Some(y), None] => send(&[a, b, y, a, y, c]),
        [None, None, Some(z)] => send(&[a, b, z, z, b, c]),
        [None, None, None] => send(&[a, b, c]),
    }
}

#[derive(Default)]
pub struct Geometry {
    pub points: Vec<[f64; 2]>,
    pub indices: Vec<usize>,
}
impl Geometry {
    pub fn polygons(polys: &[Polygon]) -> Result<Self> {
        let mut g = Self::default();
        for rings in polys {
            ensure!(!rings.is_empty(), "polygon has no outer ring");
            let base = g.points.len();
            let mut data = Vec::new();
            let mut holes = Vec::new();
            for (i, ring) in rings.iter().enumerate() {
                ensure!(ring.len() >= 3, "polygon ring has fewer than three points");
                ensure!(
                    ring.iter().flatten().all(|x| x.is_finite()),
                    "nonfinite polygon"
                );
                // ground.ts appends positions before ShapeUtils removes duplicate
                // closing points in its separate triangulation arrays.
                g.points.extend(ring);
                if i > 0 {
                    holes.push(data.len());
                }
                let end = ring.len() - usize::from(ring.len() > 2 && ring.first() == ring.last());
                data.extend_from_slice(&ring[..end]);
            }
            g.indices.extend(
                crate::terrain_cut::earcut::triangulate(&data, &holes)?
                    .into_iter()
                    .map(|i| base + i),
            );
            g.bounded()?;
        }
        for tri in g.indices.as_chunks_mut::<3>().0 {
            if crate::bounded::cross(g.points[tri[0]], g.points[tri[1]], g.points[tri[2]]) < 0. {
                tri.swap(1, 2);
            }
        }
        Ok(g)
    }
    fn bounded(&self) -> Result<()> {
        ensure!(
            self.points.len() <= MAX_VERTICES && self.indices.len() <= MAX_INDICES,
            "draped geometry exceeds preparation budget"
        );
        Ok(())
    }
    pub fn subdivide(&mut self, max: f64) -> Result<()> {
        ensure!(max.is_finite() && max >= 0.25, "invalid drape spacing");
        let max2 = max * max;
        for _ in 0..12 {
            let mut mids = HashMap::new();
            let mut out = Vec::new();
            for &[a, b, c] in self.indices.as_chunks::<3>().0 {
                let mut m = [None; 3];
                for (k, (i, j)) in [(a, b), (b, c), (c, a)].into_iter().enumerate() {
                    let p = self.points[i];
                    let q = self.points[j];
                    let d2 = (p[0] - q[0]).powi(2) + (p[1] - q[1]).powi(2);
                    if d2 > max2 {
                        let key = (i.min(j), i.max(j));
                        let id = *mids.entry(key).or_insert_with(|| {
                            let id = self.points.len();
                            self.points.push([(p[0] + q[0]) / 2., (p[1] + q[1]) / 2.]);
                            id
                        });
                        m[k] = Some(id);
                    }
                }
                split_triangle([a, b, c], m, |t| {
                    out.extend(t);
                    Ok(())
                })?;
                ensure!(
                    self.points.len() <= MAX_VERTICES && out.len() <= MAX_INDICES,
                    "drape subdivision exceeds preparation budget"
                );
            }
            self.indices = out;
            if mids.is_empty() {
                break;
            }
        }
        Ok(())
    }
    pub fn mesh(&self, height: impl Fn(f64, f64) -> f64, color: [f32; 3]) -> Result<Mesh> {
        let positions = self
            .points
            .iter()
            .map(|&[x, y]| {
                let h = height(x, y);
                ensure!(h.is_finite(), "nonfinite draped height");
                Ok(sop_core::render_position(x, y, h))
            })
            .collect::<Result<Vec<_>>>()?;
        Ok(Mesh {
            vertices: self
                .indices
                .iter()
                .map(|&i| Vertex {
                    position: positions[i],
                    normal: [0., 1., 0.],
                    color,
                    uv: [0.; 2],
                })
                .collect(),
            ..Default::default()
        })
    }
    /// Same draped source points/indices, observed before Float32 upload. The
    /// default mesh path keeps its original allocation/math; only callers that
    /// request source faces retain this bounded extra f64 point vector.
    pub(crate) fn mesh_with_source(
        &self,
        height: impl Fn(f64, f64) -> f64,
        color: [f32; 3],
        emit: &mut dyn FnMut([[f64; 3]; 3]) -> Result<()>,
    ) -> Result<Mesh> {
        self.bounded()?;
        let positions = self
            .points
            .iter()
            .map(|&[x, y]| {
                let h = height(x, y);
                ensure!(h.is_finite(), "nonfinite draped source height");
                Ok([x, y, h])
            })
            .collect::<Result<Vec<_>>>()?;
        ensure!(
            self.indices.iter().all(|i| *i < positions.len()),
            "draped source index"
        );
        for tri in self.indices.as_chunks::<3>().0 {
            emit(tri.map(|i| positions[i]))?;
        }
        let uploaded = positions
            .iter()
            .map(|&[x, y, h]| sop_core::render_position(x, y, h))
            .collect::<Vec<_>>();
        Ok(Mesh {
            vertices: self
                .indices
                .iter()
                .map(|&i| Vertex {
                    position: uploaded[i],
                    normal: [0., 1., 0.],
                    color,
                    uv: [0.; 2],
                })
                .collect(),
            ..Default::default()
        })
    }
}

pub fn polygons(
    polys: &[Polygon],
    max: f64,
    height: impl Fn(f64, f64) -> f64,
    color: [f32; 3],
) -> Result<Mesh> {
    let mut geometry = Geometry::polygons(polys)?;
    geometry.subdivide(max)?;
    geometry.mesh(height, color)
}
