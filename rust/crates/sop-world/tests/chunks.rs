use sop_world::{
    Mesh,
    chunks::{Chunk, MAX_CHUNK_TRIANGLES, partition},
};
fn triangle(x: f32) -> Mesh {
    let mut m = Mesh::default();
    m.triangle(
        [[x, 0., 0.], [x + 1., 0., 0.], [x, 0., -1.]],
        [0.2, 0.3, 0.4],
    );
    m
}
#[test]
fn indexing_preserves_every_triangle_normal_colour_and_bounds() {
    let mut mesh = triangle(0.);
    mesh.vertices.extend(triangle(0.).vertices);
    mesh.vertices.extend(triangle(256.).vertices);
    let chunks = partition(&mesh, 64.).unwrap();
    assert_eq!(chunks.len(), 2);
    assert_eq!(
        chunks.iter().map(|c| c.indices.len()).sum::<usize>(),
        mesh.vertices.len()
    );
    assert_eq!(chunks.iter().map(|c| c.vertices.len()).sum::<usize>(), 6);
    for c in chunks {
        for i in c.indices.as_chunks::<3>().0 {
            let t = i
                .iter()
                .map(|&i| c.vertices[i as usize])
                .collect::<Vec<_>>();
            assert!(mesh.vertices.as_chunks::<3>().0.iter().any(|r| {
                r.iter()
                    .zip(&t)
                    .all(|(a, b)| bytemuck::bytes_of(a) == bytemuck::bytes_of(b))
            }));
            for v in t {
                for a in 0..3 {
                    assert!(v.position[a] >= c.bounds[0][a] && v.position[a] <= c.bounds[1][a]);
                }
            }
        }
    }
}
#[test]
fn dense_cells_split_with_bounded_upload_size() {
    let tri = triangle(0.);
    let mut mesh = Mesh::default();
    for _ in 0..MAX_CHUNK_TRIANGLES + 1 {
        mesh.vertices.extend_from_slice(&tri.vertices);
    }
    let c = partition(&mesh, 64.).unwrap();
    assert_eq!(c.len(), 2);
    assert!(
        c.iter()
            .all(|c| c.indices.len() <= MAX_CHUNK_TRIANGLES * 3 && c.bytes() <= 1024 * 1024)
    );
    assert!(partition(&mesh, f32::NAN).is_err());
}
#[test]
fn indexing_preserves_uv_seams_and_rejects_nonfinite_coordinates() {
    let mut mesh = triangle(0.);
    let mut other = triangle(0.);
    for v in &mut other.vertices {
        v.uv = [1., 0.5];
    }
    mesh.append(other);
    let chunks = partition(&mesh, 64.).unwrap();
    assert_eq!(chunks.len(), 1);
    assert_eq!(chunks[0].vertices.len(), 6);
    assert!(chunks[0].vertices.iter().any(|v| v.uv == [1., 0.5]));
    mesh.vertices[0].uv[0] = f32::NAN;
    assert!(partition(&mesh, 64.).is_err());
}
#[test]
fn material_families_append_and_partition_independently_of_other_draw_state() {
    use sop_world::{MaterialFamily as F, MaterialRange};
    let mut m = triangle(0.);
    for family in [F::TunnelWall, F::TunnelSoffit] {
        let mut t = triangle(0.);
        t.materials.push(MaterialRange {
            vertices: 0..3,
            family,
        });
        m.append(t);
    }
    assert_eq!(m.materials[0].vertices, 3..6);
    assert_eq!(m.materials[1].vertices, 6..9);
    let chunks = partition(&m, 64.).unwrap();
    assert_eq!(chunks.len(), 3);
    assert_eq!(chunks.iter().map(|c| c.indices.len()).sum::<usize>(), 9);
    for f in [F::FlatLit, F::TunnelWall, F::TunnelSoffit] {
        assert_eq!(chunks.iter().filter(|c| c.material == f).count(), 1);
    }
    m.materials[1].vertices = 3..9;
    assert!(partition(&m, 64.).is_err());
}
#[test]
fn spatial_indexing_preserves_material_sidedness_without_duplicating_triangles() {
    let mut mesh = triangle(0.);
    let mut parapet = triangle(0.);
    parapet.double_sided.push(0..3);
    mesh.append(parapet);
    mesh.append(triangle(0.));
    assert_eq!(mesh.double_sided, vec![3..6]);
    let chunks = partition(&mesh, 64.).unwrap();
    assert_eq!(chunks.len(), 2);
    assert_eq!(
        chunks
            .iter()
            .filter(|c| c.double_sided)
            .map(|c| c.indices.len())
            .sum::<usize>(),
        3
    );
    assert_eq!(chunks.iter().map(|c| c.indices.len()).sum::<usize>(), 9);
    mesh.double_sided.push(4..7);
    assert!(partition(&mesh, 64.).is_err());
}
#[test]
fn frustum_is_conservative_for_near_crossings_and_camera_inside_bounds() {
    let camera = sop_core::Camera {
        eye: [0., 2., 0.],
        target: [0., 2., -10.],
        up: [0., 1., 0.],
        fov: 60.,
        near: 0.1,
    };
    let m = camera.matrix(16. / 9.);
    let c = |bounds| Chunk {
        vertices: vec![],
        indices: vec![],
        bounds,
        double_sided: false,
        visibility: Default::default(),
        material: Default::default(),
        role: Default::default(),
    };
    assert!(c([[-1., 1., -20.], [1., 3., -10.]]).visible(m));
    assert!(c([[-1., 1., -1.], [1., 3., 1.]]).visible(m));
    assert!(c([[-100., -100., -100.], [100., 100., 100.]]).visible(m));
    assert!(!c([[-1., 1., 10.], [1., 3., 20.]]).visible(m));
    assert!(!c([[1000., 1., -20.], [1001., 3., -10.]]).visible(m));
    assert!(c([[f32::NAN; 3], [1.; 3]]).visible(m));
}
