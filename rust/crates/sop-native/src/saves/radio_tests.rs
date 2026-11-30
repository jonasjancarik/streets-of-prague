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
}
