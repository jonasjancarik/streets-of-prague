#![allow(dead_code)]
use sop_world::streaming::NATIVE_CPU_WORLDS as CPU_WORLDS;
#[path = "../src/native_static_tram_jobs.rs"]
mod native_static_tram_jobs;
#[path = "../src/streaming/overlay_ground.rs"]
mod overlay_ground;
use anyhow::{Context, Result};
use sop_world::{
    AssetSource, MapIndex,
    streaming::{Budget, Cache, Demand, TileId},
    tile_job::TileBytes,
};
use std::{path::PathBuf, sync::Arc};
fn rail_cache(tiles: &[TileId]) -> Result<(Cache<sop_world::tile_job::PreparedTile>, Vec<Demand>)> {
    let data = Files(std::env::var_os("SOP_ACTUAL_PRAHA").context("Prague bank")?.into());
    let index = Arc::new(MapIndex::decode(&ready(data.read("index.json"))?)?);
    let sources = Arc::new(ready(sop_world::tile_sources::TileSources::fetch(&data))?);
    let mut cache = Cache::new(Budget {
        tiles: 49, jobs: 2, cpu_bytes: 768 * 1024 * 1024, gpu_bytes: 512 * 1024 * 1024,
    })?;
    let mut demands = Vec::new();
    for &tile in tiles {
        demands.push(Demand { tile, priority: 0, required: true, cpu_required: true, gpu_requested: true });
        cache.reconcile(demands.iter().copied())?;
        let ticket = cache.requests()[0];
        let packet = ready(TileBytes::fetch(&data,&index,tile))?
            .with_ground_work(sop_world::ground_work::Profile::NativeFullCityCache49)
            .with_static_tram_request(sop_world::static_tram::Request::Requested)
            .build_r1(index.clone(),Some(sources.clone()),None,||false)?;
        let bytes = packet.cpu_budget_bytes;
        assert!(cache.finish(ticket,Ok((packet,bytes))));
    }
    Ok((cache, demands))
}

#[test]
#[ignore = "actual Prague Malostranska occupied rail projection with adjoining receivers"]
fn actual_malostranska_occupied_rail() -> Result<()> {
    use sop_world::static_tram::Kind;
    let (mut cache, mut demands) = rail_cache(&[TileId(53,65),TileId(53,67),TileId(54,66),TileId(53,66)])?;
    let home = cache.resident(TileId(53,66)).unwrap().ticket;
    let mut rails = native_static_tram_jobs::State::new(Kind::Rail)?;
    rails.reconcile(&mut cache, None)?;
    assert!(rails.next_work_for(&cache, 1, Some(home))?.is_none());
    // While the next tile loads, only the tracks on the player's way go ahead.
    demands.push(Demand { tile: TileId(53,68), priority: 1, required: false, cpu_required: false, gpu_requested: true });
    cache.reconcile(demands.iter().copied())?;
    assert_eq!(cache.requests().len(), 1);
    assert!(rails.next_work_for(&cache, 0, None)?.is_none());
    let p = cache.resident(home.tile).unwrap().payload.as_ref().unwrap();
    let [x0, y0, x1, y1] = p.world.tiles[0].metadata.r#box;
    let here = [x0.midpoint(x1), y0.midpoint(y1)];
    assert_eq!(rails.next_on_way(&cache, [here; 2], 150.).map(|r| r.1), Some(home));
    let away = [here[0] + 5000., here[1]];
    assert!(rails.next_on_way(&cache, [away; 2], 150.).is_none());
    assert_eq!(rails.next_on_way(&cache, [away, here], 3000.).map(|r| r.1), Some(home));
    let work = rails.next_work_for(&cache, 0, Some(home))?
        .context("occupied Malostranska rail projection")?;
    let done = work.run();
    assert_eq!(done.ticket(), home);
    assert!(rails.complete(done, &mut cache, 0)?);
    let status = rails.status();
    let row = status["tiles"].as_array().unwrap().iter()
        .find(|r| r["ticket"]["generation"] == home.generation).unwrap();
    assert_eq!(row["ready"], true, "{status}");
    assert_eq!(status["ready_tiles"], 1);
    Ok(())
}

#[test]
#[ignore = "actual Prague Lidicka crossing projection and recovery priority"]
fn actual_lidicka_crossing_priority() -> Result<()> {
    use sop_world::static_tram::Kind;
    let (mut cache, demands) = rail_cache(&[TileId(51,57),TileId(52,57),TileId(52,58)])?;
    let home = cache.resident(TileId(52,58)).unwrap().ticket;
    let crossing = cache.resident(TileId(52,57)).unwrap().ticket;
    let point = [-4086.8050852289634,1436.6780766756751];
    let mut rails = native_static_tram_jobs::State::new(Kind::Rail)?;
    rails.reconcile(&mut cache,None)?;
    assert_eq!(rails.crossing(&cache,home,point, |_| true),None);
    while let Some(work) = rails.next_work(&cache,0)? {
        assert!(rails.complete(work.run(),&mut cache,0)?, "{}",rails.status());
    }
    let before = cache.counts();
    assert_eq!(rails.crossing(&cache,home,point, |_| true),Some(crossing));
    assert_eq!(rails.crossing(&cache,home,point, |_| false),None);
    let mut stale = home;
    stale.generation += 1;
    assert_eq!(rails.crossing(&cache,stale,point, |_| true),None);
    assert_eq!(cache.counts().gpu_bytes,before.gpu_bytes);
    assert_eq!(cache.counts().cpu_bytes,before.cpu_bytes);
    cache.reconcile(demands.into_iter().filter(|d| d.tile != TileId(51,57)))?;
    assert_eq!(rails.crossing(&cache,home,point, |_| true),None);
    rails.reconcile(&mut cache,None)?;
    cache.reconcile([])?;
    rails.reconcile(&mut cache,None)?;
    assert_eq!(cache.counts().cpu_bytes,0);
    Ok(())
}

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
fn ready<F: std::future::Future>(f: F) -> F::Output {
    let mut f = std::pin::pin!(f);
    match f
        .as_mut()
        .poll(&mut std::task::Context::from_waker(std::task::Waker::noop()))
    {
        std::task::Poll::Ready(v) => v,
        _ => panic!("immediate real file input"),
    }
}
#[test]
#[ignore = "actual Source rails/final ground/lifetime; explicit SOP_FACADE_CACHE"]
fn actual_tram_ground_cohort_projection_and_owner_release() -> Result<()> {
    let data =
        Files(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../public/data/ujezd_now"));
    let fine = Files(
        std::env::var_os("SOP_FACADE_CACHE")
            .context("actual existing route cache")?
            .into(),
    );
    let index = Arc::new(MapIndex::decode(&ready(data.read("index.json"))?)?);
    let sources = Arc::new(ready(sop_world::tile_sources::TileSources::fetch(&data))?);
    let catalogue = Arc::new(sop_world::native_bins::Catalogue::decode(
        index.clone(),
        &ready(data.read("street-furniture.json"))?,
        &ready(data.read("lamps.bin.gz"))?,
    )?);
    for captured in [false, true] {
        let mut cache = Cache::new(Budget {
            tiles: 49,
            jobs: 2,
            cpu_bytes: 768 * 1024 * 1024,
            gpu_bytes: 512 * 1024 * 1024,
        })?;
        let mut demands = Vec::new();
        let mut ticket = None;
        for id in [TileId(1, 2), TileId(2, 2), TileId(3, 2)] {
            let mut input = ready(TileBytes::fetch(&data, &index, id))?
                .with_standing_request(sop_world::standing_trees::Request::Requested)
                .with_land_use_request(sop_world::land_use::Request::Requested)
                .with_mapped_fences_request(sop_world::mapped_fences::Request::Requested)
                .with_static_tram_request(sop_world::static_tram::Request::Requested);
            if id == TileId(2, 2) {
                ready(input.fetch_facades(&fine, &data));
            }
            let p = if captured && id != TileId(3, 2) {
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
            }?;
            eprintln!(
                "TRAM COHORT tile={id:?} captured={captured} packet={} bank={:?}",
                p.cpu_budget_bytes,
                p.static_tram.as_ref().map(|b| b.as_ref().map(|p| p.stats))
            );
            let bytes = p.cpu_budget_bytes;
            demands.push(Demand {
                cpu_required: false,
                gpu_requested: true,
                tile: id,
                priority: 0,
                required: true,
            });
            cache.reconcile(demands.iter().copied())?;
            let t = cache.requests()[0];
            assert_eq!(t.tile, id);
            if id == TileId(2, 2) {
                ticket = Some(t);
            }
            assert!(cache.finish(t, Ok((p, bytes))));
        }
        let ticket = ticket.unwrap();
        let base = cache.counts().cpu_bytes;
        let home = cache
            .resident(ticket.tile)
            .unwrap()
            .payload
            .as_ref()
            .unwrap();
        let weak = Arc::downgrade(&home.world);
        let needed = sop_world::facade_shade::needed_tram_tiles(
            home,
            sop_world::static_tram::Kind::Rail,
            Default::default(),
        )?;
        eprintln!("TRAM NEEDED {needed:?}");
        assert!(needed.contains(&TileId(2, 2)) && needed.len() > 1);
        let mut state = native_static_tram_jobs::State::new(sop_world::static_tram::Kind::Rail)?;
        state.reconcile(&mut cache, None)?;
        let work = state
            .next_work(&cache, 0)?
            .context("genuine complete rail cohort")?;
        let key = work.key();
        assert!(state.next_work(&cache, 0)?.is_none());
        let done = work.run();
        assert_eq!(done.ticket(), ticket);
        let accepted = state.complete(done, &mut cache, 0)?;
        eprintln!(
            "TRAM PROJECTION captured={captured} accepted={accepted} status={}",
            state.status()
        );
        assert!(accepted);
        assert!(cache.counts().cpu_bytes > base);
        let retained = cache.counts().cpu_bytes;
        cache.reset_render();
        state.reset_render();
        assert_eq!(cache.counts().cpu_bytes, retained);
        assert_eq!(
            state.worker_failed(&key, "late completion".into(), &cache),
            Err(native_static_tram_jobs::Error::Stale)
        );
        let neighbor = cache.resident(TileId(3, 2)).unwrap();
        let old = native_static_tram_jobs::OwnerStamp::new(
            neighbor.ticket,
            neighbor.payload.as_ref().unwrap(),
        );
        state.before_replace(&old, &mut cache, None)?;
        assert_eq!(cache.counts().cpu_bytes, base);
        cache.reconcile([])?;
        state.reconcile(&mut cache, None)?;
        assert_eq!(cache.counts().cpu_bytes, 0);
        assert!(weak.upgrade().is_none());
    }
    Ok(())
}

#[test]
#[ignore = "actual local Prague captured Source worker ownership; no game/GPU"]
fn actual_source_proof_error_provenance_and_cancelled_stale_retry() -> Result<()> {
    actual_mixed_source_ownership_profiles(&[false, true])
}
#[test]
#[ignore = "actual default mixed render proof loan/ownership; no game/GPU"]
fn actual_default_mixed_source_ownership() -> Result<()> {
    actual_mixed_source_ownership_profiles(&[false])
}
fn actual_mixed_source_ownership_profiles(profiles: &[bool]) -> Result<()> {
    use sop_world::static_tram::Kind;
    let data = Files(
        std::env::var_os("SOP_ACTUAL_PRAHA")
            .context("actual Prague absolute data root")?
            .into(),
    );
    let index = Arc::new(MapIndex::decode(&ready(data.read("index.json"))?)?);
    let sources = Arc::new(ready(sop_world::tile_sources::TileSources::fetch(&data))?);
    // The survey maps the old [53,61] pair onto the bridge deck. It
    // must render directly without requesting a ground projection.
    let bridge = ready(TileBytes::fetch(&data, &index, TileId(53,61)))?
        .with_source_ground()
        .with_ground_work(sop_world::ground_work::Profile::NativeFullCityCache49)
        .with_static_tram_request(sop_world::static_tram::Request::Requested)
        .build_with_sources(index.clone(), Some(sources.clone()))?;
    let bank = bridge.static_tram.as_ref().unwrap().as_ref().unwrap();
    assert!(bank.parts.iter().any(|part| matches!(part.kind, Kind::Rail | Kind::SurveyRail)
        && part.level == 1 && !part.indices.is_empty()));
    assert!(!bank.parts.iter().any(|part| part.kind == Kind::Rail
        && part.level == 0 && !part.indices.is_empty()));
    drop(bridge);

    // Malostranska has a real level-zero rail source with three
    // neighboring ground receivers. Keep one physical and two render-only.
    let captured_tiles = [TileId(53, 65)];
    for &quality in profiles {
        let build = |id| {
            let input = ready(TileBytes::fetch(&data, &index, id))?
                .with_source_ground()
                .with_ground_work(sop_world::ground_work::Profile::NativeFullCityCache49)
                .with_static_tram_request(sop_world::static_tram::Request::Requested);
            let input = if quality {
                input.with_ground_spacing(sop_world::ground_quality::Spacing {
                    fine: 2.,
                    flat: 8.,
                })?
            } else {
                input
            };
            let tile = if captured_tiles.contains(&id) {
                input.build_r1(index.clone(), Some(sources.clone()), None, || false)
            } else {
                input.build_with_sources(index.clone(), Some(sources.clone()))
            }?;
            assert_eq!(
                tile.physics.as_ref().unwrap().is_some(),
                captured_tiles.contains(&id)
            );
            assert!(tile.world.render_ground_layers().is_some());
            assert!(sop_world::facade_shade::Ground::fallback_source(&tile).is_none());
            Ok::<_, anyhow::Error>(tile)
        };
        let demands = [TileId(53, 65), TileId(53, 66), TileId(54, 66), TileId(53, 67)].map(|tile| Demand {
            tile,
            priority: 0,
            required: true,
            cpu_required: true,
            gpu_requested: true,
        });
        let mut cache = Cache::new(Budget {
            tiles: 49,
            jobs: 2,
            cpu_bytes: 768 * 1024 * 1024,
            gpu_bytes: 512 * 1024 * 1024,
        })?;
        let mut present = Vec::new();
        for d in demands {
            present.push(d);
            cache.reconcile(present.iter().copied())?;
            let t = cache.requests()[0];
            let p = build(t.tile)?;
            let bytes = p.cpu_budget_bytes;
            assert!(cache.finish(t, Ok((p, bytes))));
        }
        let mut state = native_static_tram_jobs::State::new(Kind::Rail)?;
        state.reconcile(&mut cache, None)?;
        // The same real World/Ticket can switch independent CPU-only source
        // eligibility without a geometry revision. Only the explicit donor
        // role removes its coordinator row; all ground data remains available.
        let home_ticket=cache.resident(TileId(53, 66)).unwrap().ticket;
        let mut cpu_demands=demands;
        let cpu=cpu_demands.iter_mut().find(|d|d.tile==home_ticket.tile).unwrap();
        cpu.required=false;cpu.gpu_requested=false;
        cache.reconcile(cpu_demands)?;
        state.reconcile_receivers(&mut cache,None,&[])?;
        assert!(state.status()["tiles"].as_array().unwrap().iter().any(|r|r["ticket"]["generation"]==home_ticket.generation));
        let bed=native_static_tram_jobs::State::new(Kind::Trambed)?;
        let plan=overlay_ground::Plan::prepare(&cache,&state,&bed,&cpu_demands,&[home_ticket.tile])?;
        assert!(plan.sources.contains(home_ticket.tile),"retained image keeps receiver closure");
        let baseline=cache.counts().cpu_bytes;
        let work=state.next_work_for(&cache, 0, Some(home_ticket))?.context("real source before donor demotion")?;
        let key=work.key();
        let dormant = overlay_ground::Plan::prepare(&cache,&state,&bed,&cpu_demands,&[])?;
        assert!(!dormant.sources.contains(home_ticket.tile));
        let mut roles = overlay_ground::State::default();
        assert!(roles.accept(&cache, &dormant));
        assert_eq!(roles.tickets(), &[home_ticket]);
        state.reconcile_receivers(&mut cache,None,roles.tickets())?;
        assert!(state.status()["tiles"].as_array().unwrap().iter().all(|r|r["ticket"]["generation"]!=home_ticket.generation));
        assert!(state.receiver_tiles(&cache,home_ticket)?.contains(&TileId(54, 66)),"excluded bank still lends complete real ground");
        drop(work);state.worker_failed(&key,"cancelled by donor demotion".into(),&cache)?;
        assert!(state.status()["errors"].as_array().unwrap().is_empty());
        assert_eq!(cache.counts().cpu_bytes,baseline,"cancelled unpublished loan returned exactly");
        cache.reconcile(demands)?;
        state.reconcile_receivers(&mut cache,None,&[])?;
        assert_eq!(cache.resident(home_ticket.tile).unwrap().ticket,home_ticket);
        assert!(state.status()["tiles"].as_array().unwrap().iter().any(|r|r["ticket"]["generation"]==home_ticket.generation));
        let base = cache.counts().cpu_bytes;
        let home = cache
            .resident(TileId(53, 66))
            .unwrap()
            .payload
            .as_ref()
            .unwrap();
        let world = Arc::downgrade(&home.world);
        assert!(
            home.physics.as_ref().unwrap().is_none(),
            "ordinary53_66 home has no physical IR"
        );
        let physical = cache
            .resident(TileId(53, 65))
            .unwrap()
            .payload
            .as_ref()
            .unwrap()
            .physics
            .as_ref()
            .unwrap()
            .as_ref()
            .unwrap();
        let proof = Arc::downgrade(physical);
        let physical_count = Arc::strong_count(physical);
        let expected_loan = cache
            .residents()
            .map(|r| r.payload.as_ref().unwrap())
            .map(|p| p.ground_world_pin_bytes() + p.ground_chunks_pin_bytes())
            .sum::<usize>()
            + sop_world::facade_shade::Limits::default().bytes;
        // A genuine current worker error keeps its neighbor provenance. A later
        // invalidation releases precisely that old error and permits another job.
        let stale = sop_world::streaming::Ticket { generation: home_ticket.generation + 1, ..home_ticket };
        assert!(state.next_work_for(&cache, 0, Some(stale))?.is_none());
        assert!(state.next_work_for(&cache, 1, Some(home_ticket))?.is_none());
        assert_eq!(cache.counts().cpu_bytes, base);
        let work = state
            .next_work_for(&cache, 0, Some(home_ticket))?
            .context("complete real53_66 cohort")?;
        assert_eq!(
            cache.counts().cpu_bytes - base,
            expected_loan,
            "only World/chunk pins plus scratch, no duplicate IR loan"
        );
        assert_eq!(
            proof.upgrade().map(|p| Arc::strong_count(&p) - 1),
            Some(physical_count),
            "Worldproof neverclonesphysicalIR"
        );
        let key = work.key();
        drop(work);
        state.worker_failed(&key, "current worker failure".into(), &cache)?;
        assert_eq!(state.status()["errors"].as_array().unwrap().len(), 1);
        let neighbor = cache.resident(TileId(53, 65)).unwrap();
        let stamp = native_static_tram_jobs::OwnerStamp::new(
            neighbor.ticket,
            neighbor.payload.as_ref().unwrap(),
        );
        state.before_replace(&stamp, &mut cache, None)?;
        assert!(state.status()["errors"].as_array().unwrap().is_empty());
        assert_eq!(cache.counts().cpu_bytes, base);
        // Cancelled join failures and ordinary cancelled completions both retry;
        // neither leaves attempted=true with no published signature forever.
        let work = state
            .next_work_for(&cache, 0, Some(home_ticket))?
            .context("retry after invalidation")?;
        let key = work.key();
        state.cancel_all();
        drop(work);
        state.worker_failed(&key, "cancelled join failure".into(), &cache)?;
        assert!(state.status()["errors"].as_array().unwrap().is_empty());
        let work = state
            .next_work_for(&cache, 0, Some(home_ticket))?
            .context("retry cancelled join")?;
        state.cancel_all();
        let done = work.run();
        assert!(!state.complete(done, &mut cache, 0)?);
        let work = state
            .next_work_for(&cache, 0, Some(home_ticket))?
            .context("retry cancelled completion")?;
        let key = work.key();
        drop(work);
        cache.reconcile(demands.into_iter().filter(|d| d.tile != TileId(53, 65)))?;
        state.reconcile(&mut cache, None)?;
        state.worker_failed(&key, "stale neighbor join failure".into(), &cache)?;
        assert!(state.status()["errors"].as_array().unwrap().is_empty());
        assert!(state.next_work_for(&cache, 0, Some(home_ticket))?.is_none());
        cache.reconcile(demands)?;
        let t = cache.requests()[0];
        assert_eq!(t.tile, TileId(53, 65));
        let p = build(t.tile)?;
        let bytes = p.cpu_budget_bytes;
        assert!(cache.finish(t, Ok((p, bytes))));
        state.reconcile(&mut cache, None)?;
        let work = state
            .next_work_for(&cache, 0, Some(home_ticket))?
            .context("retry stale neighbor after actual restoration")?;
        // A real completed result refused by the unchanged combined CPU cap also
        // retains its signature, so neighbor invalidation clears only that error.
        let done = work.run();
        assert!(!state.complete(
            done,
            &mut cache,
            native_static_tram_jobs::MAX_OUTPUT_CPU_BYTES
        )?);
        assert_eq!(state.status()["errors"].as_array().unwrap().len(), 1);
        assert!(
            state.status()["errors"][0]["error"]
                .as_str()
                .unwrap()
                .contains("per-tile auxiliary CPU cap"),
            "cap refusal must not mask another projection failure"
        );
        cache.reconcile(demands.into_iter().filter(|d| d.tile != TileId(53, 65)))?;
        state.reconcile(&mut cache, None)?;
        assert!(state.status()["errors"].as_array().unwrap().is_empty());
        cache.reconcile([])?;
        state.reconcile(&mut cache, None)?;
        assert_eq!(cache.counts().cpu_bytes, 0);
        assert!(world.upgrade().is_none() && proof.upgrade().is_none());
        eprintln!(
            "TRAM_OWNERSHIP quality={quality} passed; actual mixed cohort, World-only proof loan"
        );
    }
    Ok(())
}
