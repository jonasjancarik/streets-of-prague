use super::*;
use serde_json::{Value, json, value::RawValue};
use sop_app::persistence::{RawObject, SavePatch};
use sop_core::{damage::DentState, play::Ground};

// The host supplies the actual purchase action. Standalone save fixtures
// also compile this module without the HUD, bus doors or audio owners.
#[allow(dead_code)]
pub(crate) fn check_pid_purchase_roundtrip(
    buy: impl Fn(&mut sop_core::money::PidRide, &mut Progress, sop_core::money::TicketKind),
) {
    use sop_core::money::{PidRide, TICKETS};
    let root = root();
    for (i, kind) in TICKETS.into_iter().enumerate() {
        let mut foot = game();
        foot.driving = false;
        let mut p = progress();
        p.wallet.balance = 1000.;
        let mut pid = PidRide::default();
        assert!(!p.board_pid(&mut pid));
        buy(&mut pid, &mut p, kind);
        let held = p.wallet.held().unwrap();
        assert_eq!(held.minutes, kind.minutes);
        let slot = if i == 0 { "auto".to_owned() } else { format!("hand:{i}") };
        let mut session = Session::new(Some(root.clone()));
        let snapshot = Session::snapshot(2., &foot, &p, "#a03f3f", 7).unwrap();
        let write = session.begin(index(), snapshot, Some(slot.clone())).unwrap();
        assert!(write.base.is_none());
        let written = write.run();
        assert_eq!(written.result.as_ref().unwrap().field_value(&["ticket"]).unwrap(),
            Some(json!({"from": 43200, "minutes": kind.minutes as u32})));
        assert!(session.finish(written).0);
        let resume = restore::Resume::read(&root, &slot, &index()).unwrap();
        resume.qualify("#a03f3f").unwrap();
        let at = resume.target;
        let mut loaded = progress();
        resume.apply(&mut foot, &mut loaded, at, &Flat).unwrap();
        assert_eq!(loaded.wallet.balance, 1000. - kind.price);
        assert_eq!(loaded.wallet.held(), Some(held));
        loaded.clock.advance(kind.minutes * 60.);
        assert!(!loaded.observe_ticket());
        let snapshot = Session::snapshot(3., &foot, &loaded, "#a03f3f", 7).unwrap();
        let write = session.begin(index(), snapshot, Some(slot.clone())).unwrap();
        assert!(session.finish(write.run()).0);
        let expired = restore::Resume::read(&root, &slot, &index()).unwrap();
        assert!(expired.plan.held_ticket.is_none());
        assert_eq!(expired.plan.vitals.money, loaded.wallet.balance);
    }
}

#[test]
fn held_frame_save_preserves_the_original_ticket_until_simulation_expires_it() {
    use sop_core::money::{HeldTicket, PidRide, TICKET};
    let mut foot = game();
    foot.driving = false;
    let base = Arc::new(capture(&foot).patched([
        SavePatch::from_raw(&["ticket"], r#"{"from":43200,"minutes":30,"provider":"PID"}"#),
        SavePatch::set(&["opaque"], json!("preserve")),
    ]).unwrap());
    let mut p = progress();
    let plan = live::prepare_restore(&base, &index()).unwrap();
    p.wallet.set_held(plan.held_ticket);
    assert_eq!(p.wallet.held(), Some(HeldTicket { from: 43200., minutes: 30. }));
    let save = |p: &Progress| WriteJob {
        create_new: false,
        root: PathBuf::new(), index: index(), base: Some(base.clone()),
        base_car_key: None, constructor_choice: None,
        snapshot: Session::snapshot(2., &foot, p, "#a03f3f", 7).unwrap(),
        slot: "hand:1".into(),
    }.capture().unwrap();
    p.clock.advance(1800.);
    for _ in 0..4 { assert!(p.hud().ticket.is_none()); }
    assert_eq!(save(&p).field_value(&["ticket"]).unwrap(), base.field_value(&["ticket"]).unwrap());
    let mut pid = PidRide::default();
    assert!(!p.board_pid(&mut pid));
    let expired = save(&p);
    assert_eq!(expired.field_value(&["ticket"]).unwrap(), Some(Value::Null));
    assert_eq!(expired.field_value(&["opaque"]).unwrap(), Some(json!("preserve")));
    assert!(pid.buy(&mut p.wallet, p.clock.t, TICKET));
    p.ticket_capture = live::TicketCapture::Purchased;
    let purchased = save(&p);
    let restored = live::prepare_restore(&purchased, &index()).unwrap();
    assert_eq!(restored.held_ticket, p.wallet.held());
    assert_eq!(restored.vitals.money, p.wallet.balance);
}

#[test]
fn unwinding_worker_preserves_the_document_and_releases_manual_and_exit_writes() {
    let mut session = Session::new(Some(PathBuf::from("unused")));
    let prior = Arc::new(capture(&game()));
    session.base = Some(prior.clone());
    for slot in ["hand:9", "auto"] {
        let job = session.begin(index(),
            Session::snapshot(5., &game(), &progress(), "#a03f3f", 7).unwrap(),
            Some(slot.into())).unwrap();
        let receipt = job.run_with(|_| panic!("injected save adapter unwind"));
        assert_eq!(receipt.slot, slot);
        let (saved, retired) = session.finish(receipt);
        assert!(!saved && retired.is_none() && !session.busy());
        assert_eq!(session.completed, 0);
        assert!(Arc::ptr_eq(session.base.as_ref().unwrap(), &prior));
    }
}

#[test]
fn fresh_manual_save_never_overwrites_a_clock_collision_and_can_retry() {
    let dir = root();
    let mut store = FileStorage::open(&dir).unwrap();
    let mut session = Session::new(Some(dir.clone()));
    let snapshot = |at| Session::snapshot(at, &game(), &progress(), "#a03f3f", 7).unwrap();
    let first = session.begin(index(), snapshot(42.), None).unwrap();
    assert_eq!(first.slot, "hand:42");
    // A competing import finishes after the capture, before the worker.
    let key = persistence::key(&first.slot);
    store.insert_item(&key, "opaque future save").unwrap();
    let receipt = first.run();
    assert_eq!(receipt.result.as_ref().err().unwrap().downcast_ref::<std::io::Error>()
        .unwrap().kind(), std::io::ErrorKind::AlreadyExists);
    assert!(!session.finish(receipt).0);
    assert!(!session.busy() && session.base.is_none() && session.last_slot.is_none());
    assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 1);
    let next = session.begin(index(), snapshot(43.), None).unwrap();
    assert!(session.finish(next.run()).0);
    assert_eq!(session.last_slot.as_deref(), Some("hand:43"));
    let retry = session.begin(index(), snapshot(43.), None).unwrap();
    assert!(!session.finish(retry.run()).0);
    assert_eq!(session.completed, 1);
    assert_eq!(store.get_item(&key).unwrap().as_deref(), Some("opaque future save"));
    assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 2);
}

#[test]
fn storage_exhaustion_preserves_last_successful_write_and_allows_retry() {
    use std::io::ErrorKind;
    let mut session = Session::new(Some(PathBuf::from("unused")));
    let prior = Arc::new(capture(&game()));
    session.base = Some(prior.clone());
    session.last_slot = Some("hand:7".into());
    session.completed = 1;
    for (kind, message) in [
        (ErrorKind::StorageFull, "STORAGE FULL   F5 RETRY"),
        (ErrorKind::QuotaExceeded, "STORAGE FULL   F5 RETRY"),
        (ErrorKind::PermissionDenied, "SAVE FAILED   F5 RETRY"),
    ] {
        let job = session.begin(
            index(),
            Session::snapshot(5., &game(), &progress(), "#a03f3f", 7).unwrap(),
            Some("hand:1".into()),
        ).unwrap();
        let failed = Written {
            slot: job.slot,
            car_key: None,
            result: Err(anyhow::Error::new(std::io::Error::from(kind)).context("save staging")),
        };
        let (saved, retired) = session.finish(failed);
        assert!(!saved && retired.is_none() && !session.busy());
        assert_eq!(session.message, message);
        assert_eq!(session.completed, 1);
        assert_eq!(session.last_slot.as_deref(), Some("hand:7"));
        assert!(Arc::ptr_eq(session.base.as_ref().unwrap(), &prior));
    }
}

pub(super) fn index() -> Arc<MapIndex> {
    let mut index = MapIndex::decode(include_bytes!(
        "../../../../tests/fixtures/ujezd/index.json"
    ))
    .unwrap();
    index.bbox_wgs84 = Some([14.3985, 50.0765, 14.4155, 50.0865]);
    Arc::new(index)
}
fn fixture() -> Value {
    serde_json::from_slice(include_bytes!(
        "../../../../tests/fixtures/saved-damage.json"
    ))
    .unwrap()
}
pub(super) fn progress() -> Progress {
    let mut p = Progress::new(
        sop_core::clock::PragueTime {
            day: 0,
            seconds: 43200.,
        },
        110.,
    )
    .unwrap();
    p.weather.set(sop_core::weather::Kind::Clear, true);
    p
}
pub(super) fn game() -> Game {
    let mut game = Game::default();
    game.driving = true;
    game.car.damage = 0.;
    game
}
#[test]
fn funicular_attachment_keeps_source_base_anchor_capture_without_transport_fields(){
    let mut live=game();live.driving=false;live.walker.x= -4440.3661892604305;live.walker.y=2561.0012264431566;live.walker.perch=1.2;
    let before=serde_json::to_value(&live).unwrap();
    let snapshot=Session::snapshot(2.,&live,&progress(),"#a03f3f",7).unwrap().with_funicular_anchor([-4441.99,2561.]).unwrap();
    assert_eq!([snapshot.pose.east,snapshot.pose.north],[-4441.99,2561.]);assert!(snapshot.car.is_none());
    let saved=WriteJob{create_new: false,root:PathBuf::new(),index:index(),base:None,base_car_key:None,constructor_choice:None,snapshot,slot:"hand:1".into()}.capture().unwrap();
    assert_eq!(saved.field_value(&["car"]).unwrap(),Some(json!(null)));
    for field in ["funicular","rider","perch","standing"]{assert!(saved.field_raw(&[field]).unwrap().is_none());}
    assert_eq!(serde_json::to_value(&live).unwrap(),before,"capture does not move the real rider");
    assert!(Session::snapshot(2.,&game(),&progress(),"#a03f3f",7).unwrap().with_funicular_anchor([1.,2.]).is_err());
    assert!(Session::snapshot(2.,&live,&progress(),"#a03f3f",7).unwrap().with_funicular_anchor([f64::NAN,2.]).is_err());
}
pub(super) fn root() -> PathBuf {
    static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let scope = NEXT
        .try_update(
            std::sync::atomic::Ordering::Relaxed,
            std::sync::atomic::Ordering::Relaxed,
            |v| v.checked_add(1),
        )
        .expect("save fixture scope exhausted");
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .ancestors()
        .nth(3)
        .unwrap()
        .join(".codex-attachments")
        .join(format!(
            "damaged-save-{}-{}-{}",
            std::process::id(),
            scope,
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ))
}
pub(super) fn capture(game: &Game) -> SaveData {
    WriteJob {
        create_new: false,
        root: PathBuf::new(),
        index: index(),
        base: None,
        base_car_key: None,
        constructor_choice:None,
        snapshot: Session::snapshot(1., game, &progress(), "#a03f3f", 7).unwrap(),
        slot: "hand:1".into(),
    }
    .capture()
    .unwrap()
}
fn with_blows(game: &Game, raw: &str) -> SaveData {
    capture(game)
        .patched([SavePatch::from_raw(&["car", "blows"], raw)])
        .unwrap()
}
fn array(data: &SaveData) -> Vec<Box<RawValue>> {
    serde_json::from_str(data.field_raw(&["car", "blows"]).unwrap().unwrap().get()).unwrap()
}
fn check_blows(actual: &SaveData, expected: &str) {
    let actual = array(actual);
    let expected: Vec<Box<RawValue>> = serde_json::from_str(expected).unwrap();
    assert_eq!(actual.len(), expected.len());
    for (a, e) in actual.iter().zip(expected.iter()) {
        let a = RawObject::parse(a).unwrap();
        let e = RawObject::parse(e).unwrap();
        for key in ["x", "y", "z", "dx", "dy", "dz", "depth", "r"] {
            let a: f64 = serde_json::from_str(a.get(key).unwrap().get()).unwrap();
            let e: f64 = serde_json::from_str(e.get(key).unwrap().get()).unwrap();
            assert!((a - e).abs() < 2e-12, "{key}: {a} != {e}");
        }
        for key in ["origin", "opaque"] {
            assert_eq!(a.get(key).map(RawValue::get), e.get(key).map(RawValue::get));
        }
    }
    assert!(
        serde_json::to_string(&actual)
            .unwrap()
            .contains(r#"\ud800"#)
    );
}
#[test]
fn damaged_hatch_manual_file_resume_keeps_real_dents_lamps_and_opaque_source_fields() {
    let f = fixture();
    let mut game = game();
    let data = with_blows(&game, f["legacy_raw"].as_str().unwrap())
        .patched([
            SavePatch::set(&["car", "broken"], json!(7)),
            SavePatch::from_raw(&["car", "note"], r#"{"text":"\udfff"}"#),
            SavePatch::from_raw(&["rep"], r#"{"unimplemented":{"text":"\ud800"}}"#),
        ])
        .unwrap();
    let root = root();
    let mut store = FileStorage::open(&root).unwrap();
    assert!(
        restore::Resume::read_optional(&root, "hand:1", &index())
            .unwrap()
            .is_none()
    );
    store
        .set_item(
            &persistence::key("hand:1"),
            &persistence::encode(&data).unwrap(),
        )
        .unwrap();
    let mut resume = restore::Resume::read(&root, "hand:1", &index()).unwrap();
    resume.qualify("#a03f3f").unwrap();
    let target = resume.target;
    let saved_clock = resume.plan.clock_t;
    let elapsed = game.elapsed;
    let graph = sop_core::network::DriveGraph::default();
    resume.resolve_constructor(&mut sop_core::random::SessionRandom::default(), graph.budget()).unwrap();
    let ids = sop_core::city_identity::CityIds::new(graph.budget(), 16).unwrap();
    let motion = sop_app::road_motion::NativeMotion::with_graph(
        Default::default(),
        &sop_core::network::GraphBudget::new(Default::default()),
    ).unwrap();
    let mut player = sop_app::road_player::NativePlayerVehicle::default();
    player.prepare_original(&mut game, &Flat).unwrap();
    let load::OwnedFourWheelPrepared { prepared, vehicle } =
        load::prepare_owned_four_wheel(resume, game, progress(), target, &Flat).unwrap();
    let mut game = prepared.game;
    let p = prepared.progress;
    assert!(!game.driving);
    let city = sop_core::traffic::CityVehicle::from_restored_four_wheel(
        graph.budget(), &ids, vehicle.car, vehicle.support, &vehicle.paint,
    ).unwrap();
    let id = city.id();
    let transfer = motion.reserve_control_return(city).map_err(|e| e.error).unwrap();
    player.adopt_restored_four_wheel(
        &mut game, transfer, &motion, &Flat, sop_core::crowd::Look::SOURCE_SELF,
    ).map_err(|e| e.error).unwrap();
    assert_eq!(player.city_id(), Some(id));
    assert!(game.driving, "source cold resume quick-seats immediately");
    assert!(!game.boarding.active());
    assert_eq!(game.elapsed, elapsed);
    assert_eq!(p.clock.t, saved_clock);
    assert_eq!(game.car.damage_state().unwrap().broken(), 7);
    assert_eq!(game.car.damage_state().unwrap().version(), 1);
    assert_eq!(game.car.damage_state().unwrap().blows().len(), 8);
    assert_eq!(game.car.damage_state().unwrap().blows()[0].depth, 0.);
    let mut session = Session::new(Some(root.clone()));
    session.install_restored_choice(prepared.data, Some(7), prepared.constructor_choice).unwrap();
    let write = session
        .begin(
            index(),
            Session::snapshot_owned_four_wheel(2., &game, &p, four_wheel::Descriptor {
                key: 7, class: FourWheelClass::Hatch, paint: &vehicle.paint,
            }).unwrap(),
            Some("hand:1".into()),
        )
        .unwrap()
        .run();
    assert!(write.result.is_ok());
    assert!(session.finish(write).0);
    let raw = store
        .get_item(&persistence::key("hand:1"))
        .unwrap()
        .unwrap();
    let saved = persistence::decode(&raw).unwrap();
    check_blows(&saved, f["normalized_raw"].as_str().unwrap());
    assert_eq!(
        saved.field_raw(&["rep"]).unwrap().unwrap().get(),
        data.field_raw(&["rep"]).unwrap().unwrap().get()
    );
    assert_eq!(
        saved.field_raw(&["car", "note"]).unwrap().unwrap().get(),
        r#"{"text":"\udfff"}"#
    );
    assert_eq!(
        saved.field_value(&["car", "broken"]).unwrap(),
        Some(json!(7))
    );
    // Source Car.ram is undefined until the accessory is installed. The
    // ordinary owned Hatch must omit it when serialized by JSON.stringify.
    assert!(!game.car.damage_state().unwrap().ram());
    assert!(saved.field_raw(&["car", "ram"]).unwrap().is_none());
    assert!(restore::Resume::read(&root, "hand:1", &index()).is_ok());

    // Intervening Foot autosaves must stay car-free. Only the exact prior
    // lifetime can reclaim its metadata, even if another car looks identical.
    let foot = Game::default();
    assert!(!foot.driving);
    for key in [7, 8] {
        for at in [3., 4.] {
            let snapshot = Session::snapshot(at, &foot, &p, "#a03f3f", 0).unwrap();
            let write = session.begin(index(), snapshot, Some("auto".into())).unwrap().run();
            assert!(session.finish(write).0);
            assert_eq!(session.source_data().unwrap().field_value(&["car"]).unwrap(), Some(json!(null)));
        }
        let snapshot = Session::snapshot_owned_four_wheel(5., &game, &p, four_wheel::Descriptor {
            key, class: FourWheelClass::Hatch, paint: &vehicle.paint,
        }).unwrap();
        let write = session.begin(index(), snapshot, Some("hand:2".into())).unwrap().run();
        assert!(session.finish(write).0);
        let record = session.source_data().unwrap();
        if key == 7 {
            check_blows(record, f["normalized_raw"].as_str().unwrap());
            assert!(record.field_raw(&["car", "note"]).unwrap().is_some());
        } else {
            assert!(record.field_raw(&["car", "note"]).unwrap().is_none());
            assert!(array(record).iter().all(|raw| {
                let blow = RawObject::parse(raw).unwrap();
                blow.get("origin").is_none() && blow.get("opaque").is_none()
            }));
        }
    }
}
#[test]
fn actual_source_nearest_merge_at_eight_retains_correct_surviving_opaque_objects() {
    let f = fixture();
    let mut game = game();
    let base = with_blows(&game, f["before_raw"].as_str().unwrap());
    game.car
        .restore_dents(damage::read(&base).unwrap())
        .unwrap();
    let n = &f["next"];
    game.car
        .dent_at(
            n[0].as_f64().unwrap(),
            n[1].as_f64().unwrap(),
            n[2].as_f64().unwrap(),
            None,
        )
        .unwrap();
    assert_eq!(
        game.car.damage, 0.,
        "real dent can coexist with zero scalar damage"
    );
    let root = root();
    let mut session = Session::new(Some(root));
    session.install_restored(Arc::new(base), Some(7)).unwrap();
    let job = session
        .begin(
            index(),
            Session::snapshot(3., &game, &progress(), "#a03f3f", 7).unwrap(),
            Some("hand:1".into()),
        )
        .unwrap();
    let saved = job.capture().unwrap();
    check_blows(&saved, f["after_raw"].as_str().unwrap());
    assert_eq!(array(&saved).len(), 8);
    // A fresh actual vehicle has no inherited opaque objects/provenance.
    let fresh = capture(&game);
    assert!(
        !fresh
            .field_raw(&["car", "blows"])
            .unwrap()
            .unwrap()
            .get()
            .contains("origin")
    );
    let before: Vec<Box<RawValue>> =
        serde_json::from_str(f["before_raw"].as_str().unwrap()).unwrap();
    let mut next_game = Game::default();
    next_game.driving = true;
    let small = with_blows(&next_game, &serde_json::to_string(&before[..2]).unwrap());
    next_game
        .car
        .restore_dents(damage::read(&small).unwrap())
        .unwrap();
    next_game.car.dent_at(1.75, -0.8, 0.6, None).unwrap();
    let appended = WriteJob {
        create_new: false,
        root: PathBuf::new(),
        index: index(),
        base: Some(Arc::new(small)),
        base_car_key: Some(7),
        constructor_choice:None,
        snapshot: Session::snapshot(4., &next_game, &progress(), "#a03f3f", 7).unwrap(),
        slot: "hand:1".into(),
    }
    .capture()
    .unwrap();
    let records = array(&appended);
    assert_eq!(records.len(), 3);
    assert!(
        RawObject::parse(&records[0])
            .unwrap()
            .get("origin")
            .is_some()
    );
    assert!(
        RawObject::parse(&records[2])
            .unwrap()
            .get("origin")
            .is_none(),
        "new source object inherits no old metadata"
    );
}
#[test]
fn source_transient_roll_and_bridge_are_omitted_while_failed_capture_preserves_last_good_slot() {
    let mut game = game();
    let mut wire = serde_json::to_value(&game.car).unwrap();
    wire["bridge"] = json!({"overboard":{"level":1,"z":10.,"down":true}});
    let profile = sop_core::vehicle::profile(FourWheelClass::Hatch, None).unwrap();
    wire["rollover"] = serde_json::to_value(
        sop_core::rollover::Rollover::lying(&profile, std::f64::consts::PI)
            .unwrap()
            .snapshot(),
    )
    .unwrap();
    game.car = serde_json::from_value(wire).unwrap();
    assert!(Session::snapshot(1., &game, &progress(), "#a03f3f", 7).is_ok());
    let data = capture(&game);
    for field in ["rollover", "roll", "pitch", "bridge", "physical"] {
        assert!(data.field_raw(&["car", field]).unwrap().is_none());
    }
    let root = root();
    let mut session = Session::new(Some(root.clone()));
    let first = session
        .begin(
            index(),
            Session::snapshot(4., &game, &progress(), "#a03f3f", 7).unwrap(),
            Some("hand:1".into()),
        )
        .unwrap()
        .run();
    assert!(session.finish(first).0);
    let store = FileStorage::open(&root).unwrap();
    let before = store
        .get_item(&persistence::key("hand:1"))
        .unwrap()
        .unwrap();
    game.car.damage = f64::NAN;
    let bad = session
        .begin(
            index(),
            Session::snapshot(5., &game, &progress(), "#a03f3f", 7).unwrap(),
            Some("hand:1".into()),
        )
        .unwrap()
        .run();
    assert!(bad.result.is_err());
    assert!(!session.finish(bad).0);
    assert_eq!(
        store
            .get_item(&persistence::key("hand:1"))
            .unwrap()
            .unwrap(),
        before
    );
    assert!(!session.busy());
}
#[test]
fn legacy_crush_replays_source_dents_once_and_preserves_the_document() {
    // src/car.ts Car.uncrush called directly on each TYPES outline. No
    // constructor choice or RNG is needed to reconstruct the six positions.
    let original = capture(&game());
    let make = |kind: &str, values: [f64;6]| {
        original.patched([SavePatch::set(&["car"],json!({
            "type":kind,"paint":"#a03f3f","variant":null,"damage":8.5,
            "broken":if matches!(kind,"bike"|"moto"){0}else{5},
            "crush":values,"extension":{"other":77}
        }))]).unwrap()
    };
    for (kind,l,w) in [
        ("hatch",3.9,1.75),("sedan",4.6,1.82),("coupe",4.48,1.94),
        ("estate",4.7,1.82),("suv",4.65,1.88),("van",5.2,2.),
        ("taxi",4.6,1.82),("pickup",5.9,2.03),("police",4.7,1.84),
        ("truck",8.,2.5),("artic",16.5,2.55),("bus",12.,2.55),
        ("minibus",7.5,2.2),("fire",8.5,2.5),("ambulance",6.,2.1),("garbage",9.6,2.5)
    ] {
        let data=make(kind,[1.,2.,3.,4.,5.,6.]);
        let before=persistence::encode(&data).unwrap();
        let state=damage::read(&data).unwrap();
        assert_eq!((state.version(),state.broken(),state.blows().len()),(6,5,6),"{kind}");
        for (b,(x,z)) in state.blows().iter().zip([(l/2.,-w*0.3),(l/2.,w*0.3),(-l/2.,-w*0.3),
            (-l/2.,w*0.3),(0.,-w/2.),(0.,w/2.)]) {
            assert!((b.x-x).abs()<1e-12 && (b.z-z).abs()<1e-12,"{kind}");
        }
        let next=damage::patch(data.clone(),&state).unwrap();
        assert_eq!(next.field_value(&["car","extension","other"]).unwrap(),Some(json!(77)));
        assert_eq!(persistence::encode(&data).unwrap(),before);
        let restored=damage::read(&next).unwrap();
        assert_eq!(restored.version(),1);
        assert_eq!(restored.blows(),state.blows());
    }
    for kind in ["bike","moto"] {
        assert!(damage::read(&make(kind,[1.;6])).unwrap().undamaged());
    }
    let old=make("hatch",[1.,4.,0.,-1.,0.012,2.]);
    let dents=damage::read(&old).unwrap();
    assert_eq!(dents.version(),3);
    for (b,(depth,radius)) in dents.blows().iter().zip([
        (0.16,0.8230832447240535),(0.39230042390705533,1.3733065156886353),(0.3,0.78)
    ]) {
        assert!((b.depth-depth).abs()<2e-12 && (b.r-radius).abs()<2e-12);
    }
    let explicit=old.patched([SavePatch::set(&["car","blows"],json!([]))]).unwrap();
    assert!(damage::read(&explicit).unwrap().blows().is_empty());
    assert!(damage::read(&make("unknown",[1.;6])).is_err());
}
#[test]
fn unsupported_ram_and_malformed_geometry_do_not_mutate_the_original_save() {
    let game = game();
    let root = root();
    let mut store = FileStorage::open(&root).unwrap();
    assert!(
        capture(&game)
            .patched([SavePatch::from_raw(
                &["car", "blows"],
                r#"[{"x":0,"y":null,"z":0,"dx":1,"dy":0,"dz":0,"depth":0.2,"r":0.3}]"#
            )])
            .is_err(),
        "source rejects null optional numeric fields before resume"
    );
    for data in [
        capture(&game)
            .patched([SavePatch::set(&["car", "ram"], json!(true))])
            .unwrap(),
        with_blows(
            &game,
            r#"[{"x":0,"y":0.5,"z":0,"dx":1,"dy":0,"dz":0,"depth":0.2,"r":-1}]"#,
        ),
    ] {
        let encoded = persistence::encode(&data).unwrap();
        store
            .set_item(&persistence::key("hand:1"), &encoded)
            .unwrap();
        assert!(restore::Resume::read(&root, "hand:1", &index()).is_err());
        assert_eq!(
            store
                .get_item(&persistence::key("hand:1"))
                .unwrap()
                .unwrap(),
            encoded
        );
    }
    assert!(
        DentState::from_saved(Some(&[sop_core::damage::Blow::default(); 9]), 0, false).is_err()
    );
}
struct Flat;
#[test]
fn supported_police_heat_is_owned_opt_in_and_new_capture_keeps_source_schema() {
    let data=capture(&game()).patched([
        SavePatch::from_raw(&["heat"],"2.5"),
        SavePatch::from_raw(&["car"],"null"),
    ]).unwrap();
    let original=persistence::encode(&data).unwrap();
    let old=restore::Resume::from_data(Arc::new(data.clone()),&index()).unwrap();
    assert!(old.qualify("#a03f3f").is_err());
    let resume=restore::Resume::from_data(Arc::new(data.clone()),&index()).unwrap().with_police(true);
    resume.qualify("#a03f3f").unwrap();assert_eq!(resume.police_heat(),2.5);
    let snapshot=Session::snapshot(2.,&game(),&progress(),"#a03f3f",7).unwrap().with_police_heat(1.25).unwrap();
    let saved=WriteJob{create_new: false,root:PathBuf::new(),index:index(),base:Some(Arc::new(data.clone())),base_car_key:None,constructor_choice:None,snapshot,slot:"hand:2".into()}.capture().unwrap();
    assert_eq!(saved.field_value(&["heat"]).unwrap(),Some(json!(1.25)));
    assert!(saved.field_raw(&["confiscated"]).unwrap().is_none());
    assert_eq!(persistence::encode(&data).unwrap(),original);
    for raw in ["4","8.999"]{let data=data.patched([SavePatch::from_raw(&["heat"],raw)]).unwrap();restore::Resume::from_data(Arc::new(data),&index()).unwrap().with_police(true).qualify("#a03f3f").unwrap();}
    for raw in ["9","25"]{let data=data.patched([SavePatch::from_raw(&["heat"],raw)]).unwrap();assert!(restore::Resume::from_data(Arc::new(data),&index()).unwrap().with_police(true).qualify("#a03f3f").is_err());}
    #[cfg(feature="rapier-physics")]
    for (raw, heat) in [("9",9.),("15.999",15.999),("16",16.),("25",25.),("40",40.),("40.001",40.),("-0.001",0.)] {
        // save.ts accepts finite numbers. main.ts clamps heat on resume only.
        let d = data.patched([SavePatch::from_raw(&["heat"],raw)]).unwrap();
        let original = persistence::encode(&d).unwrap();
        let r = restore::Resume::from_data(Arc::new(d.clone()),&index()).unwrap()
            .with_police(true).with_r2_police(true);
        r.qualify("#a03f3f").unwrap();
        assert_eq!(r.police_heat(), heat);
        let target = r.target;
        let exact = r.apply(&mut Game::default(), &mut progress(), target, &Flat).unwrap();
        assert_eq!(persistence::encode(&exact).unwrap(), original);
        assert_eq!(persistence::encode(&d).unwrap(), original);
        let without_police = restore::Resume::from_data(Arc::new(d),&index()).unwrap().with_r2_police(true);
        assert_eq!(without_police.qualify("#a03f3f").is_ok(), heat == 0., "R2 does not invent police opt-in");
    }
    for invalid in [-0.001, 40.001, f64::NAN, f64::INFINITY] {
        assert!(Session::snapshot(2.,&game(),&progress(),"#a03f3f",7).unwrap()
            .with_police_heat(invalid).is_err(), "new captures require actual in-range heat");
    }
}
#[test]
fn all_weather_source_modes_and_new_capture_preserve_opaque_siblings(){
    for kind in ["clear","cloudy","rain","storm","mist","snow"]{for fixed in [true,false]{
        let data=capture(&game()).patched([
            SavePatch::from_raw(&["car"],"null"),
            SavePatch::from_raw(&["weather"],&format!(r#"{{"kind":"{kind}","fixed":{fixed},"note":{{"text":"\udfff"}}}}"#)),
        ]).unwrap();
        let raw=persistence::encode(&data).unwrap();
        let resume=restore::Resume::from_data(Arc::new(data.clone()),&index()).unwrap();
        resume.qualify("#a03f3f").unwrap();assert_eq!(resume.weather_requires_picture(),!fixed||kind!="clear");let target=resume.target;let mut actual_game=Game::default();let mut actual_progress=progress();
        let exact=resume.apply(&mut actual_game,&mut actual_progress,target,&Flat).unwrap();
        assert_eq!(persistence::encode(&exact).unwrap(),raw,"load auto input stays exact");
        let expected=sop_core::weather::Kind::parse(kind).unwrap();
        assert_eq!(actual_progress.weather.kind(),if fixed{expected}else{expected.automatic()});assert_eq!(actual_progress.weather.fixed,fixed);
        if kind=="snow"{assert_eq!(actual_progress.weather.conditions().cover,1.);}
        if kind=="rain"{assert_eq!(actual_progress.weather.conditions().wet,1.);}
        actual_progress.weather.set(sop_core::weather::Kind::Cloudy,false);
        let saved=WriteJob{create_new: false,root:PathBuf::new(),index:index(),base:Some(exact),base_car_key:None,constructor_choice:None,snapshot:Session::snapshot(2.,&actual_game,&actual_progress,"#a03f3f",7).unwrap(),slot:"hand:1".into()}.capture().unwrap();
        assert_eq!(saved.field_value(&["weather","kind"]).unwrap(),Some(json!("cloudy")));
        assert_eq!(saved.field_raw(&["weather","note"]).unwrap().unwrap().get(),r#"{"text":"\udfff"}"#);
    }
    }
}

impl Ground for Flat {
    fn height(&self, _: f64, _: f64) -> f64 {
        0.
    }
    fn solid(&self, _: f64, _: f64) -> bool {
        false
    }
}

#[test]
fn unrecognized_saved_type_restores_on_foot_without_car_state() {
    for kind in [r#""future-unsupported""#, r#""constructor""#, r#""\ud800""#] {
        let data = Arc::new(capture(&game()).patched([
            SavePatch::from_raw(&["car", "type"], kind),
            SavePatch::from_raw(&["car", "radio"], "2"),
            SavePatch::from_raw(&["money"], "347.8"),
            SavePatch::from_raw(&["heat"], "0"),
        ]).unwrap());
        let original = persistence::encode(&data).unwrap();
        assert!(live::prepare_restore(&data, &index()).unwrap().car.is_some());
        let resume = restore::Resume::from_data(data.clone(), &index()).unwrap();
        resume.qualify("#a03f3f").unwrap();
        assert!(resume.plan.car.is_none() && !resume.is_cycle() && !resume.is_owned_four_wheel());
        let foot = resume.target;
        let mut old = game();
        old.walker.h = 1.25;
        let prepared = load::prepare(resume, old, progress(), foot, &Flat).unwrap();
        assert!(!prepared.had_car && !prepared.game.driving);
        assert_eq!(prepared.remembered_station, radio::Remembered::Missing);
        assert_eq!(prepared.game.walker.h, 1.25);
        assert_eq!([prepared.game.walker.x, prepared.game.walker.y], foot);
        assert_eq!(prepared.progress.wallet.balance, 347.);
        assert!(Arc::ptr_eq(&data, &prepared.data));
        assert_eq!(persistence::encode(&prepared.data).unwrap(), original);
    }
}

#[test]
fn burnt_controlled_car_captures_walker_without_releasing_the_body() {
    let mut live = game();
    let base = Arc::new(capture(&live));
    live.walker.x = -4440.;
    live.walker.y = 2561.;
    live.walker.h = 1.75;
    live.car.burnt = Some(true);
    assert!(!Session::captures_car(&live));
    let snapshot = Session::snapshot(2., &live, &progress(), "#a03f3f", 7).unwrap();
    assert!(snapshot.car.is_none());
    assert_eq!([snapshot.pose.east, snapshot.pose.north, snapshot.pose.heading], [-4440., 2561., 1.75]);
    let saved = WriteJob {
        create_new: false, root: PathBuf::new(), index: index(), base: Some(base.clone()),
        base_car_key: Some(7), constructor_choice: None, snapshot, slot: "auto".into(),
    }.capture().unwrap();
    assert_eq!(saved.field_value(&["car"]).unwrap(), Some(Value::Null));
    assert_ne!(base.field_value(&["car"]).unwrap(), Some(Value::Null));
    assert!(live.driving && live.car.burnt == Some(true));
}
