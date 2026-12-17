#[allow(dead_code, unused_imports)] // real adapter re-exports its device/label leaves; no device is opened
#[path = "../src/native_gamepad.rs"]
mod native_gamepad;
#[path = "../src/native_overhead_zoom.rs"]
mod native_overhead_zoom;
use native_overhead_zoom::{State, wheel_delta};
use sop_core::Camera;
use winit::{dpi::PhysicalPosition, event::MouseScrollDelta};
#[test]
fn camera_ground_is_read_only_until_a_supported_step_is_accepted() {
    use sop_app::overhead_zoom::Subject::Foot;
    let mut zoom = State::default();
    let at = [-256.25, -13.];
    zoom.advance_scene(7, Foot, at, [0.; 2], 0., |_, _| Some(-4.)).unwrap();
    zoom.advance_scene(7, Foot, at, [0.; 2], 0.1, |_, _| Some(6.)).unwrap();
    let accepted = zoom.view_ground(7).unwrap();
    assert!((accepted + 1.).abs() < 1e-12);
    assert_eq!(zoom.view_ground(8), None);
    assert!(zoom.advance_scene(7, Foot, at, [4., 2.], 0.1, |_, _| None).is_err());
    assert_eq!(zoom.view_ground(7), Some(accepted));
    zoom.detach();
    assert_eq!(zoom.view_ground(7), None);
}

fn camera() -> Camera {
    Camera {
        eye: [12., 127.5, -8.999],
        target: [12., 37.5, -9.],
        up: [0., 0., -1.],
        fov: 55.,
        near: 1.,
    }
}
#[test]
fn flight_height_uses_the_lowest_crossing_only_over_an_obstacle_or_ramp() {
    struct Crossing;
    impl sop_core::play::Ground for Crossing {
        fn ready(&self, x: f64, _: f64) -> bool { x >= 0. }
        fn height(&self, x: f64, _: f64) -> f64 { assert!(x >= 0.); 2. }
        fn solid(&self, x: f64, _: f64) -> bool { x == 0. }
        fn each_level(&self, x: f64, _: f64, visit: &mut dyn FnMut(i32, f64)) {
            visit(2, 14.);
            visit(-1, -8.);
            visit(1, if x == 1. { 3. } else { 8. });
        }
    }
    use native_overhead_zoom::flight_height;
    assert_eq!(flight_height(&Crossing, -1., 0.), None);
    assert_eq!(flight_height(&Crossing, 0., 0.), Some(8.));
    assert_eq!(flight_height(&Crossing, 1., 0.), Some(3.));
    assert_eq!(flight_height(&Crossing, 2., 0.), Some(2.));
}

#[test]
fn heading_up_matches_source_short_arc_pause_and_return_to_north() {
    use sop_app::overhead_zoom::{Compass,Subject,overhead_axis};
    let mut compass=Compass::default();
    assert_eq!(compass.screen_up(),[0.,-1.]);
    // main.ts heading-up branch on consecutive frames, including a wrap.
    for (enabled,nose,dt,x,z) in [
        (true,Some(0.),0.05,0.38268343236508984,-0.9238795325112867),
        (true,Some(3.13),0.05,-0.09513252477869844,-0.9954646165129277),
        (true,Some(-3.13),0.05,-0.45025838907799043,-0.8928983049960914),
        (true,None,0.03,-0.38665017897620135,-0.922226457600123),
        (false,None,0.05,-0.34042789209217567,-0.9402706260889351),
        (false,None,0.,-0.34042789209217567,-0.9402706260889351),
        (false,None,0.4,0.,-1.),
    ] {
        let up=compass.advance(enabled,nose,dt).unwrap();
        assert!(overhead_axis(up));
        assert!((up[0]-x).abs()<1e-12 && (up[2]-z).abs()<1e-12);
        assert_eq!([up[0],up[2]],compass.screen_up());
    }
    assert!(compass.advance(true,Some(f64::NAN),0.01).is_err());
    assert_eq!(compass.screen_up(),[0.,-1.]);
    for (subject,lead) in [(Subject::Drive(10.),0.7),(Subject::CentredDrive(10.),0.1)] {
        let mut zoom=State::default();
        zoom.advance_scene(1,subject,[0.;2],[10.,0.],0.05,|_,_|Some(1.)).unwrap();
        let c=zoom.scene_frame().unwrap();
        assert_eq!(c.fov,38.);
        assert!((c.target[0]-2.*lead).abs()<1e-12);
        assert!((zoom.height()-91.64).abs()<1e-12);
    }
}

#[test]
fn continuous_source_camera_across_a_ride_flight_and_return_to_street() {
    use sop_app::overhead_zoom::Subject::*;
    let mut zoom=State::default();
    let mut x=18.;
    let mut y=9.;
    let mut z=22.;
    let mut height=90.;
    assert!(zoom.scene_frame().is_err());
    for (subject,lead,wanted,actor_z,dt) in [
        (Foot,0.3,90.,22.,0.04),
        (Tram(4.),0.5,161.,24.,0.05),
        (Drive(15.),0.7,118.75,23.,0.08),
        (TramDriver{speed:15.,centred:true},0.1,171.,23.,0.08),
        (Foot,0.3,90.,25.,0.01),
        (Helicopter{speed:24.,above_ground:62.},0.7,252.,21.,0.05),
        (Foot,0.3,90.,78.,0.03),
        (Foot,0.3,90.,12.,0.),
    ] {
        zoom.advance_scene(9,subject,[18.,9.],[3.,-4.],dt,|_,_|Some(actor_z)).unwrap();
        x+=(18.+3.*lead-x)*dt*4.;
        y+=(9.-4.*lead-y)*dt*4.;
        z+=(actor_z-z)*dt*3.;
        height+=(wanted-height)*dt*if wanted>height{1.6}else{0.9};
        let frame=zoom.scene_frame().unwrap();
        for (a,b) in frame.eye.into_iter().zip([x,z+height,-y+0.001]){
            assert!((a-b).abs()<1e-10);
        }
        let good=frame.eye;
        assert!(zoom.advance_scene(9,subject,[99.,9.],[3.,-4.],0.1,|_,_|None).is_err());
        assert_eq!(zoom.scene_frame().unwrap().eye,good);
    }
    zoom.pad(2.).unwrap();
    zoom.advance_scene(9,Helicopter{speed:24.,above_ground:62.},[18.,9.],[3.,-4.],1.,|_,_|Some(21.)).unwrap();
    assert_eq!(zoom.height(),442.); // Zoom scales clearance, never the aircraft's altitude.
    let accepted=zoom.viewpoint(9).unwrap();
    zoom.rebind_player(10,[18.,9.],[18.,9.]);
    assert_eq!(zoom.viewpoint(10),Some(accepted));
    assert_eq!(zoom.viewpoint(9),None);
    zoom.rebind_player(11,[18.,9.],[92.,9.]);
    assert_eq!(zoom.viewpoint(11),None);
    zoom.advance_scene(11,Foot,[92.,9.],[0.,0.],0.,|_,_|Some(45.)).unwrap();
    zoom.detach();
    assert!(zoom.scene_frame().is_err());
    zoom.advance_scene(9,Foot,[1000.,800.],[0.,0.],0.,|_,_|Some(42.)).unwrap();
    assert_eq!(zoom.scene_frame().unwrap().target,[1000.,42.,-800.]);
    zoom.advance_scene(10,Foot,[12.,-4.],[0.,0.],0.,|_,_|Some(23.)).unwrap();
    assert_eq!(zoom.scene_frame().unwrap().target,[12.,23.,4.]);
}

#[test]
fn driving_interpolates_real_speed_and_uses_one_height_for_draw_and_radius() {
    let mut zoom = State::default();
    let mut height = 90.;
    for (speed, dt, want) in [
        (Some(0.), 1. / 60., 94.),
        (Some(15.), 0.05, 118.75),
        (Some(22.), 0., 130.3),
        (Some(15.), 1., 118.75),
        (Some(5.), 0.05, 102.25),
        (Some(42.), 0.05, 136.),
        (None, 0.05, 90.),
    ] {
        let k: f64 = if want > height { 1.6 } else { 0.9 };
        height += (want - height) * (dt * k).min(1.);
        zoom.advance_drive(2, speed, dt).unwrap();
        let top = zoom.frame(camera()).unwrap();
        assert_eq!(top.target, camera().target);
        assert!((top.eye[1] - top.target[1] - height).abs() < 1e-10);
        let radius = height * (55f64.to_radians() / 2.).tan() * 1f64.hypot(1.5) + 15.;
        assert!((zoom.offscreen_radius(55., 1.5).unwrap() - radius).abs() < 1e-10);
    }
    let before = zoom.height();
    for (speed, dt) in [(f64::MAX, 1.), (f64::INFINITY, 1.), (-1., 0.), (5., f64::NAN), (f64::NAN, 1.)] {
        assert!(zoom.advance_drive(2, Some(speed), dt).is_err());
        assert_eq!(zoom.height(), before);
    }
    zoom.pad(2.).unwrap();
    zoom.advance_drive(2, Some(10.), 0.).unwrap();
    assert_eq!(zoom.height(), before);
    zoom.advance_drive(2, Some(10.), 1.).unwrap();
    assert_eq!(zoom.height(), 221.);
    zoom.advance_drive(3, None, 0.).unwrap();
    assert_eq!(zoom.height(), 180.);
}

#[test]
fn driving_lead_follows_actual_velocity_and_selected_support_once_per_frame() {
    let mut zoom = State::default();
    let actor = [12., 9.];
    let velocity = [20., -10.];
    let floor = |x: f64, _: f64| Some(37.5 + (x - 12.) * 0.25);
    zoom.advance_drive(3, Some(20f64.hypot(10.)), 0.05).unwrap();
    zoom.follow_drive(actor, velocity, 0.05, floor).unwrap();
    let p = zoom.frame(camera()).unwrap();
    // 0.7 seconds ahead, lerp at 4/s and ground at 3/s.
    for (a, b) in p.target.into_iter().zip([14.8, 37.605, -7.6]) {
        assert!((a - b).abs() < 1e-10);
    }
    assert_eq!(p.eye[0], p.target[0]);
    assert_eq!(p.eye[2], p.target[2] + 0.001);
    zoom.follow_drive(actor, velocity, 0., floor).unwrap();
    assert_eq!(zoom.frame(camera()).unwrap().eye, p.eye);
    for unavailable in [None, Some(f64::NAN)] {
        assert!(zoom.follow_drive(actor, velocity, 0.05, |_, _| unavailable).is_err());
        assert_eq!(zoom.frame(camera()).unwrap().eye, p.eye);
    }
    zoom.advance_drive(4, Some(0.), 0.).unwrap();
    assert_eq!(zoom.frame(camera()).unwrap().target, camera().target);
}

#[test]
fn source_input_clamps_preserve_actual_ground_and_default_projection_without_resources() {
    let mut zoom = State::default();
    let base = camera();
    let same = zoom.frame(base).unwrap();
    assert_eq!(same.eye, base.eye);
    assert_eq!(same.target, base.target);
    zoom.wheel(100.).unwrap();
    assert!((zoom.factor() - (0.12f64).exp()).abs() < 1e-14);
    zoom.wheel(-100.).unwrap();
    assert!((zoom.height() - 90.).abs() < 1e-12);
    zoom.wheel(f64::MAX).unwrap();
    assert_eq!(zoom.factor(), 4.);
    let far = zoom.frame(base).unwrap();
    assert_eq!(far.eye[1], 397.5);
    assert_eq!(far.target, base.target);
    zoom.wheel(-f64::MAX).unwrap();
    assert_eq!(zoom.factor(), 0.5);
    assert_eq!(zoom.frame(base).unwrap().eye[1], 82.5);
    for bad in [f64::NAN, f64::INFINITY] {
        assert!(zoom.wheel(bad).is_err());
        assert!(zoom.pad(bad).is_err());
        assert_eq!(zoom.factor(), 0.5);
    }
    assert!(zoom.pad(0.).is_err());
    let mut street = base;
    street.up = [0., 1., 0.];
    assert!(zoom.frame(street).is_err());
    let mut invalid = base;
    invalid.target[1] = f64::NAN;
    assert!(zoom.frame(invalid).is_err());
    for (width, height) in [(960., 640.), (1280., 800.)] {
        let aspect = width / height;
        let radius = State::default().offscreen_radius(55., aspect).unwrap();
        assert_eq!(
            radius,
            90. * (55f64.to_radians() / 2.).tan() * 1f64.hypot(aspect) + 15.
        );
        assert!(State::default().offscreen_radius(55., aspect * 2.).unwrap() > radius);
    }
}
#[test]
fn actual_native_line_pixel_dpr_mapping_and_existing_source_pad_are_not_new_camera_controls() {
    assert_eq!(
        wheel_delta(MouseScrollDelta::LineDelta(0., 1.), 1.).unwrap(),
        -100.
    );
    assert_eq!(
        wheel_delta(
            MouseScrollDelta::PixelDelta(PhysicalPosition::new(0., 200.)),
            2.
        )
        .unwrap(),
        -100.
    );
    assert!(wheel_delta(MouseScrollDelta::LineDelta(0., 1.), 0.).is_err());
    use native_gamepad::Context::{Gameplay, Metro, Panel};
    let mut pad = native_gamepad::State::default();
    let mut zoom = State::default();
    let raw = native_gamepad::Raw {
        axes: [0., 0., 0., 1.],
        ..Default::default()
    };
    for _ in 0..60 {
        let f = pad.poll(Some(raw), true, Gameplay, false, 1. / 60.);
        assert_eq!(f.look_degrees, [0., 0.]);
        zoom.pad(f.zoom).unwrap();
    }
    assert!((zoom.factor() - (1.2f64).exp()).abs() < 1e-12);
    for (focused, panel, street) in [
        (false, Gameplay, false),
        (true, Panel, false),
        (true, Metro, false),
        (true, Gameplay, true),
    ] {
        let f = pad.poll(Some(raw), focused, panel, street, 1. / 60.);
        assert_eq!(f.zoom, 1.);
    }
    let neutral = pad.poll(
        Some(native_gamepad::Raw {
            axes: [0., 0., 0., 0.179],
            ..Default::default()
        }),
        true,
        Gameplay,
        false,
        1. / 60.,
    );
    assert_eq!(neutral.zoom, 1.);
}

#[test]
fn genuine_tram_scale_zooms_the_current_passenger_target_after_core_validation() {
    let mut zoom = State::default();
    let mut base = camera();
    base.eye[0] = -4094.;
    base.target[0] = -4094.;
    for scale in [1., 6., 12.] {
        let frame = zoom.tram_frame(base, scale).unwrap();
        assert_eq!(frame.target, base.target);
        assert_eq!(frame.eye[0], base.eye[0]);
        assert_eq!(frame.eye[1] - frame.target[1], 125. + (scale - 1.) * 12.);
    }
    zoom.pad(2.).unwrap();
    assert_eq!(zoom.tram_frame(base, 6.).unwrap().eye[1] - base.target[1], 370.);
    let mut wrong = base;
    wrong.eye[1] += 25.;
    assert!(zoom.tram_frame(wrong, 6.).is_err());
    for scale in [f64::NAN, 0., 13.] {
        assert!(zoom.tram_frame(base, scale).is_err());
    }
}
