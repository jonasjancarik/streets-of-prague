use super::*;
use super::super::DT;
use sop_world::{
    AssetSource, native_bins::Catalogue, streaming::Budget, tile_job::TileBytes,
    tile_sources::TileSources,
};
use std::{
    future::Future,
    path::PathBuf,
    task::{Context as TaskContext, Poll, Waker},
};
struct Files(PathBuf);
impl Files {
    // Keep the index, sign art, furniture and neighbouring tile inputs on
    // the same survey, including when a packaged test survey is selected.
    fn ujezd() -> Self {
        Self(std::env::var_os("SOP_TEST_UJEZD_DATA").map(PathBuf::from).unwrap_or_else(|| {
            PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../public/data/ujezd_now")
        }))
    }
}
#[test]
fn actual_andel_bin_neighbor_support_holds_cooked_home_and_rows() {check_andel_neighbor(false);}
#[test]
fn actual_andel_bin_neighbor_source_completes_same_rows_after_real_cook() {check_andel_neighbor(true);}
#[test]
fn actual_andel_upgrade_rebuilds_the_same_poles_and_rejects_stale_ground() {
    use sop_world::tile_job::{WireInputs, physics_budget::{WorkerBudget, WORKER_BYTES}};
    let public = std::env::var_os("SOP_NATIVE_PUBLIC").map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../public"));
    let files = Files(public.join("data/praha_now"));
    let index = Arc::new(MapIndex::decode(&ready(files.read("index.json")).unwrap()).unwrap());
    let sources = Arc::new(ready(TileSources::fetch(&files)).unwrap());
    let catalogue = Arc::new(Catalogue::decode(index.clone(),
        &ready(files.read("street-furniture.json")).unwrap(), &ready(files.read("lamps.bin.gz")).unwrap()).unwrap());
    let home = TileId(51, 57);
    let neighbor = TileId(51, 58);
    let prepare = |id, ground| {
        let mut bytes = ready(TileBytes::fetch(&files, &index, id)).unwrap();
        ready(bytes.fetch_shell(&files, &index, sop_world::building_shell::Request::Requested));
        bytes.with_worker_budget(WorkerBudget::Generated).with_wire_ground(ground)
            .build_r1(index.clone(), Some(sources.clone()), Some(catalogue.clone()), || false).unwrap()
    };
    let mut cache = Cache::new(Budget { tiles: 2, jobs: 2, cpu_bytes: 3 * WORKER_BYTES, gpu_bytes: 4096 }).unwrap();
    let demand = |tile| Demand { tile, priority: 1, cpu_required: true, required: false, gpu_requested: false };
    cache.reconcile([demand(home), demand(neighbor)]).unwrap();
    for ticket in cache.requests() {
        let p = prepare(ticket.tile, None);
        let bytes = p.cpu_budget_bytes;
        assert!(cache.finish(ticket, Ok((p, bytes))));
    }
    let old = cache.resident(home).unwrap().ticket;
    let mut state = crate::native_stream_wires::State::new().unwrap();
    state.reconcile(&cache).unwrap();
    let plan = state.plan_for_posts(&cache, &[Some(old)]).unwrap().unwrap();
    let permit = cache.reserve_temporary_cpu(plan.temporary_bytes()).unwrap();
    let work = state.start(&cache, plan, permit).unwrap();
    let inputs = ready(WireInputs::fetch(&files, work.home())).unwrap();
    let mut result = state.complete(&cache, work.prepare(inputs));
    result.release_reservation();
    assert!(cache.add_fine_cpu_bytes(old, result.bytes()));
    state.publish(&cache, result).unwrap();

    let free = cache.cpu_headroom();
    assert!(state.upgrade_ground(&cache, old, 0).is_none());
    let room = WORKER_BYTES - WorkerBudget::Generated.bytes();
    let size = cache.resident(neighbor).unwrap().payload.as_ref().unwrap().ground_world_pin_bytes();
    let strong = |cache: &Cache<sop_world::tile_job::PreparedTile>| {
        Arc::strong_count(&cache.resident(neighbor).unwrap().payload.as_ref().unwrap().world)
    };
    let initial = strong(&cache);
    let (ground, witness) = state.upgrade_ground(&cache, old, room)
        .unwrap_or_else(|| panic!("wire ground {size} bytes, spare {room}"));
    let descriptor = free - cache.cpu_headroom();
    assert!(descriptor > 0 && descriptor < size);
    assert_eq!(strong(&cache), initial);
    assert!(state.upgrade_ground(&cache, old, descriptor - 1).is_none());
    let mut tile = prepare(home, Some(ground));
    assert_eq!(cache.cpu_headroom(), free);
    witness.check(&cache, &mut tile);
    let previous = state.receipt(&cache, old).unwrap();
    let next = tile.wires.as_ref().unwrap();
    assert!(next.owns_world(&tile.world));
    assert_eq!(next.neighbors(), previous.neighbors());
    assert!(!next.geometry.standing.is_empty());
    assert_eq!(next.geometry.standing, previous.geometry.standing);
    assert_eq!(next.geometry.poles, previous.geometry.poles);
    assert_eq!(next.geometry.wires, previous.geometry.wires);
    assert_eq!(next.geometry.garlands, previous.geometry.garlands);
    let without = tile.cpu_budget_bytes - next.retained_bytes();

    assert_eq!(strong(&cache), initial);
    let (late, _) = state.upgrade_ground(&cache, old, descriptor).unwrap();
    // A donor retirement after the join only invalidates the wire packet.
    cache.reconcile([demand(home)]).unwrap();
    witness.check(&cache, &mut tile);
    assert_eq!(tile.cpu_budget_bytes, without);
    assert_eq!(tile.wires.as_ref().err(), cache.resident(home).unwrap().payload.as_ref().unwrap().wires.as_ref().err());
    assert!(tile.physics.as_ref().unwrap().is_some());
    assert!(state.upgrade_ground(&cache, old, room).is_none());
    // If retirement precedes the wire phase, no stale pin can escape.
    let expired = prepare(home, Some(late));
    assert!(matches!(expired.wires, Err(sop_world::native_wires::Error::UnreadyCoverage(_))));
    assert!(expired.physics.as_ref().unwrap().is_some());
}

fn check_andel_neighbor(finish:bool) {
    let public=std::env::var_os("SOP_NATIVE_PUBLIC").map(PathBuf::from).unwrap_or_else(||PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../public"));
    let files=Files(public.join("data/praha_now"));
    let index=Arc::new(MapIndex::decode(&ready(files.read("index.json")).unwrap()).unwrap());
    let catalogue=Arc::new(Catalogue::decode(index.clone(),&ready(files.read("street-furniture.json")).unwrap(),&ready(files.read("lamps.bin.gz")).unwrap()).unwrap());
    let sources=Arc::new(ready(TileSources::fetch(&files)).unwrap());
    let home=TileId(51,57);
    let prepare=|tile| {let mut bytes=ready(TileBytes::fetch(&files,&index,tile)).unwrap();ready(bytes.fetch_shell(&files,&index,sop_world::building_shell::Request::Requested));bytes.build_r1(index.clone(),Some(sources.clone()),Some(catalogue.clone()),||false).unwrap_or_else(|e|panic!("actual support {tile:?}: {e:#}"))};
    let tile=prepare(home);let world=tile.world.clone();
    let expected=tile.bins.as_ref().unwrap().as_ref().unwrap().instances().iter().map(|b|b.row).collect::<Vec<_>>();
    let mut cache=Cache::new(Budget{tiles:49,jobs:2,cpu_bytes:800*1024*1024,gpu_bytes:512*1024*1024}).unwrap();
    cache.reconcile([Demand{ cpu_required: false, gpu_requested: true,tile:home,priority:0,required:true}]).unwrap();let home_ticket=cache.requests()[0];let bytes=tile.cpu_budget_bytes;assert!(cache.finish(home_ticket,Ok((tile,bytes))));
    let scope=MapScope::prepare_for_mode(index.clone(),Arc::new(Coverage::new(&index)),Some(sources.clone()),catalogue.clone(),&cache,true).unwrap();
    let mut game=sop_core::play::Game::default();game.car=Car::new(-4372.83,1322.02,0.);
    let mut state=State::new_mode(true,true).unwrap();state.configure(1,scope,Arc::new(PreparedBins::prepare().unwrap()),&game.car,LegacyHatchRole::NullControl,&cache).unwrap();
    let anchor=pose(&game,&world);state.refresh_demands(anchor).unwrap();
    let work=state.plan(&cache,0).unwrap().unwrap();assert_eq!(work.key.ticket,home_ticket);
    assert!(state.complete(&cache,work.prepare()).unwrap());
    assert!(!state.ready());assert_eq!(state.bin_support,Some(TileId(50,57)));
    assert!(state.scene.as_ref().unwrap().tickets().any(|t|t==home_ticket));
    let installed=state.scene.as_ref().unwrap().status().chunks;
    for _ in 0..3 {state.refresh_demands(anchor).unwrap();assert!(state.capture_required(TileId(50,57)));state.synchronize(&cache).unwrap();}
    assert_eq!(state.scene.as_ref().unwrap().status().chunks,installed);
    assert!(state.error.is_none());assert_eq!(state.scene.as_ref().unwrap().steps(),0);
    assert_eq!(state.home_rows,expected,"the complete authored row intention stays intact");
    let rows=state.scene.as_ref().unwrap().poses().iter().map(|p|p.row).collect::<Vec<_>>();
    assert!(rows.len()<expected.len(),"unsupported row must not acquire an invisible body");
    let charge=cache.counts().cpu_bytes;
    state.refresh_demands(anchor).unwrap();state.synchronize(&cache).unwrap();
    assert_eq!(state.scene.as_ref().unwrap().poses().iter().map(|p|p.row).collect::<Vec<_>>(),rows);
    assert_eq!(cache.counts().cpu_bytes,charge,"a readiness hold does not recook or allocate another owner");
    assert_eq!(state.scene.as_ref().unwrap().steps(),0);assert_eq!(game.elapsed,0.);
    eprintln!("actual Anděl unchanged intended rows={expected:?}; admitted={rows:?}; retained Home={home_ticket:?}; pending={:?}",state.bin_support);
    if !finish{return;}
    for _ in 0..9 {
        state.refresh_demands(anchor).unwrap();state.synchronize(&cache).unwrap();
        if state.ready(){break;}
        cache.reconcile(state.demands().iter().copied()).unwrap();
        for ticket in cache.requests(){let tile=prepare(ticket.tile);let bytes=tile.cpu_budget_bytes;assert!(cache.finish(ticket,Ok((tile,bytes))));}
        let work=state.plan(&cache,0).unwrap().expect("actual pending support must have cook work");
        assert_ne!(work.key.ticket,home_ticket,"ready Home is never discarded or recooked");
        state.complete(&cache,work.prepare()).unwrap();
    }
    assert!(state.ready(),"{}",state.status());assert_eq!(state.bin_support,None);
    let rows=state.scene.as_ref().unwrap().poses().iter().map(|p|p.row).collect::<Vec<_>>();assert_eq!(rows,expected);
    assert_eq!(state.scene.as_ref().unwrap().status().props,expected.len());
    assert_eq!(state.scene.as_ref().unwrap().steps(),0);assert_eq!(game.elapsed,0.);
    eprintln!("actual Anděl final rows={rows:?}; same Home={home_ticket:?}; installed={:?}",state.scene.as_ref().unwrap().tickets().collect::<Vec<_>>());

    // A real two-page demand stays admissible after a distant owner
    // retires. A previously held or newly missing source may not pass.
    let point = [anchor[3][0], -anchor[3][2]];
    assert!(state.refresh_source_retirement_support(1, point, &cache).unwrap());
    state.hold_support();
    assert!(!state.refresh_source_retirement_support(1, point, &cache).unwrap());
    state.synchronize_anchor(anchor, &cache).unwrap();
    assert!(state.ready());
    let away = index.tile_interior(TileId(52, 57)).unwrap();
    assert!(!state.refresh_source_retirement_support(1, away, &cache).unwrap());
    assert!(state.capture_required(TileId(52, 57)));
    state.synchronize_anchor(anchor, &cache).unwrap();
    assert!(state.ready());

    // The full-city handoff keeps every authored instance visible in
    // the catalogue. Only reachable rows keep a standing Rapier body.
    let input = crate::native_physics::actors::Inputs::default();
    let receipt = |ticket: Ticket| cache.resident(ticket.tile)
        .filter(|r| r.ticket == ticket)?.payload.as_ref()?.bins.as_ref().ok()?.as_ref();
    state.streamed_bins = true;
    let scene = state.scene.as_deref_mut().unwrap();
    let first = scene.poses()[0];
    scene.set_r2_walker_support(None).unwrap();
    scene.prepare_r2_support_original(None, None).unwrap();
    scene.reconcile_bins(1, home, &input, receipt).unwrap();
    assert!(scene.poses().is_empty());
    state.synchronize(&cache).unwrap();
    assert!(state.ready());
    let scene = state.scene.as_deref_mut().unwrap();
    assert!(scene.poses().is_empty(), "a support retry must not repopulate distant rows");
    let [x, _, z, _] = first.model[3];
    scene.set_r2_walker_support(Some(([x, -z], [0., 0.]))).unwrap();
    scene.prepare_r2_support_original(None, None).unwrap();
    scene.reconcile_bins(1, home, &input, receipt).unwrap();
    let nearby = scene.poses().iter().find(|p| p.row == first.row).unwrap();
    assert_eq!(nearby.model, first.model);
    assert_eq!(scene.steps(), 0, "promotion precedes the contact step");
}
#[test]
fn actual_praha_home_configures_both_scene_modes_with_once_only_owner_invoice(){
    let public=std::env::var_os("SOP_NATIVE_PUBLIC").map(PathBuf::from).unwrap_or_else(||PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../public"));
    let files=Files(public.join("data/praha_now"));
    let index=Arc::new(MapIndex::decode(&ready(files.read("index.json")).unwrap()).unwrap());
    let catalogue=Arc::new(Catalogue::decode(index.clone(),&ready(files.read("street-furniture.json")).unwrap(),&ready(files.read("lamps.bin.gz")).unwrap()).unwrap());
    let sources=Arc::new(ready(TileSources::fetch(&files)).unwrap());let home=TileId(52,61);
    let tile=ready(TileBytes::fetch(&files,&index,home)).unwrap().build_r1(index.clone(),Some(sources.clone()),Some(catalogue.clone()),||false).unwrap();
    let mut cache=Cache::new(Budget{tiles:49,jobs:2,cpu_bytes:768*1024*1024,gpu_bytes:512*1024*1024}).unwrap();
    cache.reconcile([Demand{ cpu_required: false, gpu_requested: true,tile:home,priority:0,required:true}]).unwrap();let ticket=cache.requests()[0];let tile_bytes=tile.cpu_budget_bytes;assert!(cache.finish(ticket,Ok((tile,tile_bytes))));
    let baseline=cache.counts().cpu_bytes;let model=Arc::new(PreparedBins::prepare().unwrap());let car=Car::new(-4193.7087,2253.0277,std::f64::consts::FRAC_PI_2);
    for r2 in [false,true]{
        let scope=MapScope::prepare_for_mode(index.clone(),Arc::new(Coverage::new(&index)),Some(sources.clone()),catalogue.clone(),&cache,r2).unwrap();
        let mut state=State::new_mode(true,r2).unwrap();let before=cache.counts().cpu_bytes;
        state.configure(1,scope.clone(),model.clone(),&car,LegacyHatchRole::NullControl,&cache).unwrap();
        assert!(state.scene.is_some());assert_eq!(state.home,Some(home));assert_eq!(state.epoch,1);assert_eq!(state.source_ground_work_profile(),if r2{sop_world::ground_work::Profile::NativeFullCityCache49}else{sop_world::ground_work::Profile::Shared});
        assert_eq!(cache.counts().cpu_bytes,before,"configure borrows the actual existing mode-sized charge");
        assert_eq!(state.status()["reservation_bytes"],scene_reservation(r2));
        let (_, total)=record_invoice(index.cols as usize,index.rows as usize,r2).unwrap();
        assert_eq!(state.status()["aggregate_owner_record_reservation_bytes"],total);
        assert!(total <= record_budget(r2));
        assert_eq!(state.status()["shape_reservation_limit_bytes"],shape_budget(r2));
        // A genuine cross-tile static Source home is a persistent physics
        // demand, not merely a one-frame cache/view interest.
        let tyn=sources.landmark_entries(TileId(56,64)).unwrap().find(|e|e.name=="tyn").unwrap().home.unwrap();
        let mut game=sop_core::play::Game::default();game.car=car.clone();
        let anchor=pose(&game,&cache.resident(home).unwrap().payload.as_ref().unwrap().world);
        state.plan_landmark_sources(&index,&[tyn]).unwrap();
        for _ in 0..3{state.refresh_demands(anchor).unwrap();assert!(state.capture_required(tyn));assert!(state.demands().iter().any(|d|d.tile==tyn&&d.required));}
        let fantova=sources.landmark_entries(TileId(60,62)).unwrap().find(|e|e.name=="fantova").unwrap().home.unwrap();state.plan_landmark_sources(&index,&[tyn,fantova]).unwrap();for _ in 0..3{state.refresh_demands(anchor).unwrap();assert!(state.capture_required(tyn)&&state.capture_required(fantova));}state.plan_landmark_sources(&index,&[]).unwrap();state.refresh_demands(anchor).unwrap();assert!(!state.capture_required(tyn)&&!state.capture_required(fantova));let all=[tyn,fantova,TileId(54,65),TileId(59,60),TileId(61,59)];
        assert!(all.len() <= sop_world::landmarks::COUPLED_HOMES);
        let overflow = [tyn; sop_world::landmarks::COUPLED_HOMES + 1];
        assert!(state.plan_landmark_sources(&index, &overflow).unwrap_err().to_string()
            .contains("complete authored home source bank"));
        state.plan_landmark_sources(&index,&all).unwrap();for _ in 0..3{state.refresh_demands(anchor).unwrap();assert!(all.into_iter().all(|tile|state.capture_required(tile)));}state.plan_landmark_sources(&index,&[]).unwrap();state.refresh_demands(anchor).unwrap();assert!(all.into_iter().all(|tile|!state.capture_required(tile)));state.plan_landmark_sources(&index,&all).unwrap();state.reset();assert!(state.landmark_required.iter().all(Option::is_none));state.configure(2,scope.clone(),model.clone(),&car,LegacyHatchRole::NullControl,&cache).unwrap();
        eprintln!("actual Praha52_61 configure r2={r2} StateInline={} SceneInline={} sceneOwned={} reservedRecords={} reservation={} tileBytes={tile_bytes}",std::mem::size_of::<State>(),std::mem::size_of::<Scene>(),state.scene.as_ref().unwrap().status().owned_bytes,record_budget(r2),scene_reservation(r2));
        drop(state);drop(scope);assert_eq!(cache.counts().cpu_bytes,baseline,"actual State+MapScope drop returns all mode credit");
    }
}
#[test]
fn actual_coarse_vit_home_bootstraps_required_capture_without_solving() {
    let public=std::env::var_os("SOP_NATIVE_PUBLIC").map(PathBuf::from).unwrap_or_else(||PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../public"));
    let files=Files(public.join("data/praha_now"));
    let index=Arc::new(MapIndex::decode(&ready(files.read("index.json")).unwrap()).unwrap());
    let sources=Arc::new(ready(TileSources::fetch(&files)).unwrap());
    let catalogue=Arc::new(Catalogue::decode(index.clone(),&ready(files.read("street-furniture.json")).unwrap(),&ready(files.read("lamps.bin.gz")).unwrap()).unwrap());
    let home=TileId(50,66);let tile=ready(TileBytes::fetch(&files,&index,home)).unwrap().build_with_sources_and_coverage_and_bins(index.clone(),Some(sources.clone()),&[],Some(catalogue.clone()),||false).unwrap();
    assert!(matches!(tile.physics,Ok(None)));let bytes=tile.cpu_budget_bytes;
    let mut cache=Cache::new(Budget{cpu_bytes:800*1024*1024,gpu_bytes:512*1024*1024,..Default::default()}).unwrap();
    cache.reconcile([Demand{ cpu_required: false, gpu_requested: true,tile:home,priority:0,required:true}]).unwrap();let ticket=cache.requests()[0];assert!(cache.finish(ticket,Ok((tile,bytes))));assert!(cache.coarse_ready(ticket,0));
    let scope=MapScope::prepare_for_mode(index.clone(),Arc::new(Coverage::new(&index)),Some(sources),catalogue,&cache,true).unwrap();
    let before=cache.counts().cpu_bytes;let mut state=State::new_mode(true,true).unwrap();
    state.hold_lamp_posts(true);state.hold_sign_posts(true);
    state.configure_without_original(1,scope,Arc::new(PreparedBins::prepare().unwrap()),[-4705.72,3449.42],&cache).unwrap();
    assert!(state.scene.is_some());assert_eq!(state.home,Some(home));assert!(state.capture_required(home));assert_eq!(state.epoch(),1);
    assert!(state.lamp_wait&&state.sign_wait,"configuration must preserve requested physical post barriers until publication");
    assert!(!state.sources_ready(&cache));state.synchronize(&cache).unwrap();assert!(!state.ready());assert_eq!(state.realtime_steps(DT,true).unwrap(),0);
    assert!(state.plan(&cache,0).unwrap().is_none(),"coarse World cannot be cooked as invented IR");
    assert_eq!(state.scene.as_ref().unwrap().steps(),0);assert_eq!(cache.counts().cpu_bytes,before,"Scene borrows the same prepaid mode credit");
}
#[test]
fn r2_full_bank_repartition_preserves_the_accepted_r1_budget(){
    assert_eq!((record_budget(false),shape_budget(false)),(2*1024*1024,94*1024*1024));
    assert_eq!((record_budget(true),shape_budget(true)),(22*1024*1024,192*1024*1024));
    assert_eq!(crate::native_physics::R2_SHAPE_BYTES,125*1024*1024,"shared/browser partition is unchanged");
    assert_eq!(record_budget(false)+shape_budget(false),SCENE_RESERVATION);assert_eq!(record_budget(true)+shape_budget(true),super::super::R2_SCENE_RESERVATION);
    assert!(scene_inline_bytes()>=std::mem::size_of::<Scene>());
    for mode in [false,true] {
        let (host, total) = record_invoice(139,105,mode).unwrap();
        eprintln!("Praha host records r2={mode} host={host} aggregate={total} budget={}",record_budget(mode));
        assert!(host <= record_budget(false) && total <= record_budget(mode));
        assert!(record_invoice(usize::MAX, 2, mode).is_none());
        assert!(record_invoice(usize::MAX, 1, mode).is_none());
    }
    assert_eq!(scene_limits(false).chunks,9);
    assert_eq!(scene_limits(true).chunks,49);
    assert_eq!(source_chunk_record_delta(false),0);
    assert_eq!(post_source_record_delta(),2*40*std::mem::size_of::<Option<TileId>>());
    assert_eq!(std::mem::size_of_val(&State::new(false).lamp_required),49*std::mem::size_of::<Option<TileId>>());
    assert_eq!(crate::native_wire_poles::State::default().source_wait().len(),49);
    let delta=source_chunk_record_delta(true);
    assert_eq!(delta,Scene::source_chunk_record_capacity_bytes(49).unwrap()-Scene::source_chunk_record_capacity_bytes(9).unwrap()+40*std::mem::size_of::<Option<Ticket>>());
    assert!(delta>0&&delta<16*1024,"exact typed extra records, inside the native mode credit");
    eprintln!("Native49 exact Source pin/ticket/chunk record delta={delta}B; current+prior Source epochs each retain their own complete Scene credit");
}
#[test]
#[ignore="requires the preserved R171 full last-status receipt and authentic Praha index"]
fn actual_r171_tenth_source_pin_preserves_current_union_and_memory(){
    use crate::native_physics::pins::{Error as PinError,Footprint,Pins};
    let path=std::env::var_os("SOP_R2_SUPPORT_RECEIPT").expect("preserved R171 last.json");
    let raw=std::fs::read(path).unwrap();assert!(raw.len()<=16*1024*1024);
    let record:serde_json::Value=serde_json::from_slice(&raw).unwrap();let s=record.get("last").unwrap_or(&record);
    assert_eq!(s["physics"]["scene"]["steps"],1533);assert_eq!(s["physics"]["epoch"],2);
    assert_eq!(s["physics"]["memory_profile"],"native_full_city_192_19_cache2048");
    let data=std::path::PathBuf::from(std::env::var_os("SOP_FUNI_STANDING_DATA").expect("authentic Praha data root"));
    let map=Arc::new(MapIndex::decode(&std::fs::read(data.join("index.json")).unwrap()).unwrap());
    let key=|id:&serde_json::Value|(id["slot"].as_u64().unwrap(),id["generation"].as_u64().unwrap());
    let picture=[&s["traffic"]["poses"],&s["motion"]["poses"],&s["traffic"]["cycle_poses"],&s["motion"]["cycle_poses"]].into_iter().filter_map(|v|v.as_array()).flatten().map(|p|key(&p["id"])).collect::<std::collections::BTreeSet<_>>();
    let rows=s["physics"]["r2"]["nearby_four_wheel"].as_array().unwrap().iter().chain(s["physics"]["r2"]["ridden_bikes"].as_array().unwrap()).collect::<Vec<_>>();
    assert_eq!(rows.len(),293);let mut ids=std::collections::BTreeSet::new();
    let mut centres=Vec::new();
    for row in rows{
        let id=key(&row["id"]);assert!(ids.insert(id)&&picture.contains(&id),"every actual body has one full-ID Source picture");
        let r=&row["readback"];assert_eq!(r["owner"],2);assert_eq!(r["sequence"],1533);
        let m:[[f64;4];4]=serde_json::from_value(r["model"].clone()).unwrap();assert!(m.iter().flatten().all(|v|v.is_finite()));
        centres.push([m[3][0],-m[3][2]]);
    }
    // Source readiness_radius is at least8m and refuses above16m. Identical
    // complete unions at both endpoints prove this retained-body tile set
    // without guessing an unrecorded chassis variant or proposed birth pose.
    let footprints=|radius:f64|centres.iter().map(move|p|Footprint{bounds:[p[0]-radius,p[1]-radius,p[0]+radius,p[1]+radius]});
    let mut old=Pins::new(map.clone(),9,centres.len()).unwrap();old.prepare(&map,footprints(0.)).unwrap();
    let prior=old.demands().map(|d|d.tile).collect::<Vec<_>>();assert_eq!(prior.len(),9);
    let old_bytes=old.owned_bytes();assert_eq!(old.prepare(&map,footprints(8.)),Err(PinError::Limit));
    assert_eq!(old.demands().map(|d|d.tile).collect::<Vec<_>>(),prior);assert_eq!(old.owned_bytes(),old_bytes);
    let mut next=Pins::new(map.clone(),49,centres.len()).unwrap();next.prepare(&map,footprints(8.)).unwrap();
    let accepted=next.demands().map(|d|d.tile).collect::<Vec<_>>();assert_eq!(accepted.len(),10);assert!(accepted.contains(&TileId(50,60)));
    assert!(prior.iter().all(|t|accepted.contains(t)),"all9 prior real support owners remain required");
    next.prepare(&map,footprints(16.)).unwrap();assert_eq!(next.demands().map(|d|d.tile).collect::<Vec<_>>(),accepted);
    assert_eq!(next.owned_bytes()-old_bytes,80*std::mem::size_of::<TileId>(),"both fully allocated pin buffers prepaid");
    eprintln!("R171 actual293 current-body Source pictures: identical min8/max16 union10; historical9 refuses atomically, Native49 retains all9+50_60. Proposed births/cook/solver are not replayed.");
}
#[test]
fn shell_reuse_is_optional_and_charged_until_last_map_worker(){
    let (state,cache,_,_)=setup();
    let map=state.map_scope.as_ref().unwrap();
    let sources=cache.resident(HOME).unwrap().payload.as_ref().unwrap().source_context.clone();
    let roomy=Cache::new(Budget{cpu_bytes:2*1024*1024*1024,..Budget::default()}).unwrap();
    let prepare=||MapScope::prepare_for_mode(map.index().clone(),map.coverage().clone(),sources.clone(),map._catalogue.clone(),&roomy,true).unwrap();
    let scope=prepare();
    assert!(scope.shell_reuse().is_some());
    let charged=scope.bytes()+scope.scene_reservation_bytes();
    let worker=scope.clone();
    drop(scope);
    assert_eq!(roomy.counts().cpu_bytes,charged);
    drop(worker);
    assert_eq!(roomy.counts().cpu_bytes,0);
    let hold=roomy.reserve_temporary_cpu(roomy.cpu_headroom()-charged).unwrap();
    let plain=prepare();
    assert!(plain.shell_reuse().is_none());
    assert_eq!(roomy.cpu_headroom(),sop_world::building_shell::Reuse::HEAP_BYTES);
    drop((hold,plain));
    assert_eq!(roomy.counts().cpu_bytes,0);
}
#[test]
fn r2_scene_credit_is_real_before_allocation_and_retained_until_acknowledged(){
    let(mut old,cache,game,_)=setup();
    let r1=old.map_scope.as_ref().unwrap().clone();old.reset();old.enable_r2(true).unwrap();
    let model=Arc::new(PreparedBins::prepare().unwrap());let before=cache.counts().cpu_bytes;
    assert!(old.configure(2,r1.clone(),model.clone(),&game.car,LegacyHatchRole::NullControl,&cache).is_err());
    assert!(old.scene.is_none());assert_eq!(cache.counts().cpu_bytes,before,"96MiB cannot be relabelled as the larger R2 mode reservation");
    let scope=MapScope::prepare_for_mode(r1.index().clone(),r1.coverage().clone(),cache.resident(HOME).unwrap().payload.as_ref().unwrap().source_context.clone(),r1._catalogue.clone(),&cache,true).unwrap();
    let bytes=super::super::R2_SCENE_RESERVATION;
    assert_eq!(scope.scene_reservation_bytes(),bytes);assert_eq!(cache.counts().cpu_bytes,before+scope.bytes()+bytes);
    let first=scope.scene_credit(&cache).unwrap().unwrap();let charged=cache.counts().cpu_bytes;
    let overlap=scope.scene_credit(&cache).unwrap().unwrap();assert_eq!(overlap.bytes(),bytes);
    assert_eq!(cache.counts().cpu_bytes,charged+bytes,"escaping old work needs another complete mode reservation");drop(overlap);
    let optional=cache.reserve_temporary_cpu(cache.cpu_headroom()-1024).unwrap();
    assert!(scope.scene_credit(&cache).unwrap().is_none());drop(first);
    let restored=scope.scene_credit(&cache).unwrap().unwrap();assert_eq!(restored.bytes(),bytes);
    drop(restored);drop(optional);assert_eq!(cache.counts().cpu_bytes,charged);
    old.configure(3,scope.clone(),model,&game.car,LegacyHatchRole::NullControl,&cache).unwrap();
    assert!(old.scene.is_some());assert_eq!(old.status()["reservation_bytes"],bytes);
    assert_eq!(old.status()["shape_reservation_limit_bytes"],192*1024*1024);
    assert_eq!(old.status()["memory_profile"],super::super::R2_MEMORY_PROFILE);
    let actual=old.scene.as_ref().unwrap().status();
    assert_eq!(actual.memory_profile,crate::native_physics::SceneMemoryProfile::NativeFullCityCache49);
    assert_eq!(actual.chunk_limit,49);
    assert_eq!((actual.shape_limit_bytes,actual.static_collider_limit),(192*1024*1024,457));
    old.reset();
    drop(scope);assert_eq!(cache.counts().cpu_bytes,before);
}
#[test]
fn r2_completed_step_survives_source_support_and_wall_debt_holds_until_acknowledged() {
    let (mut state, cache, mut game, world) = setup();
    let r1 = state.map_scope.as_ref().unwrap().clone();
    state.reset();
    state.enable_r2(true).unwrap();
    let scope = MapScope::prepare_for_mode(
        r1.index().clone(), r1.coverage().clone(),
        cache.resident(HOME).unwrap().payload.as_ref().unwrap().source_context.clone(),
        r1._catalogue.clone(), &cache, true,
    ).unwrap();
    state.configure(3, scope, Arc::new(PreparedBins::prepare().unwrap()),
        &game.car, LegacyHatchRole::NullControl, &cache).unwrap();
    let anchor = pose(&game, &world);
    state.refresh_demands(anchor).unwrap();
    let work = state.plan(&cache, 0).unwrap().unwrap();
    assert!(state.complete(&cache, work.prepare()).unwrap());
    // The host's admission pass must have precisely the same obligations
    // as another fresh support survey, even on first installation.
    state.synchronize_anchor(anchor, &cache).unwrap();
    assert!(state.ready());
    let snapshot = |s: &State| (
        s.required.iter().map(|d| (d.tile,d.priority,d.required,d.cpu_required,d.gpu_requested)).collect::<Vec<_>>(),
        s.scene.as_deref().unwrap().poses().iter().map(|p|p.row).collect::<Vec<_>>(),
        s.scene.as_deref().unwrap().steps(),
    );
    let first = snapshot(&state);
    state.refresh_demands(anchor).unwrap();
    state.synchronize(&cache).unwrap();
    assert_eq!(snapshot(&state),first);
    state.hold_support();
    assert!(!state.begin_synchronized_r2(3, DT, anchor).unwrap());
    assert!(state.before.is_none());
    state.synchronize_anchor(anchor, &cache).unwrap();
    assert!(state.begin_synchronized_r2(4, DT, anchor).is_err());
    assert!(state.begin_synchronized_r2(3, DT, anchor).unwrap());
    assert_eq!(snapshot(&state),first);
    let inputs = Default::default();
    assert!(state.prepare_r2_pair(3, &game.car, anchor, &inputs, None, None).unwrap());
    state.run_r2(3, &mut game.car, None, &inputs, Default::default()).unwrap();
    assert_eq!(state.scene.as_ref().unwrap().steps(), 1);
    assert!(state.scene.as_ref().unwrap().r2_pending_contacts());
    // A stopped reset can retain Source generation99 while the new Scene is
    // on actual sole solve1. Births must use that solve, without consuming it.
    let scene=state.police_scene().unwrap();
    let physical=crate::native_police::source_birth_clearance::frame(scene,r1.index(),Some((3,99)),(3,99)).unwrap();
    assert_eq!(physical.scope(),(3,1));assert_eq!(physical.marker(),(3,1));
    assert!(crate::native_police::source_birth_clearance::frame(scene,r1.index(),Some((3,98)),(3,99)).is_err());
    let foreign=Arc::new((**r1.index()).clone());
    assert!(crate::native_police::source_birth_clearance::frame(scene,&foreign,Some((3,99)),(3,99)).is_err());
    assert_eq!(scene.steps(),1);assert_eq!(scene.r2_contacts_stamp().unwrap(),(3,1));

    // Both scripted readiness waits and the realtime frame's discarded
    // remaining steps must keep this already-solved Source continuation.
    state.tail_wait("actual_medical_source_prefix");
    state.discard_wall_debt();
    state.discard_planned(3);
    assert!(state.before.is_none(), "support publication remains outside the pre-solve boundary");
    assert!(state.scene.as_ref().unwrap().r2_pending_contacts());
    assert!(state.finish_r2_anchor(3, DT, anchor).is_err(),
        "undrained contact effects cannot be acknowledged");
    assert!(state.scene.as_ref().unwrap().r2_pending_contacts(),
        "a refused receipt must remain resumable independently of the pre-solve anchor");
    for wait in [Wait::Population, Wait::Tail("actual_medical_source_prefix"), Wait::Tail("new diagnostic")] {
        match wait {
            Wait::Population => state.population_wait(),
            Wait::Tail(reason) => state.tail_wait(reason),
            _ => unreachable!(),
        }
        assert!(!state.population_world_support_consumed((3,1)).unwrap(),"unacknowledged contacts still own logical floor support");
        assert!(state.finish_source_tail_wait((3,1)).is_err(),"pending contact authority still owns the wait");
        assert_eq!(state.r2_consumer_wait,Some(wait));
    }
    state.take_r2_prop_impacts(3).unwrap();
    state.take_r2_npc_prop_impacts(3).unwrap();
    assert!(state.finish_r2_anchor(3, DT, anchor).unwrap());
    assert!(!state.finish_r2_anchor(3, DT, anchor).unwrap());
    assert!(state.before.is_none());
    assert!(!state.scene.as_ref().unwrap().r2_pending_contacts());
    assert_eq!(state.scene.as_ref().unwrap().steps(), 1);
    for wait in [Wait::Population, Wait::Tail("actual_medical_source_prefix"), Wait::Tail("new diagnostic")] {
        match wait {
            Wait::Population => state.population_wait(),
            Wait::Tail(reason) => state.tail_wait(reason),
            _ => unreachable!(),
        }
        assert_eq!(state.population_world_support_consumed((3,1)).unwrap(),wait == Wait::Population);
        assert!(!state.population_world_support_consumed((3,0)).unwrap());
        assert!(!state.population_world_support_consumed((4,1)).unwrap());
        assert!(!state.population_world_support_consumed((3,2)).unwrap());
        state.before=Some(anchor);assert!(!state.population_world_support_consumed((3,1)).unwrap());state.before=None;
        state.before=Some(anchor);assert!(state.finish_source_tail_wait((3,1)).is_err(),"presolve/pending Source anchor cannot complete a wait");state.before=None;
        assert!(state.finish_source_tail_wait((3,0)).is_err());
        assert!(state.finish_source_tail_wait((4,1)).is_err());
        assert!(state.finish_source_tail_wait((3,2)).is_err());
        assert_eq!(state.r2_consumer_wait,Some(wait));
        state.finish_source_tail_wait((3,1)).unwrap();
        assert_eq!(state.r2_consumer_wait,None);
    }
    state.r2_consumer_wait(Some("actual_source_tile_parking"));
    state.finish_source_tail_wait((3,1)).unwrap();
    assert_eq!(state.r2_consumer_wait,Some(Wait::Admission("actual_source_tile_parking")),"another current consumer retains its own hold");
    state.r2_consumer_wait(None);
    assert!(state.begin_r2_anchor(3, DT, anchor, &cache).unwrap());
    assert!(state.prepare_r2_pair(3, &game.car, anchor, &inputs, None, None).unwrap(),
        "next real Source preflight must not inherit pending contacts");
    state.discard_wall_debt();
    assert!(state.before.is_none(), "unrun anchors still discard normally");
}
#[test]
fn next_required_phase_excludes_cooked_candidate_but_keeps_unknown_and_sealed_work() {
    let (mut state, mut cache, _game, world) = setup();
    let home = cache.resident(HOME).unwrap();
    let source = home
        .payload
        .as_ref()
        .unwrap()
        .physics
        .as_ref()
        .unwrap()
        .as_ref()
        .unwrap();
    let cooked = Cooked::prepare(source, CookLimits::default(), || false).unwrap();
    let next = Ticket {
        tile: HOME,
        generation: home.ticket.generation + 1,
    };
    // Real cold publication ordering: the initial required cache Source has
    // not installed or expected a Scene ticket. Its checked staging must be
    // usable BEFORE the publisher's final GPU-ready expect(next).
    let old = cache.resident(HOME).unwrap().ticket;
    assert!(cache.coarse_ready(old, 0));
    let key = cache.begin_replacement(old, 0).unwrap();
    assert_eq!(key.next(), next);
    let bytes = cache.resident(HOME).unwrap().cpu_bytes;
    let mut permit = cache.reserve_temporary_cpu(368 * 1024 * 1024).unwrap();
    {
        let mut transaction = cache
            .prepare_reserved_replacement(&key, bytes, 0, &mut permit)
            .unwrap();
        let (view, backing) = transaction.staging();
        let budget = sop_world::tile_job::physics_budget::WorkerBudget::Generated;
        assert_eq!(
            state
                .preparation_after_staged_upgrade(view, next, &cooked, budget, &backing,None,None)
                .unwrap(),
            0
        );
    }
    drop(permit);
    assert!(cache.cancel_replacement(&key));
    state.expect_upgrade(1, next).unwrap();
    let budget = sop_world::tile_job::physics_budget::WorkerBudget::Generated;
    assert_eq!(
        state
            .preparation_after_upgrade(&cache, next, &cooked, budget)
            .unwrap(),
        0
    );
    let north = TileId(2, 2);
    state.add_demand(north).unwrap();
    assert_eq!(
        state
            .preparation_after_upgrade(&cache, next, &cooked, budget)
            .unwrap(),
        budget.bytes()
    );
    cache.reconcile(state.demands().iter().copied()).unwrap();
    let ticket = cache.requests()[0];
    assert_eq!(ticket.tile, north);
    let files = Files::ujezd();
    let tile = ready(TileBytes::fetch(&files, &world.index, north))
        .unwrap()
        .build_r1(world.index.clone(), None, None, || false)
        .unwrap();
    let source = tile.physics.as_ref().unwrap().as_ref().unwrap();
    let expected = state.cook_worker_quote(&tile, source).unwrap().bytes;
    assert!(expected < budget.bytes());
    let bytes = tile.cpu_budget_bytes;
    assert!(cache.finish(ticket, Ok((tile, bytes))));
    assert_eq!(
        state
            .preparation_after_upgrade(&cache, next, &cooked, budget)
            .unwrap(),
        expected
    );
    let old = cache.resident(HOME).unwrap().ticket;
    assert_eq!(cache.resident(HOME).unwrap().readiness, sop_world::streaming::Readiness::Coarse);
    let key = cache.begin_replacement(old, 0).unwrap();
    let bytes = cache.resident(HOME).unwrap().cpu_bytes;
    let mut permit = cache.reserve_temporary_cpu(368 * 1024 * 1024).unwrap();
    let mut transaction = cache
        .prepare_reserved_replacement(&key, bytes, 0, &mut permit)
        .unwrap();
    let (_, backing) = transaction.staging();
    assert!(state.check_staging_owner(1, &backing,None).is_ok());
    assert!(state.check_staging_owner(2, &backing,None).is_err());
    let (foreign, _, _, _) = setup();
    assert!(foreign.check_staging_owner(1, &backing,None).is_err());
    let charge = state._charge.take();
    assert!(state.check_staging_owner(1, &backing,None).is_err());
    state._charge = charge;
}

#[test]
fn actual_home_two_page_cleanup_keeps_canonical_southern_flight_source(){
    let(mut state,cache,game,world)=setup();
    state.refresh_demands(pose(&game,&world)).unwrap();
    let work=state.plan(&cache,0).unwrap().unwrap();
    assert!(state.complete(&cache,work.prepare()).unwrap());
    let files = Files::ujezd();
    let prepare=|tile,wall|{
        let mut bytes=ready(TileBytes::fetch(&files,&world.index,tile)).unwrap();
        ready(bytes.fetch_shell(&files,&world.index,sop_world::building_shell::Request::Requested));
        let tile=bytes.build_r1(world.index.clone(),None,None,||false).unwrap();
        let source=tile.shell.as_ref().unwrap().as_ref().unwrap().close.as_ref().unwrap().clone();
        let key=sop_world::building_close::Key{ticket:Ticket{tile:source.tile,generation:1},wall,generation:1,digest:source.digest};
        let primary=sop_world::building_close::prepare(source,key).unwrap();
        let flights=primary.flights(&tile.world).unwrap();
        (tile,flights)
    };
    // These are the two actual pages at the R20 house-approach hold. The
    // southern complete frontage waits while3330's independent page cleans up.
    let (_south_owner,south)=prepare(TileId(1,0),47);
    let (_cleanup_owner,cleanup)=prepare(TileId(1,1),3330);
    assert!(!south.is_empty()&&south.len()<=16);
    assert!(cleanup.is_empty());
    let before=cache.counts().cpu_bytes;
    state.plan_step_sources(1,south.iter().map(Arc::as_ref)).unwrap();
    assert!(state.capture_required(TileId(1,0)));
    assert!(state.prepare_steps(1,&cleanup,&cache,None).unwrap());
    state.refresh_demands(pose(&game,&world)).unwrap();
    assert!(state.capture_required(TileId(1,0)),"unrelated successful/empty page cannot revoke the canonical Source intention");
    assert!(state.step_required.contains(&Some(TileId(1,0))));
    state.plan_step_sources(1,std::iter::empty()).unwrap();
    state.refresh_demands(pose(&game,&world)).unwrap();
    assert!(!state.capture_required(TileId(1,0)),"a genuinely changed canonical selection releases the old preparation demand");
    // A replacement may still include a flight from another published page
    // even after that page has left the camera selection.
    assert!(!state.prepare_steps(1,&south,&cache,None).unwrap());
    state.refresh_demands(pose(&game,&world)).unwrap();
    assert!(state.capture_required(TileId(1,0)), "pending page must reach the stream planner");
    state.plan_step_sources(1,std::iter::empty()).unwrap();
    state.refresh_demands(pose(&game,&world)).unwrap();
    assert!(!state.capture_required(TileId(1,0)));
    assert_eq!(cache.counts().cpu_bytes,before,"planning copies no geometry and borrows no worker credit");
    assert_eq!(game.elapsed,0.);
    assert_eq!(state.scene.as_ref().unwrap().steps(),0);
}

#[test]
fn sealed_cook_keeps_separate_construction_credit_until_publication() {
    let (mut state, cache, game, world) = setup();
    state.refresh_demands(pose(&game, &world)).unwrap();
    let visual = cache.reserve_temporary_cpu(16*1024*1024).unwrap();
    let before = cache.counts().cpu_bytes;
    assert!(state.plan(&cache, 2).unwrap().is_none());
    let tile = cache.resident(HOME).unwrap().payload.as_ref().unwrap();
    let source = tile.physics.as_ref().unwrap().as_ref().unwrap();
    let exact = state.cook_worker_quote(tile, source).unwrap().bytes;
    assert!(state.plan_cook_with_cap(&cache, exact - 1, &mut None, None).unwrap().is_none());
    assert_eq!(cache.counts().cpu_bytes, before);
    assert!(state.pending.is_none());
    let work = state.plan_cook_with_cap(&cache, exact, &mut None, None).unwrap().unwrap();
    assert!(state.plan(&cache, 1).unwrap().is_none());
    let pending = state.pending.as_ref().unwrap();
    let expected =
        pending.source_bytes + pending.conversion_bytes + CookLimits::default().reservation_bytes;
    assert!(expected <= sop_world::tile_job::physics_budget::WORKER_BYTES);
    assert_eq!(
        cache.counts().cpu_bytes - before,
        expected,
        "sealed source must retain its genuine construction staging as well as inputs"
    );
    let done = work.prepare();
    assert_eq!(
        cache.counts().cpu_bytes - before,
        expected,
        "completion owns the charge before atomic admission"
    );
    assert!(state.complete(&cache, done).unwrap());
    assert_eq!(cache.counts().cpu_bytes, before);
    drop(visual);
    assert_eq!(cache.counts().cpu_bytes, before-16*1024*1024);
    assert_eq!(game.elapsed, 0.);
}
#[test]
fn required_scene_credit_precedes_stop_bank_and_full_optional_residency(){
    let(mut state,cache,game,_)=setup();
    let scope=state.map_scope.as_ref().unwrap().clone();state.reset();
    let _stop_bank=cache.reserve_temporary_cpu(sop_world::models::stop_bank::PREPARE_CREDIT).unwrap();
    let _optional=cache.reserve_temporary_cpu(cache.cpu_headroom()-1024).unwrap();
    let before=cache.counts().cpu_bytes;
    assert!(cache.reserve_temporary_cpu(SCENE_RESERVATION).is_none(),"old late-reservation recipe must really fail under this pressure");
    state.configure(2,scope.clone(),Arc::new(PreparedBins::prepare().unwrap()),&game.car,LegacyHatchRole::NullControl,&cache).unwrap();
    assert!(state.scene.is_some(),"required early credit remains available for the real cold Scene");
    assert_eq!(cache.counts().cpu_bytes,before,"Scene borrows exactly the existing96MiB, not another charge");
    assert_eq!(game.elapsed,0.);
    assert_eq!(scope.status()["required_scene_reservation_bytes"],SCENE_RESERVATION);
}
#[test]
fn full_cache_waits_for_cancelled_scene_credit_without_double_lending(){
    let(mut state,mut cache,game,world)=setup();
    let scope=state.map_scope.as_ref().unwrap().clone();state.refresh_demands(pose(&game,&world)).unwrap();
    let work=state.plan(&cache,0).unwrap().unwrap();state.reset();
    let mut cook_credit=cache.reserve_temporary_cpu(sop_world::tile_job::physics_budget::WORKER_BYTES);
    assert!(cook_credit.is_some());
    let _optional=cache.reserve_temporary_cpu(cache.cpu_headroom()-1024).unwrap();
    let before=cache.counts().cpu_bytes;
    let model=Arc::new(PreparedBins::prepare().unwrap());
    state.configure(2,scope.clone(),model.clone(),&game.car,LegacyHatchRole::NullControl,&cache).unwrap();
    assert!(state.scene.is_none(),"escaping old cook still owns the original96MiB; new Scene must wait");
    // Exactly the live synchronize_r1 continuation after configure: no error,
    // no stale owner readiness, no fixed-step credit while acknowledgement waits.
    state.refresh_demands(pose(&game,&world)).unwrap();state.synchronize(&cache).unwrap();
    assert!(!state.ready());assert_eq!(state.realtime_steps(DT,true).unwrap(),0);
    assert_eq!(cache.counts().cpu_bytes,before);assert_eq!(state.pending_jobs(),1);
    assert!(!state.complete(&cache,work.prepare()).unwrap());
    let released=cache.counts().cpu_bytes;
    state.configure(2,scope,model,&game.car,LegacyHatchRole::NullControl,&cache).unwrap();
    assert!(state.scene.is_some());assert_eq!(cache.counts().cpu_bytes,released,"acknowledged old ownership returns the same early credit");
    let matrix=pose(&game,&world);state.refresh_demands(matrix).unwrap();state.synchronize(&cache).unwrap();
    let first=state.plan_stream_cook(&cache,true,&mut cook_credit).unwrap().unwrap();
    assert!(state.complete(&cache,first.prepare()).unwrap());
    assert!(cache.coarse_ready(cache.resident(HOME).unwrap().ticket,0));
    state.refresh_demands(matrix).unwrap();state.synchronize(&cache).unwrap();assert!(state.ready());
    assert!(state.begin_fixed(2,DT,&game.car,LegacyHatchRole::NullControl,matrix,&cache).unwrap());
    assert!(state.finish_fixed(2,DT,&game.car,LegacyHatchRole::NullControl,matrix).unwrap());
    assert_eq!(state.scene.as_ref().unwrap().steps(),1);
    assert_eq!(game.elapsed,0.);
}

#[test]
fn joined_shape_moves_credit_without_waiting_for_more_ram() {
    for prepay in [false, true] {
        let (mut state, cache, game, world) = setup();
        state.refresh_demands(pose(&game, &world)).unwrap();
        let base = cache.counts().cpu_bytes;
        let mut idle = prepay.then(|| cache.reserve_temporary_cpu(
            sop_world::tile_job::physics_budget::WORKER_BYTES).unwrap());
        let work = state.plan_stream_cook(&cache, true, &mut idle).unwrap().unwrap();
        assert!(idle.is_none());
        let paid = work.pin.bytes();
        assert_eq!(cache.counts().cpu_bytes, base + paid);
        let pressure = cache.reserve_temporary_cpu(cache.cpu_headroom()).unwrap();
        let mut done = work.prepare();
        let bytes = done.result.as_ref().unwrap().stats().shape_reservation_bytes;
        assert!(bytes > 0);
        let credit = done.pin.split_owned(bytes).unwrap();
        assert_eq!(credit.bytes(), bytes);
        assert!(cache.owns_temporary_cpu(&credit));
        assert_eq!(cache.cpu_headroom(), 0);
        assert!(state.complete(&cache, done).unwrap());
        assert_eq!(state.pending_jobs(), 0);
        assert_eq!(cache.cpu_headroom(), paid - bytes);
        drop(credit);
        assert_eq!(cache.cpu_headroom(), paid);
        drop(pressure);
        assert_eq!(cache.counts().cpu_bytes, base);
    }
}

#[test]
fn partial_idle_credit_stays_put_until_the_full_gap_fits() {
    let (_, cache, _, _) = setup();
    let mut idle = cache.reserve_temporary_cpu(256);
    let pressure = cache.reserve_temporary_cpu(cache.cpu_headroom() - 127).unwrap();
    assert!(reserve_cook(&cache, &mut idle, 384).unwrap().is_none());
    assert_eq!(idle.as_ref().unwrap().bytes(), 256);
    assert_eq!(cache.cpu_headroom(), 127);
    drop(pressure);
    let before = cache.cpu_headroom();
    let loan = reserve_cook(&cache, &mut idle, 384).unwrap().unwrap();
    assert_eq!(loan.bytes(), 384);
    assert!(idle.is_none());
    assert_eq!(cache.cpu_headroom(), before - 128);
}

#[test]
fn sealed_source_recook_uses_existing_worker_credit_when_cache_is_full() {
    let (mut state, cache, game, world) = setup();
    state.refresh_demands(pose(&game, &world)).unwrap();
    let worker = sop_world::tile_job::physics_budget::WORKER_BYTES;
    let mut idle = cache.reserve_temporary_cpu(worker);
    let _pressure = cache.reserve_temporary_cpu(cache.cpu_headroom() - 1024).unwrap();
    let baseline = cache.counts().cpu_bytes;
    assert!(state.plan(&cache, 0).unwrap().is_none());
    assert!(state.plan_stream_cook(&cache, false, &mut idle).unwrap().is_none());
    assert_eq!(idle.as_ref().unwrap().bytes(), worker);
    let work = state.plan_stream_cook(&cache, true, &mut idle).unwrap().unwrap();
    let paid = work.pin.bytes();
    assert!(idle.is_none());
    assert!(state.cooking_resident(work.key.ticket));
    assert_eq!(cache.counts().cpu_bytes, baseline - worker + paid);
    let done = work.prepare();
    assert_eq!(cache.counts().cpu_bytes, baseline - worker + paid);
    assert!(state.complete(&cache, done).unwrap());
    assert_eq!(cache.counts().cpu_bytes, baseline - worker);
    assert_eq!(state.scene.as_ref().unwrap().status().chunks, 1);
}

#[test]
fn cook_credit_rejects_foreign_cache_and_survives_cancel_or_stale() {
    for stale in [false, true] {
        let (mut state, mut cache, game, world) = setup();
        state.refresh_demands(pose(&game, &world)).unwrap();
        let worker = sop_world::tile_job::physics_budget::WORKER_BYTES;
        let mut idle = cache.reserve_temporary_cpu(worker);
        let _pressure = cache.reserve_temporary_cpu(cache.cpu_headroom() - 1024).unwrap();
        let foreign = Cache::<PreparedTile>::new(Budget { tiles: 1, jobs: 1, cpu_bytes: 768*1024*1024, gpu_bytes: 1 }).unwrap();
        let mut other = foreign.reserve_temporary_cpu(worker);
        assert!(state.plan_stream_cook(&cache, true, &mut other).unwrap().is_none());
        assert_eq!(other.as_ref().unwrap().bytes(), worker);
        let work = state.plan_stream_cook(&cache, true, &mut idle).unwrap().unwrap();
        assert!(idle.is_none());
        let paid = work.pin.bytes();
        if stale { cache.reconcile([]).unwrap(); } else { state.reset(); }
        let done = work.prepare();
        let before = cache.counts().cpu_bytes;
        assert!(cache.owns_temporary_cpu(&done.pin));
        assert_eq!(done.pin.bytes(), paid);
        assert!(!state.complete(&cache, done).unwrap());
        assert!(cache.counts().cpu_bytes <= before - paid);
        assert_eq!(foreign.counts().cpu_bytes, worker);
        assert_eq!(state.pending_jobs(), 0);
    }
}

#[test]
fn cancelled_cook_still_owns_its_slot_until_stale_completion() {
    let (mut state, cache, game, world) = setup();
    let mut idle = cache.reserve_temporary_cpu(sop_world::tile_job::physics_budget::WORKER_BYTES);
    state.refresh_demands(pose(&game, &world)).unwrap();
    let work = state.plan_stream_cook(&cache, true, &mut idle).unwrap().unwrap();
    assert!(idle.is_none());
    state.reset();
    state.configure(2,map_scope(&cache,world.index.clone()),Arc::new(PreparedBins::prepare().unwrap()),&game.car,LegacyHatchRole::NullControl,&cache).unwrap();
    state.refresh_demands(pose(&game, &world)).unwrap();
    assert_eq!(state.pending_jobs(), 1);
    assert!(state.plan(&cache, 0).unwrap().is_none());
    assert!(!state.complete(&cache, work.prepare()).unwrap());
    assert_eq!(state.pending_jobs(), 0);
    assert!(state.plan(&cache, 0).unwrap().is_some());
}
#[test]
fn actual_northern_rider_boundary_install_budget() {
    let files = Files(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../public/data/praha_now"));
    let index = Arc::new(MapIndex::decode(&ready(files.read("index.json")).unwrap()).unwrap());
    let sources = Arc::new(ready(TileSources::fetch(&files)).unwrap());
    let mut cooked = Vec::new();
    for id in [TileId(52, 61), TileId(52, 62), TileId(51, 62)] {
        let tile = ready(TileBytes::fetch(&files, &index, id)).unwrap()
            .build_r1(index.clone(), Some(sources.clone()), None, || false).unwrap();
        let source = tile.physics.as_ref().unwrap().as_ref().unwrap();
        let result = Cooked::prepare(source, CookLimits::default(), || false).unwrap();
        eprintln!("actual northern boundary {id:?}: {:?}", result.stats());
        cooked.push((id, result));
    }
    let assets = Arc::new(crate::native_physics::bins::Assets::prepare(Arc::new(PreparedBins::prepare().unwrap())).unwrap());
    let shape_sum = cooked.iter().map(|(_, c)| c.stats().shape_reservation_bytes).sum::<usize>();
    // Finite clipping changed the home pair. Exercise the original pressure
    // on the next adjacent pair while keeping Home installed throughout.
    let construction = |i: usize| cooked[i].1.stats().construction_reservation_bytes;
    assert_eq!(construction(0) + construction(1), 64_654_208);
    assert!(construction(1) + construction(2) > 63 * 1024 * 1024);
    assert!(shape_sum < construction(0) + construction(1) + construction(2));
    assert!(shape_sum <= shape_budget(false));
    let mut scene = Scene::new(1, index, assets, crate::native_physics::Limits { shape_bytes: shape_budget(false), ..Default::default() }).unwrap();
    for (tile, cooked) in cooked {
        let ticket = Ticket { tile, generation: 1 };
        scene.expect(1, ticket).unwrap();
        eprintln!("before {tile:?}: {:?}; candidate {:?}", scene.status(), cooked.stats());
        scene.install(1, ticket, cooked).unwrap();
    }
    assert!(scene.status().shape_reservation_bytes <= shape_budget(false));
}

#[test]
fn actual_six_tile_tram_support_cooks_and_installs_complete_source_geometry() {
    let files = Files(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../public/data/praha_now"));
    let index = Arc::new(MapIndex::decode(&ready(files.read("index.json")).unwrap()).unwrap());
    let sources = Arc::new(ready(TileSources::fetch(&files)).unwrap());
    let assets = Arc::new(crate::native_physics::bins::Assets::prepare(Arc::new(PreparedBins::prepare().unwrap())).unwrap());
    let mut scene = Scene::new(2, index.clone(), assets,
        crate::native_physics::Limits { shape_bytes: crate::native_physics::R2_SHAPE_BYTES, ..Default::default() }).unwrap();
    scene.configure_r2_budget().unwrap();
    let base = scene.status().shape_reservation_bytes;
    let mut shapes = 0;
    let mut layers = 0;
    for tile in [TileId(52,61), TileId(51,61), TileId(51,60), TileId(52,62), TileId(52,60), TileId(51,62)] {
        let tile = ready(TileBytes::fetch(&files, &index, tile)).unwrap()
            .build_r1(index.clone(), Some(sources.clone()), None, || false).unwrap();
        let source = tile.physics.as_ref().unwrap().as_ref().unwrap();
        let cooked = Cooked::prepare(source, CookLimits::default(), || false).unwrap();
        shapes += cooked.stats().shape_reservation_bytes;
        layers += cooked.stats().layers;
        let ticket = Ticket { tile: source.tile(), generation: 1 };
        eprintln!("actual tram support {ticket:?}: {:?}; accumulated shapes={shapes} layers={layers}", cooked.stats());
        scene.expect(2, ticket).unwrap();
        scene.install(2, ticket, cooked).unwrap();
    }
    // The original survey and the current station survey have different
    // collision partitions. Both totals were measured before the change
    // to resident worker accounting. Keep the six real installs and peak.
    assert!(matches!((shapes, layers), (110_780_000, 59) | (105_015_136, 55)),
        "unrecognized tram support partition {shapes} bytes over {layers} layers");
    assert_eq!(scene.status().shape_reservation_bytes, base + shapes);
    assert_eq!(scene.status().chunks, 6);
    // Rebuild a live tile. Both generations must fit before publication.
    let ticket = Ticket { tile: TileId(51,60), generation: 2 };
    let tile = ready(TileBytes::fetch(&files, &index, ticket.tile)).unwrap()
        .build_r1(index.clone(), Some(sources.clone()), None, || false).unwrap();
    let source = tile.physics.as_ref().unwrap().as_ref().unwrap();
    let next = Cooked::prepare(source, CookLimits::default(), || false).unwrap();
    let peak = base + shapes + next.stats().shape_reservation_bytes;
    assert!(peak > 109*1024*1024 && peak <= crate::native_physics::R2_SHAPE_BYTES);
    scene.expect(2, ticket).unwrap();
    scene.install(2, ticket, next).unwrap();
    assert_eq!(scene.status().shape_reservation_bytes, base + shapes);
    assert_eq!(scene.status().chunks, 6);
    assert!(scene.status().shape_reservation_bytes <= crate::native_physics::R2_SHAPE_BYTES);
    assert_eq!(scene.status().shape_limit_bytes,125*1024*1024,"historical six-tile proof remains at its original explicit budget");
    assert_eq!(scene.steps(), 0);
    eprintln!("actual six support sum={shapes} layers={layers}; installed={:?}", scene.status());
}

#[test]
fn actual_western_pair_accounts_separate_conversion_and_retained_shapes() {
    let files =
        Files(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../public/data/praha_now"));
    let index = Arc::new(MapIndex::decode(&ready(files.read("index.json")).unwrap()).unwrap());
    let sources = Arc::new(ready(TileSources::fetch(&files)).unwrap());
    let catalogue = Arc::new(
        Catalogue::decode(
            index.clone(),
            &ready(files.read("street-furniture.json")).unwrap(),
            &ready(files.read("lamps.bin.gz")).unwrap(),
        )
        .unwrap(),
    );
    let prepare = |id| {
        ready(TileBytes::fetch(&files, &index, id))
            .unwrap()
            .build_r1(
                index.clone(),
                Some(sources.clone()),
                Some(catalogue.clone()),
                || false,
            )
            .unwrap()
    };
    let home = prepare(TileId(52, 61));
    let west = prepare(TileId(51, 61));
    let home_ir = home.physics.as_ref().unwrap().as_ref().unwrap();
    let west_ir = west.physics.as_ref().unwrap().as_ref().unwrap();
    let home_cook = Cooked::prepare(home_ir, CookLimits::default(), || false).unwrap();
    let west_cook = Cooked::prepare(west_ir, CookLimits::default(), || false).unwrap();
    let h = home_cook.stats();
    let w = west_cook.stats();
    // The station tiles were repartitioned. Check each genuine input
    // and both sides of the actual construction boundary on either map.
    for (src, stats) in [(home_ir, h), (west_ir, w)] {
        assert_eq!(stats.source_owned_bytes, src.retained_bytes());
        assert_eq!(stats.converted_input_bytes, Cooked::conversion_bytes(src).unwrap());
        assert_eq!(stats.construction_live_peak_bytes,
            stats.construction_reservation_bytes + stats.converted_input_bytes);
        assert!(stats.shape_reservation_bytes > 0 && stats.layers > 0);
    }
    assert!(matches!(h.construction_reservation_bytes, 31_872_496 | 29_189_008));
    assert!(w.construction_reservation_bytes <= 28_955_568 && w.converted_input_bytes <= 3_317_904,
        "western construction exceeds the historical partition: {w:?}");
    assert!(h.shape_reservation_bytes + w.shape_reservation_bytes <= shape_budget(false));
    // The west partition must still fit inside the original 63 MiB total.
    let remaining = 63 * 1024 * 1024 - h.construction_reservation_bytes;
    let limit = |reservation_bytes| CookLimits { reservation_bytes, ..CookLimits::default() };
    assert!(w.construction_live_peak_bytes <= remaining);
    assert!(matches!(Cooked::prepare(west_ir, limit(w.construction_live_peak_bytes - 1), || false),
        Err(crate::native_physics::CookError::Limit)));
    {
        let north = prepare(TileId(52, 62));
        let ir = north.physics.as_ref().unwrap().as_ref().unwrap();
        let stats = Cooked::prepare(ir, CookLimits::default(), || false).unwrap().stats();
        assert!(stats.construction_reservation_bytes <= remaining);
        // Charge conversion separately at the exact local boundary,
        // even when a smaller survey also fits the historical envelope.
        let remaining = remaining.min(stats.construction_live_peak_bytes - 1);
        assert!(stats.construction_reservation_bytes <= remaining);
        assert!(matches!(Cooked::prepare(ir, limit(remaining), || false),
            Err(crate::native_physics::CookError::Limit)));
        Cooked::prepare_with_conversion(ir, limit(remaining), stats.converted_input_bytes, || false).unwrap();
    }
    drop(home_cook);
    drop(west_cook);
    let home_id = TileId(52, 61);
    let west_id = TileId(51, 61);
    let home_world = home.world.clone();
    let west_bytes = west.cpu_budget_bytes;
    let home_bytes = home.cpu_budget_bytes;
    let mut cache = Cache::new(Budget {
        tiles: 49,
        jobs: 2,
        cpu_bytes: 768 * 1024 * 1024,
        gpu_bytes: 512 * 1024 * 1024,
    })
    .unwrap();
    let scope = MapScope::prepare(
        index.clone(),
        Arc::new(Coverage::new(&index)),
        Some(sources.clone()),
        catalogue.clone(),
        &cache,
    )
    .unwrap();
    cache
        .reconcile([home_id, west_id].map(|tile| Demand { cpu_required: false, gpu_requested: true,
            tile,
            priority: 0,
            required: true,
        }))
        .unwrap();
    let tickets = cache.requests();
    let home_ticket = tickets.iter().copied().find(|t| t.tile == home_id).unwrap();
    let west_ticket = tickets.iter().copied().find(|t| t.tile == west_id).unwrap();
    assert!(cache.finish(home_ticket, Ok((home, home_bytes))));
    assert!(cache.finish(west_ticket, Ok((west, west_bytes))));
    let mut game = sop_core::play::Game::default();
    game.car = Car::new(-4193.7087, 2253.0277, std::f64::consts::FRAC_PI_2);
    let mut state = State::new(true);
    state
        .configure(
            1,
            scope,
            Arc::new(PreparedBins::prepare().unwrap()),
            &game.car,
            LegacyHatchRole::NullControl,
            &cache,
        )
        .unwrap();
    state.refresh_demands(pose(&game, &home_world)).unwrap();
    let base = state.scene.as_ref().unwrap().status().shape_reservation_bytes;
    let first = state.plan(&cache, 0).unwrap().unwrap();
    assert!(state.complete(&cache, first.prepare()).unwrap());
    state.add_demand(west_id).unwrap();
    let baseline = cache.counts().cpu_bytes;
    let work = state.plan(&cache, 0).unwrap().unwrap();
    assert_eq!(work.conversion_bytes, w.converted_input_bytes);
    assert_eq!(
        cache.counts().cpu_bytes,
        baseline + west_bytes + w.converted_input_bytes + CookLimits::default().reservation_bytes
    );
    let done = work.prepare();
    assert_eq!(
        cache.counts().cpu_bytes,
        baseline + west_bytes + w.converted_input_bytes + CookLimits::default().reservation_bytes
    );
    assert!(state.complete(&cache, done).unwrap());
    assert_eq!(cache.counts().cpu_bytes, baseline);
    assert_eq!(
        state
            .scene
            .as_ref()
            .unwrap()
            .status()
            .shape_reservation_bytes,
        base + h.shape_reservation_bytes + w.shape_reservation_bytes
    );
    // Actual Home pose/pins release the unneeded western source, not a forced
    // sleep/pose change. Retained sealed resident is then recooked normally.
    state.refresh_demands(pose(&game, &home_world)).unwrap();
    state.retire(west_ticket).unwrap();
    assert_eq!(
        state
            .scene
            .as_ref()
            .unwrap()
            .status()
            .shape_reservation_bytes,
        base + h.shape_reservation_bytes
    );
    state.add_demand(west_id).unwrap();
    let recook = state.plan(&cache, 0).unwrap().unwrap();
    assert!(state.complete(&cache, recook.prepare()).unwrap());
    state.refresh_demands(pose(&game, &home_world)).unwrap();
    state.retire(west_ticket).unwrap();
    state.add_demand(west_id).unwrap();
    let recook = state.plan(&cache, 0).unwrap().unwrap();
    let done = recook.prepare();
    // Deliberate stale-completion fixture: the real source/conversion/construction permit
    // survives removal of its resident, and cannot install the old ticket.
    cache
        .reconcile([Demand { cpu_required: false, gpu_requested: true,
            tile: home_id,
            priority: 0,
            required: true,
        }])
        .unwrap();
    assert_eq!(
        cache.counts().cpu_bytes,
        baseline + w.converted_input_bytes + CookLimits::default().reservation_bytes
    );
    assert!(!state.complete(&cache, done).unwrap());
    assert_eq!(cache.counts().cpu_bytes, baseline - west_bytes);
}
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
    match f.as_mut().poll(&mut TaskContext::from_waker(Waker::noop())) {
        Poll::Ready(v) => v,
        Poll::Pending => panic!("fixture file source is immediate"),
    }
}
fn tile() -> PreparedTile {
    let files = Files::ujezd();
    let index = Arc::new(MapIndex::decode(&ready(files.read("index.json")).unwrap()).unwrap());
    let catalogue = Arc::new(
        Catalogue::decode(
            index.clone(),
            &ready(files.read("street-furniture.json")).unwrap(),
            &ready(files.read("lamps.bin.gz")).unwrap(),
        )
        .unwrap(),
    );
    let source = Arc::new(ready(TileSources::fetch(&files)).unwrap());
    ready(TileBytes::fetch(&files, &index, HOME))
        .unwrap()
        .build_r1(index, Some(source), Some(catalogue), || false)
        .unwrap()
}
fn setup() -> (
    State,
    Cache<PreparedTile>,
    sop_core::play::Game,
    Arc<sop_world::bounded::World>,
) {
    let tile = tile();
    let world = tile.world.clone();
    let index = world.index.clone();
    let mut game = sop_core::play::Game::default();
    game.car = Car::new(1., -179., std::f64::consts::FRAC_PI_2);
    // Cold parked pose is produced by actual Source support, never logical z0.
    assert!(game.car.physical.is_none());
    assert_eq!(game.elapsed, 0.);
    let mut cache = Cache::new(Budget {
        tiles: 49,
        jobs: 2,
        cpu_bytes: 768 * 1024 * 1024,
        gpu_bytes: 512 * 1024 * 1024,
    })
    .unwrap();
    cache
        .reconcile([Demand { cpu_required: false, gpu_requested: true,
            tile: HOME,
            priority: 0,
            required: true,
        }])
        .unwrap();
    let ticket = cache.requests()[0];
    let bytes = tile.cpu_budget_bytes;
    assert!(cache.finish(ticket, Ok((tile, bytes))));
    let model = Arc::new(PreparedBins::prepare().unwrap());
    let mut state = State::new(true);
    state
        .configure(
            1,
            map_scope(&cache, index),
            model,
            &game.car,
            LegacyHatchRole::NullControl,
            &cache,
        )
        .unwrap();
    (state, cache, game, world)
}
fn pose(game: &sop_core::play::Game, world: &sop_world::bounded::World) -> [[f64; 4]; 4] {
    sop_core::presentation::car_transform(&game.car, &game.car_support, world)
        .unwrap()
        .render_matrix_f64()
        .to_cols_array_2d()
}
fn map_scope(cache: &Cache<PreparedTile>, index: Arc<MapIndex>) -> Arc<MapScope> {
    let home = cache.resident(HOME).unwrap().payload.as_ref().unwrap();
    MapScope::prepare(
        index.clone(),
        Arc::new(Coverage::new(&index)),
        home.source_context.clone(),
        home.bin_catalogue.clone().unwrap(),
        cache,
    )
    .unwrap()
}

#[test]
fn actual_praha_home_uses_complete_catalogue_and_shared_map_through_cook_and_reset() {
    let files =
        Files(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../public/data/praha_now"));
    let index = Arc::new(MapIndex::decode(&ready(files.read("index.json")).unwrap()).unwrap());
    let catalogue = Arc::new(
        Catalogue::decode(
            index.clone(),
            &ready(files.read("street-furniture.json")).unwrap(),
            &ready(files.read("lamps.bin.gz")).unwrap(),
        )
        .unwrap(),
    );
    assert_eq!(catalogue.survey_rows(), 168136);
    // The survey can insert different furniture before this district.
    // Check the whole bin count and the original three actual positions.
    let survey: serde_json::Value = serde_json::from_slice(
        &ready(files.read("street-furniture.json")).unwrap()
    ).unwrap();
    let points = survey["points"].as_array().unwrap();
    let bin = survey["kinds"].as_array().unwrap().iter().position(|k| k == "bin").unwrap();
    let is_bin = |row: &serde_json::Value| row[2].as_u64() == Some(bin as u64);
    assert_eq!(catalogue.mapped_bins(), points.iter().filter(|r| is_bin(r)).count());
    let [rejected, first, second] = [(-4200.4, 2273.3), (-4113.8, 2225.9), (-4113.1, 2217.7)]
        .map(|(x, y)| points.iter().position(|r| is_bin(r)
            && r[0].as_f64() == Some(x) && r[1].as_f64() == Some(y)).unwrap() as u32);
    drop(survey);
    let sources = Arc::new(ready(TileSources::fetch(&files)).unwrap());
    let home = TileId(52, 61);
    let mut bytes = ready(TileBytes::fetch(&files, &index, home)).unwrap();
    let fine = std::env::var_os("SOP_R1_PRAHA_FACADE_CACHE");
    if let Some(cache) = &fine {
        ready(bytes.fetch_facades(&Files(PathBuf::from(cache)), &files));
    }
    let tile = bytes
        .build_r1(
            index.clone(),
            Some(sources.clone()),
            Some(catalogue.clone()),
            || false,
        )
        .unwrap();
    if fine.is_some() {
        assert!(tile.facade_error.is_none(), "{:?}", tile.facade_error);
        assert!(tile.facades.is_some() && !tile.facade_chunks.is_empty());
    }
    let world = tile.world.clone();
    let receipt = tile.bins.as_ref().unwrap().as_ref().unwrap();
    let rows = receipt
        .instances()
        .iter()
        .map(|r| r.row)
        .collect::<Vec<_>>();
    assert!(
        !rows.contains(&rejected),
        "Source-rejected spawn row cannot be resurrected"
    );
    assert!(rows.contains(&first) && rows.contains(&second));
    let mut bad = sop_world::unpack(&ready(files.read("lamps.bin.gz")).unwrap()).unwrap();
    let last_y = 4 + (catalogue.survey_rows() * 2 - 1) * 4;
    bad[last_y..last_y + 4].copy_from_slice(&f32::NAN.to_le_bytes());
    assert!(
        Catalogue::decode(
            index.clone(),
            &ready(files.read("street-furniture.json")).unwrap(),
            &bad
        )
        .is_err(),
        "whole survey validation must include the final actual row"
    );
    let mut cache = Cache::new(Budget {
        tiles: 49,
        jobs: 2,
        cpu_bytes: 768 * 1024 * 1024,
        gpu_bytes: 512 * 1024 * 1024,
    })
    .unwrap();
    let coverage = Arc::new(Coverage::new(&index));
    let scope = MapScope::prepare(
        index.clone(),
        coverage.clone(),
        Some(sources),
        catalogue,
        &cache,
    )
    .unwrap();
    assert!(Arc::ptr_eq(scope.coverage(), &coverage));
    let shared = scope.bytes();
    assert_eq!(cache.counts().cpu_bytes, shared+SCENE_RESERVATION);
    let foreign = Cache::<PreparedTile>::new(Budget::default()).unwrap();
    assert!(!scope.uses_cache(&foreign));
    assert!(scope.scene_credit(&foreign).is_err());
    cache
        .reconcile([Demand { cpu_required: false, gpu_requested: true,
            tile: home,
            priority: 0,
            required: true,
        }])
        .unwrap();
    let ticket = cache.requests()[0];
    let bytes = tile.cpu_budget_bytes;
    assert!(cache.finish(ticket, Ok((tile, bytes))));
    let mut game = sop_core::play::Game::default();
    game.car = Car::new(-4193.7087, 2253.0277, std::f64::consts::FRAC_PI_2);
    let mut state = State::new(true);
    state
        .configure(
            1,
            scope.clone(),
            Arc::new(PreparedBins::prepare().unwrap()),
            &game.car,
            LegacyHatchRole::NullControl,
            &cache,
        )
        .unwrap();
    state.refresh_demands(pose(&game, &world)).unwrap();
    assert_eq!(state.home, Some(home));
    assert_eq!(state.home_rows, rows);
    let work = state.plan(&cache, 0).unwrap().unwrap();
    state.complete(&cache, work.prepare()).unwrap();
    assert!(state.ready());
    assert_eq!(state.scene.as_ref().unwrap().status().props, rows.len());
    assert_eq!(state.scene.as_ref().unwrap().steps(), 0);
    eprintln!(
        "Praha actual home rows={rows:?} tile={bytes} map={} scene={:?}",
        scope.status(),
        state.scene.as_ref().unwrap().status()
    );
    let job = scope.clone();
    state.reset();
    cache.reconcile([]).unwrap();
    drop(scope);
    assert_eq!(
        cache.counts().cpu_bytes,
        shared+SCENE_RESERVATION,
        "escaped map owner remains charged"
    );
    drop(job);
    assert_eq!(cache.counts().cpu_bytes, 0);
    assert_eq!(game.elapsed, 0.);
}
#[test]
fn gpu_page_hold_keeps_initial_and_admitted_cpu_scene_until_actual_resume() {
    let (mut state, mut cache, game, world) = setup();
    let ticket = cache.resident(HOME).unwrap().ticket;
    let owner = std::ptr::from_ref(state.scene.as_ref().unwrap());
    let before = pose(&game, &world);
    // Cold surface loss before the first actual bin admission/cook.
    state.hold_support();
    assert!(!state.ready());
    assert_eq!(state.scene.as_ref().unwrap().status().props, 0);
    let work = state.plan(&cache, 0).unwrap().unwrap();
    cache.reset_render();
    state.complete(&cache, work.prepare()).unwrap();
    // The host's actual-page preflight holds even though CPU sources are ready.
    state.hold_support();
    state.synchronize(&cache).unwrap();
    assert!(
        !state.ready(),
        "CPU source completion cannot release actual page hold"
    );
    assert_eq!(state.status()["support_unready"], true);
    let frozen = serde_json::to_value(state.scene.as_ref().unwrap().poses()).unwrap();
    assert_eq!(state.scene.as_ref().unwrap().status().props, 2);
    assert_eq!(state.realtime_steps(30., true).unwrap(), 0);
    assert_eq!(std::ptr::from_ref(state.scene.as_ref().unwrap()), owner);
    assert_eq!(state.scene.as_ref().unwrap().steps(), 0);
    assert_eq!(cache.resident(HOME).unwrap().ticket, ticket);
    assert!(Arc::ptr_eq(
        &cache
            .resident(HOME)
            .unwrap()
            .payload
            .as_ref()
            .unwrap()
            .world,
        &world
    ));
    // Explicit CPU fixture page acknowledgement; no GPU/device is constructed.
    assert!(cache.coarse_ready(ticket, 0));
    state.refresh_demands(before).unwrap();
    state.synchronize(&cache).unwrap();
    assert!(state.ready());
    assert_eq!(state.status()["support_unready"], false);
    assert_eq!(
        serde_json::to_value(state.scene.as_ref().unwrap().poses()).unwrap(),
        frozen
    );
    assert_eq!(std::ptr::from_ref(state.scene.as_ref().unwrap()), owner);
    assert_eq!(state.scene.as_ref().unwrap().steps(), 0);
    assert_eq!(game.elapsed, 0.);
}
fn prepare_native_neighbors(cache: &mut Cache<PreparedTile>, r1: &MapScope) {
    let index = r1.index().clone();
    let source = cache.resident(HOME).unwrap().payload.as_ref().unwrap().source_context.clone();
    let files = Files::ujezd();
    cache.reconcile([HOME, TileId(2, 2), TileId(2, 0)].map(|tile| Demand {
        tile, priority: 0, cpu_required: false, required: tile == HOME, gpu_requested: true,
    })).unwrap();
    for ticket in cache.requests() {
        let tile = ready(TileBytes::fetch(&files, &index, ticket.tile)).unwrap()
            .with_ground_work(sop_world::ground_work::Profile::NativeFullCityCache49)
            .build_r1(index.clone(), source.clone(), Some(r1._catalogue.clone()), || false).unwrap();
        let bytes = tile.cpu_budget_bytes;
        assert!(cache.finish(ticket, Ok((tile, bytes))));
    }
}

#[test]
fn idle_recipes_can_finish_before_scene_configuration_without_borrowing_it() {
    let (mut state, mut cache, game, _) = setup();
    let r1 = state.map_scope.as_ref().unwrap().clone();
    state.reset();
    state.enable_r2(true).unwrap();
    cache.set_memory_limits(2 << 30, cache.gpu_capacity()).unwrap();
    let source = cache.resident(HOME).unwrap().payload.as_ref().unwrap().source_context.clone();
    let scope = MapScope::prepare_for_mode(
        r1.index().clone(), r1.coverage().clone(), source, r1._catalogue.clone(), &cache, true,
    ).unwrap();
    prepare_native_neighbors(&mut cache, &r1);
    let point = [game.car.x, game.car.y];
    let limit = cache.cpu_limit();
    let before = cache.counts().cpu_bytes;
    assert!(state.plan_initial_recipe(&cache, point, &scope, before).is_none());
    let first = state.plan_initial_recipe(&cache, point, &scope, limit).unwrap();
    let ticket = first.key.ticket;
    assert!(first._scene_charge.is_none());
    assert!(state.plan_initial_recipe(&cache, point, &scope, limit).is_none());
    assert!(!state.complete(&cache, first.prepare()).unwrap());
    assert!(state.scene.is_none() && !state.ready() && state.warmed == 1);
    assert!(cache.counts().cpu_bytes > before);
    let last = state.plan_initial_recipe(&cache, point, &scope, limit).unwrap();
    assert_ne!(last.key.ticket, ticket);

    // The host commits its startup save before configuring the Scene.
    // That reset used to throw out all the finished geometry.
    state.reset_for_session(true);
    assert_eq!(state.warmed, 1);
    assert!(last.cancel.load(Ordering::Acquire));
    // Finishing GPU setup is never conditional on the optional worker.
    let credit = Arc::as_ptr(&scope.scene_credit(&cache).unwrap().unwrap());
    state.configure(3, scope.clone(), Arc::new(PreparedBins::prepare().unwrap()),
        &game.car, LegacyHatchRole::NullControl, &cache).unwrap();
    assert_eq!(credit, Arc::as_ptr(state._charge.as_ref().unwrap()));
    assert!(last.cancel.load(Ordering::Acquire));
    assert!(!state.complete(&cache, last.prepare()).unwrap());
    assert!(state.plan_initial_recipe(&cache, point, &scope, limit).is_none());
    assert_eq!(state.warmed, 1);
    let retained = state.reusable.iter().next().unwrap();
    assert_eq!(retained.ticket, ticket);
    assert!(cache.owns_temporary_cpu(&retained.loan));
    state.reset_for_session(true); // A live Scene always loses its recipes.
    assert!(state.reusable.is_empty());
    assert_eq!(cache.counts().cpu_bytes, before);
}

#[test]
fn idle_recipes_recover_two_new_support_tickets_before_the_same_retry() {
    let (mut state, mut cache, game, world) = setup();
    let r1 = state.map_scope.as_ref().unwrap().clone();
    state.reset();
    state.enable_r2(true).unwrap();
    cache.set_memory_limits(2 << 30, cache.gpu_capacity()).unwrap();
    let source = cache.resident(HOME).unwrap().payload.as_ref().unwrap().source_context.clone();
    let scope = MapScope::prepare_for_mode(
        r1.index().clone(), r1.coverage().clone(), source, r1._catalogue.clone(), &cache, true,
    ).unwrap();
    prepare_native_neighbors(&mut cache, &r1);
    let point = [game.car.x, game.car.y];
    let mut tickets = Vec::new();
    for _ in 0..2 {
        let w = state.plan_initial_recipe(&cache, point, &scope, cache.cpu_limit()).unwrap();
        tickets.push(w.key.ticket);
        assert!(!state.complete(&cache, w.prepare()).unwrap());
    }
    state.reset_for_session(true);
    state.configure(3, scope, Arc::new(PreparedBins::prepare().unwrap()),
        &game.car, LegacyHatchRole::NullControl, &cache).unwrap();
    let original = pose(&game, &world);
    state.refresh_demands(original).unwrap();
    let home = state.plan(&cache, 0).unwrap().unwrap();
    assert!(state.complete(&cache, home.prepare()).unwrap());
    assert!(state.ready());
    for ticket in &tickets { state.add_demand(ticket.tile).unwrap(); }
    state.before = Some(original);
    state.support_unready = true;
    state.ready = false;
    assert!(state.end_rejected_preflight(Some(&cache)).unwrap());
    assert!(state.before.is_none(), "retry must acquire a new fixed boundary");
    state.before = Some(original);
    assert!(!state.end_rejected_preflight(None).unwrap());
    assert!(state.before.is_none(), "a rejected second attempt cannot block a replacement");
    assert_eq!(state.reused, 2);
    assert_eq!(state.pending_jobs(), 0);
    assert!(!state.ready(), "the original actor preflight is still required");
    let scene = state.scene.as_ref().unwrap();
    for ticket in tickets { assert!(scene.tickets().any(|t| t == ticket)); }
    assert_eq!(scene.steps(), 0);
    assert!(!state.end_rejected_preflight(Some(&cache)).unwrap());
    assert_eq!(state.reused, 2);
}

#[test]
fn idle_recipes_are_paid_unpublished_and_cancelled_before_reuse() {
    let (mut state, mut cache, game, world) = setup();
    let old = Ticket { tile: HOME, generation: 1 };
    let next = Ticket { tile: HOME, generation: 2 };
    assert!(!state.approaching(old, 456_f64.powi(2), 250.));
    assert!(state.approaching(old, 455_f64.powi(2), 250.));
    state.deferred_recipe = Some(old);
    assert!(!state.approaching(old, 0., 250.));
    assert!(state.approaching(next, 0., 250.));
    let r1 = state.map_scope.as_ref().unwrap().clone();
    state.reset();
    state.enable_r2(true).unwrap();
    let index = r1.index().clone();
    let source = cache.resident(HOME).unwrap().payload.as_ref().unwrap().source_context.clone();
    let scope = MapScope::prepare_for_mode(
        index.clone(), r1.coverage().clone(), source.clone(), r1._catalogue.clone(), &cache, true,
    ).unwrap();
    state.configure(3, scope, Arc::new(PreparedBins::prepare().unwrap()),
        &game.car, LegacyHatchRole::NullControl, &cache).unwrap();
    state.refresh_demands(pose(&game, &world)).unwrap();
    let work = state.plan(&cache, 0).unwrap().unwrap();
    assert!(state.complete(&cache, work.prepare()).unwrap());
    assert!(state.ready());
    prepare_native_neighbors(&mut cache, &r1);
    let before = cache.counts().cpu_bytes;
    let player = [game.car.x, game.car.y];
    state.trim_recipes(&cache, before, player, crate::streaming::retained_limit(&cache, cache.cpu_limit(), None, 0), true);
    assert!(state.plan_lookahead(&cache, player, None, None).is_none());
    // Test an actual upgrade from the historical 768 MiB budget. The
    // worker must fit *beside* the full mandatory lane and R2 reservation.
    for r in cache.residents().filter(|r| r.ticket.tile != HOME) {
        let p = r.payload.as_ref().unwrap();
        let src = p.physics.as_ref().unwrap().as_ref().unwrap();
        assert_eq!(src.capture_profile(), sop_world::ground_work::Profile::NativeFullCityCache49);
        let quote = state.cook_worker_quote(p, src).unwrap();
        let pin = quote.bytes;
        assert!(quote.source_bytes >= src.retained_bytes());
        assert!(quote.source_bytes < p.cpu_budget_bytes);
        let old = CookLimits::for_source(src);
        assert!(pin < p.cpu_budget_bytes + quote.conversion_bytes + old.reservation_bytes);
        let cooked = Cooked::prepare_with_conversion(src, quote.limits, quote.conversion_bytes, || false).unwrap();
        assert!(cooked.stats().construction_live_peak_bytes <= quote.limits.reservation_bytes);
        assert!(cooked.stats().shape_reservation_bytes <= quote.limits.reservation_bytes);
        drop(cooked);
        assert!(pin + sop_world::tile_job::physics_budget::WORKER_BYTES > cache.cpu_headroom(),
            "initial headroom {} vs recipe {pin}", cache.cpu_headroom());
    }
    cache.set_memory_limits(2 << 30, cache.gpu_capacity()).unwrap();
    state.trim_recipes(&cache, cache.cpu_limit(), player, crate::streaming::retained_limit(&cache, cache.cpu_limit(), None, 0), true);
    // Keep the older source resident for CPU use before requesting its picture.
    let older = cache.residents().filter(|r| r.ticket.tile != HOME)
        .map(|r| r.ticket).min_by_key(|t| t.generation).unwrap();
    let interest = |show: bool| [HOME, TileId(2, 2), TileId(2, 0)].map(|tile| Demand {
        tile, priority: 0, cpu_required: tile == older.tile, required: tile == HOME,
        gpu_requested: show || tile != older.tile,
    });
    assert!(cache.reconcile(interest(false)).unwrap().is_empty());
    // A second running job or stale receipt cannot open the lane.
    let peer = cache.begin_replacement(older, 0).unwrap();
    let occupied = cache.claim_preparation(TileId(1, 0), 0).unwrap();
    assert!(state.plan_lookahead(&cache, player, None, Some(&peer)).is_none());
    assert!(cache.finish_preparation(&occupied));
    assert!(cache.cancel_replacement(&peer));
    assert!(state.plan_lookahead(&cache, player, None, Some(&peer)).is_none());
    let peer = cache.begin_replacement(older, 0).unwrap();
    let loan = cache.reserve_temporary_cpu(sop_world::tile_job::physics_budget::WORKER_BYTES).unwrap();
    state.recipe_target = cache.counts().cpu_bytes;
    assert!(state.plan_lookahead(&cache, player, None, Some(&peer)).is_none());
    state.recipe_target += sop_world::tile_job::physics_budget::WORKER_BYTES;
    let idle = state.plan_lookahead(&cache, player, None, Some(&peer))
        .expect("spare worker and complete native source beside replacement");
    assert_ne!(idle.key.ticket, older);
    assert!(cache.cpu_headroom() >= sop_world::tile_job::physics_budget::WORKER_BYTES);
    assert!(cache.cancel_replacement(&peer));
    drop(loan);
    assert!(idle.key.ticket.generation > older.generation);
    assert_eq!(state.cooking_ahead(), Some(idle.key.ticket));
    assert!(cache.counts().cpu_bytes > before);
    assert!(!state.needs_cpu_preparation(&cache));
    assert!(state.plan_lookahead(&cache, player, None, None).is_none());
    let cancelled = idle.key.ticket;
    state.trim_recipes(&cache, cache.cpu_limit(), player, crate::streaming::retained_limit(&cache, cache.cpu_limit(), None, 0), false);
    assert!(idle.cancel.load(Ordering::Acquire));
    assert!(!state.complete(&cache, idle.prepare()).unwrap());
    assert_eq!(cache.counts().cpu_bytes, before);
    assert_eq!(state.warmed, 0);
    assert_eq!(state.cooking_ahead(), None);
    // Keep this source CPU-only through selection and warm publication.
    assert!(!cache.resident(older.tile).unwrap().gpu_requested());
    state.trim_recipes(&cache, cache.cpu_limit(), player, crate::streaming::retained_limit(&cache, cache.cpu_limit(), None, 0), true);
    // The actual and projected approach use the same paid CPU test.
    // Neither may spend the protected worker or cross the soft target.
    let near = cache.resident(older.tile).unwrap().payload.as_ref().unwrap();
    let [x, y, _, _] = near.world.bounds;
    let quote = state.cook_worker_quote(near, near.physics.as_ref().unwrap().as_ref().unwrap()).unwrap();
    let initial = cache.counts().cpu_bytes;
    state.recipe_target = initial + quote.bytes - 1;
    assert!(state.plan_lookahead(&cache, [100_000.,100_000.], Some([x,y]), None).is_none());
    assert!(state.plan_lookahead(&cache, [x, y], None, None).is_none());
    state.recipe_target += 1;
    let idle = state.plan_lookahead(&cache, [100_000.,100_000.], Some([x,y]), None).unwrap();
    assert_eq!(cache.counts().cpu_bytes, state.recipe_target);
    assert!(cache.cpu_headroom() >= sop_world::tile_job::physics_budget::WORKER_BYTES);
    state.recipe_target = cache.cpu_limit();
    let ticket = idle.key.ticket;
    assert_ne!(ticket, cancelled);
    assert_eq!(ticket, older);
    let charged = cache.counts().cpu_bytes;
    assert!(!state.complete(&cache, idle.prepare()).unwrap());
    assert_eq!(state.warmed, 1);
    // A paid warm page evicted under pressure can be reconstructed
    // without waiting for a real support query to block the clock.
    assert_eq!(state.deferred_recipe, Some(cancelled));
    assert!(state.reclaim_recipes(&cache, player, 1, true));
    assert!(!state.has_recipe(ticket));
    assert_eq!(cache.counts().cpu_bytes, before);
    let retry = state.plan_lookahead(&cache, player, None, None).unwrap();
    assert_eq!(retry.key.ticket, ticket);
    assert!(!state.complete(&cache, retry.prepare()).unwrap());
    assert_eq!(state.warmed, 2);
    assert!(!cache.resident(ticket.tile).unwrap().gpu_requested());
    assert!(cache.reconcile(interest(true)).unwrap().is_empty());
    assert_eq!(state.cooking_ahead(), None);
    let installed = cache.resident(HOME).unwrap().ticket;
    assert!(!state.independent_support_cook(&cache, installed));
    state.required.push(interest(true).into_iter().find(|r| r.tile == ticket.tile).unwrap());
    assert!(!state.support_unready);
    assert!(state.independent_support_cook(&cache, installed));
    assert!(!state.independent_support_cook(&cache, Ticket { generation: installed.generation + 1, ..installed }));
    assert!(!state.independent_support_cook(&cache, ticket), "a cached recipe is not installed");
    state.required.pop();
    // Even an accepted install owns no live copy before publication.
    // Dropping it must leave the original paid recipe and scene intact.
    let recipe_bytes = {
        let tile = cache.resident(ticket.tile).unwrap().payload.as_ref().unwrap();
        let source = tile.physics.as_ref().unwrap().as_ref().unwrap();
        let quote = state.cook_worker_quote(tile, source).unwrap();
        let cooked = Cooked::prepare_with_conversion(source, quote.limits, quote.conversion_bytes, || false).unwrap();
        let bytes = cooked.recipe_bytes().unwrap();
        let prior = cache.counts().cpu_bytes;
        let scene = state.scene.as_deref_mut().unwrap();
        scene.expect(state.epoch, ticket).unwrap();
        let scope = state._charge.as_deref().unwrap();
        let need = scene.resident_shape_supplement(state.epoch, ticket, &cooked, &cache, scope).unwrap();
        let credit = (need != 0).then(|| cache.reserve_temporary_cpu(need).unwrap());
        let staged = scene.prepare_install_resident_funded(state.epoch, ticket, cooked, &cache, scope, credit).unwrap();
        assert_eq!(cache.counts().cpu_bytes, prior + need);
        drop(staged);
        scene.cancel_expected(state.epoch, ticket).unwrap();
        assert!(!scene.tickets().any(|t| t == ticket));
        assert_eq!(cache.counts().cpu_bytes, prior);
        assert!(state.has_recipe(ticket));
        bytes
    };
    // A companion cannot borrow a needed street, even far from the player.
    state.required.push(interest(true).into_iter().find(|r| r.tile == ticket.tile).unwrap());
    assert!(!state.reclaim_recipes(&cache, player, 1, true));
    assert!(!state.reclaim_recipes(&cache, [100_000., 100_000.], 1, true));
    assert!(state.has_recipe(ticket));
    state.required.pop();
    assert!(cache.counts().cpu_bytes < charged && cache.counts().cpu_bytes > before);
    assert!(!state.scene.as_ref().unwrap().tickets().any(|t| t == ticket));
    assert!(!state.demands().iter().any(|d| d.tile == ticket.tile));
    assert!(state.plan_lookahead(&cache, player, None, None).is_none());
    // A held Source worker has its own ledger entry even between the
    // request and dispatch, when pending_jobs is zero. Count its actual
    // partial loan once in the target. New work still needs a fresh allowance.
    let full = sop_world::tile_job::physics_budget::WORKER_BYTES;
    let steady = cache.counts().cpu_bytes;
    let shared = cache.reserve_temporary_cpu(full / 2).unwrap();
    assert_eq!(cache.counts().pending_jobs, 0);
    // A single draw can see a non-city loan before the next governor
    // sample. Keep the existing recipe and close admission at the real cost.
    state.trim_recipes(&cache, steady, player, crate::streaming::retained_limit(&cache, cache.cpu_limit(), None, 0), true);
    assert_eq!(cache.counts().cpu_bytes, steady + full / 2);
    assert!(state.reusable.iter().any(|r| r.ticket == ticket));
    assert!(state.plan_lookahead(&cache, player, None, None).is_none());
    state.trim_recipes(&cache, steady + full, player, crate::streaming::retained_limit(&cache, steady + full, None, 0), false);
    assert_eq!(cache.counts().cpu_bytes, steady + full / 2);
    assert!(state.reusable.iter().any(|r| r.ticket == ticket));
    assert!(state.plan_lookahead(&cache, player, None, None).is_none());
    drop(shared);
    // Two city jobs have consumed both slots, leaving the charged
    // recipe below target but no spare soft allowance for a third.
    let a = cache.claim_preparation(TileId(1, 0), 0).unwrap();
    let b = cache.claim_preparation(TileId(1, 2), 0).unwrap();
    let paid = cache.counts().cpu_bytes;
    state.trim_recipes(&cache, paid + 1, player, crate::streaming::retained_limit(&cache, paid + 1, None, 0), false);
    assert_eq!(cache.counts().cpu_bytes, paid);
    assert!(state.reusable.iter().any(|r| r.ticket == ticket));
    assert!(!state.reclaim_recipes(&cache, player, paid + 1, true));
    assert_eq!(cache.counts().cpu_bytes, paid);
    assert!(state.plan_lookahead(&cache, player, None, None).is_none());
    assert!(cache.finish_preparation(&a));
    state.trim_recipes(&cache, paid + 1, player, crate::streaming::retained_limit(&cache, paid + 1, None, 0), false);
    assert_eq!(cache.counts().cpu_bytes, paid);
    // The existing recipe already fits. Its hit must not evict itself
    // simply because the city still holds a preparation slot and a copy
    // of the same immutable shape overlaps the install briefly.
    state.add_demand(ticket.tile).unwrap();
    assert!(!state.reclaim_recipes(&cache, player, 1, true));
    assert!(!state.end_rejected_preflight(Some(&cache)).unwrap());
    state.support_unready = true;
    state.ready = false;
    assert!(!state.end_rejected_preflight(Some(&cache)).unwrap());
    state.before = Some(glam::DMat4::IDENTITY.to_cols_array_2d());
    assert!(state.end_rejected_preflight(Some(&cache)).unwrap());
    assert!(state.support_unready && !state.ready(), "still requires full preflight");
    assert!(!state.end_rejected_preflight(Some(&cache)).unwrap());
    assert_eq!(state.reused, 1);
    assert!(!state.has_recipe(ticket), "the scene alone owns the installed recipe");
    let private = cache.counts().cpu_bytes - before;
    assert!(private > 0 && private < recipe_bytes);
    assert!(cache.counts().cpu_bytes < paid);
    assert!(cache.finish_preparation(&b));
    assert!(state.scene.as_ref().unwrap().tickets().any(|t| t == ticket));
    assert_eq!(state.scene.as_ref().unwrap().steps(), 0);
    state.trim_recipes(&cache, 0, player, crate::streaming::retained_limit(&cache, 0, None, 0), false);
    assert!(state.reusable.is_empty());
    assert_eq!(cache.counts().cpu_bytes, before);
    state.support_unready = false;
    state.synchronize(&cache).unwrap();
    assert!(state.ready());
    assert!(state.demands().iter().all(|d| d.tile != cancelled.tile));
    state.retire(cancelled).unwrap();
    assert!(state.ready(), "dropping scenery must not reset the clock");
    assert!(state.demands().iter().any(|d| d.tile == ticket.tile));
    state.retire(ticket).unwrap();
    assert!(!state.ready(), "a required source must still hold the step");

    // The full-price cook keeps a paid copy, which becomes optional on
    // returning home. The other neighbour now needs that worker space.
    state.trim_recipes(&cache, cache.cpu_limit(), player, crate::streaming::retained_limit(&cache, cache.cpu_limit(), None, 0), true);
    let work = state.plan(&cache, 0).unwrap().unwrap();
    assert!(state.complete(&cache, work.prepare()).unwrap());
    assert!(!state.has_recipe(ticket));
    assert_eq!(cache.counts().cpu_bytes, before + private);
    state.refresh_demands(pose(&game, &world)).unwrap();
    // Wilsonova 506. The required tile is warm, but another tile is
    // still cooking. Reinstall without stealing or losing that job,
    // then acknowledge its cancellation and recheck all support.
    // The running job has consumed the worker reserve. Even with
    // less than a full worker free, the returning copy is affordable.
    let loan = cache.reserve_temporary_cpu(cache.cpu_headroom() - full / 2).unwrap();
    state.retire_unused(&cache).unwrap();
    assert!(state.has_recipe(ticket));
    assert!(cache.cpu_headroom() < full / 2);
    drop(loan);
    assert_eq!(cache.counts().cpu_bytes, before + recipe_bytes);
    assert_eq!(state.reusable.iter().find(|r| r.ticket == ticket).unwrap().loan.bytes(), recipe_bytes);
    state.synchronize(&cache).unwrap();
    let other_job = state.plan_lookahead(&cache, player, None, None).unwrap();
    assert_eq!(other_job.key.ticket, cancelled);
    // This later query belongs to a fresh fixed step. Reusing the earlier
    // unrun anchor would also prevent intervening street upgrades.
    assert!(state.before.is_none());
    assert!(state.begin_synchronized_r2(3, 1. / 60., pose(&game, &world)).unwrap());
    state.add_demand(ticket.tile).unwrap();
    state.support_unready = true;
    state.ready = false;
    state.trim_recipes(&cache, cache.cpu_limit(), player, crate::streaming::retained_limit(&cache, cache.cpu_limit(), None, 0), true);
    // A paid hit neither needs the worker nor cancels another producer.
    assert!(!other_job.cancel.load(Ordering::Acquire));
    assert!(state.end_rejected_preflight(Some(&cache)).unwrap());
    assert_eq!(state.reused, 2);
    assert!(!state.ready());
    assert!(state.pending.as_ref().is_some_and(|p| p.key == other_job.key && p.lookahead));
    assert_eq!(state.pending_jobs(), 1);
    // An actual missing owner still preempts the unrelated job.
    let missing = TileId(1000, 1000);
    assert!(cache.resident(missing).is_none());
    state.add_demand(missing).unwrap();
    state.trim_recipes(&cache, cache.cpu_limit(), player, crate::streaming::retained_limit(&cache, cache.cpu_limit(), None, 0), true);
    assert!(other_job.cancel.load(Ordering::Acquire));
    state.required.retain(|d| d.tile != missing);
    assert!(!state.complete(&cache, other_job.prepare()).unwrap());
    assert_eq!(state.pending_jobs(), 0);
    assert!(state.scene.as_ref().unwrap().tickets().any(|t| t == ticket));
    assert_eq!(state.scene.as_ref().unwrap().steps(), 0);
    state.support_unready = false;
    state.synchronize(&cache).unwrap();
    state.refresh_demands(pose(&game, &world)).unwrap();
    state.retire_unused(&cache).unwrap();
    assert!(state.has_recipe(ticket));
    state.add_demand(cancelled.tile).unwrap();
    let other = cache.resident(cancelled.tile).unwrap().payload.as_ref().unwrap();
    let quote = state.cook_worker_quote(other, other.physics.as_ref().unwrap().as_ref().unwrap()).unwrap().bytes;
    let room = cache.cpu_headroom();
    let refresh = || quote - 1 + cache.cpu_headroom() - room;
    let work = state.plan_cook_with_cap(&cache, refresh(), &mut None, Some((player, &refresh))).unwrap().unwrap();
    assert_eq!(work.key.ticket, cancelled);
    assert!(state.reusable.is_empty());
    assert!(state.complete(&cache, work.prepare()).unwrap());

    // A copy must pay for its immutable data before it can outlive
    // the live chunk. Denial must never hold retirement or remove a
    // collider from an installed street that is still required.
    let used = cache.counts().cpu_bytes;
    let busy = cache.reserve_temporary_cpu(cache.cpu_headroom()).unwrap();
    let scene = state.scene.as_deref_mut().unwrap();
    assert!(scene.retire_preserving(state.epoch + 1, cancelled, &cache).is_err());
    assert!(scene.tickets().any(|t| t == cancelled));
    assert_eq!(scene.steps(), 0);
    state.refresh_demands(pose(&game, &world)).unwrap();
    state.retire_unused(&cache).unwrap();
    drop(busy);
    assert!(cache.counts().cpu_bytes < used);
    assert!(!state.has_recipe(cancelled));
    assert_eq!(cache.counts().cpu_bytes, before);
}

#[test]
fn retiring_actual_city_colliders_transfers_only_released_shape_credit() {
    use sop_world::tile_job::physics_budget::WORKER_BYTES;
    let public = std::env::var_os("SOP_NATIVE_PUBLIC").map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../public"));
    let files = Files(public.join("data/praha_now"));
    let index = Arc::new(MapIndex::decode(&ready(files.read("index.json")).unwrap()).unwrap());
    let sources = Arc::new(ready(TileSources::fetch(&files)).unwrap());
    let assets = Arc::new(bins::Assets::prepare(Arc::new(PreparedBins::prepare().unwrap())).unwrap());
    let mut scene = cold_scene(2, index.clone(), assets, scene_limits(true),
        crate::native_physics::SceneMemoryProfile::NativeFullCityCache49).unwrap();
    scene.configure_r2_budget().unwrap();
    let mut cache = Cache::new(Budget { tiles: 49, jobs: 1, cpu_bytes: 2 << 30, gpu_bytes: 4096 }).unwrap();
    let owner = cache.reserve_temporary_cpu(scene_reservation(true)).unwrap();
    let ids = [(52,61),(52,60),(51,61),(51,58),(51,60),(51,59),(52,59),
        (52,58),(53,59),(53,58),(54,59),(52,57),(53,57),(53,60),(53,61)];
    cache.reconcile(ids.into_iter().enumerate().map(|(i,(x,y))| Demand {
        tile: TileId(x,y), cpu_required: true, required: false, gpu_requested: false, priority: i as u64,
    })).unwrap();
    for _ in ids {
        let ticket = cache.requests()[0];
        let worker = cache.reserve_temporary_cpu(WORKER_BYTES).unwrap();
        let mut bytes = ready(TileBytes::fetch(&files, &index, ticket.tile)).unwrap()
            .with_ground_work(sop_world::ground_work::Profile::NativeFullCityCache49);
        ready(bytes.fetch_shell(&files, &index, sop_world::building_shell::Request::Requested));
        let tile = bytes.build_r1(index.clone(), Some(sources.clone()), None, || false).unwrap();
        let paid = tile.cpu_budget_bytes;
        let source = tile.physics.as_ref().unwrap().as_ref().unwrap().clone();
        assert!(cache.finish(ticket, Ok((tile, paid))));
        scene.expect(2, ticket).unwrap();
        let cooked = Cooked::prepare(&source, CookLimits::for_source(&source), || false).unwrap();
        let full = cooked.recipe_bytes().unwrap();
        let need = scene.resident_shape_supplement(2, ticket, &cooked, &cache, &owner).unwrap();
        let credit = (need != 0).then(|| cache.reserve_temporary_cpu(need).unwrap());
        let backed = need >= cooked.stats().shape_reservation_bytes;
        let install = scene.prepare_install_resident_funded(2, ticket, cooked, &cache, &owner, credit).unwrap();
        if !backed { install.publish(); continue; }

        // Headroom alone cannot fit another worker. This publication
        // consumes a complete permit while making the private copy.
        let busy = cache.reserve_temporary_cpu(cache.cpu_headroom() - WORKER_BYTES / 2).unwrap();
        install.publish_preserving(&cache, &source, Some(worker));
        assert!(scene.matches_source(ticket, &source));
        assert!(cache.cpu_headroom() >= WORKER_BYTES);
        let held = cache.reserve_temporary_cpu(cache.cpu_headroom()).unwrap();
        let before = scene.supplementary_shape_bytes();
        assert!(scene.retire_preserving(3, ticket, &cache).is_err());
        assert_eq!(scene.supplementary_shape_bytes(), before);
        assert!(scene.matches_source(ticket, &source));
        let recipe = scene.retire_preserving(2, ticket, &cache).unwrap().unwrap();
        assert!(!scene.matches_source(ticket, &source));
        assert_eq!(scene.supplementary_shape_bytes() + need, before);
        assert_eq!(recipe.loan.bytes(), full);
        assert!(cache.owns_temporary_cpu(&recipe.loan) && recipe.cooked.matches(&source));
        assert!(cache.cpu_headroom() < need);
        assert_eq!(scene.steps(), 0);
        let free = cache.cpu_headroom();
        drop(recipe);
        assert_eq!(cache.cpu_headroom(), free + full);
        drop((held, busy));
        return;
    }
    panic!("expected a street fully covered by supplementary shapes");
}

#[test]
fn paid_recipe_releases_the_world_and_rejects_reloaded_sources() {
    let (mut state, cache, game, world) = setup();
    state.refresh_demands(pose(&game, &world)).unwrap();
    let done = state.plan(&cache, 0).unwrap().unwrap().prepare();
    let source = Arc::downgrade(&done.source);
    let old_world = Arc::downgrade(&world);
    let recipe = done.result.unwrap().into_cached(&done.source).unwrap();
    drop(done.source);
    drop(state);
    drop(cache);
    drop(world);
    assert!(source.upgrade().is_none());
    assert!(old_world.upgrade().is_none());
    let new_tile = tile();
    let new_source = new_tile.physics.as_ref().unwrap().as_ref().unwrap();
    assert!(!recipe.matches(new_source));
    assert!(recipe.restore(new_source).is_none());
}
#[test]
fn paid_recipe_detaches_the_exact_ticket_and_refunds_on_disposal() {
    let (mut state, cache, game, world) = setup();
    state.refresh_demands(pose(&game, &world)).unwrap();
    let done = state.plan(&cache, 0).unwrap().unwrap().prepare();
    let ticket = done.key.ticket;
    let cooked = done.result.as_ref().unwrap().copy_prepared().unwrap();
    let bytes = cooked.recipe_bytes().unwrap();
    let before = cache.counts().cpu_bytes;
    state.reusable.push(Box::new(Reusable {
        ticket, cooked: cooked.into_cached(&done.source).unwrap(),
        loan: cache.reserve_temporary_cpu(bytes).unwrap(),
    }));
    assert!(state.detach_recipe(Ticket { generation: ticket.generation + 1, ..ticket }).is_none());
    let owner = state.detach_recipe(ticket).unwrap();
    assert!(!state.has_recipe(ticket));
    assert!(state.detach_recipe(ticket).is_none());
    assert_eq!(cache.counts().cpu_bytes, before + bytes);
    std::thread::spawn(move || drop(owner)).join().unwrap();
    assert_eq!(cache.counts().cpu_bytes, before);
}
#[test]
fn paid_recipe_reinstalls_while_workers_are_busy_without_a_second_permit() {
    let (mut state, cache, game, world) = setup();
    state.refresh_demands(pose(&game, &world)).unwrap();
    let work = state.plan(&cache, 0).unwrap().unwrap();
    let done = work.prepare();
    let cooked = done.result.as_ref().unwrap().copy_prepared().unwrap();
    let bytes = cooked.recipe_bytes().unwrap();
    assert!(bytes < cooked.owned_bytes_without_world().unwrap() + state.pending.as_ref().unwrap().source_bytes);
    let owners = Arc::strong_count(&done.source);
    let worlds = Arc::strong_count(&world);
    let mut recipe = Reusable {
        ticket: done.key.ticket, cooked: cooked.into_cached(&done.source).unwrap(),
        loan: cache.reserve_temporary_cpu(bytes).unwrap(),
    };
    assert_eq!(Arc::strong_count(&done.source), owners);
    assert_eq!(Arc::strong_count(&world), worlds - 1);
    assert!(recipe.cooked.matches(&done.source));
    // Exercise admission before first publication (no live Scene bodies).
    state.pending = None;
    state.scene.as_mut().unwrap().cancel_expected(state.epoch, recipe.ticket).unwrap();
    drop(done);
    let mut credit = cache.reserve_temporary_cpu(1024);
    let _pressure = cache.reserve_temporary_cpu(cache.cpu_headroom() - 1024).unwrap();
    let before = cache.counts().cpu_bytes;
    recipe.ticket.generation += 1;
    state.reusable.push(Box::new(recipe));
    assert!(state.needs_cpu_preparation(&cache), "stale ticket still needs a worker");
    assert!(state.plan_stream_cook(&cache, false, &mut credit).unwrap().is_none());
    assert_eq!(state.scene.as_ref().unwrap().status().chunks, 0);
    assert_eq!(state.reused, 0);
    state.reusable[0].ticket.generation -= 1;
    assert!(!state.needs_cpu_preparation(&cache), "paid hit must not prepay another worker");
    assert!(!state.sources_ready(&cache), "a recipe cannot admit a step before install");
    assert!(state.plan_stream_cook(&cache, false, &mut credit).unwrap().is_none());
    assert_eq!(state.scene.as_ref().unwrap().status().chunks, 1);
    assert_eq!(state.reused, 1);
    assert!(state.reusable.is_empty() && state.pending.is_none());
    assert_eq!(cache.counts().cpu_bytes, before - bytes);
    assert_eq!(credit.as_ref().unwrap().bytes(), 1024);
    assert_eq!(state.scene.as_ref().unwrap().steps(), 0);
}
#[test]
fn actual_source_owner_cooks_once_pins_support_and_steps_at_the_real_game_boundary() {
    let (mut state, mut cache, mut game, world) = setup();
    let before = pose(&game, &world);
    assert!(
        !state
            .begin_fixed(
                1,
                super::super::clock::DT,
                &game.car,
                LegacyHatchRole::NullControl,
                before,
                &cache
            )
            .unwrap()
    );
    assert_eq!(game.elapsed, 0.);
    let work = state.plan(&cache, 0).unwrap().unwrap();
    assert!(state.plan(&cache, 0).unwrap().is_none());
    assert!(state.complete(&cache, work.prepare()).unwrap());
    assert!(state.ready());
    assert!(state.plan(&cache, 0).unwrap().is_none());
    assert!(
        state
            .begin_fixed(
                1,
                0.02,
                &game.car,
                LegacyHatchRole::NullControl,
                before,
                &cache
            )
            .is_err()
    );
    assert!(
        state
            .begin_fixed(
                2,
                super::super::clock::DT,
                &game.car,
                LegacyHatchRole::NullControl,
                before,
                &cache
            )
            .is_err()
    );
    let dt = super::super::clock::DT;
    assert!(
        state
            .begin_fixed(
                1,
                dt,
                &game.car,
                LegacyHatchRole::NullControl,
                before,
                &cache
            )
            .unwrap()
    );
    game.tick(world.as_ref(), sop_core::driving::Controls::default(), dt);
    assert!(
        state
            .finish_fixed(
                1,
                dt,
                &game.car,
                LegacyHatchRole::NullControl,
                pose(&game, &world)
            )
            .unwrap()
    );
    assert!(
        !state
            .finish_fixed(
                1,
                dt,
                &game.car,
                LegacyHatchRole::NullControl,
                pose(&game, &world)
            )
            .unwrap(),
        "same boundary must not step twice"
    );
    assert!(
        game.car.physical.is_none(),
        "Source planted null-control owner is retained without reinitializing Physical"
    );
    assert_eq!(state.scene.as_ref().unwrap().steps(), 1);
    assert_eq!(game.elapsed, dt);
    assert!(
        cache
            .reconcile(state.demands().iter().copied())
            .unwrap()
            .is_empty()
    );
    let ticket = cache.resident(HOME).unwrap().ticket;
    assert!(
        state.retire(ticket).is_err(),
        "standing/sleeping support cannot retire"
    );
    cache.reset_render();
    state.synchronize(&cache).unwrap();
    assert_eq!(
        state.scene.as_ref().unwrap().steps(),
        1,
        "render-cache reset must not replace CPU scene"
    );
    assert_eq!(state.realtime_steps(20., true).unwrap(), 0);
    state
        .with_render_poses(1, |p| assert_eq!(p.len(), 2))
        .unwrap();
    assert!(cache.counts().cpu_bytes >= SCENE_RESERVATION);
    assert_eq!(SCENE_RESERVATION, 96 * 1024 * 1024);
}
#[test]
fn retired_cook_retains_charged_source_and_cannot_install_a_stale_ticket() {
    let (mut state, mut cache, game, world) = setup();
    state.refresh_demands(pose(&game, &world)).unwrap();
    let resident = cache.resident(HOME).unwrap().cpu_bytes;
    let work = state.plan(&cache, 0).unwrap().unwrap();
    cache.reconcile([]).unwrap(); // Deliberate stale-worker fixture, not host policy.
    assert!(cache.counts().cpu_bytes >= SCENE_RESERVATION + resident);
    assert!(!state.complete(&cache, work.prepare()).unwrap());
    assert_eq!(state.scene.as_ref().unwrap().status().chunks, 0);
    assert_eq!(
        cache.counts().cpu_bytes,
        SCENE_RESERVATION + state.map_scope.as_ref().unwrap().bytes()
    );
}
#[test]
fn scene_reset_keeps_cancelled_real_job_and_shape_reservation_until_acknowledged() {
    let (mut state, cache, game, world) = setup();
    state.refresh_demands(pose(&game, &world)).unwrap();
    let work = state.plan(&cache, 0).unwrap().unwrap();
    let charged = cache.counts().cpu_bytes;
    let scope = state.map_scope.as_ref().unwrap().clone();
    state.reset();
    assert_eq!(state.pending_jobs(), 1);
    assert_eq!(
        cache.counts().cpu_bytes,
        charged,
        "live cancelled cook must retain its old scene/source charge"
    );
    let model = Arc::new(PreparedBins::prepare().unwrap());
    state
        .configure(
            2,
            scope.clone(),
            model,
            &game.car,
            LegacyHatchRole::NullControl,
            &cache,
        )
        .unwrap();
    assert_eq!(cache.counts().cpu_bytes, charged + SCENE_RESERVATION);
    assert!(
        state.plan(&cache, 0).unwrap().is_none(),
        "cancelled work still consumes its real job slot"
    );
    assert!(!state.complete(&cache, work.prepare()).unwrap());
    assert_eq!(state.pending_jobs(), 0);
    assert_eq!(state.scene.as_ref().unwrap().status().chunks, 0);
    assert_eq!(
        cache.counts().cpu_bytes,
        cache.resident(HOME).unwrap().cpu_bytes + SCENE_RESERVATION + scope.bytes()
    );
    assert!(state.plan(&cache, 0).unwrap().is_some());
}
#[test]
fn actual_full_restore_world_includes_structures_without_claiming_their_physics_ready() {
    let home = tile();
    let world = home.world.clone();
    let index = world.index.clone();
    let files = Files::ujezd();
    let sources = Arc::new(ready(TileSources::fetch(&files)).unwrap());
    let catalogue = home.bin_catalogue.clone();
    let coverage = Coverage::new(&index);
    let target = [2.7, -184.];
    let mut nearby = NearbyTiles::new(64).unwrap();
    coverage.around(target, 150., &mut nearby).unwrap();
    let mut state = State::new(true); // Actual startup is still waiting for restore.
    let mut cache = Cache::new(Budget {
        tiles: 49,
        jobs: 2,
        cpu_bytes: 768 * 1024 * 1024,
        gpu_bytes: 512 * 1024 * 1024,
    })
    .unwrap();
    cache
        .reconcile(nearby.entries().iter().map(|&(_, tile)| Demand { cpu_required: false, gpu_requested: true,
            tile,
            priority: 0,
            required: true,
        }))
        .unwrap();
    let mut home = Some(home);
    let mut ordinary_unsealed = None;
    loop {
        let tickets = cache.requests();
        if tickets.is_empty() {
            break;
        }
        for ticket in tickets {
            let prepared = if ticket.tile == HOME {
                home.take().unwrap()
            } else {
                assert!(!state.capture_required(ticket.tile));
                let bytes = ready(TileBytes::fetch(&files, &index, ticket.tile)).unwrap();
                let prepared = bytes
                    .build_with_sources_and_coverage_and_bins(
                        index.clone(),
                        Some(sources.clone()),
                        &[],
                        catalogue.clone(),
                        || false,
                    )
                    .unwrap();
                if index.tin.as_ref().is_some_and(|t| {
                    t.tiles
                        .contains(&format!("{}_{}", ticket.tile.0, ticket.tile.1))
                }) || !prepared.world.tiles[0].metadata.structures.is_empty()
                {
                    ordinary_unsealed = Some(ticket.tile);
                }
                assert!(
                    matches!(prepared.physics, Ok(None)),
                    "ordinary World must not be relabelled as a collider receipt"
                );
                prepared
            };
            let gpu = prepared.chunks.iter().map(|c| c.bytes()).sum();
            let bytes = prepared.cpu_budget_bytes;
            assert!(cache.finish(ticket, Ok((prepared, bytes))));
            assert!(cache.resident(ticket.tile).unwrap().payload.is_some());
            // CPU publication fixture only; no actual GPU readiness is claimed.
            assert!(cache.coarse_ready(ticket, gpu));
        }
    }
    let unsealed = ordinary_unsealed
        .expect("actual150m saved-start search must include a genuine structured neighbor");
    assert!(
        crate::native_restore_readiness::ready(&cache, &coverage, target, &mut nearby).unwrap()
    );
    assert_eq!(state.status()["epoch"], 0);
    assert!(!state.ready());
    let game = sop_core::play::Game::default();
    state
        .configure(
            1,
            map_scope(&cache, index),
            Arc::new(PreparedBins::prepare().unwrap()),
            &game.car,
            LegacyHatchRole::NullControl,
            &cache,
        )
        .unwrap();
    state.refresh_demands(pose(&game, &world)).unwrap();
    let work = state.plan(&cache, 0).unwrap().unwrap();
    state.complete(&cache, work.prepare()).unwrap();
    assert!(state.ready());
    assert_eq!(state.scene.as_ref().unwrap().status().chunks, 1);
    // Future entry still requires sealed source IR; ordinary support is not a
    // collider upgrade and cannot silently move Rapier into the neighbor.
    state.add_demand(unsealed).unwrap();
    state.synchronize(&cache).unwrap();
    assert!(!state.ready());
    assert!(state.capture_required(unsealed));
    assert!(state.plan(&cache, 0).unwrap().is_none());
    assert_eq!(state.scene.as_ref().unwrap().steps(), 0);
    assert_eq!(game.elapsed, 0.);
}
#[test]
fn empty_host_state_keeps_cold_scene_off_the_one_mib_event_stack() {
    std::thread::Builder::new()
        .name("cold-host-state-1MiB".into())
        .stack_size(1024 * 1024)
        .spawn(|| {
            let state = State::new_mode(true, true).unwrap();
            eprintln!(
                "Cold CPU owner State={} Scene={} BoxScene={} reservedSceneRecords={}",
                std::mem::size_of::<State>(),
                std::mem::size_of::<Scene>(),
                std::mem::size_of::<Option<Box<Scene>>>(),
                scene_inline_bytes()
            );
            assert!(
                std::mem::size_of::<State>() < 64 * 1024,
                "host contains a cold Scene-sized payload"
            );
            assert!(state.scene.is_none());
            assert!(
                scene_inline_bytes() >= std::mem::size_of::<Scene>() + SCENE_BOX_BYTES,
                "heap payload/header lost from the reservation"
            );
        })
        .unwrap()
        .join()
        .unwrap();
}

#[test]
fn actual_post_transactions_wait_for_scene_initialization_without_waiving_epoch_authentication(){
    let mut cold=State::new_mode(true,true).unwrap();
    assert!(!cold.post_sources_initialized(1).unwrap());
    assert!(cold.plan_lamp_post_sources(1).is_err(),"the actual planner still refuses the uninitialized epoch");
    let (mut current,_,_,_)=setup();
    assert!(current.post_sources_initialized(current.epoch()).unwrap());
    assert!(current.post_sources_initialized(current.epoch()+1).is_err(),"an existing foreign Scene must never become preparing");
    current.reset();assert!(!current.post_sources_initialized(2).unwrap());
}

#[test]
#[ignore = "prepares 27 real Prague streets in the optimized city profile"]
fn physical_directory_tracks_residents_through_a_return_and_memory_pressure() {
    let path = std::env::var_os("SOP_PRAGUE_DATA").map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../public/data/praha_now"));
    let files = Files(path);
    let index = Arc::new(MapIndex::decode(&ready(files.read("index.json")).unwrap()).unwrap());
    let source = Arc::new(ready(TileSources::fetch(&files)).unwrap());
    let bins = Arc::new(Catalogue::decode(index.clone(), &ready(files.read("street-furniture.json")).unwrap(),
        &ready(files.read("lamps.bin.gz")).unwrap()).unwrap());
    let mut cache = Cache::new(Budget { tiles: 49, jobs: 2, cpu_bytes: 3 << 30, gpu_bytes: 1 }).unwrap();
    let scope = MapScope::prepare_for_mode(index.clone(), Arc::new(Coverage::new(&index)),
        Some(source.clone()), bins.clone(), &cache, true).unwrap();
    let around = (59..=63).flat_map(|x| (64..=68).map(move |y| TileId(x, y)));
    let last = TileId(60, 71);
    let nusle = TileId(61, 49);
    cache.reconcile(around.chain([last, nusle]).map(|tile| Demand {
        tile, priority: 0, cpu_required: true, required: false, gpu_requested: false,
    })).unwrap();
    let mut tickets = Vec::new();
    loop {
        let batch = cache.requests();
        if batch.is_empty() { break; }
        for ticket in batch {
            tickets.push(ticket);
            let mut bytes = ready(TileBytes::fetch(&files, &index, ticket.tile)).unwrap()
                .with_ground_work(sop_world::ground_work::Profile::NativeFullCityCache49);
            if ticket.tile == nusle {
                bytes = bytes.with_source_ground().with_roof_clutter(false)
                    .with_worker_budget(sop_world::tile_job::physics_budget::WorkerBudget::Generated)
                    .with_static_tram_request(sop_world::static_tram::Request::Requested)
                    .with_standing_request(sop_world::standing_trees::Request::Requested)
                    .with_land_use_request(sop_world::land_use::Request::Requested)
                    .with_mapped_fences_request(sop_world::mapped_fences::Request::Requested)
                    .with_ground_relief_request(sop_world::ground_relief::Request::Requested)
                    .with_ground_spacing(sop_world::ground_quality::Spacing{fine:4.,flat:8.}).unwrap();
                ready(bytes.fetch_shell(&files, &index, sop_world::building_shell::Request::Requested));
                ready(bytes.fetch_ground_relief(&files, &index));
                ready(bytes.fetch_traffic_signs(&files, &index, &source, Default::default(), &||false)).unwrap();
            }
            let page = bytes.build_r1(index.clone(), Some(source.clone()), Some(bins.clone()), || false).unwrap();
            let size = page.cpu_budget_bytes;
            assert!(cache.finish(ticket, Ok((page, size))));
        }
    }
    assert_eq!(tickets.len(), 27);
    let initial = cache.counts().cpu_bytes;
    let mut state = State::new(true);
    state.enable_r2(true).unwrap();
    let point = |t: Ticket| {
        let [x, y, a, b] = cache.resident(t.tile).unwrap().payload.as_ref().unwrap().world.bounds;
        [x.midpoint(a), y.midpoint(b)]
    };
    let mut visit = tickets;
    visit.sort_by_key(|t| (t.tile == last, t.tile != TileId(60, 64)));
    for &t in &visit {
        let work = state.plan_initial_recipe(&cache, point(t), &scope, cache.cpu_limit()).unwrap();
        assert_eq!(work.key.ticket, t);
        assert!(!state.complete(&cache, work.prepare()).unwrap());
        assert!(state.has_recipe(t));
    }
    let first = visit[0];
    assert_eq!(first.tile, TileId(60, 64));
    assert_eq!(visit.last().unwrap().tile, last);
    assert_eq!(state.warmed, 27);
    assert!(visit.iter().all(|t| state.has_recipe(*t)));
    assert!(state.plan_initial_recipe(&cache, point(first), &scope, cache.cpu_limit()).is_none());
    assert!(state.scene.is_none() && state.demands().is_empty());
    assert_eq!(cache.counts().gpu_bytes, 0);
    let paid = cache.counts().cpu_bytes;
    let recipes = state.reusable.iter().map(|r| r.loan.bytes()).sum::<usize>();
    assert_eq!(paid, initial + recipes);
    state.required.push(Demand { tile: first.tile, priority: 0, cpu_required: true, required: false, gpu_requested: false });
    // Even at the far end of this journey, the return street is protected.
    let far = point(*visit.last().unwrap());
    assert!(!state.reclaim_recipes(&cache, far, recipes, true));
    assert_eq!(cache.counts().cpu_bytes, paid);
    assert!(state.reclaim_recipes(&cache, far, 1, true));
    assert_eq!(state.reusable.len(), 26);
    assert!(state.has_recipe(first) && state.has_recipe(*visit.last().unwrap()));
    state.trim_recipes(&cache, initial, far, initial, false);
    assert!(state.reusable.is_empty());
    assert_eq!(cache.counts().cpu_bytes, initial);

    // Nusle needed 602,453,728 bytes with a worker-sized supplement of
    // 368 MiB. Transfer a larger real set without borrowing a single byte
    // beyond its prepaid recipes, even with no free cache or worker.
    state.required.clear();
    for &t in &visit {
        let work = state.plan_initial_recipe(&cache, point(t), &scope, cache.cpu_limit()).unwrap();
        assert_eq!(work.key.ticket, t);
        assert!(!state.complete(&cache, work.prepare()).unwrap());
    }
    assert_eq!(cache.counts().cpu_bytes, paid);
    state.configure_without_original(1, scope.clone(), Arc::new(PreparedBins::prepare().unwrap()),
        point(first), &cache).unwrap();
    visit.sort_by_key(|t| t.tile == nusle);
    let mut peak = 0;
    for &t in &visit {
        state.add_demand(t.tile).unwrap();
        let before = cache.counts().cpu_bytes;
        let pressure = cache.reserve_temporary_cpu(cache.cpu_headroom()).unwrap();
        assert!(state.plan_stream_cook(&cache, false, &mut None).unwrap().is_none());
        drop(pressure);
        let scene = state.scene.as_ref().unwrap();
        assert!(scene.tickets().any(|ticket| ticket == t));
        let status = scene.status();
        let extra = scene.supplementary_shape_bytes();
        let base = crate::native_physics::NATIVE_R2_SHAPE_BYTES;
        assert_eq!(extra, status.shape_reservation_bytes.saturating_sub(base));
        assert_eq!(status.shape_limit_bytes, base + extra);
        let now = cache.counts().cpu_bytes;
        assert!(now <= before);
        assert_eq!(now, initial + extra + state.reusable.iter().map(|r| r.loan.bytes()).sum::<usize>());
        peak = peak.max(status.shape_reservation_bytes);
    }
    eprintln!("Prague shapes {peak} bytes, city cache {} / {}",cache.counts().cpu_bytes,cache.cpu_limit());
    assert!(peak > 602_453_728);
    assert_eq!(state.reused, 27);
    assert!(state.reusable.is_empty());
    state.required.retain(|d| d.tile == first.tile);
    state.retire_unused(&cache).unwrap();
    assert_eq!(state.scene.as_ref().unwrap().supplementary_shape_bytes(), 0);
    assert_eq!(cache.counts().cpu_bytes, initial);
}
