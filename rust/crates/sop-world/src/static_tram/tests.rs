use super::*;
#[test]
#[ignore = "actual complete general deck inputs; no game/GPU"]
fn actual_general_deck_packets() {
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
            _ => panic!("immediate real file input"),
        }
    }
    for (map, id, paint, plain) in [
        ("ujezd_now", TileId(2, 3), (0, 0), 1),
        ("centrum_now", TileId(5, 3), (5, 10), 0),
    ] {
        let files = Files(
            PathBuf::from(env!("CARGO_MANIFEST_DIR"))
                .join("../../../public/data")
                .join(map),
        );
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
        for captured in [false, true] {
            let input = ready(TileBytes::fetch(&files, &index, id))
                .unwrap()
                .with_standing_request(crate::standing_trees::Request::Requested)
                .with_land_use_request(crate::land_use::Request::Requested)
                .with_mapped_fences_request(crate::mapped_fences::Request::Requested)
                .with_static_tram_request(Request::Requested);
            let result = if captured {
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
            };
            let tile = match result {
                Ok(p) => p,
                Err(e) if captured && map == "centrum_now" => {
                    let error = format!("{e:#}");
                    assert!(
                        error.contains("nonfinite draped source height"),
                        "unexpected R1 source refusal: {error}"
                    );
                    eprintln!(
                        "GENERAL_DECK {map} {id:?} captured=true UNAVAILABLE existing IR: {error}"
                    );
                    continue;
                }
                Err(e) => panic!("{e:#}"),
            };
            eprintln!(
                "GENERAL_DECK {map} {id:?} captured={captured} packet={} bank={:?}",
                tile.cpu_budget_bytes,
                tile.static_tram
                    .as_ref()
                    .map(|b| b.as_ref().map(|b| b.stats))
            );
            let bank = tile.static_tram.as_ref().unwrap().as_ref().unwrap();
            if map == "centrum_now" {
                // Exact midpoint of the real approach footway, then 32m on
                // the authored south bridge footway. No fabricated level/height.
                let start = [-780.455, -717.84];
                for d in [[0., 0.], [1., 0.], [-1., 0.], [0., 1.], [0., -1.]] {
                    let [x, y] = [start[0] + d[0], start[1] + d[1]];
                    let h = tile.world.ground(x, y);
                    assert!(h.is_finite());
                    assert_eq!(tile.world.cell_at(x, y, 0, h), 0);
                }
                let a = [-751.76, -689.14];
                let b = [-499.77, -651.30];
                let length = f64::hypot(b[0] - a[0], b[1] - a[1]);
                for distance in [0., 16., 32.] {
                    let [x, y] = std::array::from_fn(|k| a[k] + (b[k] - a[k]) * distance / length);
                    let h = tile.world.level_height(x, y, 1);
                    assert!(h.is_finite());
                    assert_eq!(tile.world.cell_at(x, y, 1, h), 0);
                }
            }
            assert_eq!((bank.stats.paint_dashed, bank.stats.paint_solid), paint);
            assert_eq!(bank.stats.plain_decks, plain);
            assert!(bank.stats.decks > 0);
            for p in &bank.parts {
                if p.kind == Kind::Paint {
                    assert_eq!(p.hold.as_ref().unwrap().len(), p.vertices.len());
                    assert!(
                        p.hold
                            .as_ref()
                            .unwrap()
                            .iter()
                            .all(|h| h.iter().all(|v| v.is_finite()) && h[2] == 0.13)
                    );
                } else {
                    assert!(p.hold.is_none());
                }
                assert!(!p.top_only);
            }
            if captured {
                assert!(tile.cpu_budget_bytes <= crate::tile_job::physics_budget::RETAINED_BYTES);
            }
        }
    }
}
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
        external_bytes: 0,
    };
    let lines = &[&[[0., 0.], [0., 10.]][0..]][0..];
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
                cancel: &|| true,
                external_bytes: 0
            }
        )
        .is_err()
    );
}
#[test]
#[ignore = "actual local Prague static-tram CPU packet"]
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
#[test]
#[ignore = "actual local Ujezd/directed-fine-cache CPU packet probe"]
fn actual_praha_static_tram_53_59_and_charles_packet_indices() {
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
        Files(PathBuf::from(std::env::var_os("SOP_ACTUAL_PRAHA").expect("actual Prague data root")));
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
    let mut selected=0;
    for id in [TileId(53, 59),TileId(52,64),TileId(53,64),TileId(54,64)] {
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
            let bank=tile.static_tram.as_ref().expect("actual requested static-tram packet").as_ref().expect("53_59 complete packet must fit the unchanged family and tile budgets");
            assert!(bank.retained_bytes()<=OUTPUT_BYTES);
            assert_eq!(bank.stats.lines,tile.world.tiles[0].metadata.rails.as_ref().unwrap().iter().filter(|r|r.kind=="tram").count());
            assert!(!bank.parts.is_empty());
            assert!(bank.parts.iter().all(|p|!p.indices.is_empty()&&p.vertices.len()<=32768&&p.indices.iter().all(|&i|usize::from(i)<p.vertices.len())));
            for p in &bank.parts {
                assert!(p.charles_setts<=p.indices.len()&&p.charles_setts.is_multiple_of(3));
                if p.charles_setts>0 {assert_eq!(p.kind,Kind::DeckAsphalt);assert_eq!(p.order,-599);assert_ne!(p.level,0);selected+=p.charles_setts;}
                if p.kind==Kind::Paint {let hold=p.hold.as_ref().unwrap();assert_eq!(hold.len(),p.vertices.len());assert!(hold.iter().all(|h|h.iter().all(|x|x.is_finite())&&h[2]==0.13));}
                else {assert!(p.hold.is_none());}
                assert_eq!(p.bytes(),p.vertices.len()*16+(p.indices.len()*2).div_ceil(4)*4+p.hold.as_ref().map_or(0,|h|h.len()*12));
            }
            bank.check(&tile.world,tile.source_digest).unwrap();
            eprintln!("tile={id:?} captured={captured} packet={} bank={} stats={:?}",tile.cpu_budget_bytes,bank.retained_bytes(),bank.stats);
            let direct = prepare(&tile.world,tile.source_digest,Budget {preparation_bytes: PREPARATION_BYTES,retained_bytes:OUTPUT_BYTES}, &|| false);
            eprintln!("direct={:?}",direct.as_ref().map(|p|p.retained_bytes()).map_err(|e|format!("{e:#}")));
            assert!(direct.is_ok());
        }
    }
    assert!(selected>0,"actual Charles setts index prefixes survive narrowing");
}

#[test]
#[ignore = "actual local Prague captured Source rail/trambed projection; no game/GPU"]
fn actual_praha_source_seams_preserve_rail_and_trambed_packets() {
    actual_praha_source_seam_profiles(&[false, true], None);
}
#[test]
#[ignore = "actual local Prague default mixed render proof; no game/GPU"]
fn actual_praha_default_mixed_render_proof() {
    actual_praha_source_seam_profiles(&[false], None);
}
#[test]
#[ignore = "required explicit8/2 first failed home diagnostic; no game/GPU"]
fn actual_praha_quality_source_seam_diagnostic() {
    actual_praha_source_seam_profiles(&[true], Some(TileId(52, 61)));
}
fn actual_praha_source_seam_profiles(profiles: &[bool], only_home: Option<TileId>) {
    use crate::{
        AssetSource, MapIndex,
        facade_shade::{self, Ground, Limits, Source},
        streaming::Ticket,
        tile_job::TileBytes,
    };
    use std::{
        collections::BTreeMap,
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
            _ => panic!("immediate real file input"),
        }
    }
    let files = Files(PathBuf::from(
        std::env::var_os("SOP_ACTUAL_PRAHA").expect("actual Prague data root"),
    ));
    let index = Arc::new(MapIndex::decode(&ready(files.read("index.json")).unwrap()).unwrap());
    let sources = Arc::new(ready(crate::tile_sources::TileSources::fetch(&files)).unwrap());
    // Legacy default IR may prove the same default receiver; a quality render
    // without an actual render witness must never borrow physical geometry.
    for quality in [false, true] {
        let input = ready(TileBytes::fetch(&files, &index, TileId(53, 61)))
            .unwrap()
            .with_source_ground()
            .with_ground_work(crate::ground_work::Profile::NativeFullCityCache49);
        let input = if quality {
            input
                .with_ground_spacing(crate::ground_quality::Spacing { fine: 2., flat: 8. })
                .unwrap()
        } else {
            input
        };
        let tile = input
            .build_r1(index.clone(), Some(sources.clone()), None, || false)
            .unwrap();
        assert!(
            tile.world.render_ground_layers().is_none(),
            "unrequested legacy path has no render witness"
        );
        assert_eq!(Ground::fallback_source(&tile).is_some(), !quality);
        let physical = tile.physics.as_ref().unwrap().as_ref().unwrap();
        let before = Arc::strong_count(physical);
        let ground = Ground::from_tile_with_source_proof(
            Ticket {
                tile: TileId(53, 61),
                generation: 1,
            },
            &tile,
        )
        .unwrap();
        let extra = if quality {
            0
        } else {
            physical.retained_bytes() + 2 * std::mem::size_of::<usize>()
        };
        assert_eq!(
            ground.pin_bytes(),
            tile.ground_world_pin_bytes() + tile.ground_chunks_pin_bytes() + extra
        );
        assert_eq!(Arc::strong_count(physical), before + usize::from(!quality));
        drop(ground);
        assert_eq!(Arc::strong_count(physical), before);
        eprintln!(
            "TRAM_FALLBACK quality={quality} physical_fallback={} extra_pin={extra}",
            !quality
        );
    }
    let diagnostic = only_home.is_some();
    eprintln!("TRAM_DIAGNOSTIC_SCOPE={diagnostic}");
    let captured_tiles = [
        TileId(52, 61),
        TileId(52, 60),
        TileId(51, 61),
        TileId(52, 62),
        TileId(51, 60),
        TileId(51, 62),
        TileId(52, 59),
    ];
    for &quality in profiles {
        let build = |id| {
            let captured = captured_tiles.contains(&id);
            let input = ready(TileBytes::fetch(&files, &index, id))
                .unwrap()
                .with_source_ground()
                .with_ground_work(crate::ground_work::Profile::NativeFullCityCache49)
                .with_static_tram_request(Request::Requested);
            let input = if quality {
                input
                    .with_ground_spacing(crate::ground_quality::Spacing { fine: 2., flat: 8. })
                    .unwrap()
            } else {
                input
            };
            let tile = if captured {
                input.build_r1(index.clone(), Some(sources.clone()), None, || false)
            } else {
                input.build_with_sources(index.clone(), Some(sources.clone()))
            }
            .unwrap();
            assert_eq!(
                tile.physics.as_ref().unwrap().is_some(),
                captured,
                "ordinary render receivers retain no physical IR"
            );
            assert!(
                tile.world.render_ground_layers().is_some(),
                "actual render producer witness requested for every receiver"
            );
            assert!(
                Ground::fallback_source(&tile).is_none(),
                "World witness supersedes physical IR even on R1 tiles"
            );
            eprintln!(
                "TRAM_TILE quality={quality} tile={id:?} captured={captured} packet={} spacing={:?} paved={:?}",
                tile.cpu_budget_bytes,
                tile.world.render_spacing,
                tile.world.paved.as_ref().map(|p| &p.error)
            );
            tile
        };
        let mut tiles = BTreeMap::new();
        for id in captured_tiles.into_iter().filter(|_| !diagnostic) {
            tiles.insert(id, build(id));
        }
        for home in [
            TileId(52, 61),
            TileId(53, 61),
            TileId(54, 61),
            TileId(51, 61),
        ] {
            if only_home.is_some_and(|id| home != id) {
                continue;
            }
            tiles.entry(home).or_insert_with(|| build(home));
            let mut auxiliary_bytes = 0;
            for kind in [Kind::Rail, Kind::Trambed] {
                let needed =
                    facade_shade::needed_tram_tiles(&tiles[&home], kind, Limits::default())
                        .unwrap();
                for &id in &needed {
                    tiles.entry(id).or_insert_with(|| build(id));
                }
                let source = Source::from_tram(
                    Ticket {
                        tile: home,
                        generation: 1,
                    },
                    &tiles[&home],
                    kind,
                    Limits::default(),
                    &|| false,
                )
                .unwrap();
                let grounds = needed
                    .iter()
                    .map(|&id| {
                        let tile = &tiles[&id];
                        let ground = Ground::from_tile_with_source_proof(
                            Ticket {
                                tile: id,
                                generation: 1,
                            },
                            tile,
                        )
                        .unwrap();
                        assert_eq!(
                            ground.pin_bytes(),
                            tile.ground_world_pin_bytes() + tile.ground_chunks_pin_bytes()
                        );
                        assert!(ground.matches(tile));
                        ground
                    })
                    .collect::<Vec<_>>();
                let result = facade_shade::prepare(&source, &grounds, Limits::default(), &|| false);
                eprintln!(
                    "TRAM_PROJECTION quality={quality} home={home:?} kind={kind:?} needed={needed:?} result={:?}",
                    result
                        .as_ref()
                        .map(|p| (
                            p.source_triangles,
                            p.source_area,
                            p.covered_area,
                            p.quantized_area,
                            p.collapsed_area,
                            p.source_seam_cells,
                            p.source_seam_area,
                            p.work,
                            p.preparation_bytes
                        ))
                        .map_err(|e| format!("{e:?}"))
                );
                let projected=result.expect("complete actual Source rail/trambed projection within unchanged work/memory limits");
                if projected.source_triangles == 0 {
                    continue;
                }
                assert!(projected.source_seam_cells > 0);
                let compact = projected
                    .compact(Limits::default(), source.retained_bytes(), &|| false)
                    .unwrap();
                eprintln!(
                    "TRAM_COMPACT quality={quality} home={home:?} kind={kind:?} bytes={} work={} vertices={} indices={}",
                    compact.retained_bytes(),
                    compact.work,
                    compact.vertices().len(),
                    compact.indices().len()
                );
                auxiliary_bytes += compact.retained_bytes() + 2 * std::mem::size_of::<usize>();
                assert!(
                    auxiliary_bytes <= 1024 * 1024,
                    "unchanged combined native per-tile auxiliary packet cap"
                );
                if home == TileId(53, 61) && kind == Kind::Rail {
                    let unproven = needed
                        .iter()
                        .map(|&id| {
                            Ground::from_tile(
                                Ticket {
                                    tile: id,
                                    generation: 1,
                                },
                                &tiles[&id],
                            )
                            .unwrap()
                        })
                        .collect::<Vec<_>>();
                    assert!(
                        matches!(
                            facade_shade::prepare(&source, &unproven, Limits::default(), &|| false),
                            Err(facade_shade::Error::Uncovered { .. })
                        ),
                        "final-f32 proximity alone must not repair real source seams"
                    );
                }
            }
        }
    }
}
