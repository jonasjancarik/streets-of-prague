use anyhow::Result;
use sop_core::play::Ground;
use sop_world::{AssetSource, MapIndex, chunks::Chunk, streaming::TileId, tile_job::TileBytes};
use std::{path::PathBuf, sync::Arc};
struct Files(PathBuf);
impl AssetSource for Files {
    async fn read(&self, p: &str) -> Result<Vec<u8>> {
        Ok(std::fs::read(self.0.join(p))?)
    }
    async fn read_optional(&self, p: &str) -> Result<Option<Vec<u8>>> {
        match std::fs::read(self.0.join(p)) {
            Ok(b) => Ok(Some(b)),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
            Err(e) => Err(e.into()),
        }
    }
}
fn immediate<F: std::future::Future>(f: F) -> F::Output {
    let mut f = std::pin::pin!(f);
    match f
        .as_mut()
        .poll(&mut std::task::Context::from_waker(std::task::Waker::noop()))
    {
        std::task::Poll::Ready(v) => v,
        _ => panic!("file fixture unexpectedly pending"),
    }
}
fn hits(chunks: &[Chunk], p: [f64; 3]) -> Vec<serde_json::Value> {
    let mut hits = Vec::new();
    for (ci, c) in chunks.iter().enumerate() {
        if !c.visibility.visible(true, false) {
            continue;
        }
        for (ti, t) in c.indices.as_chunks::<3>().0.iter().enumerate() {
            let vs = t.map(|i| c.vertices[i as usize]);
            if vs.iter().any(|v| v.normal[1] < 0.9) {
                continue;
            }
            let [a, b, d] = vs.map(|v| v.position.map(f64::from));
            let cross = |a: [f64; 2], b: [f64; 2]| a[0] * b[1] - a[1] * b[0];
            let u = [b[0] - a[0], b[2] - a[2]];
            let v = [d[0] - a[0], d[2] - a[2]];
            let q = [p[0] - a[0], p[2] - a[2]];
            let den = cross(u, v);
            if den.abs() < 1e-10 {
                continue;
            }
            let x = cross(q, v) / den;
            let y = cross(u, q) / den;
            if x < -1e-6 || y < -1e-6 || x + y > 1. + 1e-6 {
                continue;
            }
            let h = a[1] + x * (b[1] - a[1]) + y * (d[1] - a[1]);
            if (h - p[1]).abs() > 2. {
                continue;
            }
            hits.push(serde_json::json!({"material":c.material as usize,"chunk":ci,"triangle":ti,"height":h,"shade_minus_render":p[1]-h,"colour":vs[0].color,"vertices":vs.map(|v|v.position)}));
        }
    }
    hits
}

#[test]
fn actual_road_provenance_survives_ordinary_and_captured_ground_cuts() -> Result<()> {
    let files =
        Files(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../public/data/ujezd_now"));
    let index = Arc::new(MapIndex::decode(&std::fs::read(
        files.0.join("index.json"),
    )?)?);
    for captured in [false, true] {
        let bytes = immediate(TileBytes::fetch(&files, &index, TileId(2, 1)))?;
        let p = bytes.build_with_sources_and_coverage_and_bins_and_physics(
            index.clone(),
            None,
            &[],
            None,
            captured,
            || false,
        )?;
        assert_eq!(p.world.tiles[0].metadata.roads["road"].len(), 3);
        let road_point = [-1., p.world.height(-1., -160.), 160.];
        let road = hits(&p.chunks, road_point);
        assert!(
            road.iter().any(|r| r["material"] == 3),
            "genuine roads.road lost asphalt marker {captured}: {road:?}"
        );
        let sett = hits(&p.chunks, [-62., p.world.height(-62., -62.), 62.]);
        assert!(
            !sett.iter().any(|r| r["material"] == 3),
            "setts acquired asphalt material"
        );
        let count = p
            .chunks
            .iter()
            .filter(|c| c.material == sop_world::MaterialFamily::Asphalt)
            .count();
        assert!(count > 0);
        assert!(
            p.chunks
                .iter()
                .filter(|c| c.material == sop_world::MaterialFamily::Asphalt)
                .all(|c| c.role == sop_world::render_roles::Role::GroundOverlay)
        );
        println!("actual2_1 captured={captured} asphalt_chunks={count}");
    }
    Ok(())
}
