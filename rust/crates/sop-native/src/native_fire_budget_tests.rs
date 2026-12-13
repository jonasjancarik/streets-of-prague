//! One actual retained-R30 district, service owners and metadata publication.
//! The unrelated observed live-owner credit is retained, never hypothetical
//! destruction credit. No renderer, actor movement, clock or game RNG is used.
use super::*;
use crate::{native_crowd, native_fire, native_fire_assets, native_fire_particles,
    native_fire_sources, native_fire_view, native_fires, native_medical,
    native_medical_assets, native_medical_view,
    native_service_packets, native_traffic,native_police,native_police_assets,native_motion};
use sop_core::{city_identity::CityIds,network::NetworkError};
use sop_world::{MapIndex,navigation::Input};

#[test]
#[ignore = "actual local Source assets and district; run in the coherent native batch"]
fn actual_all_services_metadata_query_and_birth_credit_coexist(){
    let public=std::env::var_os("SOP_NATIVE_PUBLIC_ROOT").map(std::path::PathBuf::from).unwrap_or_else(||std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../public"));
    let root=public.join("data/praha_now");
    let index=Arc::new(MapIndex::decode(&std::fs::read(root.join("index.json")).unwrap()).unwrap());
    let coverage=Coverage::new(&index);
    let mut nav=Navigation::default();
    // Exact union retained in R30 receipt1796325756598-6792, including its
    // metadata-only pages. The later producer is genuinely another Source tile.
    let tiles=[(49,60),(49,61),(49,62),(50,58),(50,59),(50,60),(50,61),(50,62),(50,63),(50,64),
        (51,58),(51,59),(51,60),(51,61),(51,62),(51,63),(51,64),(52,58),(52,59),(52,60),(52,61),(52,62),(52,63),
        (53,59),(53,60),(53,61),(53,62),(53,63),(48,58),(48,59),(49,58),(49,59),(55,61)];
    for (i,j) in tiles{
        let tile=TileId(i,j);let raw=std::fs::read(root.join(format!("tiles/{i}_{j}.json"))).unwrap();
        let input=Input::prepare_metadata_bounded(&index,tile,&raw,&||false,metadata::WORKER_BYTES).unwrap();
        let fingerprint=metadata::fingerprint(&input).unwrap();let batches=nav.add_input(input).unwrap();
        nav.tiles.insert(tile,TileReceipt{built_up:None,name_bounds:TileReceipt::name_bounds(&batches),batches,fingerprint,index:index.clone(),worlds:0,metadata:true});
    }
    let ids=CityIds::new(nav.drive.budget(),1024).unwrap();

    let traffic=native_traffic::NativeTraffic::new(&nav.drive,ids.clone(),native_traffic::Limits::default()).unwrap();
    let crowd=native_crowd::NativeCrowd::new_with_capacity(&nav.walk,ids.clone(),0,16).unwrap();
    let budget=nav.drive.budget().clone();
    let runtime=tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap();
    let assets=crate::assets::Assets::new(public.to_str().unwrap()).unwrap();
    let police_assets=runtime.block_on(native_police_assets::Assets::prepare(&assets)).unwrap();
    let motion_cache=sop_world::streaming::Cache::<()>::new(sop_world::streaming::Budget{cpu_bytes:1280*1024*1024,..Default::default()}).unwrap();
    let motion=native_motion::NativeMotion::with_storage(Default::default(),native_motion::MotionStorage::cache(&motion_cache,Default::default()).unwrap()).unwrap();
    let mut police=native_police::State::new(&nav,&traffic,&motion,police_assets.clone(),0.).unwrap();
    // R30 already had this actual shared Police/Medical emergency Network.
    // Fire borrows it sequentially; a second learned graph would starve the
    // next metadata worker after an otherwise successful first query.
    police.medical_routes().ensure(&nav,&coverage).unwrap();
    let mut nearby=NearbyTiles::new(49).unwrap();
    let (from,to)=nav.drive.edges().iter().filter(|e|e.path().length()>20.).find_map(|e|{
        let a=e.path().at(e.path().length()/2.);let b=e.path().at(e.path().length()/2.+6.);
        let from=[a.x,a.y];let to=[b.x,b.y];
        for at in [from,to]{coverage.around(at,40.,&mut nearby).unwrap();if !nearby.entries().iter().all(|(_,t)|nav.tiles.contains_key(t)){return None;}}
        Some((from,to))
    }).expect("actual same-road query inside retained district coverage");
    // The historical receipt paid the former Police16MiB owner. Materialize
    // that exact old credit alongside today's typed owner, then release ONLY
    // that paid owner when replacing the whole actual configuration below.
    let police_legacy=budget.reserve_memory(16*1024*1024-native_police::State::owner_capacity_bytes()).unwrap();
    // R30 paid the actual250k Arc candidate bank. Materialize that named old
    // payload BEFORE padding unrelated owners; otherwise today's compact bank
    // would merely grow `_observed` and erase its genuine replacement saving.
    let legacy_candidates=budget.reserve_memory(250_000*std::mem::size_of::<Arc<sop_core::network::WalkEdge>>()
        -sop_core::police::Network::candidate_storage_bytes()).unwrap();
    // The historical R30 context did not pay this new transactional seal bank.
    // Keep that unrelated credit in full while charging the actual new owner.
    let usage=budget.usage().bytes-native_traffic::NativeTraffic::r2_mover_reservation_bytes();
    const OBSERVED:usize=83_362_059;
    assert!(usage<=OBSERVED,"actual district/Traffic/Crowd must fit observed retained-owner context: {usage}");
    let _observed=budget.reserve_memory(OBSERVED-usage).unwrap();
    let old_context=budget.usage().bytes;
    drop((police,crowd,traffic,ids,police_legacy,legacy_candidates));
    let settings=sop_core::crowd::population::Settings::new(1.,None).unwrap();
    assert_eq!((settings.constructor_count(),settings.capacity()),(2400,2416));
    let ids=CityIds::new_with_crowd_pool(&budget,1024,settings.capacity()).unwrap();
    let source=ids.allocate().unwrap();
    let traffic=native_traffic::NativeTraffic::new(&nav.drive,ids.clone(),native_traffic::Limits::default()).unwrap();
    let mut crowd=native_crowd::NativeCrowd::new_source(&nav.walk,ids,native_crowd::local_capacity(true,true),settings).unwrap();
    let mut police=native_police::State::new(&nav,&traffic,&motion,police_assets,0.).unwrap();
    police.medical_routes().ensure(&nav,&coverage).unwrap();
    // The historical retained context already owns the old bus State rows.
    // Add their measured Native184B -> current440B payload before allocation;
    // production State::new uses the same actual Instance size.
    let _bus_dent_rows=budget.reserve_memory(sop_render::bus_service::MAX_INSTANCES*(std::mem::size_of::<sop_render::bus_service::Instance>()-184)).unwrap();
    // Police body presentation grew since R30; conservatively retain its whole
    // current actual owner in addition to the captured unrelated credit.
    let _police_view=crate::native_police_view::View::new(&budget).unwrap();
    let _heavy_view=crate::native_heavy_road_view::View::new(&budget).unwrap();
    let _bridge=crate::native_motion_bridge::NativeMotionBridge::new(&budget).unwrap();
    let configured_context=budget.usage().bytes;
    let crowd_delta=configured_context as isize-old_context as isize;
    // Both constructors above already include the new fixed48-person role,
    // held and contact tables (864B) and callback marker (48B). R30 predates
    // those912B and the264B contact hold; keep them OUTSIDE its old baseline.
    let _since_r30=budget.reserve_memory(912+264).unwrap();
    let cancel=std::sync::atomic::AtomicBool::new(false);
    // Sequential preparation matches production; the CPU cache worker credit
    // is separate from the Graph invoice tested here.
    let medical_assets=runtime.block_on(native_medical_assets::Assets::prepare(&assets,&cancel)).unwrap();
    let fire_assets=runtime.block_on(native_fire_assets::Assets::prepare(&assets,&cancel)).unwrap();
    let _medical=native_medical::State::new(&nav,&traffic,medical_assets).unwrap();
    let _brigade=native_fire::State::new(&nav,&traffic,fire_assets).unwrap();
    let _fires=native_fires::State::new(&nav.drive,1024).unwrap();
    let _sources=native_fire_sources::Sources::new(&nav.drive,1024).unwrap();
    let _particles=native_fire_particles::Particles::new(&nav.drive,1).unwrap();
    let _medical_view=native_medical_view::View::new_owned(&budget,1024).unwrap();
    let _fire_view=native_fire_view::View::new_owned(&budget,1024).unwrap();
    // Reuse the accepted835 Refuse owner/staged-send/two-crew coexistence
    // contract; its immutable assets remain in the separate Cache invoice.
    let refuse_assets=runtime.block_on(crate::native_refuse_assets::Assets::prepare(&assets,&cancel)).unwrap();
    let _refuse_main=budget.reserve_memory(std::mem::size_of::<crate::native_refuse_main::State>()+2*std::mem::size_of::<usize>()).unwrap();
    let refuse=crate::native_refuse::State::new(&nav.drive,traffic.police_ids().clone(),refuse_assets).unwrap();
    let _refuse_view=crate::native_refuse_view::View::new_owned(&budget).unwrap();
    let _send=budget.reserve_memory(crate::native_refuse_main::State::send_record_bytes()).unwrap();
    let chosen=nav.drive.edges().iter().find(|e|sop_core::refuse::street(&e.raw().hw,e.raw().bridge,e.raw().tunnel)&&e.path().length()>30.).unwrap().clone();
    let sampler=sop_core::traffic::SpawnSampler::new(&nav.drive,vec![chosen],sop_core::traffic::SpawnKind::Explicit("garbage".into())).unwrap();
    let mut cursor=sop_core::traffic::SpawnCursor::new(&nav.drive,&sampler);
    let sop_core::traffic::SpawnProgress::Waiting(_)=traffic.advance_refuse_candidate(&nav.drive,&sampler,&mut cursor,&mut||0.5,&mut|_,_,_|Ok(None)).unwrap()else{panic!("actual chosen Refuse Source ground query")};
    let _crew=refuse.reserve_crew().unwrap();
    eprintln!("all-service owners before view: {}/{}B, Bridge{}B, candidate bank{}B, Refuse{}B",budget.usage().bytes,budget.limits().bytes,crate::native_motion_bridge::NativeMotionBridge::capacity_bytes(),sop_core::police::Network::candidate_storage_bytes(),crate::native_refuse::State::capacity_bytes(1024));
    let figures=std::fs::read(public.join("figures.glb")).unwrap();
    let mut model=sop_world::models::Model::decode(&figures,true).unwrap();model.prepare_actions().unwrap();
    let people_assets=crate::native_people_view::Assets::prepare(&model,&figures).unwrap();
    let cycle_assets=crate::native_cycle_view::CycleAssets::prepare_with_ridden(&model,&figures,true).unwrap();
    let civilian=runtime.block_on(crate::native_crowd_view::prepare(&assets)).unwrap();
    // Main allocates the combined Source CycleView when cycles are enabled;
    // its alternative PeopleView is not constructed in this same profile.
    drop(people_assets);
    let cycles=crate::native_cycle_view::CycleView::new_population(cycle_assets,&model,civilian,crate::native_crowd_view::outfit,settings.capacity(),&budget).unwrap();
    let actual_claims=cycles.avatar_selection().expect("actual Source global selector");
    let _packets=native_service_packets::Packets::new_source(&nav.drive,&actual_claims).unwrap();
    let view_permits=crate::native_cycle_view::CycleView::population_bytes(settings.capacity()+64);
    let view_retained=cycles.retained_bytes();
    eprintln!("all-service configured: {}/{}B, full Source CycleView{view_retained}/{view_permits}B",budget.usage().bytes,budget.limits().bytes);
    let new=TileId(53,58);
    assert!(!nav.tiles.contains_key(&new));
    nav.reconcile_metadata(index.clone(),1,&[TileId(52,60),new]).unwrap();
    let work=nav.next_metadata_work().unwrap().expect("actual32MiB worker plus map pin must admit");
    let during_worker=budget.usage().bytes;
    assert_eq!(nav.pending_metadata_jobs(),1);
    assert!(nav.next_metadata_work().unwrap().is_none(),"one pending worker/completion owns the current token; no second prerequisite job");
    match police.medical_routes().route_with_foot(&nav,&coverage,from,to,false,None){Ok(Some(path))=>drop(path),Err(NetworkError::Limit("retained graph budget"))=>{},other=>panic!("actual known road query failed: {other:?}")}
    let raw=std::fs::read(root.join(work.path())).unwrap();
    let finished=work.prepare(raw);
    assert_eq!(nav.complete_metadata(finished).unwrap(),MetadataCompletion::Installed,
        "actual input/fingerprint/new graph allocation must publish BEFORE worker releases its credit");
    let after_worker=budget.usage().bytes;
    assert!(after_worker<during_worker);
    assert_eq!(nav.pending_metadata_jobs(),0);
    // Admission may wait on incomplete metadata coverage, but credit pressure
    // is a typed transient result, never a failed Source dispatch/rerolled choice.
    let path=police.medical_routes().route_with_foot(&nav,&coverage,from,to,false,None).unwrap().expect("genuine same-road query");
    drop(path);
    let key=native_crowd::SourceBirthKey{epoch:1,stamp:1,source:source.id()};
    let mut birth=crowd.reserve_source_birth(&nav.walk,key,native_crowd::SourceBirthKind::FireDriver,0).unwrap().unwrap();
    let point=nav.walk.edges()[0].path().at(2.);
    crowd.begin_source_birth(&mut birth,key,&nav.walk,[point.x,point.y],None).unwrap();
    nav.reconcile_metadata(index.clone(),1,&[TileId(52,60),new,TileId(54,60)]).unwrap();
    let work=nav.next_metadata_work().unwrap().expect("next actual worker must coexist after learned route and held birth");
    let second_worker=budget.usage().bytes;
    let raw=std::fs::read(root.join(work.path())).unwrap();
    let finished=work.prepare(raw);
    assert_eq!(nav.complete_metadata(finished).unwrap(),MetadataCompletion::Installed);
    assert!(budget.usage().bytes<=budget.limits().bytes);
    println!("actual Source2400/1200 all-service configured_delta={crowd_delta}, views={view_retained}/{view_permits}B, worker={during_worker}, published={after_worker}, second_worker={second_worker}, birth={}B, final={}/{}B",birth.retained_bytes(),budget.usage().bytes,budget.limits().bytes);
    crowd.cancel_source_birth(birth).unwrap();
    // Actual menu ownership overlap: current services stay alive while a fresh
    // two-pool namespace/Traffic/Crowd/Bridge candidate is prepared. Main reuses
    // the same view coordinator and replaces service owners on publication.
    let before_candidate=budget.usage().bytes;
    let candidate_ids=CityIds::new_with_crowd_pool(&budget,1024,settings.capacity()).unwrap();
    let candidate_traffic=native_traffic::NativeTraffic::new(&nav.drive,candidate_ids.clone(),native_traffic::Limits::default()).unwrap();
    let candidate_crowd=native_crowd::NativeCrowd::new_source(&nav.walk,candidate_ids.clone(),native_crowd::local_capacity(true,true),settings).unwrap();
    let candidate_bridge=crate::native_motion_bridge::NativeMotionBridge::new(&budget).unwrap();
    eprintln!("all-service current+candidate actual namespace/Traffic/SourceCrowd/Bridge: {}/{}B (+{}B)",budget.usage().bytes,budget.limits().bytes,budget.usage().bytes-before_candidate);
    drop((candidate_bridge,candidate_crowd,candidate_traffic,candidate_ids));
    assert_eq!(budget.usage().bytes,before_candidate,"candidate cancellation releases only its actual paid owners");
    // Insufficient real credit still refuses; this is not a net-only waiver.
    let rest=budget.reserve_memory(budget.limits().bytes-budget.usage().bytes).unwrap();
    assert!(matches!(budget.reserve_memory(1),Err(NetworkError::Limit("retained graph budget"))));
    drop(rest);
}
