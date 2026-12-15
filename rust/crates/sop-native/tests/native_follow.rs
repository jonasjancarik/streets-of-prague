#[path = "../src/native_follow.rs"]
mod native_follow;
use native_follow::NativeFollow;
use sop_core::{
    Camera,
    driving::Car,
    play::{Game, Ground, View},
};

#[test]
fn overhead_eye_uses_real_prepared_vertical_clearance_and_refuses_unknown() {
    let mut c = Camera {
        eye: [-4800.569217461394, 203.7583269770223, -2509.1519817668864],
        target: [-4800.569217461394, 103.7583269770223, -2509.1519817668864],
        up: [0., 0., -1.], fov: 50., near: 0.1,
    };
    assert!(!native_follow::overhead_eye_blocked(c, Some(119.)));
    assert!(native_follow::overhead_eye_blocked(c, Some(210.)));
    assert!(native_follow::overhead_eye_blocked(c, None));
    assert!(native_follow::overhead_eye_blocked(c, Some(f64::NAN)));
    c.eye[1] = f64::NAN;
    assert!(native_follow::overhead_eye_blocked(c, Some(119.)));
}

#[test]
fn metro_watch_uses_actual_overhead_eye_while_street_view_remains_selected() {
    let mut c = Camera {
        eye: [-4022.7863486390734,113.08800427077605,-3473.335095242316],
        target: [-4022.7863486390734,11.168004270776049,-3473.3360952423163],
        up:[0.,0.,-1.],fov:55.,near:0.2,
    };
    for view in [View::Eye,View::Third] {
        assert!(native_follow::overhead_clearance(view,true,c));
        assert!(!native_follow::overhead_clearance(view,false,c));
    }
    assert!(native_follow::overhead_eye_blocked(c,None));
    assert!(native_follow::overhead_eye_blocked(c,Some(114.)));
    assert!(!native_follow::overhead_eye_blocked(c,Some(22.)));
    c.up=[-0.8,0.,-0.6];
    assert!(native_follow::overhead_clearance(View::Eye,true,c));
    c.up=[0.,1.,0.];
    assert!(!native_follow::overhead_clearance(View::Eye,true,c));
    c.up=[0.,0.,-1.];
    c.eye[0]+=0.5;
    assert!(!native_follow::overhead_clearance(View::Eye,true,c));
}

struct Scene {
    wall: f64,
    edge: f64,
}
impl Ground for Scene {
    fn height(&self, _: f64, _: f64) -> f64 {
        3.
    }
    fn solid(&self, x: f64, _: f64) -> bool {
        x < self.wall
    }
    fn ready(&self, x: f64, _: f64) -> bool {
        x > self.edge
    }
}
fn game() -> Game {
    let mut g = Game::default();
    g.walker.x = 0.;
    g.walker.y = 0.;
    g.walker.h = 0.;
    g.car = Car::new(0., 0., 0.);
    g.view = View::Third;
    g
}
fn frame(f: &mut NativeFollow, g: &mut Game, w: &impl Ground, old: Option<Camera>) -> Camera {
    f.frame(g, w, old, 1. / 60.).unwrap()
}
fn valid(c: Camera) {
    assert!(c.eye.into_iter().chain(c.target).all(f64::is_finite));
    assert_eq!(c.near, 0.2);
}
#[test]
fn wall_and_missing_tile_retract_and_recover() {
    let mut f = NativeFollow::new(1).unwrap();
    let mut g = game();
    let wall = Scene {
        wall: -1.5,
        edge: -100.,
    };
    let c = frame(&mut f, &mut g, &wall, None);
    valid(c);
    assert!(c.eye[0] > -1.5);
    let mut edge = Scene {
        wall: -100.,
        edge: -0.4,
    };
    let c = frame(&mut f, &mut g, &edge, Some(c));
    assert!(c.eye[0] > -0.4);
    edge.edge = -100.;
    let mut c = c;
    for _ in 0..180 {
        c = frame(&mut f, &mut g, &edge, Some(c));
    }
    assert!(c.eye[0] < -3.5);
}
#[test]
fn passenger_chase_respects_actual_bus_profiles_and_rail_geometry() {
    use native_follow::Transit;
    use sop_core::vehicle::{FourWheelClass, profile};
    let ground = Scene { wall: -100., edge: -100. };
    for (class, back, up) in [
        (FourWheelClass::Bus, 11.5, 6.2),
        (FourWheelClass::Minibus, 9.25, 5.),
    ] {
        let car = Car::from_profile(profile(class, None).unwrap(), 0., 0., 0.).unwrap();
        let mut f = NativeFollow::new(1).unwrap();
        let mut g = game();
        let c = f.transit_frame(&mut g, &ground, Transit::Bus(&car), None, 1./60.).unwrap();
        valid(c);
        assert!((c.eye[0] + back).abs() < 1e-8, "{class:?} {:?}", c.eye);
        assert!((c.eye[1] - 3. - up).abs() < 1e-8, "{class:?} {:?}", c.eye);
        let before = serde_json::to_value(f.snapshot()).unwrap();
        let mut bad = car;
        bad.vy = f64::NAN;
        assert!(f.transit_frame(&mut g, &ground, Transit::Bus(&bad), Some(c), 1./60.).is_err());
        assert_eq!(before, serde_json::to_value(f.snapshot()).unwrap());
    }
    let part = sop_core::trams::Part { x: 0., y: 0., angle: 0. };
    let mut f = NativeFollow::new(2).unwrap();
    let c = f.transit_frame(&mut game(), &ground, Transit::Tram(part, 0.), None, 1./60.).unwrap();
    assert!((c.eye[0] + 15.1).abs() < 1e-8);
    assert!((c.eye[1] - 11.1).abs() < 1e-8);
}

#[test]
fn covered_chase_distinguishes_portals_decks_and_missing_terrain() {
    struct Portal { terrain: f64, deck: Option<f64>, edge: f64 }
    impl Ground for Portal {
        fn height(&self, _: f64, _: f64) -> f64 { self.terrain }
        fn ready(&self, x: f64, _: f64) -> bool { x > self.edge }
        fn solid(&self, x: f64, _: f64) -> bool { x < -2. }
        fn level_height(&self, _: f64, _: f64, _: i32) -> f64 { 3. }
        fn each_level(&self, x: f64, _: f64, visit: &mut dyn FnMut(i32, f64)) {
            if x.abs() < 1. && let Some(h) = self.deck { visit(1, h); }
        }
    }
    for (level, terrain, deck, edge, clear) in [
        (-1, 4.5, None, -100., false),
        (-1, 4.51, None, -100., true),
        (0, 3., Some(4.5), -100., false),
        (0, 3., Some(4.51), -100., true),
        (0, 3., Some(8.), -3., false),
        (0, 3., Some(f64::NAN), -100., false),
    ] {
        let w = Portal { terrain, deck, edge };
        let mut g = game();
        g.driving = true;
        g.car_support.level = Some(level);
        g.car_support.height = Some(3.);
        let mut f = NativeFollow::new(1).unwrap();
        let c = frame(&mut f, &mut g, &w, None);
        assert_eq!(c.eye[0] < -5., clear, "{level} {terrain} {deck:?} {:?}", c.eye);
        assert!(w.ready(c.eye[0], -c.eye[2]));
        assert!(w.solid(-3., 0.));
    }
}

#[test]
fn foot_car_transitions_clamp_actual_blended_eye() {
    let mut f = NativeFollow::new(1).unwrap();
    let mut g = game();
    let open = Scene {
        wall: -100.,
        edge: -100.,
    };
    let mut c = frame(&mut f, &mut g, &open, None);
    let wall = Scene {
        wall: -2.,
        edge: -100.,
    };
    for driving in [true, false, true, false] {
        g.driving = driving;
        for _ in 0..45 {
            c = frame(&mut f, &mut g, &wall, Some(c));
            valid(c);
            assert!(!wall.solid(c.eye[0], -c.eye[2]), "blend entered wall");
        }
    }
}
#[test]
fn jump_pause_and_failed_frame_preserve_state() {
    let w = Scene {
        wall: -100.,
        edge: -100.,
    };
    let mut g = game();
    let mut a = NativeFollow::new(1).unwrap();
    let c = frame(&mut a, &mut g, &w, None);
    let mut b = NativeFollow::new(1).unwrap();
    let mut jumping = game();
    jumping.walker.z = 1.;
    let up = frame(&mut b, &mut jumping, &w, None);
    assert!((up.eye[1] - c.eye[1] - 0.35).abs() < 1e-10);
    g.paused = true;
    let before = serde_json::to_value(a.snapshot()).unwrap();
    let paused = frame(&mut a, &mut g, &w, Some(c));
    assert_eq!(paused.eye, c.eye);
    assert_eq!(serde_json::to_value(a.snapshot()).unwrap(), before);
    g.orbit_yaw = 0.7;
    let bad = Scene {
        wall: -100.,
        edge: 1.,
    };
    assert_eq!(
        a.frame(&mut g, &bad, Some(c), 1. / 60.).unwrap_err(),
        sop_core::follow_camera::Error::Unready
    );
    assert_eq!(g.orbit_yaw, 0.7);
    assert_eq!(serde_json::to_value(a.snapshot()).unwrap(), before);
    assert!(a.frame(&mut g, &w, Some(c), f64::NAN).is_err());
}
#[test]
fn standing_orbit_is_retained_until_car_moves_two_metres() {
    let w = Scene {
        wall: -100.,
        edge: -100.,
    };
    let mut g = game();
    g.driving = true;
    g.orbit_yaw = 0.6;
    g.orbit_pitch = 0.2;
    let mut f = NativeFollow::new(8).unwrap();
    f.looked();
    let mut c = frame(&mut f, &mut g, &w, None);
    for _ in 0..90 {
        c = frame(&mut f, &mut g, &w, Some(c));
    }
    assert!((g.orbit_yaw - 0.6).abs() < 1e-12);
    g.car.x = 2.1;
    for _ in 0..90 {
        c = frame(&mut f, &mut g, &w, Some(c));
    }
    assert!(g.orbit_yaw.abs() < 0.02);
    let old = f.snapshot().chased;
    f.reset().unwrap();
    g.car.x = 50.;
    c = frame(&mut f, &mut g, &w, Some(c));
    valid(c);
    assert_ne!(old, f.snapshot().chased);
    assert!(c.eye[0] > 40.);
    f.rest();
    assert!(f.snapshot().mode.is_none());
    assert!(NativeFollow::new(0).is_err());
}

#[test]
fn boarding_sit_uses_entry_heading_and_long_blend_is_atomic() {
    use sop_core::{
        boarding::{InPhase, Play},
        interaction::VehicleGeometry,
    };
    let w = Scene {
        wall: -100.,
        edge: -100.,
    };
    let mut g = game();
    g.boarding.play = Some(Play::In {
        door: VehicleGeometry::default().doors[0],
        phase: InPhase::Sit,
        t: 0.,
        driver: false,
        shared_door: false,
        from: [0., 0.],
        h0: std::f64::consts::FRAC_PI_2,
    });
    let mut f = NativeFollow::new(1).unwrap();
    let c = frame(&mut f, &mut g, &w, None);
    assert!(c.eye[0].abs() < 0.5 && c.eye[2] > 3.5);
    g.driving = true;
    let old = serde_json::to_value(f.snapshot()).unwrap();
    let mut distant = c;
    distant.eye = [-25., 5., 0.];
    distant.target = [0., 3., 0.];
    assert_eq!(
        f.frame(&mut g, &w, Some(distant), 0.001).unwrap_err(),
        sop_core::follow_camera::Error::Limit
    );
    assert_eq!(serde_json::to_value(f.snapshot()).unwrap(), old);
}

struct Files(std::path::PathBuf);
impl sop_world::AssetSource for Files {
    async fn read(&self, path: &str) -> anyhow::Result<Vec<u8>> {
        Ok(std::fs::read(self.0.join(path))?)
    }
}
fn immediate<F: std::future::Future>(future: F) -> F::Output {
    let mut f = std::pin::pin!(future);
    let mut cx = std::task::Context::from_waker(std::task::Waker::noop());
    match f.as_mut().poll(&mut cx) {
        std::task::Poll::Ready(v) => v,
        _ => panic!("local read pending"),
    }
}
#[test]
fn real_loaded_native_tile_uses_current_collision_support() -> anyhow::Result<()> {
    use sop_world::{MapIndex, streaming::TileId, tile_job::TileBytes};
    let source = Files(
        std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../public/data/ujezd_now"),
    );
    let index = std::sync::Arc::new(MapIndex::decode(&std::fs::read(
        source.0.join("index.json"),
    )?)?);
    let tile = immediate(TileBytes::fetch(&source, &index, TileId(2, 1)))?.build(index)?;
    let w = &tile.world;
    let b = w.bounds;
    let mut g = game();
    let mut found = false;
    'outer: for x in (2..248).step_by(2) {
        for y in (2..248).step_by(2) {
            let p = [b[0] + f64::from(x), b[1] + f64::from(y)];
            if p[0] < b[2] - 2. && p[1] < b[3] - 2. && w.ready(p[0], p[1]) && !w.solid(p[0], p[1]) {
                g.walker.x = p[0];
                g.walker.y = p[1];
                found = true;
                break 'outer;
            }
        }
    }
    assert!(found);
    g.refresh_support(w);
    let mut f = NativeFollow::new(1).unwrap();
    let mut c = frame(&mut f, &mut g, w, None);
    for yaw in [0., 0.5, 1., 1.5, 2., 2.5, 3.] {
        g.orbit(yaw, 0.);
        f.looked();
        c = frame(&mut f, &mut g, w, Some(c));
        valid(c);
        assert!(w.ready(c.eye[0], -c.eye[2]));
        assert!(!g.active_ground(w).solid(c.eye[0], -c.eye[2]));
    }
    Ok(())
}
