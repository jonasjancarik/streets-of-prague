use anyhow::Result;
use sop_world::{
    AssetSource, MapIndex, MaterialFamily, levels::Kind, streaming::TileId, tile_job::TileBytes,
};
use std::{path::PathBuf, sync::Arc};

struct Local(PathBuf);
impl AssetSource for Local {
    async fn read(&self, path: &str) -> Result<Vec<u8>> {
        Ok(std::fs::read(self.0.join(path))?)
    }
}
fn immediate<F: std::future::Future>(f: F) -> F::Output {
    let mut f = std::pin::pin!(f);
    match f
        .as_mut()
        .poll(&mut std::task::Context::from_waker(std::task::Waker::noop()))
    {
        std::task::Poll::Ready(v) => v,
        _ => panic!("local synchronous read yielded"),
    }
}

#[test]
fn actual_praha_53_59_captures_source_level_terrain_fallback() -> Result<()> {
    let source=Local(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../public/data/praha_now"));
    let index=Arc::new(MapIndex::decode(&std::fs::read(source.0.join("index.json"))?)?);
    let tile=immediate(TileBytes::fetch(&source,&index,TileId(53,59)))?
        .build_r1(index,None,None,||false)?;
    assert!(tile.world.source_ground);
    assert!(tile.world.tiles[0].metadata.structures.iter().any(|s|s.kind==Kind::Bridge));
    let ir=tile.physics.as_ref().map_err(|e|anyhow::anyhow!("{e}"))?.as_ref().expect("whole Source capture");
    assert!(tile.chunks.iter().flat_map(|c|&c.vertices).all(|v|v.position.into_iter().all(f32::is_finite)));
    assert!(tile.cpu_budget_bytes<=96*1024*1024);
    println!("Actual53_59 whole captured packet={} stats={:?}",tile.cpu_budget_bytes,ir.stats());
    Ok(())
}
#[test]
fn actual_praha_49_58_prepares_complete_tunnel_tile() -> Result<()> {
    let source =
        Local(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../public/data/praha_now"));
    let index = Arc::new(MapIndex::decode(&std::fs::read(
        source.0.join("index.json"),
    )?)?);
    let bytes = immediate(TileBytes::fetch(&source, &index, TileId(49, 58)))?;
    let tile = bytes.build(index)?;
    assert_eq!(tile.encoded_bytes, 212_795);
    assert!(tile.cpu_budget_bytes < 32 * 1024 * 1024);
    let tunnel = tile.world.tiles[0]
        .metadata
        .structures
        .iter()
        .find(|s| {
            s.kind == Kind::Tunnel && s.polys.iter().flatten().map(Vec::len).sum::<usize>() == 50
        })
        .expect("actual dense tunnel structure");
    assert_eq!(
        tunnel.polys.iter().flatten().map(Vec::len).sum::<usize>(),
        50
    );
    let floor = sop_world::drape::polygons(&tunnel.polys, 2., |_, _| 0., [0.; 3])?;
    assert_eq!(floor.vertices.len(), 280_578);
    // This real source structure was rejected by the product estimate even
    // though its independent edge/axis scans fit the unchanged work cap.
    assert!(50 * floor.vertices.len() * 20 > 134_217_728);
    for (family, double_sided) in [
        (MaterialFamily::TunnelSoffit, false),
        (MaterialFamily::TunnelWall, true),
    ] {
        let chunks = tile
            .chunks
            .iter()
            .filter(|c| c.material == family)
            .collect::<Vec<_>>();
        assert!(
            !chunks.is_empty(),
            "actual lining must not be skipped: {family:?}"
        );
        assert!(
            chunks
                .iter()
                .all(|c| c.double_sided == double_sided && c.visibility.street_only)
        );
        assert!(
            chunks
                .iter()
                .all(|c| !c.indices.is_empty() && c.indices.len().is_multiple_of(3))
        );
        assert!(chunks.iter().flat_map(|c| &c.vertices).all(|v| {
            v.position
                .iter()
                .chain(&v.normal)
                .chain(&v.uv)
                .all(|x| x.is_finite())
        }));
        if family == MaterialFamily::TunnelSoffit {
            assert!(
                chunks
                    .iter()
                    .flat_map(|c| &c.vertices)
                    .all(|v| v.normal == [0., -1., 0.])
            );
        }
    }
    let weak = Arc::downgrade(&tile.world);
    drop(tile);
    assert!(
        weak.upgrade().is_none(),
        "builder must not retain an extra tile owner"
    );
    Ok(())
}
