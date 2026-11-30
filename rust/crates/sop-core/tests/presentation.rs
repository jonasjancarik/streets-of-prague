use sop_core::{
    play::{Game, Ground},
    presentation::{self, ModelId, PLAYER, PLAYER_CAR},
};
struct Bridge;
impl Ground for Bridge {
    fn height(&self, _: f64, _: f64) -> f64 {
        2.
    }
    fn solid(&self, _: f64, _: f64) -> bool {
        false
    }
    fn level_height(&self, _: f64, _: f64, level: i32) -> f64 {
        if level == 1 { 9. } else { 2. }
    }
}
#[test]
fn explicit_hatch_context_keeps_parked_identity_without_querying_its_unresident_support() {
    use sop_core::{driving::Car, presentation::Transform, support::Support, two_wheel::Kind};
    struct ActiveOnly;
    impl Ground for ActiveOnly {
        fn ready(&self, x: f64, _: f64) -> bool {
            x.abs() < 10.
        }
        fn height(&self, x: f64, _: f64) -> f64 {
            assert!(x.abs() < 10., "parked support must not be queried");
            2.
        }
        fn solid(&self, _: f64, _: f64) -> bool {
            false
        }
    }
    let mut game = Game::default();
    let mut hatch = Car::new(1000., 2000., 0.3);
    hatch.vx = 0.4;
    hatch.door = Some([0.27, 0., 0., 0., 0., 0., 0., 0.]);
    let mut support = Support::default();
    support.level = Some(1);
    let pose = Transform {
        origin: [1000., 2000., 3.2],
        axes: [[1., 0., 0.], [0., 1., 0.], [0., 0., 1.]],
    };
    for kind in [Kind::Bike, Kind::Moto] {
        game.car = Car::from_two_wheel(kind, 1., 2., 0.7).unwrap();
        game.walker.x = 1000.; // Hidden mount-point support also left residency.
        game.driving = true;
        let frame =
            presentation::try_extract_with_hatch_pose(&game, &hatch, &support, pose, &ActiveOnly)
                .unwrap();
        let parked = frame.actors[1];
        assert_eq!(parked.model, ModelId::Hatchback);
        assert_eq!(parked.id, PLAYER_CAR);
        assert_eq!(parked.transform.origin, pose.origin);
        assert_eq!(parked.horizontal_velocity, [0.4, 0.]);
        assert_eq!(parked.support_level, Some(1));
        assert_eq!(parked.animation.door_angles, [0.27, 0., 0., 0.]);
        assert!(!frame.actors[0].visible);
        assert!(
            presentation::try_extract_with_hatch_pose(
                &game,
                &game.car,
                &support,
                pose,
                &ActiveOnly
            )
            .is_err()
        );
    }
    let mut bad = pose;
    bad.axes[0][0] = f64::NAN;
    assert!(
        presentation::try_extract_with_hatch_pose(&game, &hatch, &support, bad, &ActiveOnly)
            .is_err()
    );
    let ordinary = Game::default();
    let legacy = presentation::try_extract(&ordinary, &Bridge).unwrap();
    let explicit = presentation::try_extract_with_hatch_pose(
        &ordinary,
        &ordinary.car,
        &ordinary.car_support,
        presentation::car_transform(&ordinary.car, &ordinary.car_support, &Bridge).unwrap(),
        &Bridge,
    )
    .unwrap();
    assert_eq!(
        serde_json::to_value(legacy).unwrap(),
        serde_json::to_value(explicit).unwrap()
    );
}
#[test]
fn flight_attachment_hierarchy_matches_source_and_excludes_figure_scale() {
    #[derive(serde::Deserialize)]
    struct Frame {
        heading: f64,
        root_position: [f64; 3],
        body_rotation: [f64; 3],
        body_position: [f64; 3],
        canopy_scale: [f64; 3],
        model: [f64; 16],
    }
    #[derive(serde::Deserialize)]
    struct Golden {
        frames: Vec<Frame>,
    }
    let data: Golden =
        serde_json::from_slice(include_bytes!("../../../tests/fixtures/canopy.json")).unwrap();
    for f in data.frames {
        let mut g = Game::default();
        g.walker.x = f.root_position[0];
        g.walker.y = -f.root_position[2];
        g.walker.h = f.heading;
        g.walker.z = f.root_position[1] - 2.;
        g.walker.flight_pose = sop_core::flight::FlightPose {
            body_rotation: f.body_rotation,
            body_position: f.body_position,
            canopy_scale: f.canopy_scale,
            canopy_visible: true,
        };
        let source = glam::DMat4::from_cols_array(&f.model);
        for size in [1., 1.35] {
            g.walker.base_scale = size;
            let extracted = presentation::extract(&g, &Bridge);
            let actual = glam::Mat4::from_cols_array_2d(&extracted.canopy.unwrap());
            assert!(actual.abs_diff_eq(source.as_mat4(), 2e-5));
            let expected = source
                * glam::DMat4::from_scale(glam::DVec3::from(f.canopy_scale).recip())
                * glam::DMat4::from_scale(glam::DVec3::splat(size / 1.35));
            assert!(
                glam::Mat4::from_cols_array_2d(&extracted.actors[0].transform.render_matrix())
                    .abs_diff_eq(expected.as_mat4(), 2e-5)
            );
        }
    }
}
#[test]
fn owned_extraction_keeps_actor_support_suspension_and_identity_separate() {
    let mut game = Game::default();
    game.walker_support.level = Some(1);
    game.car_support.level = Some(0);
    game.walker.x = 12.;
    game.walker.y = -8.;
    game.walker.h = 1.37;
    game.walker.speed = 3.;
    game.walker.vx = 1.2;
    game.walker.vy = -0.4;
    game.walker.z = 0.5;
    game.walker.perch = 0.2;
    game.walker.phase = 0.42;
    game.elapsed = 17.;
    game.car
        .velocity(Default::default(), &Bridge, 1. / 60.)
        .unwrap();
    game.car.origin = [10., -6., 3.2];
    game.car.axes = [[0.98, 0., 0.2], [0., 1., 0.], [-0.2, 0., 0.98]];
    let frame = presentation::extract(&game, &Bridge);
    let [w, c] = frame.actors;
    assert_eq!((w.id, c.id), (PLAYER, PLAYER_CAR));
    assert_eq!((w.model, c.model), (ModelId::Avatar, ModelId::Hatchback));
    assert_eq!(w.transform.origin, [12., -8., 9.7]);
    assert_eq!(w.horizontal_velocity, [1.2, -0.4]);
    assert!(w.animation.action.is_some());
    assert_eq!(w.support_level, Some(1));
    assert_eq!(c.transform.origin, game.car.origin);
    assert_eq!(c.transform.axes, game.car.axes);
    let model = glam::Mat4::from_cols_array_2d(&w.transform.render_matrix());
    let reference = glam::Mat4::from_translation(glam::Vec3::new(12., 9.7, 8.))
        * glam::Mat4::from_rotation_y(1.37);
    assert!(model.abs_diff_eq(reference, 1e-6));
    game.driving = true;
    game.walker.x = 90.;
    assert!(frame.actors[0].visible);
    assert_eq!(frame.actors[0].transform.origin[0], 12.);
    let driving = presentation::extract(&game, &Bridge);
    assert!(!driving.actors[0].visible && driving.actors[1].visible);
    assert_eq!(driving.actors[0].id, PLAYER);
    game.walker.base_scale = 1.;
    game.car.door = Some([0.3, 0.2, 0.1, 0., 1.2, 1.2, 0., 0.]);
    let scaled = presentation::extract(&game, &Bridge);
    assert_eq!(scaled.actors[1].animation.door_angles, [0.3, 0.2, 0.1, 0.]);
    let a = scaled.actors[0].transform.axes;
    assert!((a[0][0].hypot(a[0][1]) - 1. / 1.35).abs() < 1e-12);
    assert_eq!(a[2][2], 1. / 1.35);
}
#[test]
fn coasting_pose_uses_current_heading_actual_support_and_never_recreates_physics() {
    use sop_core::{
        driving::{Car, Controls},
        play::native_car,
        presentation::ExtractError,
        support::Support,
    };
    let mut car = Car::new(1., 3., 0.7);
    let mut support = Support::default();
    support.level = Some(1);
    support.height = Some(9.);
    // Historical solver pose must not leak into a non-Physical body.
    car.origin = [100., 200., -99.];
    car.axes = [[0.; 3]; 3];
    car.vx = 4.;
    car.w = 0.5;
    let shape = car.dimensions();
    let h = car.h;
    let pose = presentation::car_transform(&car, &support, &Bridge).unwrap();
    assert_eq!(pose.origin, [car.x, car.y, 9.]);
    let expected = glam::DMat4::from_translation(glam::DVec3::new(1., 9., -3.))
        * glam::DMat4::from_rotation_y(h);
    assert!(pose.render_matrix_f64().abs_diff_eq(expected, 1e-12));
    assert!(car.physical.is_none());
    native_car::advance(&mut car, &mut support, &Bridge, None, 0.02).unwrap();
    let after = presentation::car_transform(&car, &support, &Bridge).unwrap();
    assert_ne!(after.origin[0], 1.);
    assert_ne!(after.axes, pose.axes);
    assert_eq!(car.dimensions(), shape);
    assert!(car.physical.is_none());
    car.velocity(Controls::default(), &support.view(&Bridge), 0.02)
        .unwrap();
    let solver = presentation::car_transform(&car, &support, &Bridge).unwrap();
    assert_eq!(solver.origin, car.origin);
    assert_eq!(solver.axes, car.axes);
    car.physical = None;
    support.height = Some(f64::NAN);
    assert_eq!(
        presentation::car_transform(&car, &support, &Bridge).unwrap_err(),
        ExtractError::NonFinite
    );
    struct Missing;
    impl Ground for Missing {
        fn height(&self, _: f64, _: f64) -> f64 {
            panic!("not ready")
        }
        fn solid(&self, _: f64, _: f64) -> bool {
            false
        }
        fn ready(&self, _: f64, _: f64) -> bool {
            false
        }
    }
    support.height = Some(9.);
    assert_eq!(
        presentation::car_transform(&car, &support, &Missing).unwrap_err(),
        ExtractError::Unready
    );
    let mut game = Game::default();
    let prior = presentation::try_extract(&game, &Bridge).unwrap();
    game.car_support.height = Some(f64::NAN);
    assert!(matches!(
        presentation::try_extract(&game, &Bridge),
        Err(ExtractError::NonFinite)
    ));
    assert!(
        prior.actors[1]
            .transform
            .origin
            .into_iter()
            .all(f64::is_finite)
    );
    assert!(game.car.physical.is_none());
}
#[test]
fn plain_car_transform_matches_actual_source_carpool_matrices_and_query_order() {
    use sop_core::{
        driving::Car,
        support::Support,
        vehicle::{self, FourWheelClass},
    };
    use std::cell::RefCell;
    struct Slope(RefCell<Vec<[f64; 3]>>);
    impl Ground for Slope {
        fn height(&self, x: f64, y: f64) -> f64 {
            let z = 9. + 0.04 * x - 0.07 * y;
            self.0.borrow_mut().push([x, y, z]);
            z
        }
        fn solid(&self, _: f64, _: f64) -> bool {
            false
        }
    }
    let fixture: serde_json::Value =
        serde_json::from_slice(include_bytes!("../../../tests/fixtures/body-contact.json"))
            .unwrap();
    for case in fixture["poses"].as_array().unwrap() {
        let class: FourWheelClass = serde_json::from_value(case["kind"].clone()).unwrap();
        let car = Car::from_profile(
            vehicle::profile(class, None).unwrap(),
            case["x"].as_f64().unwrap(),
            case["y"].as_f64().unwrap(),
            case["h"].as_f64().unwrap(),
        )
        .unwrap();
        let mut wire = serde_json::to_value(car).unwrap();
        wire["lean"] = case["lean"].clone();
        let car: Car = serde_json::from_value(wire).unwrap();
        let world = Slope(RefCell::new(Vec::new()));
        let support = Support::default();
        let transform = presentation::car_transform(&car, &support, &world).unwrap();
        assert!(car.physical.is_none());
        let actual = transform
            .render_matrix()
            .into_iter()
            .flatten()
            .collect::<Vec<_>>();
        for (a, b) in actual.iter().zip(case["matrix"].as_array().unwrap()) {
            assert!(
                (f64::from(*a) - b.as_f64().unwrap()).abs() < 1e-7,
                "{a}!={b}"
            );
        }
        let queries = world.0.borrow();
        let expected = case["queries"].as_array().unwrap();
        assert_eq!(queries.len(), expected.len());
        for (a, b) in queries
            .iter()
            .flatten()
            .zip(expected.iter().flat_map(|q| q.as_array().unwrap()))
        {
            assert!((*a - b.as_f64().unwrap()).abs() < 1e-12);
        }
    }
}
