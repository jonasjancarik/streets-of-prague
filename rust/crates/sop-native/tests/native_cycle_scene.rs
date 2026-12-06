//! Cold CPU transaction only. Real local source assets, no window/device/network.
#![allow(dead_code, unused_imports)]
#[allow(dead_code)]
#[path="../src/native_avatar_donor_data.rs"]
mod native_avatar_donor_data;
#[path = "../src/native_bag_placement.rs"]
mod native_bag_placement;
#[path = "../src/native_crowd.rs"]
mod native_crowd;
#[path = "../src/native_cycle_scene.rs"]
mod native_cycle_scene;
#[path = "../src/native_cycle_view.rs"]
mod native_cycle_view;
#[path = "../src/native_motion.rs"]
mod native_motion;
#[path = "../src/native_motion_bridge.rs"]
mod native_motion_bridge;
#[allow(dead_code)]
#[path = "../src/native_people_view.rs"]
mod native_people_view;
#[path = "../src/native_player_vehicle.rs"]
mod native_player_vehicle;
#[path = "../src/native_traffic.rs"]
mod native_traffic;
#[path = "../src/presentation.rs"]
mod presentation;
#[path = "../src/saves.rs"]
mod saves;
use native_cycle_scene::{Inputs, Ready};
use sop_app::{
    mvp::Mvp,
    persistence::{self, FileStorage, SavePatch, Storage},
    progress::Progress,
};
use sop_core::{
    city_identity::CityIds,
    driving::{Car, CourierColour, cycle::bags::BagColour, VehicleKind},
    network::{GraphBudget, GraphLimits},
    play::{Game, Ground},
    two_wheel::Kind,
};
use sop_world::AssetSource;
use std::{
    path::PathBuf,
    sync::{Arc, OnceLock},
};
struct Local(PathBuf);
impl AssetSource for Local {
    async fn read(&self, path: &str) -> anyhow::Result<Vec<u8>> {
        sop_world::validate_path(path)?;
        Ok(std::fs::read(self.0.join(path))?)
    }
    async fn read_optional(&self, path: &str) -> anyhow::Result<Option<Vec<u8>>> {
        sop_world::validate_path(path)?;
        match std::fs::read(self.0.join(path)) {
            Ok(v) => Ok(Some(v)),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
            Err(e) => Err(e.into()),
        }
    }
}
struct Resources {
    mvp: Mvp,
    cycles: Arc<native_cycle_view::CycleAssets>,
}
fn resources() -> &'static Resources {
    static SOURCE: OnceLock<Resources> = OnceLock::new();
    SOURCE.get_or_init(|| {
        let public = std::env::var_os("SOP_NATIVE_PUBLIC_ROOT").map(PathBuf::from).unwrap_or_else(||PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../public"));
        let rt = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .unwrap();
        let (mvp, seed) = rt
            .block_on(sop_app::mvp::load_streamed(
                &Local(public.join("data/ujezd_now")),
                &Local(public.clone()),
                [2.7, -184.],
            ))
            .unwrap();
        drop(seed);
        let cycles = native_cycle_view::CycleAssets::prepare(
            &mvp.avatar,
            &std::fs::read(public.join("figures.glb")).unwrap(),
        )
        .unwrap();
        Resources { mvp, cycles }
    })
}
fn ready() -> Ready {
    Ready {
        cycles: native_cycle_view::Ready {
            frames: true,
            simple: true,
            bags: true,
            detailed: true,
        },
        hatch: true,
        self_avatar: true,
    }
}
fn progress() -> Progress {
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
fn data(kind: Kind, courier: Option<BagColour>) -> (PathBuf, Arc<persistence::SaveData>, String) {
    let r = resources();
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../../.codex-attachments")
        .join(format!(
            "cycle-scene-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
    let mut game = Game::default();
    game.driving = true;
    game.car = Car::from_two_wheel(kind, -1., -160., 0.7).unwrap();
    game.car.damage = 19.25;
    game.car.courier = courier;
    let snapshot = saves::Session::snapshot_cycle(
        1.,
        &game,
        &progress(),
        saves::cycle::Descriptor {
            key: 9,
            paint: "#12AbEF",
        },
    )
    .unwrap();
    let mut session = saves::Session::new(Some(root.clone()));
    let raw = session
        .begin(r.mvp.world.index.clone(), snapshot, Some("hand:1".into()))
        .unwrap()
        .run()
        .result
        .unwrap();
    let raw = Arc::new(
        raw.patched([
            SavePatch::from_raw(&["rep"], r#"{"future":"\ud800"}"#),
            SavePatch::from_raw(&["car", "metadata"], r#"{"future":"\udfff"}"#),
        ])
        .unwrap(),
    );
    let mut store = FileStorage::open(&root).unwrap();
    store
        .set_item(
            &persistence::key("hand:1"),
            &persistence::encode(&raw).unwrap(),
        )
        .unwrap();
    let old_auto = raw
        .patched([SavePatch::set(&["car"], serde_json::Value::Null)])
        .unwrap();
    let old_auto = persistence::encode(&old_auto).unwrap();
    store
        .set_item(&persistence::key("auto"), &old_auto)
        .unwrap();
    (root, raw, old_auto)
}
fn resume(root: &std::path::Path) -> saves::restore::Resume {
    saves::restore::Resume::read(root, "hand:1", &resources().mvp.world.index).unwrap()
}

#[test]
fn startup_omission_restores_actual_cycle_without_retired_pose_or_original_queries() {
    struct Absent;
    impl Ground for Absent {
        fn ready(&self, _: f64, _: f64) -> bool { false }
        fn height(&self, _: f64, _: f64) -> f64 { panic!("omitted Original ground queried") }
        fn solid(&self, _: f64, _: f64) -> bool { panic!("omitted Original collision queried") }
    }
    let r = resources();
    let (root, raw, _) = data(Kind::Bike, None);
    let budget = GraphBudget::new(GraphLimits::default());
    let ids = CityIds::new(&budget, 1024).unwrap();
    let before = ids.available();
    let mut game = Game::default();
    let owner = native_player_vehicle::NativePlayerVehicle::from_source_startup(
        &mut game, Car::new(-1., -160., 0.7), [-1., -160.], r.mvp.world.as_ref(),
    ).unwrap();
    assert!(owner.original_omitted() && !owner.original_present());
    assert!(owner.retired_original_pose().is_none());
    let foot_frame = presentation::BodyContext::from_owner(&game, &owner, None, None).unwrap()
        .extract(r.mvp.world.as_ref(), false).unwrap();
    assert!(!foot_frame.frame.actors[1].visible);
    assert_eq!(foot_frame.frame.actors[1].transform.origin, foot_frame.frame.actors[0].transform.origin);
    assert_eq!(foot_frame.frame.actors[1].transform.axes, foot_frame.frame.actors[0].transform.axes);
    let resumed = resume(&root);
    let foot = resumed.target;
    let candidate = native_cycle_scene::prepare_with_original(
        resumed, game, progress(), foot,
        Inputs { mvp: &r.mvp, cycles: &r.cycles, ground: r.mvp.world.as_ref(), original_ground: &Absent, ready: ready() },
        &budget, &ids, owner, native_motion::MotionStorage::graph(&sop_core::network::GraphBudget::new(Default::default()),Default::default()).unwrap()).unwrap();
    assert!(candidate.player.original_omitted());
    assert!(candidate.original_transform.is_none());
    assert!(candidate.player.body(&candidate.prepared.game, native_motion::Key::Foreground).is_none());
    assert!(!candidate.bodies.frame.actors[1].visible);
    assert_eq!(candidate.bodies.cycle.unwrap().id, candidate.city_id);
    assert_eq!(ids.available(), before - 1);
    assert_eq!(persistence::encode(&candidate.prepared.data).unwrap(), persistence::encode(&raw).unwrap());
    drop(candidate);
    assert_eq!(ids.available(), before);
}
#[test]
fn both_source_cycles_prepare_one_reserved_owned_candidate_before_exact_auto_write() {
    let r = resources();
    for (kind,courier) in [Kind::Bike,Kind::Moto].into_iter().flat_map(|k|[None,Some(CourierColour::Pink.into()),Some(CourierColour::Green.into()),Some(CourierColour::Blue.into()),Some(BagColour::Parcel)].map(move|c|(k,c))){
        let (root, raw, old_auto) = data(kind, courier);
        let store = FileStorage::open(&root).unwrap();
        let budget = GraphBudget::new(GraphLimits::default());
        let ids = CityIds::new(&budget, 1024).unwrap();
        let old_owner = ids.allocate().unwrap();
        let old_id = old_owner.id();
        let available = ids.available();
        let usage = budget.usage();
        let mut fresh = Game::default();
        fresh.car.damage = 3.;
        let before = serde_json::to_value(&fresh.car).unwrap();
        let resumed = resume(&root);
        let foot = resumed.target;
        let candidate = native_cycle_scene::prepare(
            resumed,
            fresh,
            progress(),
            foot,
            Inputs {
                mvp: &r.mvp,
                cycles: &r.cycles,
                ground: r.mvp.world.as_ref(),
                original_ground: r.mvp.world.as_ref(),
                ready: ready(),
            },
            &budget,
            &ids,
        )
        .unwrap();
        assert_eq!(
            candidate.prepared.game.car.kind(),
            VehicleKind::TwoWheel(kind)
        );
        assert_eq!(candidate.prepared.game.car.damage, 19.25);
        assert_eq!(candidate.prepared.game.car.courier,courier,"same actual boxed source body must reach SELF presentation");
        assert_eq!(
            candidate.prepared.game.car.rider,
            Some(sop_core::crowd::Look::SOURCE_SELF)
        );
        assert_eq!(
            serde_json::to_value(&candidate.player.parked().unwrap().car).unwrap(),
            before
        );
        assert_eq!(candidate.player.city_id(), Some(candidate.city_id));
        assert_eq!(candidate.bodies.cycle.unwrap().id, candidate.city_id);
        assert_eq!(
            candidate
                .player
                .parked()
                .unwrap()
                .retained_transform()
                .unwrap()
                .origin,
            candidate.original_transform.unwrap().origin
        );
        assert_eq!(candidate.motion.reserved_returns(), 1);
        assert!(candidate.motion.loose().is_empty());
        assert!(ids.is_live(old_id) && ids.is_live(candidate.city_id));
        assert_eq!(ids.available(), available - 1);
        assert_ne!(candidate.car_key(), 2);
        assert_ne!(candidate.city_id, old_id);
        assert_eq!(
            store.get_item(&persistence::key("auto")).unwrap().unwrap(),
            old_auto
        );
        assert_eq!(
            persistence::encode(&candidate.prepared.data).unwrap(),
            persistence::encode(&raw).unwrap()
        );
        assert!(candidate.poses.avatar_packet(&r.mvp).unwrap().is_some());
        // Only the explicit caller operation writes source auto; helper did not.
        let written = candidate.prepared.auto_job(root.clone()).run().unwrap();
        assert!(Arc::ptr_eq(&written, &candidate.prepared.data));
        assert_eq!(
            store.get_item(&persistence::key("auto")).unwrap().unwrap(),
            persistence::encode(&raw).unwrap()
        );
        let adopted = candidate.city_id;
        drop(candidate);
        assert!(!ids.is_live(adopted) && ids.is_live(old_id));
        assert_eq!(ids.available(), available);
        assert_eq!(budget.usage().bytes, usage.bytes);
        assert_eq!(budget.usage().points, usage.points);
    }
}
#[test]
fn absent_renderer_bag_ground_and_identity_capacity_refuse_without_auto_or_old_owner_changes() {
    let r = resources();
    struct Missing;
    impl Ground for Missing {
        fn ready(&self, _: f64, _: f64) -> bool {
            false
        }
        fn height(&self, _: f64, _: f64) -> f64 {
            panic!("missing ground was sampled")
        }
        fn solid(&self, _: f64, _: f64) -> bool {
            panic!("missing ground was sampled")
        }
    }
    for case in 0..4 {
        let (root, raw, old_auto) = data(Kind::Bike, (case == 1).then_some(BagColour::Parcel));
        let store = FileStorage::open(&root).unwrap();
        let budget = GraphBudget::new(GraphLimits::default());
        let ids = CityIds::new(&budget, 1).unwrap();
        let old_owner = (case == 3).then(|| ids.allocate().unwrap());
        let available = ids.available();
        let usage = budget.usage();
        let resumed = resume(&root);
        let foot = resumed.target;
        let result = if case == 2 {
            native_cycle_scene::prepare(
                resumed,
                Game::default(),
                progress(),
                foot,
                Inputs {
                    mvp: &r.mvp,
                    cycles: &r.cycles,
                    ground: &Missing,
                    original_ground: r.mvp.world.as_ref(),
                    ready: ready(),
                },
                &budget,
                &ids,
            )
        } else {
            native_cycle_scene::prepare(
                resumed,
                Game::default(),
                progress(),
                foot,
                Inputs {
                    mvp: &r.mvp,
                    cycles: &r.cycles,
                    ground: r.mvp.world.as_ref(),
                    original_ground: r.mvp.world.as_ref(),
                    ready: if case == 0 { Ready::default() } else {let mut r=ready();if case==1{r.cycles.bags=false;}r},
                },
                &budget,
                &ids,
            )
        };
        assert!(result.is_err(), "case{case}");
        assert_eq!(ids.available(), available);
        assert_eq!(budget.usage().bytes, usage.bytes);
        if let Some(owner) = old_owner {
            assert!(ids.is_live(owner.id()));
        }
        assert_eq!(
            store.get_item(&persistence::key("auto")).unwrap().unwrap(),
            old_auto
        );
        assert_eq!(
            store
                .get_item(&persistence::key("hand:1"))
                .unwrap()
                .unwrap(),
            persistence::encode(&raw).unwrap()
        );
    }
}
