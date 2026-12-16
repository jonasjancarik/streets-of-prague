use sop_core::{
    driving::{Car, Controls},
    play::{Game, Ground},
};
struct Street;
impl Ground for Street {
    fn height(&self, _: f64, _: f64) -> f64 {
        0.
    }
    fn solid(&self, x: f64, _: f64) -> bool {
        x >= 4. || x < -10.
    }
}
#[test]
fn original_cabin_ordinary_entry_cancel_and_exit_keep_core_admission(){
    let mut game=Game::default();game.car=Car::new(0.,0.,0.);
    game.walker.x = -2.;game.walker.y = -2.;
    assert!(game.interact(&Street));assert!(game.boarding.walking());
    assert!(game.interact(&Street));assert!(!game.boarding.active()&&!game.driving);
    assert!(game.interact(&Street));
    for _ in 0..300{game.tick(&Street,Controls::default(),1./60.);if game.driving&&!game.boarding.active(){break;}}
    assert!(game.driving&&!game.boarding.active());
    game.car.vx=3.;assert!(!game.interact(&Street),"dispatch cannot bypass genuine Source exit speed");
    game.car.vx=0.;assert!(game.interact(&Street));assert!(game.boarding.active());
    for _ in 0..300{game.tick(&Street,Controls::default(),1./60.);if !game.driving&&!game.boarding.active(){break;}}
    assert!(!game.driving&&!game.boarding.active());
}
#[test]
fn wall_collision_braking_and_safe_exit() {
    let mut g = Game::default();
    g.car = Car::new(0., 0., 0.);
    g.walker.x = 0.;
    g.walker.y = -2.;
    assert!(g.interact_quick(&Street));
    for _ in 0..180 {
        g.tick(
            &Street,
            Controls {
                throttle: 1.,
                ..Default::default()
            },
            1. / 60.,
        );
    }
    assert!(g.collisions > 0);
    assert!(g.car.outline().all(|[x, y]| !Street.solid(x, y)));
    for _ in 0..300 {
        g.tick(
            &Street,
            Controls {
                handbrake: true,
                ..Default::default()
            },
            1. / 60.,
        );
    }
    assert!(g.car.speed() < 1.);
    assert!(g.interact_quick(&Street));
    assert!(!Street.solid(g.walker.x, g.walker.y));
    let old = (g.car.x, g.car.y, g.elapsed);
    g.paused = true;
    g.tick(
        &Street,
        Controls {
            throttle: 1.,
            ..Default::default()
        },
        0.05,
    );
    assert_eq!((g.car.x, g.car.y, g.elapsed), old);
}
#[test]
fn orbit_and_entry_transition_do_not_put_camera_through_wall() {
    let mut g = Game::default();
    g.walker.x = 3.;
    g.walker.y = 0.;
    g.walker.h = 0.;
    g.car = Car::new(1., 0., 0.);
    for driving in [false, true] {
        g.driving = driving;
        g.orbit(std::f64::consts::PI, 0.);
        for _ in 0..60 {
            let c = g.camera(&Street, 1. / 60.);
            assert!(!Street.solid(c.eye[0], -c.eye[2]), "camera {:?}", c.eye);
            assert!(c.eye.iter().all(|v| v.is_finite()));
        }
    }
    g.driving = false;
    g.camera(&Street, 1. / 60.);
    assert!(g.interact_quick(&Street));
    for _ in 0..30 {
        let c = g.camera(&Street, 1. / 60.);
        assert!(!Street.solid(c.eye[0], -c.eye[2]));
    }
}

#[test]
fn external_car_callback_is_once_after_boarding_and_never_legacy_advanced(){
    use sop_core::{play::PlayOptions,driving::ExternalMotion};
    struct Flat;impl Ground for Flat{fn height(&self,_:f64,_:f64)->f64{0.}fn solid(&self,_:f64,_:f64)->bool{false}}
    let mut g=Game::default();g.car=Car::new(0.,0.,0.);g.walker.x=0.;g.walker.y = -1.5;
    assert!(g.interact(&Flat));let mut calls=0;
    for _ in 0..420{
        let scripted=g.boarding.active();
        let ran=g.tick_with_car_step(&Flat,Controls{throttle:1.,steer:1.,..Default::default()},1./60.,PlayOptions::default(),|car,_support,request,dt|->Result<_,()>{
            calls+=1;assert_eq!(dt,1./60.);assert_eq!([car.x,car.y],[0.,0.]);
            if scripted && let Some(c)=request.controls{assert!(c.handbrake);assert_eq!(c.throttle,0.);}
            car.external_motion=Some(ExternalMotion {wheel_count:4,owner:7,sequence:calls,linear_velocity:[0.;3],angular_velocity:[0.;3],wheel_rotation:[0.;4],wheel_steering:[0.;4],wheel_contact:[true;4],suspension_length:[0.1;4],up:1.,sleeping:false});
            Ok(Default::default())
        }).unwrap();assert!(ran);
        if g.driving&&!g.boarding.active(){break;}
    }
    assert!(g.driving&&!g.boarding.active());assert!(calls>1);assert!((g.elapsed-calls as f64/60.).abs()<1e-10);
    let motion=g.car.external_motion;g.paused=true;let elapsed=g.elapsed;
    assert!(!g.tick_with_car_step(&Flat,Controls::default(),1./60.,PlayOptions::default(),|_,_,_,_|->Result<_,()>{panic!("paused callback")}).unwrap());
    assert_eq!(g.elapsed,elapsed);assert_eq!(g.car.external_motion,motion);
    let before=serde_json::to_value(&g.car).unwrap();assert!(before.get("external_motion").is_none());
    let request=sop_core::play::CarStepRequest{controls:Some(Controls::default()),held:false,externally_parked:false};
    assert_eq!(request.advance_legacy(&mut g.car,&mut g.car_support,&Flat,1./60.,PlayOptions::default()).unwrap_err(),sop_core::play::native_car::Error::Unsupported);
    assert_eq!(serde_json::to_value(&g.car).unwrap(),before);
}

#[test]
fn occupied_direct_entry_needs_known_blockage_and_one_driver_release() {
    struct Alley(bool);
    impl Ground for Alley {
        fn height(&self, _: f64, _: f64) -> f64 { 0. }
        fn ready(&self, _: f64, y: f64) -> bool { self.0 || y < 1. }
        fn solid(&self, _: f64, y: f64) -> bool { y.abs() > 0.9 }
    }
    let mut game=Game::default();
    game.car=Car::new(0.,0.,0.);
    game.walker.x = -2.5;
    game.walker.y = 0.;
    assert!(!game.interact_with_driver(&Alley(false)));
    assert!(!game.boarding.active());
    assert!(game.interact_with_driver(&Alley(true)));
    assert!(game.boarding.direct_driver() && !game.driving);
    assert!(game.boarding.play.is_none());
    let t=game.elapsed;
    game.tick(&Alley(true),Controls::default(),1./60.);
    assert_eq!(game.elapsed,t);
    let mut exits=0;
    game.cancel_boarding_with_driver(|pulled| {assert!(!pulled); exits+=1; false});
    assert_eq!(exits,1);
    assert!(!game.seat_after_driver_release());
    assert!(game.interact_with_driver(&Alley(true)));
    assert!(game.seat_after_driver_release());
    assert!(!game.seat_after_driver_release());
    assert!(game.driving && !game.boarding.active() && !game.boarding.entry_driver);
}

#[test]
fn bus_takeover_skips_door_walk_even_on_an_open_street() {
    let mut game=Game::default();
    game.car=Car::from_profile(sop_core::vehicle::profile(sop_core::vehicle::FourWheelClass::Bus,None).unwrap(),0.,0.,0.).unwrap();
    game.walker.x=0.;
    game.walker.y=-2.;
    assert!(game.take_over_bus(&Street));
    assert!(game.boarding.direct_driver());
    assert!(!game.boarding.walking());
    assert!(game.seat_after_driver_release());
    assert!(game.driving);
}
