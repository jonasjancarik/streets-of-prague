#[allow(dead_code, unused_imports)] // real adapter re-exports its device/label leaves; no device is opened
#[path = "../src/native_gamepad.rs"]
mod native_gamepad;
#[path = "../src/native_overhead_zoom.rs"]
mod native_overhead_zoom;
use native_overhead_zoom::{State, wheel_delta};
use sop_core::Camera;
use winit::{dpi::PhysicalPosition, event::MouseScrollDelta};
fn camera() -> Camera {
    Camera {
        eye: [12., 137.5, -8.999],
        target: [12., 37.5, -9.],
        up: [0., 0., -1.],
        fov: 55.,
        near: 1.,
    }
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
    assert!((zoom.height() - 100.).abs() < 1e-12);
    zoom.wheel(f64::MAX).unwrap();
    assert_eq!(zoom.factor(), 4.);
    let far = zoom.frame(base).unwrap();
    assert_eq!(far.eye[1], 437.5);
    assert_eq!(far.target, base.target);
    zoom.wheel(-f64::MAX).unwrap();
    assert_eq!(zoom.factor(), 0.5);
    assert_eq!(zoom.frame(base).unwrap().eye[1], 87.5);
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
            100. * (55f64.to_radians() / 2.).tan() * 1f64.hypot(aspect) + 15.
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
