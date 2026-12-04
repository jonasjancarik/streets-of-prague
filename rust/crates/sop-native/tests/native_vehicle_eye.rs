#[allow(dead_code, reason = "Focused cabin fixture; complete Fire cabin is consumed by the application scenario")]
#[path = "../src/native_vehicle_eye.rs"]
mod native_vehicle_eye;
use glam::{DVec3, DVec4};
use native_vehicle_eye::{Cabin, Error, Frame, frame};
use sop_core::{
    driving::{Car, Controls},
    play::{Game, Ground, View},
    presentation::{Transform, car_transform},
    vehicle::{FourWheelClass, profile},
};
use sop_world::models::{Model, PreparedHatch, formed_sedan::PreparedFormedSedan};
use std::{
    alloc::{GlobalAlloc, Layout, System},
    cell::Cell,
    sync::OnceLock,
};
thread_local! { static ALLOCS: Cell<Option<usize>> = const { Cell::new(None) }; }
struct Count;
fn allocation() {
    let _ = ALLOCS.try_with(|a| {
        if let Some(n) = a.get() {
            a.set(Some(n + 1));
        }
    });
}
unsafe impl GlobalAlloc for Count {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 {
        allocation();
        unsafe { System.alloc(l) }
    }
    unsafe fn alloc_zeroed(&self, l: Layout) -> *mut u8 {
        allocation();
        unsafe { System.alloc_zeroed(l) }
    }
    unsafe fn realloc(&self, p: *mut u8, l: Layout, n: usize) -> *mut u8 {
        allocation();
        unsafe { System.realloc(p, l, n) }
    }
    unsafe fn dealloc(&self, p: *mut u8, l: Layout) {
        unsafe { System.dealloc(p, l) }
    }
}
#[global_allocator]
static ALLOC: Count = Count;
fn root() -> std::path::PathBuf {
    std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../..")
}
fn load_hatch() -> PreparedHatch {
    Model::prepare_formed_hatch(
        &std::fs::read(root().join("public/cars.glb")).unwrap(),
        &std::fs::read(root().join("public/hatch-street.glb")).unwrap(),
    )
    .unwrap()
}
fn hatch() -> &'static PreparedHatch {
    static H: OnceLock<PreparedHatch> = OnceLock::new();
    H.get_or_init(load_hatch)
}
fn game(class: FourWheelClass) -> Game {
    let mut g = Game::default();
    g.car = Car::from_profile(profile(class, None).unwrap(), 12., 34., 0.).unwrap();
    g.view = View::Eye;
    g.take_seat();
    g
}
fn body() -> Transform {
    Transform {
        origin: [12., 34., 2.],
        axes: [[1., 0., 0.], [0., 1., 0.], [0., 0., 1.]],
    }
}
fn close(a: DVec3, b: DVec3) {
    assert!((a - b).length() < 1e-10, "{a:?} != {b:?}");
}
fn dashboard(f: Frame, layout: &[f64], b: Transform) {
    let (projection, view) = f.camera.matrices(16. / 9.);
    // passengerCabin.ts/hatch_cabin.rs actual upper dashboard at the driver.
    let top =
        b.render_matrix_f64() * DVec4::new(layout[0] - 0.13, layout[4] - 0.015, -layout[10], 1.);
    let clip = projection * view * top;
    let ndc = clip.truncate() / clip.w;
    assert!(clip.w > 0. && ndc.x.abs() < 1. && ndc.y > -1. && ndc.y < 0.);
    assert!(ndc.z > 0. && ndc.z < 1.);
}
#[test]
fn actual_source_hatch_anchor_frames_dashboard_without_self_or_glass() {
    let g = game(FourWheelClass::Hatch);
    let f = frame(&g, Cabin::Hatch(hatch()), body()).unwrap();
    assert_eq!(native_vehicle_eye::PROFILE, "NativeCockpit");
    close(f.local_eye.into(), DVec3::new(-0.04, 1.28, -0.42));
    close(f.camera.eye.into(), DVec3::new(11.96, 3.28, -34.42));
    assert_eq!(f.camera.fov, 55.);
    assert_eq!(f.camera.near, 0.055);
    assert!(f.visibility.hide_self && f.visibility.hide_own_glazing);
    dashboard(f, &hatch().fittings.cabin_layout, body());
    assert_eq!(
        frame(&g, Cabin::Unavailable, body()).unwrap_err(),
        Error::Unready
    );
}
#[test]
fn actual_source_ambulance_eye_uses_its_authored_cab_without_inventing_a_driver_seat() {
    let mut p = sop_world::models::ambulance_service::PreparedAmbulance::prepare().unwrap();
    let g = game(FourWheelClass::Ambulance);
    assert!(p.metadata.pages.iter().all(|page| page.driver_seat.is_none()));
    let f = frame(&g, Cabin::Ambulance(&p), body()).unwrap();
    close(f.local_eye.into(), DVec3::new(1.15, 1.95, -0.45));
    close(f.camera.eye.into(), body().render_matrix_f64().transform_point3(f.local_eye.into()));
    assert!(f.visibility.hide_self && f.visibility.hide_own_glazing);
    p.metadata.vr_cab[0] = f64::NAN;
    assert_eq!(frame(&g, Cabin::Ambulance(&p), body()).unwrap_err(), Error::InvalidCabin);
}
struct Slope;
impl Ground for Slope {
    fn height(&self, x: f64, y: f64) -> f64 {
        2. + x * 0.05 - y * 0.025
    }
    fn solid(&self, _: f64, _: f64) -> bool {
        false
    }
}
#[test]
fn actual_physical_pose_suspension_and_look_are_used_without_another_clock_or_allocation() {
    let mut g = game(FourWheelClass::Hatch);
    for _ in 0..180 {
        g.tick(&Slope, Controls::default(), 1. / 60.);
    }
    assert!(g.car.physical.is_some());
    let b = car_transform(&g.car, &g.car_support, &Slope).unwrap();
    let f = frame(&g, Cabin::Hatch(hatch()), b).unwrap();
    let m = b.render_matrix_f64();
    close(f.camera.eye.into(), m.transform_point3(f.local_eye.into()));
    close(f.camera.up.into(), m.y_axis.truncate());
    assert!((m.y_axis.truncate() - DVec3::Y).length() > 0.01);
    g.orbit_yaw = std::f64::consts::FRAC_PI_2;
    g.orbit_pitch = -native_vehicle_eye::NEUTRAL_PITCH;
    let looked = frame(&g, Cabin::Hatch(hatch()), b).unwrap();
    close(
        (DVec3::from(looked.camera.target) - DVec3::from(looked.camera.eye)).normalize(),
        -m.z_axis.truncate(),
    );
    g.orbit_yaw += std::f64::consts::TAU * 10.;
    close(
        frame(&g, Cabin::Hatch(hatch()), b)
            .unwrap()
            .camera
            .target
            .into(),
        looked.camera.target.into(),
    );
    g.orbit_yaw = 0.;
    for pitch in [-10., 10.] {
        g.orbit_pitch = pitch;
        let camera = frame(&g, Cabin::Hatch(hatch()), b).unwrap().camera;
        let ahead = (DVec3::from(camera.target) - DVec3::from(camera.eye)).normalize();
        assert!(
            (ahead.dot(m.y_axis.truncate()) - pitch.signum() * (60_f64.to_radians()).sin()).abs()
                < 1e-10
        );
    }
    g.paused = true;
    let elapsed = g.elapsed;
    ALLOCS.with(|a| a.set(Some(0)));
    for _ in 0..120 {
        std::hint::black_box(frame(&g, Cabin::Hatch(hatch()), b).unwrap());
    }
    let allocations = ALLOCS.with(|a| a.replace(None).unwrap());
    assert_eq!(allocations, 0);
    assert_eq!(g.elapsed, elapsed);
}
#[test]
fn transitions_other_bodies_invalid_cabins_and_nonrigid_poses_refuse() {
    let mut g = game(FourWheelClass::Hatch);
    g.driving = false;
    assert_eq!(
        frame(&g, Cabin::Hatch(hatch()), body()).unwrap_err(),
        Error::Inactive
    );
    g.driving = true;
    g.boarding.play = Some(sop_core::boarding::Play::Out {
        door: g.car.interaction_geometry.doors[0],
        phase: sop_core::boarding::OutPhase::Open,
        t: 0.,
    });
    assert_eq!(
        frame(&g, Cabin::Hatch(hatch()), body()).unwrap_err(),
        Error::Inactive
    );
    g.boarding.play = None;
    g.view = View::Third;
    assert_eq!(
        frame(&g, Cabin::Hatch(hatch()), body()).unwrap_err(),
        Error::Inactive
    );
    g.view = View::Eye;
    for class in [
        FourWheelClass::Van,
        FourWheelClass::Sedan,
        FourWheelClass::Taxi,
    ] {
        g.car = Car::from_profile(profile(class, None).unwrap(), 12., 34., 0.).unwrap();
        assert_eq!(
            frame(&g, Cabin::Hatch(hatch()), body()).unwrap_err(),
            Error::UnsupportedBody
        );
    }
    g = game(FourWheelClass::Hatch);
    for mut bad in [body(); 4].into_iter().enumerate() {
        match bad.0 {
            0 => bad.1.origin[2] = f64::NAN,
            1 => bad.1.axes[0][0] = 2.,
            2 => bad.1.axes[0][0] = -1.,
            _ => bad.1.origin[0] = 1e6 + 1.,
        }
        assert_eq!(
            frame(&g, Cabin::Hatch(hatch()), bad.1).unwrap_err(),
            Error::InvalidTransform
        );
    }
    g.orbit_yaw = f64::NAN;
    assert_eq!(
        frame(&g, Cabin::Hatch(hatch()), body()).unwrap_err(),
        Error::InvalidLook
    );
    g.orbit_yaw = 0.;
    let mut h = load_hatch();
    let valid = h.fittings.cabin_layout.clone();
    for index in [0, 3, 5, 9] {
        h.fittings.cabin_layout.clone_from(&valid);
        h.fittings.cabin_layout[index] = f64::NAN;
        assert_eq!(
            frame(&g, Cabin::Hatch(&h), body()).unwrap_err(),
            Error::InvalidCabin
        );
    }
    for layout in [vec![], vec![0.; 58]] {
        h.fittings.cabin_layout = layout;
        assert_eq!(
            frame(&g, Cabin::Hatch(&h), body()).unwrap_err(),
            Error::InvalidCabin
        );
    }
}
#[test]
#[ignore = "requires existing genuine formed-Sedan CPU cache, never generates it"]
fn actual_source_sedan_cabin_uses_its_own_anchor_and_dashboard() {
    let cache = std::env::var_os("SOP_FORMED_SEDAN_CACHE")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|| root().join(".codex-attachments/cache/formed-sedan-v1.bin"));
    let p = PreparedFormedSedan::decode(
        &std::fs::read(cache).unwrap(),
        &std::fs::read(root().join("public/cars.glb")).unwrap(),
        &std::fs::read(root().join("public/sedan-street.glb")).unwrap(),
        None,
    )
    .unwrap();
    let g = game(FourWheelClass::Sedan);
    let f = frame(&g, Cabin::Sedan(&p), body()).unwrap();
    close(f.local_eye.into(), DVec3::new(0.165, 1.28, -0.4368));
    dashboard(f, &p.body.cabin_layout, body());
    assert_ne!(
        f.local_eye,
        frame(&game(FourWheelClass::Hatch), Cabin::Hatch(hatch()), body())
            .unwrap()
            .local_eye
    );
}

#[test]
#[ignore = "requires the existing authenticated complete bus model bank, never regenerates it"]
fn actual_source_bus_minibus_cab_uses_full_body_pose_and_original_clock() {
    let bytes=std::fs::read(std::env::var_os("SOP_BUS_MODEL_CACHE").expect("actual bus bank")).unwrap();
    let drivers=std::fs::read(root().join("public/car-drivers.glb")).unwrap();
    let bank=sop_world::models::bus_service::PreparedBuses::decode(std::sync::Arc::from(bytes),&drivers).unwrap();
    for (class,cab) in [(FourWheelClass::Bus,[1.1,1.95]),(FourWheelClass::Minibus,[1.05,1.85])]{
        let g=game(class);let d=g.car.dimensions();let b=body();let elapsed=g.elapsed;
        let f=frame(&g,Cabin::Bus(&bank),b).unwrap();
        assert_eq!(f.local_eye,[d.length/2.-cab[0],cab[1],-(d.width/2.-0.6)]);
        close(f.camera.eye.into(),b.render_matrix_f64().transform_point3(f.local_eye.into()));
        assert!(f.visibility.hide_self&&f.visibility.hide_own_glazing);
        assert!(g.car.four_wheel().unwrap().physical_spec.cabin.is_none(),"camera admission does not invent a solver cabin");
        ALLOCS.with(|a|a.set(Some(0)));
        for _ in 0..120{std::hint::black_box(frame(&g,Cabin::Bus(&bank),b).unwrap());}
        assert_eq!(ALLOCS.with(|a|a.replace(None).unwrap()),0);assert_eq!(g.elapsed,elapsed);
        assert_eq!(frame(&g,Cabin::Unavailable,b).unwrap_err(),Error::Unready);
    }
}
#[test]
#[ignore = "requires existing authenticated near-bank asset; never regenerates it"]
fn actual_six_ordinary_cabins_use_their_own_source_anchor_and_body(){
 let cache=std::env::var_os("SOP_NEAR_TRAFFIC_CACHE").map(std::path::PathBuf::from).unwrap_or_else(||root().join(".codex-attachments/cache/near-traffic-v1.bin"));
 let bank=sop_world::models::near_traffic::PreparedNearTraffic::decode(&std::fs::read(cache).unwrap(),&std::fs::read(root().join("public/cars.glb")).unwrap()).unwrap();let mut count=0;
 for p in sop_core::vehicle::profiles().filter(|p|p.class.ordinary()&&!matches!(p.class,FourWheelClass::Hatch|FourWheelClass::Sedan)){
  let class=p.class;let mut g=Game::default();g.car=Car::from_profile(p,12.,34.,0.).unwrap();if !sop_core::traffic::CityVehicle::supported_player_four_wheel(&g.car){continue;}g.car.dent_at(0.,0.,0.2,None).unwrap();assert!(!g.car.damage_state().unwrap().blows().is_empty());g.view=View::Eye;g.take_seat();let before=g.elapsed;let b=bank.get(class).unwrap();let f=frame(&g,Cabin::Ordinary(b),body()).unwrap();let l=&b.cabin_layout;assert_eq!(f.local_eye,[l[9]-0.06,(l[3]+0.205+0.74).min(l[5]-0.1),-l[10]]);close(f.camera.eye.into(),body().render_matrix_f64().transform_point3(f.local_eye.into()));assert!(f.visibility.hide_self&&f.visibility.hide_own_glazing);assert_eq!(g.elapsed,before);let wrong=bank.bodies().iter().find(|b|b.class!=class).unwrap();assert_eq!(frame(&g,Cabin::Ordinary(wrong),body()).unwrap_err(),Error::InvalidCabin);count+=1;
 }assert_eq!(count,51);
}
