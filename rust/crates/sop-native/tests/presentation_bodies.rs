// Reuse the genuine source-spawn/linear-owner fixture; no Main/GPU admission.
#[allow(dead_code)]
#[path = "../src/native_bag_placement.rs"]
mod native_bag_placement;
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
fn actual_retired_original_has_only_a_hidden_genuine_frame_without_remote_ground_query() {
    struct FootWorld;
    impl Ground for FootWorld {
        fn ready(&self,x:f64,_:f64)->bool{(x-100.).abs()<3.}
        fn height(&self,x:f64,_:f64)->f64{assert!((x-100.).abs()<3.,"retired original queried remote ground");0.}
        fn solid(&self,x:f64,_:f64)->bool{assert!((x-100.).abs()<3.);false}
    }
    let mut game=Game::default();game.car=Car::new(0.,0.,0.);game.refresh_support(&Flat);
    let mut owner=NativePlayerVehicle::default();owner.prepare_original(&mut game,&Flat).unwrap();
    game.driving=true;let mut kept=owner.keep_if_driving(5,&game).unwrap();game.driving=false;
    let mut motion=native_motion::NativeMotion::with_graph(Default::default(), &sop_core::network::GraphBudget::new(Default::default())).unwrap();
    let proof=owner.retire_kept(5,&game,&mut motion,&mut kept).unwrap();assert!(matches!(proof,native_player_vehicle::Retired::Original(_)));
    game.walker.x=100.;game.walker.y=0.;game.walker_support.track(&FootWorld,100.,0.);
    let context=BodyContext::from_owner(&game,&owner,None,None).unwrap();
    ALLOCS.with(|v|v.set(Some(0)));let frame=context.extract(&FootWorld,false).unwrap();let allocated=ALLOCS.with(|v|v.replace(None).unwrap());
    assert_eq!(allocated,0);assert!(!frame.frame.actors[1].visible);assert!(frame.frame.actors[0].visible);
    assert_eq!(frame.frame.actors[1].transform.origin,[0.,0.,0.]);
    assert_eq!(frame.frame.actors[0].transform.origin[0],100.);
}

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
fn captured_retargeted_start_requires_actual_self_ground_before_preview() {
    let mut game=if let Some(path)=std::env::var_os("SOP_NATIVE_START_PACKET"){
        let value:serde_json::Value=serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap();
        serde_json::from_value(value["last"]["game"].clone()).unwrap()
    }else{Game::default()};
    game.paused=true;game.driving=false;game.view=sop_core::play::View::Overhead;
    let point=[game.walker.x,game.walker.y];let before=serde_json::to_value(&game).unwrap();
    struct Page {point:[f64;2],ready:bool,height:f64}
    impl Ground for Page {
        fn ready(&self,x:f64,y:f64)->bool{assert_eq!([x,y],self.point);self.ready}
        fn height(&self,x:f64,y:f64)->f64{assert!(self.ready,"missing Source page must not supply a fallback height");assert_eq!([x,y],self.point);self.height}
        fn solid(&self,_:f64,_:f64)->bool{panic!("SELF extraction must not query a provisional Original/collision body")}
    }
    let missing=Page{point,ready:false,height:12.446802421686249};
    assert!(presentation::BodyFrame::unpublished_start(&game,&missing).is_err(),"actual missing SELF page refuses a drawable frame");
    assert_eq!(serde_json::to_value(&game).unwrap(),before);
    let ready=Page{ready:true,..missing};let frame=presentation::BodyFrame::unpublished_start(&game,&ready).unwrap();
    assert!(frame.frame.actors[0].visible);assert!(!frame.frame.actors[1].visible);assert!(frame.frame.paused);assert!(frame.controlled.is_none());
    assert_eq!(serde_json::to_value(&game).unwrap(),before,"real page arrival does not advance or publish gameplay");
    assert!(presentation::BodyFrame::unpublished_start(&game,&Page{height:f64::NAN,..ready}).is_err(),"invalid ready Source geometry remains an error");
    game.paused=false;assert!(presentation::BodyFrame::unpublished_start(&game,&ready).is_err(),"live extraction cannot acquire preview permission");
    game.paused=true;game.driving=true;assert!(presentation::BodyFrame::unpublished_start(&game,&ready).is_err(),"controlled body cannot use unpublished preview");
}

#[test]
fn custom_above_switches_player_without_changing_lens_or_metro() {
    use sop_core::play::View;
    let mut game = Game::default();
    game.paused = true;
    for view in [View::Overhead, View::Eye, View::Third] {
        game.view = view;
        let mut frame = presentation::BodyFrame::unpublished_start(&game, &Flat).unwrap();
        for above in [false, true, false] {
            for underway in [false, true, false] {
                frame.select_player_model(above, underway);
                assert_eq!(frame.detailed_view, !underway && (above || view != View::Overhead));
                assert_eq!(frame.frame.view, view);
            }
        }
    }
}

#[test]
fn passenger_hides_walker_group_without_losing_driver_or_bag_state() {
    use sop_core::driving::cycle::bags::{BagColour, Carried};
    let mut game = Game::default();
    game.paused = true;
    let mut frame = presentation::BodyFrame::unpublished_start(&game, &Flat).unwrap();
    let mut bag = Carried::default();
    bag.carry(Some(BagColour::Parcel));
    assert!(frame.detailed_subject(&game));
    frame.frame.actors[0].visible = false;
    assert!(!frame.detailed_subject(&game));
    assert!(presentation::carried_bag_instance(&game, &bag, &frame.frame, true).unwrap().is_none());
    game.driving = true;
    assert!(frame.detailed_subject(&game));
    game.driving = false;
    frame.frame.actors[0].visible = true;
    assert!(frame.detailed_subject(&game));
    assert_eq!(presentation::carried_bag_instance(&game, &bag, &frame.frame, true).unwrap().unwrap().colour, BagColour::Parcel);
}

#[test]
fn carried_picture_uses_unscaled_actual_body_and_hides_in_the_occupied_car() {
    use sop_core::driving::cycle::bags::{BagColour, Carried};
    let mut game = Game::default();
    game.walker.base_scale = 1.62;
    game.walker.flight_pose.body_rotation = [0.1, 0., -0.2];
    game.walker.flight_pose.body_position = [0., 0.3, 0.];
    let mut carried = Carried::default();
    carried.carry(Some(BagColour::Parcel));
    let frame = sop_core::presentation::try_extract(&game, &Flat).unwrap();
    let instance = presentation::carried_bag_instance(&game, &carried, &frame, false)
        .unwrap()
        .unwrap();
    let matrix = glam::Mat4::from_cols_array_2d(&instance.model);
    assert!((matrix.x_axis.length() - 1.).abs() < 0.00001);
    assert!((matrix.y_axis.length() - 1.).abs() < 0.00001);
    assert!((matrix.z_axis.length() - 1.).abs() < 0.00001);
    assert_eq!(
        instance.model[3],
        frame.actors[0].transform.render_matrix()[3]
    );
    assert_eq!(instance.colour, BagColour::Parcel);
    let street = presentation::carried_bag_instance(&game, &carried, &frame, true)
        .unwrap()
        .unwrap();
    let street = glam::Mat4::from_cols_array_2d(&street.model);
    assert!((street.x_axis.length() - native_bag_placement::BAG_SCALE as f32).abs() < 0.00001);
    assert_eq!(street.w_axis, matrix.w_axis);
    game.driving = true;
    assert!(
        presentation::carried_bag_instance(&game, &carried, &frame, true)
            .unwrap()
            .is_none()
    );
}

#[test]
fn actual_restored_sedan_and_van_keep_original_hatch_separate_without_allocations() {
    for class in [
        sop_core::vehicle::FourWheelClass::Sedan,
        sop_core::vehicle::FourWheelClass::Van,
    ] {
        actual_restored_body_for_class(class);
    }
}
fn actual_restored_body_for_class(class: sop_core::vehicle::FourWheelClass) {
    use sop_core::vehicle::FourWheelClass;
    let budget = GraphBudget::new(GraphLimits::default());
    let ids = CityIds::new(&budget, 1024).unwrap();
    let profile = sop_core::vehicle::profiles()
        .find(|p| {
            p.class == class
                && match class {
                    FourWheelClass::Sedan => p.variant.as_ref().is_some_and(|v| v.id == "sedan"),
                    FourWheelClass::Van => p.variant.is_none(),
                    _ => false,
                }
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
    let mut motion = native_motion::NativeMotion::with_graph(Default::default(), &sop_core::network::GraphBudget::new(Default::default())).unwrap();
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
        assert_eq!(c.class, class);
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
    owner
        .interact_owned_cabin(&mut game, &mut motion, &Active)
        .unwrap();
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
    for _ in 0..240 {
        owner.prepare_boarding_step(&game, &motion).unwrap();
        game.tick_with_options(
            &Active,
            Default::default(),
            1. / 60.,
            owner.play_options(Default::default()),
        );
        owner.reconcile_boarding(&mut game, &mut motion).unwrap();
        if owner.city_id().is_none() {
            break;
        }
    }
    assert_eq!(owner.city_id(), None);
    assert_eq!(motion.loose()[0].vehicle().id(), id);
    let graph = DriveGraph::default();
    let traffic = NativeTraffic::new(&graph, ids.clone(), Default::default()).unwrap();
    // This is a CPU body/phase test, not a renderer-ready receipt. The actual
    // class-specific source cabin is checked separately by the cache test.
    owner
        .try_interact_loose_with_cabins(
            &mut game,
            &mut motion,
            &traffic,
            &Active,
            &[],
            sop_core::crowd::Look::SOURCE_SELF,
            &mut |v| v.car.four_wheel().is_some_and(|p| p.class == class),
        )
        .unwrap();
    assert_eq!(owner.city_id(), Some(id));
    let entering = BodyContext::from_owner(
        &game,
        &owner,
        Some(appearance),
        Some((Key::Foreground, hatch)),
    )
    .unwrap()
    .extract(&Active, false)
    .unwrap();
    let body = entering.city_four_wheel.unwrap();
    assert!(matches!(body.role, presentation::ControlledRole::Entering));
    assert_eq!(body.class, class);
    assert_eq!(body.id, id);
    assert!(!body.driven_input().seated);
    assert_eq!(entering.frame.actors[1].transform.origin, hatch.origin);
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
    let mut motion = native_motion::NativeMotion::with_graph(Default::default(), &sop_core::network::GraphBudget::new(Default::default())).unwrap();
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
