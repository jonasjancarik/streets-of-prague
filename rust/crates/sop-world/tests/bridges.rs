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
