//! Explicit CPU-only actual-source-asset transaction checks, no device/window.
#![allow(dead_code, unused_imports)]
#[path = "../src/native_bag_placement.rs"]
mod native_bag_placement;
#[path = "../src/native_crowd.rs"]
mod native_crowd;
#[path = "../src/native_four_wheel_scene.rs"]
mod native_four_wheel_scene;
#[path = "../src/native_motion.rs"]
mod native_motion;
#[path = "../src/native_motion_bridge.rs"]
mod native_motion_bridge;
#[path = "../src/native_player_vehicle.rs"]
mod native_player_vehicle;
#[path = "../src/native_traffic.rs"]
mod native_traffic;
#[path = "../src/presentation.rs"]
mod presentation;
#[path = "../src/saves.rs"]
mod saves;
use native_four_wheel_scene::{Inputs, Ready};
use sop_app::{
    mvp::Mvp,
    persistence::{self, FileStorage, SavePatch, Storage},
    progress::Progress,
};
use sop_core::{
    city_identity::CityIds,
    driving::Car,
    network::DriveGraph,
    play::{Game, Ground},
    vehicle::FourWheelClass,
};
use sop_world::{AssetSource, models::near_traffic::PreparedNearTraffic};
use std::{
    path::PathBuf,
    sync::{Arc, OnceLock},
};
struct Local(PathBuf);
impl AssetSource for Local {
    async fn read(&self, p: &str) -> anyhow::Result<Vec<u8>> {
        sop_world::validate_path(p)?;
        Ok(std::fs::read(self.0.join(p))?)
    }
    async fn read_optional(&self, p: &str) -> anyhow::Result<Option<Vec<u8>>> {
        sop_world::validate_path(p)?;
        match std::fs::read(self.0.join(p)) {
            Ok(v) => Ok(Some(v)),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
            Err(e) => Err(e.into()),
        }
    }
}
struct Assets {
    mvp: Mvp,
    near: Arc<PreparedNearTraffic>,
}
fn assets() -> &'static Assets {
    static SOURCE: OnceLock<Assets> = OnceLock::new();
    SOURCE.get_or_init(|| {
        let public = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../public");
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
        let cache = PathBuf::from(
            std::env::var_os("SOP_NEAR_TRAFFIC_CACHE")
                .expect("set actual qualified near-traffic cache path"),
        );
        let near = Arc::new(
            PreparedNearTraffic::decode(
                &std::fs::read(cache).unwrap(),
                &std::fs::read(public.join("cars.glb")).unwrap(),
            )
            .unwrap(),
        );
        Assets { mvp, near }
    })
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
fn source() -> (PathBuf, Arc<persistence::SaveData>, String) {
    source_for(FourWheelClass::Sedan, Some("Schade|Avanta|1.4 T"))
}
fn source_for(
    class: FourWheelClass,
    variant: Option<&str>,
) -> (PathBuf, Arc<persistence::SaveData>, String) {
    let a = assets();
    static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let scope = NEXT
        .try_update(
            std::sync::atomic::Ordering::Relaxed,
            std::sync::atomic::Ordering::Relaxed,
            |v| v.checked_add(1),
        )
        .expect("cold fixture scope exhausted");
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../../.codex-attachments")
        .join(format!(
            "sedan-scene-{}-{}-{}",
            std::process::id(),
            scope,
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
    let mut game = Game::default();
    game.driving = true;
    game.car = Car::from_profile(
        saves::four_wheel::profile(class, variant).unwrap(),
        -1.,
        -160.,
        0.7,
    )
    .unwrap();
    game.car.damage = 8.5;
    game.car
        .restore_dents(sop_core::damage::DentState::from_saved(None, 7, false).unwrap())
        .unwrap();
    let snapshot = saves::Session::snapshot_owned_four_wheel(
        1.,
        &game,
        &progress(),
        saves::four_wheel::Descriptor {
            key: 9,
            class,
            paint: if class == FourWheelClass::Taxi {
                sop_core::traffic::CityVehicle::PLAYER_TAXI_PAINT
            } else {
                "#12AbEF"
            },
        },
    )
    .unwrap()
    .with_radio_station(9, 4)
    .unwrap();
    let mut session = saves::Session::new(Some(root.clone()));
    let raw = session
        .begin(a.mvp.world.index.clone(), snapshot, Some("hand:1".into()))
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
    let raw = if class == FourWheelClass::Taxi {
        Arc::new(
            raw.patched([SavePatch::from_raw(&["car", "paint"], r#""\ud800""#)])
                .unwrap(),
        )
    } else {
        raw
    };
    let mut store = FileStorage::open(&root).unwrap();
    store
        .set_item(
            &persistence::key("hand:1"),
            &persistence::encode(&raw).unwrap(),
        )
        .unwrap();
    let old_auto = persistence::encode(
        &raw.patched([SavePatch::set(&["car"], serde_json::Value::Null)])
            .unwrap(),
    )
    .unwrap();
    store
        .set_item(&persistence::key("auto"), &old_auto)
        .unwrap();
    (root, raw, old_auto)
}
fn resume(root: &std::path::Path) -> saves::restore::Resume {
    saves::load::read(
        root,
        "hand:1",
        &assets().mvp.world.index,
        &assets().mvp.car_paint,
    )
    .unwrap()
}
#[test]
#[ignore = "requires actual Prague assets and SOP_NEAR_TRAFFIC_CACHE; CPU only"]
fn actual_named_sedan_owns_one_lease_permit_and_original_hatch_before_exact_auto() {
    actual_cold_scene(FourWheelClass::Sedan, Some("Schade|Avanta|1.4 T"));
}
#[test]
#[ignore = "requires actual Prague assets and SOP_NEAR_TRAFFIC_CACHE; CPU only"]
fn actual_base_van_owns_one_lease_matching_cabin_and_original_hatch_before_exact_auto() {
    actual_cold_scene(FourWheelClass::Van, None);
}
#[test]
#[ignore = "requires actual Prague assets and SOP_NEAR_TRAFFIC_CACHE; CPU only"]
fn actual_named_suv_owns_one_lease_matching_cabin_and_original_hatch_before_exact_auto() {
    actual_cold_scene(FourWheelClass::Suv, Some("Schade|Vexa|1.5 T"));
}
#[test]
#[ignore = "requires actual Prague assets and SOP_NEAR_TRAFFIC_CACHE; CPU only"]
fn actual_named_estate_owns_one_lease_matching_cabin_and_original_hatch_before_exact_auto() {
    actual_cold_scene(FourWheelClass::Estate, Some("Schade|Avanta Kombi|1.4 T"));
}
#[test]
#[ignore = "requires actual Prague assets and SOP_NEAR_TRAFFIC_CACHE; CPU only"]
fn actual_named_coupe_owns_one_lease_matching_cabin_and_original_hatch_before_exact_auto() {
    actual_cold_scene(FourWheelClass::Coupe, Some("Kronberg|Silhouette|3.0 S"));
}
#[test]
#[ignore = "requires actual Prague assets and SOP_NEAR_TRAFFIC_CACHE; CPU only"]
fn actual_named_pickup_owns_one_lease_matching_cabin_and_original_hatch_before_exact_auto() {
    actual_cold_scene(FourWheelClass::Pickup, Some("Prairie|Rancher|5.0 V8"));
}
#[test]
#[ignore = "requires actual Prague assets and SOP_NEAR_TRAFFIC_CACHE; CPU only"]
fn actual_named_taxi_owns_source_yellow_lease_cabin_and_exact_selected_auto() {
    actual_cold_scene(
        FourWheelClass::Taxi,
        Some(sop_core::traffic::CityVehicle::PLAYER_TAXI_NAME),
    );
}
fn actual_cold_scene(class: FourWheelClass, variant: Option<&str>) {
    let a = assets();
    let (root, raw, old_auto) = source_for(class, variant);
    let store = FileStorage::open(&root).unwrap();
    let graph = DriveGraph::default();
    let ids = CityIds::new(graph.budget(), 1024).unwrap();
    let old = ids.allocate().unwrap();
    let before = graph.budget().usage().bytes;
    let available = ids.available();
    let mut game = Game::default();
    game.car.damage = 3.;
    let original = serde_json::to_value(&game.car).unwrap();
    let r = resume(&root);
    assert_eq!(
        r.owned_four_wheel_class(),
        Some(class),
        "cold input file belongs to this fixture class"
    );
    let foot = r.target;
    let c = native_four_wheel_scene::prepare(
        r,
        game,
        progress(),
        foot,
        Inputs {
            mvp: &a.mvp,
            near: &a.near,
            ground: &a.mvp.world,
            original_ground: &a.mvp.world,
            ready: Ready::cpu_only(&a.near),
        },
        &graph,
        &ids,
    )
    .unwrap();
    assert!(c.prepared.game.driving);
    assert!(!c.prepared.game.boarding.active());
    assert_eq!(
        c.player.controlled_look(),
        Some(sop_core::crowd::Look::SOURCE_SELF)
    );
    assert_eq!(
        serde_json::to_value(&c.player.parked().unwrap().car).unwrap(),
        original
    );
    assert_ne!(c.city_id, old.id());
    assert_ne!(c.car_key(), 2);
    assert_eq!(ids.available(), available - 1);
    assert!(c.motion.loose().is_empty());
    assert_eq!(c.motion.reserved_returns(), 1);
    let packet = c.bodies.city_four_wheel.as_ref().unwrap();
    assert_eq!(packet.id, c.city_id);
    assert_eq!(packet.class, class);
    if class == FourWheelClass::Taxi {
        assert_eq!(
            c.player.city_paint(),
            Some(sop_core::traffic::CityVehicle::PLAYER_TAXI_PAINT)
        );
        let expected = sop_render::hatch::HatchAppearance::from_hex(
            sop_core::traffic::CityVehicle::PLAYER_TAXI_PAINT,
            0,
        )
        .unwrap()
        .linear;
        assert_eq!(&packet.paint[..3], &expected);
        assert_eq!(
            c.prepared
                .data
                .field_raw(&["car", "paint"])
                .unwrap()
                .unwrap()
                .get(),
            r#""\ud800""#
        );
    }
    assert_eq!(packet.lamps & 15, 7);
    assert_eq!(
        c.player.phase(),
        Some(native_player_vehicle::ControlPhase::Seated)
    );
    assert_eq!(
        c.prepared
            .game
            .car
            .four_wheel()
            .unwrap()
            .variant
            .as_ref()
            .map(|v| v.name.as_str()),
        variant
    );
    assert_eq!(c.prepared.game.car.damage_state().unwrap().broken(), 7);
    assert!(c.traffic.agents().is_empty());
    assert!(Arc::ptr_eq(&c.near_source, &a.near));
    assert_eq!(
        store.get_item(&persistence::key("auto")).unwrap().unwrap(),
        old_auto
    );
    let written = c.prepared.auto_job(root.clone()).run().unwrap();
    assert!(Arc::ptr_eq(&written, &c.prepared.data));
    assert_eq!(
        store.get_item(&persistence::key("auto")).unwrap().unwrap(),
        persistence::encode(&raw).unwrap()
    );
    drop(c);
    assert_eq!(ids.available(), available);
    assert_eq!(graph.budget().usage().bytes, before);
    assert_eq!(old.id().encoded() & 0xffffffff, 3);
}
struct Missing;
impl Ground for Missing {
    fn ready(&self, _: f64, _: f64) -> bool {
        false
    }
    fn height(&self, _: f64, _: f64) -> f64 {
        panic!("unready ground queried")
    }
    fn solid(&self, _: f64, _: f64) -> bool {
        panic!("unready ground queried")
    }
}
#[test]
#[ignore = "requires actual Prague assets and SOP_NEAR_TRAFFIC_CACHE; CPU only"]
fn cold_refusals_keep_source_auto_old_lease_and_host_budget_unchanged() {
    let a = assets();
    for refusal in 0..4 {
        let (root, raw, old_auto) = source();
        let mut store = FileStorage::open(&root).unwrap();
        let raw = if refusal == 2 {
            let f: serde_json::Value =
                serde_json::from_slice(include_bytes!("../../../tests/fixtures/saved-damage.json"))
                    .unwrap();
            let changed = Arc::new(
                raw.patched([SavePatch::from_raw(
                    &["car", "blows"],
                    f["legacy_raw"].as_str().unwrap(),
                )])
                .unwrap(),
            );
            store
                .set_item(
                    &persistence::key("hand:1"),
                    &persistence::encode(&changed).unwrap(),
                )
                .unwrap();
            changed
        } else {
            raw
        };
        let graph = DriveGraph::default();
        let ids = CityIds::new(graph.budget(), if refusal == 3 { 1 } else { 1024 }).unwrap();
        let old = ids.allocate().unwrap();
        let before = graph.budget().usage().bytes;
        let available = ids.available();
        let r = resume(&root);
        let foot = r.target;
        let result = if refusal == 1 {
            native_four_wheel_scene::prepare(
                r,
                Game::default(),
                progress(),
                foot,
                Inputs {
                    mvp: &a.mvp,
                    near: &a.near,
                    ground: &Missing,
                    original_ground: &a.mvp.world,
                    ready: Ready::cpu_only(&a.near),
                },
                &graph,
                &ids,
            )
        } else {
            native_four_wheel_scene::prepare(
                r,
                Game::default(),
                progress(),
                foot,
                Inputs {
                    mvp: &a.mvp,
                    near: &a.near,
                    ground: &a.mvp.world,
                    original_ground: &a.mvp.world,
                    ready: if refusal == 0 {
                        Ready::default()
                    } else {
                        Ready::cpu_only(&a.near)
                    },
                },
                &graph,
                &ids,
            )
        };
        assert!(result.is_err());
        assert_eq!(ids.available(), available);
        assert_eq!(graph.budget().usage().bytes, before);
        assert_eq!(old.id().encoded() & 0xffffffff, 3);
        assert_eq!(
            store
                .get_item(&persistence::key("hand:1"))
                .unwrap()
                .unwrap(),
            persistence::encode(&raw).unwrap()
        );
        assert_eq!(
            store.get_item(&persistence::key("auto")).unwrap().unwrap(),
            old_auto
        );
    }
}
