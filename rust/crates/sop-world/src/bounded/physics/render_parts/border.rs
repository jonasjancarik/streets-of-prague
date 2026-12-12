//! Adjacent TINs have independent centimetre quantization origins and
//! breakpoints. Even at identical 2 m stations their tops can differ (e.g.
//! 53_57 / 53_58). Close small vertical gaps without moving either top.
use crate::{MaterialRange, Mesh, Vertex, VisibilityRange, render_roles};
use anyhow::{Context, Result, ensure};
use std::mem::size_of;

const DROP: f32 = 0.02;

// Use the uploaded coordinates, like edgeHeightSampler. Only genuine perimeter
// edges with a third point inside qualify. Orient each strip towards its neighbor.
fn visit(
    mesh: &Mesh,
    bounds: [f32; 4],
    cancel: Option<&dyn Fn() -> bool>,
    mut edge: impl FnMut(usize, Vertex, Vertex),
) -> Result<()> {
    let [x0, y0, x1, y1] = bounds;
    for (i, tri) in mesh.vertices.as_chunks::<3>().0.iter().enumerate() {
        if i % 256 == 0 {
            ensure!(!cancel.is_some_and(|f| f()), "ground border cancelled");
        }
        for j in 0..3 {
            let (a, b) = (tri[j], tri[(j + 1) % 3]);
            let [x, _, z] = a.position;
            let [u, _, v] = b.position;
            let [cx, _, cz] = tri[(j + 2) % 3].position;
            // cross(b-a, down) = (v-z, 0, x-u)
            let forward = if x == u
                && z != v
                && z.min(v) >= -y1
                && z.max(v) <= -y0
                && ((x == x0 && cx > x) || (x == x1 && cx < x))
            {
                (v > z) == (x == x1)
            } else if z == v
                && x != u
                && x.min(u) >= x0
                && x.max(u) <= x1
                && ((z == -y0 && cz < z) || (z == -y1 && cz > z))
            {
                (x > u) == (z == -y0)
            } else {
                continue;
            };
            if forward {
                edge(i * 3, a, b)
            } else {
                edge(i * 3, b, a)
            }
        }
    }
    Ok(())
}

pub(super) fn append(
    mesh: &mut Mesh,
    bounds: [f64; 4],
    available: usize,
    cancel: Option<&dyn Fn() -> bool>,
) -> Result<()> {
    let bounds = bounds.map(|v| v as f32);
    let mut count = 0usize;
    visit(mesh, bounds, cancel, |_, _, _| count += 1)?;
    if count == 0 {
        return Ok(());
    }
    let bytes = count
        .checked_mul(
            6 * size_of::<Vertex>()
                + size_of::<MaterialRange>()
                + size_of::<VisibilityRange>()
                + size_of::<render_roles::Range>(),
        )
        .and_then(|n| n.checked_add(size_of::<Mesh>()))
        .context("ground border size")?;
    ensure!(bytes <= available, "ground border scratch budget");
    let mut strips = Mesh::default();
    strips.vertices.try_reserve_exact(count * 6)?;
    strips.materials.try_reserve_exact(count)?;
    strips.visibility.try_reserve_exact(count)?;
    strips.render_roles.try_reserve_exact(count)?;
    ensure!(
        crate::pavement_laying::mesh_bytes(&strips) <= bytes,
        "ground border capacity"
    );
    visit(mesh, bounds, cancel, |first, a, b| {
        let lower = |mut v: Vertex| {
            v.position[1] -= DROP;
            v
        };
        let start = strips.vertices.len();
        let vertices = start..start + 6;
        strips
            .vertices
            .extend([a, b, lower(b), a, lower(b), lower(a)]);
        let m = mesh.materials.partition_point(|r| r.vertices.end <= first);
        if let Some(r) = mesh.materials.get(m).filter(|r| r.vertices.start <= first) {
            strips.materials.push(MaterialRange {
                vertices: vertices.clone(),
                family: r.family,
            });
        }
        let p = mesh.visibility.partition_point(|r| r.vertices.end <= first);
        if let Some(r) = mesh.visibility.get(p).filter(|r| r.vertices.start <= first) {
            strips.visibility.push(VisibilityRange {
                vertices: vertices.clone(),
                policy: r.policy,
            });
        }
        strips.render_roles.push(render_roles::Range {
            vertices,
            role: render_roles::at(&mesh.render_roles, first),
        });
    })?;
    crate::utility_covers::append_prepaid(mesh, strips, available)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{MaterialFamily, Visibility, render_roles::Role};

    #[test]
    fn exact_uploaded_edges_only_preserve_top_and_bore_policy() -> Result<()> {
        let v = |x, z| Vertex {
            position: [x, 15.4, z],
            normal: [0., 1., 0.],
            color: [0.2; 3],
            uv: [x, z],
        };
        let mut mesh = Mesh {
            vertices: vec![
                v(0., 0.),
                v(1., 0.),
                v(0., -1.),
                v(1., -1.),
                v(1., 0.),
                v(0., -1.),
                v(0.1, -0.1),
                v(0.1, -0.9),
                v(0.2, -0.9),
            ],
            ..Default::default()
        };
        let policy = Visibility {
            earth_bore: true,
            ..Default::default()
        };
        mesh.visibility.push(VisibilityRange {
            vertices: 0..9,
            policy,
        });
        mesh.materials.push(MaterialRange {
            vertices: 0..9,
            family: MaterialFamily::Asphalt,
        });
        mesh.render_roles.push(render_roles::Range {
            vertices: 0..9,
            role: Role::GroundOverlay,
        });
        let original = mesh.vertices.clone();
        let bounds = [0., 0., 1., 1.];
        assert!(append(&mut mesh, bounds, 0, None).is_err());
        assert!(append(&mut mesh, bounds, 1 << 20, Some(&|| true)).is_err());
        assert_eq!(mesh.vertices.len(), 9);
        append(&mut mesh, bounds, 1 << 20, None)?;
        assert_eq!(mesh.vertices.len(), 33);
        for (old, new) in original.iter().zip(&mesh.vertices) {
            assert_eq!(old.position, new.position);
        }
        mesh.validate_materials()?;
        render_roles::validate(&mesh.render_roles, 33)?;
        assert_eq!(mesh.visibility.len(), 5);
        assert!(mesh.visibility.iter().all(|r| r.policy == policy));
        for q in mesh.vertices[9..].as_chunks::<6>().0 {
            let [x, h, z] = q[0].position;
            let [u, _, v] = q[1].position;
            assert!((v - z) * (x - 0.5) + (x - u) * (z + 0.5) > 0.);
            assert_eq!(q[5].position, [x, h - DROP, z]);
            assert_eq!(q[5].uv, q[0].uv);
            assert_eq!(q[2].position, [u, h - DROP, v]);
        }
        Ok(())
    }
}
