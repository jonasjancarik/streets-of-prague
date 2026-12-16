// Actual native owners/controllers with focused analytic NativeKnown world.
// This does not install a GPU asset or mint live resource readiness.
#[allow(dead_code)]
#[path = "../src/native_crowd.rs"]
mod native_crowd;
#[allow(dead_code)]
#[path = "../src/native_motion.rs"]
mod native_motion;
#[allow(dead_code)]
#[path = "../src/native_motion_bridge.rs"]
mod native_motion_bridge;
#[allow(dead_code)]
#[path = "../src/native_funicular_passenger.rs"]
mod native_funicular_passenger;
#[allow(dead_code)]
#[path = "../src/native_person_contacts.rs"]
mod native_person_contacts;
#[allow(dead_code)]
#[path = "../src/native_traffic.rs"]
mod native_traffic;
#[allow(dead_code)]
#[path = "../src/native_city_continuation.rs"]
mod native_city_continuation;
#[cfg(feature="rapier-physics")]
mod native_physics{pub use sop_physics::*;}
use native_crowd::NativeCrowd;
use native_motion::NativeMotion;
use native_motion_bridge::{NativeMotionBridge, PresentationReadiness, cycles};
use native_traffic::{Candidates, Density, Frame, NativeTraffic, Profile, VehicleAdmission};
use serde_json::json;
use sop_core::{
    city_identity::CityIds,
    crowd::Wardrobe,
    driving::{Car, Controls},
    network::{DriveGraph, GraphBudget, GraphLimits, WalkGraph},
    play::{Game, Ground, PlayOptions},
    traffic::traffic_wanted,
};
use std::cell::Cell;
struct World {
    edge: bool,
}
#[test]
fn carried_parcel_uses_the_same_ground_list_and_refuses_unready_drop_atomically() {
    use sop_core::driving::cycle::bags::{BagColour, Carried};
    let budget = GraphBudget::new(GraphLimits::default());
    let mut contacts = cycles::NativeCycleContacts::new(&budget).unwrap();
    let mut carried = Carried::default();
    carried.carry(Some(BagColour::Parcel));
    let world = World { edge: true };
    assert!(
        contacts
            .put_down_bag(&mut carried, [25., 0.], 0.3, &world)
            .is_err()
    );
    assert_eq!(carried.carried(), Some(BagColour::Parcel));
    assert!(contacts.bags().is_empty());
    let id = contacts
        .put_down_bag(&mut carried, [3., 4.], 0.3, &world)
        .unwrap()
        .unwrap();
    assert!(carried.carried().is_none());
    assert_eq!(contacts.bags().len(), 1);
    assert_eq!(contacts.bags()[0].id, id);
    assert_eq!(contacts.bag_poses()[0].colour, BagColour::Parcel);
    assert_eq!(contacts.bag_poses()[0].model[3], [3., 0., -4., 1.]);
    contacts.take_bag(id, &mut carried).unwrap();
    assert_eq!(carried.carried(), Some(BagColour::Parcel));
    assert!(contacts.bags().is_empty() && contacts.bag_poses().is_empty());
    assert!(contacts.take_bag(id, &mut carried).is_err());
    assert_eq!(carried.carried(), Some(BagColour::Parcel));
}
impl Ground for World {
    fn ready_region(&self,b:[[f64;2];2])->bool{b.iter().flatten().all(|v|v.is_finite())&&(0..2).all(|a|b[0][a]<=b[1][a])&&(!self.edge||b[1][0]<20.)}
    fn height(&self, _: f64, _: f64) -> f64 {
        0.
    }
    fn solid(&self, _: f64, _: f64) -> bool {
        false
    }
    fn ready(&self, x: f64, _: f64) -> bool {
        !self.edge || x < 20.
    }
}
struct BagProbe<'a> {
    world: &'a World,
    bag: [f64; 2],
    sampled: Cell<bool>,
}
impl Ground for BagProbe<'_> {
    fn ready(&self, x: f64, y: f64) -> bool {
        self.world.ready(x, y)
    }
    fn solid(&self, x: f64, y: f64) -> bool {
        self.world.solid(x, y)
    }
    fn height(&self, x: f64, y: f64) -> f64 {
        if [x, y] == self.bag {
            self.sampled.set(true);
        }
        self.world.height(x, y)
    }
}
struct PresentationUnavailable;
impl Ground for PresentationUnavailable {
    fn ready(&self, _: f64, _: f64) -> bool {
        false
    }
    fn height(&self, _: f64, _: f64) -> f64 {
        panic!("unavailable presentation must not sample missing support")
    }
    fn solid(&self, _: f64, _: f64) -> bool {
        panic!("presentation must not query collision")
    }
}
struct InvalidPresentationHeight;
impl Ground for InvalidPresentationHeight {
    fn height(&self, _: f64, _: f64) -> f64 {
        f64::NAN
    }
    fn solid(&self, _: f64, _: f64) -> bool {
        panic!("presentation must not query collision")
    }
}
fn frame<'a>(
    g: &'a Game,
    edges: &'a [std::sync::Arc<sop_core::network::DriveEdge>],
    off: &'a mut dyn FnMut(f64, f64) -> bool,
) -> Frame<'a> {
    Frame {
        game: g,
        dt: 1. / 60.,
        clock: 0.,
        density: Density {
            graphics: 1. / f64::from(traffic_wanted(0.).unwrap()),
            country: 1.,
            quiet: false,
        },
        edges: Candidates::Ready(edges),
        offscreen: off,
        profile: Profile::NativeKnownActors,
    }
}
#[test]
fn actual_cycle_shunt_ejects_into_same_crowd_then_coasts_and_holds_same_leases() {
    cycle_contact_order(false,false);
}
#[test]
fn after_bags_hook_failure_skips_both_passes_and_cannot_replay_the_partial_step() {
    cycle_contact_order(true,false);
}
#[cfg_attr(not(feature="rapier-physics"),allow(unused_variables,reason="External receiver case is feature gated"))]
fn cycle_contact_order(fail_hook:bool,external:bool){cycle_contact_mode(fail_hook,external,0);}
fn cycle_contact_mode(fail_hook: bool,external:bool,mode:u8){cycle_contact_kind(fail_hook,external,mode,"bike");}
fn cycle_contact_kind(fail_hook:bool,external:bool,mode:u8,kind:&str) {
    #[cfg(not(feature="rapier-physics"))]
    let _ = external;
    let f: serde_json::Value = serde_json::from_slice(include_bytes!(
        "../../../tests/fixtures/cycle_admission.json"
    ))
    .unwrap();
    let case = f["cases"]
        .as_array()
        .unwrap()
        .iter()
        .find(|c| {
            c["kind"] == kind
                && c["box"] == true
                && c["wardrobe"]["cold"] == 0
                && c["wardrobe"]["warm"] == 0.4
        })
        .unwrap();
    let budget = GraphBudget::new(GraphLimits::default());
    let ids = CityIds::new(&budget, 1024).unwrap();
    let mut drive = DriveGraph::with_budget(budget.clone());
    let _db = drive
        .add_batch(serde_json::from_value(f["raws"].clone()).unwrap())
        .unwrap();
    let mut walk = WalkGraph::with_budget(budget.clone());
    let _wb=walk.add_batch(serde_json::from_value(json!([{"id":"walk","u":"w0","v":"w1","pts":[[-30,-3],[0,-3],[30,-3],[60,-3],[100,-3]],"hw":"footway","width":4}])).unwrap()).unwrap();
    let mut crowd = NativeCrowd::new_with_capacity(&walk, ids.clone(), 1, 8).unwrap();
    assert_eq!(crowd.spare_ejections(), 7);
    let mut traffic = NativeTraffic::new(&drive, ids.clone(), Default::default()).unwrap();
    let mut motion = NativeMotion::with_graph(Default::default(), &sop_core::network::GraphBudget::new(Default::default())).unwrap();
    let mut bridge = NativeMotionBridge::new(&sop_core::network::GraphBudget::new(Default::default())).unwrap();
    let mut state = cycles::NativeCycleContacts::new(&budget).unwrap();
    let mut contacts =
        native_person_contacts::NativePersonContacts::new(Default::default()).unwrap();
    let edges = [drive.edges()[0].clone()];
    let mut game = Game::default();
    let world = World { edge: false };
    let draws = Cell::new(0usize);
    let mut r = || {
        let v = case["random"][draws.get()].as_f64().unwrap_or(0.5);
        draws.set(draws.get()+1);
        v
    };
    let mut off = |_, _| false;
    let wardrobe = Wardrobe::default();
    let admission = VehicleAdmission {
        wardrobe,
        spare_ejections: crowd.spare_ejections(),
    };
    traffic
        .initialize_vehicles(
            &drive,
            &world,
            &mut frame(&game, &edges, &mut off),
            &mut r,
            admission,
            &mut |_| true,
        )
        .unwrap();
    let original = traffic.cycle_poses()[0];
    assert!(original.wheels.is_none(), "logical route traffic has no physical wheel sample");
    assert_eq!(original.kind,if kind=="moto"{sop_core::two_wheel::Kind::Moto}else{sop_core::two_wheel::Kind::Bike});
    let id = original.id;
    assert_eq!(original.rider.unwrap().seed, None);
    // Source peer selection affects only the picture. The same hidden
    // vehicle below must still take the contact and eject its real rider.
    let hidden = Cell::new(0);
    let initial_draws = draws.get();
    bridge.advance_cycle_picture(&mut traffic, &mut motion, 0.1, &|_| false, &|v| {
        assert_eq!(v.id(), id);
        hidden.set(hidden.get() + 1);
        false
    }).unwrap();
    assert_eq!(hidden.get(), 1);
    assert_eq!(traffic.cycle_poses()[0].ride, original.ride);
    assert_eq!(traffic.cycle_poses()[0].rider, original.rider);
    assert_eq!(draws.get(), initial_draws);
    let before =
        json!({"traffic":traffic.status(),"bridge":bridge.status(&motion),"ids":ids.available()});
    assert_eq!(
        bridge
            .presentation_readiness(&motion, &mut traffic, &PresentationUnavailable)
            .unwrap(),
        PresentationReadiness::SupportUnavailable
    );
    assert_eq!(
        json!({"traffic":traffic.status(),"bridge":bridge.status(&motion),"ids":ids.available()}),
        before
    );
    assert_eq!(
        bridge
            .presentation_readiness(&motion, &mut traffic, &world)
            .unwrap(),
        PresentationReadiness::Ready
    );
    crowd
        .prepare_first(&walk, &world, [-20., -3.], wardrobe, &mut r)
        .unwrap();
    let civilian = crowd.admit(&world, &mut |_| true).unwrap().unwrap();
    assert_eq!(crowd.spare_ejections(), 7);
    game.driving = true;
    game.car = Car::new(original.x - 2.8, original.y + 0.05, 0.);
    game.car.vx = 16.;
    game.tick_with_options(
        &world,
        Controls::default(),
        1. / 60.,
        PlayOptions {
            external_person_contacts: true,
            ..Default::default()
        },
    );
    #[cfg(feature="rapier-physics")]
    if external {
        let car=&traffic.vehicle(id).unwrap().car;
        let mut requests=[None;8];
        requests[0]=Some(native_crowd::rider_reservation::Request{id,rider:car.cycle_rider().unwrap(),bag:car.courier.is_some(),region:[[car.x-8.,car.y-8.],[car.x+8.,car.y+8.]]});
        let before_ids=ids.available();
        state.reserve_external((7,1),&mut crowd,&walk,&world,&requests,&mut |_|true).unwrap();
        assert_eq!(ids.available(),before_ids-1);
        assert!(crowd.reserve_mission(&walk,7).is_err(),"actual rider credit cannot be stolen");
        // Explicit solved-receipt receiver fixture: no live physics/contact claim.
        // The setup tick installed a Source solver. Transfer its motion
        // before installing the receipt. Two owners must fail reconciliation.
        let prior = game.car.physical.take().unwrap();
        let handoff = prior.handoff(&game.car).unwrap();
        drop(prior);
        game.car.external_motion=Some(sop_core::driving::ExternalMotion {wheel_count:4,owner:7,sequence:1,linear_velocity:handoff.linear_velocity,angular_velocity:handoff.angular_velocity,wheel_rotation:[0.;4],wheel_steering:[0.;4],wheel_contact:handoff.contact,suspension_length:[0.1;4],up:handoff.axes[2][2],sleeping:false});
        let mut records=[None;32];
        records[0]=Some(native_motion::ExternalContact{source:native_motion::Key::Foreground,response:native_motion::ExternalResponse::LegacyRelay,other:native_motion::Key::City(id),owner:7,sequence:1,
            contact:sop_core::driving::body_contact::Contact{hit:6.,point:[car.x,car.y],normal:[1.,0.],impulse:true},impulse:[900.,0.],incoming_velocity:[6.,0.],other_velocity:[0.;2]});
        if mode>0 {
            let v=traffic.vehicle_mut(id).unwrap();
            v.car.external_motion=Some(sop_core::driving::ExternalMotion{wheel_count:2,owner:7,sequence:1,linear_velocity:[v.car.vx,v.car.vy,0.],angular_velocity:[0.;3],wheel_rotation:[1.25,0.625,0.,0.],wheel_steering:[0.12,0.,0.,0.],wheel_contact:[true,true,false,false],suspension_length:[0.1,0.1,0.,0.],up:1.,sleeping:false});
            records[0].as_mut().unwrap().response=native_motion::ExternalResponse::AlreadySolved;
            if mode==2 {let c=records[0].as_mut().unwrap();std::mem::swap(&mut c.source,&mut c.other);c.contact.normal=[-1.,0.];c.other_velocity=[6.,0.];}
            if mode==3 {v.car.publish_external_cycle(0.,false,Some(sop_core::two_wheel::Fall::Over)).unwrap();records[0]=None;}
            let travel=[v.car.travel[0],v.car.travel[1]];
            traffic.install_r2_movers(7,1,[id]).unwrap();
            traffic.refresh_poses(&world).unwrap();
            let pose=traffic.cycle_poses()[0];
            assert_eq!(pose.id,id);
            let wheels=pose.wheels.expect("physical wheel sample before release");
            assert_eq!(wheels.rotation,[1.25,0.625]);
            assert_eq!(wheels.steering,[0.12,0.]);
            assert_eq!(wheels.travel,travel);
        }
        motion.queue_external_contacts(7,1,&records).unwrap();
        if mode==3 {motion.queue_external_falls(7,1,std::iter::once((id,[0.,0.]))).unwrap();}
    }
    motion
        .advance_loose_guarded(&world, 1. / 60., false)
        .unwrap();
    crowd.prepare_frame(&world).unwrap();
    let admission = VehicleAdmission {
        wardrobe,
        spare_ejections: crowd.spare_ejections(),
    };
    let receipt = bridge
        .step_traffic_with_vehicles(
            &drive,
            &world,
            &mut traffic,
            &motion,
            &mut frame(&game, &edges, &mut off),
            crowd.pre_traffic(),
            &mut r,
            admission,
            &mut |_| true,
        )
        .unwrap();
    assert!(receipt.updated);
    crowd
        .update_before_contacts(
            &walk,
            &world,
            &game,
            &traffic,
            &motion,
            1. / 60.,
            true,
            1.,
            false,
            &mut r,
            &mut |_, _| true,
        )
        .unwrap();
    let hook_calls=Cell::new(0usize);
    #[cfg(feature="rapier-physics")]
    if mode==4||mode==5{
        let before_elapsed=game.elapsed;let before_sequence=traffic.step_sequence();let before_ids=ids.available();
        let before_graph=budget.usage().bytes;
        let mut last_draws=None;
        for _ in 0..2{
            let error=bridge.collide_owned_with_cycles_after_bags(&mut motion,&mut traffic,&mut game,&world,&mut state,&mut cycles::Inputs{crash:None,crowd:&mut crowd,graph:&walk,wardrobe,random:&mut r,ready:&mut |_|false},|_,_,_,_|{hook_calls.set(hook_calls.get()+1);Ok(())}).unwrap_err();
            assert!(matches!(error,native_motion_bridge::Error::Held));
            assert!(bridge.fault().is_none()&&motion.fatal().is_none());
            assert_eq!(game.elapsed,before_elapsed);assert_eq!(traffic.step_sequence(),before_sequence);assert_eq!(ids.available(),before_ids);
            assert!(motion.loose().is_empty()&&state.events().is_empty()&&state.bags().is_empty());
            assert!(traffic.vehicle(id).unwrap().car.rider.is_some());
            if let Some(draws_before)=last_draws{assert_eq!(draws.get(),draws_before,"held birth cannot reroll Source choices");}last_draws=Some(draws.get());
        }
        assert_eq!(hook_calls.get(),1,"Bags/mission prefix executes once");
        if mode==5{
            assert!(crowd.pending().is_some());
            let held_bytes=budget.usage().bytes;
            state.cancel_external(&mut crowd).unwrap();
            assert!(crowd.pending().is_none()&&!state.held());
            assert_eq!(ids.available(),before_ids+1,"unused original lease returns on cancellation");
            assert!(budget.usage().bytes<held_bytes&&budget.usage().bytes<=before_graph);
            assert!(traffic.vehicle(id).unwrap().car.rider.is_some());
            assert!(motion.loose().is_empty()&&state.events().is_empty()&&state.bags().is_empty());
            state.cancel_external(&mut crowd).unwrap();
            assert_eq!(ids.available(),before_ids+1,"cancellation acknowledges once");
            drop(state);drop(bridge);drop(motion);drop(traffic);drop(crowd);
            assert_eq!(ids.available(),1024);return;
        }
        eprintln!("actual contact phase record={}B motionCursor={}B bridgeCursor={}B heldGraphDelta={}B actualBirth={}",native_city_continuation::contact_record_bytes(),NativeMotion::continuation_bytes(),NativeMotionBridge::continuation_bytes(),budget.usage().bytes-before_graph,state.status()["actual_birth"]);
    }
    bridge
        .collide_owned_with_cycles_after_bags(
            &mut motion,
            &mut traffic,
            &mut game,
            &world,
            &mut state,
            &mut cycles::Inputs {
                crash: None,
                crowd: &mut crowd,
                graph: &walk,
                wardrobe,
                random: &mut r,
                ready: &mut |_| true,
            },
            |input, host, traffic, motion| {
                hook_calls.set(hook_calls.get()+1);
                assert!(traffic.vehicle(id).unwrap().car.rider.is_some());
                assert!(motion.loose().is_empty());
                assert!(motion.events().is_empty());
                assert_eq!(input.crowd.poses().len(), 1);
                assert_eq!(input.crowd.poses()[0].id, civilian);
                assert!(host.driving);
                Ok(())
            },
        )
        .unwrap();
    assert_eq!(hook_calls.get(),1);
    if mode!=3{assert!(motion.events().iter().any(|e|e.detached==Some(id)||e.detached_source==Some(id)));}else{assert!(motion.events().is_empty());}
    assert_eq!(state.events().len(), 1);
    let event = state.events()[0];
    assert_eq!(event.car, id);
    assert_ne!(event.person, civilian);
    assert!(event.bag.is_some());
    assert_eq!(traffic.agents().len(), 0);
    assert!(crowd.contact_person(event.person).is_some_and(|(p,held)| !held && p.state == sop_core::crowd::State::Down));
    assert_eq!(motion.loose().len(), 1);
    assert_eq!(motion.loose()[0].vehicle().id(), id);
    assert!(motion.loose()[0].vehicle().car.physical.is_none());
    assert_eq!(motion.loose()[0].vehicle().car.rider, None);
    contacts
        .step(
            &mut crowd,
            &mut game,
            &traffic,
            &motion,
            &world,
            1. / 60.,
            true,
            &mut r,
        )
        .unwrap();
    crowd.refresh(&world).unwrap();
    let fallen = crowd.poses().iter().find(|p| p.id == event.person).unwrap();
    assert_eq!(fallen.state, sop_core::crowd::State::Down);
    assert!(fallen.then.is_some());
    #[cfg(feature="rapier-physics")]
    if external {
        assert_eq!(event.external,Some((7,1)));
        if mode>0{let c=&motion.loose()[0].vehicle().car;assert!(c.speed()<20.,"already-solved finite body must receive no legacy impulse");}
        assert_eq!(event.source_look,Some(fallen.appearance.look));
        assert_eq!(fallen.rider_seed,original.rider.unwrap().seed);
        assert_eq!(state.bags()[0].age,0.);
        assert_eq!(ids.available(),1021,"only actual car, ambient and fallen actor own IDs");
        assert_eq!(crowd.spare_ejections(),6);
        let after=ids.available();
        state.cancel_external(&mut crowd).unwrap();
        assert_eq!(ids.available(),after,"unused credits already released once");
        assert!(state.events().len()==1&&state.events()[0].bag.is_some());
        return;
    }
    assert_eq!(fallen.rider_seed, None);
    // Two completed credits can reach render during the next admission.
    // Preserve the unsolved body's exact birth pose until first readback.
    let before_lean = motion.loose()[0].vehicle().car.lean();
    let seen = std::cell::Cell::new(false);
    bridge
        .advance_cycle_presentation_owned(&mut traffic, &mut motion, 2. / 60., &|key| {
            if key == id { seen.set(true); }
            key == id
        })
        .unwrap();
    assert!(seen.get());
    assert_eq!(motion.loose()[0].vehicle().car.lean(), before_lean);
    bridge
        .advance_cycle_presentation(&mut traffic, &mut motion, 1. / 60.)
        .unwrap();
    bridge
        .refresh_poses_with_cycles(&motion, &mut traffic, &world, &mut state)
        .unwrap();
    assert_eq!(bridge.loose_poses().len(), 0);
    assert_eq!(bridge.loose_cycle_poses().len(), 1);
    let loose = bridge.loose_cycle_poses()[0];
    assert_eq!(loose.id, id);
    assert_eq!(loose.courier, None);
    assert_eq!(loose.rider, None);
    assert_eq!(state.bag_poses().len(), 1);
    assert_eq!(state.bag_poses()[0].age, 0.);
    assert_eq!(ids.available(), 1021);
    let available = ids.available();
    // The same CPU objects/leases survive pause/GPU-resource-only recreation.
    let before = serde_json::to_value(state.bag_poses()).unwrap();
    let stamp = state.stamp();
    game.paused = true;
    assert!(
        !motion
            .advance_loose_guarded(&world, 1. / 60., true)
            .unwrap()
    );
    let receipt = bridge
        .step_traffic_with_vehicles(
            &drive,
            &world,
            &mut traffic,
            &motion,
            &mut frame(&game, &edges, &mut off),
            &[],
            &mut r,
            admission,
            &mut |_| true,
        )
        .unwrap();
    assert!(!receipt.updated);
    bridge
        .collide_owned_with_cycles_after_bags(
            &mut motion,
            &mut traffic,
            &mut game,
            &world,
            &mut state,
            &mut cycles::Inputs {
                crash: None,
                crowd: &mut crowd,
                graph: &walk,
                wardrobe,
                random: &mut r,
                ready: &mut |_| true,
            },
            |_, _, _, _| panic!("held/initialization must not invoke the mission hook"),
        )
        .unwrap();
    assert_eq!(state.stamp(), stamp);
    assert_eq!(state.bags()[0].age, 0.);
    game.paused = false;
    bridge
        .refresh_poses_with_cycles(&motion, &mut traffic, &world, &mut state)
        .unwrap();
    assert_eq!(serde_json::to_value(state.bag_poses()).unwrap(), before);
    assert_eq!(ids.available(), available);
    let retained = json!({"traffic":traffic.status(),"bridge":bridge.status(&motion),"contacts":state.status(),"crowd":crowd.status(),"ids":ids.available()});
    assert_eq!(
        bridge
            .presentation_readiness(&motion, &mut traffic, &PresentationUnavailable)
            .unwrap(),
        PresentationReadiness::SupportUnavailable
    );
    assert_eq!(
        json!({"traffic":traffic.status(),"bridge":bridge.status(&motion),"contacts":state.status(),"crowd":crowd.status(),"ids":ids.available()}),
        retained
    );
    // The existing source bag samples real height BEFORE the mission boundary.
    // No special Bag constructor is used: it came from the contact above.
    let bag = state.bags()[0];
    let probe = BagProbe {
        world: &world,
        bag: [bag.x, bag.y],
        sampled: Cell::new(false),
    };
    motion
        .advance_loose_guarded(&probe, 1. / 60., false)
        .unwrap();
    bridge
        .step_traffic_with_vehicles(
            &drive,
            &probe,
            &mut traffic,
            &motion,
            &mut frame(&game, &edges, &mut off),
            &[],
            &mut r,
            admission,
            &mut |_| true,
        )
        .unwrap();
    crowd
        .update_before_contacts(
            &walk,
            &probe,
            &game,
            &traffic,
            &motion,
            1. / 60.,
            true,
            1.,
            false,
            &mut r,
            &mut |_, _| true,
        )
        .unwrap();
    probe.sampled.set(false);
    let mut calls = 0;
    let result = bridge.collide_owned_with_cycles_after_bags(
        &mut motion,
        &mut traffic,
        &mut game,
        &probe,
        &mut state,
        &mut cycles::Inputs {
                crash: None,
            crowd: &mut crowd,
            graph: &walk,
            wardrobe,
            random: &mut r,
            ready: &mut |_| true,
        },
        |input, _, traffic, motion| {
            calls += 1;
            assert!(
                probe.sampled.get(),
                "actual bag height update precedes mission callback"
            );
            assert!(traffic.agents().is_empty());
            assert_eq!(motion.loose()[0].vehicle().id(), id);
            assert!(input.crowd.poses().iter().any(|p| p.id == event.person));
            if fail_hook {
                Err(native_motion_bridge::Error::BeforeContacts)
            } else {
                Ok(())
            }
        },
    );
    assert_eq!(calls, 1);
    assert_eq!(state.bags()[0].age, 1. / 60.);
    assert!(state.events().is_empty(), "previous ejection not replayed");
    if fail_hook {
        assert!(matches!(
            result,
            Err(native_motion_bridge::Error::BeforeContacts)
        ));
        assert!(motion.events().is_empty());
        assert!(bridge.fault().is_some());
        let age = state.bags()[0].age;
        let result = bridge.collide_owned_with_cycles_after_bags(
            &mut motion,
            &mut traffic,
            &mut game,
            &probe,
            &mut state,
            &mut cycles::Inputs {
                crash: None,
                crowd: &mut crowd,
                graph: &walk,
                wardrobe,
                random: &mut r,
                ready: &mut |_| true,
            },
            |_, _, _, _| {
                calls += 1;
                Ok(())
            },
        );
        assert!(matches!(
            result,
            Err(native_motion_bridge::Error::BeforeContacts)
        ));
        assert_eq!(calls, 1);
        assert_eq!(state.bags()[0].age, age);
        assert_eq!(motion.loose()[0].vehicle().id(), id);
        assert!(ids.is_live(id) && ids.is_live(event.person));
        return;
    }
    result.unwrap();
    assert!(!motion.frame_pending());
    assert_eq!(
        bridge
            .presentation_readiness(&motion, &mut traffic, &world)
            .unwrap(),
        PresentationReadiness::Ready
    );
    let x = loose.x;
    motion
        .advance_loose_guarded(&world, 1. / 60., false)
        .unwrap();
    assert_ne!(motion.loose()[0].vehicle().car.x, x);
    motion.finish_frame_without_contacts().unwrap();
    bridge.refresh_poses(&motion, &mut traffic, &world).unwrap();
    let x = motion.loose()[0].vehicle().car.x;
    motion
        .advance_loose_guarded(&World { edge: true }, 1. / 60., false)
        .unwrap();
    assert!(motion.loose()[0].held());
    assert_eq!(motion.loose()[0].vehicle().car.x, x);
    assert_eq!(motion.loose()[0].vehicle().id(), id);
    motion.finish_frame_without_contacts().unwrap();
    bridge
        .refresh_poses(&motion, &mut traffic, &World { edge: true })
        .unwrap();
    assert_eq!(bridge.loose_cycle_poses()[0].id, id);
    assert_eq!(ids.available(), available);
    motion
        .advance_loose_guarded(&world, 1. / 60., false)
        .unwrap();
    assert!(!motion.loose()[0].held());
    motion.finish_frame_without_contacts().unwrap();
    assert_eq!(motion.loose()[0].vehicle().id(), id);
    // A provider claiming ready but returning invalid heights is NOT a GPU
    // readiness interruption. Keep the packets, latch the genuine fault.
    let retained = serde_json::to_value(bridge.loose_cycle_poses()).unwrap();
    assert!(matches!(
        bridge.presentation_readiness(&motion, &mut traffic, &InvalidPresentationHeight),
        Err(native_motion_bridge::Error::Pose)
    ));
    assert!(bridge.fault().is_some());
    assert_eq!(
        serde_json::to_value(bridge.loose_cycle_poses()).unwrap(),
        retained
    );
    assert_eq!(ids.available(), available);
    assert!(crowd.retire(event.person));
    assert!(crowd.retire(civilian));
    assert_eq!(ids.available(), 1023);
    drop(bridge);
    drop(motion);
    drop(traffic);
    assert_eq!(ids.available(), 1024);
}

#[cfg(feature="rapier-physics")]
#[test]
fn r2_count_reservation_reaches_the_same_contact_step_once(){cycle_contact_order(false,true);}

#[cfg(feature="rapier-physics")]
#[test]
fn r2_solved_rider_both_pair_orders_and_natural_fall_use_one_credit_and_no_impulse_relay(){for mode in 1..=3{cycle_contact_mode(false,true,mode);}}

#[cfg(feature="rapier-physics")]
#[test]
fn r2_solved_moto_both_pair_orders_and_natural_fall_preserve_source_rider_and_box(){for mode in 1..=3{cycle_contact_kind(false,true,mode,"moto");}}

#[cfg(feature="rapier-physics")]
#[test]
fn actual_held_r2_birth_resumes_original_pair_without_replaying_prefix_or_rng(){std::thread::Builder::new().stack_size(1024*1024).spawn(||cycle_contact_mode(false,true,4)).unwrap().join().unwrap();}

#[cfg(feature="rapier-physics")]
#[test]
fn cancelled_actual_r2_birth_releases_pending_person_graph_and_unused_lease_once(){cycle_contact_mode(false,true,5);}

// Genuine shared foreground proof required by actual Traffic.
mod native_player_vehicle {pub use sop_app::road_player::OriginalRetired;}
#[allow(dead_code)]
#[path="../src/native_fires.rs"]
mod native_fires;

#[test]
fn completed_fires_is_not_replayed_by_held_population_scatter(){
    use native_city_continuation::{CityContinuation,Phase};
    use sop_core::{network::{DriveGraph,WalkGraph},play::Ground,crowd::{Wardrobe,population::{Settings,Sampler}}};
    struct Floor;impl Ground for Floor{fn height(&self,_:f64,_:f64)->f64{0.}fn solid(&self,_:f64,_:f64)->bool{false}}
    struct Effects{particles:usize}
    impl native_fires::Host for Effects{
        fn body(&self,_:sop_core::fire::Key)->Result<Option<native_fires::Body>,sop_core::network::NetworkError>{Ok(None)}
        fn candidates(&self,_:&mut dyn FnMut(native_fires::Body)->Result<(),sop_core::network::NetworkError>)->Result<(),sop_core::network::NetworkError>{Ok(())}
        fn awaited(&self,_:sop_core::fire::Key)->Result<bool,sop_core::network::NetworkError>{unreachable!()}
        fn preflight(&mut self,_:native_fires::Body,_:bool,_:bool)->Result<native_fires::Admission,sop_core::network::NetworkError>{unreachable!()}
        fn ignite(&mut self,_:sop_core::fire::Key,_:&mut impl FnMut()->f64)->Result<bool,sop_core::network::NetworkError>{unreachable!()}
        fn burn(&mut self,_:sop_core::fire::Key,_:sop_core::fire::Burn)->Result<(),sop_core::network::NetworkError>{unreachable!()}
        fn blast(&mut self,_:sop_core::fire::Key,_:bool,_:&mut Vec<(native_fires::Body,bool)>,_:&mut impl FnMut()->f64)->Result<bool,sop_core::network::NetworkError>{unreachable!()}
        fn spread(&mut self,_:sop_core::fire::Key,_:bool,_:&mut Vec<(native_fires::Body,bool)>,_:&mut impl FnMut()->f64)->Result<(),sop_core::network::NetworkError>{unreachable!()}
        fn emit(&mut self,_:native_fires::Body,_:&mut sop_core::fire::Blaze,_:f64,_:f64,_:f64,_:&mut impl FnMut()->f64)->Result<(),sop_core::network::NetworkError>{unreachable!()}
        fn steam(&mut self,_:native_fires::Body,_:&mut sop_core::fire::Blaze,_:f64,_:&mut impl FnMut()->f64)->Result<(),sop_core::network::NetworkError>{unreachable!()}
        fn fireball(&mut self,_:native_fires::Body,_:&mut impl FnMut()->f64)->Result<(),sop_core::network::NetworkError>{unreachable!()}
        fn particles(&mut self,_:f64)->Result<(),sop_core::network::NetworkError>{self.particles+=1;Ok(())}
        fn retired(&mut self,_:sop_core::fire::Key)->Result<bool,sop_core::network::NetworkError>{unreachable!()}
    }
    let mut graph=WalkGraph::default();let _edge=graph.add_batch(serde_json::from_value(serde_json::json!([
        {"id":"foot","u":"a","v":"b","hw":"footway","width":4,"pts":[[0,-2],[100,-2]]}
    ])).unwrap()).unwrap();
    let settings=Settings::default();let ids=sop_core::city_identity::CityIds::new_with_crowd_pool(graph.budget(),1024,settings.capacity()).unwrap();
    let mut crowd=native_crowd::NativeCrowd::new_source(&graph,ids.clone(),8,settings).unwrap();
    crowd.set_source_constructor_topology(sop_core::crowd::PopulationTopology::prepare(&graph,graph.edges()).unwrap()).unwrap();
    assert!(crowd.construct_source_roster(&graph,&Floor,Wardrobe::default(),&mut||0.7,&mut |_|true,&mut |_|true).unwrap());
    crowd.source_empty_scatter(&Floor).unwrap();let retired=crowd.contact_people().next().unwrap().0;assert!(crowd.retire(retired));
    let sampler=Sampler::new(&graph,graph.edges(),|e|Ok(e.path().length())).unwrap();crowd.make_source_pass(&graph,sampler,settings.constructor_count(),true,[0.,0.]).unwrap();
    let drive=DriveGraph::with_budget(graph.budget().clone());let mut fires=native_fires::State::new(&drive,1024).unwrap();let mut effects=Effects{particles:0};let dt=1./60.;
    assert!(fires.update(1,32,dt,[0.;2],40.,&mut effects,&mut||panic!("no Source fires means no draws")).unwrap());
    let credit=CityContinuation{epoch:1,dt,phase:Phase::Population};
    let draws=std::cell::Cell::new(0);let mut rng=||{draws.set(draws.get()+1);0.7};let mut held_draws;
    assert!(!crowd.advance_source_scatter(&graph,&Floor,Wardrobe::default(),&mut rng,&mut |_|true,&mut |_|false,&mut |_|true).unwrap());
    assert!(crowd.source_support_region().is_some());held_draws=Some(draws.get());
    for _ in 0..32{
        if credit.phase.runs_fires(){fires.update(credit.epoch,32,credit.dt,[0.;2],40.,&mut effects,&mut rng).unwrap();}
        assert!(!crowd.advance_source_scatter(&graph,&Floor,Wardrobe::default(),&mut rng,&mut |_|true,&mut |_|false,&mut |_|true).unwrap());
        if let Some(before)=held_draws{assert_eq!(draws.get(),before,"same selected support cursor must not redraw");}else{held_draws=Some(draws.get());}
        assert!(fires.finished(32));assert_eq!(effects.particles,1);assert!(crowd.source_scatter_active());
    }
    assert!(crowd.advance_source_scatter(&graph,&Floor,Wardrobe::default(),&mut rng,&mut |_|true,&mut |_|true,&mut |_|true).unwrap());
    assert!(crowd.source_population_ready());assert_eq!(crowd.contact_people().count(),settings.constructor_count());assert!(!ids.is_live(retired));
    assert!(matches!(fires.update(1,32,dt,[0.;2],40.,&mut effects,&mut rng),Err(sop_core::network::NetworkError::Invalid("fire Source prefix already consumed"))));
    for phase in [Phase::PlayerAir,Phase::Police,Phase::Brigade,Phase::Medical,Phase::Refuse,Phase::Cannon,Phase::TramDoors,Phase::Contacts,Phase::Fires]{assert!(phase.runs_fires());}
    assert!(fires.update(1,33,dt,[0.;2],40.,&mut effects,&mut||panic!("still no fire RNG")).unwrap());assert_eq!(effects.particles,2);
}

#[test]
fn parked_moto_first_readback_gap_preserves_exact_lean_only_for_rigid_owner() {
    let mut car = Car::from_two_wheel(
        sop_core::two_wheel::Kind::Moto,
        -4347.503950632427, 2153.8443941050887, 2.5794857534359834,
    ).unwrap();
    assert!(car.external_motion.is_none());
    let before = serde_json::to_value(&car).unwrap();
    assert!(car.advance_cycle_lean_with_owner(f64::NAN, true).is_err());
    car.advance_cycle_lean_with_owner(2. / 60., true).unwrap();
    assert_eq!(serde_json::to_value(&car).unwrap(), before);
    car.advance_cycle_lean_with_owner(2. / 60., false).unwrap();
    assert!((car.lean() - 0.04).abs() < 1e-15);
}
