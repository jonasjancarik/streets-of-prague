use super::super::{
    WriteJob,
    tests::{index, progress},
};
use super::*;
use sop_app::persistence::{self, FileStorage, SaveData, SavePatch, Storage};
use sop_core::{driving::{Car,CourierColour}, two_wheel::Kind};
use std::{path::PathBuf, sync::Arc};

fn game(kind: Kind, courier: bool) -> Game {
    let mut game = Game::default();
    game.driving = true;
    game.car = Car::from_two_wheel(kind, 1., -179., 0.7).unwrap();
    game.car.damage = 19.25;
    game.car.vx = 4.;
    game.car.courier = courier.then_some(CourierColour::Pink.into());
    game
}
fn capture(game: &Game, base: Option<Arc<SaveData>>) -> SaveData {
    WriteJob {
        create_new: false,
        root: PathBuf::new(),
        index: index(),
        base_car_key: base.as_ref().map(|_| 71),
        constructor_choice:None,
        base,
        snapshot: Session::snapshot_cycle(
            1.,
            game,
            &progress(),
            Descriptor {
                key: 71,
                paint: "#12AbEF",
            },
        )
        .unwrap(),
        slot: "hand:1".into(),
    }
    .capture()
    .unwrap()
}
#[test]
fn actual_source_cycle_capture_omits_absent_optional_fields_and_never_serializes_runtime_body() {
    let fixture: serde_json::Value = serde_json::from_slice(include_bytes!(
        "../../../../../tests/fixtures/cycle-save.json"
    ))
    .unwrap();
    for case in fixture["cases"].as_array().unwrap() {
        let kind = if case["kind"] == "bike" {
            Kind::Bike
        } else {
            Kind::Moto
        };
        let data = capture(&game(kind, !case["box"].is_null()), None);
        let expected: serde_json::Value =
            serde_json::from_str(case["raw"].as_str().unwrap()).unwrap();
        assert_eq!(data.field_value(&["car"]).unwrap().unwrap(), expected);
        for key in ["radio", "ram", "rider", "lean", "vx", "wheels", "mode"] {
            assert!(data.field_raw(&["car", key]).unwrap().is_none(), "{key}");
        }
    }
}
#[test]
fn same_cycle_edits_preserve_opaque_source_fields_and_remove_only_actual_undefined_box() {
    let mut game = game(Kind::Moto, true);
    let base = capture(&game, None)
        .patched([
            SavePatch::from_raw(&["car", "opaque"], r#"{"text":"\ud800"}"#),
            SavePatch::set(&["car", "radio"], serde_json::json!(3)),
            SavePatch::from_raw(&["rep"], r#"{"future":"\udfff"}"#),
        ])
        .unwrap();
    game.car.damage = 25.;
    game.car.courier = None;
    let saved = capture(&game, Some(Arc::new(base.clone())));
    assert!(saved.field_raw(&["car", "box"]).unwrap().is_none());
    for path in [&["car", "opaque"][..], &["car", "radio"][..], &["rep"][..]] {
        assert_eq!(
            saved.field_raw(path).unwrap().unwrap().get(),
            base.field_raw(path).unwrap().unwrap().get()
        );
    }
    assert_eq!(saved.field_value(&["car", "damage"]).unwrap().unwrap(), 25.);
    assert!(persistence::decode(&persistence::encode(&saved).unwrap()).is_ok());
    assert!(Session::snapshot(1., &game, &progress(), "#12AbEF", 71).is_err());
    game.driving = false;
    assert!(
        Session::snapshot_cycle(
            1.,
            &game,
            &progress(),
            Descriptor {
                key: 71,
                paint: "#12AbEF"
            }
        )
        .is_err()
    );
}

struct Floor(bool);
impl sop_core::play::Ground for Floor {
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
fn typed_cycle_restore_retains_original_hatch_and_exact_raw_auto_until_owned_adoption() {
    use super::super::{load, restore};
    let root = super::super::tests::root();
    let mut store = FileStorage::open(&root).unwrap();
    for (kind,colour) in [Kind::Bike,Kind::Moto].into_iter().flat_map(|k|[BagColour::Courier(CourierColour::Pink),BagColour::Parcel].map(move|c|(k,c))){
        let mut mounted=game(kind,true);mounted.car.courier=Some(colour);
        let data = capture(&mounted, None)
            .patched([
                SavePatch::from_raw(&["car", "opaque"], r#"{"future":"\ud800"}"#),
                SavePatch::set(&["car", "radio"], serde_json::json!(4)),
            ])
            .unwrap();
        let exact = persistence::encode(&data).unwrap();
        store.set_item(&persistence::key("hand:1"), &exact).unwrap();
        store.set_item(&persistence::key("auto"), &exact).unwrap();
        let resume = restore::Resume::read(&root, "hand:1", &index()).unwrap();
        assert!(resume.is_cycle());
        resume.qualify("#a03f3f").unwrap();
        let target = resume.target;
        let mut fresh = Game::default();
        fresh.car = Car::new(target[0] - 2., target[1] + 5., 0.4);
        fresh.car.damage = 3.;
        let original_hatch = serde_json::to_value(&fresh.car).unwrap();
        let original_support = serde_json::to_value(&fresh.car_support).unwrap();
        let candidate =
            load::prepare_cycle(resume, fresh, progress(), target, &Floor(true)).unwrap();
        assert_eq!(
            serde_json::to_value(&candidate.prepared.game.car).unwrap(),
            original_hatch
        );
        assert_eq!(
            serde_json::to_value(&candidate.prepared.game.car_support).unwrap(),
            original_support
        );
        assert!(!candidate.prepared.game.driving);
        assert_eq!(candidate.cycle.car.kind(), VehicleKind::TwoWheel(kind));
        assert_eq!(candidate.cycle.car.courier, Some(colour));
        assert_eq!(candidate.cycle.car.damage, 19.25);
        assert_eq!(candidate.cycle.paint, "#12AbEF");
        assert_eq!(
            [
                candidate.cycle.car.vx,
                candidate.cycle.car.vy,
                candidate.cycle.car.w
            ],
            [0.; 3]
        );
        assert_eq!(candidate.cycle.support.height, Some(4.));
        assert!(candidate.cycle.car.rider.is_none());
        assert!(candidate.cycle.car.two_wheel().unwrap().wheels.is_none());
        assert!((candidate.prepared.game.walker.h - candidate.cycle.car.h).abs() < 1e-12);
        candidate.prepared.auto_job(root.clone()).run().unwrap();
        assert_eq!(
            store.get_item(&persistence::key("auto")).unwrap().unwrap(),
            exact
        );
        let resume = restore::Resume::read(&root, "hand:1", &index()).unwrap();
        let before = store.get_item(&persistence::key("auto")).unwrap().unwrap();
        assert!(load::prepare(resume, Game::default(), progress(), target, &Floor(true)).is_err());
        assert_eq!(
            store.get_item(&persistence::key("auto")).unwrap().unwrap(),
            before
        );
        let resume = restore::Resume::read(&root, "hand:1", &index()).unwrap();
        assert!(
            load::prepare_cycle(resume, Game::default(), progress(), target, &Floor(false))
                .is_err()
        );
        assert_eq!(
            store.get_item(&persistence::key("auto")).unwrap().unwrap(),
            before
        );
    }
}
#[test]
fn unsupported_cycle_source_fields_refuse_without_rewriting_slot_or_last_good_auto() {
    use super::super::restore;
    let root = super::super::tests::root();
    let mut store = FileStorage::open(&root).unwrap();
    let original = capture(&game(Kind::Bike, false), None);
    let before = persistence::encode(&original).unwrap();
    store.set_item(&persistence::key("auto"), &before).unwrap();
    for (field, value) in [
        ("paint", serde_json::json!("red")),
        ("box", serde_json::json!("not-a-source-box")),
        ("ram", serde_json::json!(true)),
        ("broken", serde_json::json!(1)),
    ] {
        let data = original
            .patched([SavePatch::set(&["car", field], value)])
            .unwrap();
        let exact = persistence::encode(&data).unwrap();
        store.set_item(&persistence::key("hand:1"), &exact).unwrap();
        assert!(
            restore::Resume::read(&root, "hand:1", &index()).is_err(),
            "{field}"
        );
        assert_eq!(
            store
                .get_item(&persistence::key("hand:1"))
                .unwrap()
                .unwrap(),
            exact
        );
        assert_eq!(
            store.get_item(&persistence::key("auto")).unwrap().unwrap(),
            before
        );
    }
}

#[test]
fn ignored_cycle_model_and_empty_paint_consume_one_draw_and_keep_the_courier_box() {
    use super::super::{load, restore};
    use sop_core::{network::GraphBudget, random::SessionRandom};
    for kind in [Kind::Bike, Kind::Moto] {
        let bike = game(kind, true);
        let budget = GraphBudget::new(Default::default());
        for (variant, paint) in [(r#""unprepared|cycle|variant""#, "#12AbEF"), (r#""\ud800""#, ""), ("null", "")] {
            let data = Arc::new(capture(&bike, None).patched([
                SavePatch::from_raw(&["car", "variant"], variant),
                SavePatch::set(&["car", "paint"], serde_json::json!(paint)),
                SavePatch::from_raw(&["car", "opaque"], r#"{"note":"\ud800"}"#),
            ]).unwrap());
            let exact = persistence::encode(&data).unwrap();
            let pending = restore::Resume::from_data(data.clone(), &index()).unwrap();
            let target = pending.target;
            assert!(pending.is_cycle() && pending.needs_constructor());
            assert!(load::prepare_cycle(pending, Game::default(), progress(), target, &Floor(true)).is_err());

            let mut resume = restore::Resume::from_data(data.clone(), &index()).unwrap();
            let mut random = SessionRandom::default();
            let mut reference = random;
            let picked = sop_core::traffic::source_cycle_paint(kind, &mut || reference.draw()).unwrap();
            let expected = if paint.is_empty() { picked } else { paint };
            resume.resolve_constructor(&mut random, &budget).unwrap();
            resume.resolve_constructor(&mut random, &budget).unwrap();
            assert_eq!(random.draws(), 1);
            let restored = load::prepare_cycle(resume, Game::default(), progress(), target, &Floor(true)).unwrap();
            assert_eq!(restored.cycle.paint, expected);
            assert_eq!(restored.cycle.car.courier, bike.car.courier);
            let choice = restored.prepared.constructor_choice.unwrap();
            assert!(choice.matches_descriptor(&data, bike.car.logical_key(), None, expected));
            let captured = WriteJob {
                create_new: false, root: PathBuf::new(), index: index(),
                base_car_key: Some(71), constructor_choice: Some(choice), base: Some(data.clone()),
                snapshot: Session::snapshot_cycle(1., &bike, &progress(), Descriptor { key:71, paint:expected }).unwrap(),
                slot: "hand:1".into(),
            }.capture().unwrap();
            assert_eq!(captured.field_value(&["car","variant"]).unwrap(), Some(serde_json::Value::Null));
            assert_eq!(captured.field_value(&["car","paint"]).unwrap(), Some(serde_json::json!(expected)));
            for key in ["box", "opaque"] {
                assert_eq!(captured.field_raw(&["car",key]).unwrap().unwrap().get(), data.field_raw(&["car",key]).unwrap().unwrap().get());
            }
            assert_eq!(persistence::encode(&data).unwrap(), exact);
            assert_eq!(budget.usage().bytes, 0);
        }
    }
}
