use sop_world::{
    Mesh,
    chunks::partition,
    render_roles::{Range, Role},
};
fn tri(x: f32) -> Mesh {
    let mut m = Mesh::default();
    m.triangle(
        [[x, 0., 0.], [x + 0.5, 0., 0.], [x, 0., -0.5]],
        [0.2, 0.3, 0.4],
    );
    m
}
fn unroll(c: &[sop_world::chunks::Chunk]) -> Vec<sop_world::Vertex> {
    c.iter()
        .flat_map(|c| c.indices.iter().map(|&i| c.vertices[i as usize]))
        .collect()
}
#[test]
fn roles_preserve_original_triangle_bytes_and_order_without_material_substitution() {
    let mut m = Mesh::default();
    let roles = [
        Role::GroundBase,
        Role::Opaque,
        Role::GroundOverlay,
        Role::GroundTread,
        Role::Opaque,
    ];
    for (i, role) in roles.into_iter().enumerate() {
        let mut t = tri(i as f32);
        if role != Role::Opaque {
            t.render_roles.push(Range {
                vertices: 0..3,
                role,
            });
        }
        m.append(t);
    }
    let c = partition(&m, 64.).unwrap();
    assert_eq!(c.len(), 5);
    assert!(
        c.iter()
            .all(|c| c.material == sop_world::MaterialFamily::FlatLit)
    );
    assert_eq!(c.iter().map(|c| c.role).collect::<Vec<_>>(), roles);
    assert_eq!(
        bytemuck::cast_slice::<_, u8>(&unroll(&c)),
        bytemuck::cast_slice::<_, u8>(&m.vertices)
    );
    let mut invalid = m;
    invalid.render_roles.push(Range {
        vertices: 0..3,
        role: Role::GroundKerb,
    });
    assert!(partition(&invalid, 64.).is_err());
}
#[test]
fn tunnel_split_preserves_roles_and_exact_geometry_independently() {
    fn index() -> sop_world::tunnel_earth::Index {
        sop_world::tunnel_earth::Index::new(
            sop_world::tunnel_earth::prisms(
                &[vec![vec![[0., 0.], [2., 0.], [2., 2.], [0., 2.]]]],
                |_, _| 0.,
            )
            .unwrap(),
        )
        .unwrap()
    }
    fn input() -> Mesh {
        let mut m = Mesh::default();
        m.triangle([[-1., 1., 0.], [3., 1., 0.], [0., 1., -3.]], [0.3; 3]);
        m
    }
    let plain = sop_world::tunnel_earth::split(input(), &index()).unwrap();
    let mut marked = input();
    marked.render_roles.push(Range {
        vertices: 0..3,
        role: Role::GroundOverlay,
    });
    let result = sop_world::tunnel_earth::split(marked, &index()).unwrap();
    assert!(!result.render_roles.is_empty());
    assert_eq!(
        bytemuck::cast_slice::<_, u8>(&plain.vertices),
        bytemuck::cast_slice::<_, u8>(&result.vertices)
    );
    for i in (0..result.vertices.len()).step_by(3) {
        assert_eq!(
            sop_world::render_roles::at(&result.render_roles, i),
            Role::GroundOverlay
        );
    }
}
