use super::super::{
    Session,
    tests::{capture as data, game, index, progress, root},
};
use super::*;
use sop_app::persistence::{self, FileStorage, Storage};
use std::sync::Arc;
#[test]
fn optional_source_number_distinguishes_undefined_valid_and_reselect_without_raw_mutation() {
    let base = data(&game());
    assert_eq!(read(&base).unwrap(), Remembered::Missing);
    for (number, expected) in [
        (-1., Remembered::Station(-1)),
        (0., Remembered::Station(0)),
        (9., Remembered::Station(9)),
        (1.5, Remembered::RejectedNumber),
        (999., Remembered::RejectedNumber),
        (-2., Remembered::RejectedNumber),
    ] {
        let data = base
            .patched([SavePatch::set(&["car", "radio"], serde_json::json!(number))])
            .unwrap();
        let raw = persistence::encode(&data).unwrap();
        assert_eq!(read(&data).unwrap(), expected);
        assert_eq!(persistence::encode(&data).unwrap(), raw);
        if expected == Remembered::RejectedNumber {
            assert!(
                !sop_app::persistence::radio_preferences::Policy::default()
                    .allows(expected.source_value().unwrap())
            );
        }
    }
    assert_eq!(Remembered::Missing.source_value(), None);
    assert!(
        capture(base, Some(i32::MIN)).is_err(),
        "private marker leaked into saves"
    );
}
#[test]
fn actual_source_station_write_round_trips_native_file_resume_and_opaque_siblings_without_preferences_write()
 {
    let root = root();
    let mut store = FileStorage::open(&root).unwrap();
    store.set_item("radio", "off").unwrap();
    let base = data(&game())
        .patched([
            SavePatch::set(&["car", "radio"], serde_json::json!(999)),
            SavePatch::from_raw(&["car", "opaque"], r#"{"key":"\ud800","progress":[1,2,3]}"#),
        ])
        .unwrap();
    let mut session = Session::new(Some(root.clone()));
    session
        .install_restored(Arc::new(base.clone()), Some(7))
        .unwrap();
    let plain = Session::snapshot(123., &game(), &progress(), "#a03f3f", 7).unwrap();
    let unchanged = session
        .begin(index(), plain, Some("hand:1".into()))
        .unwrap()
        .run();
    assert_eq!(
        read(unchanged.result.as_ref().unwrap()).unwrap(),
        Remembered::RejectedNumber
    );
    session.finish(unchanged);
    let snapshot = Session::snapshot(124., &game(), &progress(), "#a03f3f", 7)
        .unwrap()
        .with_radio_station(7, 3)
        .unwrap();
    let written = session
        .begin(index(), snapshot, Some("hand:2".into()))
        .unwrap()
        .run();
    let saved = written.result.as_ref().unwrap();
    assert_eq!(read(saved).unwrap(), Remembered::Station(3));
    assert_eq!(
        saved.field_raw(&["car", "opaque"]).unwrap().unwrap().get(),
        base.field_raw(&["car", "opaque"]).unwrap().unwrap().get()
    );
    assert_eq!(store.get_item("radio").unwrap().as_deref(), Some("off"));
    let restored = super::super::restore::Resume::read(&root, "hand:2", &index()).unwrap();
    restored.qualify("#a03f3f").unwrap();
    assert_eq!(restored.remembered_station, Remembered::Station(3));
    let before = store.get_item("save:hand:2").unwrap().unwrap();
    assert!(
        Session::snapshot(125., &game(), &progress(), "#a03f3f", 7)
            .unwrap()
            .with_radio_station(8, 4)
            .is_err()
    );
    assert_eq!(store.get_item("save:hand:2").unwrap().unwrap(), before);

    // Same restored Sedan, no live Radio/DSP owner: an on-foot manual save
    // replaces Session.base with car:null, but not the actual car's radio field.
    struct Floor;
    impl sop_core::play::Ground for Floor {
        fn ready(&self, _: f64, _: f64) -> bool {
            true
        }
        fn height(&self, _: f64, _: f64) -> f64 {
            0.
        }
        fn solid(&self, _: f64, _: f64) -> bool {
            false
        }
    }
    let sedan = data(&game())
        .patched([
            SavePatch::set(&["car", "type"], serde_json::json!("sedan")),
            SavePatch::set(
                &["car", "variant"],
                serde_json::json!("Schade|Avanta|1.4 T"),
            ),
        ])
        .unwrap();
    for (number, expected) in [
        ("3.000e0", Remembered::Station(3)),
        ("1.5000", Remembered::RejectedNumber),
        ("1e20", Remembered::RejectedNumber),
    ] {
        let source = Arc::new(
            sedan
                .patched([SavePatch::from_raw(&["car", "radio"], number)])
                .unwrap(),
        );
        // SaveData already applies the shared source JSON.stringify number
        // normalization on admission. Preserve that authoritative raw value,
        // rather than coercing it through the rejected-station marker.
        let expected_raw = source.field_raw(&["car", "radio"]).unwrap().unwrap();
        store
            .set_item("save:hand:10", &persistence::encode(&source).unwrap())
            .unwrap();
        let resume = super::super::load::read(&root, "hand:10", &index(), "#a03f3f").unwrap();
        assert_eq!(resume.remembered_station, expected);
        let target = resume.target;
        let restored = super::super::load::prepare_owned_four_wheel(
            resume,
            sop_core::play::Game::default(),
            progress(),
            target,
            &Floor,
        )
        .unwrap();
        let mut active = restored.prepared.game;
        active.car = restored.vehicle.car;
        active.car_support = restored.vehicle.support;
        let mut session = Session::new(Some(root.clone()));
        session.install_restored(source.clone(), Some(71)).unwrap();
        let snapshot = |g: &sop_core::play::Game, at| {
            Session::snapshot_owned_four_wheel(
                at,
                g,
                &progress(),
                super::super::four_wheel::Descriptor {
                    key: 71,
                    class: sop_core::vehicle::FourWheelClass::Sedan,
                    paint: &restored.vehicle.paint,
                },
            )
            .unwrap()
        };
        active.driving = false;
        let foot = session
            .begin(index(), snapshot(&active, 126.), Some("hand:11".into()))
            .unwrap()
            .run();
        let foot_data = foot.result.as_ref().unwrap().clone();
        assert_eq!(
            foot_data.field_value(&["car"]).unwrap().unwrap(),
            serde_json::Value::Null
        );
        session.finish(foot);
        assert_eq!(
            session
                .base
                .as_ref()
                .unwrap()
                .field_value(&["car"])
                .unwrap()
                .unwrap(),
            serde_json::Value::Null
        );
        assert!(
            snapshot(&active, 127.)
                .with_preserved_radio(71, &source)
                .is_err(),
            "on-foot snapshot accepted an occupied radio field"
        );
        active.driving = true;
        assert!(
            snapshot(&active, 127.)
                .with_preserved_radio(72, &source)
                .is_err(),
            "foreign lifetime accepted"
        );
        let kept = snapshot(&active, 128.)
            .with_preserved_radio(71, &source)
            .unwrap()
            .with_preserved_radio(71, &foot_data)
            .unwrap();
        let written = session
            .begin(index(), kept, Some("hand:12".into()))
            .unwrap()
            .run();
        let saved = written.result.as_ref().unwrap();
        assert_eq!(
            saved.field_raw(&["car", "radio"]).unwrap().unwrap().get(),
            expected_raw.get()
        );
        assert_eq!(read(saved).unwrap(), expected);
        session.finish(written);
        let raw = store.get_item("save:hand:12").unwrap().unwrap();
        assert_eq!(
            persistence::decode(&raw)
                .unwrap()
                .field_raw(&["car", "radio"])
                .unwrap()
                .unwrap()
                .get(),
            expected_raw.get()
        );
        let override_actual = snapshot(&active, 129.)
            .with_radio_station(71, 4)
            .unwrap()
            .with_preserved_radio(71, &source)
            .unwrap();
        let actual = session
            .begin(index(), override_actual, Some("hand:13".into()))
            .unwrap()
            .run();
        assert_eq!(
            read(actual.result.as_ref().unwrap()).unwrap(),
            Remembered::Station(4)
        );
        session.finish(actual);
        assert_eq!(
            store.get_item("save:hand:10").unwrap().unwrap(),
            persistence::encode(&source).unwrap()
        );
        assert_eq!(store.get_item("radio").unwrap().as_deref(), Some("off"));
    }
}
