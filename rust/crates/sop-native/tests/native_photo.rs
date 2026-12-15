#[allow(dead_code)] // controller APIs are composed by the actual native app next
#[path = "../src/native_photo.rs"]
mod native_photo;
#[allow(dead_code)] // Same production export capsule; OS/App host stays Native.
#[path = "../src/native_feedback.rs"]
mod native_feedback;
use native_photo::{Error, State};
use sop_core::{
    Camera,
    clock::{Clock, DAY},
};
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
fn photo_accepts_rotated_overhead_only_with_a_valid_horizontal_axis() {
    for up in [[1.,0.,0.],[-0.8,0.,-0.6],[0.,1.,0.],[0.,0.,0.],[f64::NAN,0.,1.]] {
        let mut p=State::default();
        let ok=p.enter(1,Camera{up,..camera()},60.,false).is_ok();
        assert_eq!(ok,up[0].is_finite() && up[0]!=0.);
        if ok {assert_eq!(p.wanted().unwrap().heading,0.);}
    }
}
#[test]
fn photo_restores_source_minute_and_pause_without_importing_or_mutating_gameplay() {
    let mut p = State::default();
    let mut clock = Clock {
        t: 2. * DAY + 12. * 3600. + 34. * 60. + 56.75,
        linked_time: true,
    };
    let day = clock.day();
    p.enter(7, camera(), clock.t, false).unwrap();
    assert_eq!(p.original_paused(), Some(false));
    clock.set_time(p.time(7, 845.).unwrap());
    assert_eq!(clock.day(), day);
    assert_eq!(clock.hour(), 14.);
    assert_eq!(clock.minute(), 5.);
    let back = p.close(7).unwrap();
    clock.set_time(back.seconds_of_day);
    assert!(!back.paused);
    assert_eq!(clock.t, 2. * DAY + 12. * 3600. + 34. * 60.);
    assert!(!p.active());
    assert!(clock.linked_time);
    p.enter(8, camera(), clock.t, true).unwrap();
    assert!(p.close(8).unwrap().paused);
}
#[test]
fn source_orbit_pan_wheel_and_independent_detail_sky_life_policy_stay_bounded() {
    let mut p = State::default();
    p.enter(2, camera(), 43200., false).unwrap();
    let initial = p.wanted().unwrap();
    p.orbit(2, 450., 60.).unwrap();
    let c = p.wanted().unwrap();
    assert_eq!(c.heading, 90.);
    assert!((c.height - 50.).abs() < 1e-12);
    assert!(c.detail() && c.sky());
    let cam = p
        .frame(2, |x, y| {
            assert_eq!([x, y], [12., 9.]);
            Some(37.5)
        })
        .unwrap()
        .unwrap();
    assert_eq!(cam.up, [0., 1., 0.]);
    assert_eq!(cam.fov, 38.);
    assert_eq!(cam.near, 1.);
    assert!((cam.eye[1] - 87.5).abs() < 1e-12);
    p.orbit(2, 0., 26.).unwrap();
    assert!(!p.wanted().unwrap().detail() && p.wanted().unwrap().sky());
    p.orbit(2, 0., 0.).unwrap();
    p.drag(2, 10., 20., false, 640.).unwrap();
    let next = p.wanted().unwrap();
    let metres = 2. * initial.height * (38f64.to_radians() / 2.).tan() / 640.;
    assert!((next.x - initial.x - 20. * metres).abs() < 1e-12);
    assert!((next.y - initial.y - 10. * metres).abs() < 1e-12);
    p.wheel(2, f64::MAX).unwrap();
    assert_eq!(p.wanted().unwrap().height, 1500.);
    p.wheel(2, -f64::MAX).unwrap();
    assert_eq!(p.wanted().unwrap().height, 5.);
    p.drag(2, 4., -5., true, 640.).unwrap();
    assert_eq!(p.wanted().unwrap().heading, 1.);
    assert_eq!(p.wanted().unwrap().tilt, 1.);
}
#[test]
fn missing_terrain_keeps_real_picture_and_demand_without_flat_ground_or_foreign_epoch_effect() {
    let mut p = State::default();
    p.enter(3, camera(), 43200., false).unwrap();
    let first = p.frame(3, |_, _| Some(37.5)).unwrap().unwrap();
    let picture = p.picture();
    p.drag(3, 10., 0., false, 640.).unwrap();
    let demand = p.demand().unwrap();
    assert_ne!(demand, [12., 9.]);
    assert!(
        p.frame(3, |x, y| {
            assert_eq!([x, y], demand);
            None
        })
        .unwrap()
        .is_none()
    );
    assert!(p.waiting());
    assert_eq!(p.picture(), picture);
    assert_eq!(first.target[1], 37.5);
    let wanted = p.wanted();
    assert_eq!(p.close(4), Err(Error::Stale));
    assert_eq!(p.wanted(), wanted);
    for bad in [f64::NAN, f64::INFINITY] {
        assert_eq!(p.wheel(3, bad), Err(Error::Invalid));
        assert_eq!(p.orbit(3, bad, 0.), Err(Error::Invalid));
    }
    assert_eq!(p.time(3, 3.), Err(Error::Invalid));
    assert_eq!(p.wanted(), wanted);
    assert!(matches!(
        p.frame(3, |_, _| Some(f64::NAN)),
        Err(Error::Invalid)
    ));
    assert_eq!(p.picture(), picture);
    p.reset_on_commit();
    assert!(!p.active());
    assert_eq!(p.demand(), None);
}

#[test]
fn retained_native_bar_is_bounded_and_reports_actual_export_refusal() {
    let mut p = State::default();
    p.enter(1, camera(), 43200., false).unwrap();
    p.select(1, -1).unwrap();
    assert_eq!(p.selected(), 4);
    p.select(1, 1).unwrap();
    assert_eq!(p.selected(), 0);
    assert!(
        p.rows(855, false, false, None)
            .iter()
            .all(|r| r.chars().count() <= 64)
    );
    assert!(p.rows(855, false, false, None)[1].contains("14:15"));
    assert_eq!(
        p.rows(855, false, false, Some("Photo destination already exists"))[7],
        "Photo destination already exists"
    );
    assert!(
        p.rows(855, true, false, None)
            .iter()
            .all(|r| r.chars().count() <= 64)
    );
    assert!(p.rows(855, true, false, None)[1].contains("Denní doba"));
    assert!(p.rows(855, true, false, None)[4].contains("Uložit obrázek"));
    let long = "č".repeat(100);
    assert_eq!(p.rows(855, false, false, Some(&long))[7].chars().count(), 64);
}
