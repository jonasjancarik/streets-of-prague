use super::super::{
    WriteJob, restore,
    tests::{index, progress},
};
use super::*;
use sop_app::persistence::SavePatch;
use std::{path::PathBuf, sync::Arc};

#[test]
fn damaged_hatch_with_null_variant_refits_even_when_original_paint_matches() {
    let mut game = Game::default();
    game.driving = true;
    game.car = Car::new(1., -179., 0.7);
    game.car.damage = 12.;
    game.car.knock_dent(2., -178.5, 12., None).unwrap();
    let before = *game.car.damage_state().unwrap();
    assert!(!before.blows().is_empty());
    let snapshot = Session::snapshot_owned_four_wheel(
        123.,
        &game,
        &progress(),
        Descriptor {
            key: 91,
            class: FourWheelClass::Hatch,
            paint: "#12AbEF",
        },
    )
    .unwrap();
    let data = WriteJob {
        create_new: false,
        root: PathBuf::new(),
        index: index(),
        base_car_key: None,
        constructor_choice:None,
        base: None,
        snapshot,
        slot: "hand:1".into(),
    }
    .capture()
    .unwrap();
    assert!(data.field_raw(&["car", "ram"]).unwrap().is_none());
    let data = Arc::new(
        data.patched([SavePatch::from_raw(
            &["car", "future"],
            r#"{"text":"\ud800"}"#,
        )])
        .unwrap(),
    );
    let encoded = sop_app::persistence::encode(&data).unwrap();
    let mut owned =
        restore::Resume::from_data_for_paint(data.clone(), &index(), Some("#a03f3f")).unwrap();
    owned.qualify("#a03f3f").unwrap();
    assert_eq!(owned.owned_four_wheel_class(), Some(FourWheelClass::Hatch));
    let target = owned.target;
    let budget = sop_core::network::GraphBudget::new(Default::default());
    owned.resolve_constructor(&mut Default::default(), &budget).unwrap();
    struct Floor;
    impl sop_core::play::Ground for Floor {
        fn height(&self, _: f64, _: f64) -> f64 {
            4.
        }
        fn solid(&self, _: f64, _: f64) -> bool {
            false
        }
    }
    let prepared = super::super::load::prepare_owned_four_wheel(
        owned,
        Game::default(),
        progress(),
        target,
        &Floor,
    )
    .unwrap();
    assert_eq!(prepared.vehicle.car.four_wheel().unwrap().variant.as_ref().unwrap().name, "Rivière|Sora|1.5 D");
    assert_eq!(prepared.vehicle.car.damage, 12.);
    assert_eq!(
        prepared.vehicle.car.damage_state().unwrap().blows(),
        before.blows()
    );
    assert_eq!(prepared.vehicle.paint, "#12AbEF");
    assert!(!prepared.prepared.game.driving);
    // Startup learns the actual original model's paint only after asset load.
    let startup = restore::Resume::from_data(data.clone(), &index())
        .unwrap()
        .with_original_paint("#a03f3f")
        .unwrap();
    assert!(startup.is_owned_four_wheel());
    let legacy =
        restore::Resume::from_data_for_paint(data.clone(), &index(), Some("#12AbEF")).unwrap();
    legacy.qualify("#12AbEF").unwrap();
    assert!(legacy.needs_constructor());
    assert_eq!(legacy.owned_four_wheel_class(), Some(FourWheelClass::Hatch));
    assert_eq!(sop_app::persistence::encode(&data).unwrap(), encoded);
}
