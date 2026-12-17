// Actual scheduler/UI/Physical/Flee/Wallet pipeline on explicit toy native
// ground. No native admission, real map/asset readiness or GPU claim.
use crate::{native_crowd, native_mission_dialog, native_mission_fetch, native_mission_host,
    native_mission_passenger, native_mission_progress, native_mission_runtime, native_motion, navigation, saves};
use native_mission_passenger::{ActualCar, RenderReady};
use native_mission_runtime::{CargoLookup, Context, NativeMissionRuntime, RuntimeEvent};
use native_motion::Key;
use sop_app::persistence::preferences::Lang;
use sop_core::{
    city_identity::CityIds,
    crowd::{Person, Wardrobe},
    driving::{Car, Controls},
    money::Wallet,
    network::{RawStreetEdge, WalkGraph},
    play::{Game, Ground},
    random::SessionRandom,
    taxi_mission::{self as tm, Error, Place, Places, Progress, State, Vehicle},
    vehicle::{self, FourWheelClass},
};
use std::sync::Arc;
struct CarryPictures {
    on: std::rc::Rc<std::cell::Cell<bool>>,
    calls: usize,
}
impl native_mission_runtime::CarryReady for CarryPictures {
    fn preflight(
        &mut self,
        colour: sop_core::driving::cycle::bags::BagColour,
    ) -> Result<(), Error> {
        assert_eq!(colour, sop_core::driving::cycle::bags::BagColour::Parcel);
        self.calls += 1;
        if self.on.get() {
            Ok(())
        } else {
            Err(Error::Unready(
                "explicit test orange pictures/drop consumer unavailable",
            ))
        }
    }
}
fn courier_receipt(
    runtime: &mut NativeMissionRuntime,
    projection: &mut native_mission_progress::State,
) -> Vec<RuntimeEvent> {
    let receipt = runtime.receipt().unwrap();
    let actual = receipt.events().to_vec();
    assert_eq!(
        projection.observe(&receipt).unwrap(),
        native_mission_progress::Observed::Applied
    );
    assert_eq!(
        projection.observe(&receipt).unwrap(),
        native_mission_progress::Observed::Duplicate
    );
    native_mission_host::observe(runtime, projection).unwrap();
    actual
}

#[test]
fn classic_courier_actual_shared_carry_receipts_reward_save_reset_and_unready_pictures() {
    run_classic_courier_actual(false, false);
}
#[test]
fn classic_courier_ordinary_giveup_clears_same_carry_without_failed_or_reward() {
    run_classic_courier_actual(true, false);
}

#[test]
fn tour_meeting_cache_uses_real_graph_one_source_person_and_releases_budget_on_stop() {
    use native_mission_runtime::{Courier, CourierMode, Foot, TourResources};
    let index=Arc::new(sop_world::MapIndex::decode(br#"{"format":2,"area":"fixture","built":"tour","size":[2000,2000],"origin":[1000,1000],"tile":2000,"cols":1,"rows":1,"tiles":[[0,0,0]],"terrain":{"n":2,"step":2000}}"#).unwrap());
    let coverage = sop_world::streaming::Coverage::new(&index);
    let mut nav = navigation::Navigation::default();
    nav.reconcile_metadata(index, 1, &[sop_world::streaming::TileId(0, 0)])
        .unwrap();
    let work = nav.next_metadata_work().unwrap().unwrap();
    let raw=serde_json::to_vec(&serde_json::json!({"i":0,"j":0,"box":[-1000,-1000,1000,1000],
        "drive":[{"id":"road","u":"a","v":"b","hw":"residential","width":8,"pts":[[-900,0],[900,0]]}],
        "walk":[{"id":"walk","u":"a","v":"b","hw":"footway","width":2,"pts":[[150,0],[250,0]]}]})).unwrap();
    assert_eq!(
        nav.complete_metadata(work.prepare(raw)).unwrap(),
        navigation::MetadataCompletion::Installed
    );
    let points = |rows: &[(&str, f64, f64)]| {
        Places::new(
            rows.iter()
                .map(|&(name, x, y)| Place {
                    name: name.into(),
                    x,
                    y,
                })
                .collect(),
        )
        .unwrap()
    };
    let places = points(&[("pickup", 200., 30.), ("other", 800., 0.)]);
    let sights = points(&[
        ("first", 500., 0.),
        ("second", 800., 0.),
        ("third", 200., 300.),
    ]);
    let ids = CityIds::new(nav.walk.budget(), 32).unwrap();
    let mut crowd =
        native_crowd::NativeCrowd::new_with_capacity(&nav.walk, ids.clone(), 0, 8).unwrap();
    crowd.sync_graph(&nav.walk, nav.revision()).unwrap();
    let mut game = Game::default();
    game.driving = true;
    game.car.x = 0.;
    game.car.y = 0.;
    let mut ready = Ready(true);
    let mut rng = || 0.;
    let mut lookup = Lookup {
        known: Key::Foreground,
        missing: false,
        calls: 0,
    };
    let mut carry = CarryPictures {
        on: std::rc::Rc::new(std::cell::Cell::new(true)),
        calls: 0,
    };
    let mut carried = sop_core::driving::cycle::bags::Carried::default();
    let mut wallet = Wallet::default();
    let seed = saves::mission::Seed::fresh();
    let mut runtime =
        NativeMissionRuntime::new_with_activities(8, seed.progress(), Some(0.), Some(0.), Lang::En)
            .unwrap();
    let mut projection =
        native_mission_progress::State::new_with_activities(seed, runtime.scope().clone());
    let mut action = |r: &mut NativeMissionRuntime,
                      projection: &mut native_mission_progress::State,
                      g: &Game,
                      key: Option<tm::Key>,
                      stop: bool| {
        let mut c = Context {
            epoch: 8,
            ground: &World,
            graph: &nav.walk,
            crowd: &mut crowd,
            me: [g.car.x, g.car.y],
            car: Some(ActualCar {
                key: Key::Foreground,
                car: &g.car,
            }),
            vehicle: None,
            busy: false,
            allowed: true,
            wardrobe: Wardrobe::default(),
            random: &mut rng,
            render: &mut ready,
            protected_ejections: Ok(0),
            places: &places,
            cargo: &mut lookup,
        };
        let mut courier = Courier {
            carried: &mut carried,
            ready: &mut carry,
            mode: CourierMode::Classic,
            pubs_standing: 0.,
        };
        let foot = Foot {
            navigation: &nav,
            coverage: &coverage,
            game: g,
        };
        let tour = TourResources { sights: &sights };
        if stop {
            r.stop_with_activities(&mut c, &mut courier, foot, tour)
                .unwrap();
        } else if let Some(key) = key {
            r.key_with_activities(key, &mut c, &mut courier, foot, tour)
                .unwrap();
        } else {
            r.update_with_activities(1. / 60., &mut c, &mut wallet, &mut courier, foot, tour)
                .unwrap();
        }
        courier_receipt(r, projection);
    };
    action(
        &mut runtime,
        &mut projection,
        &game,
        Some(tm::Key::J),
        false,
    );
    action(
        &mut runtime,
        &mut projection,
        &game,
        Some(tm::Key::K),
        false,
    );
    assert_eq!(runtime.plan().unwrap().family(), tm::Family::Tour);
    action(
        &mut runtime,
        &mut projection,
        &game,
        Some(tm::Key::J),
        false,
    );
    for key in [
        native_mission_dialog::Key::E,
        native_mission_dialog::Key::Enter,
    ] {
        runtime.handle_dialog(8, key).unwrap();
        native_mission_host::observe(&mut runtime, &mut projection).unwrap();
    }
    game.car.x = 150.;
    action(&mut runtime, &mut projection, &game, None, false);
    action(&mut runtime, &mut projection, &game, None, false);
    let s = runtime.status();
    assert!(s["tour"]["meeting"].is_array());
    assert_ne!(s["tour"]["meeting"], serde_json::json!([200., 30.]));
    assert_eq!(s["passenger"]["spawned"], 1);
    let person = s["passenger"]["pickup_person"].clone();
    assert!(!person.is_null());
    let bytes = nav.walk.budget().usage().bytes;
    action(&mut runtime, &mut projection, &game, None, true);
    drop(action);
    assert_eq!(runtime.status()["state"], "idle");
    assert_eq!(runtime.status()["tour"]["meeting"], serde_json::Value::Null);
    assert!(
        nav.walk.budget().usage().bytes + 16 * 1024 <= bytes,
        "Tour query charge must retire on source stop"
    );
    let retained = crowd
        .poses()
        .iter()
        .find(|p| serde_json::to_value(p.id).unwrap() == person)
        .unwrap();
    assert_eq!(retained.state, sop_core::crowd::State::Flee);
    assert_eq!(crowd.poses().len(), 1);
    assert_eq!(wallet.balance, 10000.);
    assert_eq!(runtime.tour_done(), Some(0.));
    assert_eq!(projection.tour_done(), Some(0.));
}
#[test]
fn foot_planning_missing_graph_retries_without_rng_fault_or_exchange_receipt() {
    use native_mission_runtime::{Courier, CourierMode, Foot};
    use sop_core::{driving::cycle::bags::Carried, play::View};
    let nav = navigation::Navigation::default();
    let index =
        sop_world::MapIndex::decode(include_bytes!("../../../tests/fixtures/ujezd/index.json"))
            .unwrap();
    let coverage = sop_world::streaming::Coverage::new(&index);
    let mut game = Game::default();
    game.driving = false;
    game.view = View::Eye;
    game.walker_support.level = Some(0);
    game.walker_support.height = Some(0.);
    let me = [game.walker.x, game.walker.y];
    assert!(coverage.at(me).is_some());
    let ids = CityIds::new(nav.walk.budget(), 32).unwrap();
    let mut crowd =
        native_crowd::NativeCrowd::new_with_capacity(&nav.walk, ids.clone(), 0, 8).unwrap();
    let draws = std::rc::Rc::new(std::cell::Cell::new(0));
    let count = draws.clone();
    let mut random = move || {
        count.set(count.get() + 1);
        0.
    };
    let mut npc = Ready(false);
    let mut cargo = Lookup {
        known: Key::Foreground,
        missing: true,
        calls: 0,
    };
    let places = places();
    let mut context = Context {
        epoch: 7,
        ground: &World,
        graph: &nav.walk,
        crowd: &mut crowd,
        me,
        car: None,
        vehicle: None,
        busy: false,
        allowed: true,
        wardrobe: Wardrobe::default(),
        random: &mut random,
        render: &mut npc,
        protected_ejections: Ok(0),
        places: &places,
        cargo: &mut cargo,
    };
    let seed = saves::mission::Seed::fresh();
    let mut runtime =
        NativeMissionRuntime::new_with_courier(7, seed.progress(), 0., Lang::En).unwrap();
    let mut projection =
        native_mission_progress::State::new_with_courier(seed, runtime.scope().clone()).unwrap();
    let available = std::rc::Rc::new(std::cell::Cell::new(true));
    let mut pictures = CarryPictures {
        on: available,
        calls: 0,
    };
    let mut carried = Carried::default();
    let mut courier = Courier {
        carried: &mut carried,
        ready: &mut pictures,
        mode: CourierMode::SourceFootEye,
        pubs_standing: 0.,
    };
    let foot = Foot {
        navigation: &nav,
        coverage: &coverage,
        game: &game,
    };
    assert!(
        !runtime
            .exchange_with_courier(&mut context, &mut courier, foot)
            .unwrap()
    );
    assert_eq!(runtime.sequence(), 0);
    assert!(runtime.receipt().is_none());
    for expected_sequence in 1..=2 {
        assert!(matches!(
            runtime.key_with_foot_courier(tm::Key::J, &mut context, &mut courier, foot),
            Err(Error::Unready(_))
        ));
        assert_eq!(runtime.snapshot().state, State::Idle);
        assert!(runtime.plan().is_none());
        assert!(
            runtime.fault().is_none(),
            "temporary readiness latched Core"
        );
        assert_eq!(draws.get(), 0, "missing graph consumed shared RNG");
        assert_eq!(runtime.sequence(), expected_sequence);
        courier_receipt(&mut runtime, &mut projection);
        assert!(
            !runtime
                .exchange_with_courier(&mut context, &mut courier, foot)
                .unwrap()
        );
        assert_eq!(runtime.sequence(), expected_sequence);
        assert!(
            runtime.receipt().is_none(),
            "false E replayed a preceding Core batch"
        );
    }
    // A genuine later classic request remains usable on the same controller;
    // missing foot data was neither a fallback nor a poisoned Source owner.
    courier.mode = CourierMode::Classic;
    assert!(
        runtime
            .key_with_foot_courier(tm::Key::J, &mut context, &mut courier, foot)
            .unwrap()
    );
    courier_receipt(&mut runtime, &mut projection);
    assert_eq!(runtime.snapshot().state, State::Offer);
    assert!(runtime.plan().unwrap().pedestrian().is_none());
    assert!(draws.get() > 0);
    let actual = runtime.progress();
    let expected = seed.progress();
    assert_eq!(
        (actual.done, actual.failed, actual.earned),
        (expected.done, expected.failed, expected.earned)
    );
    assert_eq!(runtime.courier_done(), Some(0.));
    assert_eq!(ids.available(), 32);
    assert!(courier.carried.back().is_none());
}
#[test]
fn unsolicited_courier_uses_regular_acceptance_handoff_and_rewards() {
    run_classic_courier_actual(false, true);
}
fn run_classic_courier_actual(give_up: bool, unsolicited: bool) {
    use native_mission_runtime::{Courier, CourierMode};
    use sop_core::driving::cycle::bags::{BagColour, Bags, Carried};
    let (graph, _batch) = setup();
    let ids = CityIds::new(graph.budget(), 32).unwrap();
    let mut crowd =
        native_crowd::NativeCrowd::new_with_capacity(&graph, ids.clone(), 0, 8).unwrap();
    let places = places();
    let draws = std::cell::Cell::new(0);
    let mut random = || { draws.set(draws.get()+1); 0. };
    let mut npc = Ready(false);
    struct Caller<'a>(&'a std::cell::Cell<bool>);
    impl CargoLookup for Caller<'_> {
        fn offer_busy(&self) -> Option<bool> { Some(self.0.get()) }
        fn burnt(&mut self, _: Key) -> Result<bool, Error> {
            Err(Error::Unready("no actual cargo body in this courier fixture"))
        }
    }
    let busy_flag = std::cell::Cell::new(false);
    let mut cargo = Caller(&busy_flag);
    let mut context = Context {
        epoch: 7,
        ground: &World,
        graph: &graph,
        crowd: &mut crowd,
        me: [0., 0.],
        car: None,
        vehicle: None,
        busy: false,
        allowed: true,
        wardrobe: Wardrobe::default(),
        random: &mut random,
        render: &mut npc,
        protected_ejections: Err(Error::Unready(
            "no actor ownership proof in this courier fixture",
        )),
        places: &places,
        cargo: &mut cargo,
    };
    let seed = saves::mission::Seed::fresh();
    let mut runtime = NativeMissionRuntime::new_with_courier(
        7,
        seed.progress(),
        seed.courier_done().unwrap(),
        Lang::En,
    )
    .unwrap();
    let mut projection =
        native_mission_progress::State::new_with_courier(seed, runtime.scope().clone()).unwrap();
    let mut carried = Carried::default();
    let available = std::rc::Rc::new(std::cell::Cell::new(false));
    let mut pictures = CarryPictures {
        on: available.clone(),
        calls: 0,
    };
    let mut courier = Courier {
        carried: &mut carried,
        ready: &mut pictures,
        mode: CourierMode::SourceFootEye,
        pubs_standing: 0.,
    };
    assert!(matches!(
        runtime.key_with_courier(tm::Key::J, &mut context, &mut courier),
        Err(Error::Unready("Source pedestrian Eye courier handoff"))
    ));
    courier_receipt(&mut runtime, &mut projection);
    assert!(runtime.fault().is_none());
    courier.mode = CourierMode::Classic;
    if unsolicited {
        let mut wallet = Wallet::default();
        // A passenger is not available for a foot exchange. Keep Eye so
        // a missed gate would try the unavailable foot planner before RNG.
        courier.mode = CourierMode::SourceFootEye;
        let mut eligible = 0.;
        let mut tick = |access: native_mission_host::Access| {
            let busy = access.busy(false);
            busy_flag.set(busy);
            context.busy = access.handoff_blocked(false);
            runtime.set_free_job_context(Some(projection.first_job()));
            runtime.update_with_courier(1./60., &mut context, &mut wallet, &mut courier).unwrap();
            courier_receipt(&mut runtime, &mut projection);
            if !busy { eligible += 1./60.; }
            if eligible <= 105. {
                assert_eq!(runtime.snapshot().state,State::Idle);
                assert_eq!(draws.get(),0);
                assert_eq!(runtime.pointer_card().is_some(), !busy);
                assert_eq!(runtime.rows().unwrap()[0].contains("look for work"), !busy);
            }
            eligible > 105.
        };
        use native_mission_host::Access;
        for i in 0..6299 {
            assert!(!tick(Access{bus:i<2100,ferry:(2100..4200).contains(&i),deciding:i>=4200,..Default::default()}));
        }
        assert!(!tick(Access{taxi_waiting:true,..Default::default()}));
        for i in 0..18 {
            assert!(!tick(Access{frozen:0.3-i as f64/60.,..Default::default()}));
        }
        let bus = Access{bus:true,..Default::default()};
        if !tick(bus) { assert!(tick(bus)); }
        context.busy = false;
        assert_eq!(draws.get(),2);
        assert_eq!(runtime.snapshot().state, State::Offer);
    } else {
        runtime.key_with_courier(tm::Key::J, &mut context, &mut courier).unwrap();
        courier_receipt(&mut runtime, &mut projection);
    }
    assert_eq!(runtime.status()["id"], "courier");
    courier.mode = CourierMode::SourceFootEye; // Existing private classic plan stays frozen.
    let from = [
        runtime.plan().unwrap().from().x,
        runtime.plan().unwrap().from().y,
    ];
    let to = [
        runtime.plan().unwrap().to().x,
        runtime.plan().unwrap().to().y,
    ];
    assert!(matches!(
        runtime.key_with_courier(tm::Key::J, &mut context, &mut courier),
        Err(Error::Unready(_))
    ));
    courier_receipt(&mut runtime, &mut projection);
    assert_eq!(runtime.snapshot().state, State::Offer);
    assert!(!runtime.dialog_active());
    assert!(courier.carried.back().is_none());
    assert_eq!(ids.available(), 32);
    available.set(true);
    runtime
        .key_with_courier(tm::Key::J, &mut context, &mut courier)
        .unwrap();
    courier_receipt(&mut runtime, &mut projection);
    assert_eq!(runtime.current_line().unwrap().who, "courier");
    for key in [
        native_mission_dialog::Key::E,
        native_mission_dialog::Key::Enter,
    ] {
        runtime.handle_dialog(7, key).unwrap();
        courier_receipt(&mut runtime, &mut projection);
    }
    available.set(false); // Actual accepted CPU ownership/timers survive GPU loss.
    let mut wallet = Wallet::default();
    runtime
        .update_with_courier(0.01, &mut context, &mut wallet, &mut courier)
        .unwrap();
    courier_receipt(&mut runtime, &mut projection);
    assert_eq!(runtime.target(), Some(from));
    let sequence = runtime.sequence();
    assert!(runtime.update(0.01, &mut context, &mut wallet).is_err());
    assert_eq!(
        runtime.sequence(),
        sequence,
        "legacy missing carry path mutated a live courier"
    );
    context.me = from;
    runtime
        .update_with_courier(0.01, &mut context, &mut wallet, &mut courier)
        .unwrap();
    let pickup = courier_receipt(&mut runtime, &mut projection);
    assert!(matches!(
        pickup.first(),
        Some(RuntimeEvent::Carry {
            carried: Some(BagColour::Parcel),
            ..
        })
    ));
    assert_eq!(courier.carried.back(), Some(BagColour::Parcel));
    assert_eq!(runtime.target(), Some(to));
    assert_eq!(runtime.demand(), Some(to));
    // Same real ground list/IDs: ordinary drop/take is not a second parcel ledger.
    let mut bags = Bags::new(graph.budget(), 128).unwrap();
    let bag = bags
        .put_down(courier.carried, from, 0., &mut |_, _| Ok(0.))
        .unwrap()
        .unwrap();
    assert_eq!(bags.near(from, 2.).unwrap().unwrap().0.id, bag);
    bags.take(bag, courier.carried).unwrap();
    if give_up {
        runtime
            .key_with_courier(tm::Key::J, &mut context, &mut courier)
            .unwrap();
        let warning = courier_receipt(&mut runtime, &mut projection);
        assert!(
            warning
                .iter()
                .any(|e| matches!(e, RuntimeEvent::Core(tm::Event::GiveUpWarning)))
        );
        runtime
            .key_with_courier(tm::Key::J, &mut context, &mut courier)
            .unwrap();
        let outcome = courier_receipt(&mut runtime, &mut projection);
        assert!(matches!(
            outcome.first(),
            Some(RuntimeEvent::Carry {
                carried: None,
                back: None,
                ..
            })
        ));
        assert!(
            outcome
                .iter()
                .any(|e| matches!(e, RuntimeEvent::Core(tm::Event::GaveUp)))
        );
        assert_eq!(runtime.snapshot().state, State::Idle);
        assert_eq!(projection.progress().failed, 0.);
        assert_eq!(projection.progress().earned, 0.);
        assert_eq!(projection.courier_done(), Some(0.));
        assert!(projection.capture().is_none());
        assert_eq!(wallet.balance, 10000.);
        assert!(courier.carried.back().is_none());
        assert_eq!(ids.available(), 32);
        return;
    }
    context.me = to;
    runtime
        .update_with_courier(0.01, &mut context, &mut wallet, &mut courier)
        .unwrap();
    let receipt = runtime.receipt().unwrap();
    let events = receipt.events();
    let last_carry = events
        .iter()
        .rposition(|e| matches!(e, RuntimeEvent::Carry { .. }))
        .unwrap();
    let earn = events
        .iter()
        .position(|e| matches!(e, RuntimeEvent::Earn { .. }))
        .unwrap();
    let done = events
        .iter()
        .position(|e| matches!(e, RuntimeEvent::Core(tm::Event::CourierDone { .. })))
        .unwrap();
    assert!(last_carry < earn && earn < done);
    let paid = match events[done] {
        RuntimeEvent::Core(tm::Event::CourierDone { paid, .. }) => paid,
        _ => unreachable!(),
    };
    courier_receipt(&mut runtime, &mut projection);
    assert_eq!(wallet.balance, 10000. + paid);
    assert_eq!(runtime.progress().done, 0.);
    assert_eq!(runtime.courier_done(), Some(1.));
    assert_eq!(projection.courier_done(), Some(1.));
    assert_eq!(projection.status().taxis, -2.);
    assert_eq!(projection.status().couriers, 4.);
    assert!(courier.carried.back().is_none());
    assert_eq!(ids.available(), 32);
    assert!(context.crowd.poses().is_empty());
    let fixture: serde_json::Value =
        serde_json::from_slice(include_bytes!("../../../tests/fixtures/fresh-save.json")).unwrap();
    let baseline =
        sop_app::persistence::decode(fixture["cases"][0]["expected_raw"].as_str().unwrap())
            .unwrap();
    let capture = projection.capture().unwrap();
    let saved = projection.capture().unwrap().patch(baseline).unwrap();
    let saved_seed = saves::mission::Seed::read(&saved).unwrap();
    assert_eq!(saved_seed.courier_done().unwrap(), 1.);
    assert_eq!(saved_seed.progress().done, 0.);
    assert_eq!(saved_seed.progress().earned, paid);
    runtime
        .stop_with_courier(&mut context, &mut courier)
        .unwrap();
    courier_receipt(&mut runtime, &mut projection);
    native_mission_host::rebind_after_stop(&mut runtime, &mut projection, 7, 8).unwrap();
    assert_eq!(
        format!("{capture:?}"),
        format!("{:?}", projection.capture().unwrap())
    );
    assert_eq!(runtime.courier_done(), Some(1.));
    // A real later import can narrow capability without inventing Courier0 or
    // re-creating the scheduler. Its unsupported raw counter stays unowned.
    let opaque = saved
        .patched([sop_app::persistence::SavePatch::from_raw(
            &["jobs", "done", "courier"],
            r#"{"future":"\ud800"}"#,
        )])
        .unwrap();
    let imported = saves::mission::Seed::read(&opaque).unwrap();
    assert!(imported.courier_done().is_err());
    let before_raw = opaque
        .field_raw(&["jobs", "done", "courier"])
        .unwrap()
        .unwrap()
        .get()
        .to_owned();
    runtime
        .replace_progress_with_courier_after_stop(8, 9, imported.progress(), None)
        .unwrap();
    let mut legacy = native_mission_progress::State::new(imported, runtime.scope().clone());
    assert_eq!(runtime.courier_done(), None);
    context.epoch = 9;
    runtime.stop(&mut context).unwrap();
    courier_receipt(&mut runtime, &mut legacy);
    assert!(legacy.capture().is_none());
    assert_eq!(wallet.balance, 10000. + paid);
    assert_eq!(
        opaque
            .field_raw(&["jobs", "done", "courier"])
            .unwrap()
            .unwrap()
            .get(),
        before_raw
    );
}
struct World;
impl Ground for World {
    fn height(&self, _: f64, _: f64) -> f64 {
        0.
    }
    fn solid(&self, _: f64, _: f64) -> bool {
        false
    }
}
struct Ready(bool);
impl RenderReady for Ready {
    fn preflight(&mut self) -> Result<(), Error> {
        if self.0 {
            Ok(())
        } else {
            Err(Error::Unready("explicit test figure bank unavailable"))
        }
    }
    fn person(&mut self, _: &Person) -> bool {
        self.0
    }
}
struct Lookup {
    known: Key,
    missing: bool,
    calls: usize,
}
impl CargoLookup for Lookup {
    fn burnt(&mut self, key: Key) -> Result<bool, Error> {
        self.calls += 1;
        if !self.missing && key == self.known {
            Ok(false)
        } else {
            Err(Error::Unready("actual cargo body unavailable"))
        }
    }
}
fn setup() -> (WalkGraph, sop_core::network::WalkBatch) {
    let f: serde_json::Value =
        serde_json::from_slice(include_bytes!("../../../tests/fixtures/crowd.json")).unwrap();
    let raw: Vec<RawStreetEdge> =
        serde_json::from_value(f["cases"][0]["definition"]["edges"].clone()).unwrap();
    let mut g = WalkGraph::default();
    let b = g.add_batch(raw).unwrap();
    (g, b)
}
fn places() -> Arc<Places> {
    Places::new(vec![
        Place {
            name: "CPU pickup".into(),
            x: 120.,
            y: 0.,
        },
        Place {
            name: "CPU dropoff".into(),
            x: 600.,
            y: 0.,
        },
    ])
    .unwrap()
}
fn events(r: &mut NativeMissionRuntime) -> Vec<RuntimeEvent> {
    let receipt = r.receipt().expect("one actual call receipt");
    let scope = receipt.scope().clone();
    let sequence = receipt.sequence();
    let events = receipt.events().to_vec();
    r.acknowledge(&scope, sequence).unwrap();
    events
}

#[test]
fn normal_controls_two_line_dialog_actual_flee_cargo_reward_and_receipt_order() {
    run_physical_pipeline(false);
}
#[test]
fn missing_real_cargo_is_a_fused_error_with_owned_receipt_and_no_fake_reward() {
    run_physical_pipeline(true);
}
fn run_physical_pipeline(missing_cargo: bool) {
    let (graph, _batch) = setup();
    let ids = CityIds::new(graph.budget(), 32).unwrap();
    let body_lease = ids.allocate().unwrap();
    let key = Key::City(body_lease.id());
    let mut crowd =
        native_crowd::NativeCrowd::new_with_capacity(&graph, ids.clone(), 0, 8).unwrap();
    crowd.sync_graph(&graph, 1).unwrap();
    let mut game = Game::default();
    game.driving = true;
    game.car = Car::from_profile(
        vehicle::profile(FourWheelClass::Taxi, Some("Schade|Avanta|1.5 T")).unwrap(),
        0.,
        0.,
        0.,
    )
    .unwrap();
    let world = World;
    let places = places();
    let mut ready = Ready(true);
    let mut rng = SessionRandom::default();
    let mut random = || rng.draw();
    let mut lookup = Lookup {
        known: key,
        missing: false,
        calls: 0,
    };
    let mut wallet = Wallet::default();
    let mut runtime = NativeMissionRuntime::new(7, Progress::default(), Lang::En).unwrap();
    let mut projection =
        native_mission_progress::State::new(saves::mission::Seed::fresh(), runtime.scope().clone());
    let mut events = |runtime: &mut NativeMissionRuntime| {
        projection.observe(&runtime.receipt().unwrap()).unwrap();
        self::events(runtime)
    };
    let mut call = |runtime: &mut NativeMissionRuntime,
                    crowd: &mut native_crowd::NativeCrowd,
                    game: &Game,
                    dt: f64,
                    wallet: &mut Wallet| {
        runtime.update(
            dt,
            &mut Context {
                epoch: 7,
                ground: &world,
                graph: &graph,
                crowd,
                me: [game.car.x, game.car.y],
                car: Some(ActualCar {
                    key,
                    car: &game.car,
                }),
                vehicle: Some(Vehicle::Taxi),
                busy: runtime.dialog_active(),
                allowed: true,
                wardrobe: Wardrobe::default(),
                random: &mut random,
                render: &mut ready,
                protected_ejections: Ok(0),
                places: &places,
                cargo: &mut lookup,
            },
            wallet,
        )
    };
    for _ in 0..151 {
        call(&mut runtime, &mut crowd, &game, 1. / 60., &mut wallet).unwrap();
        events(&mut runtime);
    }
    assert_eq!(runtime.snapshot().state, State::Offer);
    assert!(
        runtime
            .rows()
            .unwrap()
            .iter()
            .any(|r| r.contains("CPU pickup"))
    );
    // End closure borrow before an ordinary key (same actual frame inputs).
    drop(call);
    runtime
        .key(
            tm::Key::J,
            &mut Context {
                epoch: 7,
                ground: &world,
                graph: &graph,
                crowd: &mut crowd,
                me: [game.car.x, game.car.y],
                car: Some(ActualCar {
                    key,
                    car: &game.car,
                }),
                vehicle: Some(Vehicle::Taxi),
                busy: false,
                allowed: true,
                wardrobe: Wardrobe::default(),
                random: &mut random,
                render: &mut ready,
                protected_ejections: Ok(0),
                places: &places,
                cargo: &mut lookup,
            },
        )
        .unwrap();
    events(&mut runtime);
    assert!(runtime.dialog_active());
    assert!(runtime.current_line().unwrap().text.contains("got one"));
    assert_eq!(runtime.status()["state"], "on");
    assert_eq!(runtime.status()["run"], 1);
    assert_eq!(runtime.status()["plan"]["from"]["name"], "CPU pickup");
    assert_eq!(runtime.status()["current_line"]["who"], "driver");
    // Runtime dialog does not pause the game. Existing Physical controls still
    // advance its genuine body while non-advancing conversation input is consumed.
    for _ in 0..30 {
        game.tick(
            &world,
            Controls {
                throttle: 0.3,
                ..Default::default()
            },
            1. / 60.,
        );
        runtime
            .update(
                1. / 60.,
                &mut Context {
                    epoch: 7,
                    ground: &world,
                    graph: &graph,
                    crowd: &mut crowd,
                    me: [game.car.x, game.car.y],
                    car: Some(ActualCar {
                        key,
                        car: &game.car,
                    }),
                    vehicle: Some(Vehicle::Taxi),
                    busy: true,
                    allowed: true,
                    wardrobe: Wardrobe::default(),
                    random: &mut random,
                    render: &mut ready,
                    protected_ejections: Ok(0),
                    places: &places,
                    cargo: &mut lookup,
                },
                &mut wallet,
            )
            .unwrap();
        events(&mut runtime);
    }
    assert!(game.car.x > 0.);
    assert_eq!(runtime.snapshot().step, Some(0));
    assert!(crowd.poses().is_empty());
    runtime
        .handle_dialog(7, native_mission_dialog::Key::Other)
        .unwrap();
    assert!(events(&mut runtime).is_empty());
    assert_eq!(runtime.dialog_rows()[0], "Taxi dispatch");
    runtime
        .handle_dialog(7, native_mission_dialog::Key::E)
        .unwrap();
    events(&mut runtime);
    assert!(runtime.dialog_active());
    runtime
        .handle_dialog(7, native_mission_dialog::Key::Enter)
        .unwrap();
    events(&mut runtime);
    assert!(!runtime.dialog_active());
    let mut saw_person = false;
    let mut boarded = false;
    let mut rewarded = None;
    let mut source_events = Vec::new();
    for _ in 0..9000 {
        let target = if boarded {
            runtime.plan().map(|p| p.to().x).unwrap_or(600.)
        } else {
            runtime.plan().unwrap().from().x - 6.
        };
        let remaining = target - game.car.x;
        let desired = if remaining > 8. {
            6.
        } else {
            (remaining.max(0.) * 0.55).min(6.)
        };
        let speed = game.car.vx;
        game.tick(
            &world,
            Controls {
                throttle: ((desired - speed) * 0.4).clamp(-1., 1.),
                handbrake: remaining < 0.7,
                ..Default::default()
            },
            1. / 60.,
        );
        if !crowd.poses().is_empty() {
            saw_person = true;
            crowd
                .test_advance_existing_flee(&graph, &world, 1. / 60.)
                .unwrap();
        }
        lookup.missing = missing_cargo && boarded;
        let mut c = Context {
            epoch: 7,
            ground: &world,
            graph: &graph,
            crowd: &mut crowd,
            me: [game.car.x, game.car.y],
            car: Some(ActualCar {
                key,
                car: &game.car,
            }),
            vehicle: Some(Vehicle::Taxi),
            busy: false,
            allowed: true,
            wardrobe: Wardrobe::default(),
            random: &mut random,
            render: &mut ready,
            protected_ejections: Ok(0),
            places: &places,
            cargo: &mut lookup,
        };
        let result = runtime.update(1. / 60., &mut c, &mut wallet);
        if missing_cargo && boarded {
            assert!(matches!(
                result,
                Err(Error::Unready("actual cargo body unavailable"))
            ));
            assert!(runtime.fault().is_some());
            assert_eq!(runtime.status()["fault"]["kind"], "unready");
            assert!(events(&mut runtime).is_empty());
            let sequence = runtime.sequence();
            assert_eq!(
                runtime.update(1. / 60., &mut c, &mut wallet),
                Err(Error::Faulted)
            );
            assert_eq!(runtime.sequence(), sequence);
            assert!(runtime.receipt().is_none());
            assert_eq!(runtime.progress().done, 0.);
            assert_eq!(runtime.progress().earned, 0.);
            assert_eq!(wallet.balance, 10000.);
            return;
        }
        result.unwrap();
        let e = events(&mut runtime);
        for event in &e {
            match event {
                RuntimeEvent::Core(tm::Event::Cargo(Some(actual))) => {
                    assert_eq!(*actual, key);
                    boarded = true
                }
                RuntimeEvent::Core(tm::Event::Done { paid, .. }) => rewarded = Some(*paid),
                RuntimeEvent::Core(tm::Event::Failed(why)) => {
                    panic!("ordinary physical/Flee job failed: {why:?}")
                }
                _ => {}
            }
        }
        assert_eq!(runtime.take_banner(), rewarded.map(|paid|
            crate::native_mission_runtime::JobBanner::Done(tm::Family::Taxi, paid)));
        assert_eq!(runtime.take_banner(), None);
        source_events.extend(e);
        if rewarded.is_some() {
            break;
        }
    }
    assert!(saw_person && boarded);
    let paid = rewarded.expect("bounded actual drive/pickup/dropoff");
    assert_eq!(wallet.balance, 10000. + paid);
    assert_eq!(runtime.progress().done, 1.);
    assert_eq!(runtime.progress().earned, paid);
    let cargo = source_events
        .iter()
        .position(|e| matches!(e, RuntimeEvent::Core(tm::Event::Cargo(None))))
        .unwrap();
    let earn = source_events
        .iter()
        .position(|e| matches!(e, RuntimeEvent::Earn { .. }))
        .unwrap();
    let done = source_events
        .iter()
        .position(|e| matches!(e, RuntimeEvent::Core(tm::Event::Done { .. })))
        .unwrap();
    assert!(cargo < earn && earn < done);
    if let RuntimeEvent::Earn {
        progress_before,
        balance,
        ..
    } = source_events[earn]
    {
        assert_eq!(progress_before.done, 0.);
        assert_eq!(progress_before.earned, 0.);
        assert_eq!(balance, wallet.balance)
    } else {
        unreachable!()
    }
    assert_eq!(crowd.poses().len(), 1);
    assert!(!runtime.status()["passenger"]["reserved"].as_bool().unwrap());
    assert!(lookup.calls > 0);
    // Same live earned counters/Standing/dirty save ownership survive an
    // ordinary reset. No imported baseline or second Wallet award is used.
    let mut c = Context {
        epoch: 7,
        ground: &world,
        graph: &graph,
        crowd: &mut crowd,
        me: [game.car.x, game.car.y],
        car: Some(ActualCar {
            key,
            car: &game.car,
        }),
        vehicle: Some(Vehicle::Taxi),
        busy: false,
        allowed: true,
        wardrobe: Wardrobe::default(),
        random: &mut random,
        render: &mut ready,
        protected_ejections: Ok(0),
        places: &places,
        cargo: &mut lookup,
    };
    runtime.stop(&mut c).unwrap();
    events(&mut runtime);
    drop(events);
    let before = projection
        .capture()
        .expect("actual completed fare is still dirty");
    let before_standing = projection.standing();
    let old_scope = runtime.scope().clone();
    native_mission_host::rebind_after_stop(&mut runtime, &mut projection, 7, 8).unwrap();
    assert_eq!(runtime.epoch(), 8);
    assert_eq!(runtime.sequence(), 0);
    assert_eq!(projection.status().sequence, 0);
    assert!(!old_scope.same(runtime.scope()));
    assert_eq!(
        format!("{before:?}"),
        format!("{:?}", projection.capture().unwrap())
    );
    assert_eq!(projection.progress().earned, paid);
    assert_eq!(projection.standing(), before_standing);
    assert_eq!(wallet.balance, 10000. + paid);
    // A genuine completion note remains renderable before the next new-epoch
    // frame. Stop clears its target without inventing a new sampled position.
    assert!(runtime.rows().is_ok());
    assert!(runtime.target().is_none());
    assert!(runtime.acknowledge(&old_scope, 1).is_err());
    c.epoch = 8;
    for _ in 0..239 {
        runtime.update(1. / 60., &mut c, &mut wallet).unwrap();
        native_mission_host::observe(&mut runtime, &mut projection).unwrap();
        assert_eq!(
            runtime.snapshot().state,
            State::Idle,
            "source repeat4 timer was reset or replaced by fresh auto2.5"
        );
    }
    for _ in 0..3 {
        runtime.update(1. / 60., &mut c, &mut wallet).unwrap();
        native_mission_host::observe(&mut runtime, &mut projection).unwrap();
    }
    assert_eq!(runtime.snapshot().state, State::Offer);
    assert_eq!(projection.progress().done, 1.);
    assert_eq!(projection.progress().earned, paid);
    assert_eq!(projection.standing().of(saves::mission::Faction::Taxis), 4.);
    assert_eq!(
        projection.standing().of(saves::mission::Faction::Couriers),
        -2.
    );
    assert_eq!(
        wallet.balance,
        10000. + paid,
        "scope rotation replayed a source award"
    );
}

#[test]
fn missing_preflight_stale_epoch_output_backpressure_and_stopped_scope_rotation() {
    let (graph, _batch) = setup();
    let ids = CityIds::new(graph.budget(), 16).unwrap();
    let lease = ids.allocate().unwrap();
    let key = Key::City(lease.id());
    let mut crowd =
        native_crowd::NativeCrowd::new_with_capacity(&graph, ids.clone(), 0, 8).unwrap();
    crowd.sync_graph(&graph, 1).unwrap();
    let body = Car::from_profile(
        vehicle::profile(FourWheelClass::Taxi, Some("Schade|Avanta|1.5 T")).unwrap(),
        0.,
        0.,
        0.,
    )
    .unwrap();
    let world = World;
    let places = places();
    let mut rng = SessionRandom::default();
    let mut random = || rng.draw();
    let mut ready = Ready(false);
    let mut lookup = Lookup {
        known: key,
        missing: false,
        calls: 0,
    };
    let mut runtime = NativeMissionRuntime::new(2, Progress::default(), Lang::En).unwrap();
    let mut c = Context {
        epoch: 2,
        ground: &world,
        graph: &graph,
        crowd: &mut crowd,
        me: [0., 0.],
        car: Some(ActualCar { key, car: &body }),
        vehicle: Some(Vehicle::Taxi),
        busy: false,
        allowed: true,
        wardrobe: Wardrobe::default(),
        random: &mut random,
        render: &mut ready,
        protected_ejections: Ok(0),
        places: &places,
        cargo: &mut lookup,
    };
    runtime.key(tm::Key::J, &mut c).unwrap();
    let receipt = runtime.receipt().unwrap();
    assert_eq!(receipt.sequence(), 1);
    let oldscope = receipt.scope().clone();
    assert!(matches!(
        runtime.key(tm::Key::J, &mut c),
        Err(Error::Unready(_))
    ));
    assert_eq!(runtime.sequence(), 1);
    events(&mut runtime);
    assert!(matches!(
        runtime.key(tm::Key::J, &mut c),
        Err(Error::Unready(_))
    ));
    assert!(runtime.fault().is_none());
    events(&mut runtime);
    assert_eq!(ids.available(), 15);
    assert!(!runtime.dialog_active());
    c.epoch = 1;
    assert!(runtime.update(0., &mut c, &mut Wallet::default()).is_err());
    assert!(runtime.receipt().is_none());
    assert_eq!(runtime.sequence(), 2);
    c.epoch = 2;
    runtime.stop(&mut c).unwrap();
    events(&mut runtime);
    runtime
        .replace_progress_after_stop(
            2,
            3,
            Progress {
                done: 4.,
                failed: 2.,
                earned: 88.,
            },
        )
        .unwrap();
    assert_eq!(runtime.sequence(), 0);
    assert!(!runtime.scope().same(&oldscope));
    assert_eq!(runtime.progress().done, 4.);
    assert!(runtime.acknowledge(&oldscope, 1).is_err());
}

#[test]
fn give_up_keeps_real_waiter_flee_zero_and_releases_only_future_slot() {
    let (graph, _batch) = setup();
    let ids = CityIds::new(graph.budget(), 16).unwrap();
    let lease = ids.allocate().unwrap();
    let key = Key::City(lease.id());
    let mut crowd =
        native_crowd::NativeCrowd::new_with_capacity(&graph, ids.clone(), 0, 8).unwrap();
    crowd.sync_graph(&graph, 1).unwrap();
    let body = Car::from_profile(
        vehicle::profile(FourWheelClass::Taxi, Some("Schade|Avanta|1.5 T")).unwrap(),
        30.,
        0.,
        0.,
    )
    .unwrap();
    let world = World;
    let places = places();
    let mut rng = SessionRandom::default();
    let mut random = || rng.draw();
    let mut ready = Ready(true);
    let mut lookup = Lookup {
        known: key,
        missing: false,
        calls: 0,
    };
    let mut runtime = NativeMissionRuntime::new(4, Progress::default(), Lang::En).unwrap();
    let mut c = Context {
        epoch: 4,
        ground: &world,
        graph: &graph,
        crowd: &mut crowd,
        me: [body.x, body.y],
        car: Some(ActualCar { key, car: &body }),
        vehicle: Some(Vehicle::Taxi),
        busy: false,
        allowed: true,
        wardrobe: Wardrobe::default(),
        random: &mut random,
        render: &mut ready,
        protected_ejections: Ok(0),
        places: &places,
        cargo: &mut lookup,
    };
    runtime.key(tm::Key::J, &mut c).unwrap();
    events(&mut runtime);
    runtime.key(tm::Key::J, &mut c).unwrap();
    assert!(
        runtime.abandon_epoch(4, c.crowd).is_err(),
        "owned output must be consumed before teardown"
    );
    events(&mut runtime);
    // A non-dialog J is consumed without replaying Started from the preceding
    // Core call; the Source conversation itself still needs two advances.
    runtime.key(tm::Key::J, &mut c).unwrap();
    assert!(events(&mut runtime).is_empty());
    for key in [
        native_mission_dialog::Key::E,
        native_mission_dialog::Key::Enter,
    ] {
        runtime.handle_dialog(4, key).unwrap();
        assert!(events(&mut runtime).is_empty());
    }
    let mut wallet = Wallet::default();
    runtime.update(1. / 60., &mut c, &mut wallet).unwrap();
    events(&mut runtime);
    runtime.update(1. / 60., &mut c, &mut wallet).unwrap();
    events(&mut runtime);
    let id = c
        .crowd
        .poses()
        .first()
        .expect("actual source spawnAt waiter")
        .id;
    let appearance = c
        .crowd
        .contact_people()
        .find(|(k, _, _)| *k == id)
        .unwrap()
        .1
        .appearance;
    assert_eq!(runtime.status()["passenger"]["spawned"], 1);
    runtime.key(tm::Key::J, &mut c).unwrap();
    assert!(
        events(&mut runtime)
            .iter()
            .any(|e| matches!(e, RuntimeEvent::Core(tm::Event::GiveUpWarning)))
    );
    runtime.key(tm::Key::J, &mut c).unwrap();
    let e = events(&mut runtime);
    assert!(
        e.iter()
            .any(|e| matches!(e, RuntimeEvent::Core(tm::Event::GaveUp)))
    );
    assert!(!e.iter().any(|e| matches!(
        e,
        RuntimeEvent::Earn { .. }
            | RuntimeEvent::Core(tm::Event::Done { .. } | tm::Event::Failed(_))
    )));
    let p = c
        .crowd
        .contact_people()
        .find(|(k, _, _)| *k == id)
        .unwrap()
        .1;
    assert_eq!(p.appearance, appearance);
    assert_eq!(p.state, sop_core::crowd::State::Flee);
    assert_eq!(p.time, 0.);
    assert_eq!(c.crowd.poses().len(), 1);
    assert_eq!(
        ids.available(),
        14,
        "body plus original waiting actor remain leased"
    );
    assert_eq!(runtime.progress().done, 0.);
    assert_eq!(runtime.progress().failed, 0.);
    assert_eq!(wallet.balance, 10000.);
    let s = runtime.status();
    assert_eq!(s["state"], "idle");
    assert!(s["run"].is_null());
    assert_eq!(s["passenger"]["reserved"], false);
    assert!(s["passenger"]["pickup_person"].is_null());
    assert_eq!(s["passenger"]["retired"], 0);
    assert_eq!(
        s["passenger"]["last_release"]["person"],
        serde_json::to_value(id).unwrap()
    );
    assert_eq!(s["passenger"]["last_release"]["state"], "flee");
    assert_eq!(s["passenger"]["last_release"]["time"], 0.);
    assert_eq!(s["passenger"]["last_release"]["exists"], true);
}
#[test]
fn fetch_real_original_owner_no_spawn_same_body_timed_entry_reward_save_and_scope() {
    use native_mission_runtime::{Courier, CourierMode, Foot, TourResources};
    let index=Arc::new(sop_world::MapIndex::decode(br#"{"format":2,"area":"fixture","built":"fetch","size":[2000,2000],"origin":[1000,1000],"tile":2000,"cols":1,"rows":1,"tiles":[[0,0,0]],"terrain":{"n":2,"step":2000}}"#).unwrap());
    let coverage = sop_world::streaming::Coverage::new(&index);
    let nav = navigation::Navigation::default();
    let points = |rows: &[(&str, f64, f64)]| {
        Places::new(
            rows.iter()
                .map(|&(name, x, y)| Place {
                    name: name.into(),
                    x,
                    y,
                })
                .collect(),
        )
        .unwrap()
    };
    let places = points(&[("pickup", 200., 0.), ("yard", 800., 0.)]);
    let sights = points(&[
        ("first", 500., 0.),
        ("next", 800., 0.),
        ("third", 200., 300.),
    ]);
    let ids = CityIds::new(nav.walk.budget(), 32).unwrap();
    let mut crowd =
        native_crowd::NativeCrowd::new_with_capacity(&nav.walk, ids.clone(), 0, 8).unwrap();
    let motion = native_motion::NativeMotion::with_graph(Default::default(), &sop_core::network::GraphBudget::new(Default::default())).unwrap();
    let mut game = Game::default();
    game.driving = true;
    let mut render = Ready(false);
    let mut carry = CarryPictures {
        on: std::rc::Rc::new(std::cell::Cell::new(true)),
        calls: 0,
    };
    let mut carried = sop_core::driving::cycle::bags::Carried::default();
    let mut rng = || 0.;
    let mut lookup = Lookup {
        known: Key::Foreground,
        missing: false,
        calls: 0,
    };
    let mut wallet = Wallet::default();
    let seed = saves::mission::Seed::fresh();
    let mut runtime = NativeMissionRuntime::new_with_work(
        9,
        seed.progress(),
        Some(0.),
        Some(0.),
        Some(0.),
        Lang::En,
    )
    .unwrap();
    let mut projection =
        native_mission_progress::State::new_with_work(seed, runtime.scope().clone());
    {
        let mut action = |r: &mut NativeMissionRuntime,
                          p: &mut native_mission_progress::State,
                          g: &Game,
                          key: Option<tm::Key>,
                          stop: bool| {
            let cars = native_mission_fetch::Actual::new(g, &motion);
            let mut context = Context {
                epoch: r.epoch(),
                ground: &World,
                graph: &nav.walk,
                crowd: &mut crowd,
                me: if g.driving {
                    [g.car.x, g.car.y]
                } else {
                    [g.walker.x, g.walker.y]
                },
                car: g.driving.then_some(ActualCar {
                    key: Key::Foreground,
                    car: &g.car,
                }),
                vehicle: None,
                busy: false,
                allowed: true,
                wardrobe: Wardrobe::default(),
                random: &mut rng,
                render: &mut render,
                protected_ejections: Ok(0),
                places: &places,
                cargo: &mut lookup,
            };
            let mut courier = Courier {
                carried: &mut carried,
                ready: &mut carry,
                mode: CourierMode::Classic,
                pubs_standing: p.standing().of(saves::mission::Faction::Pubs),
            };
            let foot = Foot {
                navigation: &nav,
                coverage: &coverage,
                game: g,
            };
            let tour = Some(TourResources { sights: &sights });
            if stop {
                r.stop_with_work(&mut context, &mut courier, foot, tour, &cars)
                    .unwrap();
            } else if let Some(key) = key {
                r.key_with_work(key, &mut context, &mut courier, foot, tour, &cars)
                    .unwrap();
            } else {
                r.update_with_work(
                    1. / 60.,
                    &mut context,
                    &mut wallet,
                    &mut courier,
                    foot,
                    tour,
                    &cars,
                )
                .unwrap();
            }
            courier_receipt(r, p)
        };
        action(
            &mut runtime,
            &mut projection,
            &game,
            Some(tm::Key::J),
            false,
        );
        action(
            &mut runtime,
            &mut projection,
            &game,
            Some(tm::Key::K),
            false,
        );
        action(
            &mut runtime,
            &mut projection,
            &game,
            Some(tm::Key::K),
            false,
        );
        assert_eq!(runtime.plan().unwrap().family(), tm::Family::Fetch);
        action(
            &mut runtime,
            &mut projection,
            &game,
            Some(tm::Key::J),
            false,
        );
        assert_eq!(runtime.current_line().unwrap().who, "mechanic");
        for key in [
            native_mission_dialog::Key::E,
            native_mission_dialog::Key::Enter,
        ] {
            runtime.handle_dialog(9, key).unwrap();
            courier_receipt(&mut runtime, &mut projection);
        }
        action(&mut runtime, &mut projection, &game, None, false);
        // Explicit CPU fixture location change, not a native actor command/live
        // route claim. Existing-car behavior uses the genuine Game/HostBodies.
        game.car = Car::new(200., 0., 0.);
        game.car_support.track(&World, 200., 0.);
        action(&mut runtime, &mut projection, &game, None, false);
        assert_eq!(runtime.status()["fetch"]["hold"], "spawn_posts_unavailable");
        let from=runtime.plan().unwrap().from();
        assert_eq!(runtime.car_placement_bounds().unwrap(),Some(sop_core::mission_car::bounds([from.x,from.y]).unwrap()));
        assert!(runtime.status()["fetch"]["mark"].is_null());
        assert!(motion.loose().is_empty());
        let waiting = runtime.snapshot().left.unwrap();
        action(&mut runtime, &mut projection, &game, None, false);
        assert!(
            (waiting - runtime.snapshot().left.unwrap() - 1. / 60.).abs() < 1e-10,
            "unsupported spawn must not freeze/extend the actual pickup deadline"
        );
        game.driving = false;
        game.walker.x = 170.;
        game.walker.y = 0.;
        action(&mut runtime, &mut projection, &game, None, false);
        assert_eq!(runtime.status()["fetch"]["mark"], "Foreground");
        assert_eq!(runtime.car_placement_bounds().unwrap(),None);
        assert!(
            runtime.snapshot().cargo.is_none(),
            "Source publication is a false first step"
        );
        action(&mut runtime, &mut projection, &game, None, false);
        assert_eq!(runtime.snapshot().step, Some(1));
        assert_eq!(runtime.target(), Some([200., 0.]));
        game.walker.x = 199.75;
        game.walker.y = -1.4;
        assert!(game.interact(&World));
        for _ in 0..360 {
            game.tick(&World, Controls::default(), 1. / 60.);
            action(&mut runtime, &mut projection, &game, None, false);
            if game.driving && !game.boarding.active() {
                break;
            }
        }
        assert!(game.driving && !game.boarding.active());
        assert_eq!(runtime.snapshot().cargo, Some(Key::Foreground));
        assert_eq!(
            runtime.target(),
            Some([800., 0.]),
            "same-call target must change to yard after pickup"
        );
        game.car.x = 800.;
        game.car.y = 0.;
        game.car.damage = 60.;
        game.car.vx = 0.;
        game.car.vy = 0.;
        let before = serde_json::to_value(&game.car).unwrap();
        let events = action(&mut runtime, &mut projection, &game, None, false);
        assert_eq!(
            before,
            serde_json::to_value(&game.car).unwrap(),
            "Source delivery neither deletes nor changes body"
        );
        assert_eq!(runtime.fetch_done(), Some(1.));
        assert_eq!(projection.fetch_done(), Some(1.));
        assert_eq!(projection.status().pubs, 4.);
        assert_eq!(projection.status().taxis, 0.);
        assert_eq!(projection.status().couriers, 0.);
        let earn = events
            .iter()
            .position(|e| matches!(e, RuntimeEvent::Earn { .. }))
            .unwrap();
        let done = events
            .iter()
            .position(|e| matches!(e, RuntimeEvent::Core(tm::Event::FetchDone { .. })))
            .unwrap();
        assert!(earn < done);
        assert!(!runtime.owns_fetch_car(Key::Foreground));
        assert!(runtime.status()["fetch"]["mark"].is_null());
        assert!(motion.loose().is_empty());
        assert_eq!(ids.available(), 32);
        action(&mut runtime, &mut projection, &game, None, true);
    }
    let paid = runtime.progress().earned;
    assert_eq!(wallet.balance, 10000. + paid);
    assert!(paid > 0.);
    let capture = projection.capture().unwrap();
    native_mission_host::rebind_after_stop(&mut runtime, &mut projection, 9, 10).unwrap();
    assert_eq!(runtime.fetch_done(), Some(1.));
    assert_eq!(
        format!("{capture:?}"),
        format!("{:?}", projection.capture().unwrap())
    );
    let fixture: serde_json::Value =
        serde_json::from_slice(include_bytes!("../../../tests/fixtures/fresh-save.json")).unwrap();
    let baseline =
        sop_app::persistence::decode(fixture["cases"][0]["expected_raw"].as_str().unwrap())
            .unwrap();
    let saved = projection
        .capture()
        .unwrap()
        .patch(baseline.clone())
        .unwrap();
    let imported = saves::mission::Seed::read(&saved).unwrap();
    assert_eq!(imported.fetch_done(), Ok(1.));
    assert_eq!(imported.standing().of(saves::mission::Faction::Pubs), 4.);
    assert_eq!(imported.progress().earned, paid);
    for path in [&["rep", "taxis"][..], &["rep", "couriers"][..]] {
        assert_eq!(
            saved.field_raw(path).unwrap().map(|v| v.get().to_owned()),
            baseline
                .field_raw(path)
                .unwrap()
                .map(|v| v.get().to_owned()),
            "Fetch must not invent rival changes"
        );
    }
}
