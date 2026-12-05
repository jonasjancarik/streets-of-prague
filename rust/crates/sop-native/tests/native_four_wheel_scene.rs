//! Explicit CPU-only actual-source-asset transaction checks, no device/window.
#![allow(dead_code, unused_imports)]
#[path = "../src/native_bag_placement.rs"]
mod native_bag_placement;
#[path = "../src/native_crowd.rs"]
mod native_crowd;
#[path = "../src/native_four_wheel_scene.rs"]
mod native_four_wheel_scene;
#[path = "../src/native_startup_stock.rs"]
mod native_startup_stock;
#[path = "../src/navigation.rs"]
mod navigation;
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
    if matches!(class,FourWheelClass::Hatch|FourWheelClass::Taxi) {game.car.knock_dent(-0.2,-159.5,12.,None).unwrap();assert!(!game.car.damage_state().unwrap().blows().is_empty());}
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
#[test]
#[ignore="requires existing actual source assets; CPU only"]
fn actual_hatch_named_and_default_other_paint_keep_private_lease_original_and_source_auto(){actual_cold_scene(FourWheelClass::Hatch,None);actual_cold_scene(FourWheelClass::Hatch,Some("Schade|Vima|1.2"));}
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
    game.car.knock_dent(game.car.x+0.8,game.car.y+0.5,12.,None).unwrap();
    let original_dents=sop_render::near_city_cars::dents::Dents::from_car(&game.car);
    let original = serde_json::to_value(&game.car).unwrap();
    let mut r = resume(&root);
    let mut constructor_random=sop_core::random::SessionRandom::default();
    let expected_variant=if r.needs_constructor(){let (profile,_)=sop_core::traffic::source_constructor_profile(class,&mut||constructor_random.draw()).unwrap();let expected=profile.variant.map(|v|v.name);constructor_random=Default::default();r.resolve_constructor(&mut constructor_random,graph.budget()).unwrap();assert_eq!(constructor_random.draws(),2);expected}else{variant.map(str::to_owned)};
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
    assert_eq!(c.bodies.hatch.damage_picture(),original_dents,"parked Original picture must retain its own actual Source blows while another car is controlled");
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
        expected_variant.as_deref()
    );
    assert_eq!(c.prepared.game.car.damage_state().unwrap().broken(), 7);
    let expected_blows:Vec<sop_core::damage::Blow>=serde_json::from_str(raw.field_raw(&["car","blows"]).unwrap().unwrap().get()).unwrap();
    assert_eq!(c.prepared.game.car.damage_state().unwrap().blows(),expected_blows.as_slice(),"prepared same leased body retains the genuine Source numeric blows");
    if class==FourWheelClass::Taxi{assert!(!c.prepared.game.car.damage_state().unwrap().blows().is_empty());}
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

#[test]
fn actual_praha_startup_stock_requires_real_metadata_and_ready_source_footprint(){
    use sop_world::{MapIndex,streaming::{Coverage,TileId},tile_job::TileBytes};
    let rt=tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap();
    let data=Local(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../public/data/praha_now"));
    let index=Arc::new(MapIndex::decode(&rt.block_on(data.read("index.json")).unwrap()).unwrap());
    let coverage=Coverage::new(&index);let target=[-4191.7087,2248.0277];
    let mut nav=navigation::Navigation::default();
    let before=nav.drive.budget().usage().bytes;
    let mut stock=native_startup_stock::State::new(&index,&nav,&coverage,7,target).unwrap();
    assert_eq!(nav.drive.budget().usage().bytes-before,16*1024);
    struct Missing;impl Ground for Missing{fn height(&self,_:f64,_:f64)->f64{f64::NAN}fn solid(&self,_:f64,_:f64)->bool{true}fn ready(&self,_:f64,_:f64)->bool{false}}
    assert!(!stock.ready(&index,&nav,7,target,&Missing).unwrap());
    nav.reconcile_metadata(index.clone(),7,stock.wanted()).unwrap();let mut jobs=0;
    while let Some(work)=nav.next_metadata_work().unwrap(){
        let bytes=rt.block_on(data.read(work.path())).unwrap();
        assert_eq!(nav.complete_metadata(work.prepare(bytes)).unwrap(),navigation::MetadataCompletion::Installed);jobs+=1;
    }
    assert_eq!(jobs,16);assert!(nav.metadata_ready());
    assert!(!stock.ready(&index,&nav,7,target,&Missing).unwrap());
    assert_eq!(stock.status()["hold"],"support");
    let sources=Arc::new(rt.block_on(sop_world::tile_sources::TileSources::fetch(&data)).unwrap());
    let tile=rt.block_on(TileBytes::fetch(&data,&index,TileId(52,61))).unwrap()
        .with_standing_request(sop_world::standing_trees::Request::Requested)
        .build_r1(index.clone(),Some(sources),None,||false).unwrap();
    struct Actual<'a>{world:&'a sop_world::bounded::World,coverage:&'a Coverage}
    impl Ground for Actual<'_>{
        fn ready(&self,x:f64,y:f64)->bool{self.coverage.at([x,y])==Some(TileId(52,61))}
        fn height(&self,x:f64,y:f64)->f64{self.world.ground(x,y)}
        fn solid(&self,x:f64,y:f64)->bool{self.world.blocked(x,y)}
        fn base_cell(&self,x:f64,y:f64)->u8{self.world.base_cell(x,y)}
        fn level_height(&self,x:f64,y:f64,l:i32)->f64{self.world.level_height(x,y,l)}
    }
    let world=Actual{world:&tile.world,coverage:&coverage};
    assert!(stock.ready(&index,&nav,7,target,&world).unwrap());
    let receipt=stock.status();assert_eq!(receipt["selected"]["edge"],"25674673>25674684>0");
    assert_eq!(receipt["selected"]["station"],30.);assert_eq!(receipt["selected"]["samples"],5710);
    for kind in [native_startup_stock::Kind::FreshFoot,native_startup_stock::Kind::SavedFoot]{
        let mut foot=native_startup_stock::State::with_kind(&index,&nav,&coverage,7,target,kind).unwrap();
        assert!(foot.ready(&index,&nav,7,target,&world).unwrap());
        let p=foot.foot().unwrap();let b=foot.starter_pose().unwrap();let h=foot.heading().unwrap();
        assert_eq!(b,[p[0]+h.cos()*3.,p[1]+h.sin()*3.,h]);
        assert_eq!(world.base_cell(p[0],p[1]),0);assert!(world.height(p[0],p[1]).is_finite());
        eprintln!("actual Praha default startup kind={kind:?} source={}",foot.status());
        let mut g=Game::default();let mut rng=sop_core::random::SessionRandom::default();let mut expected=rng;
        let (profile,paint)=sop_core::traffic::source_constructor_profile(sop_core::vehicle::FourWheelClass::Hatch,&mut||expected.draw()).unwrap();
        assert!(foot.prepare_source(&index,&nav,(7,target),&mut g,&Missing,&mut rng).is_err());assert_eq!(rng.draws(),0,"missing support cannot consume constructor RNG");
        let player=foot.prepare_source(&index,&nav,(7,target),&mut g,&world,&mut rng).unwrap();assert!(player.original_present());
        assert_eq!(rng.draws(),2);assert_eq!(player.original_paint(),Some(paint));assert_eq!(g.car.four_wheel().unwrap().variant,profile.variant);assert_eq!(g.car.mass(),profile.spec.mass);
        assert_eq!(foot.status()["hatch_constructor_draws"],serde_json::json!([0,2]));
        assert_eq!(g.elapsed,0.);g.walker.x=p[0];g.walker.y=p[1];g.walker.h=h;g.refresh_support(&world);
        let ids=CityIds::new(nav.drive.budget(),32).unwrap();
        let p=foot.starter_pose().unwrap();let car=Car::from_two_wheel(sop_core::two_wheel::Kind::Bike,p[0],p[1],p[2]).unwrap();
        let mut support=sop_core::support::Support::default();support.place(&world,p[0],p[1],0);
        let bike=sop_core::traffic::StartupBike::prepare(nav.drive.budget(),&ids,car,support,foot.starter_kept()).unwrap().construct(&ids,&mut||rng.draw()).unwrap().unwrap();
        let id=bike.id();assert_eq!(rng.draws(),3);assert!(bike.is_source_startup_bike());
        let mut motion=native_motion::NativeMotion::with_graph(Default::default(), nav.drive.budget()).unwrap();motion.insert_startup_bike(bike,&world).unwrap();
        let mut traffic=native_traffic::NativeTraffic::new(&nav.drive,ids.clone(),Default::default()).unwrap();
        let mut crowd=native_crowd::NativeCrowd::new_with_capacity(&nav.walk,ids,0,8).unwrap();
        let wardrobe=sop_core::crowd::Wardrobe{cold:0.,warm:0.};
        assert!(!crowd.prepare_first(&nav.walk,&world,target,wardrobe,&mut||panic!("zero ambient must not sample appearance")).unwrap());
        let mut nearby=sop_world::streaming::NearbyTiles::new(128).unwrap();
        let edges=nav.traffic_edges(&coverage,target,&mut nearby).unwrap();
        let receipt=traffic.initialize_vehicles(&nav.drive,&world,&mut native_traffic::Frame{game:&g,dt:1./60.,clock:43200.,density:native_traffic::Density{graphics:0.,country:1.,quiet:false},edges:native_traffic::Candidates::Ready(&edges),offscreen:&mut|_,_|false,profile:native_traffic::Profile::NativeKnownActors},&mut||panic!("zero population must not draw RNG"),native_traffic::VehicleAdmission{wardrobe,spare_ejections:crowd.spare_ejections().min(7)},&mut|_|panic!("zero population must not construct NPC")).unwrap();
        assert!(traffic.initialized());assert!(traffic.poses().is_empty()&&traffic.cycle_poses().is_empty());
        let mut bridge=native_motion_bridge::NativeMotionBridge::new(&sop_core::network::GraphBudget::new(Default::default())).unwrap();
        let mut player=player;bridge.refresh_poses_owned(&motion,&mut traffic,&mut player.bodies(&mut g),&world).unwrap();
        assert_eq!(bridge.loose_cycle_poses().len(),1);assert_eq!(bridge.loose_cycle_poses()[0].id,id);
        assert_eq!(rng.draws(),3);assert_eq!(g.elapsed,0.);let _=receipt;

    }
    let mut game=Game::default();let player=stock.prepare(&index,&nav,7,target,&mut game,&world).unwrap();
    assert!(player.original_present(),"actual Source footprint must retain this stock");
    assert!((game.car.x+4198.780735404345).abs()<1e-8&&(game.car.y-2246.6927176275635).abs()<1e-8);
    assert!(game.car.world_samples().all(|p|world.ready(p[0],p[1])&&world.base_cell(p[0],p[1])==0));
    assert!(game.car_support.height.is_some_and(f64::is_finite));assert_eq!(game.elapsed,0.);
    assert!(stock.ready(&index,&nav,8,target,&world).is_err());
    let foreign=Arc::new(MapIndex::decode(&rt.block_on(data.read("index.json")).unwrap()).unwrap());
    assert!(!stock.matches(&foreign,&nav,7,target));
    stock.commit();assert!(stock.wanted().is_empty()&&stock.position().is_none());
    eprintln!("actual Praha startup source={} pose=({},{},{}) support={:?}",receipt,game.car.x,game.car.y,game.car.h,game.car_support.height);
    // Real Foot capture -> typed Resume -> candidate stock -> load preparation.
    // Main event dispatch remains a separate ordinary live acceptance gate.
    let foot_point=stock.foot().unwrap();game.walker.x=foot_point[0];game.walker.y=foot_point[1];game.walker.h=stock.heading().unwrap();game.refresh_support(&world);
    let root=PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../.codex-attachments").join(format!("actual-praha-foot-resume-{}",std::process::id()));
    let mut session=saves::Session::new(Some(root));
    let source_save=session.begin(index.clone(),saves::Session::snapshot(1.,&game,&progress(),"#a03f3f",2).unwrap(),Some("hand:1".into())).unwrap().run().result.unwrap();
    let resume=saves::restore::Resume::from_data(source_save,&index).unwrap();assert!(resume.plan.car.is_none()&&!resume.is_cycle()&&!resume.is_owned_four_wheel());
    let target_saved=resume.target;let mut saved=native_startup_stock::State::with_kind(&index,&nav,&coverage,8,target_saved,native_startup_stock::Kind::SavedFoot).unwrap();
    nav.reconcile_metadata(index.clone(),8,saved.wanted()).unwrap();
    while let Some(work)=nav.next_metadata_work().unwrap(){let bytes=rt.block_on(data.read(work.path())).unwrap();nav.complete_metadata(work.prepare(bytes)).unwrap();}
    assert!(saved.ready(&index,&nav,8,target_saved,&world).unwrap());let mut candidate=Game::default();candidate.walker.h=saved.heading().unwrap();
    let saved_player=saved.prepare(&index,&nav,8,target_saved,&mut candidate,&world).unwrap();let original=[candidate.car.x,candidate.car.y,candidate.car.h];let support=serde_json::to_value(&candidate.car_support).unwrap();
    let prepared=saves::load::prepare(resume,candidate,progress(),target_saved,&world).unwrap();assert!(!prepared.had_car&&saved_player.original_present());
    assert_eq!([prepared.game.car.x,prepared.game.car.y,prepared.game.car.h],original);assert_eq!(serde_json::to_value(prepared.game.car_support).unwrap(),support);assert_eq!(prepared.game.elapsed,0.);assert_eq!(prepared.game.collisions,0);
}

#[test]
fn startup_omission_restores_actual_van_without_retired_pose_or_original_queries() {
    struct Absent;
    impl Ground for Absent {
        fn ready(&self, _: f64, _: f64) -> bool { false }
        fn height(&self, _: f64, _: f64) -> f64 { panic!("omitted Original ground queried") }
        fn solid(&self, _: f64, _: f64) -> bool { panic!("omitted Original collision queried") }
    }
    let a = assets();
    let (root, raw, _) = source_for(FourWheelClass::Van, None);
    let graph = DriveGraph::default();
    let ids = CityIds::new(graph.budget(), 1024).unwrap();
    let before = ids.available();
    let mut game = Game::default();
    let owner = native_player_vehicle::NativePlayerVehicle::from_source_startup(
        &mut game, Car::new(-1., -160., 0.7), [-1., -160.], a.mvp.world.as_ref(),
    ).unwrap();
    assert!(owner.original_omitted() && owner.retired_original_pose().is_none());
    let resumed = resume(&root);
    let foot = resumed.target;
    let candidate = native_four_wheel_scene::prepare_with_original(
        resumed, game, progress(), foot,
        Inputs { mvp: &a.mvp, near: &a.near, ground: &a.mvp.world, original_ground: &Absent, ready: Ready::cpu_only(&a.near) },
        &graph, &ids, owner, native_motion::MotionStorage::graph(&sop_core::network::GraphBudget::new(Default::default()),Default::default()).unwrap()).unwrap();
    assert!(candidate.player.original_omitted());
    assert!(candidate.original_transform.is_none());
    assert!(candidate.player.body(&candidate.prepared.game, native_motion::Key::Foreground).is_none());
    assert!(!candidate.bodies.frame.actors[1].visible);
    assert_eq!(candidate.bodies.city_four_wheel.unwrap().id, candidate.city_id);
    assert_eq!(ids.available(), before - 1);
    assert_eq!(persistence::encode(&candidate.prepared.data).unwrap(), persistence::encode(&raw).unwrap());
    drop(candidate);
    assert_eq!(ids.available(), before);
}
#[test]
fn startup_omission_is_exact_known_source_rule_not_missing_support(){
    struct Known{ready:bool,cell:u8}
    impl Ground for Known{
        fn height(&self,_:f64,_:f64)->f64{12.}fn solid(&self,_:f64,_:f64)->bool{self.cell!=0}
        fn ready(&self,_:f64,_:f64)->bool{self.ready}fn base_cell(&self,_:f64,_:f64)->u8{self.cell}
    }
    for (ground,at,present) in [(Known{ready:true,cell:0},[15.,10.],true),(Known{ready:true,cell:0},[14.999,10.],false),(Known{ready:true,cell:255},[30.,10.],false)]{
        let mut game=Game::default();let owner=native_player_vehicle::NativePlayerVehicle::from_source_startup(&mut game,Car::new(10.,10.,0.),at,&ground).unwrap();
        assert_eq!(owner.original_present(),present);assert_eq!(owner.body(&game,native_motion::Key::Foreground).is_some(),present);assert_eq!(game.elapsed,0.);
    }
    let mut foot=Game::default();let player=native_player_vehicle::NativePlayerVehicle::from_source_startup_with_owned_at(&mut foot,Car::new(10.,10.,0.),None,&Known{ready:true,cell:0}).unwrap();assert!(player.original_present(),"ordinary Foot has no Source owned-car cleanup");
    let mut game=Game::default();let old=[game.car.x,game.car.y,game.elapsed];
    assert!(native_player_vehicle::NativePlayerVehicle::from_source_startup(&mut game,Car::new(10.,10.,0.),[30.,10.],&Known{ready:false,cell:255}).is_err());
    assert_eq!([game.car.x,game.car.y,game.elapsed],old);
    // Same cold owner: replacement must retain the actual controlled lease,
    // SELF and return destination, and reject adopted physical state on either
    // the controlled body or its parked Original before any mutation.
    let world=Known{ready:true,cell:0};let budget=sop_core::network::GraphBudget::new(Default::default());let ids=CityIds::new(&budget,4).unwrap();
    let mut game=Game::default();let mut player=native_player_vehicle::NativePlayerVehicle::from_source_startup_with_owned_at(&mut game,Car::new(10.,10.,0.),Some([30.,10.]),&world).unwrap();
    let mut support=sop_core::support::Support::default();support.place(&world,30.,10.,0);
    let car=Car::from_profile(sop_core::vehicle::profile(sop_core::vehicle::FourWheelClass::Van,None).unwrap(),30.,10.,0.).unwrap();
    let body=sop_core::traffic::CityVehicle::from_restored_four_wheel(&budget,&ids,car,support,"#123456").unwrap();let id=body.id();
    let mut motion=native_motion::NativeMotion::with_graph(Default::default(),&budget).unwrap();let transfer=motion.reserve_control_return(body).unwrap();
    player.adopt_restored_four_wheel(&mut game,transfer,&motion,&world,sop_core::crowd::Look::SOURCE_SELF).unwrap();
    let actual=(game.car.x,game.car.y,game.car.mass(),player.controlled_look(),ids.available());
    player.replace_cold_source_original(&mut game,Car::new(20.,10.,0.),"#abcdef",Some([30.,10.]),&world).unwrap();
    assert_eq!((game.car.x,game.car.y,game.car.mass(),player.controlled_look(),ids.available()),actual);assert_eq!(player.city_id(),Some(id));assert!(player.return_reservation().is_some());assert_eq!(player.parked().unwrap().car.x,20.);
    game.car.physical=Some(Box::new(sop_core::physical::Physics::new(&mut game.car,&world).unwrap()));
    let rejected=player.replace_cold_source_original(&mut game,Car::new(40.,10.,0.),"#123456",Some([30.,10.]),&world).unwrap_err();
    assert_eq!(rejected.car.x,40.);assert_eq!(player.parked().unwrap().car.x,20.);assert_eq!(player.city_id(),Some(id));assert!(game.car.physical.is_some());
    game.car.physical=None;let parked=player.parked_mut().unwrap();parked.car.physical=Some(Box::new(sop_core::physical::Physics::new(&mut parked.car,&world).unwrap()));
    assert!(player.replace_cold_source_original(&mut game,Car::new(40.,10.,0.),"#123456",Some([30.,10.]),&world).is_err());assert!(player.parked().unwrap().car.physical.is_some());assert_eq!(player.original_paint(),Some("#abcdef"));
}
