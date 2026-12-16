use super::super::{
    WriteJob, load,
    tests::{index, progress, root},
};
use super::*;
use serde_json::json;
use sop_app::persistence::{self, FileStorage, RawObject, SavePatch, Storage};
use sop_core::play::Ground;
use std::{io, path::PathBuf, sync::Arc};
fn game() -> Game {
    let mut g = Game::default();
    g.driving = true;
    g.car = Car::from_profile(profile(FourWheelClass::Van, None).unwrap(), 1., -179., 0.7).unwrap();
    g.car.damage = 8.5;
    g
}
fn snapshot(g: &Game, class: FourWheelClass) -> Result<Snapshot> {
    Session::snapshot_owned_four_wheel(
        123.,
        g,
        &progress(),
        Descriptor {
            key: 91,
            class,
            paint: "#12AbEF",
        },
    )
}
fn capture(g: &Game, base: Option<Arc<SaveData>>) -> SaveData {
    WriteJob {
        create_new: false,
        root: PathBuf::new(),
        index: index(),
        base_car_key: base.as_ref().map(|_| 91),
        constructor_choice:None,
        base,
        snapshot: snapshot(g, FourWheelClass::Van).unwrap(),
        slot: "hand:1".into(),
    }
    .capture()
    .unwrap()
}
struct Floor(bool);
impl Ground for Floor {
    fn ready(&self, _: f64, _: f64) -> bool {
        self.0
    }
    fn height(&self, _: f64, _: f64) -> f64 {
        4.
    }
    fn solid(&self, _: f64, _: f64) -> bool {
        false
    }
}
#[test]
fn actual_van_capture_is_null_variant_with_real_class_damage_and_logical_radio() {
    let mut g = game();
    let initial = capture(&g, None);
    // Recorded from the actual source Car("van") + main.capture expression.
    assert_eq!(
        initial.field_value(&["car"]).unwrap(),
        Some(json!({
            "type":"van","paint":"#12AbEF","variant":null,
            "damage":8.5,"broken":0,"blows":[],
        }))
    );
    assert_eq!(
        initial.field_value(&["car", "type"]).unwrap(),
        Some(json!("van"))
    );
    assert_eq!(
        initial.field_value(&["car", "variant"]).unwrap(),
        Some(json!(null))
    );
    for key in ["box", "radio", "physical", "id", "vx", "roll"] {
        assert!(initial.field_raw(&["car", key]).unwrap().is_none());
    }
    let base = Arc::new(
        initial
            .patched([
                SavePatch::from_raw(&["car", "type"], r#""\u0076an""#),
                SavePatch::from_raw(&["car", "future"], r#"{"text":"\ud800"}"#),
                SavePatch::from_raw(&["rep"], r#"{"future":"\udfff"}"#),
                SavePatch::from_raw(&["car", "radio"], "1e20"),
                SavePatch::set(&["car", "broken"], json!(7)),
            ])
            .unwrap(),
    );
    g.car
        .restore_dents(super::super::damage::read(&base).unwrap())
        .unwrap();
    let saved = capture(&g, Some(base.clone()));
    for path in [
        &["car", "type"][..],
        &["car", "future"][..],
        &["car", "radio"][..],
        &["rep"][..],
    ] {
        assert_eq!(
            saved.field_raw(path).unwrap().unwrap().get(),
            base.field_raw(path).unwrap().unwrap().get()
        );
    }
    assert_eq!(
        saved.field_value(&["car", "broken"]).unwrap(),
        Some(json!(7))
    );
    assert_eq!(
        saved.field_value(&["car", "damage"]).unwrap(),
        Some(json!(8.5))
    );
    assert!(snapshot(&g, FourWheelClass::Sedan).is_err());
    g.driving = false;
    assert_eq!(
        capture(&g, Some(base.clone()))
            .field_value(&["car"])
            .unwrap(),
        Some(json!(null))
    );
    g.driving = true;
    let actual = WriteJob {
        create_new: false,
        root: PathBuf::new(),
        index: index(),
        base: None,
        base_car_key: None,
        constructor_choice:None,
        snapshot: snapshot(&g, FourWheelClass::Van)
            .unwrap()
            .with_preserved_radio(91, &base)
            .unwrap()
            .with_radio_station(91, 4)
            .unwrap(),
        slot: "hand:2".into(),
    }
    .capture()
    .unwrap();
    assert_eq!(
        actual.field_value(&["car", "radio"]).unwrap(),
        Some(json!(4))
    );
    g.car.interaction_geometry.width += 0.1;
    assert!(snapshot(&g, FourWheelClass::Van).is_err());
}

struct ReadOnly<'a>(&'a FileStorage);
impl Storage for ReadOnly<'_> {
    type Error = io::Error;
    fn length(&self) -> io::Result<usize> {
        self.0.length()
    }
    fn key(&self, n: usize) -> io::Result<Option<String>> {
        self.0.key(n)
    }
    fn get_item(&self, k: &str) -> io::Result<Option<String>> {
        self.0.get_item(k)
    }
    fn set_item(&mut self, _: &str, _: &str) -> io::Result<()> {
        Err(io::Error::from(io::ErrorKind::PermissionDenied))
    }
    fn remove_item(&mut self, _: &str) -> io::Result<()> {
        Err(io::Error::from(io::ErrorKind::PermissionDenied))
    }
}
#[test]
fn van_v1_v2_owned_prepare_retains_real_hatch_and_exact_auto_with_failed_write_atomicity() {
    let root = root();
    let mut store = FileStorage::open(&root).unwrap();
    let source = capture(&game(), None)
        .patched([
            SavePatch::from_raw(&["car", "future"], r#""\ud800""#),
            SavePatch::from_raw(&["car", "radio"], "1e20"),
            SavePatch::set(&["car", "broken"], json!(7)),
        ])
        .unwrap();
    for version in [1, 2] {
        let raw = source.field_raw(&[]).unwrap().unwrap();
        let raw = RawObject::parse(&raw)
            .unwrap()
            .patched([SavePatch::set(&["v"], json!(version))])
            .unwrap();
        store.set_item("save:hand:1", raw.get()).unwrap();
        store
            .set_item(
                "save:auto",
                &persistence::encode(&capture(&Game::default(), None)).unwrap(),
            )
            .unwrap();
        let old_auto = store.get_item("save:auto").unwrap().unwrap();
        let resume = load::read(&root, "hand:1", &index(), "#a03f3f").unwrap();
        assert_eq!(resume.owned_four_wheel_class(), Some(FourWheelClass::Van));
        let expected = persistence::encode(&resume.data).unwrap();
        let target = resume.target;
        let fresh = Game::default();
        let original = serde_json::to_value(&fresh.car).unwrap();
        let candidate =
            load::prepare_owned_four_wheel(resume, fresh, progress(), target, &Floor(true))
                .unwrap();
        assert_eq!(
            serde_json::to_value(&candidate.prepared.game.car).unwrap(),
            original
        );
        assert!(!candidate.prepared.game.driving);
        let car = &candidate.vehicle.car;
        assert_eq!(car.four_wheel().unwrap().class, FourWheelClass::Van);
        assert!(car.four_wheel().unwrap().variant.is_none());
        assert_eq!(car.dimensions().length, 5.2);
        assert_eq!(car.interaction_geometry.doors.len(), 2);
        assert_eq!(car.damage, 8.5);
        assert_eq!(candidate.vehicle.paint, "#12AbEF");
        assert_eq!(candidate.vehicle.support.height, Some(4.));
        assert_eq!(store.get_item("save:auto").unwrap().unwrap(), old_auto);
        assert_eq!(
            load::write_auto(&mut ReadOnly(&store), &candidate.prepared.data)
                .unwrap_err()
                .kind(),
            load::Kind::Write
        );
        assert_eq!(store.get_item("save:auto").unwrap().unwrap(), old_auto);
        let mut quota = FileStorage::open_with_limit(&root, old_auto.len()).unwrap();
        assert_eq!(
            load::write_auto(&mut quota, &candidate.prepared.data)
                .unwrap_err()
                .kind(),
            load::Kind::Write
        );
        assert_eq!(store.get_item("save:auto").unwrap().unwrap(), old_auto);
        let written = candidate.prepared.auto_job(root.clone()).run().unwrap();
        assert!(Arc::ptr_eq(&written, &candidate.prepared.data));
        assert_eq!(store.get_item("save:auto").unwrap().unwrap(), expected);
        assert_eq!(
            store.get_item("save:hand:1").unwrap().as_deref(),
            Some(raw.get())
        );
    }
}
#[test]
fn unsupported_van_names_schema_and_genuine_dents_never_rewrite_source_or_auto() {
    let root = root();
    let mut store = FileStorage::open(&root).unwrap();
    let source = capture(&game(), None);
    let old_auto = persistence::encode(&source).unwrap();
    store.set_item("save:auto", &old_auto).unwrap();
    for stale in ["Schade|Avanta|1.4 T","unknown"] {
        let changed = source.patched([SavePatch::set(&["car", "variant"], serde_json::json!(stale))]).unwrap();
        let raw = persistence::encode(&changed).unwrap();
        store.set_item("save:hand:1", &raw).unwrap();
        let pending = load::read(&root, "hand:1", &index(), "#a03f3f").unwrap();
        assert!(pending.needs_constructor());
        assert_eq!(store.get_item("save:hand:1").unwrap(), Some(raw));
        assert_eq!(store.get_item("save:auto").unwrap().as_ref(), Some(&old_auto));
    }
    let stale = source.patched([SavePatch::set(&["car", "type"], json!("unknown"))]).unwrap();
    let raw = persistence::encode(&stale).unwrap();
    store.set_item("save:hand:1", &raw).unwrap();
    let on_foot = load::read(&root, "hand:1", &index(), "#a03f3f").unwrap();
    assert!(on_foot.plan.car.is_none() && !on_foot.needs_constructor());
    assert_eq!(store.get_item("save:hand:1").unwrap(), Some(raw));
    assert_eq!(store.get_item("save:auto").unwrap().as_ref(), Some(&old_auto));
    for patch in [
        SavePatch::set(&["car", "box"], json!("#d70f64")),
        SavePatch::set(&["car", "ram"], json!(true)),
    ] {
        let changed = source.patched([patch]).unwrap();
        let raw = persistence::encode(&changed).unwrap();
        store.set_item("save:hand:1", &raw).unwrap();
        assert!(load::read(&root, "hand:1", &index(), "#a03f3f").is_err());
        assert_eq!(
            store.get_item("save:hand:1").unwrap().as_deref(),
            Some(raw.as_str())
        );
        assert_eq!(
            store.get_item("save:auto").unwrap().as_deref(),
            Some(old_auto.as_str())
        );
    }
    // A real SUV with no variant requests Source's weighted constructor.
    let suv = source.patched([SavePatch::set(&["car","type"], json!("suv"))]).unwrap();
    let raw = persistence::encode(&suv).unwrap();
    store.set_item("save:hand:1", &raw).unwrap();
    let mut loaded = load::read(&root, "hand:1", &index(), "#a03f3f").unwrap();
    assert!(loaded.needs_constructor());
    let budget = sop_core::network::GraphBudget::new(Default::default());
    loaded.resolve_constructor(&mut Default::default(), &budget).unwrap();
    let at = loaded.target;
    let suv = load::prepare_owned_four_wheel(loaded,Game::default(),progress(),at,&Floor(true)).unwrap();
    assert_eq!(suv.vehicle.car.four_wheel().unwrap().variant.as_ref().unwrap().name, "Schade|Kiro|1.0 T");
    assert_eq!(store.get_item("save:hand:1").unwrap().unwrap(), raw);
    assert_eq!(store.get_item("save:auto").unwrap().unwrap(), old_auto);
    let raw = source.field_raw(&["car"]).unwrap().unwrap();
    let missing = RawObject::parse(&raw).unwrap().without("variant").unwrap();
    assert!(
        source
            .patched([SavePatch::from_raw(&["car"], missing.get())])
            .is_err()
    );
    let fixture: serde_json::Value = serde_json::from_slice(include_bytes!(
        "../../../../../tests/fixtures/saved-damage.json"
    ))
    .unwrap();
    let mut g = game();
    let damaged = source
        .patched([SavePatch::from_raw(
            &["car", "blows"],
            fixture["legacy_raw"].as_str().unwrap(),
        )])
        .unwrap();
    g.car
        .restore_dents(super::super::damage::read(&damaged).unwrap())
        .unwrap();
    let saved = capture(&g, Some(Arc::new(damaged)));
    assert!(!g.car.damage_state().unwrap().blows().is_empty());
    let raw = persistence::encode(&saved).unwrap();
    store.set_item("save:hand:1", &raw).unwrap();
    let resume = load::read(&root, "hand:1", &index(), "#a03f3f").unwrap();
    let target = resume.target;
    let restored=load::prepare_owned_four_wheel(resume,Game::default(),progress(),target,&Floor(true)).expect("actual Van dents have a faithful picture");
    assert_eq!(restored.vehicle.car.damage_state(),g.car.damage_state());
    assert_eq!(
        store.get_item("save:auto").unwrap().as_deref(),
        Some(old_auto.as_str())
    );
    assert_eq!(
        store.get_item("save:hand:1").unwrap().as_deref(),
        Some(raw.as_str())
    );
    store.set_item("save:hand:1", &old_auto).unwrap();
    let resume = load::read(&root, "hand:1", &index(), "#a03f3f").unwrap();
    assert!(
        load::prepare_owned_four_wheel(resume, Game::default(), progress(), target, &Floor(false))
            .is_err()
    );
}
