use serde::Deserialize;
use sop_world::{Mesh, Vertex, bounded::Polygon};
#[derive(Deserialize)]
struct Case {
    name: String,
    polys: Vec<Polygon>,
    r#box: [f64; 4],
    lines: Vec<Vec<[f64; 2]>>,
    depth: f64,
    floor: Vec<[f32; 8]>,
    roof: Vec<[f32; 8]>,
    walls: Vec<[f32; 8]>,
}
#[derive(Deserialize)]
struct Golden {
    cases: Vec<Case>,
}
#[test]
fn source_lining_clips_portals_and_shallow_ramps_and_preserves_uvs() {
    let golden: Golden = serde_json::from_slice(
        &sop_world::unpack(include_bytes!(
            "../../../tests/fixtures/tunnel-interior.json.gz"
        ))
        .unwrap(),
    )
    .unwrap();
    for c in golden.cases {
        let floor = Mesh {
            vertices: c
                .floor
                .iter()
                .map(|p| Vertex {
                    position: [p[0], p[1], p[2]],
                    normal: [p[3], p[4], p[5]],
                    uv: [p[6], p[7]],
                    color: [0.; 3],
                })
                .collect(),
            ..Default::default()
        };
        let cx = (c.r#box[0] + c.r#box[2]) / 2.;
        let cy = (c.r#box[1] + c.r#box[3]) / 2.;
        let h = |x: f64, y: f64| 0.013 * x + 0.019 * y;
        let shell = sop_world::tunnel_interior::interior(
            &c.polys,
            &floor,
            &c.lines,
            c.r#box,
            |x, y| h(x, y) + c.depth + 0.02 * (y - cy) + 0.001 * (x - cx).powi(2),
            h,
        )
        .unwrap();
        for (mesh, expected) in [(&shell.roof, &c.roof), (&shell.walls, &c.walls)] {
            assert_eq!(mesh.vertices.len(), expected.len(), "{} count", c.name);
            for (i, (v, want)) in mesh.vertices.iter().zip(expected).enumerate() {
                let got = [
                    v.position[0],
                    v.position[1],
                    v.position[2],
                    v.normal[0],
                    v.normal[1],
                    v.normal[2],
                    v.uv[0],
                    v.uv[1],
                ];
                for k in 0..8 {
                    assert!(
                        (got[k] - want[k]).abs() < 1e-5,
                        "{} vertex {i} component {k}: {} != {}",
                        c.name,
                        got[k],
                        want[k]
                    );
                }
            }
            assert!(mesh.visibility.iter().all(|r| r.policy.street_only));
        }
        assert!(shell.roof.double_sided.is_empty());
        assert_eq!(
            shell.walls.double_sided.is_empty(),
            shell.walls.vertices.is_empty()
        );
    }
}
