// Compile the additive child without changing the integration owner's main.
// The bridge integration target exercises the additional public body APIs.
#[allow(dead_code)]
#[path = "../src/native_traffic.rs"]
mod native_traffic;
// Use the genuine shared foreground proof required by the production module.
mod native_player_vehicle { pub use sop_app::road_player::OriginalRetired; }
#[cfg(feature = "rapier-physics")]
mod native_motion { pub use sop_app::road_motion::NativeMotion; }
use native_traffic::*;
use sop_core::{
    city_identity::CityIds,
    network::DriveGraph,
    play::{Game, Ground},
    traffic::traffic_wanted,
};
use std::{cell::Cell, sync::Arc};
struct Flat {
    ready: bool,
}
impl Ground for Flat {
    fn ready(&self, _: f64, _: f64) -> bool {
        self.ready
    }
    fn height(&self, _: f64, _: f64) -> f64 {
        0.
    }
    fn solid(&self, _: f64, _: f64) -> bool {
        false
    }
}
fn fixture() -> serde_json::Value {
    serde_json::from_slice(include_bytes!("../../../tests/fixtures/traffic.json")).unwrap()
}
fn setup() -> (DriveGraph, sop_core::network::DriveBatch, CityIds) {
    let mut g = DriveGraph::default();
    let receipt = g
        .add_batch(serde_json::from_value(fixture()["raws"].clone()).unwrap())
        .unwrap();
    let ids = CityIds::new(g.budget(), 1024).unwrap();
    (g, receipt, ids)
}
fn frame<'a>(
    game: &'a Game,
    edges: &'a [Arc<sop_core::network::DriveEdge>],
    offscreen: &'a mut dyn FnMut(f64, f64) -> bool,
) -> Frame<'a> {
    Frame {
        game,
        dt: 1. / 60.,
        clock: 0.,
        density: Density {
            graphics: 1. / f64::from(traffic_wanted(0.).unwrap()),
            country: 1.,
            quiet: false,
        },
        edges: Candidates::Ready(edges),
        offscreen,
        profile: Profile::NativeKnownActors,
    }
}
fn source_case(f: &serde_json::Value) -> &serde_json::Value {
    f["cases"]
        .as_array()
        .unwrap()
        .iter()
        .find(|c| c["kind"] == "hatch" && c["mode"] == "ordinary")
        .unwrap()
}
#[test]
fn missing_ground_then_solid_uses_the_same_source_cursor_and_admits_clear_once() {
    struct Loading { ready:Cell<bool>, solid:Cell<Option<[f64;2]>>, foreground:[[f64;2];2] }
    impl Ground for Loading {
        fn ready(&self,x:f64,y:f64)->bool{self.ready.get()||self.foreground.iter().any(|p|(x-p[0]).hypot(y-p[1])<24.)}
        fn height(&self,_:f64,_:f64)->f64{0.}
        fn level_height(&self,_:f64,_:f64,level:i32)->f64{if matches!(level,0|1){0.}else{f64::NAN}}
        fn solid(&self,x:f64,y:f64)->bool{self.solid.get().is_some_and(|p|(x-p[0]).hypot(y-p[1])<0.01)}
    }
    let (graph,_batch,ids)=setup();
    let mut held=NativeTraffic::new(&graph,ids.clone(),Limits::default()).unwrap();
    let mut known=NativeTraffic::new(&graph,CityIds::new(graph.budget(),1024).unwrap(),Limits::default()).unwrap();
    let mut game=Game::default();
    // Both genuine foreground owners must already have support before Traffic
    // may begin its Source cursor (the default Original is at1,-179).
    let world=Loading{ready:Cell::new(false),solid:Cell::new(None),foreground:[[game.car.x,game.car.y],[game.walker.x,game.walker.y]]};
    game.refresh_support(&world);
    let edges=[graph.edges()[0].clone()];let mut off=|_,_|true;
    let admission=VehicleAdmission{wardrobe:Default::default(),spare_ejections:7};
    let seed0=Cell::new(1u32);let seed1=Cell::new(1u32);let draws0=Cell::new(0);let draws1=Cell::new(0);
    let random=|seed:&Cell<u32>,draws:&Cell<usize>|{draws.set(draws.get()+1);seed.set(seed.get().wrapping_mul(1664525).wrapping_add(1013904223));f64::from(seed.get())/4294967296.};
    let mut r0=||random(&seed0,&draws0);let mut r1=||random(&seed1,&draws1);
    let initial=held.initialize_vehicles(&graph,&world,&mut frame(&game,&edges,&mut off),&mut r0,admission,&mut |_|true).unwrap();
    assert!(initial.held.is_none(),"fixture must reach actual Source selection after foreground readiness");
    let region=held.population_support_region().expect("actual selected unknown query");
    let p=[(region[0][0]+region[1][0])*0.5,(region[0][1]+region[1][1])*0.5];
    assert!(!held.initial_complete());assert!(held.agents().is_empty());
    let before=draws0.get();let available=ids.available();
    for _ in 0..3{held.resume_supported_initial_vehicles(&graph,&world,&mut frame(&game,&edges,&mut off),&mut r0,InitialReadiness{admission,ready:&mut |_|true,support:&mut |_|true}).unwrap();assert_eq!(draws0.get(),before);assert_eq!(ids.available(),available);assert_eq!(held.population_support_region(),Some(region));}
    world.solid.set(Some(p));world.ready.set(true);
    // The newly authenticated solid query is exactly the same avoid=false
    // encountered by an already-loaded Source world, within its40 attempts.
    known.initialize_vehicles(&graph,&world,&mut frame(&game,&edges,&mut off),&mut r1,admission,&mut |_|true).unwrap();
    held.resume_supported_initial_vehicles(&graph,&world,&mut frame(&game,&edges,&mut off),&mut r0,InitialReadiness{admission,ready:&mut |_|true,support:&mut |_|true}).unwrap();
    assert!(held.initial_complete()&&known.initial_complete());assert_eq!(held.agents().len(),1);
    assert_eq!(draws0.get(),draws1.get());assert_eq!(held.status(),known.status());assert!(held.population_support_region().is_none());
    let completed=held.status();let count=draws0.get();
    held.resume_supported_initial_vehicles(&graph,&world,&mut frame(&game,&edges,&mut off),&mut r0,InitialReadiness{admission,ready:&mut |_|true,support:&mut |_|true}).unwrap();
    assert_eq!(held.status(),completed);assert_eq!(draws0.get(),count);
    // Cancelling a different held selection releases its same sampler lease
    // and Graph reservation, without creating or retiring any City identity.
    let cancel_ids=CityIds::new(graph.budget(),1024).unwrap();let mut cancel=NativeTraffic::new(&graph,cancel_ids.clone(),Limits::default()).unwrap();
    world.ready.set(false);world.solid.set(None);let bytes=graph.budget().usage().bytes;let slots=cancel_ids.available();
    let mut r=||0.5;cancel.initialize_vehicles(&graph,&world,&mut frame(&game,&edges,&mut off),&mut r,admission,&mut |_|true).unwrap();
    assert!(cancel.population_support_region().is_some());assert!(graph.budget().usage().bytes>bytes);
    assert_eq!(cancel.release_agents_for_arrival().unwrap(),0);assert_eq!(cancel_ids.available(),slots);assert_eq!(graph.budget().usage().bytes,bytes);
}
#[test]
fn initial_support_credit_precedes_constructor_and_keeps_the_same_candidate() {
    let(graph,_batch,ids)=setup();
    let mut held=NativeTraffic::new(&graph,ids.clone(),Limits::default()).unwrap();
    let mut known=NativeTraffic::new(&graph,CityIds::new(graph.budget(),1024).unwrap(),Limits::default()).unwrap();
    let world=Flat{ready:true};let mut game=Game::default();game.refresh_support(&world);
    let edges=[graph.edges()[0].clone()];let mut off=|_,_|true;
    let admission=VehicleAdmission{wardrobe:Default::default(),spare_ejections:7};
    let seed0=Cell::new(1u32);let seed1=Cell::new(1u32);let draws0=Cell::new(0);let draws1=Cell::new(0);
    let random=|seed:&Cell<u32>,draws:&Cell<usize>|{draws.set(draws.get()+1);seed.set(seed.get().wrapping_mul(1664525).wrapping_add(1013904223));f64::from(seed.get())/4294967296.};
    let mut r0=||random(&seed0,&draws0);let mut r1=||random(&seed1,&draws1);
    let mut ready=|_|true;let allowed=Cell::new(false);let selected=Cell::new(None);
    let available=ids.available();
    let mut support=|bounds|{
        assert_eq!(ids.available(),available,"support must precede the real vehicle lease");
        if let Some(old)=selected.get(){assert_eq!(bounds,old);}else{selected.set(Some(bounds));}
        allowed.get()
    };
    held.initialize_supported_vehicles(&graph,&world,&mut frame(&game,&edges,&mut off),&mut r0,InitialReadiness{admission,ready:&mut ready,support:&mut support}).unwrap();
    assert!(selected.get().is_some());assert!(held.agents().is_empty());assert!(!held.initial_complete());
    let before=draws0.get();
    for _ in 0..3{
        held.resume_supported_initial_vehicles(&graph,&world,&mut frame(&game,&edges,&mut off),&mut r0,InitialReadiness{admission,ready:&mut ready,support:&mut support}).unwrap();
        assert_eq!(draws0.get(),before);assert_eq!(ids.available(),available);
    }
    allowed.set(true);
    held.resume_supported_initial_vehicles(&graph,&world,&mut frame(&game,&edges,&mut off),&mut r0,InitialReadiness{admission,ready:&mut ready,support:&mut support}).unwrap();
    known.initialize_vehicles(&graph,&world,&mut frame(&game,&edges,&mut off),&mut r1,admission,&mut ready).unwrap();
    assert!(held.initial_complete());assert_eq!(held.agents().len(),1);
    assert_eq!(held.status(),known.status());assert_eq!(draws0.get(),draws1.get());
    assert_eq!(ids.available(),available-1);
}
#[test]
fn held_population_keeps_the_accepted_picture_until_actual_retire_and_patrol_publish() {
    use sop_core::traffic::{SpawnKind, SpawnOutcome, SpawnSampler};
    let (graph, _batch, ids)=setup();
    let mut traffic=NativeTraffic::new(&graph,ids.clone(),Limits::default()).unwrap();
    let foreign=NativeTraffic::new(&graph,CityIds::new(graph.budget(),1024).unwrap(),Limits::default()).unwrap();
    let world=Flat{ready:true};let mut game=Game::default();game.refresh_support(&world);
    let edges=[graph.edges()[0].clone()];let mut off=|_,_|true;
    let draws=Cell::new(0);let mut random=||{draws.set(draws.get()+1);0.5};
    let admission=VehicleAdmission{wardrobe:Default::default(),spare_ejections:0};
    traffic.initialize_vehicles(&graph,&world,&mut frame(&game,&edges,&mut off),&mut random,admission,&mut |_|true).unwrap();
    let retired=traffic.poses()[0].id;
    let picture=serde_json::to_value(traffic.poses()).unwrap();
    // Police.update really creates a patrol before Traffic's next snapshot.
    let sampler=SpawnSampler::new(&graph,edges.to_vec(),SpawnKind::Explicit("police".into())).unwrap();
    let mut patrol_random=||{draws.set(draws.get()+1);0.9};
    let candidate=traffic.prepare_police_patrol(&graph,&sampler,&mut patrol_random,&mut |_,_,_|true).unwrap().unwrap();
    let SpawnOutcome::Spawned(patrol)=traffic.admit_police_patrol(&graph,candidate,&mut ||true,&mut random).unwrap() else{panic!("actual patrol birth")};
    assert!(traffic.vehicle(patrol).is_some());assert!(traffic.poses().iter().all(|p|p.id!=patrol));
    let hosts=HostSnapshot::from_values([Some(ExternalBody::from_car(BodyKey::Foreground,&game.car,&game.car_support,false,false,false).unwrap()),None]).unwrap();
    let mut f=frame(&game,&edges,&mut off);f.density.quiet=true;
    let mut step=traffic.step_owned_with_vehicles_deferred(&graph,&world,&mut f,[],&[],&mut random,admission,&mut |_|true,&hosts).unwrap();
    let population=step.take_population().unwrap();
    assert!(traffic.check_population_picture(&population,f.dt).is_ok());
    assert!(traffic.check_population_picture(&population,0.).is_err());
    assert!(traffic.check_population_picture(&population,f.dt*2.).is_err());
    assert!(foreign.check_population_picture(&population,f.dt).is_err());
    let before_calls=Cell::new(0);let mut before=|_:&CityLife,actual:&mut sop_core::traffic::Traffic,_:&mut dyn FnMut()->f64,_:usize|{before_calls.set(before_calls.get()+1);assert!(actual.agents().iter().any(|a|a.vehicle().id()==retired),"pavement phase precedes actual Source retirement");Ok(true)};
    let callbacks=Cell::new(0);
    let mut life=|_:&CityLife,_:&mut dyn FnMut()->f64,_:&mut NativeTraffic|{callbacks.set(callbacks.get()+1);Ok(false)};
    let population=traffic.finish_population_polling(population,&graph,&world,&mut f,&mut random,admission,&mut |_|true,&mut life,None,&mut |v|{drop(v);Ok(())},&mut Some(&mut before)).unwrap().unwrap();
    assert!(traffic.vehicle(retired).is_none());assert!(!ids.is_live(retired));
    assert!(traffic.vehicle(patrol).is_some());assert!(ids.is_live(patrol));
    // The full old key stays in an accepted PICTURE, never in the current body
    // roster. Consumers must hold that picture rather than combine the two.
    assert_eq!(serde_json::to_value(traffic.poses()).unwrap(),picture);
    let held_draws=draws.get();
    for _ in 0..3 {
        traffic.check_population_picture(&population,f.dt).unwrap();
        assert_eq!(draws.get(),held_draws);
        assert_eq!(serde_json::to_value(traffic.poses()).unwrap(),picture);
    }
    let completed=traffic.finish_population_polling(population,&graph,&world,&mut f,&mut random,admission,&mut |_|true,&mut |_,_,_|Ok(true),None,&mut |v|{drop(v);Ok(())},&mut Some(&mut before)).unwrap();
    assert!(completed.is_none());assert_eq!(callbacks.get(),1);assert_eq!(before_calls.get(),1,"held later Crowd phase must not replay pavement cadence or selection");
    assert_eq!(draws.get(),held_draws,"resume must not repeat retire, patrol construction or RNG");
    traffic.refresh_poses(&world).unwrap();
    assert!(traffic.poses().iter().all(|p|p.id!=retired));
    assert!(traffic.poses().iter().any(|p|p.id==patrol));
}

#[test]
fn deferred_population_keeps_legacy_rng_life_and_rows_with_a_single_real_phase() {
    let (graph, _batch, ids) = setup();
    let mut old = NativeTraffic::new(&graph, ids, Limits::default()).unwrap();
    let mut new = NativeTraffic::new(
        &graph,
        CityIds::new(graph.budget(), 1024).unwrap(),
        Limits::default(),
    )
    .unwrap();
    let world = Flat { ready: true };
    let mut game = Game::default();
    game.refresh_support(&world);
    let edges = [graph.edges()[0].clone()];
    let mut off = |_, _| false;
    let d0 = Cell::new(0);
    let d1 = Cell::new(0);
    let mut r0 = || {
        d0.set(d0.get() + 1);
        0.5
    };
    let mut r1 = || {
        d1.set(d1.get() + 1);
        0.5
    };
    let admission = VehicleAdmission {
        wardrobe: Default::default(),
        spare_ejections: 0,
    };
    old.initialize_vehicles(
        &graph,
        &world,
        &mut frame(&game, &edges, &mut off),
        &mut r0,
        admission,
        &mut |_| true,
    )
    .unwrap();
    new.initialize_vehicles(
        &graph,
        &world,
        &mut frame(&game, &edges, &mut off),
        &mut r1,
        admission,
        &mut |_| true,
    )
    .unwrap();
    let hosts = HostSnapshot::from_values([
        Some(
            ExternalBody::from_car(
                BodyKey::Foreground,
                &game.car,
                &game.car_support,
                false,
                false,
                false,
            )
            .unwrap(),
        ),
        None,
    ])
    .unwrap();
    let mut callbacks = 0;
    for _ in 0..70 {
        let a = old
            .step_owned_with_vehicles(
                &graph,
                &world,
                &mut frame(&game, &edges, &mut off),
                [],
                &[],
                &mut r0,
                admission,
                &mut |_| true,
                &hosts,
            )
            .unwrap();
        let life_before = new.status()["life_rounds"].as_u64().unwrap();
        let mut b = new
            .step_owned_with_vehicles_deferred(
                &graph,
                &world,
                &mut frame(&game, &edges, &mut off),
                [],
                &[],
                &mut r1,
                admission,
                &mut |_| true,
                &hosts,
            )
            .unwrap();
        assert!(b.receipt().updated);
        assert_eq!(new.status()["life_rounds"], life_before);
        let population = b.take_population().unwrap();
        assert!(b.take_population().is_none());
        let tail = new
            .finish_population(
                population,
                &graph,
                &world,
                &mut frame(&game, &edges, &mut off),
                &mut r1,
                admission,
                &mut |_| true,
                |life, _| {
                    assert_eq!(life.sequence(), old.step_sequence());
                    assert_eq!(life.clock(), 0.);
                    callbacks += 1;
                    Ok(())
                },
            )
            .unwrap();
        assert_eq!(
            serde_json::to_value(a).unwrap(),
            serde_json::to_value(tail).unwrap()
        );
        old.refresh_poses(&world).unwrap();
        new.refresh_poses(&world).unwrap();
        assert_eq!(d0.get(), d1.get());
        assert_eq!(old.status(), new.status());
    }
    assert_eq!(callbacks, new.status()["life_rounds"].as_u64().unwrap());
    assert!(callbacks >= 2);
    // Held frames mint no token and age no timer. A dropped real token keeps its
    // actual owner pending; another owner cannot consume it or lose a lease.
    game.paused = true;
    let mut held = new
        .step_owned_with_vehicles_deferred(
            &graph,
            &world,
            &mut frame(&game, &edges, &mut off),
            [],
            &[],
            &mut r1,
            admission,
            &mut |_| true,
            &hosts,
        )
        .unwrap();
    assert!(!held.receipt().updated);
    assert!(held.take_population().is_none());
    game.paused = false;
    let mut active = new
        .step_owned_with_vehicles_deferred(
            &graph,
            &world,
            &mut frame(&game, &edges, &mut off),
            [],
            &[],
            &mut r1,
            admission,
            &mut |_| true,
            &hosts,
        )
        .unwrap();
    let foreign = active.take_population().unwrap();
    let before_release = new.status();
    assert_eq!(new.preflight_arrival_release(), Ok(false));
    assert!(new.release_agents_for_arrival().is_err());
    assert_eq!(
        new.status(),
        before_release,
        "unfinished linear tail was mutated"
    );
    assert!(
        old.finish_population(
            foreign,
            &graph,
            &world,
            &mut frame(&game, &edges, &mut off),
            &mut r0,
            admission,
            &mut |_| true,
            |_, _| panic!("foreign hook")
        )
        .is_err()
    );
    assert!(old.fault().is_none());
    assert!(
        new.step_owned_with_vehicles_deferred(
            &graph,
            &world,
            &mut frame(&game, &edges, &mut off),
            [],
            &[],
            &mut r1,
            admission,
            &mut |_| true,
            &hosts
        )
        .is_err()
    );
}
#[test]
fn destination_release_cancels_only_unadopted_staging_and_keeps_real_body_leases() {
    let f = fixture();
    let c = source_case(&f);
    let (graph, _batch, ids) = setup();
    let world = Flat { ready: true };
    let game = Game::default();
    let edges = [graph.edges()[0].clone()];
    let mut off = |_, _| false;
    let mut adopted = NativeTraffic::new(&graph, ids.clone(), Limits::default()).unwrap();
    let mut n = 0;
    adopted
        .initialize(
            &graph,
            &world,
            &mut frame(&game, &edges, &mut off),
            &mut || {
                let value = c["random"][n].as_f64().unwrap();
                n += 1;
                value
            },
            &mut |_| true,
        )
        .unwrap();
    let kept_id = adopted.agents()[0].vehicle().id();
    let kept = adopted.take_for_shunt(kept_id).unwrap(); // Same real body, kept loose.
    let kept_pose = (kept.car.x, kept.car.y, kept.car.h);
    let mut staged = NativeTraffic::new(&graph, ids.clone(), Limits::default()).unwrap();
    let before_selection = graph.budget().usage().bytes;
    let mut draws = 0;
    staged
        .initialize(
            &graph,
            &world,
            &mut frame(&game, &edges, &mut off),
            &mut || {
                let value = c["random"][draws].as_f64().unwrap();
                draws += 1;
                value
            },
            &mut |_| false,
        )
        .unwrap();
    let before = staged.status();
    assert_eq!(before["pending"]["gate"], "BodyNotReady");
    // Selecting the hatch, lane and station costs three draws. Its
    // retained route takes three more before narrow-road validation.
    assert_eq!(draws, 6);
    let bytes = graph.budget().usage().bytes;
    let available = ids.available();
    assert_eq!(staged.preflight_arrival_release(), Ok(true));
    assert_eq!(staged.release_agents_for_arrival(), Ok(0));
    assert_eq!(draws, 6); // No constructor, replacement selection or rewind.
    // The pending choice owns its route and the connector allocation.
    assert!(bytes > before_selection);
    assert_eq!(graph.budget().usage().bytes, before_selection);
    assert_eq!(ids.available(), available);
    assert!(ids.is_live(kept_id));
    assert_eq!((kept.car.x, kept.car.y, kept.car.h), kept_pose);
    let after = staged.status();
    assert!(after["pending"].is_null() && after["remaining_attempts"].is_null());
    assert_eq!(after["initial_cancelled"], true);
    assert_eq!(after["initial_complete"], false);
    assert_eq!(
        after["arrival_population_cancelled"],
        serde_json::json!({"initial":true,"remaining":1,"pending":true,"bus_refill":false})
    );
    for k in [
        "steps",
        "life_t",
        "spawn_t",
        "life_rounds",
        "refill_rounds",
        "wanted",
        "initial_requested",
    ] {
        assert_eq!(after[k], before[k]);
    }
    assert!(staged.events().is_empty());
    // Releasing an actually adopted population returns only those exact leases.
    let mut n = 0;
    let mut live = NativeTraffic::new(&graph, ids.clone(), Limits::default()).unwrap();
    live.initialize(
        &graph,
        &world,
        &mut frame(&game, &edges, &mut off),
        &mut || {
            let value = c["random"][n].as_f64().unwrap();
            n += 1;
            value
        },
        &mut |_| true,
    )
    .unwrap();
    let released = live.agents()[0].vehicle().id();
    let draws = n;
    assert_eq!(live.release_agents_for_arrival(), Ok(1));
    assert_eq!(n, draws);
    assert!(!ids.is_live(released) && ids.is_live(kept_id));
    assert!(matches!(live.events(),[Event::ArrivalReleased{actor}] if *actor==released));
    assert!(live.status()["arrival_population_cancelled"].is_null());
    drop(kept);
}
#[test]
fn owned_legacy_step_preserves_source_population_rng_and_unsupported_cycle_gate() {
    let ordinary = fixture();
    let cycles: serde_json::Value = serde_json::from_slice(include_bytes!(
        "../../../tests/fixtures/cycle_admission.json"
    ))
    .unwrap();
    for (f, c) in [
        (&ordinary, source_case(&ordinary)),
        (
            &cycles,
            cycles["cases"]
                .as_array()
                .unwrap()
                .iter()
                .find(|c| c["kind"] == "bike")
                .unwrap(),
        ),
        (
            &cycles,
            cycles["cases"]
                .as_array()
                .unwrap()
                .iter()
                .find(|c| c["kind"] == "moto")
                .unwrap(),
        ),
    ] {
        let mut graph = DriveGraph::default();
        let _batch = graph
            .add_batch(serde_json::from_value(f["raws"].clone()).unwrap())
            .unwrap();
        let ids0 = CityIds::new(graph.budget(), 1024).unwrap();
        let ids1 = CityIds::new(graph.budget(), 1024).unwrap();
        let mut old = NativeTraffic::new(&graph, ids0.clone(), Limits::default()).unwrap();
        let mut owned = NativeTraffic::new(&graph, ids1.clone(), Limits::default()).unwrap();
        let draws0 = Cell::new(0usize);
        let draws1 = Cell::new(0usize);
        let mut r0 = || {
            let n = draws0.get();
            draws0.set(n + 1);
            c["random"][n].as_f64().unwrap_or(0.5)
        };
        let mut r1 = || {
            let n = draws1.get();
            draws1.set(n + 1);
            c["random"][n].as_f64().unwrap_or(0.5)
        };
        let mut g = Game::default();
        let world = Flat { ready: true };
        g.refresh_support(&world);
        let edges = [graph.edges()[0].clone()];
        let mut off = |_, _| false;
        old.initialize(
            &graph,
            &world,
            &mut frame(&g, &edges, &mut off),
            &mut r0,
            &mut |_| true,
        )
        .unwrap();
        owned
            .initialize(
                &graph,
                &world,
                &mut frame(&g, &edges, &mut off),
                &mut r1,
                &mut |_| true,
            )
            .unwrap();
        let host = HostSnapshot::from_values([
            Some(
                ExternalBody::from_car(
                    BodyKey::Foreground,
                    &g.car,
                    &g.car_support,
                    false,
                    false,
                    false,
                )
                .unwrap(),
            ),
            None,
        ])
        .unwrap();
        for _ in 0..12 {
            let a = old
                .step_with_people(
                    &graph,
                    &world,
                    &mut frame(&g, &edges, &mut off),
                    std::iter::empty(),
                    &[],
                    &mut r0,
                    &mut |_| true,
                )
                .unwrap();
            let b = owned
                .step_owned_with_people(
                    &graph,
                    &world,
                    &mut frame(&g, &edges, &mut off),
                    std::iter::empty(),
                    &[],
                    &mut r1,
                    &mut |_| true,
                    &host,
                )
                .unwrap();
            assert_eq!(
                serde_json::to_value(a).unwrap(),
                serde_json::to_value(b).unwrap()
            );
            old.refresh_poses(&world).unwrap();
            owned.refresh_poses(&world).unwrap();
            assert_eq!(draws0.get(), draws1.get());
            assert_eq!(ids0.available(), ids1.available());
            assert_eq!(old.status(), owned.status());
            assert_eq!(
                serde_json::to_value(old.poses()).unwrap(),
                serde_json::to_value(owned.poses()).unwrap()
            );
            assert_eq!(
                serde_json::to_value(old.events()).unwrap(),
                serde_json::to_value(owned.events()).unwrap()
            );
            if matches!(c["kind"].as_str(), Some("bike" | "moto")) {
                assert_eq!(owned.status()["pending"]["gate"], "UnsupportedProfile");
                assert_eq!(ids1.available(), 1024);
                assert!(owned.cycle_poses().is_empty());
            }
        }
    }
}
#[test]
fn actual_source_initial_spawn_and_motion_feed_current_owned_render_poses() {
    let f = fixture();
    let c = source_case(&f);
    let (g, _receipt, ids) = setup();
    let future = ids.allocate().unwrap();
    let mut t = NativeTraffic::new(&g, ids.clone(), Limits::default()).unwrap();
    let edges = [g.edges()[0].clone()];
    let game = Game::default();
    let world = Flat { ready: true };
    let draws = Cell::new(0);
    let mut random = || {
        let n = draws.get();
        draws.set(n + 1);
        c["random"][n].as_f64().unwrap()
    };
    let mut seen = |_, _| panic!("source initial spawn must not query offscreen");
    let mut input = frame(&game, &edges, &mut seen);
    let receipt = t
        .initialize(&g, &world, &mut input, &mut random, &mut |_| true)
        .unwrap();
    assert!(t.initialized());
    assert_eq!(receipt.spawned, 1);
    assert_eq!(draws.get(), c["spawnDraws"].as_u64().unwrap() as usize);
    assert_eq!(ids.available(), 1022);
    assert!(ids.is_live(future.id()));
    assert!(matches!(t.events(), [Event::Spawned(_)]));
    let p = t.poses()[0];
    assert_eq!(p.x, c["initial"]["car"][0].as_f64().unwrap());
    assert_eq!(p.height, 0.);
    let mut offscreen = |_, _| false;
    let mut input = frame(&game, &edges, &mut offscreen);
    input.dt = c["dt"].as_f64().unwrap();
    for step in 1..=16 {
        let before = t.poses()[0];
        assert!(
            t.step(&g, &world, &mut input, &mut random, &mut |_| true)
                .unwrap()
                .updated
        );
        assert_eq!(t.step_sequence(), step);
        let origins = t.honk_origins();
        assert_eq!(origins.len(), 1);
        assert_eq!(origins[0].id, before.id);
        assert_eq!([origins[0].x, origins[0].y], [before.x, before.y]);
        assert_eq!(origins[0].class, before.class);
        if let Some(row) = c["samples"]
            .as_array()
            .unwrap()
            .iter()
            .find(|s| s["step"] == step)
        {
            let p = t.poses()[0];
            for (actual, index) in [(p.x, 0), (p.y, 1), (p.h, 2), (p.vx, 3), (p.vy, 4)] {
                assert!((actual - row["state"]["car"][index].as_f64().unwrap()).abs() < 1e-8);
            }
        }
    }
    let p = t.poses()[0];
    let car = &t.agents()[0].vehicle().car;
    assert_eq!([p.x, p.y, p.h], [car.x, car.y, car.h]);
    assert!(p.x > c["initial"]["car"][0].as_f64().unwrap());
    let bytes = t.status()["scratch_bytes"].as_u64().unwrap();
    eprintln!("one-car live scratch={bytes}");
    assert!(bytes < 2 * 1024 * 1024, "scratch={bytes} wrapper={} movers={}", t.wrapper_retained_bytes(), NativeTraffic::r2_mover_reservation_bytes());
    drop(t);
    assert_eq!(ids.available(), 1023);
    assert!(ids.is_live(future.id()));
    drop(future);
    assert_eq!(ids.available(), 1024);
}
#[test]
fn blocked_body_resumes_same_candidate_without_reroll_and_pause_or_unready_is_inert() {
    let f = fixture();
    let c = source_case(&f);
    let (g, _receipt, ids) = setup();
    let mut t = NativeTraffic::new(&g, ids.clone(), Limits::default()).unwrap();
    let edges = [g.edges()[0].clone()];
    let mut game = Game::default();
    let draws = Cell::new(0);
    let mut random = || {
        let n = draws.get();
        draws.set(n + 1);
        c["random"][n].as_f64().unwrap()
    };
    let mut offscreen = |_, _| false;
    assert_eq!(
        t.initialize(
            &g,
            &Flat { ready: false },
            &mut frame(&game, &edges, &mut offscreen),
            &mut random,
            &mut |_| false
        )
        .unwrap()
        .held,
        Some(Held::Ground)
    );
    assert_eq!(draws.get(), 0);
    t.initialize(
        &g,
        &Flat { ready: true },
        &mut frame(&game, &edges, &mut offscreen),
        &mut random,
        &mut |_| false,
    )
    .unwrap();
    // Initial selection and the three route choices are already paid.
    assert_eq!(draws.get(), 6);
    let pending = t.status()["pending"].clone();
    assert_eq!(pending["gate"], "BodyNotReady");
    assert_eq!(pending["kind"], "hatch");
    assert_eq!(t.status()["initial_complete"], false);
    assert_eq!(ids.available(), 1024);
    for _ in 0..3 {
        t.step(
            &g,
            &Flat { ready: true },
            &mut frame(&game, &edges, &mut offscreen),
            &mut || panic!("constructor reroll"),
            &mut |_| false,
        )
        .unwrap();
    }
    assert_eq!(t.status()["pending"], pending);
    assert_eq!(t.status()["life_t"], 0.);
    assert_eq!(t.status()["spawn_t"], 0.);
    t.step(
        &g,
        &Flat { ready: true },
        &mut frame(&game, &edges, &mut offscreen),
        &mut random,
        &mut |_| true,
    )
    .unwrap();
    assert_eq!(draws.get(), c["spawnDraws"].as_u64().unwrap() as usize);
    assert!(t.status()["pending"].is_null());
    assert_eq!(t.poses().len(), 1);
    let pose = serde_json::to_value(t.poses()).unwrap();
    let status = t.status();
    game.paused = true;
    assert_eq!(
        t.step(
            &g,
            &Flat { ready: true },
            &mut frame(&game, &edges, &mut offscreen),
            &mut || panic!(),
            &mut |_| panic!()
        )
        .unwrap()
        .held,
        Some(Held::Paused)
    );
    assert_eq!(serde_json::to_value(t.poses()).unwrap(), pose);
    assert_eq!(t.status(), status);
    assert!(t.events().is_empty());
    game.paused = false;
    assert_eq!(
        t.step(
            &g,
            &Flat { ready: false },
            &mut frame(&game, &edges, &mut offscreen),
            &mut || panic!(),
            &mut |_| panic!()
        )
        .unwrap()
        .held,
        Some(Held::Ground)
    );
    assert_eq!(t.status(), status);
}
#[test]
fn unsupported_actual_ordinary_selection_stays_visible_pending_not_replaced_by_hatch() {
    let (g, _receipt, ids) = setup();
    let mut t = NativeTraffic::new(&g, ids.clone(), Limits::default()).unwrap();
    let edges = [g.edges()[0].clone()];
    let game = Game::default();
    let mut offscreen = |_, _| false;
    // Lane, bike, station, three route choices, no courier box.
    let numbers = [0.02, 0.9, 0.75, 0.29, 0.999999999, 0.11, 0.9];
    let mut n = 0;
    let mut random = || {
        let x = numbers[n];
        n += 1;
        x
    };
    t.initialize(
        &g,
        &Flat { ready: true },
        &mut frame(&game, &edges, &mut offscreen),
        &mut random,
        &mut |_| panic!("unsupported class must gate before body query"),
    )
    .unwrap();
    assert_eq!(n, numbers.len());
    assert_eq!(t.status()["pending"]["kind"], "bike");
    assert_eq!(t.status()["pending"]["gate"], "UnsupportedProfile");
    assert_eq!(t.status()["remaining_attempts"], 1);
    assert!(t.poses().is_empty());
    assert_eq!(ids.available(), 1024);
    t.step(
        &g,
        &Flat { ready: true },
        &mut frame(&game, &edges, &mut offscreen),
        &mut || panic!("unavailable constructor must not reroll"),
        &mut |_| true,
    )
    .unwrap();
    assert_eq!(t.status()["pending"]["kind"], "bike");
    assert_eq!(t.status()["initial_complete"], false);
}
#[test]
fn known_foreground_player_and_car_are_real_obstacles_and_surplus_retires_shared_ids() {
    let f = fixture();
    let c = source_case(&f);
    let (g, _receipt, ids) = setup();
    let edges = [g.edges()[0].clone()];
    let world = Flat { ready: true };
    let mut baseline = None;
    for mode in [0, 1, 2] {
        let mut t = NativeTraffic::new(&g, ids.clone(), Limits::default()).unwrap();
        let mut game = Game::default();
        let mut n = 0;
        let mut random = || {
            let x = c["random"][n].as_f64().unwrap();
            n += 1;
            x
        };
        let mut offscreen = |_, _| false;
        t.initialize(
            &g,
            &world,
            &mut frame(&game, &edges, &mut offscreen),
            &mut random,
            &mut |_| true,
        )
        .unwrap();
        let p = t.poses()[0];
        if mode == 1 {
            game.walker.x = p.x + 5.;
            game.walker.y = p.y;
            game.walker_support.height = Some(0.);
        }
        if mode == 2 {
            game.car.x = p.x + 6.;
            game.car.y = p.y;
            game.car.h = p.h;
            game.driving = true;
            game.car_support.height = Some(0.);
        }
        for _ in 0..16 {
            t.step(
                &g,
                &world,
                &mut frame(&game, &edges, &mut offscreen),
                &mut random,
                &mut |_| true,
            )
            .unwrap();
        }
        if mode == 0 {
            baseline = Some(t.agents()[0].speed());
        } else {
            assert!(
                t.agents()[0].speed() < baseline.unwrap(),
                "actual foreground obstacle was ignored"
            );
        }
        let id = t.poses()[0].id;
        assert!(ids.is_live(id));
        let mut offscreen = |_, _| true;
        for _ in 0..40 {
            let mut input = frame(&game, &edges, &mut offscreen);
            input.density.quiet = true;
            let receipt = t
                .step(&g, &world, &mut input, &mut random, &mut |_| true)
                .unwrap();
            if receipt.recycled > 0 {
                assert!(matches!(
                    t.events().last(),
                    Some(Event::Recycled {
                        reason: Recycle::Surplus,
                        ..
                    })
                ));
                break;
            }
        }
        assert!(!ids.is_live(id));
        assert!(t.poses().is_empty());
        assert!(t.fault().is_none());
    }
}

#[test]
fn resource_failure_latches_without_retry_or_silent_obstacle_cut() {
    let f = fixture();
    let c = source_case(&f);
    let (g, _receipt, ids) = setup();
    let edges = [g.edges()[0].clone()];
    let mut t = NativeTraffic::new(
        &g,
        ids,
        Limits {
            circles: 4,
            ..Default::default()
        },
    )
    .unwrap();
    let game = Game::default();
    let mut offscreen = |_, _| false;
    let mut n = 0;
    let mut random = || {
        let value = c["random"][n].as_f64().unwrap();
        n += 1;
        value
    };
    t.initialize(
        &g,
        &Flat { ready: true },
        &mut frame(&game, &edges, &mut offscreen),
        &mut random,
        &mut |_| true,
    )
    .unwrap();
    let before = serde_json::to_value(t.poses()).unwrap();
    let error = t
        .step(
            &g,
            &Flat { ready: true },
            &mut frame(&game, &edges, &mut offscreen),
            &mut || panic!("snapshot must fail before controller RNG"),
            &mut |_| true,
        )
        .unwrap_err();
    assert_eq!(
        error,
        sop_core::network::NetworkError::Limit("native traffic circles")
    );
    assert_eq!(t.fault(), Some(error));
    assert_eq!(serde_json::to_value(t.poses()).unwrap(), before);
    assert_eq!(
        t.step(
            &g,
            &Flat { ready: true },
            &mut frame(&game, &edges, &mut offscreen),
            &mut || panic!("latched retry"),
            &mut |_| panic!()
        )
        .unwrap_err(),
        error
    );
}

#[test]
fn missing_selected_ground_retains_exact_candidate_until_real_readiness() {
    struct Partial {
        loaded: Cell<bool>,
    }
    impl Ground for Partial {
        fn ready(&self, x: f64, _: f64) -> bool {
            x < 20. || self.loaded.get()
        }
        fn height(&self, _: f64, _: f64) -> f64 {
            0.
        }
        fn solid(&self, _: f64, _: f64) -> bool {
            false
        }
    }
    let f = fixture();
    let c = source_case(&f);
    let (g, _receipt, ids) = setup();
    let edges = [g.edges()[0].clone()];
    let mut t = NativeTraffic::new(&g, ids, Limits::default()).unwrap();
    let game = Game::default();
    let world = Partial {
        loaded: Cell::new(false),
    };
    let mut n = 0;
    let mut random = || {
        let value = c["random"][n].as_f64().unwrap();
        n += 1;
        value
    };
    let mut offscreen = |_, _| false;
    t.initialize(
        &g,
        &world,
        &mut frame(&game, &edges, &mut offscreen),
        &mut random,
        &mut |_| panic!("unknown ground is not an admitted constructor"),
    )
    .unwrap();
    let selected = t.status()["pending"].clone();
    assert_eq!(selected["gate"], "Ground");
    assert_eq!(selected["station"], 73.);
    t.step(
        &g,
        &world,
        &mut frame(&game, &edges, &mut offscreen),
        &mut || panic!("missing ground reroll"),
        &mut |_| panic!(),
    )
    .unwrap();
    assert_eq!(t.status()["pending"], selected);
    world.loaded.set(true);
    t.step(
        &g,
        &world,
        &mut frame(&game, &edges, &mut offscreen),
        &mut random,
        &mut |_| true,
    )
    .unwrap();
    assert_eq!(n, c["spawnDraws"].as_u64().unwrap() as usize);
    assert_eq!(t.poses()[0].x, 73.);
    assert!(t.status()["pending"].is_null());
}

#[test]
fn one_source_sampler_serves_success_and_exhaustion_in_the_same_batch() {
    let (g, _receipt, ids) = setup();
    let mut t = NativeTraffic::new(&g, ids, Limits::default()).unwrap();
    let game = Game::default();
    let mut offscreen = |_, _| false;
    let mut input = frame(&game, &[], &mut offscreen);
    let mut queries = 0;
    let mut query = || {
        queries += 1;
        Ok(vec![g.edges()[0].clone()])
    };
    input.edges = Candidates::Query(&mut query);
    input.density.graphics *= 4.;
    let mut draws = 0;
    let receipt = t.initialize(&g, &Flat { ready: true }, &mut input, &mut || {
        draws += 1;
        0.5
    }, &mut |_| true).unwrap();
    assert_eq!(queries, 1);
    assert_eq!(receipt.spawned, 1);
    // Each further attempt exhausts forty occupied stations, with at
    // least the edge, vehicle type and station draws for every probe.
    assert!(draws > 3 * 40 * 3);
    assert!(t.initial_complete());
}

#[test]
fn ordered_candidate_query_runs_only_for_an_actual_new_sampler() {
    let f = fixture();
    let c = source_case(&f);
    let (g, _receipt, ids) = setup();
    let edges = [g.edges()[0].clone(), g.edges()[1].clone()];
    let game = Game::default();
    let world = Flat { ready: true };
    let mut t = NativeTraffic::new(&g, ids, Limits::default()).unwrap();
    let queries = Cell::new(0);
    let mut query = || {
        queries.set(queries.get() + 1);
        Ok(edges.to_vec())
    };
    let mut offscreen = |_, _| false;
    let mut n = 0;
    let mut random = || {
        let value = c["random"][n].as_f64().unwrap_or(0.5);
        n += 1;
        value
    };
    let mut input = frame(&game, &edges, &mut offscreen);
    input.edges = Candidates::Query(&mut query);
    input.density.graphics *= 2.;
    t.initialize(&g, &world, &mut input, &mut random, &mut |_| false)
        .unwrap();
    assert_eq!(queries.get(), 1);
    assert_eq!(t.status()["remaining_attempts"], 2);
    for _ in 0..60 {
        t.step(
            &g,
            &world,
            &mut input,
            &mut || panic!("blocked constructor reroll"),
            &mut |_| false,
        )
        .unwrap();
    }
    assert_eq!(
        queries.get(),
        1,
        "pending body queried candidates every step"
    );
    t.step(&g, &world, &mut input, &mut random, &mut |_| true)
        .unwrap();
    assert_eq!(
        queries.get(),
        2,
        "resumed batch did not obtain fresh ordered candidates for its remaining attempt"
    );
    assert_eq!(t.status()["initial_complete"], true);
    for _ in 0..16 {
        t.step(&g, &world, &mut input, &mut random, &mut |_| true)
            .unwrap();
    }
    assert_eq!(
        queries.get(),
        2,
        "movement-only frames rebuilt the candidate list"
    );
}

#[test]
fn unavailable_candidate_query_is_a_latched_error_not_an_empty_road() {
    let (g, _receipt, ids) = setup();
    let mut t = NativeTraffic::new(&g, ids, Limits::default()).unwrap();
    let game = Game::default();
    let mut offscreen = |_, _| false;
    let error = sop_core::network::NetworkError::Invalid("missing actual graph receipt");
    let mut query = || Err(error);
    let mut input = frame(&game, &[], &mut offscreen);
    input.edges = Candidates::Query(&mut query);
    assert_eq!(
        t.initialize(
            &g,
            &Flat { ready: true },
            &mut input,
            &mut || panic!("missing graph used RNG"),
            &mut |_| panic!()
        )
        .unwrap_err(),
        error
    );
    assert_eq!(t.fault(), Some(error));
    assert!(t.agents().is_empty());
}

#[test]
fn one_ground_held_actor_keeps_identity_route_timers_and_zero_snapshot_while_another_moves() {
    struct Boundary {
        limited: Cell<bool>,
        ready_calls: Cell<usize>,
    }
    impl Ground for Boundary {
        fn ready(&self, x: f64, _: f64) -> bool {
            self.ready_calls.set(self.ready_calls.get() + 1);
            !self.limited.get() || x < 77.
        }
        fn height(&self, _: f64, _: f64) -> f64 {
            0.
        }
        fn solid(&self, _: f64, _: f64) -> bool {
            false
        }
    }
    let f = fixture();
    let c = source_case(&f);
    let (g, _receipt, ids) = setup();
    let edges = [g.edges()[0].clone(), g.edges()[1].clone()];
    let mut t = NativeTraffic::new(&g, ids.clone(), Limits::default()).unwrap();
    let game = Game::default();
    let world = Boundary {
        limited: Cell::new(false),
        ready_calls: Cell::new(0),
    };
    let unseen = Cell::new(false);
    let mut offscreen = |_, _| unseen.get();
    let mut n = 0;
    let mut random = || {
        let value = c["random"][n].as_f64().unwrap_or(0.5);
        n += 1;
        value
    };
    let mut input = frame(&game, &edges, &mut offscreen);
    input.density.graphics *= 2.;
    t.initialize(&g, &world, &mut input, &mut random, &mut |_| true)
        .unwrap();
    assert_eq!(t.agents().len(), 2);
    t.step(&g, &world, &mut input, &mut random, &mut |_| true)
        .unwrap();
    let id = t.agents()[0].vehicle().id();
    let route = t.agents()[0].route().station();
    let mut expected = serde_json::to_value(t.agents()[0].source_state()).unwrap();
    expected["speed"] = serde_json::json!(0.);
    assert!(t.poses()[0].vx > 0.);
    let position = [t.poses()[0].x, t.poses()[0].y];
    let retained_transform = t.poses()[0].transform.render_matrix_f64();
    let other = t.poses()[1];
    world.limited.set(true);
    for _ in 0..16 {
        t.step(
            &g,
            &world,
            &mut input,
            &mut || panic!("readiness-held actor consumed route/controller RNG"),
            &mut |_| panic!(),
        )
        .unwrap();
    }
    assert_eq!(t.status()["held_count"], 1);
    assert_eq!(t.status()["held_reason"], "ground readiness");
    assert_eq!(t.status()["held_circles"], 3);
    assert_eq!(t.status()["held_snapshot_moving"], 0);
    assert_eq!(t.poses()[0].id, id);
    assert!(ids.is_live(id));
    assert_eq!([t.poses()[0].x, t.poses()[0].y], position);
    assert_eq!(
        t.poses()[0].transform.render_matrix_f64(),
        retained_transform
    );
    assert_eq!(t.poses()[0].vx, 0.);
    assert_eq!(t.poses()[0].vy, 0.);
    assert!(t.poses()[0].braking);
    assert_eq!(t.agents()[0].route().station(), route);
    assert_eq!(
        serde_json::to_value(t.agents()[0].source_state()).unwrap(),
        expected
    );
    assert!(
        t.poses()[1].x > other.x,
        "ready actor was frozen with its cohort"
    );
    assert!(t.fault().is_none());
    // Native ground holds have no release qualification: even a quiet/surplus
    // life round may retire a ready car, but must retain the unavailable actor.
    unseen.set(true);
    input.density.quiet = true;
    for _ in 0..40 {
        t.step(&g, &world, &mut input, &mut random, &mut |_| true)
            .unwrap();
    }
    assert_eq!(t.poses().len(), 1);
    assert_eq!(t.poses()[0].id, id);
    assert!(ids.is_live(id));
    assert_eq!(t.agents()[0].route().station(), route);
    assert_eq!(
        serde_json::to_value(t.agents()[0].source_state()).unwrap(),
        expected
    );
    input.density.quiet = false;
    world.limited.set(false);
    t.step(&g, &world, &mut input, &mut random, &mut |_| true)
        .unwrap();
    assert_eq!(t.status()["held_count"], 0);
    assert!(t.status()["held_reason"].is_null());
    assert_eq!(t.poses()[0].id, id);
    assert!(t.poses()[0].x > position[0]);
    assert!(t.agents()[0].speed() > 0.);
}
#[test]
fn final_settling_mover_is_in_both_hash_groups_but_body_keys_are_unique() {
    let f = fixture();
    let c = source_case(&f);
    let (g, _receipt, ids) = setup();
    let edges = [g.edges()[0].clone()];
    let mut traffic = NativeTraffic::new(&g, ids, Limits::default()).unwrap();
    let game = Game::default();
    let mut n = 0;
    let mut random = || {
        let value = c["random"][n].as_f64().unwrap_or(0.5);
        n += 1;
        value
    };
    let mut offscreen = |_, _| false;
    traffic
        .initialize(
            &g,
            &Flat { ready: true },
            &mut frame(&game, &edges, &mut offscreen),
            &mut random,
            &mut |_| true,
        )
        .unwrap();
    let id = traffic.agents()[0].vehicle().id();
    let mut vehicle = traffic.take_for_shunt(id).unwrap();
    vehicle.car.vx = 0.;
    vehicle.car.vy = 0.;
    vehicle.car.w = 0.;
    let external = ExternalBody::from_vehicle(&vehicle, true, false).unwrap();
    let mut input = frame(&game, &edges, &mut offscreen);
    input.density.quiet = true;
    traffic
        .step_with_external(
            &g,
            &Flat { ready: true },
            &mut input,
            [external],
            &mut random,
            &mut |_| true,
        )
        .unwrap();
    let p = [vehicle.car.x, vehicle.car.y];
    let mut keys = Vec::new();
    traffic
        .frozen_cars_near(p, 8., &mut |key| {
            keys.push(key);
            Ok(())
        })
        .unwrap();
    assert_eq!(
        keys.iter().filter(|&&key| key == BodyKey::City(id)).count(),
        1
    );
    let mut circles = Vec::new();
    traffic
        .frozen_resting_circles(p, 8., &mut |key, point, radius| {
            circles.push((key, point, radius));
            Ok(())
        })
        .unwrap();
    assert_eq!(
        circles
            .iter()
            .filter(|(key, _, _)| *key == BodyKey::City(id))
            .count(),
        3
    );
    assert_eq!(
        traffic.status()["circles"],
        10,
        "three mover + three resting + foreground + walker circles"
    );
}

#[test]
fn actual_cycle_candidate_resumes_with_real_kind_without_a_visual_person_slot() {
    use sop_core::{crowd::Wardrobe, driving::VehicleKind};
    let f: serde_json::Value = serde_json::from_slice(include_bytes!(
        "../../../tests/fixtures/cycle_admission.json"
    ))
    .unwrap();
    for case in f["cases"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|c| c["box"] == true && c["wardrobe"]["cold"] == 0 && c["wardrobe"]["warm"] == 0.4)
        .take(4)
    {
        let mut graph = DriveGraph::default();
        let _batch = graph
            .add_batch(serde_json::from_value(f["raws"].clone()).unwrap())
            .unwrap();
        let ids = CityIds::new(graph.budget(), 1024).unwrap();
        let mut t = NativeTraffic::new(&graph, ids.clone(), Limits::default()).unwrap();
        let edges = [graph.edges()[0].clone()];
        let game = Game::default();
        let world = Flat { ready: true };
        let draws = Cell::new(0);
        let mut r = || {
            let i = draws.get();
            draws.set(i + 1);
            case["random"][i].as_f64().unwrap_or(0.5)
        };
        let mut offscreen = |_, _| false;
        let mut input = frame(&game, &edges, &mut offscreen);
        t.initialize(&graph, &world, &mut input, &mut r, &mut |_| {
            panic!("cycle passed legacy class gate")
        })
        .unwrap();
        assert_eq!(t.status()["pending"]["gate"], "UnsupportedProfile");
        let selected = t.status()["pending"].clone();
        let existing:Vec<_>=(0..7).map(|i|{
            let car=sop_core::driving::Car::from_two_wheel(sop_core::two_wheel::Kind::Bike,1000.+i as f64*16.,0.,0.).unwrap();
            let mut support=sop_core::support::Support::default();support.track(&world,car.x,car.y);
            // Restore admits an empty, fresh cycle; mounting is a later action.
            let mut vehicle=sop_core::traffic::CityVehicle::from_restored_cycle(graph.budget(),&ids,car,support,"#112233").unwrap();
            vehicle.car.seat_cycle(sop_core::crowd::Look::SOURCE_SELF).unwrap();vehicle
        }).collect();
        let external:Vec<_>=existing.iter().map(|v|ExternalBody::from_vehicle(v,false,false).unwrap()).collect();
        let before = draws.get();
        let admission = VehicleAdmission {
            wardrobe: Wardrobe::default(),
            spare_ejections: 0,
        };
        let receipt = t
            .step_with_vehicles(
                &graph,
                &world,
                &mut input,
                external.iter().copied(),
                &[],
                &mut r,
                admission,
                &mut |_| false,
            )
            .unwrap();
        assert!(receipt.updated);
        assert_eq!(draws.get(), before);
        assert_eq!(t.status()["pending"]["station"], selected["station"]);
        assert_eq!(ids.available(), 1017);
        // Logical admission never borrows a future civilian or visual slot.
        assert_eq!(admission.spare_ejections,0);
        let mut need = None;
        t.step_with_vehicles(
            &graph,
            &world,
            &mut input,
            external.iter().copied(),
            &[],
            &mut r,
            admission,
            &mut |n| {
                need = Some(n);
                true
            },
        )
        .unwrap();
        t.advance_cycle_presentation(1. / 60.).unwrap();
        t.refresh_poses(&world).unwrap();
        assert_eq!(t.poses().len(), 0);
        assert_eq!(t.cycle_poses().len(), 1);
        let p = t.cycle_poses()[0];
        assert!(matches!(need.unwrap().kind,VehicleKind::TwoWheel(k)if k==p.kind));
        assert_eq!(p.courier, need.unwrap().courier.map(Into::into));
        assert!(p.rider.is_some() && p.ride.is_some());
        assert_eq!(ids.available(), 1016);
        let id = p.id;
        t.step_with_vehicles(
            &graph,
            &world,
            &mut input,
            external.iter().copied(),
            &[],
            &mut r,
            admission,
            &mut |_| true,
        )
        .unwrap();
        t.refresh_poses(&world).unwrap();
        assert_eq!(t.honk_origins().len(), 0);
        assert_eq!(t.cycle_honk_origins().len(), 1);
        assert_eq!(t.cycle_honk_origins()[0].id, id);
        assert_eq!(t.cycle_honk_origins()[0].kind, p.kind);
        let v = t.take_for_shunt(id).unwrap();
        assert_eq!(v.id(), id);
        assert!(v.car.four_wheel().is_none());
        t.refresh_poses(&world).unwrap();
        assert_eq!(t.cycle_poses().len(), 0);
        assert_eq!(ids.available(), 1016);
        drop(v);
        assert_eq!(ids.available(), 1017);
    }
}

#[test]
fn actual_rail_snapshot_is_bounded_atomic_and_never_uses_city_ids(){
    use sop_core::{traffic::{Obstacle,ObstacleKind},trams::Ride};
    let (graph,_batch,ids)=setup();let baseline=graph.budget().usage().bytes;let mut traffic=NativeTraffic::new(&graph,ids.clone(),Default::default()).unwrap();let world=Flat{ready:true};let mut game=Game::default();game.refresh_support(&world);
    let obstacles=std::array::from_fn::<_,21,_>(|i|Obstacle{x:i as f64,y:0.,z:None,r:1.25,vx:5.,vy:0.,kind:ObstacleKind::Tram,car_key:None,piece_key:None});
    assert!(traffic.set_trams(&obstacles,&Ride::default()).is_err());
    let before=graph.budget().usage().bytes;
    let bank_bytes = sop_core::trams::MAX_TRAMS * (
        21 * std::mem::size_of::<Obstacle>()
        + std::mem::size_of::<sop_core::traffic::rail_crossing::left_turn::Course>()
    );
    traffic.prepare_trams(graph.budget()).unwrap();
    assert_eq!(graph.budget().usage().bytes,before+bank_bytes);
    traffic.prepare_trams(graph.budget()).unwrap();
    assert_eq!(graph.budget().usage().bytes,before+bank_bytes);
    let free=ids.available();
    traffic.set_trams(&obstacles,&Ride::default()).unwrap();
    // A cold/menu candidate cannot borrow the already-paid live snapshot bank.
    let mut candidate=NativeTraffic::new(&graph,ids.clone(),Default::default()).unwrap();
    let candidate_before=graph.budget().usage().bytes;
    let block=graph.budget().reserve_memory(graph.budget().limits().bytes-candidate_before).unwrap();
    assert!(candidate.prepare_trams(graph.budget()).is_err());
    assert!(candidate.set_trams(&obstacles,&Ride::default()).is_err());
    assert_eq!(graph.budget().usage().bytes,graph.budget().limits().bytes);
    drop(block);
    assert_eq!(graph.budget().usage().bytes,candidate_before);
    candidate.prepare_trams(graph.budget()).unwrap();
    assert_eq!(graph.budget().usage().bytes,candidate_before+bank_bytes);
    let complete=vec![obstacles[0];sop_core::trams::MAX_TRAMS*21];
    candidate.set_trams(&complete,&Ride::default()).unwrap();
    assert!(candidate.set_trams(&vec![obstacles[0];complete.len()+21],&Ride::default()).is_err());
    assert_eq!(ids.available(),free);
    drop(candidate);
    assert_eq!(graph.budget().usage().bytes,before+bank_bytes);
    // Only the genuine local 21-circle source snapshot enters the local solver.

    let mut invalid=obstacles;invalid[20].x=f64::NAN;assert!(traffic.set_trams(&invalid,&Ride::default()).is_err());assert!(traffic.set_trams(&obstacles[..20],&Ride::default()).is_err());
    let mut off=|_,_|false;let mut f=frame(&game,&[],&mut off);f.density.quiet=true;traffic.initialize(&graph,&world,&mut f,&mut||panic!("zero density has no constructor"),&mut|_|true).unwrap();
    traffic.step(&graph,&world,&mut f,&mut||panic!("snapshot consumes no RNG"),&mut|_|true).unwrap();
    let mut seen=Vec::new();traffic.frozen_obstacles([10.,0.],50.,&mut|o|{if o.kind==ObstacleKind::Tram{seen.push(o);}Ok(())}).unwrap();assert_eq!(seen.len(),21);assert_eq!(seen.iter().map(|o|o.x).collect::<Vec<_>>(),(0..21).map(f64::from).collect::<Vec<_>>());assert!(seen.iter().all(|o|o.z.is_none()&&o.car_key.is_none()&&o.piece_key.is_none()));assert_eq!(ids.available(),free);
    drop(traffic);assert_eq!(graph.budget().usage().bytes,baseline);
}
