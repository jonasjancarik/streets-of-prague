use super::*;
#[test]
fn source_gauge_and_direction_keep_track_coordinate() {
    let cancel = || false;
    let mut m = Meter {
        budget: Budget {
            preparation_bytes: PREPARATION_BYTES,
            retained_bytes: OUTPUT_BYTES,
        },
        stats: Stats::default(),
        cancel: &cancel,
    };
    let lines = &[&[[0., 0.], [0., 10.]][..]][..];
    let g = geometry::ribbons(lines, &[[-0.648, -0.792], [0.648, 0.792]], true, &mut m).unwrap();
    assert_eq!(
        g.positions,
        vec![
            [-0.648, 0., 0.],
            [-0.792, 0., 0.],
            [-0.648, 0., -10.],
            [-0.792, 0., -10.],
            [0.648, 0., 0.],
            [0.792, 0., 0.],
            [0.648, 0., -10.],
            [0.792, 0., -10.]
        ]
    );
    assert_eq!(g.extra.unwrap(), vec![0., 1., 0., 1., 0., 1., 0., 1.]);
    assert_eq!(g.indices, vec![0, 2, 1, 1, 2, 3, 4, 5, 6, 5, 7, 6]);
    assert!(
        geometry::ribbons(
            lines,
            &[[-0.648, -0.792]],
            true,
            &mut Meter {
                budget: m.budget,
                stats: m.stats,
                cancel: &|| true
            }
        )
        .is_err()
    );
}
#[test]
#[ignore = "actual local Ujezd/directed-fine-cache CPU packet probe"]
fn actual_static_tram_packet() {
    use crate::{AssetSource, MapIndex, tile_job::TileBytes};
    use std::{
        future::Future,
        path::PathBuf,
        task::{Context, Poll, Waker},
    };
    struct Files(PathBuf);
    impl AssetSource for Files {
        async fn read(&self, p: &str) -> Result<Vec<u8>> {
            Ok(std::fs::read(self.0.join(p))?)
        }
        async fn read_optional(&self, p: &str) -> Result<Option<Vec<u8>>> {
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
            _ => panic!("immediate actual data"),
        }
    }
    let files =
        Files(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../public/data/ujezd_now"));
    let index = Arc::new(MapIndex::decode(&ready(files.read("index.json")).unwrap()).unwrap());
    let sources = Arc::new(ready(crate::tile_sources::TileSources::fetch(&files)).unwrap());
    let catalogue = Arc::new(
        crate::native_bins::Catalogue::decode(
            index.clone(),
            &ready(files.read("street-furniture.json")).unwrap(),
            &ready(files.read("lamps.bin.gz")).unwrap(),
        )
        .unwrap(),
    );
    let cache = std::env::var_os("SOP_R1_FACADE_CACHE").map(|p| Files(PathBuf::from(p)));
    for (id, lines, spans) in [
        (TileId(2, 1), 0, 0),
        (TileId(2, 2), 6, 2),
        (TileId(1, 1), 8, 0),
    ] {
        for captured in [false, true] {
            let mut input = ready(TileBytes::fetch(&files, &index, id))
                .unwrap()
                .with_standing_request(crate::standing_trees::Request::Requested)
                .with_land_use_request(crate::land_use::Request::Requested)
                .with_mapped_fences_request(crate::mapped_fences::Request::Requested)
                .with_static_tram_request(Request::Requested);
            if let Some(cache) = cache.as_ref().filter(|_| id != TileId(1, 1)) {
                ready(input.fetch_facades(cache, &files));
            }
            let tile = if captured {
                input.build_r1(
                    index.clone(),
                    Some(sources.clone()),
                    Some(catalogue.clone()),
                    || false,
                )
            } else {
                input.build_with_sources_and_coverage_and_bins(
                    index.clone(),
                    Some(sources.clone()),
                    &[],
                    Some(catalogue.clone()),
                    || false,
                )
            }
            .unwrap();
            let p = tile.static_tram.as_ref().unwrap().as_ref().unwrap();
            assert_eq!(p.stats.lines, lines);
            assert_eq!(p.stats.deck_spans, spans);
            assert!(
                tile.world.tiles[0]
                    .metadata
                    .roads
                    .get("trambed")
                    .is_none_or(|p| p.is_empty())
            );
            p.check(&tile.world, tile.source_digest).unwrap();
            for part in &p.parts {
                assert!(!part.indices.is_empty());
                assert!(
                    part.vertices
                        .iter()
                        .all(|v| v.position.iter().all(|v| v.is_finite()))
                );
                if part.level != 0 {
                    assert!(p.mask(&tile.world, part).unwrap().is_some());
                    for v in &part.vertices {
                        let structure = &tile.world.tiles[0].metadata.structures[0];
                        let h = tile
                            .world
                            .declared_level_sample(0, v.position[0] as f64, -v.position[2] as f64)
                            .unwrap();
                        assert_eq!(structure.level, part.level);
                        assert!((v.position[1] as f64 - h - 0.12).abs() < 0.0001);
                    }
                }
            }
            let b = Budget {
                preparation_bytes: PREPARATION_BYTES,
                retained_bytes: 1,
            };
            assert!(prepare(&tile.world, tile.source_digest, b, &|| false).is_err());
            assert!(
                prepare(
                    &tile.world,
                    tile.source_digest,
                    Budget {
                        retained_bytes: OUTPUT_BYTES,
                        ..b
                    },
                    &|| true
                )
                .is_err()
            );
            eprintln!(
                "TRAM actual {id:?} captured={captured} packet={} bank={} gpu={} stats={:?}",
                tile.cpu_budget_bytes,
                p.retained_bytes(),
                p.gpu_bytes(),
                p.stats
            );
        }
    }
}
