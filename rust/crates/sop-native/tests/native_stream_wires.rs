#[allow(dead_code)]
#[path = "../src/native_stream_wires.rs"]
mod native_stream_wires;
use native_stream_wires::*;
use sop_world::{
    AssetSource, MapIndex,
    streaming::{Budget, Cache, Demand, TileId},
    tile_job::{PreparedTile, TileBytes},
    tile_sources::TileSources,
};
use std::{path::PathBuf, sync::Arc};
struct Local(PathBuf);
impl AssetSource for Local {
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
fn immediate<F: std::future::Future>(f: F) -> F::Output {
    let mut f = std::pin::pin!(f);
    match f
        .as_mut()
        .poll(&mut std::task::Context::from_waker(std::task::Waker::noop()))
    {
        std::task::Poll::Ready(v) => v,
        _ => panic!("fixture unexpectedly pending"),
    }
}
fn inputs() -> (Local, Arc<MapIndex>, Arc<TileSources>) {
    let a = Local(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../public/data/ujezd_now"));
    let i = Arc::new(MapIndex::decode(&std::fs::read(a.0.join("index.json")).unwrap()).unwrap());
    let s = Arc::new(immediate(TileSources::fetch(&a)).unwrap());
    (a, i, s)
}
fn demand(id: TileId) -> Demand {
    Demand { cpu_required: false, gpu_requested: true,
        tile: id,
        priority: 0,
        required: id == TileId(2, 2),
    }
}
fn populate(
    cache: &mut Cache<PreparedTile>,
    a: &Local,
    index: &Arc<MapIndex>,
    sources: &Arc<TileSources>,
    ids: &[TileId],
) {
    cache.reconcile(ids.iter().copied().map(demand)).unwrap();
    for t in cache.requests() {
        let p = immediate(TileBytes::fetch(a, index, t.tile))
            .unwrap()
            .build_with_sources(index.clone(), Some(sources.clone()))
            .unwrap();
        let bytes = p.cpu_budget_bytes;
        assert!(cache.finish(t, Ok((p, bytes))));
    }
}
fn cache() -> Cache<PreparedTile> {
    Cache::new(Budget {
        tiles: 49,
        cpu_bytes: 768 * 1024 * 1024,
        ..Default::default()
    })
    .unwrap()
}
#[test]
#[cfg(feature="rapier-physics")]
fn actual_required_52_57_post_recipe_fits_its_paid_phase_and_keeps_all_source_words() {
    let a=Local(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../public/data/praha_now"));
    let index=Arc::new(MapIndex::decode(&immediate(a.read("index.json")).unwrap()).unwrap());
    let sources=Arc::new(immediate(TileSources::fetch(&a)).unwrap());
    let catalogue=Arc::new(sop_world::native_bins::Catalogue::decode(index.clone(),&immediate(a.read("street-furniture.json")).unwrap(),&immediate(a.read("lamps.bin.gz")).unwrap()).unwrap());
    let home=TileId(52,57);let neighbor=TileId(52,58);
    let mut cache=Cache::new(Budget{tiles:49,jobs:2,cpu_bytes:2*1024*1024*1024,gpu_bytes:1280*1024*1024}).unwrap();
    cache.reconcile([home,neighbor].map(demand)).unwrap();
    for ticket in cache.requests(){
        let mut bytes=immediate(TileBytes::fetch(&a,&index,ticket.tile)).unwrap().with_source_ground()
            .with_ground_work(sop_world::ground_work::Profile::NativeFullCityCache49).with_roof_clutter(false)
            .with_ground_spacing(sop_world::ground_quality::Spacing{fine:4.,flat:8.}).unwrap()
            .with_standing_request(sop_world::standing_trees::Request::Requested).with_static_tram_request(sop_world::static_tram::Request::Requested)
            .with_land_use_request(sop_world::land_use::Request::Requested).with_mapped_fences_request(sop_world::mapped_fences::Request::Requested)
            .with_ground_relief_request(sop_world::ground_relief::Request::Requested);
        immediate(bytes.fetch_shell(&a,&index,sop_world::building_shell::Request::Requested));immediate(bytes.fetch_ground_relief(&a,&index));
        immediate(bytes.fetch_traffic_signs(&a,&index,&sources,Default::default(),&||false)).unwrap();
        let tile=bytes.build_r1(index.clone(),Some(sources.clone()),Some(catalogue.clone()),||false).unwrap();
        let n=tile.cpu_budget_bytes;assert!(cache.finish(ticket,Ok((tile,n))));
    }
    let ticket=cache.resident(home).unwrap().ticket;let next=cache.resident(neighbor).unwrap().ticket;
    let world=Arc::downgrade(&cache.resident(home).unwrap().payload.as_ref().unwrap().world);
    let mut state=State::new().unwrap();state.reconcile(&cache).unwrap();
    let mut plan=state.plan_for_posts(&cache,&[Some(ticket)]).unwrap().unwrap();assert_eq!(plan.ticket(),ticket);
    assert!(state.plan_for_posts(&cache,&[Some(sop_world::streaming::Ticket{generation:ticket.generation+100,..ticket})]).unwrap().is_none());
    let donors=state.pole_neighbor_demands(&cache,&[Some(ticket)]).unwrap();
    assert!(donors.iter().any(|d|d.tile==neighbor));assert!(donors.iter().all(|d|d.cpu_required&&!d.gpu_requested&&!d.required));
    let original=plan.temporary_bytes();assert!(original>=256*1024*1024);
    let full_loan=cache.reserve_temporary_cpu(original).unwrap();
    let home_view=sop_world::native_wires::Coverage::from_prepared(ticket,cache.resident(home).unwrap().payload.as_ref().unwrap()).unwrap();
    let neighbor_view=sop_world::native_wires::Coverage::from_prepared(next,cache.resident(neighbor).unwrap().payload.as_ref().unwrap()).unwrap();
    let raw=immediate(TileBytes::fetch(&a,&index,home)).unwrap();
    let reference=raw.prepare_wires_for_existing_world(index.clone(),Some(sources.clone()),&home_view,&[neighbor_view],||false).unwrap();
    let reference_charge=cache.reserve_temporary_cpu(reference.retained_bytes()).unwrap();drop(raw);drop(full_loan);
    let scene_owner=cache.reserve_temporary_cpu(221_249_536+17_998_788).unwrap();
    let available=242_553_424usize;let pressure=cache.reserve_temporary_cpu(cache.cpu_headroom()-available).unwrap();
    assert!(cache.reserve_temporary_cpu(original).is_none());
    assert!(!plan.fit_required_post(&cache,&[],available).unwrap());
    assert!(!plan.fit_required_post(&cache,&[Some(sop_world::streaming::Ticket{generation:ticket.generation+1,..ticket})],available).unwrap());
    assert!(!plan.fit_required_post(&cache,&[Some(ticket)],0).unwrap());assert_eq!(plan.temporary_bytes(),original);
    assert!(plan.fit_required_post(&cache,&[Some(ticket)],available).unwrap());let paid=plan.temporary_bytes();
    assert!(paid<original&&paid<=available&&paid>=128*1024*1024);
    let mut short=state.plan(&cache).unwrap().unwrap();assert!(!short.fit_required_post(&cache,&[Some(ticket)],paid-1).unwrap());
    let permit=cache.reserve_temporary_cpu(paid).unwrap();let before=cache.counts().cpu_bytes;
    let work=state.start(&cache,plan,permit).unwrap();let raw=immediate(TileBytes::fetch(&a,&index,home)).unwrap();
    assert!(matches!(raw.prepare_wires_for_existing_world_with_limit(index.clone(),Some(sources.clone()),&home_view,&[],||false,home_view.temporary_bytes()-1),Err(sop_world::native_wires::Error::Limit)));
    let mut candidate=state.complete(&cache,work.prepare(raw));let actual=candidate.receipt().expect("full actual required pole recipe");
    assert_eq!(actual.source_digest,reference.source_digest);assert_eq!(actual.json_sha256,reference.json_sha256);assert_eq!(actual.work,reference.work);
    assert_eq!(actual.neighbors(),reference.neighbors());assert_eq!(actual.geometry.counts,reference.geometry.counts);
    assert!(!actual.geometry.standing.is_empty());
    assert!(actual.geometry.wires.iter().flatten().map(|v|v.to_bits()).eq(reference.geometry.wires.iter().flatten().map(|v|v.to_bits())));
    assert!(actual.geometry.poles.iter().flatten().map(|v|v.to_bits()).eq(reference.geometry.poles.iter().flatten().map(|v|v.to_bits())));
    assert_eq!(actual.geometry.bounds.map(|b|b.map(|r|r.map(f32::to_bits))),reference.geometry.bounds.map(|b|b.map(|r|r.map(f32::to_bits))));
    assert_eq!(actual.retained_bytes(),reference.retained_bytes());
    assert_eq!(actual.geometry.standing,reference.geometry.standing);
    for (a,b)in actual.geometry.standing.iter().zip(&reference.geometry.standing){assert_eq!([a.x,a.y,a.z].map(f64::to_bits),[b.x,b.y,b.z].map(f64::to_bits));}
    assert_eq!(cache.counts().cpu_bytes,before);assert_eq!(scene_owner.bytes(),239_248_324);
    let retained=candidate.bytes();candidate.release_reservation();assert!(cache.add_fine_cpu_bytes(ticket,retained));state.publish(&cache,candidate).unwrap();
    let receipt=state.receipt(&cache,ticket).unwrap();assert!(receipt.owns_world(&world.upgrade().unwrap()));
    assert_eq!(cache.resident(home).unwrap().ticket,ticket);assert_eq!(cache.resident(neighbor).unwrap().ticket,next);
    eprintln!("ACTUAL_POST_WIRE full={original} paid={paid} available={available} work={} retained={} Source_words_exact=true",receipt.work,retained);
    drop(pressure);drop(scene_owner);drop(reference);drop(reference_charge);
}
#[test]
fn actual_completed_parking_home_allows_required_pole_neighbor_retry() {
    let a=Local(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../public/data/praha_now"));
    let index=Arc::new(MapIndex::decode(&immediate(a.read("index.json")).unwrap()).unwrap());
    let sources=Arc::new(immediate(TileSources::fetch(&a)).unwrap());
    let mut cache=cache();let mut state=State::new().unwrap();
    let pole=TileId(54,61);let neighbor=TileId(54,62);let parking=TileId(55,60);
    populate(&mut cache,&a,&index,&sources,&[pole,parking]);state.reconcile(&cache).unwrap();
    let parked=cache.resident(parking).unwrap().ticket;
    let parked_receipt=state.receipt(&cache,parked).expect("actual completed55_60 parking prerequisite").clone();
    assert!(state.neighbor_demands(&cache).iter().any(|d|d.tile==neighbor));
    assert!(state.plan_for_parking(&cache,parked).unwrap().is_none(),"missing actual neighbor is still a hold");
    populate(&mut cache,&a,&index,&sources,&[pole,neighbor,parking]);state.reconcile(&cache).unwrap();
    let old_home=cache.resident(pole).unwrap().ticket;
    let before=cache.counts().cpu_bytes;
    let plan=state.plan_for_parking(&cache,parked).unwrap().expect("completed parking prerequisite releases worker priority");
    assert_eq!(plan.ticket(),old_home);
    assert!(state.plan_for_parking(&cache,sop_world::streaming::Ticket{generation:parked.generation+1,..parked}).unwrap().is_none(),"a stale parking identity cannot authorize fallback");
    let permit=cache.reserve_temporary_cpu(plan.temporary_bytes()).unwrap();let paid=permit.bytes();
    let work=state.start(&cache,plan,permit).unwrap();
    assert!(state.plan_for_parking(&cache,parked).unwrap().is_none(),"real current worker retains its sole slot");
    let bytes=immediate(TileBytes::fetch(&a,&index,pole)).unwrap();
    let mut candidate=state.complete(&cache,work.prepare(bytes));
    let receipt=candidate.receipt().expect("actual54_61 wire retry completed with54_62");
    assert!(receipt.neighbors().iter().any(|p|p.ticket.tile==neighbor));
    assert!(!receipt.geometry.standing.is_empty());
    assert!(cache.counts().cpu_bytes>=before+paid);
    candidate.release_reservation();assert_eq!(cache.counts().cpu_bytes,before,"joined worker credit refunds without touching current owners");
    assert!(cache.add_fine_cpu_bytes(old_home,candidate.bytes()));state.publish(&cache,candidate).unwrap();
    assert!(state.receipt(&cache,old_home).unwrap().owns_world(&cache.resident(pole).unwrap().payload.as_ref().unwrap().world));
    assert!(Arc::ptr_eq(&parked_receipt,state.receipt(&cache,parked).unwrap()),"parking's genuine receipt/home is retained through the independent retry");
    assert_eq!(cache.resident(parking).unwrap().ticket,parked);
}
#[test]
fn real_optional_neighbor_fine_job_publishes_same_home_and_gpu_reset_keeps_cpu() {
    let (a, index, sources) = inputs();
    let mut cache = cache();
    let mut state = State::new().unwrap();
    populate(&mut cache, &a, &index, &sources, &[TileId(2, 2)]);
    state.reconcile(&cache).unwrap();
    let needs = state.neighbor_demands(&cache);
    assert_eq!(needs.len(), 1);
    assert_eq!(needs[0].tile, TileId(1, 2));
    assert!(!needs[0].required);
    let home=cache.resident(TileId(2,2)).unwrap().ticket;
    let parking=state.parking_demands(&cache,home).unwrap();
    assert_eq!(parking.iter().map(|d|d.tile).collect::<Vec<_>>(),[TileId(2,2),TileId(1,2)]);
    assert!(parking.iter().all(|d|d.cpu_required&&!d.gpu_requested));
    assert!(parking.iter().find(|d|d.tile==home.tile).unwrap().required,"real home retains its initial-image prerequisite");
    assert!(parking.iter().filter(|d|d.tile!=home.tile).all(|d|!d.required),"actual neighboring height donors do not become images");
    assert!(state.parking_demands(&cache,sop_world::streaming::Ticket{generation:home.generation+1,..home}).unwrap().is_empty(),"a stale home cannot acquire donor priority");
    assert!(state.plan(&cache).unwrap().is_none());
    populate(
        &mut cache,
        &a,
        &index,
        &sources,
        &[TileId(2, 2), TileId(1, 2)],
    );
    state.reconcile(&cache).unwrap();
    let plan = state.plan_for_parking(&cache,home).unwrap().unwrap();
    let ticket = plan.ticket();
    assert_eq!(ticket.tile, TileId(2, 2));
    assert!(plan.temporary_bytes() >= 256 * 1024 * 1024);
    #[cfg(feature="rapier-physics")]{
        let mut guarded=state.plan_for_parking(&cache,home).unwrap().unwrap();
        assert!(!guarded.fit_required_post(&cache,&[Some(ticket)],plan.temporary_bytes()).unwrap(),"ordinary non-Source World keeps its original recipe");
    }
    let permit = cache.reserve_temporary_cpu(plan.temporary_bytes()).unwrap();
    let work = state.start(&cache, plan, permit).unwrap();
    assert_eq!(state.pending_jobs(), 1);
    let bytes = immediate(TileBytes::fetch(&a, &work.index(), work.ticket().tile)).unwrap();
    let done = work.prepare(bytes);
    assert_eq!(state.pending_jobs(), 1);
    let mut candidate = state.complete(&cache, done);
    assert_eq!(state.pending_jobs(), 0);
    assert!(
        candidate.receipt().unwrap().owns_world(
            &cache
                .resident(ticket.tile)
                .unwrap()
                .payload
                .as_ref()
                .unwrap()
                .world
        )
    );
    assert!(cache.counts().cpu_bytes >= 256 * 1024 * 1024);
    candidate.release_reservation();
    let added = candidate.bytes();
    assert!(cache.add_fine_cpu_bytes(ticket, added));
    state.publish(&cache, candidate).unwrap();
    let receipt = Arc::clone(state.receipt(&cache, ticket).unwrap());
    assert_eq!(receipt.geometry.wires.len(), 900);
    assert!(state.mark_uploaded(&cache, ticket));
    assert!(!state.uploads(&cache).any(|(t, _)| t == ticket));
    state.gpu_reset();
    assert!(state.uploads(&cache).any(|(t, _)| t == ticket));
    assert!(Arc::ptr_eq(
        &receipt,
        state.receipt(&cache, ticket).unwrap()
    ));
    let status = state.status();
    assert_eq!(status["profile"], "NativeKnown");
    assert_eq!(status["retained_fine_cpu_bytes"], added);
    assert!(
        status["rows"]
            .as_array()
            .unwrap()
            .iter()
            .any(|r| r["ticket"]["tile"] == serde_json::json!([2, 2])
                && r["geometry"]["wire_vertices"] == 900)
    );
}
#[test]
fn cancelled_job_stays_counted_until_ack_and_old_failure_cannot_ack_new_job() {
    let (a, index, sources) = inputs();
    let mut cache = cache();
    let mut state = State::new().unwrap();
    populate(
        &mut cache,
        &a,
        &index,
        &sources,
        &[TileId(2, 2), TileId(1, 2)],
    );
    state.reconcile(&cache).unwrap();
    let plan = state.plan(&cache).unwrap().unwrap();
    let ticket = plan.ticket();
    let permit = cache.reserve_temporary_cpu(plan.temporary_bytes()).unwrap();
    let work = state.start(&cache, plan, permit).unwrap();
    let old = work.completion_key();
    state.retire(ticket);
    cache.reconcile([demand(TileId(1, 2))]).unwrap();
    state.reconcile(&cache).unwrap();
    assert!(work.cancelled());
    assert_eq!(state.pending_jobs(), 1);
    assert!(state.plan(&cache).unwrap().is_none());
    assert!(cache.counts().cpu_bytes >= 256 * 1024 * 1024);
    let candidate = state.complete(&cache, work.fetch_failed("cancelled fetch"));
    assert_eq!(state.pending_jobs(), 0);
    assert!(candidate.receipt().is_none());
    drop(candidate);
    assert!(cache.counts().cpu_bytes < 256 * 1024 * 1024);
    populate(
        &mut cache,
        &a,
        &index,
        &sources,
        &[TileId(2, 2), TileId(1, 2)],
    );
    state.reconcile(&cache).unwrap();
    let plan = state.plan(&cache).unwrap().unwrap();
    let permit = cache.reserve_temporary_cpu(plan.temporary_bytes()).unwrap();
    let work = state.start(&cache, plan, permit).unwrap();
    let key = work.completion_key();
    drop(work);
    assert!(!state.worker_failed(&cache, old, "late old panic"));
    assert_eq!(state.pending_jobs(), 1);
    assert!(state.worker_failed(&cache, key, "joined actual panic"));
    assert_eq!(state.pending_jobs(), 0);
    assert!(state.plan(&cache).unwrap().is_none());
}
#[test]
fn failed_fetch_is_bounded_permanent_and_shared_job_slots_include_pending_fine() {
    let (a, index, sources) = inputs();
    let mut cache = cache();
    let mut state = State::new().unwrap();
    populate(
        &mut cache,
        &a,
        &index,
        &sources,
        &[TileId(2, 2), TileId(1, 2)],
    );
    state.reconcile(&cache).unwrap();
    let plan = state.plan(&cache).unwrap().unwrap();
    let permit = cache.reserve_temporary_cpu(plan.temporary_bytes()).unwrap();
    let work = state.start(&cache, plan, permit).unwrap();
    cache
        .reconcile(
            [TileId(2, 2), TileId(1, 2), TileId(2, 1), TileId(3, 1)]
                .into_iter()
                .map(demand),
        )
        .unwrap();
    let coarse = cache.requests_with_external_jobs(state.pending_jobs());
    assert_eq!(coarse.len(), 1);
    for t in coarse {
        cache.finish(t, Err(anyhow::anyhow!("fixture coarse job completed")));
    }
    let candidate = state.complete(&cache, work.fetch_failed("x".repeat(4096)));
    assert!(candidate.error().unwrap().message.len() <= 1024);
    drop(candidate);
    assert_eq!(state.pending_jobs(), 0);
    state.reconcile(&cache).unwrap();
    assert!(state.plan(&cache).unwrap().is_none());
    assert!(state.status()["permanent_errors"].as_u64().unwrap() > 0);
    // Transport failures stay parked until a real explicit Retry, then the
    // unchanged actual source can complete against the original home World.
    assert_eq!(state.retry_failures(&cache), 1);
    assert_eq!(state.retry_failures(&cache), 0);
    let plan = state.plan(&cache).unwrap().unwrap();
    let ticket = plan.ticket();
    let permit = cache.reserve_temporary_cpu(plan.temporary_bytes()).unwrap();
    let work = state.start(&cache, plan, permit).unwrap();
    let bytes = immediate(TileBytes::fetch(&a, &work.index(), ticket.tile)).unwrap();
    let mut candidate = state.complete(&cache, work.prepare(bytes));
    assert!(candidate.receipt().is_some());
    candidate.release_reservation();
    assert!(cache.add_fine_cpu_bytes(ticket, candidate.bytes()));
    state.publish(&cache, candidate).unwrap();
    assert!(state.receipt(&cache, ticket).is_some());
}

#[test]
fn publication_revalidates_neighbor_and_only_changed_actual_coverage_retries() {
    let (a, index, sources) = inputs();
    let mut cache = cache();
    let mut state = State::new().unwrap();
    populate(
        &mut cache,
        &a,
        &index,
        &sources,
        &[TileId(2, 2), TileId(1, 2)],
    );
    state.reconcile(&cache).unwrap();
    let plan = state.plan(&cache).unwrap().unwrap();
    let home = plan.ticket();
    let permit = cache.reserve_temporary_cpu(plan.temporary_bytes()).unwrap();
    let work = state.start(&cache, plan, permit).unwrap();
    let bytes = immediate(TileBytes::fetch(&a, &work.index(), work.ticket().tile)).unwrap();
    let mut candidate = state.complete(&cache, work.prepare(bytes));
    assert!(candidate.receipt().is_some());
    // Merely declining the candidate must not trigger identical repeated IO.
    assert!(state.plan(&cache).unwrap().is_none());
    cache.reconcile([demand(TileId(2, 2))]).unwrap();
    state.reconcile(&cache).unwrap();
    candidate.release_reservation();
    assert_eq!(state.publish(&cache, candidate), Err(Error::Stale));
    assert!(state.receipt(&cache, home).is_none());
    populate(
        &mut cache,
        &a,
        &index,
        &sources,
        &[TileId(2, 2), TileId(1, 2)],
    );
    state.reconcile(&cache).unwrap();
    assert!(state.plan(&cache).unwrap().is_some());
}
