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
fn game(class: FourWheelClass, name: &str) -> Game {
    let mut g = Game::default();
    g.driving = true;
    g.car = Car::from_profile(profile(class, Some(name)).unwrap(), 1., -179., 0.7).unwrap();
    g.car.damage = 8.5;
    g
}
fn capture(g: &Game, base: Option<Arc<SaveData>>) -> SaveData {
    WriteJob {
        create_new: false,
        root: PathBuf::new(),
        index: index(),
        base_car_key: base.as_ref().map(|_| 91),
        constructor_choice:None,
        base,
        snapshot: Session::snapshot_owned_four_wheel(
            123.,
            g,
            &progress(),
            Descriptor {
                key: 91,
                class: g.car.four_wheel().unwrap().class,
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
fn all_thirteen_source_named_hatches_capture_and_restore_exact_profiles(){captures(FourWheelClass::Hatch,"hatch",13,"Schade|Vima|1.2");}
#[test]
fn all_fifteen_source_named_suvs_capture_undefined_ram_and_restore_exact_profiles() {
    captures(FourWheelClass::Suv, "suv", 15, "Schade|Ionia|Elektro 80 kWh");
}
#[test]
fn all_fifteen_source_named_estates_capture_undefined_ram_and_restore_exact_profiles() {
    captures(
        FourWheelClass::Estate,
        "estate",
        15,
        "Schade|Avanta Kombi|1.9 D",
    );
}
#[test]
fn source_named_coupe_keeps_flat6_profile_and_undefined_ram_on_exact_capture_restore() {
    captures(
        FourWheelClass::Coupe,
        "flat6",
        1,
        "Kronberg|Silhouette|3.0 S",
    );
}
#[test]
fn source_named_pickup_keeps_v8_profile_and_actual_undefined_optionals_on_capture_restore() {
    captures(FourWheelClass::Pickup, "v8", 1, "Prairie|Rancher|5.0 V8");
}
fn captures(class: FourWheelClass, _id: &str, expected: usize, first: &str) {
    let profiles: Vec<_> = vehicle::profiles()
        .filter(|p| p.class == class && p.variant.is_some())
        .collect();
    assert_eq!(profiles.len(), expected);
    assert_eq!(profiles[0].variant.as_ref().unwrap().name, first);
    let root = root();
    let mut store = FileStorage::open(&root).unwrap();
    for p in profiles {
        let name = p.variant.as_ref().unwrap().name.as_str();
        let g = game(class, name);
        let data = capture(&g, None);
        // Actual Car constructor + main.capture executed for each admitted source name.
        assert_eq!(
            data.field_value(&["car"]).unwrap(),
            Some(
                json!({"type":class.body_key(),"paint":"#12AbEF","variant":name,"damage":8.5,"broken":0,"blows":[]})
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
        assert_eq!(r.owned_four_wheel_class(), Some(class));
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
fn suv_unknown_fittings_refuse_and_real_dents_restore_without_rewriting_source_or_auto() {
    refusals(FourWheelClass::Suv, "suv", NAME);
}
#[test]
fn estate_unknown_fittings_refuse_and_real_dents_restore_without_rewriting_source_or_auto() {
    refusals(
        FourWheelClass::Estate,
        "estate",
        "Schade|Avanta Kombi|1.4 T",
    );
}
#[test]
fn coupe_unknown_fittings_refuse_and_real_dents_restore_without_rewriting_source_or_auto() {
    refusals(FourWheelClass::Coupe, "flat6", "Kronberg|Silhouette|3.0 S");
}
#[test]
fn pickup_unknown_fittings_refuse_and_real_dents_restore_without_rewriting_source_or_auto() {
    refusals(FourWheelClass::Pickup, "v8", "Prairie|Rancher|5.0 V8");
}
fn refusals(class: FourWheelClass, _id: &str, first: &str) {
    let root = root();
    let mut store = FileStorage::open(&root).unwrap();
    let source = capture(&game(class, first), None);
    let old_auto = persistence::encode(
        &source
            .patched([SavePatch::set(&["car"], json!(null))])
            .unwrap(),
    )
    .unwrap();
    store.set_item("save:auto", &old_auto).unwrap();
    let variants = vec![Some("Schade|Vexa|missing".to_owned())];
    for name in variants {
        assert!(profile(class, name.as_deref()).is_err());
        let data = source
            .patched([SavePatch::set(&["car", "variant"], json!(name))])
            .unwrap();
        let raw = persistence::encode(&data).unwrap();
        store.set_item("save:hand:1", &raw).unwrap();
        // Unknown catalogue entries cannot instantiate a made-up profile.
        // Source keeps its seeded constructor, so application needs its receipt.
        let pending = load::read(&root, "hand:1", &index(), "#a03f3f").unwrap();
        assert!(pending.needs_constructor());
        let target = pending.target;
        assert!(load::prepare_owned_four_wheel(pending, Game::default(), progress(), target, &Floor).is_err());
        assert_eq!(
            store.get_item("save:hand:1").unwrap().as_deref(),
            Some(raw.as_str())
        );
        assert_eq!(
            store.get_item("save:auto").unwrap().as_deref(),
            Some(old_auto.as_str())
        );
    }
    for patch in [
        SavePatch::set(&["car", "box"], json!("#d70f64")),
        SavePatch::set(&["car", "ram"], json!(true)),
    ] {
        let data = source.patched([patch]).unwrap();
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
    let mut g = game(class, first);
    g.car
        .restore_dents(super::super::damage::read(&damaged).unwrap())
        .unwrap();
    let saved = capture(&g, Some(Arc::new(damaged)));
    assert!(!g.car.damage_state().unwrap().blows().is_empty());
    let raw = persistence::encode(&saved).unwrap();
    store.set_item("save:hand:1", &raw).unwrap();
    let r = load::read(&root, "hand:1", &index(), "#a03f3f").unwrap();
    let target = r.target;
    let restored=load::prepare_owned_four_wheel(r,Game::default(),progress(),target,&Floor).expect("actual ordinary dent picture prepared");
    assert_eq!(restored.vehicle.car.damage_state(),g.car.damage_state());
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
