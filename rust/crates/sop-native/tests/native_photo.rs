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
fn compass_pan_matches_source_level_pointermove() {
    // Actual testkit.ts pointermove level=true, dx=10, dy=20 CSS pixels,
    // height=100 m, clientHeight=640, fov=38. Include the compass seam.
    for (heading, tilt, x, y) in [
        (0., 0., 10.923976208469796, 11.152047583060408),
        (0., 35., 10.686417498397173, 12.207176276396872),
        (0., 60., 9.847952416939593, 17.608190332241627),
        (0., 75., 7.842563320237969, 41.12620368114898),
        (45., 0., 12.760863719709068, 11.2825911591272),
        (45., 35., 13.338972998969503, 12.196659188032198),
        (45., 60., 16.5651823182544, 16.608637197090665),
        (45., 75., 31.77690480810725, 34.65640814533408),
        (90., 0., 14.152047583060408, 10.076023791530204),
        (90., 35., 15.207176276396872, 10.313582501602827),
        (90., 60., 20.608190332241627, 11.152047583060407),
        (90., 75., 44.12620368114898, 13.157436679762032),
        (137., 0., 14.25464690538957, 8.159938495280013),
        (137., 35., 15.147982385863415, 7.550280870411882),
        (137., 60., 19.444679655626462, 4.172061058696391),
        (137., 75., 36.950574930568685, -11.66025298351834),
        (180., 0., 13.076023791530204, 6.8479524169395924),
        (180., 35., 13.313582501602827, 5.792823723603127),
        (180., 60., 14.152047583060408, 0.39180966775837334),
        (180., 75., 16.157436679762036, -23.12620368114898),
        (270., 0., 9.847952416939592, 7.923976208469796),
        (270., 35., 8.792823723603128, 7.686417498397172),
        (270., 60., 3.3918096677583733, 6.847952416939592),
        (270., 75., -20.12620368114898, 4.842563320237963),
        (359., 0., 10.88658168301314, 11.132940611243859),
        (359., 35., 10.630644619482954, 12.183762632208795),
        (359., 60., 9.698046547842393, 17.569320854067378),
        (359., 75., 7.2825169540509265, 41.0487534300491),
    ] {
        let mut state = State::default();
        state.enter(1, camera(), 43200., false).unwrap();
        state.orbit(1, heading, tilt).unwrap();
        let height = state.wanted().unwrap().height;
        state.wheel(1, (100. / height).ln() / 0.0012).unwrap();
        state.drag(1, 10., 20., false, 640.).unwrap();
        let p = state.wanted().unwrap();
        assert!((p.x - x).abs() < 1e-11 && (p.y - y).abs() < 1e-11, "{p:?}");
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
#[allow(dead_code)]
#[path = "../src/native_shared_bikes_data.rs"]
mod native_shared_bikes_data;

#[test]
fn photo_minute_restore_does_not_bill_a_week_on_either_prague_tariff() {
    use sop_core::{bike_share::{Rentals, Share}, network::{GraphBudget, GraphLimits}};
    use std::{fs, path::Path, sync::Arc};
    let data = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../public/data/praha_now");
    let index = Arc::new(sop_world::MapIndex::decode(&fs::read(data.join("index.json")).unwrap()).unwrap());
    let budget = GraphBudget::new(GraphLimits::default());
    let catalogue = native_shared_bikes_data::Catalogue::prepare(
        &index, &fs::read(data.join("bikes.json")).unwrap(), &budget, &mut || false,
    ).unwrap();
    let mut clock = Clock {t: 2. * DAY + 45296.75, linked_time: true};
    let systems = catalogue.systems();
    let mut book = Rentals::new(systems.len()).unwrap();
    for (system, operator) in systems.iter().enumerate() {
        let mut share = Share {system, station: Some("origin".into())};
        let prep = book.prepare_rent(system, &share, clock.t, operator.plan(), |_|true).unwrap();
        book.rent(prep, system, &mut share, clock.t).unwrap();
    }
    let plans = |i: usize| Ok(systems[i].plan());
    let mut costs = Vec::new();
    book.charge(clock.t, plans, |n| {costs.push(n); n}).unwrap();
    assert_eq!(costs, [39., 1.]);
    let mut photo = State::default();
    photo.enter(7, camera(), clock.t, false).unwrap();
    clock.set_time(photo.time(7, 845.).unwrap());
    book.photo_rewind(photo.rewind_seconds(7).unwrap()).unwrap();
    clock.set_time(photo.close(7).unwrap().seconds_of_day);
    clock.advance(0.5);
    book.charge(clock.t, plans, |_| panic!("unexpected charge after Photo")).unwrap();
    for (id, rental) in book.active() {
        assert_eq!((rental.seconds, rental.paid), (0.5, costs[id]));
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
    assert_eq!(p.rewind_seconds(8), Err(Error::Stale));
    assert_eq!(p.rewind_seconds(7), Ok(56.75));
    let back = p.close(7).unwrap();
    assert_eq!(p.rewind_seconds(7), Err(Error::Inactive));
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
    assert!((next.x - initial.x + 10. * metres).abs() < 1e-12);
    assert!((next.y - initial.y - 20. * metres).abs() < 1e-12);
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
