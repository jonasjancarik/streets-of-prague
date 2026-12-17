use sop_world::{
    AssetSource, MapIndex, MaterialFamily,
    bridge_stone::{Recipe, SKIN_FILE, Skin},
    streaming::TileId,
    tile_job::TileBytes,
};
use std::{
    future::Future,
    path::PathBuf,
    sync::Arc,
    task::{Context, Poll, Waker},
};
struct Files(PathBuf);
impl AssetSource for Files {
    async fn read(&self, p: &str) -> anyhow::Result<Vec<u8>> {
        Ok(std::fs::read(self.0.join(p))?)
    }
    async fn read_optional(&self, p: &str) -> anyhow::Result<Option<Vec<u8>>> {
        match std::fs::read(self.0.join(p)) {
            Ok(v) => Ok(Some(v)),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
            Err(e) => Err(e.into()),
        }
    }
}
fn ready<F: Future>(f: F) -> F::Output {
    let mut f = std::pin::pin!(f);
    match f.as_mut().poll(&mut Context::from_waker(Waker::noop())) {
        Poll::Ready(v) => v,
        _ => panic!("immediate real file input"),
    }
}
#[test]
#[ignore = "actual canonical Prague bridge source and authenticated sandstone asset"]
fn actual_charles_stone_same_source_faces_deck_indices_and_lifetimes() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../..");
    let files = Files(
        std::env::var_os("SOP_TEST_PRAHA_DATA")
            .map(PathBuf::from)
            .unwrap_or_else(|| root.join("public/data/praha_now")),
    );
    let assets = std::env::var_os("SOP_TEST_ASSETS")
        .map(PathBuf::from)
        .unwrap_or_else(|| root.join("public"));
    let map = Arc::new(MapIndex::decode(&ready(files.read("index.json")).unwrap()).unwrap());
    let sources = Arc::new(ready(sop_world::tile_sources::TileSources::fetch(&files)).unwrap());
    let skin = Skin::prepare(std::fs::read(assets.join(SKIN_FILE)).unwrap()).unwrap();
    assert!(skin.retained_bytes() < 128 * 1024);
    let mut broken = skin.bytes().to_vec();
    broken[100] ^= 1;
    assert!(Skin::prepare(broken).is_err());
    let mut selected = 0;
    let mut stone_vertices = 0;
    for tile in [TileId(52, 64), TileId(53, 64), TileId(54, 64)] {
        let mut p = ready(TileBytes::fetch(&files, &map, tile))
            .unwrap()
            .with_source_ground()
            .with_static_tram_request(sop_world::static_tram::Request::Requested)
            .build_with_sources(map.clone(), Some(sources.clone()))
            .unwrap();
        assert!(
            Recipe::prepare(&map, &p.world.tiles[0].metadata)
                .unwrap()
                .is_some()
        );
        let mut source = Vec::new();
        let mesh = p
            .world
            .bridge_mesh_with_source(&mut |_, _, tri| {
                source.extend(tri.map(|[x, y, h]| [x as f32, h as f32, -(y as f32)]));
                Ok(())
            })
            .unwrap();
        // Every f64 collision/support face survives bit-for-bit at upload,
        // including faces that use the overhead concrete fallback.
        let sorted = |v: Vec<[f32; 3]>| {
            let mut v = v
                .into_iter()
                .map(|p| p.map(f32::to_bits))
                .collect::<Vec<_>>();
            v.sort_unstable();
            v
        };
        assert_eq!(
            sorted(source),
            sorted(mesh.vertices.iter().map(|v| v.position).collect())
        );
        for r in &mesh.materials {
            if r.family == MaterialFamily::CharlesStone {
                for v in &mesh.vertices[r.vertices.clone()] {
                    stone_vertices += 1;
                    if v.uv != [0.; 2] {
                        let expected = (f64::from(v.position[0]) * 0.966
                            + f64::from(v.position[2]) * 0.259)
                            / 5.8;
                        assert_eq!(v.uv[0], expected as f32);
                        assert!((0.035..=0.8805).contains(&v.uv[1]) || matches!(v.uv[1], 0.9015 | 0.989));
                    }
                }
            }
        }
        let bank = std::mem::replace(&mut p.static_tram, Ok(None)).unwrap().unwrap();
        assert!(bank.is_live());
        assert_eq!(bank.tile, tile);
        for part in &bank.parts {
            assert!(
                part.charles_setts <= part.indices.len() && part.charles_setts.is_multiple_of(3)
            );
            if part.charles_setts > 0 {
                assert_eq!(part.kind, sop_world::static_tram::Kind::DeckAsphalt);
                assert_eq!(part.order, -599);
                assert_ne!(part.level, 0);
                selected += part.charles_setts;
                assert!(
                    part.vertices
                        .iter()
                        .all(|v| v.position.iter().all(|v| v.is_finite()))
                );
            }
        }
        assert!(bank.stats.preparation_peak <= sop_world::static_tram::PREPARATION_BYTES);
        assert!(bank.retained_bytes() <= sop_world::static_tram::OUTPUT_BYTES);
        println!(
            "CHARLES_STONE {tile:?} slab_vertices={} selected_indices={} deck={:?} tile_cpu={}",
            mesh.vertices.len(),
            bank.parts.iter().map(|p| p.charles_setts).sum::<usize>(),
            bank.stats,
            p.cpu_budget_bytes
        );
        drop(p);
        assert!(!bank.is_live(),"finish cannot keep a retired World/support alive");
    }
    assert!(stone_vertices > 0 && selected > 0);
    assert_eq!(std::mem::size_of::<sop_world::Vertex>(), 44);
    assert_eq!(std::mem::size_of::<sop_world::static_tram::Vertex>(), 16);
    assert_eq!(MaterialFamily::CharlesStone.index(), 20);
}
