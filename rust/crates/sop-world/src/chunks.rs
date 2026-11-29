//! Download tiles and render chunks deliberately have different boundaries.
//! Index only identical vertices (including normals/colours), preserving seams.
use crate::{Mesh, Vertex};
use anyhow::{Result, ensure};
use std::collections::{BTreeMap, HashMap};

pub const MAX_CHUNK_TRIANGLES: usize = 8192;
#[derive(Debug)]
pub struct Chunk {
    pub vertices: Vec<Vertex>,
    pub indices: Vec<u32>,
    pub bounds: [[f32; 3]; 2],
    pub double_sided: bool,
    pub visibility: crate::Visibility,
    pub material: crate::MaterialFamily,
}
impl Chunk {
    pub fn bytes(&self) -> usize {
        self.vertices.len() * std::mem::size_of::<Vertex>() + self.indices.len() * 4
    }
    pub fn retained_bytes(&self) -> usize {
        self.vertices.capacity() * std::mem::size_of::<Vertex>() + self.indices.capacity() * 4
    }
    /// Conservative homogeneous clip-plane test using the actual camera matrix.
    /// Uncertain/nonfinite bounds stay visible.
    pub fn visible(&self, matrix: [[f32; 4]; 4]) -> bool {
        let m = glam::Mat4::from_cols_array_2d(&matrix);
        let mut outside = [true; 6];
        for k in 0..8 {
            let p = glam::Vec4::new(
                self.bounds[k & 1][0],
                self.bounds[(k >> 1) & 1][1],
                self.bounds[(k >> 2) & 1][2],
                1.,
            );
            let q = m * p;
            if !q.is_finite() {
                return true;
            }
            let distances = [q.x + q.w, q.w - q.x, q.y + q.w, q.w - q.y, q.z, q.w - q.z];
            for i in 0..6 {
                outside[i] &= distances[i] < -0.0001 * (1. + q.w.abs());
            }
        }
        !outside.into_iter().any(|b| b)
    }
}
pub fn partition(mesh: &Mesh, cell: f32) -> Result<Vec<Chunk>> {
    mesh.validate_materials()?;
    ensure!(
        cell.is_finite() && (16. ..=256.).contains(&cell),
        "invalid render chunk cell"
    );
    ensure!(
        mesh.vertices.len().is_multiple_of(3),
        "incomplete triangle list"
    );
    let mut end = 0;
    for range in &mesh.double_sided {
        ensure!(
            range.start >= end
                && range.start < range.end
                && range.end <= mesh.vertices.len()
                && range.start.is_multiple_of(3)
                && range.end.is_multiple_of(3),
            "invalid mesh sidedness ranges"
        );
        end = range.end;
    }
    let mut sided = mesh.double_sided.iter().peekable();
    let mut end = 0;
    for range in &mesh.visibility {
        let r = &range.vertices;
        ensure!(
            r.start >= end
                && r.start < r.end
                && r.end <= mesh.vertices.len()
                && r.start.is_multiple_of(3)
                && r.end.is_multiple_of(3),
            "invalid mesh visibility ranges"
        );
        end = r.end;
    }
    let mut policies = mesh.visibility.iter().peekable();
    let mut materials = mesh.materials.iter().peekable();
    let mut groups = BTreeMap::<
        (crate::Visibility, bool, crate::MaterialFamily, i32, i32),
        Vec<&[Vertex; 3]>,
    >::new();
    for (i, tri) in mesh.vertices.as_chunks::<3>().0.iter().enumerate() {
        let first = i * 3;
        while sided.peek().is_some_and(|r| r.end <= first) {
            sided.next();
        }
        let double_sided = sided.peek().is_some_and(|r| r.start <= first);
        while policies.peek().is_some_and(|r| r.vertices.end <= first) {
            policies.next();
        }
        let visibility = policies
            .peek()
            .filter(|r| r.vertices.start <= first)
            .map_or(crate::Visibility::default(), |r| r.policy);
        while materials.peek().is_some_and(|r| r.vertices.end <= first) {
            materials.next();
        }
        let material = materials
            .peek()
            .filter(|r| r.vertices.start <= first)
            .map_or(crate::MaterialFamily::default(), |r| r.family);
        ensure!(
            tri.iter().all(|v| v
                .position
                .iter()
                .chain(&v.normal)
                .chain(&v.color)
                .chain(&v.uv)
                .all(|x| x.is_finite())),
            "nonfinite render vertex"
        );
        let c = (glam::Vec3::from(tri[0].position)
            + glam::Vec3::from(tri[1].position)
            + glam::Vec3::from(tri[2].position))
            / 3.;
        groups
            .entry((
                visibility,
                double_sided,
                material,
                (c.x / cell).floor() as i32,
                (c.z / cell).floor() as i32,
            ))
            .or_default()
            .push(tri);
    }
    let mut chunks = Vec::new();
    for ((visibility, double_sided, material, _, _), group) in groups {
        for batch in group.chunks(MAX_CHUNK_TRIANGLES) {
            let mut chunk = Chunk {
                vertices: Vec::new(),
                indices: Vec::with_capacity(batch.len() * 3),
                bounds: [[f32::INFINITY; 3], [f32::NEG_INFINITY; 3]],
                double_sided,
                visibility,
                material,
            };
            let mut lookup = HashMap::<[u32; 11], u32>::new();
            for tri in batch {
                for v in *tri {
                    let mut key = [0; 11];
                    for (i, x) in v
                        .position
                        .iter()
                        .chain(&v.normal)
                        .chain(&v.color)
                        .chain(&v.uv)
                        .enumerate()
                    {
                        key[i] = if *x == 0. { 0 } else { x.to_bits() };
                    }
                    let index = *lookup.entry(key).or_insert_with(|| {
                        let i = chunk.vertices.len() as u32;
                        for a in 0..3 {
                            chunk.bounds[0][a] = chunk.bounds[0][a].min(v.position[a]);
                            chunk.bounds[1][a] = chunk.bounds[1][a].max(v.position[a]);
                        }
                        chunk.vertices.push(*v);
                        i
                    });
                    chunk.indices.push(index);
                }
            }
            chunks.push(chunk);
        }
    }
    Ok(chunks)
}
