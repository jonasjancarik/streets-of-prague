use super::super::tests::{capture, game, index, progress, root};
use super::*;
use serde_json::{json, value::RawValue};
use sop_app::persistence::{RawObject, SavePatch};
const HAND: &str = "hand:1";
struct Floor {
    ready: bool,
    blocked: bool,
}
impl Ground for Floor {
    fn ready(&self, _: f64, _: f64) -> bool {
        self.ready
    }
    fn height(&self, _: f64, _: f64) -> f64 {
        0.
    }
    fn solid(&self, _: f64, _: f64) -> bool {
        self.blocked
    }
}
fn floor() -> Floor {
    Floor {
        ready: true,
        blocked: false,
    }
}
fn foot_data() -> SaveData {
    let mut g = game();
    g.driving = false;
    capture(&g)
}
fn put(store: &mut FileStorage, slot: &str, data: &SaveData) {
    store
        .set_item(&persistence::key(slot), &persistence::encode(data).unwrap())
        .unwrap();
}
#[test]
fn v1_migration_and_opaque_document_are_written_exactly_not_recaptured_from_clamped_candidate() {
    let root = root();
    let mut store = FileStorage::open(&root).unwrap();
    let original = foot_data();
    put(&mut store, "auto", &original);
    let old_auto = store.get_item(&persistence::key("auto")).unwrap().unwrap();
    let raw = RawValue::from_string(persistence::encode(&original).unwrap()).unwrap();
    let v1 = RawObject::parse(&raw)
        .unwrap()
        .patched([
            SavePatch::set(&["v"], json!(1)),
            SavePatch::set(&["money"], json!(-4.7)),
            SavePatch::set(&["health"], json!(-8)),
            SavePatch::set(&["season"], json!(0)),
            SavePatch::from_raw(
                &["opaque"],
                r#"{"lone":"\ud800","nested":{"keep":[1,2,3]}}"#,
            ),
        ])
        .unwrap();
    store.set_item(&persistence::key(HAND), v1.get()).unwrap();
    let revision = sop_world::asset_hash::sha256(v1.get().as_bytes());
    let load = || read_listed(&root, HAND, &index(), "#a03f3f", false, false, revision);
    // Even a syntactically valid replacement with identical display fields
    // must not be used for a previously confirmed slot.
    store.set_item(&persistence::key(HAND), &format!("{} ", v1.get())).unwrap();
    assert!(matches!(load(), Err(Error::Read(_))));
    assert_eq!(store.get_item(&persistence::key("auto")).unwrap().unwrap(), old_auto);
    store.set_item(&persistence::key(HAND), v1.get()).unwrap();
    let resume = load().unwrap();
    let target = resume.target;
    let expected = persistence::encode(&resume.data).unwrap();
    assert_eq!(resume.data.field_value(&["v"]).unwrap(), Some(json!(2)));
    let live_game = game();
    let live_progress = progress();
    let live_before = serde_json::to_value(&live_game).unwrap();
    let progress_before = live_progress.snapshot();
    let mut fresh = Game::default();
    fresh.car = sop_core::driving::Car::new(target[0] - 2., target[1] + 5., fresh.walker.h);
    let mut fresh_progress = progress();
    fresh_progress.season_day = 222.;
    let candidate = prepare(resume, fresh, fresh_progress, target, &floor()).unwrap();
    assert!(!candidate.had_car);
    assert_eq!(
        candidate.remembered_station,
        super::super::radio::Remembered::Missing
    );
    assert_eq!(candidate.progress.wallet.balance, 0.);
    assert_eq!(candidate.progress.health.value, 1.);
    assert_eq!(candidate.progress.season_day, 222.);
    assert_eq!(candidate.game.walker.h, std::f64::consts::FRAC_PI_2);
    assert!((candidate.game.walker.x - target[0]).abs() < 1e-8);
    assert_eq!(
        candidate.data.field_value(&["money"]).unwrap(),
        Some(json!(-4.7))
    );
    assert_eq!(
        store.get_item(&persistence::key("auto")).unwrap().unwrap(),
        old_auto
    );
    let written = candidate.auto_job(root.clone()).run().unwrap();
    assert!(Arc::ptr_eq(&written, &candidate.data));
    assert_eq!(
        store.get_item(&persistence::key("auto")).unwrap().unwrap(),
        expected
    );
    assert!(expected.contains(r#""lone":"\ud800""#));
    assert_eq!(serde_json::to_value(&live_game).unwrap(), live_before);
    assert_eq!(live_progress.snapshot(), progress_before);
}
#[test]
fn candidate_late_entry_failure_and_actual_write_failure_retain_live_scene_and_last_good_auto() {
    let root = root();
    let mut store = FileStorage::open(&root).unwrap();
    let mut damaged = game();
    damaged.car.dent_at(0.1, 0.8, 2., None).unwrap();
    put(&mut store, HAND, &capture(&damaged));
    put(&mut store, "auto", &foot_data());
    let before = store.get_item(&persistence::key("auto")).unwrap().unwrap();
    let live_game = game();
    let live_progress = progress();
    let game_before = serde_json::to_value(&live_game).unwrap();
    let progress_before = live_progress.snapshot();
    let budget = sop_core::network::GraphBudget::new(Default::default());
    let mut resume = read(&root, HAND, &index(), "#a03f3f").unwrap();
    let target = resume.target;
    resume.resolve_constructor(&mut Default::default(), &budget).unwrap();
    let OwnedFourWheelPrepared { prepared: mut candidate, vehicle } =
        prepare_owned_four_wheel(resume, Game::default(), progress(), target, &floor()).unwrap();
    let ids = sop_core::city_identity::CityIds::new(&budget, 16).unwrap();
    let motion = sop_app::road_motion::NativeMotion::with_graph(Default::default(), &budget).unwrap();
    let city = sop_core::traffic::CityVehicle::from_restored_four_wheel(
        &budget, &ids, vehicle.car, vehicle.support, &vehicle.paint,
    ).unwrap();
    let id = city.id();
    let transfer = motion.reserve_control_return(city).map_err(|e| e.error).unwrap();
    let mut player = sop_app::road_player::NativePlayerVehicle::default();
    let look = sop_core::crowd::Look::SOURCE_SELF;
    // Refuse the actual transfer until the original Hatch pose is ready.
    let rejected = player.adopt_restored_four_wheel(
        &mut candidate.game, transfer, &motion, &floor(), look,
    ).unwrap_err();
    assert_eq!(rejected.error, sop_app::road_player::Error::Unready);
    assert!(!candidate.game.driving);
    assert_eq!(store.get_item(&persistence::key("auto")).unwrap().unwrap(), before);
    player.prepare_original(&mut candidate.game, &floor()).unwrap();
    player.adopt_restored_four_wheel(
        &mut candidate.game, rejected.transfer, &motion, &floor(), look,
    ).map_err(|e| e.error).unwrap();
    assert_eq!(player.city_id(), Some(id));
    assert!(candidate.had_car);
    assert!(candidate.game.driving, "source resume quick-seats");
    assert!(!candidate.game.boarding.active());
    assert!(
        !candidate
            .game
            .car
            .damage_state()
            .unwrap()
            .blows()
            .is_empty()
    );
    candidate.data = Arc::new(
        candidate
            .data
            .patched([SavePatch::set(&["payload"], json!("x".repeat(8192)))])
            .unwrap(),
    );
    let mut quota = FileStorage::open_with_limit(&root, before.len() + 1).unwrap();
    let error = write_auto(&mut quota, &candidate.data).unwrap_err();
    assert_eq!(error.kind(), Kind::Write);
    assert_eq!(
        store.get_item(&persistence::key("auto")).unwrap().unwrap(),
        before
    );
    assert_eq!(serde_json::to_value(&live_game).unwrap(), game_before);
    assert_eq!(live_progress.snapshot(), progress_before);
}
#[test]
fn missing_io_and_native_admission_errors_have_typed_kinds_without_message_matching() {
    let root = root();
    let mut store = FileStorage::open(&root).unwrap();
    assert_eq!(
        read(&root, HAND, &index(), "#a03f3f").err().unwrap().kind(),
        Kind::NoSave
    );
    store.set_item(&persistence::key(HAND), "{}").unwrap();
    assert_eq!(
        read(&root, HAND, &index(), "#a03f3f").err().unwrap().kind(),
        Kind::Unsupported
    );
    // A different original paint is legal for an owned vehicle. An
    // unknown type is ignored on resume, without mutating the selected slot.
    let unknown = capture(&game()).patched([
        SavePatch::set(&["car", "type"], json!("unlisted")),
    ]).unwrap();
    put(&mut store, HAND, &unknown);
    let foot = read(&root, HAND, &index(), "#ffffff").unwrap();
    assert!(foot.plan.car.is_none() && !foot.needs_constructor());
    assert_eq!(store.get_item(&persistence::key(HAND)).unwrap(), Some(persistence::encode(&unknown).unwrap()));
    // A recognized car with an unsupported attachment still fails admission.
    let unavailable = capture(&game()).patched([
        SavePatch::set(&["car", "box"], json!("#d70f64")),
    ]).unwrap();
    put(&mut store, HAND, &unavailable);
    assert_eq!(
        read(&root, HAND, &index(), "#ffffff").err().unwrap().kind(),
        Kind::Unsupported
    );
    put(&mut store, HAND, &capture(&game()));
    assert!(read(&root, HAND, &index(), "#ffffff").unwrap().needs_constructor());
    let not_directory = root.join("not-a-profile");
    std::fs::write(&not_directory, b"owned fixture").unwrap();
    assert_eq!(
        read(&not_directory, HAND, &index(), "#a03f3f")
            .err()
            .unwrap()
            .kind(),
        Kind::Read
    );
    let resume = read(&root, HAND, &index(), "#a03f3f").unwrap();
    let target = resume.target;
    assert_eq!(
        prepare(
            resume,
            Game::default(),
            progress(),
            target,
            &Floor {
                ready: false,
                blocked: false
            }
        )
        .err()
        .unwrap()
        .kind(),
        Kind::Unsupported
    );
}
