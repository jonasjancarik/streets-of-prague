use super::super::tests::{capture, game, index, root};
use super::*;
use serde_json::json;
use sop_app::persistence::SavePatch;

#[test]
fn quota_and_full_volume_are_distinct_from_file_limit_or_permissions() {
    for kind in [io::ErrorKind::StorageFull, io::ErrorKind::QuotaExceeded] {
        assert_eq!(write_error(kind.into()), Error::StorageFull);
    }
    assert_eq!(write_error(io::ErrorKind::FileTooLarge.into()), Error::Limit);
    assert_eq!(write_error(io::ErrorKind::PermissionDenied.into()), Error::Write);
}

fn on_foot() -> SaveData {
    capture(&game())
        .patched([
            SavePatch::set(&["car"], json!(null)),
            SavePatch::from_raw(&["opaque"], r#"{"text":"\ud800","\udfff":123}"#),
            SavePatch::from_raw(&["jobs", "future"], r#"{"extra":"\udfff"}"#),
        ])
        .unwrap()
}
fn input(dir: &Path, name: &str, raw: &str) -> std::path::PathBuf {
    fs::create_dir_all(dir).unwrap();
    let path = dir.join(name);
    fs::write(&path, raw).unwrap();
    path
}
#[cfg(feature="rapier-physics")]
#[test]
fn imported_heat_matches_load_without_rewriting_the_file_or_inventing_police() {
    let dir = root();
    let profile = dir.join("profile");
    let paint = "#a03f3f";
    for (n, heat) in [0.5_f64, 40., 42.5].into_iter().enumerate() {
        let data = on_foot().patched([SavePatch::set(&["heat"], json!(heat))]).unwrap();
        let raw = persistence::encode(&data).unwrap();
        let path = input(&dir, &format!("wanted-{n}.json"), &raw);
        let map = index();
        let preview = |police, r2| Import::read_with_police_backend(
            &path, &map, paint, Lang::En, police, r2
        );
        assert!(matches!(preview(false,true), Err(Error::Unsupported)));
        assert_eq!(preview(true,false).is_ok(), heat < sop_core::police::TWO_STAR_HEAT_LIMIT);
        let imported = preview(true,true).unwrap();
        let slot = imported.commit(&profile, 100 + n as u64).unwrap();
        let resume = super::super::load::read_with_police_backend(
            &profile, &slot, &map, paint, true, true
        ).unwrap();
        assert_eq!(resume.police_heat(), heat.min(40.));
        let target = dir.join(format!("export-{n}.json"));
        Export::read(&profile, &slot).unwrap().write_to(&target, &profile).unwrap();
        assert_eq!(fs::read_to_string(target).unwrap(), raw);
        assert_eq!(fs::read_to_string(path).unwrap(), raw);
    }
}
#[test]
fn import_is_manual_only_lossless_no_replace_and_export_is_explicit_no_overwrite() {
    let root = root();
    let profile = root.join("profile");
    let data = on_foot();
    let encoded = persistence::encode(&data).unwrap();
    let path = input(&root, "selected.json", &encoded);
    let mut store = FileStorage::open(&profile).unwrap();
    store.set_item("save:auto", "old auto").unwrap();
    store.set_item("lang", "cs").unwrap();
    let pending = Import::read(&path, &index(), "#a03f3f", Lang::Cs).unwrap();
    assert!(pending.summary.czech);
    assert!(store.get_item("save:hand:123").unwrap().is_none());
    assert_eq!(pending.commit(&profile, 123).unwrap(), "hand:123");
    let reread = store.get_item("save:hand:123").unwrap().unwrap();
    assert_eq!(reread, encoded);
    assert_eq!(
        Import::read(&path, &index(), "#a03f3f", Lang::En)
            .unwrap()
            .commit(&profile, 123),
        Err(Error::AlreadyExists)
    );
    assert_eq!(
        store.get_item("save:auto").unwrap().as_deref(),
        Some("old auto")
    );
    assert_eq!(store.get_item("lang").unwrap().as_deref(), Some("cs"));
    let target = root.join("chosen export & 1.json");
    Export::read(&profile, "hand:123")
        .unwrap()
        .write_to(&target, &profile)
        .unwrap();
    assert_eq!(fs::read_to_string(&target).unwrap(), encoded);
    assert_eq!(
        Export::read(&profile, "hand:123")
            .unwrap()
            .write_to(&target, &profile),
        Err(Error::AlreadyExists)
    );
    assert_eq!(
        Export::read(&profile, "hand:123")
            .unwrap()
            .write_to(&profile.join("new.json"), &profile),
        Err(Error::ProfileDestination)
    );
    assert!(!profile.join("new.json").exists());
    assert!(matches!(
        Export::read(&profile, "auto"),
        Err(Error::BadSlot)
    ));
    assert_eq!(fs::read_to_string(path).unwrap(), encoded);
}
#[test]
fn v1_migrates_with_opaque_fields_and_static_or_invalid_refusals_do_not_write() {
    let root = root();
    let encoded = persistence::encode(&on_foot()).unwrap();
    let v1 = encoded.replacen("\"v\":2", "\"v\":1", 1);
    let path = input(&root, "v1.json", &v1);
    let profile = root.join("profile");
    Import::read(&path, &index(), "#a03f3f", Lang::En)
        .unwrap()
        .commit(&profile, 1)
        .unwrap();
    let store = FileStorage::open(&profile).unwrap();
    let migrated = decode(&store.get_item("save:hand:1").unwrap().unwrap()).unwrap();
    assert_eq!(
        migrated.field_raw(&["opaque"]).unwrap().unwrap().get(),
        on_foot().field_raw(&["opaque"]).unwrap().unwrap().get()
    );
    assert_eq!(
        migrated.field_value(&["jobs"]).unwrap(),
        Some(json!({"done":{},"failed":0,"earned":0}))
    );
    for (name, raw, error) in [
        (
            "future",
            encoded.replacen("\"v\":2", "\"v\":3", 1),
            Error::Invalid,
        ),
        ("bad", "{\"v\":2}".into(), Error::Invalid),
        (
            "foreign",
            persistence::encode(
                &on_foot()
                    .patched([SavePatch::set(&["area"], json!("other"))])
                    .unwrap(),
            )
            .unwrap(),
            Error::OtherArea,
        ),
        (
            "far",
            persistence::encode(
                &on_foot()
                    .patched([SavePatch::set(&["lon"], json!(0.))])
                    .unwrap(),
            )
            .unwrap(),
            Error::Unsupported,
        ),
    ] {
        let path = input(&root, &format!("{name}.json"), &raw);
        assert!(
            matches!(Import::read(&path,&index(),"#a03f3f",Lang::En),Err(e) if e==error),
            "{name}"
        );
        assert_eq!(fs::read_to_string(path).unwrap(), raw);
    }
    assert_eq!(store.length().unwrap(), 1);
    assert!(store.get_item("save:auto").unwrap().is_none());
    let invalid = root.join("encoding.json");
    fs::write(&invalid, [0xff, 0xfe]).unwrap();
    assert!(matches!(
        Import::read(&invalid, &index(), "#a03f3f", Lang::En),
        Err(Error::Invalid)
    ));
    let huge = root.join("huge.json");
    let f = File::create(&huge).unwrap();
    f.set_len(MAX_BYTES as u64 + 1).unwrap();
    assert!(matches!(
        Import::read(&huge, &index(), "#a03f3f", Lang::En),
        Err(Error::Limit)
    ));
    let pending = Import::read(&path, &index(), "#a03f3f", Lang::En).unwrap();
    let mut quota = FileStorage::open_with_limit(&profile, 1).unwrap();
    assert_eq!(pending.insert(&mut quota, 2), Err(Error::Limit));
    assert_eq!(store.length().unwrap(), 1);
    let changing = on_foot()
        .patched([SavePatch::set(&["weather", "fixed"], json!(false))])
        .unwrap();
    let raw = persistence::encode(&changing).unwrap();
    let weather = input(&root, "weather.json", &raw);
    let slot = Import::read(&weather, &index(), "#a03f3f", Lang::En)
        .unwrap()
        .commit(&profile, 2)
        .unwrap();
    assert_eq!(slot, "hand:2");
    assert_eq!(store.get_item("save:hand:2").unwrap().unwrap(), raw);
    assert_eq!(fs::read_to_string(weather).unwrap(), raw);
    assert!(store.get_item("save:auto").unwrap().is_none());
}
