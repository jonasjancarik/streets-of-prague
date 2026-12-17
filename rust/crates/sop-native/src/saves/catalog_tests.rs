use super::super::tests::{capture, game, root};
use super::*;
use serde_json::json;
use sop_app::persistence::SavePatch;

fn put(store: &mut FileStorage, slot: &str, at: f64, area: &str, foot: bool) -> String {
    let mut game = game();
    game.driving = !foot;
    let data = capture(&game)
        .patched([
            SavePatch::set(&["at"], json!(at)),
            SavePatch::set(&["area"], json!(area)),
            SavePatch::from_raw(&["opaque"], r#"{"lone":"\ud800"}"#),
        ])
        .unwrap();
    let raw = persistence::encode(&data).unwrap();
    store.set_item(&persistence::key(slot), &raw).unwrap();
    raw
}
#[test]
fn source_order_area_filter_unreadable_and_exact_slot_deletion() {
    let root = root();
    let mut store = FileStorage::open(&root).unwrap();
    let original = put(&mut store, "hand:1", 10., "praha", true);
    put(&mut store, "hand:2", 20., "praha", false);
    put(&mut store, "hand:3", 30., "other", false);
    put(&mut store, "auto", 40., "praha", true);
    store.set_item("language", "cs").unwrap();
    store.set_item("lang", "cs").unwrap();
    store.set_item("save:hand:broken", "{bad").unwrap();
    let listing = read(&root, "praha");
    assert_eq!(listing.issue, None);
    assert_eq!(listing.language, Some(language::Lang::Cs));
    assert_eq!(
        listing
            .entries
            .iter()
            .map(|e| e.slot.as_str())
            .collect::<Vec<_>>(),
        ["hand:2", "hand:1", "hand:broken"]
    );
    assert!(listing.entries[0].in_car);
    assert!(!listing.entries[1].in_car);
    assert!(!listing.entries[2].readable);
    assert!(listing.entries[0].summary.as_ref().unwrap().czech);
    assert!(
        listing.entries[1]
            .summary
            .as_ref()
            .unwrap()
            .place
            .ends_with(" - pěšky")
    );
    assert!(listing.entries[2].summary.is_none());
    assert_eq!(store.get_item("save:hand:1").unwrap().unwrap(), original);
    let revision = listing.entries[2].revision;
    store.set_item("save:hand:broken", "{new").unwrap();
    assert!(remove(&root, "hand:broken", revision).is_err());
    assert_eq!(store.get_item("save:hand:broken").unwrap().unwrap(), "{new");
    remove(&root, "hand:broken", read(&root, "praha").entries[2].revision).unwrap();
    assert_eq!(read(&root, "praha").entries.len(), 2);
    assert!(remove(&root, "auto", revision).is_err());
    assert!(store.get_item("save:auto").unwrap().is_some());
    assert_eq!(store.get_item("language").unwrap().as_deref(), Some("cs"));
    assert_eq!(store.get_item("lang").unwrap().as_deref(), Some("cs"));
}
#[test]
fn explicit_session_language_survives_actual_preference_write_refusal_and_catalog_failure() {
    let root = root();
    let mut store = FileStorage::open(&root).unwrap();
    let raw = put(&mut store, "hand:1", 10., "praha", true);
    store.set_item("lang", "en").unwrap();
    store.set_item("sound", "off").unwrap();
    // Host selected Czech in memory; actual bounded storage refuses its write.
    let mut refused = FileStorage::open_with_limit(&root, 1).unwrap();
    assert!(refused.set_item("lang", "cs").is_err());
    let current = read_with_language(&root, "praha", language::Lang::Cs);
    assert_eq!(current.language, Some(language::Lang::Cs));
    assert!(current.entries[0].summary.as_ref().unwrap().czech);
    assert!(
        current.entries[0]
            .summary
            .as_ref()
            .unwrap()
            .place
            .ends_with("pěšky")
    );
    assert_eq!(store.get_item("lang").unwrap().as_deref(), Some("en"));
    assert_eq!(store.get_item("sound").unwrap().as_deref(), Some("off"));
    assert_eq!(
        store.get_item("save:hand:1").unwrap().as_deref(),
        Some(raw.as_str())
    );
    assert_eq!(read(&root, "praha").language, Some(language::Lang::En));
    let file = root.join("not-a-profile");
    std::fs::write(&file, b"keep").unwrap();
    let failed = read_with_language(&file, "praha", language::Lang::Cs);
    assert_eq!(failed.language, Some(language::Lang::Cs));
    assert_eq!(failed.issue, Some(Issue::Read));
}
#[test]
fn large_profiles_keep_newest_slots_and_charge_broken_text_once() {
    let dir = root();
    let mut store = FileStorage::open(&dir).unwrap();
    // Only three real files are needed to exercise a late key, damaged
    // bytes and refusal of a large entry ahead of a readable one.
    let good = put(&mut store, "hand:9", 90., "praha", true);
    let broken = "save:hand:1";
    store.set_item(broken, "bad").unwrap();
    let name = format!(
        "kv-{}.json",
        broken
            .bytes()
            .map(|b| format!("{b:02x}"))
            .collect::<String>()
    );
    let path = dir.join(name);
    assert!(path.is_file());
    std::fs::write(&path, [0xff, 0xfe]).unwrap();
    store
        .set_item("save:hand:2", &"x".repeat(good.len() + 1))
        .unwrap();
    let mut keys: Vec<String> = (0..129).map(|i| format!("save:hand:gone{i}")).collect();
    keys.extend([broken.into(), "save:hand:2".into(), "save:hand:9".into()]);
    let list = summarize(&store, keys, "praha", MAX_MANUAL, good.len() + 2);
    assert_eq!(list.issue, Some(Issue::Resource));
    assert_eq!(list.entries.len(), 2);
    assert_eq!(list.entries[0].slot, "hand:9");
    assert!(!list.entries[1].readable);
    assert_eq!(std::fs::read(path).unwrap(), [0xff, 0xfe]);
}

#[test]
fn partial_resource_and_actual_io_failures_are_not_empty_success() {
    let root = root();
    let mut store = FileStorage::open(&root).unwrap();
    put(&mut store, "hand:1", 1., "praha", true);
    put(&mut store, "hand:2", 2., "praha", true);
    let keys = store
        .key_snapshot(MAX_DIRECTORY_ENTRIES, MAX_KEYS, MAX_KEY_BYTES)
        .unwrap();
    let count = summarize(&store, keys.clone(), "praha", 1, MAX_RAW_BYTES);
    assert_eq!(count.issue, Some(Issue::Resource));
    assert_eq!(count.entries.len(), 1);
    let bytes = summarize(&store, keys.clone(), "praha", MAX_MANUAL, 1);
    assert_eq!(bytes.issue, Some(Issue::Resource));
    assert!(bytes.entries.is_empty());
    // Actual per-value FileStorage refusal is a resource outcome, not corrupt
    // source data, while a real missing root shape is a read failure.
    let tiny = FileStorage::open_with_limit(&root, 1).unwrap();
    assert_eq!(
        summarize(&tiny, keys, "praha", 128, MAX_RAW_BYTES).issue,
        Some(Issue::Resource)
    );
    let file = root.join("not-a-directory");
    std::fs::write(&file, b"leave me").unwrap();
    let failed = read(&file, "praha");
    assert_eq!(failed.issue, Some(Issue::Read));
    assert_eq!(failed.language, None);
    assert_eq!(std::fs::read(file).unwrap(), b"leave me");
}
#[test]
fn one_key_snapshot_obeys_scan_key_and_byte_bounds_without_changing_legacy_enumeration() {
    let root = root();
    let mut store = FileStorage::open(&root).unwrap();
    store.set_item("save:hand:1", "{}").unwrap();
    store.set_item("language", "en").unwrap();
    assert_eq!(store.length().unwrap(), 2);
    for (scans, keys, bytes) in [(1, 2, 100), (2, 1, 100), (2, 2, 1)] {
        assert_eq!(
            store.key_snapshot(scans, keys, bytes).unwrap_err().kind(),
            io::ErrorKind::FileTooLarge
        );
    }
    assert_eq!(
        store.key_snapshot(2, 2, 100).unwrap(),
        ["language", "save:hand:1"]
    );
    assert_eq!(store.length().unwrap(), 2);
    assert_eq!(store.key(0).unwrap().as_deref(), Some("language"));
}
