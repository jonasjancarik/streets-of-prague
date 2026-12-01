use super::super::{
    WriteJob, load,
    tests::{index, progress, root},
};
use super::*;
use serde_json::json;
use sop_app::persistence::{self, FileStorage, SavePatch, Storage};
use sop_core::play::Ground;
use std::{path::PathBuf, sync::Arc};
const NAME: &str = "Schade|Vexa|1.5 T";
fn game(name: &str) -> Game {
    let mut g = Game::default();
    g.driving = true;
    g.car = Car::from_profile(
        profile(FourWheelClass::Suv, Some(name)).unwrap(),
        1.,
        -179.,
        0.7,
    )
    .unwrap();
    g.car.damage = 8.5;
    g
}
fn capture(g: &Game, base: Option<Arc<SaveData>>) -> SaveData {
    WriteJob {
        root: PathBuf::new(),
        index: index(),
        base_car_key: base.as_ref().map(|_| 91),
        base,
        snapshot: Session::snapshot_owned_four_wheel(
            123.,
            g,
            &progress(),
            Descriptor {
                key: 91,
                class: FourWheelClass::Suv,
                paint: "#12AbEF",
            },
        )
        .unwrap(),
        slot: "hand:1".into(),
    }
    .capture()
    .unwrap()
}
struct Floor;
impl Ground for Floor {
    fn height(&self, _: f64, _: f64) -> f64 {
        4.
    }
    fn solid(&self, _: f64, _: f64) -> bool {
        false
    }
}
#[test]
fn all_seven_source_named_suvs_capture_undefined_ram_and_restore_exact_profiles() {
    let profiles: Vec<_> = vehicle::profiles()
        .filter(|p| {
            p.class == FourWheelClass::Suv && p.variant.as_ref().is_some_and(|v| v.id == "suv")
        })
        .collect();
    assert_eq!(profiles.len(), 7);
    assert_eq!(profiles[0].variant.as_ref().unwrap().name, NAME);
    let root = root();
    let mut store = FileStorage::open(&root).unwrap();
    for p in profiles {
        let name = p.variant.as_ref().unwrap().name.as_str();
        let g = game(name);
        let data = capture(&g, None);
        // Actual Car('suv') + actual main.capture executed for each of these seven names.
        assert_eq!(
            data.field_value(&["car"]).unwrap(),
            Some(
                json!({"type":"suv","paint":"#12AbEF","variant":name,"damage":8.5,"broken":0,"blows":[]})
            )
        );
        let data = Arc::new(
            data.patched([
                SavePatch::from_raw(&["car", "radio"], "1e20"),
                SavePatch::from_raw(&["car", "future"], r#"{"text":"\ud800"}"#),
            ])
            .unwrap(),
        );
        let saved = capture(&g, Some(data.clone()));
        for path in [&["car", "radio"][..], &["car", "future"][..]] {
            assert_eq!(
                saved.field_raw(path).unwrap().unwrap().get(),
                data.field_raw(path).unwrap().unwrap().get()
            );
        }
        let raw = persistence::encode(&saved).unwrap();
        store.set_item("save:hand:1", &raw).unwrap();
        let r = load::read(&root, "hand:1", &index(), "#a03f3f").unwrap();
        assert_eq!(r.owned_four_wheel_class(), Some(FourWheelClass::Suv));
        let target = r.target;
        let fresh = Game::default();
        let original = serde_json::to_value(&fresh.car).unwrap();
        let c = load::prepare_owned_four_wheel(r, fresh, progress(), target, &Floor).unwrap();
        assert_eq!(
            serde_json::to_value(&c.prepared.game.car).unwrap(),
            original
        );
        assert!(!c.prepared.game.driving);
        let actual = c.vehicle.car.four_wheel().unwrap();
        assert_eq!(actual.physical_spec, p.spec);
        assert_eq!(actual.axles, p.axles);
        assert_eq!(actual.variant, p.variant);
        assert_eq!(c.vehicle.car.interaction_geometry.doors, p.geometry.doors);
        assert_eq!(c.vehicle.car.damage, 8.5);
        assert_eq!(c.vehicle.support.height, Some(4.));
        assert_eq!(
            store.get_item("save:hand:1").unwrap().as_deref(),
            Some(raw.as_str())
        );
        assert!(store.get_item("save:auto").unwrap().is_none());
    }
}
#[test]
fn suv_null_other_engine_or_deformation_refuses_without_rewriting_source_or_auto() {
    let root = root();
    let mut store = FileStorage::open(&root).unwrap();
    let source = capture(&game(NAME), None);
    let old_auto = persistence::encode(
        &source
            .patched([SavePatch::set(&["car"], json!(null))])
            .unwrap(),
    )
    .unwrap();
    store.set_item("save:auto", &old_auto).unwrap();
    let mut variants = vec![None, Some("Schade|Vexa|missing".to_owned())];
    variants.extend(
        vehicle::profiles()
            .filter(|p| {
                p.class == FourWheelClass::Suv && p.variant.as_ref().is_some_and(|v| v.id != "suv")
            })
            .map(|p| Some(p.variant.unwrap().name)),
    );
    for name in variants {
        assert!(profile(FourWheelClass::Suv, name.as_deref()).is_err());
        let data = source
            .patched([SavePatch::set(&["car", "variant"], json!(name))])
            .unwrap();
        let raw = persistence::encode(&data).unwrap();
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
    let fixture: serde_json::Value = serde_json::from_slice(include_bytes!(
        "../../../../../tests/fixtures/saved-damage.json"
    ))
    .unwrap();
    let damaged = source
        .patched([SavePatch::from_raw(
            &["car", "blows"],
            fixture["legacy_raw"].as_str().unwrap(),
        )])
        .unwrap();
    let mut g = game(NAME);
    g.car
        .restore_dents(super::super::damage::read(&damaged).unwrap())
        .unwrap();
    let saved = capture(&g, Some(Arc::new(damaged)));
    assert!(!g.car.damage_state().unwrap().blows().is_empty());
    let raw = persistence::encode(&saved).unwrap();
    store.set_item("save:hand:1", &raw).unwrap();
    let r = load::read(&root, "hand:1", &index(), "#a03f3f").unwrap();
    let target = r.target;
    assert!(
        load::prepare_owned_four_wheel(r, Game::default(), progress(), target, &Floor).is_err()
    );
    assert_eq!(
        store.get_item("save:hand:1").unwrap().as_deref(),
        Some(raw.as_str())
    );
    assert_eq!(
        store.get_item("save:auto").unwrap().as_deref(),
        Some(old_auto.as_str())
    );
    g.driving = false;
    assert_eq!(
        capture(&g, None).field_value(&["car"]).unwrap(),
        Some(json!(null))
    );
}
