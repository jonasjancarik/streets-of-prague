#![cfg(not(target_arch = "wasm32"))]
use sop_app::persistence::{self, FileStorage, Storage};
use std::{
    fs,
    path::{Path, PathBuf},
    sync::atomic::{AtomicU64, Ordering},
};
static NEXT: AtomicU64 = AtomicU64::new(0);
struct Sandbox {
    path: PathBuf,
    owner: PathBuf,
}
impl Sandbox {
    fn new() -> Self {
        let owner = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../../.codex-attachments/save-storage-tests");
        fs::create_dir_all(&owner).unwrap();
        let owner = fs::canonicalize(owner).unwrap();
        let path = owner.join(format!(
            "save-unit-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir(&path).unwrap();
        Self { path, owner }
    }
}
impl Drop for Sandbox {
    fn drop(&mut self) {
        // Verify the resolved target before recursive cleanup on Windows.
        if let Ok(target) = fs::canonicalize(&self.path) {
            assert_eq!(target.parent(), Some(self.owner.as_path()));
            assert!(
                target
                    .file_name()
                    .unwrap()
                    .to_string_lossy()
                    .starts_with("save-unit-")
            );
            let _ = fs::remove_dir_all(target);
        }
    }
}
fn baseline() -> persistence::SaveData {
    let fixture: serde_json::Value =
        serde_json::from_slice(include_bytes!("../../../tests/fixtures/saves.json")).unwrap();
    let c = fixture["cases"]
        .as_array()
        .unwrap()
        .iter()
        .find(|c| c["name"] == "v2-minimal")
        .unwrap();
    persistence::decode(c["raw"].as_str().unwrap()).unwrap()
}
#[test]
fn game_writes_retain_unreadable_bytes_outside_the_slot_catalog() {
    let sandbox = Sandbox::new();
    let valid = persistence::encode(&baseline()).unwrap();
    let mut future: serde_json::Value = serde_json::from_str(&valid).unwrap();
    future["v"] = 99.into();
    let future = future.to_string();
    let limit = valid.len().max(future.len());
    let mut store = FileStorage::open_with_limit(&sandbox.path, limit).unwrap();
    let oversized = vec![b'x'; limit + 1];
    let records = [future.as_bytes(), b"{", b"\xff\xfe", b"", &oversized];
    for (index, raw) in records.iter().enumerate() {
        let key = if index % 2 == 0 {
            "save:auto"
        } else {
            "save:hand:1"
        };
        store.set_item(key, &valid).unwrap();
        let target = store.root().join(if key == "save:auto" {
            "kv-736176653a6175746f.json"
        } else {
            "kv-736176653a68616e643a31.json"
        });
        fs::write(&target, raw).unwrap();
        store.set_item(key, &valid).unwrap();
        assert_eq!(fs::read_to_string(target).unwrap(), valid);
    }
    assert_eq!(store.length().unwrap(), 2);
    let recovered: Vec<_> = fs::read_dir(store.root())
        .unwrap()
        .map(Result::unwrap)
        .filter(|entry| {
            entry
                .file_name()
                .to_string_lossy()
                .starts_with("recovered-save-")
        })
        .map(|entry| fs::read(entry.path()).unwrap())
        .collect();
    assert_eq!(recovered.len(), records.len());
    for raw in records {
        assert!(recovered.iter().any(|bytes| bytes == raw));
    }
}
#[test]
fn insert_publishes_once_without_overwrite_or_partial_slot_and_cleans_staging() {
    let sandbox = Sandbox::new();
    let mut store = FileStorage::open(&sandbox.path).unwrap();
    store.set_item("save:auto", "last good auto").unwrap();
    let key = "save:hand:123";
    let barrier = std::sync::Arc::new(std::sync::Barrier::new(2));
    let results = std::thread::scope(|scope| {
        let jobs = ["first", "second"].map(|text| {
            let barrier = barrier.clone();
            let root = &sandbox.path;
            scope.spawn(move || {
                let mut store = FileStorage::open(root).unwrap();
                barrier.wait();
                store.insert_item(key, text).map(|()| text)
            })
        });
        jobs.map(|job| job.join().unwrap())
    });
    assert_eq!(results.iter().filter(|r| r.is_ok()).count(), 1);
    let winner = *results.iter().find_map(|r| r.as_ref().ok()).unwrap();
    assert_eq!(store.get_item(key).unwrap().as_deref(), Some(winner));
    assert!(results.iter().any(|r| {
        r.as_ref()
            .is_err_and(|e| e.kind() == std::io::ErrorKind::AlreadyExists)
    }));
    let mut small = FileStorage::open_with_limit(&sandbox.path, 2).unwrap();
    assert_eq!(
        small
            .insert_item("save:hand:124", "too large")
            .unwrap_err()
            .kind(),
        std::io::ErrorKind::FileTooLarge
    );
    assert!(store.get_item("save:hand:124").unwrap().is_none());
    assert_eq!(
        store.get_item("save:auto").unwrap().as_deref(),
        Some("last good auto")
    );
    assert!(fs::read_dir(&sandbox.path).unwrap().all(|e| {
        !e.unwrap()
            .file_name()
            .to_string_lossy()
            .starts_with(".save-")
    }));
}
#[test]
fn real_native_files_round_trip_keys_overwrite_and_preserve_unreadable_slots() {
    let sandbox = Sandbox::new();
    let mut store = FileStorage::open(&sandbox.path).unwrap();
    let data = baseline();
    assert!(persistence::write_save(&mut store, "auto", &data));
    let updated = data
        .patched([persistence::SavePatch::set(&["money"], 900.into())])
        .unwrap();
    assert!(persistence::write_save(&mut store, "auto", &updated));
    assert_eq!(
        persistence::read_save(&store, "auto", "ujezd"),
        Some(updated)
    );
    assert!(persistence::write_save(
        &mut store,
        "hand:české/../slot",
        &data
    ));
    assert!(persistence::write_save(&mut store, "hand:2", &data));
    store
        .set_item("save:hand:future", "{\"v\":9,\"preserved\":true}")
        .unwrap();
    store.set_item("save:hand:broken", "{").unwrap();
    fs::write(store.root().join(".save-crash.tmp"), "partial payload").unwrap();
    fs::write(store.root().join("unrelated.json"), "keep me").unwrap();
    assert_eq!(store.length().unwrap(), 5);
    assert_eq!(persistence::list_saves(&store, "ujezd").len(), 4);
    assert!(persistence::unreadable(&store, "hand:future", "ujezd"));
    assert!(persistence::unreadable(&store, "hand:broken", "ujezd"));
    assert_eq!(
        store.get_item("save:hand:future").unwrap().as_deref(),
        Some("{\"v\":9,\"preserved\":true}")
    );
    assert_eq!(
        persistence::read_save(&store, "hand:české/../slot", "ujezd"),
        Some(data)
    );
    assert!(persistence::clear_save(&mut store, "auto"));
    assert!(persistence::clear_save(&mut store, "auto"));
    assert_eq!(
        fs::read_to_string(store.root().join("unrelated.json")).unwrap(),
        "keep me"
    );
}
#[test]
fn size_and_utf8_failures_do_not_delete_or_overwrite_prior_files() {
    let sandbox = Sandbox::new();
    let mut store = FileStorage::open_with_limit(&sandbox.path, 8).unwrap();
    store.set_item("save:auto", "original").unwrap();
    assert!(
        store
            .set_item("save:auto", "replacement-too-large")
            .is_err()
    );
    assert_eq!(
        store.get_item("save:auto").unwrap().as_deref(),
        Some("original")
    );
    let file = fs::read_dir(store.root())
        .unwrap()
        .next()
        .unwrap()
        .unwrap()
        .path();
    fs::write(&file, [0xff, 0xfe]).unwrap();
    assert!(store.get_item("save:auto").is_err());
    assert_eq!(fs::read(&file).unwrap(), vec![0xff, 0xfe]);
    fs::write(&file, "larger-than-limit").unwrap();
    assert!(store.get_item("save:auto").is_err());
    assert!(file.exists());
    assert!(FileStorage::open_with_limit(&sandbox.path, 0).is_err());
}

#[test]
fn opaque_utf16_survives_real_file_load_patch_and_export() {
    let sandbox = Sandbox::new();
    let mut store = FileStorage::open(&sandbox.path).unwrap();
    let fixture: serde_json::Value =
        serde_json::from_slice(include_bytes!("../../../tests/fixtures/saves.json")).unwrap();
    let c = fixture["cases"]
        .as_array()
        .unwrap()
        .iter()
        .find(|c| c["name"] == "opaque-utf16-car-and-progression")
        .unwrap();
    let raw = c["raw"].as_str().unwrap();
    let source = persistence::decode(raw).unwrap();
    assert!(persistence::write_save(&mut store, "hand:opaque", &source));
    let loaded = persistence::read_save(&store, "hand:opaque", "ujezd").unwrap();
    assert!(loaded.try_value().is_err());
    let changed = loaded
        .patched([
            persistence::SavePatch::set(&["lat"], 50.13.into()),
            persistence::SavePatch::set(&["car", "damage"], 8.into()),
        ])
        .unwrap();
    assert!(persistence::write_save(&mut store, "hand:opaque", &changed));
    let loaded = persistence::read_save(&store, "hand:opaque", "ujezd").unwrap();
    for path in [
        &["car", "paint"][..],
        &["car", "metadata"],
        &["jobs"],
        &["rep"],
        &["extension"],
    ] {
        assert_eq!(
            loaded.field_raw(path).unwrap().unwrap().get(),
            source.field_raw(path).unwrap().unwrap().get()
        );
    }
    assert_eq!(loaded.position().lat, 50.13);
}
#[cfg(windows)]
#[test]
fn windows_failed_atomic_replace_preserves_old_slot_and_cleans_staging_file() {
    use std::{fs::OpenOptions, os::windows::fs::OpenOptionsExt};
    let sandbox = Sandbox::new();
    let mut store = FileStorage::open(&sandbox.path).unwrap();
    store.set_item("save:auto", "old payload").unwrap();
    let target = fs::read_dir(store.root())
        .unwrap()
        .next()
        .unwrap()
        .unwrap()
        .path();
    let lock = OpenOptions::new()
        .read(true)
        // Permit the recovery read, but deny FILE_SHARE_DELETE so the
        // replacement itself must fail after staging.
        .share_mode(0x1 | 0x2)
        .open(&target)
        .unwrap();
    assert_eq!(store.get_item("save:auto").unwrap().unwrap(), "old payload");
    assert!(store.set_item("save:auto", "new payload").is_err());
    drop(lock);
    assert_eq!(
        store.get_item("save:auto").unwrap().as_deref(),
        Some("old payload")
    );
    assert_eq!(
        fs::read_dir(store.root()).unwrap().count(),
        1,
        "failed replacement leaked a staging file"
    );
    store.set_item("save:auto", "new payload").unwrap();
    assert_eq!(
        store.get_item("save:auto").unwrap().as_deref(),
        Some("new payload")
    );
}
