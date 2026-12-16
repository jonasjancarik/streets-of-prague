use super::super::{
    WriteJob, load, restore,
    tests::{index, progress, root},
};
use super::*;
use sop_app::persistence::{self, FileStorage, SavePatch, Storage};
use std::{path::PathBuf, sync::Arc};
fn game() -> Game {
    let mut g = Game::default();
    g.driving = true;
    g.car = Car::from_profile(
        profile(FourWheelClass::Taxi, Some(CityVehicle::PLAYER_TAXI_NAME)).unwrap(),
        1.,
        -179.,
        0.7,
    )
    .unwrap();
    g.car.damage = 8.5;
    g
}
fn snapshot(g: &Game, key: u64) -> Result<Snapshot> {
    Session::snapshot_owned_four_wheel(
        123.,
        g,
        &progress(),
        Descriptor {
            key,
            class: FourWheelClass::Taxi,
            paint: CityVehicle::PLAYER_TAXI_PAINT,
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
        snapshot: snapshot(g, 91).unwrap(),
        slot: "hand:1".into(),
    }
    .capture()
    .unwrap()
}
#[test]
fn actual_source_forced_paint_and_same_key_capture_preserve_opaque_source_fields() {
    #[derive(serde::Deserialize)]
    struct Fixture {
        cases: Vec<Case>,
    }
    #[derive(serde::Deserialize)]
    struct Case {
        requested: Box<serde_json::value::RawValue>,
        paint: String,
        id: String,
        model: String,
        ram_undefined: bool,
    }
    let fixture: Fixture = serde_json::from_str(include_str!("taxi-source.json")).unwrap();
    let g = game();
    let canonical = capture(&g, None);
    assert_eq!(
        canonical.field_value(&["car", "paint"]).unwrap(),
        Some(serde_json::json!(CityVehicle::PLAYER_TAXI_PAINT))
    );
    assert!(canonical.field_raw(&["car", "ram"]).unwrap().is_none());
    for row in fixture.cases {
        assert_eq!(row.paint, CityVehicle::PLAYER_TAXI_PAINT);
        assert_eq!(row.id, "taxi");
        assert_eq!(row.model, CityVehicle::PLAYER_TAXI_NAME);
        assert!(row.ram_undefined);
        // Keep the actual source requested UTF16 string raw, including lone
        // surrogates which cannot be represented in Rust String/serde Value.
        let raw = canonical
            .patched([
                SavePatch::from_raw(&["car", "paint"], row.requested.get()),
                SavePatch::from_raw(&["car", "metadata"], r#"{"future":"\udfff"}"#),
                SavePatch::from_raw(&["car", "radio"], "1e20"),
                SavePatch::from_raw(&["jobs", "future"], r#"{"\ud800":"\udfff"}"#),
            ])
            .unwrap();
        check_normalization(&g, raw);
    }
}
fn check_normalization(g: &Game, raw: SaveData) {
    let before = persistence::encode(&raw).unwrap();
    let r = restore::Resume::from_data(Arc::new(raw.clone()), &index()).unwrap();
    r.qualify("#unused").unwrap();
    assert_eq!(r.owned_four_wheel_class(), Some(FourWheelClass::Taxi));
    assert_eq!(persistence::encode(&r.data).unwrap(), before);
    let saved = capture(g, Some(Arc::new(raw.clone())));
    assert_eq!(
        saved.field_value(&["car", "paint"]).unwrap(),
        Some(serde_json::json!(CityVehicle::PLAYER_TAXI_PAINT))
    );
    assert_eq!(
        saved.field_value(&["car", "type"]).unwrap(),
        Some(serde_json::json!("taxi"))
    );
    for path in [
        &["car", "metadata"][..],
        &["car", "radio"][..],
        &["jobs", "future"][..],
    ] {
        assert_eq!(
            saved.field_raw(path).unwrap().unwrap().get(),
            raw.field_raw(path).unwrap().unwrap().get()
        );
    }
    assert_eq!(persistence::encode(&raw).unwrap(), before);
    assert!(saved.field_raw(&["car", "ram"]).unwrap().is_none());
    let job = WriteJob {
        create_new: false,
        root: PathBuf::new(),
        index: index(),
        base: Some(Arc::new(raw)),
        base_car_key: Some(91),
        constructor_choice:None,
        snapshot: snapshot(g, 91).unwrap().with_radio_station(91, 3).unwrap(),
        slot: "hand:1".into(),
    };
    assert_eq!(
        job.capture()
            .unwrap()
            .field_value(&["car", "radio"])
            .unwrap(),
        Some(serde_json::json!(3))
    );
}
#[test]
fn taxi_unresolved_choice_unknown_boxes_ram_and_foreign_baseline_refuse_without_repair() {
    let g = game();
    let data = capture(&g, None);
    for p in vehicle::profiles().filter(|p| p.class == FourWheelClass::Taxi) {
        let allowed = p.body_style==BodyStyle::Default&&p.variant.is_some();
        assert_eq!(
            profile(p.class, p.variant.as_ref().map(|v| v.name.as_str())).is_ok(),
            allowed
        );
    }
    // Source schema rejects this before a typed Native restore can exist.
    assert!(data.patched([SavePatch::from_raw(&["car", "blows"], r#""invalid blow array""#)]).is_err());
    for (field, raw) in [
        ("variant", "null"),
        ("variant", r#""not a real Source variant""#),
        ("box", r#""red""#),
        ("ram", "true"),
    ] {
        let data = data
            .patched([SavePatch::from_raw(&["car", field], raw)])
            .unwrap();
        let before = persistence::encode(&data).unwrap();
        let result = restore::Resume::from_data(Arc::new(data.clone()), &index()).and_then(|r| {
            let target = r.target;
            load::prepare_owned_four_wheel(r, Game::default(), progress(), target, &Floor)
                .map_err(anyhow::Error::from)
        });
        assert!(result.is_err(), "{field}");
        assert_eq!(persistence::encode(&data).unwrap(), before);
    }
    let foreign = data
        .patched([
            SavePatch::set(&["car", "type"], serde_json::json!("sedan")),
            SavePatch::set(&["car", "paint"], serde_json::json!("#123456")),
        ])
        .unwrap();
    let before = persistence::encode(&foreign).unwrap();
    let job = WriteJob {
        create_new: false,
        root: PathBuf::new(),
        index: index(),
        base: Some(Arc::new(foreign.clone())),
        base_car_key: Some(91),
        constructor_choice:None,
        snapshot: snapshot(&g, 91).unwrap(),
        slot: "hand:1".into(),
    };
    assert!(job.capture().is_err());
    assert_eq!(persistence::encode(&foreign).unwrap(), before);
    assert!(
        Session::snapshot_owned_four_wheel(
            1.,
            &g,
            &progress(),
            Descriptor {
                key: 91,
                class: FourWheelClass::Taxi,
                paint: "#123456"
            }
        )
        .is_err()
    );
}
struct Floor;
impl sop_core::play::Ground for Floor {
    fn height(&self, _: f64, _: f64) -> f64 {
        0.
    }
    fn solid(&self, _: f64, _: f64) -> bool {
        false
    }
}
#[test]
fn taxi_exact_selected_auto_is_not_normalized_until_an_actual_new_capture() {
    let data = Arc::new(
        capture(&game(), None)
            .patched([
                SavePatch::from_raw(&["car", "paint"], r#""\ud800""#),
                SavePatch::from_raw(&["car", "metadata"], r#"{"opaque":"\udfff"}"#),
            ])
            .unwrap(),
    );
    let root = root();
    let mut store = FileStorage::open(&root).unwrap();
    let encoded = persistence::encode(&data).unwrap();
    store
        .set_item(&persistence::key("hand:1"), &encoded)
        .unwrap();
    let r = restore::Resume::read(&root, "hand:1", &index()).unwrap();
    let target = r.target;
    let prepared =
        load::prepare_owned_four_wheel(r, Game::default(), progress(), target, &Floor).unwrap();
    assert_eq!(prepared.vehicle.paint, CityVehicle::PLAYER_TAXI_PAINT);
    assert_eq!(
        prepared
            .vehicle
            .car
            .four_wheel()
            .unwrap()
            .variant
            .as_ref()
            .unwrap()
            .name,
        CityVehicle::PLAYER_TAXI_NAME
    );
    assert_eq!(
        persistence::encode(&prepared.prepared.data).unwrap(),
        encoded
    );
    prepared.prepared.auto_job(root).run().unwrap();
    assert_eq!(
        store.get_item(&persistence::key("auto")).unwrap().unwrap(),
        encoded
    );
    assert_eq!(
        store
            .get_item(&persistence::key("hand:1"))
            .unwrap()
            .unwrap(),
        encoded
    );
}
#[test]
fn all_eighteen_named_taxis_restore_exact_engine_and_real_dents_without_repair(){
 let mut count=0;for p in vehicle::profiles().filter(|p|p.class==FourWheelClass::Taxi&&p.variant.is_some()){
  let mut g=game();g.car=Car::from_profile(p.clone(),1.,-179.,0.7).unwrap();g.car.damage=8.5;g.car.knock_dent(2.,-178.5,12.,None).unwrap();let dents=*g.car.damage_state().unwrap();let first=capture(&g,None);let base=first.patched([SavePatch::from_raw(&["car","paint"],r#""ignored Source Taxi paint""#),SavePatch::from_raw(&["car","opaque"],r#"{"future":"\ud800"}"#)]).unwrap();let data=capture(&g,Some(Arc::new(base.clone())));assert_eq!(data.field_raw(&["car","opaque"]).unwrap().unwrap().get(),base.field_raw(&["car","opaque"]).unwrap().unwrap().get());let before=persistence::encode(&data).unwrap();let r=restore::Resume::from_data(Arc::new(data.clone()),&index()).unwrap();let target=r.target;let c=load::prepare_owned_four_wheel(r,Game::default(),progress(),target,&Floor).unwrap();assert_eq!(c.vehicle.car.four_wheel().unwrap().variant,p.variant);assert_eq!(c.vehicle.car.four_wheel().unwrap().physical_spec,p.spec);assert_eq!(c.vehicle.car.damage_state(),Some(&dents));assert_eq!(c.vehicle.paint,CityVehicle::PLAYER_TAXI_PAINT);assert_eq!(persistence::encode(&data).unwrap(),before);count+=1;
 }assert_eq!(count,18);
}
