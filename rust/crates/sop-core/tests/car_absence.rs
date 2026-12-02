use sop_core::{
    driving::Controls,
    play::{Game, Ground, PlayOptions},
};
struct FootOnly;
#[test]
fn source_authored_seat_pose_has_one_walker_authority_while_real_car_still_coasts() {
    struct Flat;
    impl Ground for Flat {fn height(&self,_:f64,_:f64)->f64{0.}fn solid(&self,_:f64,_:f64)->bool{false}}
    let mut game=Game::default();game.car=sop_core::driving::Car::new(0.,0.,0.);game.car.vx=2.;game.refresh_support(&Flat);
    let door=game.car.interaction_geometry.doors[0];
    sop_core::boarding::rising(&mut game.walker,&game.car,door,0.5);
    let pose=serde_json::to_value(&game.walker).unwrap();let before=game.car.x;
    game.tick_with_options(&Flat,Controls{throttle:1.,..Default::default()},1./60.,PlayOptions{external_walker_motion:true,..Default::default()});
    assert_eq!(serde_json::to_value(&game.walker).unwrap(),pose);
    assert_eq!(game.elapsed,1./60.);assert_eq!(game.distance_walked,0.);
    assert!(game.car.x>before && game.car.x-before<2./60.);
}
impl Ground for FootOnly {
    fn ready(&self, x: f64, y: f64) -> bool {
        x.abs() < 3. && y.abs() < 3.
    }
    fn height(&self, x: f64, y: f64) -> f64 {
        assert!(self.ready(x, y));
        12.
    }
    fn solid(&self, x: f64, y: f64) -> bool {
        assert!(self.ready(x, y));
        false
    }
}
#[test]
fn actual_absent_storage_never_queries_or_advances_and_invalid_driving_refuses() {
    let mut game = Game::default();
    game.walker.x = 0.;
    game.walker.y = 0.;
    game.car.x = 1000.;
    game.car.vx = 2.;
    let stored = serde_json::to_value(&game.car).unwrap();
    let support = serde_json::to_value(&game.car_support).unwrap();
    let options = PlayOptions {
        car_absent: true,
        ..Default::default()
    };
    assert!(!game.requires_car_support(options));
    assert!(game.step_ready_with_options(&FootOnly, 1. / 60., options));
    game.tick_with_options(&FootOnly, Controls::default(), 1. / 60., options);
    assert_eq!(game.elapsed, 1. / 60.);
    assert_eq!(serde_json::to_value(&game.car).unwrap(), stored);
    assert_eq!(serde_json::to_value(&game.car_support).unwrap(), support);
    assert!(!game.interact_with_options(&FootOnly, options));
    game.driving = true;
    assert!(!game.step_ready_with_options(&FootOnly, 1. / 60., options));
    game.tick_with_options(&FootOnly, Controls::default(), 1. / 60., options);
    assert_eq!(game.elapsed, 1. / 60.);
    assert_eq!(serde_json::to_value(&game.car).unwrap(), stored);
}
