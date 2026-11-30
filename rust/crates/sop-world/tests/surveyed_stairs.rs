use anyhow::Result;
use sop_world::{
    AssetSource, MapIndex,
    streaming::TileId,
    surveyed_stairs::{self, Flight, Prepared},
    tile_job::TileBytes,
};
use std::{path::PathBuf, sync::Arc};
struct Files(PathBuf);
impl AssetSource for Files {
    async fn read(&self, p: &str) -> Result<Vec<u8>> {
        Ok(std::fs::read(self.0.join(p))?)
    }
}
fn immediate<F: std::future::Future>(future: F) -> F::Output {
    let mut f = std::pin::pin!(future);
    let mut cx = std::task::Context::from_waker(std::task::Waker::noop());
    match f.as_mut().poll(&mut cx) {
        std::task::Poll::Ready(v) => v,
        _ => panic!("local read pending"),
    }
}
#[test]
fn actual_prague_stairs_draw_in_world_and_match_source_factory() -> Result<()> {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../..");
    let source = Files(root.join("public/data/ujezd_now"));
    let index = Arc::new(MapIndex::decode(&std::fs::read(
        source.0.join("index.json"),
    )?)?);
    let tile = immediate(TileBytes::fetch(&source, &index, TileId(2, 2)))?.build(index.clone())?;
    let world = &tile.world;
    let flights = &world.tiles[0].metadata.flights;
    assert_eq!(
        flights.len(),
        8,
        "this regression needs the actual stair tile"
    );
    let mut queries = Vec::new();
    let actual = surveyed_stairs::prepare(flights, index.reference(), |x, y| {
        let h = world.ground(x, y);
        queries.push([x, y, h]);
        Ok(h)
    })?;
    assert!(!actual.body.index.is_empty() && !actual.edges.index.is_empty());
    let raw_world_vertices = tile
        .chunks
        .iter()
        .flat_map(|c| &c.vertices)
        .collect::<Vec<_>>();
    // Source ground.finish() lights ordinary ground straight up. The actual
    // stair-source comparison below still requires authored riser/nose normals.
    let road_colors = [[0.13, 0.145, 0.16], [0.23, 0.24, 0.25], [0.43, 0.42, 0.39]];
    let road_vertices = raw_world_vertices
        .iter()
        .filter(|v| road_colors.contains(&v.color))
        .collect::<Vec<_>>();
    assert!(!road_vertices.is_empty());
    assert!(road_vertices.iter().all(|v| v.normal == [0., 1., 0.]));
    // Native normal depth-writing ground must not obscure the source's higher
    // ranked opaque stair layers. Check BOTH body tops and the rendered noses,
    // using actual partitioned tile triangles rather than a flight bounding box.
    let linear = |c: u8| ((c as f32 / 255. + 0.055) / 1.055).powf(2.4);
    let ground_colors = [
        [linear(145), linear(158), linear(122)],
        [0.13, 0.145, 0.16],
        [0.23, 0.24, 0.25],
        [0.43, 0.42, 0.39],
        [0.30, 0.29, 0.26],
    ];
    let ground_triangles = tile
        .chunks
        .iter()
        .flat_map(|c| {
            c.indices
                .as_chunks::<3>()
                .0
                .iter()
                .map(|ids| ids.map(|i| c.vertices[i as usize]))
        })
        .filter(|t| t.iter().all(|v| ground_colors.contains(&v.color)))
        .collect::<Vec<_>>();
    assert!(!ground_triangles.is_empty());
    let cross = |a: [f64; 2], b: [f64; 2], p: [f64; 2]| {
        (b[0] - a[0]) * (p[1] - a[1]) - (b[1] - a[1]) * (p[0] - a[0])
    };
    let contains = |t: &[sop_world::Vertex; 3], p: [f64; 2]| {
        let t = t.map(|v| [v.position[0] as f64, -v.position[2] as f64]);
        let sign = cross(t[0], t[1], t[2]).signum();
        cross(t[0], t[1], t[2]).abs() > 1e-14
            && (0..3).all(|i| cross(t[i], t[(i + 1) % 3], p) * sign >= 0.)
    };
    let mut checked_tops = 0;
    for arrays in [&actual.body, &actual.edges] {
        for ids in arrays.index.as_chunks::<3>().0 {
            if !ids
                .iter()
                .all(|i| arrays.normal[*i as usize] == [0., 1., 0.])
            {
                continue;
            }
            let t = ids.map(|i| arrays.position[i as usize]);
            for weights in [
                [1. / 3.; 3],
                [0.6, 0.2, 0.2],
                [0.2, 0.6, 0.2],
                [0.2, 0.2, 0.6],
            ] {
                let p = [
                    (0..3).map(|i| f64::from(t[i][0]) * weights[i]).sum(),
                    (0..3).map(|i| -f64::from(t[i][2]) * weights[i]).sum(),
                ];
                assert!(
                    !ground_triangles.iter().any(|tri| contains(tri, p)),
                    "ordinary ground covers actual rendered stair at {p:?}"
                );
            }
            checked_tops += 1;
        }
    }
    assert!(checked_tops > 300);
    for arrays in [&actual.body, &actual.edges] {
        for &i in &arrays.index {
            let p = arrays.position[i as usize];
            let n = arrays.normal[i as usize];
            assert!(
                raw_world_vertices
                    .iter()
                    .any(|v| v.position == p && v.normal == n),
                "stair draw missing from real tile mesh"
            );
        }
    }
    let out = root.join(".codex-attachments/cache/surveyed-stairs");
    std::fs::create_dir_all(&out)?;
    let input = out.join(format!("{}.input.json", std::process::id()));
    let output = out.join(format!("{}.source.json", std::process::id()));
    std::fs::write(
        &input,
        serde_json::to_vec(
            &serde_json::json!({"flights":flights,"reference":index.reference(),"queries":queries}),
        )?,
    )?;
    let run = std::process::Command::new("node")
        .arg(root.join("scripts/rust-check-surveyed-stairs.mjs"))
        .arg(input)
        .arg(&output)
        .output()?;
    assert!(
        run.status.success(),
        "{}",
        String::from_utf8_lossy(&run.stderr)
    );
    let expected: Prepared = serde_json::from_slice(&std::fs::read(output)?)?;
    for (a, b) in [
        (&actual.body, &expected.body),
        (&actual.edges, &expected.edges),
    ] {
        assert_eq!(a.index, b.index);
        assert_eq!(a.position.len(), b.position.len());
        assert_eq!(a.track_coord.len(), b.track_coord.len());
        for (&x, &y) in a
            .position
            .iter()
            .chain(&a.normal)
            .flatten()
            .zip(b.position.iter().chain(&b.normal).flatten())
        {
            assert!((x - y).abs() < 1e-5, "source geometry {x} vs {y}");
        }
        for (&x, &y) in a.track_coord.iter().zip(&b.track_coord) {
            assert!((x - y).abs() < 1e-5);
        }
    }
    Ok(())
}
#[test]
fn malformed_bounded_and_provider_failures_refuse_unpublished_geometry() {
    let make = |r: Vec<f64>| Flight {
        t: vec![r],
        n: vec![],
    };
    for row in [
        vec![],
        vec![180., 0.],
        vec![f64::NAN, 0., 0.],
        vec![180., 1e7, 0.],
        vec![180.; 1027],
    ] {
        assert!(surveyed_stairs::prepare(&[make(row)], 180., |_, _| Ok(0.)).is_err());
    }
    let f = make(vec![180., 0., 0., 1., 0., 1., 1., 0., 1.]);
    assert!(
        surveyed_stairs::prepare(&[f], 180., |_, _| anyhow::bail!("unavailable height")).is_err()
    );
    let empty =
        surveyed_stairs::prepare(&[], 180., |_, _| panic!("empty flights queried height")).unwrap();
    assert!(empty.body.index.is_empty() && empty.edges.index.is_empty());
}
