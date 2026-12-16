use super::super::{
    Session, WriteJob, persistence, restore,
    tests::{capture, game, index, progress, root},
};
use super::*;
use sop_app::persistence::{FileStorage, SavePatch, Storage};
use std::{path::PathBuf, sync::Arc};
fn raw() -> SaveData {
    capture(&game()).patched([
        SavePatch::from_raw(&["jobs"],r#"{"done":{"taxi":1e1,"courier":17,"\ud800":{"future":"\udfff"}},"failed":2.5,"earned":20.25,"extra":{"nested":"\ud800"}}"#),
        SavePatch::from_raw(&["rep"],r#"{"taxis":1,"t\u0061xis":3.5,"couriers":-100.8,"pubs":"not a Number","\ud800":{"future":"\udfff"}}"#),
    ]).unwrap()
}
#[test]
fn first_offer_uses_source_key_presence_including_opaque_history() {
    assert!(Seed::fresh().first_job());
    for (jobs, first) in [
        (r#"{"done":{   },"failed":0,"earned":0}"#, true),
        (r#"{"done":{"taxi":0},"failed":0,"earned":0}"#, false),
        (r#"{"done":{ "\ud800":0},"failed":0,"earned":0}"#, false),
        (r#"{"done":{},"failed":1,"earned":0}"#, false),
    ] {
        let data = capture(&game()).patched([SavePatch::from_raw(&["jobs"], jobs)]).unwrap();
        assert_eq!(Seed::read(&data).unwrap().first_job(), first);
    }
}
#[test]
fn tram_award_patches_only_its_source_counter_and_earnings(){
    let data=raw();let seed=Seed::read(&data).unwrap();assert_eq!(seed.tram_done(),Ok(0.));
    let before=data.field_raw(&["jobs","extra"]).unwrap().unwrap().get().to_owned();
    let capture=Capture::observed(Progress{earned:seed.progress().earned+450.,..seed.progress()},seed.standing(),Changed{tram_done:true,earned:true,..Default::default()}).unwrap().with_tram(Some(1.));
    let saved=capture.patch(data.clone()).unwrap();assert_eq!(Seed::read(&saved).unwrap().tram_done(),Ok(1.));assert_eq!(Seed::read(&saved).unwrap().progress().earned,470.25);
    assert_eq!(saved.field_raw(&["jobs","extra"]).unwrap().unwrap().get(),before);
    for path in [&["rep"][..],&["jobs","done","taxi"],&["jobs","done","courier"]]{assert_eq!(saved.field_raw(path).unwrap().unwrap().get(),data.field_raw(path).unwrap().unwrap().get());}
    let opaque=data.patched([SavePatch::from_raw(&["jobs","done","tram"],r#"{"future":"\udfff"}"#)]).unwrap();
    assert_eq!(Seed::read(&opaque).unwrap().tram_done(),Err(Unavailable::TramCounter));
}
#[test]
fn optional_fetch_counter_does_not_poison_other_families_or_rewrite_raw_source() {
    let data = raw()
        .patched([SavePatch::from_raw(
            &["jobs", "done", "fetch"],
            r#"{"future":"\udfff"}"#,
        )])
        .unwrap();
    let before = persistence::encode(&data).unwrap();
    let seed = Seed::read(&data).unwrap();
    assert_eq!(seed.fetch_done(), Err(Unavailable::FetchCounter));
    assert_eq!(seed.progress().done, 10.);
    assert_eq!(seed.courier_done(), Ok(17.));
    assert_eq!(seed.tour_done(), Ok(0.));
    assert_eq!(persistence::encode(&data).unwrap(), before);
    let capture = Capture::observed(
        seed.progress(),
        seed.standing(),
        Changed {
            done: true,
            ..Changed::default()
        },
    )
    .unwrap();
    let saved = capture.patch(data.clone()).unwrap();
    assert_eq!(
        saved
            .field_raw(&["jobs", "done", "fetch"])
            .unwrap()
            .unwrap()
            .get(),
        data.field_raw(&["jobs", "done", "fetch"])
            .unwrap()
            .unwrap()
            .get()
    );
    assert_eq!(
        saved.field_raw(&["rep", "pubs"]).unwrap().unwrap().get(),
        data.field_raw(&["rep", "pubs"]).unwrap().unwrap().get()
    );
}
#[test]
fn source_seed_reads_only_owned_fields_and_strips_no_opaque_state() {
    let data = raw();
    let encoded = persistence::encode(&data).unwrap();
    let seed = Seed::read(&data).unwrap();
    assert_eq!(seed.progress().done, 10.);
    assert_eq!(seed.progress().failed, 2.5);
    assert_eq!(seed.progress().earned, 20.25);
    let standing = seed.standing();
    assert_eq!(standing.saved(Faction::Taxis), Some(4.));
    assert_eq!(standing.saved(Faction::Couriers), Some(-100.));
    assert_eq!(standing.saved(Faction::Pubs), None);
    assert_eq!(standing.of(Faction::Pubs), 0.);
    assert_eq!(persistence::encode(&data).unwrap(), encoded);
    assert!(
        data.try_value().is_err(),
        "opaque lone UTF16 remains lossless"
    );
    assert!(
        restore::Resume::from_data(Arc::new(data), &index())
            .unwrap()
            .mission_seed()
            .is_ok()
    );
    let fresh = Seed::fresh();
    assert_eq!(fresh.progress().done, 0.);
    assert_eq!(fresh.standing().saved(Faction::Taxis), None);
}
#[test]
fn optional_tour_counter_keeps_legacy_jobs_and_raw_unsupported_source_fields() {
    let data = raw()
        .patched([SavePatch::from_raw(
            &["jobs", "done", "tour"],
            r#"{"future":"\udfff"}"#,
        )])
        .unwrap();
    let before = persistence::encode(&data).unwrap();
    let seed = Seed::read(&data).unwrap();
    assert_eq!(seed.progress().done, 10.);
    assert_eq!(seed.courier_done(), Ok(17.));
    assert_eq!(seed.tour_done(), Err(Unavailable::TourCounter));
    assert_eq!(persistence::encode(&data).unwrap(), before);
    let capture = Capture::observed(
        seed.progress(),
        seed.standing(),
        Changed {
            done: true,
            ..Changed::default()
        },
    )
    .unwrap();
    let saved = capture.patch(data.clone()).unwrap();
    assert_eq!(
        saved
            .field_raw(&["jobs", "done", "tour"])
            .unwrap()
            .unwrap()
            .get(),
        data.field_raw(&["jobs", "done", "tour"])
            .unwrap()
            .unwrap()
            .get()
    );
    assert_eq!(Seed::fresh().tour_done(), Ok(0.));
}
#[test]
fn signed_totals_and_nullish_or_boolean_completions_keep_the_raw_baseline() {
    for (raw_count, expected) in [("null", 0.), ("false", 0.), ("true", 1.), ("-1.25", -1.25)] {
        let data = raw().patched([
            SavePatch::from_raw(&["jobs","done","taxi"], raw_count),
            SavePatch::from_raw(&["jobs","done","courier"], raw_count),
            SavePatch::from_raw(&["jobs","failed"], "-0.1"),
            SavePatch::from_raw(&["jobs","earned"], "-1e20"),
        ]).unwrap();
        let seed = Seed::read(&data).unwrap();
        assert_eq!(seed.progress().done, expected);
        assert_eq!(seed.courier_done(), Ok(expected));
        assert_eq!(seed.progress().failed, -0.1);
        assert_eq!(seed.progress().earned, -1e20);
        assert!(!seed.first_job());
        assert_eq!(data.field_raw(&["jobs","done","taxi"]).unwrap().unwrap().get(), raw_count);
    }
}
#[test]
fn source_readable_unsupported_counters_disable_only_native_missions() {
    for (path, value, expected) in [
        (
            &["jobs", "done", "taxi"][..],
            r#""\ud800""#,
            Unavailable::TaxiCounter,
        ),
        (
            &["jobs", "done", "taxi"][..],
            "{}",
            Unavailable::TaxiCounter,
        ),
    ] {
        let data = raw().patched([SavePatch::from_raw(path, value)]).unwrap();
        let before = persistence::encode(&data).unwrap();
        assert_eq!(Seed::read(&data).unwrap_err(), expected);
        assert!(restore::Resume::from_data(Arc::new(data.clone()), &index()).is_ok());
        let mut session = Session::new(Some(root()));
        session.install_restored(Arc::new(data), Some(7)).unwrap();
        let baseline = Arc::clone(session.source_data().unwrap());
        let saved = session
            .begin(
                index(),
                Session::snapshot(2., &game(), &progress(), "#a03f3f", 7).unwrap(),
                Some("hand:1".into()),
            )
            .unwrap()
            .run();
        assert!(saved.result.is_ok());
        let saved = saved.result.unwrap();
        assert_eq!(
            saved.field_raw(&["jobs"]).unwrap().unwrap().get(),
            baseline.field_raw(&["jobs"]).unwrap().unwrap().get()
        );
        assert_eq!(persistence::encode(&baseline).unwrap(), before);
    }
}
#[test]
fn source_standing_rounding_clamp_and_independent_rival_match_actual_class() {
    let fixture: serde_json::Value =
        serde_json::from_str(include_str!("source-standing.json")).unwrap();
    for row in fixture["cases"].as_array().unwrap() {
        let data = raw()
            .patched([SavePatch::set(&["rep"], row["input"].clone())])
            .unwrap();
        let seed = Seed::read(&data).unwrap();
        let mut s = seed.standing();
        for (key, faction) in [
            ("taxis", Faction::Taxis),
            ("couriers", Faction::Couriers),
            ("pubs", Faction::Pubs),
        ] {
            assert_eq!(
                s.saved(faction),
                row["before"].get(key).and_then(serde_json::Value::as_f64)
            );
        }
        s.taxi_done(4.);
        for (key, faction) in [
            ("taxis", Faction::Taxis),
            ("couriers", Faction::Couriers),
            ("pubs", Faction::Pubs),
        ] {
            assert_eq!(
                s.saved(faction),
                row["after"].get(key).and_then(serde_json::Value::as_f64)
            );
        }
    }
}
#[test]
fn dirty_owned_paths_preserve_unknowns_and_in_flight_retry_keeps_last_good_slot() {
    let data = Arc::new(raw());
    let seed = Seed::read(&data).unwrap();
    let mut standing = seed.standing();
    standing.taxi_done(4.);
    let receipt = Capture::observed(
        Progress {
            done: 11.,
            failed: 2.5,
            earned: 140.25,
        },
        standing,
        Changed {
            tour_done: false,
            fetch_done: false,
            wreck_done: false,
            getaway_done: false,
            ambulance_done: false,
            fire_done:false,
            tram_done:false,
            pubs: false,
            done: true,
            courier_done: false,
            failed: false,
            earned: true,
            standing: true,
        },
    )
    .unwrap();
    let snapshot = Session::snapshot(3., &game(), &progress(), "#a03f3f", 7)
        .unwrap()
        .with_mission_progress(receipt)
        .unwrap();
    let job = WriteJob {
        create_new: false,
        root: PathBuf::new(),
        index: index(),
        base: Some(Arc::clone(&data)),
        base_car_key: Some(7),
        constructor_choice:None,
        snapshot,
        slot: "hand:1".into(),
    };
    let saved = job.capture().unwrap();
    for path in [
        &["jobs", "done", "courier"][..],
        &["jobs", "extra"][..],
        &["jobs", "failed"][..],
        &["rep", "pubs"][..],
    ] {
        assert_eq!(
            saved.field_raw(path).unwrap().unwrap().get(),
            data.field_raw(path).unwrap().unwrap().get()
        );
    }
    let jobs = saved.field_raw(&["jobs", "done"]).unwrap().unwrap();
    assert!(jobs.get().contains(r#""\ud800":{"future":"\udfff"}"#));
    let rep = saved.field_raw(&["rep"]).unwrap().unwrap();
    assert!(rep.get().contains(r#""\ud800":{"future":"\udfff"}"#));
    for (path, n) in [
        (&["jobs", "done", "taxi"][..], 11.),
        (&["rep", "taxis"][..], 8.),
        (&["rep", "couriers"][..], -100.),
    ] {
        assert_eq!(saved.field_value(path).unwrap().unwrap().as_f64(), Some(n));
    }
    // Create a genuine last-good file, then an invalid output ROOT for worker.
    let store_root = root();
    let mut store = FileStorage::open(&store_root).unwrap();
    let before = persistence::encode(&data).unwrap();
    store
        .set_item(&persistence::key("hand:1"), &before)
        .unwrap();
    let bad_root = store_root.join("not-a-directory");
    std::fs::write(&bad_root, b"owned failure fixture").unwrap();
    let mut session = Session::new(Some(store_root));
    session
        .install_restored(Arc::clone(&data), Some(7))
        .unwrap();
    let snapshot = Session::snapshot(4., &game(), &progress(), "#a03f3f", 7)
        .unwrap()
        .with_mission_progress(receipt)
        .unwrap();
    let mut job = session
        .begin(index(), snapshot, Some("hand:1".into()))
        .unwrap();
    // Test-only IO failure injection: the actual begun worker receives a root
    // occupied by a regular file. Canonical last-good slot remains untouched.
    job.root = bad_root;
    let failed = job.run();
    assert!(failed.result.is_err());
    // A real failed write receipt cannot install a new source baseline.
    assert!(!session.finish(failed).0);
    assert!(Arc::ptr_eq(session.source_data().unwrap(), &data));
    assert_eq!(
        store
            .get_item(&persistence::key("hand:1"))
            .unwrap()
            .unwrap(),
        before
    );
    // Same typed capture remains reusable: no async ack clears mission dirtiness.
    let snapshot = Session::snapshot(5., &game(), &progress(), "#a03f3f", 7)
        .unwrap()
        .with_mission_progress(receipt)
        .unwrap();
    let saved = session
        .begin(index(), snapshot, Some("hand:1".into()))
        .unwrap()
        .run();
    assert!(saved.result.is_ok());
    assert!(session.finish(saved).0);
    assert_eq!(
        persistence::decode(
            &store
                .get_item(&persistence::key("hand:1"))
                .unwrap()
                .unwrap()
        )
        .unwrap()
        .field_value(&["jobs", "done", "taxi"])
        .unwrap()
        .unwrap()
        .as_f64(),
        Some(11.)
    );
    assert_eq!(
        Seed::read(session.source_data().unwrap())
            .unwrap()
            .progress()
            .done,
        11.
    );
    assert!(Capture::observed(seed.progress(), seed.standing(), Changed::default()).is_none());
}
