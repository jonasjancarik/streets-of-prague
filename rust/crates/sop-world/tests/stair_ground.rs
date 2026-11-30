use anyhow::Result;
use sop_world::{
    MaterialFamily, MaterialRange, Mesh, Vertex, Visibility, VisibilityRange,
    stair_ground::{Limits, Mask},
    surveyed_stairs::{Arrays, Prepared},
};
use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
};

fn vertex(x: f32, y: f32) -> Vertex {
    Vertex {
        position: [x, 2. * x + 3. * y, -y],
        normal: [x + 1., y + 2., x + y + 3.],
        color: [x / 8., y / 8., (x + y) / 8.],
        uv: [x * 2., y * 4.],
    }
}
fn rectangle(m: &mut Mesh, x: f32, y: f32, w: f32, h: f32) {
    m.vertices.extend([
        vertex(x, y),
        vertex(x + w, y),
        vertex(x + w, y + h),
        vertex(x, y),
        vertex(x + w, y + h),
        vertex(x, y + h),
    ]);
}
fn footprint(a: &mut Arrays, x: f32, y: f32, w: f32, h: f32) {
    let mut m = Mesh::default();
    rectangle(&mut m, x, y, w, h);
    for v in m.vertices {
        a.index.push(a.position.len() as u32);
        a.position.push(v.position);
        a.normal.push([0., 1., 0.]);
    }
}
fn point(v: &Vertex) -> [f64; 2] {
    [v.position[0] as f64, -v.position[2] as f64]
}
fn cross(a: [f64; 2], b: [f64; 2], c: [f64; 2]) -> f64 {
    (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0])
}
fn area(m: &Mesh) -> f64 {
    m.vertices
        .as_chunks::<3>()
        .0
        .iter()
        .map(|t| cross(point(&t[0]), point(&t[1]), point(&t[2])).abs() / 2.)
        .sum()
}
fn covered(m: &Mesh, p: [f64; 2]) -> bool {
    m.vertices.as_chunks::<3>().0.iter().any(|t| {
        let q = t.map(|v| point(&v));
        let s = cross(q[0], q[1], q[2]).signum();
        (0..3).all(|i| cross(q[i], q[(i + 1) % 3], p) * s >= 0.)
    })
}

#[test]
fn exact_union_preserves_overlap_nose_extension_and_holes() -> Result<()> {
    let mut stairs = Prepared::default();
    footprint(&mut stairs.body, 1., 1., 2., 2.);
    footprint(&mut stairs.body, 2., 1., 2., 2.);
    // Actual nose extent is a separate rendered strip, not a flight bbox.
    footprint(&mut stairs.edges, 4., 1., 0.03125, 2.);
    let mut m = Mesh::default();
    rectangle(&mut m, 0., 0., 5., 5.);
    let mut mask = Mask::prepare(&stairs)?;
    let cut = mask.replace(m)?;
    assert!((area(&cut) - (25. - 6. - 0.0625)).abs() < 1e-6);
    assert!(!covered(&cut, [4.015625, 2.]));
    assert!(covered(&cut, [4.0625, 2.]));
    for tri in cut.vertices.as_chunks::<3>().0 {
        let p = tri.map(|v| point(&v));
        assert!(!mask.contains([
            (p[0][0] + p[1][0] + p[2][0]) / 3.,
            (p[0][1] + p[1][1] + p[2][1]) / 3.
        ]));
    }
    let mut stairs = Prepared::default();
    for (x, y, w, h) in [
        (1., 1., 4., 1.),
        (1., 4., 4., 1.),
        (1., 2., 1., 2.),
        (4., 2., 1., 2.),
    ] {
        footprint(&mut stairs.body, x, y, w, h);
    }
    let mut m = Mesh::default();
    rectangle(&mut m, 0., 0., 6., 6.);
    let cut = Mask::prepare(&stairs)?.replace(m)?;
    assert!((area(&cut) - 24.).abs() < 1e-6);
    assert!(
        covered(&cut, [3., 3.]),
        "a hole in the footprint union retains ground"
    );
    assert!(covered(&cut, [0.5, 3.]));
    assert!(!covered(&cut, [1.5, 3.]));
    Ok(())
}

#[test]
fn cut_edges_interpolate_every_field_and_keep_range_ownership() -> Result<()> {
    let mut stairs = Prepared::default();
    footprint(&mut stairs.body, 1., 1., 2., 2.);
    let mut m = Mesh::default();
    rectangle(&mut m, 0., 0., 4., 4.);
    m.double_sided = vec![0..3, 3..6];
    m.visibility = vec![VisibilityRange {
        vertices: 0..6,
        policy: Visibility {
            street_only: true,
            ..Default::default()
        },
    }];
    m.materials = vec![
        MaterialRange {
            vertices: 0..3,
            family: MaterialFamily::TunnelWall,
        },
        MaterialRange {
            vertices: 3..6,
            family: MaterialFamily::TunnelSoffit,
        },
    ];
    let cut = Mask::prepare(&stairs)?.replace(m)?;
    assert_eq!(cut.double_sided.len(), 2);
    assert_eq!(cut.materials.len(), 2);
    assert_eq!(cut.visibility.len(), 1);
    assert_eq!(cut.double_sided[0], cut.materials[0].vertices);
    assert_eq!(cut.double_sided[1], cut.materials[1].vertices);
    assert_eq!(cut.materials[1].family, MaterialFamily::TunnelSoffit);
    assert_eq!(cut.visibility[0].vertices, 0..cut.vertices.len());
    assert!(cut.visibility[0].policy.street_only);
    for v in &cut.vertices {
        let expected = vertex(v.position[0], -v.position[2]);
        for (a, b) in bytemuck::cast::<_, [f32; 11]>(*v)
            .into_iter()
            .zip(bytemuck::cast::<_, [f32; 11]>(expected))
        {
            assert!((a - b).abs() < 2e-6, "attribute interpolation {a} != {b}");
        }
    }
    Ok(())
}

#[test]
fn untouched_and_empty_masks_keep_original_vertex_bits_and_ranges() -> Result<()> {
    let mut stairs = Prepared::default();
    footprint(&mut stairs.body, 0., 0., 1., 1.);
    // Bboxes overlap but actual triangles do not.
    let mut m = Mesh {
        vertices: vec![vertex(0.8, 1.5), vertex(1.5, 0.8), vertex(1.5, 1.5)],
        ..Default::default()
    };
    m.vertices[0].normal[0] = -0.;
    m.materials = vec![MaterialRange {
        vertices: 0..3,
        family: MaterialFamily::TunnelWall,
    }];
    let before = bytemuck::cast_slice::<_, u8>(&m.vertices).to_vec();
    let cut = Mask::prepare(&stairs)?.replace(m)?;
    assert_eq!(bytemuck::cast_slice::<_, u8>(&cut.vertices), before);
    assert_eq!(cut.materials[0].vertices, 0..3);
    let pointer = cut.vertices.as_ptr();
    let cut = Mask::prepare(&Prepared::default())?.replace(cut)?;
    assert_eq!(cut.vertices.as_ptr(), pointer);
    Ok(())
}

#[test]
fn shared_caps_and_cancellation_refuse_unpublished_partial_output() -> Result<()> {
    let mut stairs = Prepared::default();
    footprint(&mut stairs.body, 1., 1., 2., 2.);
    let make = || {
        let mut m = Mesh::default();
        rectangle(&mut m, 0., 0., 4., 4.);
        m
    };
    for limits in [
        Limits {
            footprints: 1,
            ..Default::default()
        },
        Limits {
            bytes: 1,
            ..Default::default()
        },
        Limits {
            work: 1,
            ..Default::default()
        },
    ] {
        assert!(Mask::controlled(&stairs, limits, None).is_err());
    }
    for limits in [
        Limits {
            input_vertices: 3,
            ..Default::default()
        },
        Limits {
            output_vertices: 6,
            ..Default::default()
        },
        Limits {
            work: 40,
            ..Default::default()
        },
    ] {
        let mut mask = Mask::controlled(&stairs, limits, None)?;
        assert!(mask.replace(make()).is_err());
    }
    let cancel = Arc::new(AtomicBool::new(false));
    let mut mask = Mask::controlled(&stairs, Limits::default(), Some(cancel.clone()))?;
    cancel.store(true, Ordering::Relaxed);
    assert!(mask.replace(make()).is_err());
    let mut mask = Mask::prepare(&stairs)?;
    let a = mask.replace(make())?;
    let before = mask.work();
    let b = mask.replace(make())?;
    assert!(mask.work() > before);
    assert_eq!(area(&a), area(&b));
    assert!(mask.peak_bytes() < 128 * 1024 * 1024);
    Ok(())
}
