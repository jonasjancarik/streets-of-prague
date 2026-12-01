// Reuse the genuine source-spawn/linear-owner fixture; no Main/GPU admission.
include!("native_player_vehicle.rs");
#[allow(dead_code, unused_imports)]
#[path = "../src/presentation.rs"]
mod presentation;
use presentation::{BodyContext, ControlledAppearance, HatchInput};
use std::{
    alloc::{GlobalAlloc, Layout, System},
    cell::Cell,
};
thread_local! { static ALLOCS:Cell<Option<usize>>=const{Cell::new(None)}; }
struct Alloc;
fn allocated() {
    let _ = ALLOCS.try_with(|v| {
        if let Some(n) = v.get() {
            v.set(Some(n + 1));
        }
    });
}
unsafe impl GlobalAlloc for Alloc {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 {
        allocated();
        unsafe { System.alloc(l) }
    }
    unsafe fn alloc_zeroed(&self, l: Layout) -> *mut u8 {
        allocated();
        unsafe { System.alloc_zeroed(l) }
    }
    unsafe fn realloc(&self, p: *mut u8, l: Layout, n: usize) -> *mut u8 {
        allocated();
        unsafe { System.realloc(p, l, n) }
    }
    unsafe fn dealloc(&self, p: *mut u8, l: Layout) {
        unsafe { System.dealloc(p, l) }
    }
}
#[global_allocator]
static ALLOC: Alloc = Alloc;

#[test]
fn ordinary_body_context_preserves_existing_frame_and_hatch_inputs_exactly() {
    let game = Game::default();
    let owner = NativePlayerVehicle::default();
    let bodies = BodyContext::from_owner(&game, &owner, None, None)
        .unwrap()
        .extract(&Flat, true)
        .unwrap();
    assert!(bodies.cycle.is_none());
    assert_eq!(bodies.hatch, HatchInput::from_game(&game, true));
    assert_eq!(
        serde_json::to_value(bodies.frame).unwrap(),
        serde_json::to_value(sop_core::presentation::try_extract(&game, &Flat).unwrap()).unwrap()
    );
}

#[test]
fn actual_restored_sedan_body_and_source_exit_keep_original_hatch_separate_without_allocations() {
    let budget = GraphBudget::new(GraphLimits::default());
    let ids = CityIds::new(&budget, 1024).unwrap();
    let profile = sop_core::vehicle::profiles()
        .find(|p| {
            p.class == sop_core::vehicle::FourWheelClass::Sedan
                && p.variant.as_ref().is_some_and(|v| v.id == "sedan")
        })
        .unwrap();
    let car = Car::from_profile(profile, 1., 2., 0.7).unwrap();
    let vehicle =
        CityVehicle::from_restored_four_wheel(&budget, &ids, car, Support::default(), "#aBc123")
            .unwrap();
    assert!(vehicle.has_empty_cabin());
    let id = vehicle.id();
    let mut game = Game::default();
    game.car.x = 10000.;
    game.walker.x = 10000.;
    let hatch = sop_core::presentation::car_transform(&game.car, &game.car_support, &Flat).unwrap();
    let mut owner = NativePlayerVehicle::default();
    owner.prepare_original(&mut game, &Flat).unwrap();
    let motion = native_motion::NativeMotion::new(Default::default()).unwrap();
    let transfer = motion.reserve_control_return(vehicle).unwrap();
    owner
        .adopt_restored_four_wheel(
            &mut game,
            transfer,
            &motion,
            &Flat,
            sop_core::crowd::Look::SOURCE_SELF,
        )
        .unwrap();
    let appearance = ControlledAppearance::from_owner(&game, &owner).unwrap();
    struct Active;
    impl Ground for Active {
        fn ready(&self, x: f64, _: f64) -> bool {
            x.abs() < 10.
        }
        fn height(&self, x: f64, _: f64) -> f64 {
            assert!(
                x.abs() < 10.,
                "must not query parked Hatch/hidden Walker support"
            );
            0.
        }
        fn solid(&self, _: f64, _: f64) -> bool {
            false
        }
    }
    game.walker.x = 10000.;
    ALLOCS.set(Some(0));
    for _ in 0..32 {
        let b = BodyContext::from_owner(
            &game,
            &owner,
            Some(appearance),
            Some((Key::Foreground, hatch)),
        )
        .unwrap()
        .extract(&Active, true)
        .unwrap();
        assert!(b.cycle.is_none());
        let c = b.city_four_wheel.unwrap();
        assert_eq!(c.id, id);
        assert_eq!(c.class, sop_core::vehicle::FourWheelClass::Sedan);
        assert_eq!(c.lamps, 48);
        assert_eq!(c.occupied, game.driving);
        assert!(c.driven_input().seated);
        assert_eq!(
            c.forward_speed,
            game.car.vx * game.car.h.cos() + game.car.vy * game.car.h.sin()
        );
        assert_eq!(c.driven_input().model, c.transform.render_matrix_f64());
        assert_eq!(b.frame.actors[1].transform.origin, hatch.origin);
        assert_eq!(
            b.frame.actors[1].model,
            sop_core::presentation::ModelId::Hatchback
        );
        assert!(!b.frame.actors[0].visible);
    }
    assert_eq!(ALLOCS.replace(None), Some(0));
    game.walker.x = game.car.x;
    game.walker.y = game.car.y;
    assert!(game.interact(&Active));
    let b = BodyContext::from_owner(
        &game,
        &owner,
        Some(appearance),
        Some((Key::Foreground, hatch)),
    )
    .unwrap()
    .extract(&Active, false)
    .unwrap();
    assert!(matches!(
        b.city_four_wheel.unwrap().role,
        presentation::ControlledRole::Exiting
    ));
    assert!(!b.city_four_wheel.unwrap().driven_input().seated);
    assert_eq!(owner.city_id(), Some(id));
    assert_eq!(b.frame.actors[1].transform.origin, hatch.origin);
}

#[test]
fn genuine_controlled_lease_keeps_self_pose_look_and_held_hatch_separate_without_frame_allocations()
{
    let mut graph = DriveGraph::default();
    let _batch = graph
        .add_batch(serde_json::from_value(fixture()["raws"].clone()).unwrap())
        .unwrap();
    let ids = CityIds::new(graph.budget(), 1024).unwrap();
    let vehicle = source_vehicle(&graph, &ids);
    let id = vehicle.id();
    let mut game = Game::default();
    game.car.x = 10000.;
    game.walker.x = 10000.;
    let hatch = sop_core::presentation::car_transform(&game.car, &game.car_support, &Flat).unwrap();
    let mut owner = NativePlayerVehicle::default();
    let mut motion = native_motion::NativeMotion::new(Default::default()).unwrap();
    let transfer = motion.reserve_control_return(vehicle).unwrap();
    owner.take_control(&mut game, transfer, &motion).unwrap();
    game.car.advance_cycle_rider(1. / 60., true).unwrap();
    let appearance = ControlledAppearance::from_owner(&game, &owner).unwrap();
    struct Active([f64; 2]);
    impl Ground for Active {
        fn ready(&self, x: f64, y: f64) -> bool {
            (x - self.0[0]).abs() < 10. && (y - self.0[1]).abs() < 10.
        }
        fn height(&self, x: f64, y: f64) -> f64 {
            assert!(
                self.ready(x, y),
                "no hidden-object unresident support query"
            );
            0.
        }
        fn solid(&self, _: f64, _: f64) -> bool {
            false
        }
    }
    let world = Active([game.car.x, game.car.y]);
    let car_before = serde_json::to_value(&game.car).unwrap();
    assert!(
        BodyContext::from_owner(&game, &owner, Some(appearance), None)
            .unwrap()
            .extract(&world, false)
            .is_err()
    );
    assert!(
        BodyContext::from_owner(
            &game,
            &owner,
            Some(appearance),
            Some((Key::City(id), hatch))
        )
        .is_err()
    );
    ALLOCS.set(Some(0));
    for _ in 0..32 {
        let b = BodyContext::from_owner(
            &game,
            &owner,
            Some(appearance),
            Some((Key::Foreground, hatch)),
        )
        .unwrap()
        .extract(&world, true)
        .unwrap();
        assert_eq!(b.frame.actors[1].transform.origin, hatch.origin);
        assert!(!b.frame.actors[0].visible);
        let c = b.cycle.unwrap();
        let action = c.action();
        assert_eq!(action.name, "bike");
        assert_eq!(action.time, game.car.cycle_animation().unwrap().time);
        assert_eq!(
            action.foot_down,
            game.car.cycle_animation().unwrap().foot_down
        );
        let close = c.cycle_instance(true, true).unwrap();
        let far = c.cycle_instance(false, false).unwrap();
        assert_eq!(close.id, id);
        assert_eq!(close.figure_size, 1.);
        assert!(close.cranks.is_some());
        assert_eq!(far.figure_size, 1.35);
        assert!(far.cranks.is_none());
        assert_eq!(close.lamps, 48);
        assert_eq!(close.frame, c.frame.render_matrix());
    }
    assert_eq!(ALLOCS.replace(None), Some(0));
    assert_eq!(
        serde_json::to_value(&game.car).unwrap(),
        car_before,
        "presentation must not advance driven time or consume claims"
    );
    game.car.claim_cycle_rider_seed(0).unwrap();
    assert!(
        ControlledAppearance::from_owner(&game, &owner).is_err(),
        "SELF must never silently use NPC seed"
    );
    assert!(
        BodyContext::from_owner(
            &game,
            &owner,
            Some(appearance),
            Some((Key::Foreground, hatch))
        )
        .is_err()
    );
    // The genuine source dismount owner returns the cycle lease and restores
    // the same far hatch. A ready walking player must still avoid its support.
    game.walker.x = game.car.x;
    game.walker.y = game.car.y;
    game.walker_support = game.car_support.clone();
    let returned = owner.release_control(&mut game, &motion).unwrap();
    assert_eq!(returned.vehicle().id(), id);
    motion.return_controlled(returned).unwrap();
    assert_eq!(motion.loose()[0].vehicle().id(), id);
    let foot = BodyContext::from_owner(&game, &owner, None, Some((Key::Foreground, hatch)))
        .unwrap()
        .extract(&world, false)
        .unwrap();
    assert!(foot.cycle.is_none() && foot.frame.actors[0].visible);
    assert_eq!(foot.frame.actors[1].transform.origin, hatch.origin);
}
