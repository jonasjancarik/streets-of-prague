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
fn frustum_is_conservative_for_near_crossings_and_camera_inside_bounds() {
    let camera = sop_core::Camera {
        eye: [0., 2., 0.],
        target: [0., 2., -10.],
        up: [0., 1., 0.],
        fov: 60.,
    };
    let m = camera.matrix(16. / 9.);
    let c = |bounds| Chunk {
        vertices: vec![],
        indices: vec![],
        bounds,
    };
    assert!(c([[-1., 1., -20.], [1., 3., -10.]]).visible(m));
    assert!(c([[-1., 1., -1.], [1., 3., 1.]]).visible(m));
    assert!(c([[-100., -100., -100.], [100., 100., 100.]]).visible(m));
    assert!(!c([[-1., 1., 10.], [1., 3., 20.]]).visible(m));
    assert!(!c([[1000., 1., -20.], [1001., 3., -10.]]).visible(m));
    assert!(c([[f32::NAN; 3], [1.; 3]]).visible(m));
}
