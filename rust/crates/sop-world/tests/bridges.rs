use serde::Deserialize;
use sop_world::{
    bounded::Polygon,
    bridges::{self, DeckSurface},
    levels::Mask,
};
#[derive(Deserialize)]
struct Case {
    name: String,
    polys: Vec<Polygon>,
    r#box: [f64; 4],
    cells: Vec<u8>,
    stone: bool,
    joined: bool,
    surveyed: Option<DeckSurface>,
    vertices: Vec<[f32; 9]>,
}
#[derive(Deserialize)]
struct Golden {
    cases: Vec<Case>,
}
// Preserve orientation and the diagonal while allowing independent mesh joining
// order. Quantize uploaded values, not the double precision preparation inputs.
fn faces(vertices: &[[f32; 9]]) -> Vec<[[i64; 9]; 3]> {
    let mut out = vertices
        .as_chunks::<3>()
        .0
        .iter()
        .map(|tri| {
            let t = tri.map(|v| v.map(|x| (x as f64 * 100_000.).round() as i64));
            let start = (0..3).min_by_key(|&i| t[i]).unwrap();
            [t[start], t[(start + 1) % 3], t[(start + 2) % 3]]
        })
        .collect::<Vec<_>>();
    out.sort_unstable();
    out
}
#[test]
fn source_slabs_fascia_stone_balusters_and_surveyed_rails() {
    let g: Golden = serde_json::from_slice(
        &sop_world::unpack(include_bytes!("../../../tests/fixtures/bridges.json.gz")).unwrap(),
    )
    .unwrap();
    for c in g.cases {
        let mask = Mask {
            cells: c.cells,
            width: ((c.r#box[2] - c.r#box[0]) * 2.).ceil() as usize,
            height: ((c.r#box[3] - c.r#box[1]) * 2.).ceil() as usize,
            bounds: c.r#box,
        };
        let mesh = bridges::slab(
            &c.polys,
            c.r#box,
            &mask,
            |x, y| 8. + 0.02 * x + 0.01 * y + 0.003 * x * x,
            |x, y| {
                if c.joined {
                    8. + 0.02 * x + 0.01 * y + 0.003 * x * x - 0.4
                } else {
                    0.
                }
            },
            c.stone,
            c.surveyed.as_ref(),
        )
        .unwrap();
        let mut observed_faces = Vec::new();
        let observed = bridges::slab_with_source(
            &c.polys,
            c.r#box,
            &mask,
            |x, y| 8. + 0.02 * x + 0.01 * y + 0.003 * x * x,
            |x, y| {
                if c.joined {
                    8. + 0.02 * x + 0.01 * y + 0.003 * x * x - 0.4
                } else {
                    0.
                }
            },
            c.stone,
            c.surveyed.as_ref(),
            &mut |_, triangle| {
                assert!(observed_faces.len() < mesh.vertices.len() / 3);
                observed_faces.push(
                    triangle.map(|[x, y, h]| sop_core::render_position(x, y, h).map(f32::to_bits)),
                );
                Ok(())
            },
        )
        .unwrap();
        assert_eq!(
            bytemuck::cast_slice::<sop_world::Vertex, u8>(&mesh.vertices),
            bytemuck::cast_slice::<sop_world::Vertex, u8>(&observed.vertices),
            "{} exact source-observer upload",
            c.name
        );
        assert_eq!(mesh.double_sided, observed.double_sided);
        assert_eq!(mesh.render_roles.len(), observed.render_roles.len());
        assert_eq!(mesh.visibility.len(), observed.visibility.len());
        assert_eq!(mesh.materials.len(), observed.materials.len());
        let mut uploaded_faces = mesh
            .vertices
            .as_chunks::<3>()
            .0
            .iter()
            .map(|t| t.map(|v| v.position.map(f32::to_bits)))
            .collect::<Vec<_>>();
        uploaded_faces.sort_unstable();
        observed_faces.sort_unstable();
        assert_eq!(
            uploaded_faces, observed_faces,
            "{} actual source axes/winding/all faces",
            c.name
        );
        let got = mesh
            .vertices
            .iter()
            .map(|v| {
                [
                    v.position[0],
                    v.position[1],
                    v.position[2],
                    v.normal[0],
                    v.normal[1],
                    v.normal[2],
                    v.color[0],
                    v.color[1],
                    v.color[2],
                ]
            })
            .collect::<Vec<_>>();
        assert_eq!(got.len(), c.vertices.len(), "{} vertex count", c.name);
        let a = faces(&got);
        let b = faces(&c.vertices);
        let mismatch = a.iter().zip(&b).position(|(a, b)| a != b);
        assert!(
            mismatch.is_none(),
            "{} face {:?}: {:?} != {:?}",
            c.name,
            mismatch,
            mismatch.map(|i| a[i]),
            mismatch.map(|i| b[i])
        );
        assert_eq!(mesh.double_sided, vec![0..mesh.vertices.len()]);
    }
}

#[test]
fn invalid_bridge_inputs_fail_before_unbounded_preparation() {
    let mask = Mask {
        cells: vec![0; 16],
        width: 4,
        height: 4,
        bounds: [0., 0., 2., 2.],
    };
    let polys = vec![vec![vec![[0., 0.], [1e308, 1e308], [1., 1.]]]];
    assert!(bridges::open_sides(&polys, mask.bounds, &mask, &|_, _| 5., &|_, _| 0., None).is_err());
    assert!(
        sop_world::drape::Geometry::polygons(&[vec![vec![[0., 0.], [f64::NAN, 0.], [1., 1.]]]])
            .is_err()
    );
    let mut g = sop_world::drape::Geometry::default();
    assert!(g.subdivide(f64::NAN).is_err());
    assert!(g.subdivide(0.).is_err());
}

#[test]
fn source_visitor_refusal_and_missing_height_never_return_partial_mesh() {
    let polys = vec![vec![vec![[0., 0.], [2., 0.], [2., 2.], [0., 2.], [0., 0.]]]];
    let mask = Mask {
        cells: vec![255; 16],
        width: 4,
        height: 4,
        bounds: [0., 0., 2., 2.],
    };
    let mut calls = 0;
    assert!(
        bridges::slab_with_source(
            &polys,
            mask.bounds,
            &mask,
            |_, _| 5.,
            |_, _| 0.,
            false,
            None,
            &mut |_, _| {
                calls += 1;
                anyhow::bail!("actual caller cancellation/limit")
            }
        )
        .is_err()
    );
    assert_eq!(calls, 1);
    assert!(
        bridges::slab_with_source(
            &polys,
            mask.bounds,
            &mask,
            |_, _| f64::NAN,
            |_, _| 0.,
            false,
            None,
            &mut |_, _| {
                calls += 1;
                Ok(())
            }
        )
        .is_err()
    );
    assert_eq!(
        calls, 1,
        "missing declared height must not emit a fake floor"
    );
}
