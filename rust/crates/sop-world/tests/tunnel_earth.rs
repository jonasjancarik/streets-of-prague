use serde::Deserialize;
use sop_world::{
    Mesh, Vertex, Visibility, VisibilityRange,
    bounded::Polygon,
    tunnel_earth::{self, Index},
};
#[derive(Deserialize)]
struct Case {
    name: String,
    polys: Vec<Polygon>,
    input: Vec<[f32; 11]>,
    vertices: Vec<[f32; 12]>,
}
#[derive(Deserialize)]
struct Golden {
    cases: Vec<Case>,
}
fn faces(vertices: &[[f32; 12]]) -> Vec<[[i64; 12]; 3]> {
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
fn source_bore_clipping_preserves_geometry_attributes_and_outside_range() {
    let g: Golden = serde_json::from_slice(
        &sop_world::unpack(include_bytes!(
            "../../../tests/fixtures/tunnel-earth.json.gz"
        ))
        .unwrap(),
    )
    .unwrap();
    for c in g.cases {
        let mesh = Mesh {
            vertices: c
                .input
                .iter()
                .map(|p| Vertex {
                    position: [p[0], p[1], p[2]],
                    normal: [p[3], p[4], p[5]],
                    color: [p[6], p[7], p[8]],
                    uv: [p[9], p[10]],
                })
                .collect(),
            ..Default::default()
        };
        let index =
            Index::new(tunnel_earth::prisms(&c.polys, |x, y| 0.013 * x + 0.019 * y).unwrap())
                .unwrap();
        let mesh = tunnel_earth::split(mesh, &index).unwrap();
        let actual = mesh
            .vertices
            .iter()
            .enumerate()
            .map(|(i, p)| {
                let inside = mesh
                    .visibility
                    .iter()
                    .any(|r| r.vertices.contains(&i) && r.policy.earth_bore);
                [
                    u8::from(inside) as f32,
                    p.position[0],
                    p.position[1],
                    p.position[2],
                    p.normal[0],
                    p.normal[1],
                    p.normal[2],
                    p.color[0],
                    p.color[1],
                    p.color[2],
                    p.uv[0],
                    p.uv[1],
                ]
            })
            .collect::<Vec<_>>();
        assert_eq!(actual.len(), c.vertices.len(), "{} count", c.name);
        let a = faces(&actual);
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
    }
}
#[test]
fn cut_visibility_combines_with_sidedness_and_survives_partition() {
    let mut mesh = Mesh::default();
    mesh.triangle([[-8., 1., 8.], [8., 1., 8.], [0., 1., -8.]], [0.5; 3]);
    mesh.double_sided.push(0..3);
    mesh.materials.push(sop_world::MaterialRange {
        vertices: 0..3,
        family: sop_world::MaterialFamily::TunnelWall,
    });
    mesh.visibility.push(VisibilityRange {
        vertices: 0..3,
        policy: Visibility {
            above_only: true,
            ..Default::default()
        },
    });
    let polys = vec![vec![vec![[-3., -3.], [3., -3.], [3., 3.], [-3., 3.]]]];
    let index = Index::new(tunnel_earth::prisms(&polys, |_, _| 0.).unwrap()).unwrap();
    let mesh = tunnel_earth::split(mesh, &index).unwrap();
    let chunks = sop_world::chunks::partition(&mesh, 64.).unwrap();
    assert!(
        chunks
            .iter()
            .all(|c| c.material == sop_world::MaterialFamily::TunnelWall)
    );
    assert!(chunks.iter().any(|c| c.visibility.earth_bore));
    assert!(chunks.iter().all(|c| c.double_sided
        && c.visibility.above_only
        && c.visibility.visible(false, false)
        && !c.visibility.visible(true, false)));
    let earth = Visibility {
        earth_bore: true,
        above_only: false,
        ..Default::default()
    };
    assert!(earth.visible(false, true) && earth.visible(true, false));
    assert!(!earth.visible(true, true));
    let mut malformed = mesh;
    malformed.visibility.push(VisibilityRange {
        vertices: 1..3,
        policy: earth,
    });
    assert!(sop_world::chunks::partition(&malformed, 64.).is_err());
}

#[test]
fn world_bores_cut_earth_but_preserve_survey_buildings_inside_the_same_volume() {
    use sop_world::{
        HeightGrid, MapIndex, TileMetadata,
        bounded::{Tile, TileSurfaces, World},
        levels::{Grid, Level},
    };
    let index=MapIndex::decode(br#"{"format":2,"area":"test","built":"fixture","size":[20,20],"origin":[0,0],"tile":20,"cols":1,"rows":1,"tiles":[[0,0,0]],"terrain":{"n":3,"step":10}}"#).unwrap();
    let metadata:TileMetadata=serde_json::from_value(serde_json::json!({"i":0,"j":0,"box":[0,0,20,20],"structures":[{"level":-1,"kind":"tunnel","polys":[[[[6,6],[14,6],[14,14],[6,14]]]]}]})).unwrap();
    let level = Level::new(
        Grid {
            heights: vec![-2.; 9],
            n: 3,
            step: 10.,
            corner: [0.; 2],
        },
        &metadata.structures[0],
        metadata.r#box,
    )
    .unwrap();
    let mut buildings = Mesh::default();
    buildings.triangle(
        [[7., 0., -7.], [13., 0., -7.], [10., 0., -13.]],
        [0.8, 0.2, 0.7],
    );
    let expected = buildings.vertices.clone();
    let world = World::streamed_tile_with_surfaces(
        std::sync::Arc::new(index),
        Tile {
            metadata,
            grid: HeightGrid {
                heights: vec![0.; 9],
                n: 3,
                step: 10.,
                labels: None,
            },
        },
        buildings,
        0,
        1,
        TileSurfaces {
            pavement_budget:None,
            tin: None,
            levels: vec![level],
            roofs: None,
            ..Default::default()
        },
    )
    .unwrap();
    assert!(world.mesh.visibility.iter().any(|r| r.policy.earth_bore));
    let start = world
        .mesh
        .vertices
        .as_chunks::<3>()
        .0
        .iter()
        .position(|tri| {
            bytemuck::cast_slice::<_, u8>(tri) == bytemuck::cast_slice::<_, u8>(&expected)
        })
        .expect("building was clipped by an earth bore")
        * 3;
    assert!(
        !world
            .mesh
            .visibility
            .iter()
            .any(|r| r.policy.earth_bore && r.vertices.contains(&start))
    );
    assert_eq!(world.building_triangles, 1);
}
