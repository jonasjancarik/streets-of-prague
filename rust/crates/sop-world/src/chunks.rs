//! Download tiles and render chunks deliberately have different boundaries.
//! Index only identical vertices (including normals/colours), preserving seams.
use crate::{Mesh, Vertex};
use anyhow::{Result, ensure};
use std::collections::BTreeMap;
mod lookup;

pub const MAX_CHUNK_TRIANGLES: usize = 8192;
#[derive(Debug)]
pub struct Chunk {
    pub vertices: Vec<Vertex>,
    pub indices: Vec<u32>,
    pub bounds: [[f32; 3]; 2],
    pub double_sided: bool,
    pub visibility: crate::Visibility,
    pub material: crate::MaterialFamily,
    pub role: crate::render_roles::Role,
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
    #[inline]
    pub fn visible(&self, matrix: [[f32; 4]; 4]) -> bool {
        bounds_visible(self.bounds, glam::Mat4::from_cols_array_2d(&matrix))
    }
}
/// Same clip convention for world chunks, instances, mirror and shadow views.
/// A bound with a nonfinite transformed corner must remain visible.
#[inline]
pub fn bounds_visible(bounds: [[f32; 3]; 2], matrix: glam::Mat4) -> bool {
    use glam::Vec4;
    // Four corners in parallel, one z face at a time. Same x+y+z+w
    // evaluation order, per-corner W tolerance and non-finite fallback.
    let [lo,hi]=bounds;
    let x=Vec4::new(lo[0],hi[0],lo[0],hi[0]);
    let y=Vec4::new(lo[1],lo[1],hi[1],hi[1]);
    let xy=|i:usize| x*matrix.x_axis[i]+y*matrix.y_axis[i];
    let base=[xy(0),xy(1),xy(2),xy(3)];
    let mut outside=0x3fu8;
    for z in [lo[2],hi[2]] {
        let project=|i:usize|base[i]+Vec4::splat(z*matrix.z_axis[i])+Vec4::splat(matrix.w_axis[i]);
        let (x,y,z,w)=(project(0),project(1),project(2),project(3));
        let finite = x.is_finite_mask() & y.is_finite_mask() & z.is_finite_mask() & w.is_finite_mask();
        if !finite.all() { return true; }
        let tolerance=(Vec4::ONE+w.abs())*(-0.0001);
        let mut planes=0;
        for (i,d) in [x+w,w-x,y+w,w-y,z,w-z].into_iter().enumerate(){
            planes|=u8::from(d.cmplt(tolerance).all())<<i;
        }
        outside&=planes;
        if outside==0{return true;}
    }
    false
}
pub fn partition(mesh: &Mesh, cell: f32) -> Result<Vec<Chunk>> {
    partition_inner(mesh, cell, true, MAX_CHUNK_TRIANGLES, None)
}
/// Captured component storage preserves every attribute bit, including signed
/// zero. The public/default partition keeps its historical zero normalization.
#[cfg(test)]
pub(crate) fn partition_exact(mesh: &Mesh, cell: f32) -> Result<Vec<Chunk>> {
    partition_inner(mesh, cell, false, MAX_CHUNK_TRIANGLES, None)
}
type GroupKey=(crate::Visibility,bool,crate::MaterialFamily,i32,i32);
mod preparation;
pub(crate) use preparation::{preparation_bound, reduced_bound};
fn visit_groups(mesh:&Mesh,cell:f32,mut visit:impl FnMut(GroupKey,usize)->Result<()>)->Result<()>{
    mesh.validate_materials()?;
    crate::render_roles::validate(&mesh.render_roles, mesh.vertices.len())?;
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
        visit((visibility,double_sided,material,(c.x/cell).floor()as i32,(c.z/cell).floor()as i32),first)?;
    }
    Ok(())
}
pub(crate) fn partition_limited(mesh: &Mesh, cell: f32, batch: usize, cancel: Option<&dyn Fn() -> bool>) -> Result<Vec<Chunk>> {
    partition_inner(mesh, cell, false, batch, cancel)
}
fn partition_inner(mesh: &Mesh, cell: f32, normalize_zero: bool, batch_size: usize, cancel: Option<&dyn Fn() -> bool>) -> Result<Vec<Chunk>> {
    ensure!((1..=MAX_CHUNK_TRIANGLES).contains(&batch_size), "invalid chunk batch");
    let mut groups=BTreeMap::<GroupKey,Vec<usize>>::new();
    visit_groups(mesh,cell,|key,first|{
        if first.is_multiple_of(3072) {
            ensure!(!cancel.is_some_and(|f| f()), "partition grouping cancelled");
        }
        groups.entry(key).or_default().push(first);
        Ok(())
    })?;
    crate::streaming::checked_bytes([
        mesh.render_roles.capacity() * std::mem::size_of::<crate::render_roles::Range>()
    ])?;
    let mut chunks = Vec::new();
    for ((visibility, double_sided, material, _, _), group) in groups {
        let mut start = 0;
        while start < group.len() {
            ensure!(!cancel.is_some_and(|f| f()), "partition batch cancelled");
            let role = crate::render_roles::at(&mesh.render_roles, group[start]);
            let mut end = start + 1;
            while end < group.len()
                && end - start < batch_size
                && crate::render_roles::at(&mesh.render_roles, group[end]) == role
            {
                end += 1;
            }
            let batch = &group[start..end];
            let mut chunk = Chunk {
                vertices: Vec::new(),
                indices: Vec::with_capacity(batch.len() * 3),
                bounds: [[f32::INFINITY; 3], [f32::NEG_INFINITY; 3]],
                double_sided,
                visibility,
                material,
                role,
            };
            let mut lookup = lookup::Lookup::new(batch.len() * 3, normalize_zero);
            for first in batch {
                for v in &mesh.vertices[*first..*first + 3] {
                    let index = lookup.index(&chunk.vertices, v, normalize_zero);
                    if index as usize == chunk.vertices.len() {
                        for a in 0..3 {
                            chunk.bounds[0][a] = chunk.bounds[0][a].min(v.position[a]);
                            chunk.bounds[1][a] = chunk.bounds[1][a].max(v.position[a]);
                        }
                        chunk.vertices.push(*v);
                    }
                    chunk.indices.push(index);
                }
            }
            chunks.push(chunk);
            start = end;
        }
    }
    Ok(chunks)
}

/// Exact complete vertex identity, shared by immutable indexed boundary packets.
pub(crate) fn vertex_key(v: &crate::Vertex, normalize_zero: bool) -> [u32; 11] {
    let mut key = [0; 11];
    for (i, x) in v
        .position
        .iter()
        .chain(&v.normal)
        .chain(&v.color)
        .chain(&v.uv)
        .enumerate()
    {
        key[i] = if normalize_zero && *x == 0. {
            0
        } else {
            x.to_bits()
        };
    }
    key
}
