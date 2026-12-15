//! Focused CPU lifetime checks; no UI/window/device/runtime transport.
#![allow(dead_code, unused_imports)]
#[path = "../src/native_save_transfer.rs"]
mod native_save_transfer;
#[path = "../src/native_save_transfer_host.rs"]
mod native_save_transfer_host;
#[path = "../src/saves.rs"]
mod saves;
use native_save_transfer_host::*;

fn runtime() -> tokio::runtime::Runtime {
    tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap()
}
fn root() -> std::path::PathBuf {
    std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .ancestors()
        .nth(3)
        .unwrap()
        .join(".codex-attachments")
        .join(format!(
            "transfer-host-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ))
}
fn fixture() -> (std::sync::Arc<sop_world::MapIndex>, String) {
    let mut index =
        sop_world::MapIndex::decode(include_bytes!("../../../tests/fixtures/ujezd/index.json"))
            .unwrap();
    index.bbox_wgs84 = Some([14.3985, 50.0765, 14.4155, 50.0865]);
    (std::sync::Arc::new(index),r#"{"v":2,"area":"ujezd","at":1700000000000,"lat":50.08,"lon":14.407,"heading":90,"street":"Újezd","car":null,"money":250,"ticket":null,"health":100,"heat":0,"clock":36000,"weather":{"kind":"clear","fixed":true},"jobs":{"done":{},"failed":0,"earned":0},"rep":{},"opaque":"\ud800"}"#.into())
}
#[test]
fn explicit_export_is_bound_to_context_and_one_write_with_no_profile_changes() {
    use sop_app::persistence::{FileStorage, Storage};
    let runtime = runtime();
    let profile = root();
    let mut store = FileStorage::open(&profile).unwrap();
    let (_, raw) = fixture();
    store.set_item("save:hand:1", &raw).unwrap();
    let target = profile.parent().unwrap().join(format!(
        "host-export-{} & 1.json",
        profile.file_name().unwrap().to_string_lossy()
    ));
    let mut state = State::default();
    for exists in [false, true] {
        let (tx, rx) = std::sync::mpsc::channel();
        state
            .begin_export(
                "hand:1".into(),
                Some(target.clone()),
                7,
                profile.clone(),
                runtime.handle(),
                move |c| tx.send(c).unwrap(),
            )
            .unwrap();
        let c = rx.recv_timeout(std::time::Duration::from_secs(5)).unwrap();
        let Effect::ChooseDestination(choice) = state.ack(c, 7, &profile) else {
            panic!("missing prepared actual export")
        };
        assert_eq!(choice.explicit_destination(), Some(target.as_path()));
        assert!(!target.exists() || exists);
        let (tx, rx) = std::sync::mpsc::channel();
        state
            .resolve_destination(
                choice,
                Some(target.clone()),
                7,
                &profile,
                runtime.handle(),
                move |c| tx.send(c).unwrap(),
            )
            .unwrap();
        assert!(!state.cancel_read());
        let c = rx.recv_timeout(std::time::Duration::from_secs(5)).unwrap();
        if exists {
            assert!(matches!(
                c.payload,
                Payload::Exported(Err(saves::transfer::Error::AlreadyExists))
            ));
        } else {
            assert!(matches!(c.payload, Payload::Exported(Ok(()))));
        }
        let effect = state.ack(c, 7, &profile);
        assert_eq!(matches!(effect, Effect::WriteFailed), exists);
        assert!(!state.busy());
        assert!(state.is_open());
        assert_eq!(
            std::fs::read_to_string(&target).unwrap(),
            sop_app::persistence::encode(&sop_app::persistence::decode(&raw).unwrap()).unwrap()
        );
        assert_eq!(
            store.get_item("save:hand:1").unwrap().as_deref(),
            Some(raw.as_str())
        );
        assert_eq!(store.length().unwrap(), 1);
        state.cancel_read();
    }
}
#[test]
fn cancelled_read_retains_job_until_ack_and_foreign_receipt_cannot_clear_it() {
    use sop_app::persistence::preferences::Lang;
    let runtime = runtime();
    let profile = root();
    std::fs::create_dir_all(&profile).unwrap();
    let (index, raw) = fixture();
    let path = profile.parent().unwrap().join(format!(
        "host-source-{}.json",
        profile.file_name().unwrap().to_string_lossy()
    ));
    std::fs::write(&path, raw).unwrap();
    let (tx, rx) = std::sync::mpsc::channel();
    let mut state = State::default();
    state
        .begin_import(
            path.clone(),
            index.clone(),
            "#a03f3f".into(),
            Lang::Cs,
            false,
            false,
            1,
            profile.clone(),
            runtime.handle(),
            move |c| tx.send(c).unwrap(),
        )
        .unwrap();
    assert!(state.cancel_read());
    assert!(state.busy());
    assert!(!state.is_open());
    assert_eq!(
        state.begin_import(
            path,
            index,
            "#a03f3f".into(),
            Lang::Cs,
            false,
            false,
            1,
            profile.clone(),
            runtime.handle(),
            |_| {}
        ),
        Err(StartError::Busy)
    );
    let c = rx.recv_timeout(std::time::Duration::from_secs(5)).unwrap();
    let fake = Completion {
        serial: c.serial + 1,
        epoch: c.epoch,
        profile: c.profile.clone(),
        payload: Payload::Cancelled(Kind::ImportRead),
    };
    assert!(matches!(state.ack(fake, 1, &profile), Effect::None));
    assert!(state.busy());
    let foreign = Completion {
        serial: c.serial,
        epoch: c.epoch,
        profile: profile.join("foreign"),
        payload: Payload::Cancelled(Kind::ImportRead),
    };
    state.ack(foreign, 1, &profile);
    assert!(
        state.busy(),
        "foreign profile receipt drained the actual pending read"
    );
    assert!(matches!(state.ack(c, 1, &profile), Effect::None));
    assert!(!state.busy());
    assert!(!state.is_open());
    assert_eq!(std::fs::read_dir(profile).unwrap().count(), 0);
}
#[test]
fn one_confirm_publishes_manual_only_and_export_cancel_or_late_scene_cannot_replay() {
    use sop_app::persistence::{FileStorage, Storage, preferences::Lang};
    let runtime = runtime();
    let profile = root();
    let mut store = FileStorage::open(&profile).unwrap();
    store.set_item("save:auto", "old auto").unwrap();
    store.set_item("lang", "cs").unwrap();
    let (index, raw) = fixture();
    let path = profile.parent().unwrap().join(format!(
        "host-source-{}.json",
        profile.file_name().unwrap().to_string_lossy()
    ));
    std::fs::write(&path, &raw).unwrap();
    let mut state = State::default();
    let (tx, rx) = std::sync::mpsc::channel();
    state
        .begin_import(
            path,
            index,
            "#a03f3f".into(),
            Lang::Cs,
            false,
            false,
            4,
            profile.clone(),
            runtime.handle(),
            move |c| tx.send(c).unwrap(),
        )
        .unwrap();
    let c = rx.recv_timeout(std::time::Duration::from_secs(5)).unwrap();
    let old_serial = c.serial;
    state.ack(c, 4, &profile);
    assert!(!state.busy());
    assert!(state.is_open());
    assert!(matches!(
        state.input(
            native_save_transfer::Key::Confirm,
            123,
            5,
            &profile,
            runtime.handle(),
            |_| {}
        ),
        Err(StartError::Stale)
    ));
    let (tx, rx) = std::sync::mpsc::channel();
    state
        .input(
            native_save_transfer::Key::Confirm,
            123,
            4,
            &profile,
            runtime.handle(),
            move |c| tx.send(c).unwrap(),
        )
        .unwrap();
    assert!(state.busy());
    assert!(!state.cancel_read());
    state
        .input(
            native_save_transfer::Key::Confirm,
            124,
            4,
            &profile,
            runtime.handle(),
            |_| panic!("second callback"),
        )
        .unwrap();
    let stale = Completion {
        serial: old_serial,
        epoch: 4,
        profile: profile.clone(),
        payload: Payload::Cancelled(Kind::ImportRead),
    };
    state.ack(stale, 4, &profile);
    assert!(state.busy());
    let c = rx.recv_timeout(std::time::Duration::from_secs(5)).unwrap();
    assert!(matches!(state.ack(c,4,&profile),Effect::Imported(ref s) if s=="hand:123"));
    assert_eq!(
        store.get_item("save:auto").unwrap().as_deref(),
        Some("old auto")
    );
    assert_eq!(store.get_item("lang").unwrap().as_deref(), Some("cs"));
    let expected =
        sop_app::persistence::encode(&sop_app::persistence::decode(&raw).unwrap()).unwrap();
    assert_eq!(
        store.get_item("save:hand:123").unwrap().as_deref(),
        Some(expected.as_str())
    );
    assert!(store.get_item("save:hand:124").unwrap().is_none());
    state.cancel_read();
    let (tx, rx) = std::sync::mpsc::channel();
    state
        .begin_export(
            "hand:123".into(),
            None,
            4,
            profile.clone(),
            runtime.handle(),
            move |c| tx.send(c).unwrap(),
        )
        .unwrap();
    let c = rx.recv_timeout(std::time::Duration::from_secs(5)).unwrap();
    let Effect::ChooseDestination(choice) = state.ack(c, 4, &profile) else {
        panic!("actual export absent")
    };
    assert!(state.busy());
    assert!(choice.explicit_destination().is_none());
    state
        .resolve_destination(choice, None, 4, &profile, runtime.handle(), |_| {
            panic!("OS Cancel spawned worker")
        })
        .unwrap();
    assert!(!state.busy());
    assert!(!state.is_open());
    let (tx, rx) = std::sync::mpsc::channel();
    state
        .begin_export(
            "hand:123".into(),
            None,
            4,
            profile.clone(),
            runtime.handle(),
            move |c| tx.send(c).unwrap(),
        )
        .unwrap();
    let c = rx.recv_timeout(std::time::Duration::from_secs(5)).unwrap();
    let Effect::ChooseDestination(choice) = state.ack(c, 4, &profile) else {
        panic!("actual export absent")
    };
    state
        .fail_destination(choice, 4, &profile, saves::transfer::Error::Write)
        .unwrap();
    assert!(!state.busy());
    assert!(
        state.is_open(),
        "dialog failure was silently treated as OS Cancel"
    );
    assert_eq!(state.status()["state"]["error"], "Write");
    assert_eq!(store.length().unwrap(), 3);
    state.cancel_read();
    let (tx, rx) = std::sync::mpsc::channel();
    state
        .begin_export(
            "hand:123".into(),
            None,
            4,
            profile.clone(),
            runtime.handle(),
            move |c| tx.send(c).unwrap(),
        )
        .unwrap();
    let c = rx.recv_timeout(std::time::Duration::from_secs(5)).unwrap();
    assert!(matches!(state.ack(c, 5, &profile), Effect::None));
    assert!(!state.busy());
    assert!(!state.is_open());
}
