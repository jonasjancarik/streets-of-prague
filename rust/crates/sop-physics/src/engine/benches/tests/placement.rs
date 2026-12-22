use super::super::super::{R2_OWNER_RECORD_BYTES, R2_SHAPE_BYTES};
use super::*;
use sop_world::tile_job::physics_budget::WorkerBudget;

#[test]
#[ignore = "December 19 Praha with SOP_SURVEY_DATA"]
fn placement_keeps_kicked_container_clear_across_replacement() -> anyhow::Result<()> {
    let files = Files(PathBuf::from(std::env::var("SOP_SURVEY_DATA")?));
    let index = Arc::new(MapIndex::decode(&ready(files.read("index.json"))?)?);
    let context = Arc::new(ready(TileSources::fetch(&files))?);
    let catalogue = Arc::new(Catalogue::from_map(
        index.clone(),
        ready(files.read("street-furniture.json"))?,
        &ready(files.read("lamps.bin.gz"))?,
    )?);
    let model = PreparedBenches::prepare()?;
    let home = TileId(52, 61);
    let input = || -> anyhow::Result<TileBytes> {
        let mut b = ready(TileBytes::fetch(&files, &index, home))?
            .with_ground_work(sop_world::ground_work::Profile::NativeFullCityCache49)
            .with_source_ground()
            .with_mapped_fences_request(sop_world::mapped_fences::Request::Requested);
        ready(b.fetch_shell(
            &files,
            &index,
            sop_world::building_shell::Request::Requested,
        ));
        ready(b.fetch_traffic_signs(&files, &index, &context, Default::default(), &|| false))?;
        Ok(b)
    };
    let build = || {
        input()?.build_r1(
            index.clone(),
            Some(context.clone()),
            Some(catalogue.clone()),
            || false,
        )
    };
    let mut cache = Cache::<PreparedTile>::new(Budget {
        cpu_bytes: 1024 * 1024 * 1024,
        ..Default::default()
    })?;
    let scope = cache
        .reserve_temporary_cpu(R2_SHAPE_BYTES + R2_OWNER_RECORD_BYTES)
        .unwrap();
    let _inputs = cache
        .reserve_temporary_cpu(
            catalogue.retained_bytes()
                + context.retained_bytes()
                + model.retained_bytes()
                + index.retained_bytes()?,
        )
        .unwrap();
    let mut loan = cache
        .reserve_temporary_cpu(WorkerBudget::SourceSupport.bytes())
        .unwrap();
    let support = input()?.build_source_support_with_catalogue(
        index.clone(),
        context.clone(),
        Some(catalogue.clone()),
        || false,
    )?;
    loan.shrink_to(support.retained_bytes()? + size_of_val(&support))?;
    let candidate = support.furniture.as_ref().unwrap();
    let assets = Arc::new(
        bins::Assets::prepare(Arc::new(
            sop_world::models::furniture_bins::PreparedBins::prepare()?,
        ))
        .unwrap(),
    );
    let mut scene = Scene::new(
        1,
        index.clone(),
        assets,
        Limits {
            shape_bytes: R2_SHAPE_BYTES,
            ..Default::default()
        },
    )
    .unwrap();
    scene.configure_r2_budget().unwrap();
    cache.reconcile([Demand {
        tile: home,
        priority: 0,
        cpu_required: true,
        gpu_requested: true,
        required: true,
    }])?;
    let ticket = cache.requests()[0];
    let worker = cache
        .reserve_temporary_cpu(WorkerBudget::Maximum.bytes())
        .unwrap();
    let tile = build()?;
    let cook = |p: &PreparedTile| {
        Cooked::prepare(
            p.physics.as_ref().unwrap().as_ref().unwrap(),
            CookLimits::default(),
            || false,
        )
        .unwrap()
    };
    let cooked = cook(&tile);
    let bytes = tile.cpu_budget_bytes;
    assert!(cache.finish_prepared(ticket, Ok((tile, bytes)), worker));
    scene.expect(1, ticket).unwrap();
    scene.install(1, ticket, cooked).unwrap();
    let tile = cache.resident(home).unwrap().payload.as_ref().unwrap();
    let receipt = tile.benches.as_ref().unwrap().as_ref().unwrap();
    let row = 16793;
    let prop = Bench::from_receipt(receipt, &tile.world, ticket, row, &model)?;
    let [x, y, z, angle] = prop.spot();
    let wanted = [prop];
    let cell = |r: &sop_world::native_benches::Receipt, s: &Scene| {
        r.standing_cell(0, x, y, 0, |id| {
            s.detached_furniture_rows(1).unwrap().any(|d| d == id)
        })
    };
    let src = [Source {
        ticket,
        receipt,
        world: &tile.world,
    }];
    let scratch = cache
        .reserve_temporary_cpu(
            scene
                .bench_preparation_bytes(1, &src, &wanted, &model)
                .unwrap(),
        )
        .unwrap();
    // A private copy has matching geometry but no live publication authority.
    let wrong = [Source {
        ticket,
        receipt: candidate,
        world: &support.world,
    }];
    assert!(matches!(
        scene.prepare_benches(
            1,
            &wrong,
            &wanted,
            &model,
            Work::prepare(&cache, &scope, &scratch).unwrap()
        ),
        Err(Error::ForeignSource)
    ));
    scene
        .prepare_benches(
            1,
            &src,
            &wanted,
            &model,
            Work::prepare(&cache, &scope, &scratch).unwrap(),
        )
        .unwrap()
        .publish();
    assert_eq!(cell(receipt, &scene), 255);
    assert_eq!(cell(candidate, &scene), 255);
    let body = scene.props[0].body.body;
    let (s, c) = angle.sin_cos();
    let walker = sop_core::player::Walker {
        x: x - 1.3 * c,
        y: y - 1.3 * s,
        vx: 4.5 * c,
        vy: 4.5 * s,
        ..Default::default()
    };
    let mut hits = 0;
    scene
        .kick_bins(1, &walker, (Some(z), 0), &mut || 0.75, |hit, _| {
            assert_eq!(hit.row, row);
            hits += 1;
        })
        .unwrap();
    assert_eq!(hits, 1);
    assert_eq!(cell(receipt, &scene), 0);
    assert_eq!(cell(candidate, &scene), 0);
    drop(scratch);
    // Visible pages must finish coarse publication before replacement.
    // Model the renderer acknowledgement here, without allocating a GPU page.
    assert!(cache.begin_replacement(ticket, 0).is_none());
    assert!(cache.coarse_ready(ticket, 0));
    let key = cache.begin_replacement(ticket, 0).unwrap();
    let mut worker = cache
        .reserve_temporary_cpu(WorkerBudget::Maximum.bytes())
        .unwrap();
    let next = build()?;
    let cooked = cook(&next);
    let mut commit =
        cache.prepare_reserved_replacement(&key, next.cpu_budget_bytes, 0, &mut worker)?;
    let (_, backing) = commit.staging();
    scene
        .prepare_install_staged(1, key.next(), cooked, backing)
        .unwrap()
        .publish();
    commit.publish(next);
    drop(worker);
    let current = cache.resident(home).unwrap();
    assert_eq!(current.ticket, key.next());
    let fresh = current
        .payload
        .as_ref()
        .unwrap()
        .benches
        .as_ref()
        .unwrap()
        .as_ref()
        .unwrap();
    assert_eq!(fresh.standing_cell(0, x, y, 0, |_| false), 255);
    assert_eq!(cell(fresh, &scene), 0);
    assert_eq!(scene.props[0].body.body, body);
    assert_eq!(scene.bench_detached(&wanted[0]), Some(true));
    assert!(scene.benches_current());
    eprintln!("52_61 row={row} hits={hits} standing=255 kicked=0 replacement=0");
    Ok(())
}
