use super::*;
use crate::{
    native_crowd::NativeCrowd,
    native_mission_passenger::RenderReady,
    native_mission_runtime::{CargoLookup, Context, NativeMissionRuntime},
    native_motion::Key,
};
use sop_app::persistence::preferences::Lang;
use sop_app::persistence::{self, SavePatch};
use sop_core::{
    city_identity::CityIds,
    crowd::{Person, Wardrobe},
    money::Wallet,
    network::WalkGraph,
    play::Ground,
    taxi_mission::{self as core, Failure, Places},
};
struct MissingGround;
impl Ground for MissingGround {
    fn ready(&self, _: f64, _: f64) -> bool {
        false
    }
    fn height(&self, _: f64, _: f64) -> f64 {
        panic!("inactive source stop must not invent ground")
    }
    fn solid(&self, _: f64, _: f64) -> bool {
        panic!("inactive source stop must not query collision")
    }
}
struct MissingRender;
impl RenderReady for MissingRender {
    fn preflight(&mut self) -> Result<(), core::Error> {
        Err(core::Error::Unready(
            "no actor render provider in idle receipt fixture",
        ))
    }
    fn person(&mut self, _: &Person) -> bool {
        false
    }
}
struct MissingCargo;
impl CargoLookup for MissingCargo {
    fn burnt(&mut self, _: Key) -> Result<bool, core::Error> {
        Err(core::Error::Unready(
            "no actual car in idle receipt fixture",
        ))
    }
}
#[test]
fn tram_receipt_is_once_only_and_does_not_change_faction_or_other_counters(){
    let data=source_data();let seed=Seed::read(&data).unwrap();
    let runtime=NativeMissionRuntime::new(1,seed.progress(),Lang::En).unwrap();
    let mut state=State::new_with_service_work(seed,runtime.scope().clone());
    let before=state.progress();let standing=state.standing();
    let after=Progress{earned:before.earned+450.,..before};let events=[Event::<Key>::TramDone{paid:450.}];
    assert_eq!(state.observe_work(1,after,None,None,None,None,None,None,None,Some(Some(1.)),events.iter()),Ok(Observed::Applied));
    assert_eq!(state.observe_work(1,after,None,None,None,None,None,None,None,Some(Some(1.)),events.iter()),Ok(Observed::Duplicate));
    assert_eq!(state.status().tram_done,Some(1.));assert_eq!(state.standing(),standing);assert_eq!(state.progress().done,before.done);
    let saved=state.capture().unwrap().patch(data.clone()).unwrap();assert_eq!(Seed::read(&saved).unwrap().tram_done(),Ok(1.));
    for path in [&["rep"][..],&["jobs","done","other"],&["jobs","opaque"]]{assert_eq!(saved.field_raw(path).unwrap().map(|v|v.get().to_owned()),data.field_raw(path).unwrap().map(|v|v.get().to_owned()));}
}
#[test]
fn tour_projection_keeps_exact_source_odd_rival_rounding_and_owned_save_paths() {
    let data = source_data()
        .patched([SavePatch::from_raw(&["rep"], "{}")])
        .unwrap();
    let seed = Seed::read(&data).unwrap();
    let runtime = NativeMissionRuntime::new_with_activities(
        1,
        seed.progress(),
        seed.courier_done().ok(),
        seed.tour_done().ok(),
        Lang::En,
    )
    .unwrap();
    let mut state = State::new_with_activities(seed, runtime.scope().clone());
    let before = state.progress();
    let after = Progress {
        earned: before.earned + 1050.,
        ..before
    };
    let wallet = Wallet::default();
    let balance = wallet.balance;
    let events = [Event::<Key>::TourDone {
        paid: 1050.,
        taxi_rep: 3.,
    }];
    assert_eq!(
        state.observe_activities(
            1,
            after,
            Some(seed.courier_done().ok()),
            Some(Some(1.)),
            events.iter()
        ),
        Ok(Observed::Applied)
    );
    assert_eq!(state.tour_done(), Some(1.));
    assert_eq!(state.progress().done, before.done);
    assert_eq!(state.standing().of(Faction::Taxis), 3.);
    assert_eq!(
        state.standing().of(Faction::Couriers),
        -1.,
        "Source Math.round(-1.5), not symmetric rounding"
    );
    assert_eq!(
        wallet.balance, balance,
        "projection cannot pay the reward again"
    );
    assert_eq!(
        state.observe_activities(
            1,
            after,
            Some(seed.courier_done().ok()),
            Some(Some(1.)),
            events.iter()
        ),
        Ok(Observed::Duplicate)
    );
    let saved = state.capture().unwrap().patch(data.clone()).unwrap();
    let restored = Seed::read(&saved).unwrap();
    assert_eq!(restored.tour_done(), Ok(1.));
    assert_eq!(restored.courier_done(), seed.courier_done());
    for path in [
        &["jobs", "done", "taxi"][..],
        &["jobs", "done", "other"][..],
        &["jobs", "opaque"][..],
    ] {
        assert_eq!(
            saved.field_raw(path).unwrap().unwrap().get(),
            data.field_raw(path).unwrap().unwrap().get()
        );
    }
    assert_eq!(
        state.observe_activities(
            2,
            after,
            Some(seed.courier_done().ok()),
            Some(Some(2.)),
            [Event::<Key>::TourDone {
                paid: 1050.,
                taxi_rep: 4.
            }]
            .iter()
        ),
        Err(Error::Invalid)
    );
    assert_eq!(state.tour_done(), Some(1.));
}
#[test]
fn real_sealed_runtime_receipts_are_once_only_contiguous_and_scene_bound() {
    let seed = Seed::fresh();
    let mut runtime = NativeMissionRuntime::new(1, seed.progress(), Lang::En).unwrap();
    let scope = runtime.scope().clone();
    let mut state = State::new(seed, scope.clone());
    let graph = WalkGraph::default();
    let ids = CityIds::new(graph.budget(), 1024).unwrap();
    let mut crowd = NativeCrowd::new_with_capacity(&graph, ids, 0, 1).unwrap();
    let places = Places::new(Vec::new()).unwrap();
    let mut random = || panic!("inactive stop does not draw source RNG");
    let mut render = MissingRender;
    let mut cargo = MissingCargo;
    let mut c = Context {
        epoch: 1,
        ground: &MissingGround,
        graph: &graph,
        crowd: &mut crowd,
        me: [0., 0.],
        car: None,
        vehicle: None,
        busy: true,
        allowed: false,
        wardrobe: Wardrobe::default(),
        random: &mut random,
        render: &mut render,
        protected_ejections: Err(core::Error::Unready("no active actor owners")),
        places: &places,
        cargo: &mut cargo,
    };
    runtime.stop(&mut c).unwrap();
    let receipt = runtime.receipt().unwrap();
    assert_eq!(state.observe(&receipt), Ok(Observed::Applied));
    assert_eq!(state.observe(&receipt), Ok(Observed::Duplicate));
    assert!(state.capture().is_none());
    assert_eq!(state.status().sequence, 1);
    let other = NativeMissionRuntime::new(1, seed.progress(), Lang::En).unwrap();
    let mut foreign = State::new(seed, other.scope().clone());
    assert_eq!(foreign.observe(&receipt), Err(Error::Foreign));
    assert_eq!(foreign.status().sequence, 0);
    runtime.acknowledge(&scope, 1).unwrap();
    // Dropping/acknowledging a genuine receipt without observing it is a gap,
    // not permission to normalize or discard source progress.
    runtime.stop(&mut c).unwrap();
    runtime.acknowledge(&scope, 2).unwrap();
    runtime.stop(&mut c).unwrap();
    assert_eq!(state.observe(&runtime.receipt().unwrap()), Err(Error::Gap));
    assert_eq!(state.status().sequence, 1);
    runtime.acknowledge(&scope, 3).unwrap();
    runtime
        .replace_progress_after_stop(1, 2, seed.progress())
        .unwrap();
    assert!(!scope.same(runtime.scope()));
    assert_eq!(runtime.sequence(), 0);
    c.epoch = 2;
    runtime.stop(&mut c).unwrap();
    assert_eq!(
        state.observe(&runtime.receipt().unwrap()),
        Err(Error::Foreign)
    );
    let mut fresh = State::new(seed, runtime.scope().clone());
    assert_eq!(
        fresh.observe(&runtime.receipt().unwrap()),
        Ok(Observed::Applied)
    );
    assert!(fresh.capture().is_none());
    let active_scope = runtime.scope().clone();
    let before = runtime.sequence();
    assert!(matches!(
        crate::native_mission_host::rebind_after_stop(&mut runtime, &mut fresh, 2, 3),
        Err(crate::native_mission_host::Error::Mission(
            core::Error::Unready(_)
        ))
    ));
    assert!(runtime.scope().same(&active_scope));
    assert_eq!(runtime.sequence(), before);
    runtime.acknowledge(&active_scope, before).unwrap();
    // The advertised idle-Hatch reset failure: changing only the host epoch
    // refuses the next actual frame, even when there is no Taxi/job/passenger.
    c.epoch = 3;
    assert_eq!(
        runtime.update(0., &mut c, &mut Wallet::default()),
        Err(core::Error::Invalid("stale mission scene epoch"))
    );
    assert!(runtime.receipt().is_none());
    let mut stale_projection = State::new(seed, active_scope.clone());
    assert!(matches!(
        crate::native_mission_host::rebind_after_stop(&mut runtime, &mut stale_projection, 2, 3),
        Err(crate::native_mission_host::Error::Progress(Error::Gap))
    ));
    assert!(matches!(
        crate::native_mission_host::rebind_after_stop(&mut runtime, &mut foreign, 2, 3),
        Err(crate::native_mission_host::Error::Progress(Error::Foreign))
    ));
    assert!(crate::native_mission_host::rebind_after_stop(&mut runtime, &mut fresh, 2, 2).is_err());
    assert!(runtime.scope().same(&active_scope));
    crate::native_mission_host::rebind_after_stop(&mut runtime, &mut fresh, 2, 3).unwrap();
    assert_eq!(runtime.epoch(), 3);
    assert_eq!(runtime.sequence(), 0);
    assert_eq!(fresh.status().sequence, 0);
    assert!(fresh.capture().is_none());
    assert!(!runtime.scope().same(&active_scope));
    runtime.update(0., &mut c, &mut Wallet::default()).unwrap();
    crate::native_mission_host::observe(&mut runtime, &mut fresh).unwrap();
    assert_eq!(fresh.status().sequence, 1);
    assert!(runtime.receipt().is_none());
}
fn source_data() -> persistence::SaveData {
    let f: serde_json::Value =
        serde_json::from_slice(include_bytes!("../../../../tests/fixtures/fresh-save.json"))
            .unwrap();
    persistence::decode(f["cases"][0]["expected_raw"].as_str().unwrap()).unwrap().patched([
        SavePatch::from_raw(&["jobs"],r#"{"done":{"taxi":0,"other":17,"\ud800":{"raw":"\udfff"}},"failed":2,"earned":200,"opaque":"\ud800"}"#),
        SavePatch::from_raw(&["rep"],r#"{"taxis":99.6,"couriers":0.5,"pubs":40.49,"\ud800":{"raw":"\udfff"}}"#),
    ]).unwrap()
}
#[test]
fn actual_source_payout_counter_and_standing_projection_do_not_repeat_or_lose_newer_dirty_paths() {
    let data = source_data();
    let seed = Seed::read(&data).unwrap();
    let runtime = NativeMissionRuntime::new(7, seed.progress(), Lang::Cs).unwrap();
    let mut state = State::new(seed, runtime.scope().clone());
    let source: serde_json::Value = serde_json::from_slice(include_bytes!(
        "../../../../tests/fixtures/taxi-mission.json"
    ))
    .unwrap();
    let row = source["trace"]
        .as_array()
        .unwrap()
        .iter()
        .find(|r| r["action"]["label"] == "dropoff/reward")
        .unwrap();
    let paid = row["earned"].as_f64().unwrap();
    assert_eq!(paid, 169.);
    let wallet = Wallet::default();
    let balance = wallet.balance;
    let next = Progress {
        done: 1.,
        failed: 2.,
        earned: 200. + paid,
    };
    // Counter-fold unit boundary uses the EXISTING recorded source outcome;
    // it does not manufacture a public sealed Runtime receipt or actor.
    let events = [
        Event::<Key>::Cargo(None),
        Event::BannerDone { paid },
        Event::Done { paid, taxi_rep: 4. },
    ];
    assert_eq!(
        state.observe_events(1, next, events.iter()),
        Ok(Observed::Applied)
    );
    assert_eq!(
        wallet.balance, balance,
        "this bridge never awards money a second time"
    );
    assert_eq!(state.standing().of(Faction::Taxis), 100.);
    assert_eq!(state.standing().of(Faction::Couriers), -1.);
    let older = state.capture().unwrap();
    assert_eq!(
        state.observe_events(1, next, events.iter()),
        Ok(Observed::Duplicate)
    );
    assert_eq!(state.standing().of(Faction::Couriers), -1.);
    let after = Progress { failed: 3., ..next };
    state
        .observe_events(2, after, [Event::<Key>::Failed(Failure::Timeout)].iter())
        .unwrap();
    state
        .observe_events(3, after, [Event::<Key>::GaveUp].iter())
        .unwrap();
    let newer = state.capture().unwrap();
    let older_saved = older.patch(data.clone()).unwrap();
    // An older write succeeds while the controller has advanced. The next
    // capture remains cumulative and installs the newer failed count as well.
    let saved = newer.patch(older_saved).unwrap();
    let reloaded = Seed::read(&saved).unwrap();
    assert_eq!(reloaded.progress().done, 1.);
    assert_eq!(reloaded.progress().failed, 3.);
    assert_eq!(reloaded.progress().earned, 369.);
    for path in [
        &["jobs", "done", "other"][..],
        &["jobs", "opaque"][..],
        &["rep", "pubs"][..],
    ] {
        assert_eq!(
            saved.field_raw(path).unwrap().unwrap().get(),
            data.field_raw(path).unwrap().unwrap().get()
        );
    }
    assert!(
        saved
            .field_raw(&["rep"])
            .unwrap()
            .unwrap()
            .get()
            .contains(r#""\ud800":{"raw":"\udfff"}"#)
    );
    assert_eq!(state.progress().failed, 3.);
    assert!(state.status().dirty);
    assert_eq!(state.status().done, 1.);
    assert_eq!(state.status().earned, 369.);
    assert_eq!(state.status().taxis, 100.);
    assert_eq!(state.status().couriers, -1.);
    assert_eq!(state.status().pubs, 40.);
}
#[test]
fn invalid_or_reordered_folds_preserve_all_owned_state_before_any_save_capture() {
    let seed = Seed::fresh();
    let runtime = NativeMissionRuntime::new(1, seed.progress(), Lang::En).unwrap();
    let mut state = State::new(seed, runtime.scope().clone());
    assert_eq!(
        state.observe_events::<Key>(
            1,
            Progress {
                done: 1.,
                failed: 0.,
                earned: 4.
            },
            [].iter()
        ),
        Err(Error::Invalid)
    );
    assert!(state.capture().is_none());
    assert_eq!(state.status().sequence, 0);
    assert_eq!(
        state.observe_events(
            1,
            seed.progress(),
            [Event::<Key>::Done {
                paid: f64::NAN,
                taxi_rep: 4.
            }]
            .iter()
        ),
        Err(Error::Invalid)
    );
    state
        .observe_events(1, seed.progress(), [Event::<Key>::NoWork].iter())
        .unwrap();
    state
        .observe_events(2, seed.progress(), [Event::<Key>::GaveUp].iter())
        .unwrap();
    assert!(state.capture().is_none());
    assert_eq!(
        state.observe_events::<Key>(1, seed.progress(), [].iter()),
        Err(Error::Stale)
    );
    assert_eq!(
        state.observe_events::<Key>(4, seed.progress(), [].iter()),
        Err(Error::Gap)
    );
    assert_eq!(
        state.observe_events::<Key>(0, seed.progress(), [].iter()),
        Err(Error::Invalid)
    );
    let events = [Event::<Key>::NoWork; 33];
    assert_eq!(
        state.observe_events(3, seed.progress(), events.iter()),
        Err(Error::Limit)
    );
    assert_eq!(state.status().sequence, 2);
    assert!(state.capture().is_none());
}

#[test]
fn wreck_and_getaway_receipts_fold_once_and_preserve_opaque_source_siblings() {
    let data=source_data().patched([SavePatch::from_raw(&["jobs","done","wreck"],"7")]).unwrap();
    let seed=Seed::read(&data).unwrap();
    let runtime=NativeMissionRuntime::new(1,seed.progress(),Lang::En).unwrap();
    let mut state=State::new_with_pub_work(seed,runtime.scope().clone());
    let after=Progress{earned:seed.progress().earned+800.,..seed.progress()};
    let events=[Event::<Key>::WreckDone{paid:800.,pubs_rep:5.}];
    assert_eq!(state.observe_work(1,after,None,None,None,Some(Some(8.)),None,None,None,None,events.iter()),Ok(Observed::Applied));
    assert_eq!(state.observe_work(1,after,None,None,None,Some(Some(8.)),None,None,None,None,events.iter()),Ok(Observed::Duplicate));
    assert_eq!(state.status().wreck_done,Some(8.));
    let saved=state.capture().unwrap().patch(data.clone()).unwrap();
    let reloaded=Seed::read(&saved).unwrap();
    assert_eq!(reloaded.wreck_done(),Ok(8.));
    assert_eq!(reloaded.progress().earned,after.earned);
    for path in [&["jobs","done","other"][..],&["jobs","opaque"][..]] { assert_eq!(saved.field_raw(path).unwrap().map(|r|r.get().to_owned()),data.field_raw(path).unwrap().map(|r|r.get().to_owned())); }
    let after_getaway=Progress{earned:after.earned+900.,..after};
    let getaway=[Event::<Key>::GetawayDone{paid:900.,pubs_rep:8.}];
    assert_eq!(state.observe_work(2,after_getaway,None,None,None,None,Some(Some(1.)),None,None,None,getaway.iter()),Ok(Observed::Applied));
    assert_eq!(state.observe_work(2,after_getaway,None,None,None,None,Some(Some(1.)),None,None,None,getaway.iter()),Ok(Observed::Duplicate));
    assert_eq!(state.status().pubs,53.);
    let completed=state.capture().unwrap().patch(saved).unwrap();
    let completed_seed=Seed::read(&completed).unwrap();
    assert_eq!(completed_seed.wreck_done(),Ok(8.));assert_eq!(completed_seed.getaway_done(),Ok(1.));
    assert_eq!(completed_seed.progress().earned,after_getaway.earned);
    assert_eq!(completed.field_raw(&["jobs","opaque"]).unwrap().unwrap().get(),data.field_raw(&["jobs","opaque"]).unwrap().unwrap().get());
    let bad=data.patched([SavePatch::from_raw(&["jobs","done","wreck"],r#"{"future":"opaque"}"#)]).unwrap();
    assert_eq!(Seed::read(&bad).unwrap().wreck_done(),Err(super::super::saves::mission::Unavailable::WreckCounter));
}

#[test]
fn ambulance_completion_pays_only_owned_counter_and_preserves_opaque_source_fields(){
    let data=source_data().patched([SavePatch::from_raw(&["jobs","done","ambulance"],"3")]).unwrap();
    let seed=Seed::read(&data).unwrap();let runtime=NativeMissionRuntime::new(1,seed.progress(),Lang::En).unwrap();
    let mut state=State::new_with_service_work(seed,runtime.scope().clone());
    let before=state.progress();let after=Progress{earned:before.earned+330.,..before};
    let events=[Event::<Key>::AmbulanceDone{paid:330.}];
    assert_eq!(state.observe_work(1,after,None,None,None,None,None,Some(Some(4.)),None,None,events.iter()),Ok(Observed::Applied));
    assert_eq!(state.status().ambulance_done,Some(4.));assert_eq!(state.standing().of(Faction::Taxis),seed.standing().of(Faction::Taxis));assert_eq!(state.standing().of(Faction::Pubs),seed.standing().of(Faction::Pubs));
    let saved=state.capture().unwrap().patch(data.clone()).unwrap();assert_eq!(Seed::read(&saved).unwrap().ambulance_done(),Ok(4.));
    for path in [&["jobs","done","other"][..],&["jobs","opaque"][..],&["rep"][..]]{assert_eq!(saved.field_raw(path).unwrap().map(|v|v.get().to_owned()),data.field_raw(path).unwrap().map(|v|v.get().to_owned()));}
    assert_eq!(state.observe_work(1,after,None,None,None,None,None,Some(Some(4.)),None,None,events.iter()),Ok(Observed::Duplicate));
    assert_eq!(state.status().ambulance_done,Some(4.));assert_eq!(Seed::read(&saved).unwrap().ambulance_done().unwrap(),4.);
    let unknown=data.patched([SavePatch::from_raw(&["jobs","done","ambulance"],r#"{"future":"\ud800"}"#)]).unwrap();
    let unowned=Seed::read(&unknown).unwrap();assert_eq!(unowned.ambulance_done(),Err(crate::saves::mission::Unavailable::AmbulanceCounter));assert!(unowned.courier_done().is_ok());
    assert!(State::new_with_service_work(unowned,runtime.scope().clone()).capture().is_none());
}
#[test]
fn fire_call_receipt_patches_only_its_source_counter_and_preserves_patient_and_opaque_fields(){
 let data=source_data().patched([SavePatch::from_raw(&["jobs","done","fire"],"2"),SavePatch::from_raw(&["jobs","done","ambulance"],"3")]).unwrap();let seed=Seed::read(&data).unwrap();let runtime=NativeMissionRuntime::new(1,seed.progress(),Lang::En).unwrap();let mut state=State::new_with_service_work(seed,runtime.scope().clone());
 let before=state.progress();let after=Progress{earned:before.earned+697.,..before};let events=[Event::<Key>::FireDone{paid:697.}];
 assert_eq!(state.observe_work(1,after,None,None,None,None,None,None,Some(Some(3.)),None,events.iter()),Ok(Observed::Applied));assert_eq!(state.observe_work(1,after,None,None,None,None,None,None,Some(Some(3.)),None,events.iter()),Ok(Observed::Duplicate));
 let saved=state.capture().unwrap().patch(data.clone()).unwrap();let read=Seed::read(&saved).unwrap();assert_eq!(read.fire_done(),Ok(3.));assert_eq!(read.ambulance_done(),Ok(3.));assert_eq!(read.progress().earned,after.earned);
 for path in [&["jobs","done","ambulance"][..],&["jobs","done","other"][..],&["jobs","opaque"][..],&["rep"][..]]{assert_eq!(saved.field_raw(path).unwrap().map(|v|v.get().to_owned()),data.field_raw(path).unwrap().map(|v|v.get().to_owned()));}
 let unknown=data.patched([SavePatch::from_raw(&["jobs","done","fire"],r#"{"future":"\ud800"}"#)]).unwrap();assert_eq!(Seed::read(&unknown).unwrap().fire_done(),Err(crate::saves::mission::Unavailable::FireCounter));
}
