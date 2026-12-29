use super::super::super::{npc_prop_impacts, prop_impacts};
use super::*;

/// Line 9 at Národní divadlo, R566 tick 15239. Rebuild the recorded installed
/// set with real Prague data. Count the cooked colliders, not raw source layers.
#[test]
#[ignore = "requires full Praha street furniture and tile data"]
fn t15_narodni_static_overlap() {
    let files =
        Files(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../public/data/praha_now"));
    let index = Arc::new(MapIndex::decode(&ready(files.read("index.json")).unwrap()).unwrap());
    let context = Arc::new(ready(sop_world::tile_sources::TileSources::fetch(&files)).unwrap());
    let catalogue = Arc::new(
        sop_world::native_bins::Catalogue::decode(
            index.clone(),
            &ready(files.read("street-furniture.json")).unwrap(),
            &ready(files.read("lamps.bin.gz")).unwrap(),
        )
        .unwrap(),
    );
    let installed = [
        (51, 61),
        (51, 60),
        (52, 60),
        (52, 61),
        (52, 62),
        (51, 62),
        (51, 59),
        (54, 61),
        (54, 60),
        (54, 62),
        (54, 63),
        (55, 61),
        (55, 62),
        (56, 62),
        (56, 61),
        (55, 60),
        (55, 63),
    ];
    let mut city = 0;
    for (x, y) in installed {
        let tile = TileId(x, y);
        let mut bytes = ready(TileBytes::fetch(&files, &index, tile))
            .unwrap()
            .with_ground_work(sop_world::ground_work::Profile::NativeFullCityCache49)
            .with_mapped_fences_request(sop_world::mapped_fences::Request::Requested)
            .with_static_tram_request(sop_world::static_tram::Request::Requested)
            .with_ground_spacing(sop_world::ground_quality::Spacing { fine: 4., flat: 8. })
            .unwrap()
            .with_worker_budget(
                sop_world::tile_job::physics_budget::WorkerBudget::generated_within(
                    sop_world::tile_job::physics_budget::WorkerBudget::Generated.bytes(),
                )
                .unwrap(),
            );
        ready(bytes.fetch_shell(&files, &index, sop_world::building_shell::Request::Requested));
        ready(bytes.fetch_traffic_signs(&files, &index, &context, Default::default(), &|| false))
            .unwrap();
        let tile = bytes
            .build_r1(
                index.clone(),
                Some(context.clone()),
                Some(catalogue.clone()),
                || false,
            )
            .unwrap();
        let source = tile.physics.as_ref().unwrap().as_ref().unwrap();
        let cooked = Cooked::prepare_with_conversion(
            source,
            CookLimits::for_source(source),
            Cooked::conversion_bytes(source).unwrap(),
            || false,
        )
        .unwrap();
        city += cooked.colliders.len();
    }
    // Real incumbent bank, doorstep flights and tree. The replacement can
    // require one new mesh per installed tile before old handles are freed.
    let live = city + 17 + 11 + 1;
    let peak = live + installed.len();
    eprintln!("Narodni city={city} live={live} full bench overlap={peak}");
    assert!(peak > super::super::super::r2::STATIC_COLLIDERS);
    assert!(peak <= super::super::super::r2::CACHE_STATIC_COLLIDERS);
}

/// R498 stopped at scene step 14645 on the tram across the river. Use actual
/// tiles from that frame, including both long bollard rows and genuine bins.
#[test]
#[ignore = "requires full Praha street furniture and tile data"]
fn t15_standing_and_rigid_rows_share_paid_slots() {
    let files =
        Files(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../public/data/praha_now"));
    let index = Arc::new(MapIndex::decode(&ready(files.read("index.json")).unwrap()).unwrap());
    let context = Arc::new(ready(sop_world::tile_sources::TileSources::fetch(&files)).unwrap());
    let catalogue = Arc::new(
        sop_world::native_bins::Catalogue::decode(
            index.clone(),
            &ready(files.read("street-furniture.json")).unwrap(),
            &ready(files.read("lamps.bin.gz")).unwrap(),
        )
        .unwrap(),
    );
    let assets = Arc::new(
        bins::Assets::prepare(Arc::new(
            sop_world::models::furniture_bins::PreparedBins::prepare().unwrap(),
        ))
        .unwrap(),
    );
    let limits = Limits {
        props: NATIVE_R2_PROP_CAPACITY,
        chunks: NATIVE_R2_SOURCE_CHUNKS,
        shape_bytes: NATIVE_R2_SHAPE_BYTES,
        ..Default::default()
    };
    assert_eq!(
        NATIVE_R2_PROP_CAPACITY,
        BASE_PROP_CAPACITY + wire_poles::CAPACITY + lamp_posts::CAPACITY + sign_posts::NATIVE_SLOTS
    );
    assert_eq!(NATIVE_R2_PROP_CAPACITY, 160);
    assert_eq!(sign_posts::CAPACITY, 128);
    assert!(
        matches!(
            Scene::new(2, index.clone(), assets.clone(), limits),
            Err(Error::Limit)
        ),
        "Shared32 stays unchanged"
    );
    assert!(matches!(
        Scene::new_with_memory_profile(
            2,
            index.clone(),
            assets.clone(),
            Limits {
                props: NATIVE_R2_PROP_CAPACITY + 1,
                ..limits
            },
            SceneMemoryProfile::NativeFullCityCache49
        ),
        Err(Error::Limit)
    ));
    let mut scene = Scene::new_with_memory_profile(
        2,
        index.clone(),
        assets.clone(),
        limits,
        SceneMemoryProfile::NativeFullCityCache49,
    )
    .unwrap();
    scene.configure_r2_budget().unwrap();
    let mut cache = Cache::new(Budget {
        jobs: 3,
        cpu_bytes: 2 * 1024 * 1024 * 1024,
        ..Default::default()
    })
    .unwrap();
    let scope = cache
        .reserve_temporary_cpu(NATIVE_R2_SHAPE_BYTES + R2_OWNER_RECORD_BYTES)
        .unwrap();
    let _source_credit = cache
        .reserve_temporary_cpu(
            index.retained_bytes().unwrap()
                + context.retained_bytes()
                + catalogue.retained_bytes()
                + assets.source_bytes(),
        )
        .unwrap();
    cache
        .reconcile(
            [TileId(52, 62), TileId(52, 61), TileId(54, 61)].map(|tile| Demand {
                cpu_required: false,
                gpu_requested: true,
                tile,
                priority: 0,
                required: true,
            }),
        )
        .unwrap();
    for ticket in cache.requests() {
        let mut bytes = ready(TileBytes::fetch(&files, &index, ticket.tile))
            .unwrap()
            .with_ground_work(sop_world::ground_work::Profile::NativeFullCityCache49);
        ready(bytes.fetch_traffic_signs(&files, &index, &context, Default::default(), &|| false))
            .unwrap();
        let tile = bytes
            .build_r1(
                index.clone(),
                Some(context.clone()),
                Some(catalogue.clone()),
                || false,
            )
            .unwrap();
        let source = tile.physics.as_ref().unwrap().as_ref().unwrap();
        let construction = cache
            .reserve_temporary_cpu(
                Cooked::conversion_bytes(source).unwrap()
                    + CookLimits::for_source(source).reservation_bytes,
            )
            .unwrap();
        let cooked = Cooked::prepare(source, CookLimits::for_source(source), || false).unwrap();
        scene.expect(2, ticket).unwrap();
        scene.prepare_install(2, ticket, cooked).unwrap().publish();
        drop(construction);
        let n = tile.cpu_budget_bytes;
        assert!(cache.finish(ticket, Ok((tile, n))));
    }
    let home = cache
        .resident(TileId(52, 61))
        .unwrap()
        .payload
        .as_ref()
        .unwrap();
    let bins = home.bins.as_ref().unwrap().as_ref().unwrap();
    assert!(bins.instances().len() >= 2);
    for row in bins.instances().iter().take(2) {
        scene
            .add_bin(
                2,
                bins::Seed::from_receipt(bins.clone(), row.row, &assets).unwrap(),
            )
            .unwrap();
    }

    let model = PreparedBenches::prepare().unwrap();
    let _models = cache.reserve_temporary_cpu(model.retained_bytes()).unwrap();
    let sources: Vec<_> = cache
        .residents()
        .map(|r| {
            let tile = r.payload.as_ref().unwrap();
            Source {
                ticket: r.ticket,
                receipt: tile.benches.as_ref().unwrap().as_ref().unwrap(),
                world: &tile.world,
            }
        })
        .collect();
    let mut all = Vec::new();
    for source in &sources {
        for row in source.receipt.instances() {
            all.push(
                Bench::from_receipt(source.receipt, source.world, source.ticket, row.row, &model)
                    .unwrap(),
            );
        }
    }
    let capacity = NATIVE_R2_PROP_CAPACITY - 2;
    let high = capacity.min(all.len());
    assert!(high > 32);
    assert_eq!(scene.bench_capacity(), capacity);
    if all.len() > capacity {
        assert_eq!(
            scene.bench_preparation_bytes(2, &sources, &all[..=capacity], &model),
            Err(Error::Limit)
        );
    }
    // R541 had 30 rigid rows plus four bins at the first refused tick.
    // Exercise both sides of 32 with the two actual bins in this fixture.
    let car = sop_core::driving::Car::new(0., 0., 0.);
    let original = prop_impacts::Effects::new(limits.props);
    let npc = npc_prop_impacts::Effects::new(limits.props);
    assert_eq!(npc.preflight(&car, limits.props + 1, 4.), Err(Error::Limit));
    assert_eq!(original.preflight(&car, 2 * limits.props + 1, 4.), Err(Error::Limit));
    for n in [25, 30, 31, 32, high, 31, 0] {
        let wanted = &all[..n];
        let bytes = scene
            .bench_preparation_bytes(2, &sources, wanted, &model)
            .unwrap();
        let scratch = cache.reserve_temporary_cpu(bytes).unwrap();
        let before = scene.status().props;
        drop(
            scene
                .prepare_benches(
                    2,
                    &sources,
                    wanted,
                    &model,
                    Work::prepare(&cache, &scope, &scratch).unwrap(),
                )
                .unwrap(),
        );
        assert_eq!(scene.status().props, before);
        scene
            .prepare_benches(
                2,
                &sources,
                wanted,
                &model,
                Work::prepare(&cache, &scope, &scratch).unwrap(),
            )
            .unwrap()
            .publish();
        assert_eq!(scene.status().props, 2 + n);
        assert_eq!(scene.base_prop_count(), 2);
        let rows = scene.props.iter().filter(|p| matches!(p.source, PropSource::Bin(_) | PropSource::Bench(..))).count();
        assert_eq!(rows, 2 + n);
        original.preflight(&car, 2 * rows, 4.).unwrap();
        npc.preflight(&car, rows, 4.).unwrap();
        assert_eq!(scene.bench_capacity(), capacity);
        assert_eq!(scene.benches.as_ref().unwrap().excluded.len(), n);
        assert!(scene.bench_plan_current(&sources, wanted));
        assert!(scene.benches_current());
        assert!(scene.status().owned_bytes <= R2_OWNER_RECORD_BYTES);
        for b in wanted {
            assert!(scene.retains_bench(b));
        }
    }
    eprintln!(
        "T15 actual {} eligible, {high} concurrent plus two bins, cancellation and standing return",
        all.len()
    );
}
