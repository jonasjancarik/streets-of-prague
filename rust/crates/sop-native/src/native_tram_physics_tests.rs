//! Actual timetable/model constructor and the ordinary Újezd support consumer.
//! The flat support provider isolates readiness transactions; live route/height
//! acceptance still belongs to the existing ordinary-control device scenario.
use super::*;
struct Flat{ready:bool}
impl sop_core::play::Ground for Flat{
    fn ready(&self,_:f64,_:f64)->bool{self.ready}
    fn height(&self,_:f64,_:f64)->f64{0.}
    fn solid(&self,_:f64,_:f64)->bool{false}
}
#[test]
fn actual_complete_tram_bank_support_refusal_preserves_source_phase_and_graph_credit(){
    std::thread::Builder::new().name("actual-tram-1MiB".into()).stack_size(1024*1024).spawn(actual_source_body).unwrap().join().unwrap();
}
fn actual_source_body(){
    let Some(bank)=std::env::var_os("SOP_NATIVE_TRAM_BANK")else{eprintln!("qualified carrier supplies SOP_NATIVE_TRAM_BANK");return;};
    let public=std::env::var_os("SOP_NATIVE_PUBLIC").map(std::path::PathBuf::from).unwrap_or_else(||std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../public"));
    let root=public.join("data/praha_now");let budget=GraphBudget::new(Default::default());
    let index=Arc::new(sop_world::MapIndex::decode(&std::fs::read(root.join("index.json")).unwrap()).unwrap());
    let bytes=std::fs::read(root.join("lines.json")).unwrap();let document=sop_world::timetables::parse_trams(&bytes,Default::default()).unwrap();
    let prepared=PreparedService::prepare_all(index,&document,&bytes,&budget,&||false).unwrap();
    let models=Arc::new(PreparedTrams::decode(&std::fs::read(bank).unwrap(),&std::fs::read(public.join("trams.glb")).unwrap(),&std::fs::read(public.join("car-drivers.glb")).unwrap()).unwrap());
    let mut motion=crate::native_motion::NativeMotion::with_graph(Default::default(), &sop_core::network::GraphBudget::new(Default::default())).unwrap();motion.prepare_rigid_trams(&budget).unwrap();
    assert_eq!(motion.tram_event_reservation_bytes(),(sop_core::trams::MAX_TRAMS*crate::native_physics::actors::contact_capacity::HOST_CAR_BODIES+4096)*112);
    let baseline=budget.usage().bytes;let clock=Clock{t:127303.80063653598,linked_time:false};let mut draws=0;
    let mut owner=State::new(7,1,prepared,models,&budget,&clock,&mut||{draws+=1;0.5}).unwrap();
    eprintln!("tram runtime retains {} of {RUNTIME_STAGING_BYTES} bytes, net {}, passengers {}, pictures {}, board {}",owner.retained_bytes(),owner.net.retained_bytes(),owner.passengers.retained_bytes(),owner.pictures.retained_bytes(),owner.board.retained_bytes());
    assert!(owner.retained_bytes()<=RUNTIME_STAGING_BYTES);assert_eq!(draws,37+2*owner.constructor_population);
    let source=serde_json::to_value(owner.service.actors()).unwrap();let draw_count=draws;
    let stop=[-4364.306406795208,2322.3117727721074];
    let nearest=owner.service.actors().iter().min_by(|a,b|{let distance=|v:&sop_core::trams::Actor|(v.parts[1].x-stop[0]).hypot(v.parts[1].y-stop[1]);distance(a).total_cmp(&distance(b))}).unwrap();
    let at=[nearest.parts[1].x,nearest.parts[1].y];let near=|x:f64,y:f64,_:f64|(x-at[0]).abs()<32.&&(y-at[1]).abs()<32.;
    let mut input=crate::native_physics::actors::Inputs::default();
    assert_eq!(owner.prepare_physics(clock.t,&Flat{ready:false},&near,&mut input,0).unwrap(),Some("actual_tram_bogie_support"));assert_eq!(input.len(),0);assert!(!owner.physics.needed.is_empty());
    // A held rail preflight must promote its own CPU pages without a
    // camera, predicted-actor ticket or partial physical publication.
    let coverage=sop_world::streaming::Coverage::new(&owner.prepared.index);
    let mut demands=Vec::new();
    for bounds in owner.physics_support() {
        coverage.require_source_support(&mut demands,bounds).unwrap();
    }
    assert!(demands.iter().all(|d| d.cpu_required && !d.gpu_requested && d.priority==0));
    let waiting=owner.physics.status()["waiting_at"].clone();
    let at_missing:[f64;2]=serde_json::from_value(waiting[1].clone()).unwrap();
    assert!(demands.iter().any(|d| Some(d.tile)==coverage.at(at_missing)));
    assert_eq!(owner.prepare_physics(clock.t,&Flat{ready:true},&near,&mut input,0).unwrap(),None);
    assert!(owner.physics.status()["waiting_at"].is_null());
    assert!(!input.is_empty()&&input.len().is_multiple_of(3));
    // Cold full-capacity Scene construction and its sole selected-rail step
    // run on this SAME1MiB stack. No dynamic actor/floor is fabricated: the
    // existing no-Original kinematic path needs no invented support surface.
    let assets=Arc::new(crate::native_physics::bins::Assets::prepare(Arc::new(sop_world::models::furniture_bins::PreparedBins::prepare().unwrap())).unwrap());
    let mut scene=crate::native_physics::Scene::new_boxed(7,owner.prepared.index.clone(),assets,crate::native_physics::Limits{shape_bytes:crate::native_physics::R2_SHAPE_BYTES,..Default::default()}).unwrap();
    scene.configure_r2_budget().unwrap();scene.prepare_r2_original(7,None,&input).unwrap();
    let mut riders=Vec::new();scene.run_r2_without_original(7,None,&input,Default::default(),&mut riders).unwrap();assert_eq!(scene.steps(),1);assert!(scene.status().owned_bytes<=crate::native_physics::R2_OWNER_RECORD_BYTES);
    let _=scene.take_r2_prop_impacts(7).unwrap();scene.acknowledge_r2(7).unwrap();drop(scene);
    let sealed=owner.physics.status();let count=input.len();owner.freeze_bodies(at,430.).unwrap();
    for row in input.iter(){let crate::native_physics::actors::Key::Tram(key)=row.key else{panic!("only actual rail groups")};assert_eq!(key.epoch(),7);assert!(owner.bodies.iter().any(|b|b.key.id()==key.id()));}
    let mut rejected=crate::native_physics::actors::Inputs::default();
    assert_eq!(owner.prepare_physics(clock.t,&Flat{ready:true},&near,&mut rejected,crate::native_physics::actors::PROXY_CAPACITY).unwrap(),Some("actual_tram_whole_group_capacity"));assert_eq!(rejected.len(),0);
    assert_eq!(owner.physics.status()["frozen"],sealed["frozen"]);assert_eq!(serde_json::to_value(owner.service.actors()).unwrap(),source);assert_eq!(draws,draw_count);
    println!("actual source bank37 routes, population{}, draws{}, selected{} parts, runtime{} bytes, physics{} bytes",owner.constructor_population,draws,count,owner.retained_bytes(),owner.physics.heap_bytes());
    // The first service actor can be encountered on the return to
    // Wilsonova. Its genuine zero identity must reach all three proxies.
    let first = owner.service.actors().iter().find(|tram| tram.id.0 == 0).unwrap().parts[1];
    let select = |x: f64, y: f64, _: f64| (x - first.x).hypot(y - first.y) < 32.;
    input.clear();
    assert_eq!(owner.prepare_physics(clock.t, &Flat { ready: true }, &select, &mut input, 0).unwrap(), None);
    let mut keys = input.iter().filter_map(|row| match row.key {
        crate::native_physics::actors::Key::Tram(key) if key.id().0 == 0 => Some((key.epoch(), key.part())),
        _ => None,
    });
    assert!(keys.by_ref().eq([(7, 0), (7, 1), (7, 2)]));
    assert_eq!(serde_json::to_value(owner.service.actors()).unwrap(), source);
    assert_eq!(draws, draw_count);
    drop(owner);assert!(budget.usage().bytes<baseline,"whole Source owner/route/physics leases return on drop");
}
