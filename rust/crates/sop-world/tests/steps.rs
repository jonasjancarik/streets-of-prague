use serde::Deserialize;
use sop_world::{
    Mesh,
    roads::{Crosser, Street},
    steps::{self, Edge, Sides},
    terrain::Terrace,
    unpack,
};
type EdgeSample = (f64, f64, Option<u8>, f64);
#[derive(Deserialize)]
struct Cut {
    input: [[f64; 2]; 3],
    extra: [f64; 3],
    triangles: Vec<(u8, f64, f64, f64)>,
}
#[derive(Deserialize)]
struct Case {
    name: String,
    terraces: Option<Vec<Terrace>>,
    water: Vec<sop_world::bounded::Polygon>,
    ways: Vec<Crosser>,
    height: Vec<f64>,
    r#box: [f64; 4],
    curve: f64,
    door: Option<f64>,
    edges: Vec<Edge>,
    quay: Vec<f32>,
    dry: Vec<f32>,
    fills: Vec<f32>,
    solid: Vec<usize>,
    edge_samples: Vec<EdgeSample>,
    cuts: Vec<Cut>,
}
#[derive(Deserialize)]
struct Topology {
    edge: Street,
    spans: Vec<sop_world::roads::Span>,
    approaches: Vec<Vec<[f64; 2]>>,
    clipped: Vec<Vec<[f64; 2]>>,
    shortened: Vec<Vec<[f64; 2]>>,
}
#[derive(Deserialize)]
struct Golden {
    cases: Vec<Case>,
    topology: Vec<Topology>,
    garden_walls: Vec<Garden>,
    dry_color: [f32; 3],
    quay_color: [f32; 3],
}
#[derive(Deserialize)]
struct Garden {
    walls: Vec<sop_world::bounded::Barrier>,
}
#[derive(Deserialize)]
struct Panels {
    parapets: Vec<Vec<f32>>,
    gardens: Vec<Vec<f32>>,
}
fn panel_stream(mesh: &Mesh) -> Vec<f32> {
    mesh.vertices.iter().flat_map(|v| v.position.into_iter().chain(v.normal).chain(v.uv)).collect()
}
fn floats(mesh: &Mesh) -> Vec<f32> {
    mesh.vertices
        .iter()
        .flat_map(|v| v.position.into_iter().chain(v.normal))
        .collect()
}
fn check(actual: &[f32], expected: &[f32], context: &str) {
    assert_eq!(actual.len(), expected.len(), "{context} count");
    for (a, b) in actual.iter().zip(expected) {
        assert!((a - b).abs() <= 1e-5, "{context}: {a} != {b}");
    }
}
// Earcut implementations may emit the same faces in a different order/rotation.
// Compare oriented faces, retaining their diagonal choices and interpolated alpha.
fn ordered_faces(v: &[(u8, f64, f64, f64)]) -> Vec<[(u8, f64, f64, f64); 3]> {
    let key =
        |v: (u8, f64, f64, f64)| (v.0, (v.1 * 1e6).round() as i64, (v.2 * 1e6).round() as i64);
    let mut faces = v.as_chunks::<3>().0.to_vec();
    for f in &mut faces {
        let i = (0..3).min_by_key(|&i| key(f[i])).unwrap();
        f.rotate_left(i);
    }
    faces.sort_by_key(|f| f.map(key));
    faces
}
#[test]
fn malformed_cut_input_fails_before_unbounded_index_or_triangulation_work() {
    use sop_world::terrain_cut::{Index, Vertex};
    let polygon = vec![vec![[0., 0.], [f64::MAX, f64::MAX], [0., 1.]]];
    assert!(Index::new(std::iter::once(&polygon)).is_err());
    let mut index = Index::new(std::iter::empty()).unwrap();
    assert!(
        index
            .cut(
                [[f64::NAN, 0.], [1., 0.], [0., 1.]].map(|p| Vertex { p, alpha: 0. }),
                |_, _| 0
            )
            .is_err()
    );
    assert!(
        index
            .cut(
                [
                    [-10_000_000., -10_000_000.],
                    [10_000_000., -10_000_000.],
                    [0., 10_000_000.]
                ]
                .map(|p| Vertex { p, alpha: 0. }),
                |_, _| 0
            )
            .is_err()
    );
}
#[test]
fn source_edges_collision_parapets_and_wall_faces() {
    let g: Golden = serde_json::from_slice(
        &unpack(include_bytes!("../../../tests/fixtures/steps-e0af0444.json.gz")).unwrap(),
    )
    .unwrap();
    let panels: Panels = serde_json::from_slice(
        &unpack(include_bytes!("../../../tests/fixtures/wall-panels-cuts-e0af0444.json.gz")).unwrap(),
    ).unwrap();
    assert_eq!(panels.parapets.len(), g.cases.len());
    assert_eq!(panels.gardens.len(), g.garden_walls.len());
    for (c, expected) in g.cases.into_iter().zip(panels.parapets) {
        let raw = |x: f64, y: f64, side: Option<u8>| {
            c.height
                .get(side.unwrap_or(0) as usize)
                .unwrap_or(&c.height[0])
                + 0.02 * x
                + 0.01 * y
                + c.curve * x * x
        };
        let Some(sides) = Sides::new(c.terraces.as_deref(), &c.water) else {
            assert!(c.edges.is_empty() && c.quay.is_empty() && c.dry.is_empty());
            continue;
        };
        let edges = steps::edges(&sides, |x, y, s| raw(x, y, Some(s)), c.r#box, &c.ways).unwrap();
        let mut cuts =
            sop_world::terrain_cut::Index::new(sides.outlines().map(|(_, p)| p)).unwrap();
        for (i, cut) in c.cuts.iter().enumerate() {
            let input = std::array::from_fn(|i| sop_world::terrain_cut::Vertex {
                p: cut.input[i],
                alpha: cut.extra[i],
            });
            let actual = cuts
                .cut(input, |x, y| sides.at(x, y))
                .unwrap()
                .into_iter()
                .flat_map(|(label, tri)| tri.map(|v| (label, v.p[0], v.p[1], v.alpha)))
                .collect::<Vec<_>>();
            assert_eq!(
                actual.len(),
                cut.triangles.len(),
                "{} cut {i} vertex count",
                c.name
            );
            for (a, b) in ordered_faces(&actual)
                .iter()
                .flatten()
                .zip(ordered_faces(&cut.triangles).iter().flatten())
            {
                assert_eq!(a.0, b.0, "{} cut {i} side", c.name);
                for (a, b) in [a.1, a.2, a.3].into_iter().zip([b.1, b.2, b.3]) {
                    assert!((a - b).abs() < 1e-7, "{} cut {i}: {a} != {b}", c.name);
                }
            }
        }
        assert_eq!(edges.len(), c.edges.len(), "{} edge count", c.name);
        for (a, b) in edges.iter().zip(&c.edges) {
            assert_eq!(
                (a.wet, a.parapet, a.first, a.last),
                (b.wet, b.parapet, b.first, b.last),
                "{} flags",
                c.name
            );
            for (a, b) in
                a.a.into_iter()
                    .chain(a.b)
                    .chain([a.nx, a.ny, a.ha, a.hb, a.drop])
                    .zip(
                        b.a.into_iter()
                            .chain(b.b)
                            .chain([b.nx, b.ny, b.ha, b.hb, b.drop]),
                    )
            {
                assert!((a - b).abs() < 1e-8, "{} edge: {a} != {b}", c.name);
            }
        }
        let w = ((c.r#box[2] - c.r#box[0]) * 2.).ceil() as usize;
        let h = ((c.r#box[3] - c.r#box[1]) * 2.).ceil() as usize;
        let mut cells = vec![0; w * h];
        steps::stamp(&edges, &mut cells, w, h, |x, y| {
            [(x - c.r#box[0]) * 2., (y - c.r#box[1]) * 2.]
        })
        .unwrap();
        assert_eq!(
            cells
                .iter()
                .enumerate()
                .filter_map(|(i, &v)| (v != 0).then_some(i))
                .collect::<Vec<_>>(),
            c.solid,
            "{} collision stamp",
            c.name
        );
        let parapets = steps::parapets(&edges).unwrap();
        check(&panel_stream(&parapets), &expected, &c.name);
        for v in &parapets.vertices {
            check(&v.color, &[1.; 3], "parapet material");
        }
        let walls = steps::walls(
            &sides,
            |x, y, s| steps::edge_height(raw, c.r#box, 2., x, y, Some(s)),
            c.r#box,
            |_, _, _, _| c.door.unwrap_or(f64::NAN),
        )
        .unwrap();
        let (mut quay, mut dry) = (Vec::new(), Vec::new());
        for v in &walls.faces.vertices {
            let stream = if (v.color[0] - g.quay_color[0]).abs() < 1e-5 {
                check(&v.color, &g.quay_color, "quay material");
                &mut quay
            } else {
                check(&v.color, &g.dry_color, "concrete material");
                &mut dry
            };
            let [u, t] = v.uv;
            stream.extend(v.position);
            stream.extend(v.normal);
            stream.extend([if u < 0. { -1. - u } else { u }, t]);
        }
        check(&quay, &c.quay, &format!("{} quay", c.name));
        check(&dry, &c.dry, &format!("{} concrete", c.name));
        check(
            &floats(&walls.door_fills),
            &c.fills,
            &format!("{} door fills", c.name),
        );
        for (x, y, side, h) in c.edge_samples {
            assert!(
                (steps::edge_height(raw, c.r#box, 2., x, y, side) - h).abs() < 1e-8,
                "{} shared edge profile",
                c.name
            );
        }
    }
    for t in g.topology {
        assert_eq!(sop_world::roads::by_level(&t.edge), t.spans);
        assert_eq!(sop_world::roads::bridge_approaches(&t.edge), t.approaches);
        assert_eq!(
            sop_world::roads::clip_line(&t.edge.pts, [-20., -10., 20., 10.]),
            t.clipped
        );
        assert_eq!(
            sop_world::roads::shorten_into(&t.edge.pts, &[[-30., 0.], [30., 0.]], 4.),
            t.shortened
        );
    }
    for (wall, expected) in g.garden_walls.into_iter().zip(panels.gardens) {
        let mesh = steps::garden_walls(&wall.walls, |x, y| {
            (if x < 0. { 3. } else { 8. }) + 0.02 * x + 0.01 * y + 0.003 * x * x
        })
        .unwrap();
        check(&panel_stream(&mesh), &expected, "garden wall strips");
        assert!(!mesh.double_sided.is_empty());
        for v in &mesh.vertices {
            check(&v.color, &[1.; 3], "garden wall material");
        }
    }
}
