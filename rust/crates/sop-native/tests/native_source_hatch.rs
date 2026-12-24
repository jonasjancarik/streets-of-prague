//! Actual Source stock -> named capture -> baseline Hatch lease/normal E.
//! No device, near-traffic cache or ambient Traffic population is prepared.
#![allow(dead_code, unused_imports)]
#[path="../src/native_car_environment.rs"]
pub mod native_car_environment;
#[path = "../src/native_bag_placement.rs"]
mod native_bag_placement;
#[path = "../src/native_crowd.rs"]
mod native_crowd;
#[path = "../src/native_motion.rs"]
mod native_motion;
#[path = "../src/native_motion_bridge.rs"]
mod native_motion_bridge;
#[path = "../src/native_player_vehicle.rs"]
mod native_player_vehicle;
#[path = "../src/native_source_hatch.rs"]
mod native_source_hatch;
#[path = "../src/native_startup_stock.rs"]
mod native_startup_stock;
#[path = "../src/native_traffic.rs"]
mod native_traffic;
#[path = "../src/navigation.rs"]
mod navigation;
#[path = "../src/presentation.rs"]
mod presentation;
#[path = "../src/saves.rs"]
mod saves;
use sop_world::AssetSource;
use std::{path::PathBuf, sync::Arc};
struct Files(PathBuf);
impl AssetSource for Files {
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
use sop_app::{
    persistence::{self, SavePatch},
    progress::Progress,
};
use sop_core::{
    city_identity::CityIds,
    driving::Controls,
    play::{Game, Ground},
    vehicle::FourWheelClass,
};
fn progress() -> Progress {
    Progress::new(
        sop_core::clock::PragueTime {
            day: 0,
            seconds: 79200.,
        },
        110.,
    )
    .unwrap()
}
fn enter(game: &mut Game, world: &impl Ground) {
    let c = &game.car;
    let d = c
        .interaction_geometry
        .doors
        .iter()
        .find(|d| d.n == 1)
        .unwrap();
    let offset = c.interaction_geometry.width / 2. + 0.7;
    game.walker.x = c.x + c.h.cos() * d.front - c.h.sin() * d.side * offset;
    game.walker.y = c.y + c.h.sin() * d.front + c.h.cos() * d.side * offset;
    game.walker.h = c.h;
    game.refresh_support(world);
    assert!(game.interact(world), "actual front-door E");
    for _ in 0..360 {
        if game.driving && !game.boarding.active() {
            return;
        }
        game.tick(
            world,
            Controls {
                handbrake: true,
                ..Default::default()
            },
            1. / 60.,
        );
    }
    panic!("actual timed entry did not complete");
}
#[test]
#[ignore = "actual local Ujezd assets; CPU only"]
fn named_source_original_capture_and_baseline_hatch_lease_restore_keep_both_actual_owners() {
    let rt = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap();
    let public = std::env::var_os("SOP_NATIVE_PUBLIC").map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../public"));
    // Select the whole survey just as the native collision tests do.
    let data = Files(std::env::var_os("SOP_TEST_UJEZD_DATA").map(PathBuf::from)
        .unwrap_or_else(|| public.join("data/ujezd_now")));
    let (mvp, _) = rt
        .block_on(sop_app::mvp::load_streamed(
            &data,
            &Files(public),
            [2.7, -184.],
        ))
        .unwrap();
    let model = mvp.formed_hatch.as_ref().unwrap();
    let index = &mvp.world.index;
    let mut nav = navigation::Navigation::default();
    let coverage = sop_world::streaming::Coverage::new(index);
    let target = [2.7, -184.];
    let mut stock = native_startup_stock::State::with_kind(
        index,
        &nav,
        &coverage,
        7,
        target,
        native_startup_stock::Kind::FreshFoot,
    )
    .unwrap();
    nav.reconcile_metadata(index.clone(), 7, stock.wanted())
        .unwrap();
    while let Some(w) = nav.next_metadata_work().unwrap() {
        let bytes = rt.block_on(data.read(w.path())).unwrap();
        nav.complete_metadata(w.prepare(bytes)).unwrap();
    }
    assert!(
        stock.ready(index, &nav, 7, target, &mvp.world).unwrap(),
        "actual stock support"
    );
    let mut game = Game::default();
    let mut random = sop_core::random::SessionRandom::default();
    let player = stock
        .prepare_source(index, &nav, (7, target), &mut game, &mvp.world, &mut random)
        .unwrap();
    assert!(player.original_present());
    assert_eq!(random.draws(), 2);
    let paint = player.source_original(&game, model).unwrap().to_owned();
    assert!(game.car.four_wheel().unwrap().variant.is_some());
    assert!(model.supports_car(&game.car));
    enter(&mut game, &mvp.world);
    assert!(game.driving);
    game.car
        .knock_dent(game.car.x + 0.5, game.car.y + 0.6, 12., None)
        .unwrap();
    let variant = game.car.four_wheel().unwrap().variant.clone();
    let dents = sop_render::near_city_cars::dents::Dents::from_car(&game.car);
    assert!(
        saves::Session::snapshot(1., &game, &progress(), &paint, 9).is_err(),
        "legacy snapshot must retain its old gate"
    );
    let snapshot = saves::Session::snapshot_owned_four_wheel(
        1.,
        &game,
        &progress(),
        saves::four_wheel::Descriptor {
            key: 9,
            class: FourWheelClass::Hatch,
            paint: &paint,
        },
    )
    .unwrap();
    let folder = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../../.codex-attachments/original-hatch-save")
        .join(format!("actual-{}", std::process::id()));
    let mut session = saves::Session::new(Some(folder.clone()));
    let raw = session
        .begin(index.clone(), snapshot, Some("hand:1".into()))
        .unwrap()
        .run()
        .result
        .unwrap();
    let raw = Arc::new(
        raw.patched([SavePatch::from_raw(
            &["car", "future"],
            r#"{"opaque":"\ud800"}"#,
        )])
        .unwrap(),
    );
    let captured = serde_json::to_value(&game.car).unwrap();
    for overlap in [false, true] {
        let mut original = Game::default();

        let resume = saves::restore::Resume::from_data(raw.clone(), index).unwrap();
        let point = resume.target;
        let stock_car = sop_core::driving::Car::from_profile(
            sop_core::vehicle::profile(
                FourWheelClass::Hatch,
                variant.as_ref().map(|v| v.name.as_str()),
            )
            .unwrap(),
            2.7,
            -184.,
            0.,
        )
        .unwrap();
        let mut owner =
            native_player_vehicle::NativePlayerVehicle::from_source_startup_with_owned_at(
                &mut original,
                stock_car,
                if overlap { Some([2.7, -184.]) } else { None },
                &mvp.world,
            )
            .unwrap();
        owner.set_source_original_paint(&paint).unwrap();
        let ids = CityIds::new(nav.drive.budget(), 1024).unwrap();
        let before = nav.drive.budget().usage().bytes;
        let available = ids.available();
        let mut c = native_source_hatch::prepare(
            resume,
            original,
            progress(),
            point,
            &mvp,
            &mvp.world,
            &nav.drive,
            &ids,
            owner,
            8, native_motion::MotionStorage::graph(&sop_core::network::GraphBudget::new(Default::default()),Default::default()).unwrap())
        .unwrap();
        let id = c.view.id();
        assert_eq!(c.player.city_id(), Some(id));
        assert_eq!(ids.available(), available - 1);
        assert!(c.prepared.game.driving && !c.prepared.game.boarding.active());
        assert_eq!(c.prepared.game.car.four_wheel().unwrap().variant, variant);
        assert_eq!(c.player.city_paint(), Some(paint.as_str()));
        assert_eq!(
            sop_render::near_city_cars::dents::Dents::from_car(&c.prepared.game.car),
            dents
        );
        assert_eq!(c.player.original_present(), !overlap);
        assert!(c.traffic.agents().is_empty());
        assert_eq!(c.motion.reserved_returns(), 1);
        assert_eq!(
            c.prepared
                .data
                .field_raw(&["car", "future"])
                .unwrap()
                .unwrap()
                .get(),
            r#"{"opaque":"\ud800"}"#
        );
        assert_eq!(c.bodies.city_four_wheel.unwrap().id, id);
        assert!(c.view.owns(8, id) && !c.view.owns(9, id));
        c.player
            .interact_owned_cabin(&mut c.prepared.game, &mut c.motion, &mvp.world)
            .unwrap();
        for _ in 0..360 {
            if !c.prepared.game.driving && !c.prepared.game.boarding.active() {
                break;
            }
            c.prepared.game.tick(
                &mvp.world,
                Controls {
                    handbrake: true,
                    ..Default::default()
                },
                1. / 60.,
            );
            c.player
                .reconcile_boarding(&mut c.prepared.game, &mut c.motion)
                .unwrap();
        }
        assert!(c.player.city_id().is_none());
        let returned = c.motion.vehicle(id).unwrap();
        assert_eq!(returned.car.four_wheel().unwrap().variant, variant);
        assert_eq!(returned.paint(), paint);
        assert_eq!(
            sop_render::near_city_cars::dents::Dents::from_car(&returned.car),
            dents
        );
        assert!(ids.is_live(id));
        // Same actual E capsule/admission, no near bank, generation replacement or body clone.
        c.player
            .try_interact_loose_with_cabins(
                &mut c.prepared.game,
                &mut c.motion,
                &c.traffic,
                &mvp.world,
                &[],
                sop_core::crowd::Look::SOURCE_SELF,
                &mut |v| c.view.owns(8, v.id()) && model.supports_car(&v.car),
            )
            .unwrap();
        assert_eq!(c.player.city_id(), Some(id));
        c.prepared.game.cancel_boarding();
        c.player
            .reconcile_boarding(&mut c.prepared.game, &mut c.motion)
            .unwrap();
        assert_eq!(c.player.city_id(), None);
        assert!(c.motion.vehicle(id).is_some());
        drop(c);
        assert_eq!(ids.available(), available);
        assert_eq!(nav.drive.budget().usage().bytes, before);
    }
    assert_eq!(
        serde_json::to_value(&game.car).unwrap(),
        captured,
        "candidate cannot mutate old live Original"
    );
    eprintln!(
        "Hatch pair GPU={} binding CPU={} native view={} paid view={} old+new GPU={} Source draws={}",
        sop_render::hatch::HATCH_INSTANCE_GPU_BYTES,
        sop_render::hatch::hatch_instance_cpu_bytes(),
        std::mem::size_of::<native_source_hatch::State>(),native_source_hatch::State::bytes(),
        2 * sop_render::hatch::HATCH_INSTANCE_GPU_BYTES,
        random.draws()
    );
}
