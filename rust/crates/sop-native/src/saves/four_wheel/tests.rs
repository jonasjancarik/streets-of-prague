use super::super::{
    WriteJob, load, restore,
    tests::{index, progress, root},
};
use super::*;
use sop_app::persistence::{self, FileStorage, SavePatch, Storage};
use sop_core::{boarding, driving::Car, play::Ground};
use std::{path::PathBuf, sync::Arc};
const NAME: &str = "Schade|Avanta|1.4 T";
fn game() -> Game {
    let mut g = Game::default();
    g.driving = true;
    g.car = Car::from_profile(
        profile(FourWheelClass::Sedan, Some(NAME)).unwrap(),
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
        create_new: false,
        root: PathBuf::new(),
        index: index(),
        base_car_key: base.as_ref().map(|_| 71),
        constructor_choice:None,
        base,
        snapshot: Session::snapshot_owned_four_wheel(
            1.,
            g,
            &progress(),
            Descriptor {
                key: 71,
                class: FourWheelClass::Sedan,
                paint: "#12AbEF",
            },
        )
        .unwrap(),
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
fn source_named_sedan_fields_and_opaque_damage_radio_survive_same_lifetime() {
    let mut g = game();
    let initial = capture(&g, None);
    assert_eq!(
        initial.field_value(&["car", "type"]).unwrap().unwrap(),
        "sedan"
    );
    assert_eq!(
        initial.field_value(&["car", "variant"]).unwrap().unwrap(),
        NAME
    );
    for key in ["box", "radio", "physical", "mode", "id", "vx", "roll"] {
        assert!(initial.field_raw(&["car", key]).unwrap().is_none(), "{key}");
    }
    let fixture: serde_json::Value = serde_json::from_slice(include_bytes!(
        "../../../../../tests/fixtures/saved-damage.json"
    ))
    .unwrap();
    let base = initial
        .patched([
            SavePatch::from_raw(&["car", "blows"], fixture["legacy_raw"].as_str().unwrap()),
            SavePatch::set(&["car", "broken"], serde_json::json!(7)),
            SavePatch::from_raw(&["car", "opaque"], r#"{"future":"\ud800"}"#),
            SavePatch::from_raw(&["rep"], r#"{"future":"\udfff"}"#),
            SavePatch::set(&["car", "radio"], serde_json::json!(3)),
        ])
        .unwrap();
    g.car
        .restore_dents(super::super::damage::read(&base).unwrap())
        .unwrap();
    let saved = capture(&g, Some(Arc::new(base.clone())));
    for path in [&["car", "opaque"][..], &["car", "radio"][..], &["rep"][..]] {
        assert_eq!(
            saved.field_raw(path).unwrap().unwrap().get(),
            base.field_raw(path).unwrap().unwrap().get()
        );
    }
    assert_eq!(saved.field_value(&["car", "broken"]).unwrap().unwrap(), 7);
    let a: Vec<Box<serde_json::value::RawValue>> =
        serde_json::from_str(saved.field_raw(&["car", "blows"]).unwrap().unwrap().get()).unwrap();
    let b: Vec<Box<serde_json::value::RawValue>> =
        serde_json::from_str(base.field_raw(&["car", "blows"]).unwrap().unwrap().get()).unwrap();
    for (a, b) in a.iter().zip(&b) {
        let a = persistence::RawObject::parse(a).unwrap();
        let b = persistence::RawObject::parse(b).unwrap();
        assert_eq!(
            a.get("opaque").map(|v| v.get()),
            b.get("opaque").map(|v| v.get())
        );
    }
    assert!(persistence::decode(&persistence::encode(&saved).unwrap()).is_ok());
    // Source capture uses inCar, not the mere existence of a get-in transition.
    g.boarding
        .enter(&g.walker, g.car.interaction_geometry.doors[0], false);
    g.driving = false;
    let entry = capture(&g, Some(Arc::new(saved.clone())));
    assert_eq!(
        entry.field_value(&["car"]).unwrap().unwrap(),
        serde_json::Value::Null
    );
    let local = index()
        .projection()
        .unwrap()
        .to_local(entry.position().lon, entry.position().lat)
        .unwrap();
    assert!((local[0] - g.walker.x).abs() < 0.00001 && (local[1] - g.walker.y).abs() < 0.00001);
    g.driving = true;
    g.boarding.play = Some(boarding::Play::Out {
        door: g.car.interaction_geometry.doors[0],
        phase: boarding::OutPhase::Rise,
        t: 0.1,
    });
    assert_eq!(
        capture(&g, Some(Arc::new(saved)))
            .field_value(&["car", "type"])
            .unwrap()
            .unwrap(),
        "sedan"
    );
}
#[test]
fn typed_owned_sedan_prepare_preserves_original_hatch_and_exact_auto() {
    let root = root();
    let mut store = FileStorage::open(&root).unwrap();
    let data = capture(&game(), None)
        .patched([
            SavePatch::from_raw(&["car", "note"], r#""\ud800""#),
            SavePatch::set(&["car", "radio"], serde_json::json!(4)),
        ])
        .unwrap();
    let exact = persistence::encode(&data).unwrap();
    store.set_item(&persistence::key("hand:1"), &exact).unwrap();
    let old_auto = capture(&Game::default(), None);
    store
        .set_item(
            &persistence::key("auto"),
            &persistence::encode(&old_auto).unwrap(),
        )
        .unwrap();
    let resume = load::read(&root, "hand:1", &index(), "#a03f3f").unwrap();
    assert!(resume.is_owned_four_wheel());
    assert!(!resume.is_cycle());
    let target = resume.target;
    let fresh = Game::default();
    let original = serde_json::to_value(&fresh.car).unwrap();
    let p =
        load::prepare_owned_four_wheel(resume, fresh, progress(), target, &Floor(true)).unwrap();
    assert_eq!(
        serde_json::to_value(&p.prepared.game.car).unwrap(),
        original
    );
    assert!(!p.prepared.game.driving);
    assert_eq!(
        p.vehicle.car.four_wheel().unwrap().class,
        FourWheelClass::Sedan
    );
    assert_eq!(
        p.vehicle
            .car
            .four_wheel()
            .unwrap()
            .variant
            .as_ref()
            .unwrap()
            .name,
        NAME
    );
    assert_eq!(p.vehicle.car.damage, 8.5);
    assert_eq!(p.vehicle.paint, "#12AbEF");
    assert_eq!(p.vehicle.support.height, Some(4.));
    assert_eq!(
        p.prepared.remembered_station,
        super::super::radio::Remembered::Station(4)
    );
    assert_eq!(
        store.get_item(&persistence::key("auto")).unwrap().unwrap(),
        persistence::encode(&old_auto).unwrap()
    );
    let written = p.prepared.auto_job(root.clone()).run().unwrap();
    assert!(Arc::ptr_eq(&written, &p.prepared.data));
    assert_eq!(
        store.get_item(&persistence::key("auto")).unwrap().unwrap(),
        exact
    );
    let resume = restore::Resume::read(&root, "hand:1", &index()).unwrap();
    assert!(load::prepare(resume, Game::default(), progress(), target, &Floor(true)).is_err());
}
#[test]
fn unsupported_profiles_boxes_and_ground_refuse_without_rewriting_source() {
    let root = root();
    let mut store = FileStorage::open(&root).unwrap();
    let data = capture(&game(), None);
    let exact = persistence::encode(&data).unwrap();
    store.set_item(&persistence::key("auto"), &exact).unwrap();
    for stale in ["unknown Sedan"] {
        let changed = data.patched([SavePatch::set(&["car", "variant"], serde_json::json!(stale))]).unwrap();
        let raw = persistence::encode(&changed).unwrap();
        store.set_item("save:hand:1", &raw).unwrap();
        let pending = load::read(&root, "hand:1", &index(), "#a03f3f").unwrap();
        assert!(pending.needs_constructor());
        assert_eq!(store.get_item("save:hand:1").unwrap(), Some(raw));
        assert_eq!(store.get_item("save:auto").unwrap().as_ref(), Some(&exact));
    }
    for patch in [
        SavePatch::set(&["car", "box"], serde_json::json!("#d70f64")),
        SavePatch::set(&["car", "ram"], serde_json::json!(true)),
        SavePatch::set(&["car", "paint"], serde_json::json!("red")),
    ] {
        let changed = data.patched([patch]).unwrap();
        let raw = persistence::encode(&changed).unwrap();
        store.set_item(&persistence::key("hand:1"), &raw).unwrap();
        assert!(load::read(&root, "hand:1", &index(), "#a03f3f").is_err());
        assert_eq!(
            store
                .get_item(&persistence::key("hand:1"))
                .unwrap()
                .unwrap(),
            raw
        );
        assert_eq!(
            store.get_item(&persistence::key("auto")).unwrap().unwrap(),
            exact
        );
    }
    store.set_item(&persistence::key("hand:1"), &exact).unwrap();
    let r = load::read(&root, "hand:1", &index(), "#a03f3f").unwrap();
    let target = r.target;
    assert!(
        load::prepare_owned_four_wheel(r, Game::default(), progress(), target, &Floor(false))
            .is_err()
    );
    let mut null = game();
    null.car =
        Car::from_profile(profile(FourWheelClass::Sedan, None).unwrap(), 1., -179., 0.).unwrap();
    assert_eq!(
        capture(&null, None)
            .field_value(&["car", "variant"])
            .unwrap()
            .unwrap(),
        serde_json::Value::Null
    );
    let mut wrong = game();
    wrong.car = Car::from_profile(
        vehicle::profile(FourWheelClass::Sedan, Some("Schade|Avanta|1.9 D")).unwrap(),
        1.,
        -179.,
        0.,
    )
    .unwrap();
    assert!(
        Session::snapshot_owned_four_wheel(
            1.,
            &wrong,
            &progress(),
            Descriptor {
                key: 71,
                class: FourWheelClass::Sedan,
                paint: "#12AbEF"
            }
        )
        .is_ok()
    );
}

#[test]
fn all_source_sedan_profiles_roundtrip_exact_variant_and_keep_other_save_fields(){
    let root=root();let mut store=FileStorage::open(&root).unwrap();
    let mut count=0;
    for p in vehicle::profiles().filter(|p|p.class==FourWheelClass::Sedan){
        let mut g=game();g.car=Car::from_profile(p.clone(),1.,-179.,0.7).unwrap();g.car.damage=8.5;
        let saved=capture(&g,None).patched([SavePatch::from_raw(&["car","opaque"],r#"{"future":"\ud800"}"#)]).unwrap();
        let raw=persistence::encode(&saved).unwrap();store.set_item(&persistence::key("hand:1"),&raw).unwrap();
        let mut resume=load::read(&root,"hand:1",&index(),"#a03f3f").unwrap();
        let target=resume.target;
        let budget=sop_core::network::GraphBudget::new(Default::default());
        resume.resolve_constructor(&mut Default::default(), &budget).unwrap();
        // Source setVariant only overrides the constructor when a name exists.
        let expected=if p.variant.is_none(){
            profile(FourWheelClass::Sedan,Some("Nordwerk|Corvan|2.0 D")).unwrap()
        }else{p};
        let loaded=load::prepare_owned_four_wheel(resume,Game::default(),progress(),target,&Floor(true)).unwrap();
        assert_eq!(loaded.vehicle.car.four_wheel().unwrap().variant,expected.variant);
        assert_eq!(loaded.vehicle.car.four_wheel().unwrap().physical_spec,expected.spec);
        assert_eq!(store.get_item(&persistence::key("hand:1")).unwrap().unwrap(),raw);
        count+=1;
    }
    assert_eq!(count,15);
}
