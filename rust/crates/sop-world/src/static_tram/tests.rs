use super::*;

#[test]
fn crossing_mask_contains_every_exact_hit_at_seams_caps_and_cell_boundaries() {
    let bounds = [-500., 2500., -250., 2750.];
    let track = |a, b| Rail { kind: "tram".into(), pts: vec![a, b] };
    let rails = [
        track([-503., 2550.], [-490., 2550.]),
        track([-469.18, 2555.77], [-454.42, 2558.60]),
        track([-375., 2600.], [-375., 2700.]),
        track([-450., 2670.], [-240., 2670.]),
    ];
    let decks = [DeckRail { level: -1, pts: vec![[-466., 2715.], [-424., 2716.]] }];
    let cells = LaneCells::new(bounds, &rails, &[], &decks).unwrap();
    let tunnel = LaneCells::new(bounds, &[], &[], &decks).unwrap();
    assert!(tunnel.near(-440., 2715.));
    let mut skipped = 0;
    for i in 0..=512 {
        for j in 0..=512 {
            let x = bounds[0] + f64::from(i) * 250. / 512.;
            let y = bounds[1] + f64::from(j) * 250. / 512.;
            if !cells.near(x, y) {
                skipped += 1;
                let axes = tram_lines(&rails, &[]).chain(decks.iter().map(|r| r.pts.as_slice()));
                assert!(Rail::track(axes, x, y).is_none());
                for heading in [[1., 0.], [0., 1.], [-0.508, 0.861]] {
                    assert!(!rails.iter().any(|r| r.crosses_lane(x, y, heading)));
                }
            }
        }
    }
    assert!(skipped > 200_000);
    for [x, y] in rails.iter().flat_map(|r| r.pts.iter().copied()) {
        for offset in [-WALKING_RADIUS, -CROSSING_RADIUS, 0., CROSSING_RADIUS, WALKING_RADIUS] {
            assert!(cells.near(x + offset, y) && cells.near(x, y + offset));
        }
    }
}

#[test]
fn walkers_leave_a_margin_beyond_the_same_rail_axis() {
    let mut rail = Rail {
        kind: "tram".into(),
        pts: vec![[0., 0.], [0., 0.], [8., 0.], [8., 10.]],
    };
    let track_at = |r: &Rail, x, y| Rail::track(tram_lines(std::slice::from_ref(r), &[]), x, y);
    for (x, y, along, side) in [
        (2., -CROSSING_RADIUS, [1., 0.], CROSSING_RADIUS),
        (4., 1., [1., 0.], -1.),
        (7.5, 0.75, [0., 1.], -0.5),
        (9., 7., [0., 1.], 1.),
    ] {
        let track = track_at(&rail, x, y).unwrap();
        assert_eq!(track.along, along);
        assert_eq!(track.side, side);
        assert!(rail.crosses_lane(x, y, [along[1], -along[0]]));
    }
    assert!(track_at(&rail, 1., CROSSING_RADIUS + 0.01).is_some());
    assert!(!rail.crosses_lane(1., CROSSING_RADIUS + 0.01, [0., 1.]));
    assert!(track_at(&rail, 1., WALKING_RADIUS + 0.01).is_none());
    assert!(track_at(&rail, -2., 0.).is_none());
    rail.kind = "rail".into();
    assert!(track_at(&rail, 2., 0.).is_none());
}

#[test]
fn queue_uses_the_local_tram_tangent_and_both_limits_of_a_segment() {
    let a = [-469.18, 2555.77];
    let b = [-454.42, 2558.60];
    let mut rail = Rail { kind: "tram".into(), pts: vec![a, a, b] };
    let lane = [-0.508, 0.861];
    assert!(rail.crosses_lane(-458.785, 2557.723, lane));
    assert!(rail.crosses_lane(-458.785, 2557.723, [0.508, -0.861]));
    assert!(!rail.crosses_lane(-458.785, 2557.723, [1., 0.]));
    assert!(!rail.crosses_lane(-458.785, 2557.723, [-1., 0.]));
    assert!(!rail.crosses_lane(-458.785, 2560., lane));
    assert!(!rail.crosses_lane(-452., 2559., lane));
    rail.kind = "rail".into();
    assert!(!rail.crosses_lane(-458.785, 2557.723, lane));
}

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
            let tile = result.unwrap_or_else(|e| panic!("{map} {id:?} captured={captured}: {e:#}"));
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
                    if p.kind==Kind::PathBorder{let values=p.hold.as_ref().unwrap();assert_eq!(values.len(),p.vertices.len());assert!(values.iter().all(|v|v[0].abs()<=0.3&&v[1]==0.&&v[2]==0.));}else{assert!(p.hold.is_none());}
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
fn rail_ends_share_an_axis_through_a_switch_and_material_change() {
    let mut m = Meter {
        profile: crate::ground_work::Profile::Shared,
        budget: Budget { preparation_bytes: PREPARATION_BYTES, retained_bytes: OUTPUT_BYTES },
        stats: Stats::default(), cancel: &|| false, external_bytes: 0,
    };
    let p = [4., 1.];
    let embedded = [vec![[0., 0.], p], vec![p, [8., 1.]]];
    let formed = [vec![[8., 0.3], p], vec![p, [4., -3.]]];
    let joins = joints::Joints::new(&formed, &embedded, &[], &[], &mut m).unwrap();
    let lines = embedded.each_ref().map(Vec::as_slice);
    let g = geometry::joined_ribbons(&lines, &[[-0.648,-0.792],[0.648,0.792]], true, Some(&joins), &mut m).unwrap();
    assert_eq!(g.positions[2..4], g.positions[8..10]);
    assert_eq!(g.positions[6..8], g.positions[12..14]);
    let (a, step) = joins.at(p, [0.,1.], &mut m).unwrap();
    let (b, _) = joins.at(p, [0.,-1.], &mut m).unwrap();
    assert!(step);
    assert_eq!(a, [-b[0], -b[1]]);
    assert!((a[0].hypot(a[1]) - 1.).abs() < 1e-12);
    assert!(!joins.at(p, [1.,0.], &mut m).unwrap().1);
    assert!(!joins.at([4.,1.1], [0.,1.], &mut m).unwrap().1);
}

#[test]
fn two_ends_of_a_sharp_bend_keep_both_rails_connected() {
    // At Anděl the only continuation of the approach from Nádražní
    // starts at a 60° angle. Independent normals leave a 72 cm gap.
    let mut m = Meter {
        profile: crate::ground_work::Profile::Shared,
        budget: Budget {
            preparation_bytes: PREPARATION_BYTES,
            retained_bytes: OUTPUT_BYTES,
        },
        stats: Stats::default(),
        cancel: &|| false,
        external_bytes: 0,
    };
    let p = [-4407.13, 1384.66];
    // The finer survey splits the incoming leg just 63 cm before p.
    for (a, b) in [
        ([-4404.90, 1382.17], [-4405.78, 1388.73]),
        ([-4406.69, 1384.21], [-4406.12, 1387.43]),
    ] {
        let tracks = [vec![a, p], vec![p, b]];
        let joins = joints::Joints::new(&[], &tracks, &[], &[], &mut m).unwrap();
        let lines = tracks.each_ref().map(Vec::as_slice);
        let g = geometry::joined_ribbons(
            &lines,
            &[[-0.648, -0.792], [0.648, 0.792]],
            true,
            Some(&joins),
            &mut m,
        )
        .unwrap();
        assert_eq!(g.positions[2..4], g.positions[8..10]);
        assert_eq!(g.positions[6..8], g.positions[12..14]);
        let [x, _, z] = g.positions[2];
        let [u, _, w] = g.positions[6];
        assert!(((x - u).hypot(z - w) - 1.296).abs() < 1e-10);
        for (i, band) in g.positions.chunks_exact(4).enumerate() {
            let (start, end) = if i < 2 { (a, p) } else { (p, b) };
            for j in 0..2 {
                let [x, _, z] = band[j];
                let [u, _, w] = band[j + 2];
                assert!((u - x) * (end[0] - start[0]) - (w - z) * (end[1] - start[1]) > 0.);
            }
        }
    }

    // Perpendicular ends meeting at one coordinate do not form a bend.
    let corner = [vec![[0., -3.], [0., 0.]], vec![[0., 0.], [4., 0.]]];
    let joins = joints::Joints::new(&[], &corner, &[], &[], &mut m).unwrap();
    for axis in [[1., 0.], [0., -1.]] {
        assert_eq!(joins.at([0., 0.], axis, &mut m).unwrap().0, axis);
    }
}

#[test]
fn source_gauge_and_direction_keep_track_coordinate() {
    let cancel = || false;
    let mut m = Meter {
        profile: crate::ground_work::Profile::Shared,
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
                profile: m.profile,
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
    let files = Files(PathBuf::from(
        std::env::var_os("SOP_ACTUAL_PRAHA").expect("actual Prague data root"),
    ));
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
    let mut selected = 0;
    for id in [
        TileId(53, 59),
        TileId(52, 64),
        TileId(53, 64),
        TileId(54, 64),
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
            let bank = tile
                .static_tram
                .as_ref()
                .expect("actual requested static-tram packet")
                .as_ref()
                .expect("53_59 complete packet must fit the unchanged family and tile budgets");
            assert!(bank.retained_bytes() <= OUTPUT_BYTES);
            assert_eq!(
                bank.stats.lines,
                tile.world.tiles[0]
                    .metadata
                    .rails
                    .as_ref()
                    .unwrap()
                    .iter()
                    .filter(|r| r.kind == "tram")
                    .count()
            );
            assert!(!bank.parts.is_empty());
            assert!(bank.parts.iter().all(|p| !p.indices.is_empty()
                && p.vertices.len() <= 32768
                && p.indices.iter().all(|&i| usize::from(i) < p.vertices.len())));
            for p in &bank.parts {
                assert!(p.charles_setts <= p.indices.len() && p.charles_setts.is_multiple_of(3));
                if p.charles_setts > 0 {
                    assert_eq!(p.kind, Kind::DeckAsphalt);
                    assert_eq!(p.order, -599);
                    assert_ne!(p.level, 0);
                    selected += p.charles_setts;
                }
                if p.kind == Kind::Paint {
                    let hold = p.hold.as_ref().unwrap();
                    assert_eq!(hold.len(), p.vertices.len());
                    assert!(
                        hold.iter()
                            .all(|h| h.iter().all(|x| x.is_finite()) && h[2] == 0.13)
                    );
                } else {
                    if p.kind==Kind::PathBorder{let values=p.hold.as_ref().unwrap();assert_eq!(values.len(),p.vertices.len());assert!(values.iter().all(|v|v[0].abs()<=0.3&&v[1]==0.&&v[2]==0.));}else{assert!(p.hold.is_none());}
                }
                assert_eq!(
                    p.bytes(),
                    p.vertices.len() * 16
                        + (p.indices.len() * 2).div_ceil(4) * 4
                        + p.hold.as_ref().map_or(0, |h| h.len() * 12)
                );
            }
            bank.check(&tile.world, tile.source_digest).unwrap();
            eprintln!(
                "tile={id:?} captured={captured} packet={} bank={} stats={:?}",
                tile.cpu_budget_bytes,
                bank.retained_bytes(),
                bank.stats
            );
            let direct = prepare(
                &tile.world,
                tile.source_digest,
                Budget {
                    preparation_bytes: PREPARATION_BYTES,
                    retained_bytes: OUTPUT_BYTES,
                },
                &|| false,
            );
            eprintln!(
                "direct={:?}",
                direct
                    .as_ref()
                    .map(|p| p.retained_bytes())
                    .map_err(|e| format!("{e:#}"))
            );
            assert!(direct.is_ok());
        }
    }
    assert!(
        selected > 0,
        "actual Charles setts index prefixes survive narrowing"
    );
}

#[test]
#[ignore = "actual local Prague captured Source rail/trambed projection; no game/GPU"]
fn actual_praha_source_seams_preserve_rail_and_trambed_packets() {
    actual_praha_source_seam_profiles(&[false, true], None, false);
}
#[test]
#[ignore = "actual local Prague default mixed render proof; no game/GPU"]
fn actual_praha_default_mixed_render_proof() {
    actual_praha_source_seam_profiles(&[false], None, false);
}
#[test]
#[ignore = "actual canonical default54_62 rail receiver failure; no game/GPU"]
fn actual_praha_canonical_default_rail_receiver() {
    actual_praha_source_seam_profiles(&[false], Some(TileId(54, 62)), false);
}
#[test]
#[ignore = "next actual canonical default54_60 rail receiver; no game/GPU"]
fn actual_praha_canonical_next_rail_receiver() {
    actual_praha_source_seam_profiles(&[false], Some(TileId(54, 60)), true);
}
#[test]
#[ignore = "R236 full native constructor54_61 receiver/content reproduction; no game/GPU"]
fn actual_praha_canonical_full_native_rail_receiver() {
    actual_praha_source_seam_profiles(&[false], Some(TileId(54, 61)), true);
}
#[test]
#[ignore = "R241 held New map actual53_65/current ordinary4receiver refusal; no game/GPU"]
fn actual_praha_new_map_rail_receiver() {
    actual_praha_source_seam_profiles(&[false], Some(TileId(53, 65)), true);
}
#[test]
#[ignore = "R254 map relocation actual54_65 receiver refusal; no game/GPU"]
fn actual_praha_new_map_east_rail_receiver() {
    actual_praha_source_seam_profiles(&[false], Some(TileId(54, 65)), true);
}
#[test]
#[ignore = "R258 full native Auto4/8 actual52_61 rail coverage; no game/GPU"]
fn actual_praha_auto_rail_receiver() {
    actual_praha_source_seam_profiles(&[false], Some(TileId(52, 61)), true);
}
#[test]
#[ignore = "R241 Ujezd held saved-Hatch actual required-render rail footprint; no game/GPU"]
fn actual_ujezd_saved_hatch_rail_dependency_footprints() {
    use crate::{AssetSource,MapIndex,tile_job::TileBytes};
    use std::{future::Future,path::PathBuf,task::{Context,Poll,Waker}};
    struct Files(PathBuf);
    impl AssetSource for Files{
        async fn read(&self,p:&str)->Result<Vec<u8>>{Ok(std::fs::read(self.0.join(p))?)}
        async fn read_optional(&self,p:&str)->Result<Option<Vec<u8>>>{match std::fs::read(self.0.join(p)){Ok(v)=>Ok(Some(v)),Err(e)if e.kind()==std::io::ErrorKind::NotFound=>Ok(None),Err(e)=>Err(e.into())}}
    }
    fn ready<F:Future>(f:F)->F::Output{let mut f=std::pin::pin!(f);match f.as_mut().poll(&mut Context::from_waker(Waker::noop())){Poll::Ready(v)=>v,_=>panic!("immediate real file input")}}
    let files=Files(PathBuf::from(std::env::var_os("SOP_ACTUAL_UJEZD").expect("actual absolute Ujezd data")));
    let index=Arc::new(MapIndex::decode(&ready(files.read("index.json")).unwrap()).unwrap());
    let sources=Arc::new(ready(crate::tile_sources::TileSources::fetch(&files)).unwrap());
    let catalogue=Arc::new(crate::native_bins::Catalogue::decode(index.clone(),&ready(files.read("street-furniture.json")).unwrap(),&ready(files.read("lamps.bin.gz")).unwrap()).unwrap());
    let bounds=[-index.origin[0],-index.origin[1],index.size[0]-index.origin[0],index.size[1]-index.origin[1]];
    // Exact required_render_gpu.protected roster from the failed saved-Hatch
    // checkpoint; this is not a city/whole-map sweep or additional reference.
    let homes=[TileId(0,0),TileId(1,0),TileId(1,1),TileId(2,0),TileId(2,1),TileId(2,2),TileId(3,0),TileId(3,1),TileId(4,1)];
    eprintln!("UJEZD_FOOTPRINT_SCOPE origin={:?} size={:?} bounds={bounds:?} homes={homes:?}",index.origin,index.size);
    for id in homes{
        let mut input=ready(TileBytes::fetch(&files,&index,id)).unwrap().with_source_ground().with_ground_work(crate::ground_work::Profile::NativeFullCityCache49)
            .with_static_tram_request(Request::Requested).with_roof_clutter(true).with_standing_request(crate::standing_trees::Request::Requested)
            .with_land_use_request(crate::land_use::Request::Requested).with_mapped_fences_request(crate::mapped_fences::Request::Requested).with_ground_relief_request(crate::ground_relief::Request::Requested);
        ready(input.fetch_shell(&files,&index,crate::building_shell::Request::Requested));ready(input.fetch_ground_relief(&files,&index));
        if sources.traffic_sign_source().is_some(){ready(input.fetch_traffic_signs(&files,&index,&sources,Default::default(),&||false)).unwrap();input=input.with_worker_budget(crate::tile_job::physics_budget::WorkerBudget::for_facade_cache(true));}
        let tile=if id==TileId(2,1){input.build_r1(index.clone(),Some(sources.clone()),Some(catalogue.clone()),||false)}else{input.build_with_sources_and_coverage_and_bins(index.clone(),Some(sources.clone()),&[],Some(catalogue.clone()),||false)}.unwrap();
        let bank=tile.static_tram.as_ref().unwrap().as_ref().unwrap();let needed=crate::facade_shade::needed_tram_tiles(&tile,Kind::Rail,Default::default());
        eprintln!("UJEZD_FOOTPRINT home={id:?} source_digest={:02x?} static={:?} needed={needed:?}",tile.source_digest,bank.stats);
        if needed.is_err(){
            let mut shown=0;
            for part in bank.parts.iter().filter(|p|p.level==0&&p.kind==Kind::Rail){for (at,ids)in part.indices.as_chunks::<3>().0.iter().enumerate(){
                let triangle=ids.map(|i|part.vertices[i as usize]);let xy=triangle.map(|v|[f64::from(v.position[0]),-f64::from(v.position[2])]);let xyz_alpha=triangle.map(|v|[v.position[0],v.position[1],v.position[2],v.coordinate]);
                if xy.iter().any(|p|p[0]<bounds[0]||p[1]<bounds[1]||p[0]>bounds[2]||p[1]>bounds[3]){
                    eprintln!("UJEZD_OUTSIDE home={id:?} face={at} xyz_alpha={xyz_alpha:?} source_xy={xy:?} map_bounds={bounds:?}");shown+=1;if shown==4{break;}
                }
            }if shown==4{break;}}
        }
        assert!(needed.is_ok(),"actual required source {id:?}: {needed:?}");
    }
}
#[test]
#[ignore = "all18 actual R235 startup rail owners/cohorts, default render witness; no game/GPU"]
fn actual_praha_canonical_startup_rail_cohort() {
    actual_praha_source_seam_profiles(&[false], None, true);
}
#[test]
#[ignore = "required explicit8/2 first failed home diagnostic; no game/GPU"]
fn actual_praha_quality_source_seam_diagnostic() {
    actual_praha_source_seam_profiles(&[true], Some(TileId(52, 61)), false);
}
fn native_reference_rows(
    reply: &serde_json::Value,
    id: TileId,
    required: bool,
) -> Option<[&serde_json::Value; 3]> {
    let key = serde_json::json!([id.0, id.1]);
    let rows = [
        &reply["static_tram"]["layers"],
        &reply["road_markings"],
        &reply["road_paint"]["tiles"],
    ]
    .map(|rows| {
        rows.as_array()
            .expect("actual native comparison table")
            .iter()
            .find(|row| row["ticket"]["tile"] == key)
    });
    if required || rows.iter().any(Option::is_some) {
        assert!(
            rows.iter().all(Option::is_some),
            "all claimed native comparison rows must exist for {id:?}"
        );
        Some(rows.map(Option::unwrap))
    } else {
        None
    }
}
#[test]
fn native_reference_requires_anchor_rows_and_scopes_unavailable_neighbors() {
    let empty = serde_json::json!({"static_tram":{"layers":[]},"road_markings":[],"road_paint":{"tiles":[]}});
    assert!(native_reference_rows(&empty, TileId(56, 62), false).is_none());
    assert!(
        std::panic::catch_unwind(|| native_reference_rows(&empty, TileId(54, 61), true)).is_err()
    );
    let partial = serde_json::json!({"static_tram":{"layers":[{"ticket":{"tile":[54,61]}}]},"road_markings":[],"road_paint":{"tiles":[]}});
    assert!(
        std::panic::catch_unwind(|| native_reference_rows(&partial, TileId(54, 61), false))
            .is_err()
    );
}
#[test]
#[ignore = "full Prague banks and matching native startup reference, no GPU"]
fn actual_praha_wenceslas_rail_receiver() {
    exercise_praha_projection(&[false], Some(TileId(59, 60)), true, true);
}

#[test]
#[ignore = "recorded Hradcanska arrival and full Prague banks"]
fn actual_praha_arrival_fan_and_cut_roads() {
    for home in [TileId(49, 70), TileId(55, 69), TileId(48, 70), TileId(49, 71)] {
        exercise_praha_projection(&[false], Some(home), true, true);
    }
}

#[test]
#[ignore = "full Prague banks and matching native 51_69 Hradcanska arrival"]
fn actual_praha_hradcanska_bed() {
    exercise_praha_projection(&[false], Some(TileId(51, 69)), true, true);
}

#[test]
#[ignore = "full Prague banks and matching native 54_69 Hradcanska east arrival"]
fn actual_praha_hradcanska_east_bed() {
    exercise_praha_projection(&[false], Some(TileId(54, 69)), true, true);
}

#[test]
#[ignore = "full Prague banks and matching native 61_63 guide tram bed"]
fn actual_praha_guide_bed() {
    exercise_praha_projection(&[false], Some(TileId(61, 63)), true, true);
}

#[test]
#[ignore = "full Prague banks and matching native 61_64 deck failure"]
fn actual_praha_large_deck() {
    exercise_praha_projection(&[false], Some(TileId(61, 64)), true, true);
}

#[test]
#[ignore = "full Prague banks and matching native 56_60 T15 approach"]
fn actual_praha_divadlo_rail_split() {
    exercise_praha_projection(&[false], Some(TileId(56,60)), true, true);
}

#[test]
#[ignore = "actual full Prague Wenceslas startup receipt and matching production banks"]
fn actual_praha_summer_cut() {
    exercise_praha_projection(&[false], Some(TileId(58,63)), true, true);
}

#[test]
#[ignore = "actual Hradcanska overhead, matching production banks"]
fn actual_praha_inspector_cut() {
    exercise_praha_projection(&[false], Some(TileId(53,69)), true, true);
}

#[test]
#[ignore = "December 19 survey and native reuse58on/last.json required"]
fn december_station_east_rail_overlay() {
    exercise_praha_projection(&[false], Some(TileId(59, 56)), true, true);
}

fn actual_praha_source_seam_profiles(
    profiles: &[bool],
    only_home: Option<TileId>,
    canonical: bool,
) {
    exercise_praha_projection(profiles, only_home, canonical, false);
}

fn exercise_praha_projection(
    profiles: &[bool],
    only_home: Option<TileId>,
    canonical: bool,
    sliced: bool,
) {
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
    let catalogue = canonical.then(|| {
        Arc::new(
            crate::native_bins::Catalogue::decode(
                index.clone(),
                &ready(files.read("street-furniture.json")).unwrap(),
                &ready(files.read("lamps.bin.gz")).unwrap(),
            )
            .unwrap(),
        )
    });
    let actual_reply = canonical.then(|| {
        let path = std::env::var_os("SOP_NATIVE_TRAM_ERROR")
            .expect("actual native full error reply used for content comparison");
        let raw=serde_json::from_slice::<serde_json::Value>(&std::fs::read(path).unwrap()).unwrap();
        raw.get("reply").or_else(||raw.get("last")).unwrap_or(&raw).clone()
    });
    let ticket_for=|tile:TileId| Ticket{tile,generation:actual_reply.as_ref().and_then(|r|r["static_tram"]["layers"].as_array()).and_then(|rows|rows.iter().find(|r|r["ticket"]["tile"]==serde_json::json!([tile.0,tile.1]))).and_then(|r|r["ticket"]["generation"].as_u64()).unwrap_or(1)};
    // Legacy default IR may prove the same default receiver; a quality render
    // without an actual render witness must never borrow physical geometry.
    for quality in [false, true].into_iter().filter(|_| !canonical) {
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
    // R235 error0 startup had only52_61 physical; every other receiver was
    // ordinary. Existing seven-captured preparation remains a separate scope.
    let divadlo = canonical && sliced && only_home == Some(TileId(56,60));
    let captured_tiles: &[TileId] = if divadlo {
        &[TileId(55,60),TileId(56,60),TileId(56,61)]
    } else if canonical {
        &[TileId(52, 61)]
    } else {
        &[
            TileId(52, 61),
            TileId(52, 60),
            TileId(51, 61),
            TileId(52, 62),
            TileId(51, 60),
            TileId(51, 62),
            TileId(52, 59),
        ]
    };
    let homes: &[TileId] = if canonical {
        &[
            TileId(52, 61),
            TileId(51, 61),
            TileId(53, 61),
            TileId(51, 60),
            TileId(51, 62),
            TileId(51, 59),
            TileId(54, 61),
            TileId(54, 60),
            TileId(54, 62),
            TileId(51, 58),
            TileId(52, 58),
            TileId(54, 59),
            TileId(51, 63),
            TileId(54, 63),
            TileId(55, 62),
            TileId(54, 58),
            TileId(55, 59),
            TileId(53, 58),
        ]
    } else {
        &[
            TileId(52, 61),
            TileId(53, 61),
            TileId(54, 61),
            TileId(51, 61),
            TileId(54, 62),
        ]
    };
    let homes=only_home.as_ref().map(std::slice::from_ref).unwrap_or(homes);
    let mut failures = Vec::new();
    let (mut max_peak, mut max_bank, mut max_work) = (0, 0, 0);
    for &quality in profiles {
        let build = |id: TileId| {
            let captured = actual_reply.as_ref()
                .and_then(|r| r["static_tram"]["layers"].as_array())
                .and_then(|rows| rows.iter().find(|r| r["ticket"]["tile"] == serde_json::json!([id.0,id.1])))
                .and_then(|r| r["r1_captured"].as_bool())
                .unwrap_or_else(|| captured_tiles.contains(&id));
            let mut input = ready(TileBytes::fetch(&files, &index, id))
                .unwrap()
                .with_source_ground()
                .with_ground_work(crate::ground_work::Profile::NativeFullCityCache49)
                .with_static_tram_request(Request::Requested);
            let actual_spacing=actual_reply.as_ref().and_then(|r|r["static_tram"]["layers"].as_array())
                .and_then(|rows|rows.iter().find(|r|r["ticket"]["tile"]==serde_json::json!([id.0,id.1])))
                .and_then(|r|{let s=&r["render_spacing"];Some(crate::ground_quality::Spacing{fine:s["fine"].as_f64()?,flat:s["flat"].as_f64()?})});
            if let Some(spacing)=actual_spacing{input=input.with_ground_spacing(spacing).unwrap();}
            if canonical {
                input = input
                    .with_roof_clutter(true)
                    .with_standing_request(crate::standing_trees::Request::Requested)
                    .with_land_use_request(crate::land_use::Request::Requested)
                    .with_mapped_fences_request(crate::mapped_fences::Request::Requested)
                    .with_ground_relief_request(crate::ground_relief::Request::Requested);
                ready(input.fetch_shell(&files, &index, crate::building_shell::Request::Requested));
                if sources.traffic_sign_source().is_some() {
                    ready(input.fetch_traffic_signs(
                        &files,
                        &index,
                        &sources,
                        Default::default(),
                        &|| false,
                    ))
                    .unwrap();
                }
                ready(input.fetch_ground_relief(&files, &index));
                //52_61 is the captured constructor seed (mvp uses Maximum);
                // later ordinary sign workers use Streaming's Generated loan.
                if !captured && sources.traffic_sign_source().is_some() {
                    input = input.with_worker_budget(
                        crate::tile_job::physics_budget::WorkerBudget::for_facade_cache(false),
                    );
                }
            }
            let input = if quality {
                input
                    .with_ground_spacing(crate::ground_quality::Spacing { fine: 2., flat: 8. })
                    .unwrap()
            } else {
                input
            };
            let tile = if captured {
                input.build_r1(
                    index.clone(),
                    Some(sources.clone()),
                    catalogue.clone(),
                    || false,
                )
            } else {
                input.build_with_sources_and_coverage_and_bins(
                    index.clone(),
                    Some(sources.clone()),
                    &[],
                    catalogue.clone(),
                    || false,
                )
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
            let mut roles = BTreeMap::new();
            for c in tile
                .chunks
                .iter()
                .filter(|c| c.role.ground_level() == Some(0) && c.visibility.visible(true, false))
            {
                let count = roles.entry(c.role).or_insert((0usize, 0usize, 0usize));
                count.0 += 1;
                count.1 += c.vertices.len();
                count.2 += c.indices.len() / 3;
            }
            if canonical {
                assert!(tile.world.source_ground && tile.world.render_ground_layers().is_some());
                assert_eq!(tile.world.render_spacing, actual_spacing);
                assert!(tile.world.render_roof_clutter && tile.shell_requested);
                assert_eq!(
                    tile.world.standing_request,
                    crate::standing_trees::Request::Requested
                );
                assert_eq!(
                    tile.world.land_use_request,
                    crate::land_use::Request::Requested
                );
                assert_eq!(
                    tile.world.mapped_fences_request,
                    crate::mapped_fences::Request::Requested
                );
                assert_eq!(tile.world.static_tram_request, Request::Requested);
                assert!(tile.world.road_markings.requested && tile.world.road_paint.requested);
                use crate::render_roles::Role;
                let expected = match id {
                    // R715: Source s.standing yields 39/38 and 19/15
                    // stud/rib strips respectively on 54_61 and 54_62.
                    // Keep the separate native receipt comparison exact.
                    TileId(54, 61) => Some((386, 227, 0)),
                    TileId(54, 60) => Some((164, 94, 0)),
                    TileId(54, 62) => Some((130, 98, 0)),
                    TileId(53, 61) => Some((0, 0, 632)),
                    _ => None,
                };
                if let Some((paint, tactile, court)) = expected {
                    for (role, n) in [
                        (Role::GroundRoadPaint, paint),
                        (Role::GroundTactile, tactile),
                        (Role::GroundCourtPaint, court),
                    ] {
                        assert_eq!(
                            roles.get(&role).map_or(0, |c| c.2),
                            n,
                            "authored real receiver role {id:?}/{role:?}"
                        );
                    }
                }
                let reply = actual_reply.as_ref().unwrap();
                let required = matches!(
                    id,
                    TileId(54, 61) | TileId(54, 60) | TileId(54, 62) | TileId(53, 61) | TileId(53,65)
                );
                if let Some([row, markings_row, paint_row]) =
                    native_reference_rows(reply, id, required)
                {
                    if divadlo {
                        assert_eq!(row["r1_captured"], captured);
                    }
                    assert_eq!(
                        row["source_digest"],
                        serde_json::to_value(tile.source_digest).unwrap()
                    );
                    let bank = tile.static_tram.as_ref().unwrap().as_ref().unwrap();
                    if sliced && id == TileId(61, 64) && only_home == Some(id) {
                        assert_eq!(row["error"], "static tram ground finish: Limit");
                        assert_eq!(bank.parts.len(), 20);
                        assert_eq!((bank.stats.vertices, bank.stats.indices), (92465, 525981));
                        let deck = bank.parts.iter().max_by_key(|p| p.vertices.len()).unwrap();
                        assert_eq!(deck.kind, Kind::DeckMosaic);
                        assert_eq!((deck.vertices.len(), deck.indices.len()), (55641, 331092));
                        assert!(deck.indices.iter().any(|&i| i > 32767));
                        assert!(bank.retained_bytes() > OUTPUT_BYTES);
                        assert!(bank.stats.preparation_peak <= PREPARATION_BYTES);
                        assert!(bank.stats.work > WORK);
                        assert!(bank.stats.work <= facade_shade::SLICE_WORK * facade_shade::MAX_SLICES);
                        for i in 0..bank.parts.iter().filter(|p| p.level != 0).count() {
                            assert!(bank.upload_part_bytes(i).unwrap() <= crate::models::landmarks::upload_budget::FRAME_BYTES);
                        }
                        let tight = Budget {
                            preparation_bytes: PREPARATION_BYTES,
                            retained_bytes: bank.retained_bytes() - 1,
                        };
                        assert!(prepare_with_profile(&tile.world, tile.source_digest, tight,
                            &|| false, crate::ground_work::Profile::NativeFullCityCache49).is_err());
                    } else {
                        assert_eq!(row["stats"], serde_json::to_value(bank.stats).unwrap(),
                            "complete native static bank content/attributes");
                    }
                    let actual = serde_json::to_value(tile.world.road_markings).unwrap();
                    for name in [
                        "requested",
                        "crossings",
                        "bars",
                        "ends",
                        "classed_ends",
                        "studs",
                        "ribs",
                        "triangles",
                        "vertices",
                        "bytes",
                        "work",
                        "scratch_bound",
                    ] {
                        assert_eq!(
                            actual[name], markings_row["counts"][name],
                            "native crossing content {id:?}/{name}"
                        );
                    }
                    let actual = serde_json::to_value(tile.world.road_paint).unwrap();
                    for name in [
                        "requested",
                        "dashed",
                        "solid",
                        "arrows",
                        "parking",
                        "levels",
                        "vertices",
                        "triangles",
                        "bytes",
                        "work",
                        "source_bytes",
                        "turn_digest",
                    ] {
                        assert_eq!(
                            actual[name], paint_row["stats"][name],
                            "native road paint content {id:?}/{name}"
                        );
                    }
                    eprintln!(
                        "TRAM_NATIVE_REFERENCE tile={id:?} static=true crossings=true road_paint=true"
                    );
                } else {
                    eprintln!(
                        "TRAM_NATIVE_REFERENCE tile={id:?} unavailable_outside_failed_snapshot=true equality_claim=false"
                    );
                }
            }
            eprintln!(
                "TRAM_NATIVE_RECIPE full={canonical} tile={id:?} source_digest={:02x?} roles={roles:?} static={:?} markings={:?} road_paint={:?} shell_requested={} signs={}",
                tile.source_digest,
                tile.static_tram
                    .as_ref()
                    .map(|p| p.as_ref().map(|p| p.stats)),
                tile.world.road_markings,
                tile.world.road_paint,
                tile.shell_requested,
                sources.traffic_sign_source().is_some()
            );
            tile
        };
        let mut tiles = BTreeMap::new();
        for id in captured_tiles.iter().copied().filter(|_| !diagnostic) {
            tiles.insert(id, build(id));
        }
        for &home in homes {
            if only_home.is_some_and(|id| home != id) {
                continue;
            }
            tiles.entry(home).or_insert_with(|| build(home));
            let mut auxiliary_bytes = 0;
            let rail_only = divadlo || (canonical && sliced && home == TileId(58,63));
            if rail_only {
                let bank = tiles[&home].static_tram.as_ref().unwrap().as_ref().unwrap();
                assert_eq!(bank.parts.len(), 1);
                assert_eq!(bank.parts[0].kind, Kind::Rail);
                assert_eq!(bank.parts[0].indices.len(), if divadlo { 6417 } else { 2880 });
            }
            let station_east = canonical && sliced && home == TileId(59,56);
            if station_east {
                let bank = tiles[&home].static_tram.as_ref().unwrap().as_ref().unwrap();
                assert!(!bank.parts.iter().any(|p| p.kind == Kind::Trambed));
                assert_eq!(bank.parts.iter().filter(|p| p.kind == Kind::Rail)
                    .map(|p| p.indices.len()).sum::<usize>(), 724 * 3);
            }
            let kinds: &[Kind] = if rail_only || station_east { &[Kind::Rail] } else { &[Kind::Rail, Kind::Trambed] };
            for &kind in kinds {
                let needed =
                    facade_shade::needed_tram_tiles(&tiles[&home], kind, Limits::default())
                        .unwrap();
                for &id in &needed {
                    tiles.entry(id).or_insert_with(|| build(id));
                }
                let source = Source::from_tram(
                    ticket_for(home),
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
                            ticket_for(id),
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
                if sliced {
                    let cap = 4 * 1024 * 1024;
                    let header = 2 * std::mem::size_of::<usize>();
                    let result = facade_shade::prepare_tram_sliced(
                        &source, &grounds, cap - header, &|| false, &|_| std::thread::yield_now(),
                    );
                    if home == TileId(59, 60) && kind == Kind::Rail {
                        let unproven = needed.iter().map(|&id| {
                            Ground::from_tile(ticket_for(id), &tiles[&id]).unwrap()
                        }).collect::<Vec<_>>();
                        assert!(matches!(
                            facade_shade::prepare_tram_sliced(
                                &source, &unproven, cap - header, &|| false, &|_| {},
                            ),
                            Err(facade_shade::Error::Foreign)
                        ));
                        assert!(matches!(
                            facade_shade::prepare(&source, &unproven, Limits::default(), &|| false),
                            Err(facade_shade::Error::Uncovered { .. })
                        ));
                    }
                    match result {
                        Ok(projected) => {
                            auxiliary_bytes += projected.retained_bytes() + header;
                            assert!(auxiliary_bytes <= cap);
                            eprintln!("TRAM_SLICED {home:?} {kind:?} bytes={auxiliary_bytes} work={}",projected.metrics().work);
                            assert!(!projected.sources().is_empty());
                            if home == TileId(59, 60) {
                                assert!(projected.metrics().source_seam_cells > 0);
                            }
                        }
                        Err(e) => failures.push((home,kind,e)),
                    }
                    continue;
                }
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
                if std::env::var_os("SOP_TRAM_PROOF_DIAG").is_some()
                    && let Err(facade_shade::Error::Uncovered { point, .. }) = &result
                {
                    for g in &grounds {
                        for l in g
                            .world
                            .render_ground_layers()
                            .unwrap_or(&[])
                            .iter()
                            .filter(|l| l.kind() == crate::physics_source::Kind::Kerb)
                        {
                            let o = l.origin();
                            for ids in l.triangles() {
                                let p = ids.map(|id| {
                                    let v = l.positions()[id as usize];
                                    [o[0] + v[0], o[2] + v[2], -(o[1] + v[1])]
                                });
                                let area = (p[1][0] - p[0][0]) * (p[2][2] - p[0][2])
                                    - (p[1][2] - p[0][2]) * (p[2][0] - p[0][0]);
                                if area.abs() > 1e-8 {
                                    continue;
                                }
                                let d = (0..3)
                                    .map(|k| {
                                        sop_core::network::seg_dist(
                                            point[0],
                                            point[1],
                                            [p[k][0], p[k][2]],
                                            [p[(k + 1) % 3][0], p[(k + 1) % 3][2]],
                                        )
                                    })
                                    .fold(f64::INFINITY, f64::min);
                                if d < 0.005 {
                                    eprintln!(
                                        "PROOF_WALL owner={:?} distance={d:?} points={p:?}",
                                        g.ticket
                                    );
                                }
                            }
                        }
                    }
                }
                let projected = match result {
                    Ok(p) => p,
                    Err(e) if canonical => {
                        failures.push((home, kind, e));
                        continue;
                    }
                    Err(e) => panic!(
                        "complete actual Source rail/trambed projection within unchanged work/memory limits: {e:?}"
                    ),
                };
                if canonical && home == TileId(54, 61) && kind == Kind::Rail {
                    assert_eq!(
                        projected.vertices().len(),
                        111792,
                        "R236 actual full native projection input domain"
                    );
                    let bank = tiles[&home].static_tram.as_ref().unwrap().as_ref().unwrap();
                    assert_eq!(
                        (
                            bank.stats.vertices,
                            bank.stats.indices,
                            bank.stats.lines,
                            bank.stats.decks,
                            bank.stats.parts
                        ),
                        (7778, 40215, 15, 2, 7),
                        "exact actual native static bank content"
                    );
                    assert_eq!(
                        tiles[&home].source_digest,
                        [
                            139, 252, 208, 72, 212, 138, 166, 8, 253, 13, 141, 88, 210, 116, 174,
                            135, 181, 193, 67, 251, 247, 231, 164, 203, 151, 102, 41, 103, 52, 25,
                            151, 149
                        ]
                    );
                }
                max_peak = max_peak.max(projected.preparation_bytes);
                max_work = max_work.max(projected.work);
                if projected.source_triangles == 0 {
                    continue;
                }
                if [
                    TileId(52, 61),
                    TileId(53, 61),
                    TileId(54, 61),
                    TileId(51, 61),
                    TileId(54, 62),
                ]
                .contains(&home)
                {
                    assert!(projected.source_seam_cells > 0);
                }
                let expanded = |p: &facade_shade::Prepared| {
                    p.indices().iter().fold(0xcbf29ce484222325u64, |h, &i| {
                        let v = p.vertices()[i as usize];
                        [
                            v.position[0].to_bits(),
                            v.position[1].to_bits(),
                            v.position[2].to_bits(),
                            v.alpha.to_bits(),
                        ]
                        .into_iter()
                        .fold(h, |h, b| (h ^ u64::from(b)).wrapping_mul(0x100000001b3))
                    })
                };
                let digest = expanded(&projected);
                let index_count = projected.indices().len();
                let original_bounds = projected.bounds();
                let legacy_bytes = projected.vertices().len() * 44
                    + projected.indices().len() * 4
                    + 64 * 1024
                    + projected.retained_bytes()
                    + source.retained_bytes();
                let legacy_work = if legacy_bytes <= Limits::default().bytes {
                    let mut entries = projected
                        .vertices()
                        .iter()
                        .enumerate()
                        .map(|(i, v)| {
                            (
                                [
                                    v.position[0].to_bits(),
                                    v.position[1].to_bits(),
                                    v.position[2].to_bits(),
                                    v.alpha.to_bits(),
                                ],
                                i,
                            )
                        })
                        .collect::<Vec<_>>();
                    let comparisons = std::cell::Cell::new(0u64);
                    entries.sort_unstable_by(|a, b| {
                        comparisons.set(comparisons.get() + 1);
                        a.0.cmp(&b.0)
                    });
                    Some(
                        projected.work
                            + comparisons.get()
                            + projected.vertices().len() as u64 * 5
                            + projected.indices().len() as u64,
                    )
                } else {
                    None
                };
                eprintln!(
                    "TRAM_COMPACT_LEGACY home={home:?} kind={kind:?} scratch={legacy_bytes} work={legacy_work:?} vertices={} indices={index_count}",
                    projected.vertices().len()
                );
                let compact = match projected.compact(
                    Limits::default(),
                    source.retained_bytes(),
                    &|| false,
                ) {
                    Ok(p) => p,
                    Err(e) if canonical => {
                        eprintln!("TRAM_COMPACT_ERROR home={home:?} kind={kind:?} error={e:?}");
                        failures.push((home, kind, e));
                        continue;
                    }
                    Err(e) => panic!("actual compact packet: {e:?}"),
                };
                assert_eq!(compact.indices().len(), index_count);
                assert_eq!(
                    expanded(&compact),
                    digest,
                    "every ordered expanded triangle and all four f32 words preserved"
                );
                assert_eq!(
                    compact.bounds(),
                    original_bounds,
                    "exact native projected bounds preserved"
                );
                max_peak = max_peak.max(compact.preparation_bytes);
                eprintln!(
                    "TRAM_COMPACT quality={quality} home={home:?} kind={kind:?} bytes={} work={} vertices={} indices={}",
                    compact.retained_bytes(),
                    compact.work,
                    compact.vertices().len(),
                    compact.indices().len()
                );
                auxiliary_bytes += compact.retained_bytes() + 2 * std::mem::size_of::<usize>();
                max_bank = max_bank.max(auxiliary_bytes);
                assert!(
                    auxiliary_bytes <= 1024 * 1024,
                    "unchanged combined native per-tile auxiliary packet cap"
                );
                if [TileId(52, 61), TileId(53, 61), TileId(54, 65)].contains(&home) && kind == Kind::Rail {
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
    eprintln!(
        "TRAM_MATRIX canonical={canonical} homes={} profiles={profiles:?} max_preparation={max_peak} max_compact_bank={max_bank} max_projection_work={max_work} failures={failures:?}",
        homes.len()
    );
    assert!(
        failures.is_empty(),
        "every actual canonical startup home must project: {failures:?}"
    );
}
