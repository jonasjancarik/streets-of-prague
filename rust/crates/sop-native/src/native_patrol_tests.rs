//! Real, cooked Prague road. Follow the same solved actor from Traffic into
//! Police, including the previous-frame eligibility and one-owner boundary.
use super::*;
use crate::native_physics::{
    CookLimits, Cooked, Limits, R2_SHAPE_BYTES, Scene, actors, bins, driver::Intent, ridden,
};
use sop_world::{
    AssetSource, MapIndex,
    streaming::{Ticket, TileId},
    tile_job::TileBytes,
    tile_sources::TileSources,
};

fn solve(
    scene: &mut Scene,
    v: &mut CityVehicle,
    world: &impl Ground,
    intent: Intent,
) -> serde_json::Value {
    let inputs = actors::Inputs::default();
    let matrix = presentation::car_transform(&v.car, &v.support, world)
        .unwrap()
        .render_matrix_f64()
        .to_cols_array_2d();
    let intent = Some(intent);
    let id = v.id();
    let prepared = vec![Some(ridden::Prepared {
        vehicle: v,
        matrix,
        intent,
    })];
    scene.set_r2_ridden_footprints(&prepared).unwrap();
    scene.prepare_r2_original(1, None, &inputs).unwrap();
    scene.prepare_r2_ridden(1, &prepared, &[]).unwrap();
    let mut borrowed = vec![Some(ridden::Input {
        vehicle: v,
        matrix,
        intent,
    })];
    scene
        .run_r2_without_original(1, None, &inputs, Default::default(), &mut borrowed)
        .unwrap();
    let status = scene.r2_status();
    let rows = status["nearby_four_wheel"].as_array().unwrap();
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0]["id"], serde_json::to_value(id).unwrap());
    assert!(!rows[0]["body_handle"].is_null());
    drop(scene.take_r2_prop_impacts(1).unwrap());
    scene.acknowledge_r2(1).unwrap();
    rows[0]["body_handle"].clone()
}

#[test]
fn drtinova_solved_patrol_transfers_without_reimport_and_keeps_new_spawn_in_traffic() {
    let rt = tokio::runtime::Runtime::new().unwrap();
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../public");
    let public = crate::assets::Assets::new(root.to_str().unwrap()).unwrap();
    let assets = rt.block_on(Assets::prepare(&public)).unwrap();
    let files = crate::assets::Assets::new(root.join("data/praha_now").to_str().unwrap()).unwrap();
    let index =
        Arc::new(MapIndex::decode(&rt.block_on(files.read("index.json")).unwrap()).unwrap());
    let context = Arc::new(rt.block_on(TileSources::fetch(&files)).unwrap());
    let id = TileId(51, 60);
    let tile = rt
        .block_on(TileBytes::fetch(&files, &index, id))
        .unwrap()
        .build_r1(index.clone(), Some(context), None, || false)
        .unwrap();
    let world = tile.world.as_ref();
    let raw: serde_json::Value =
        serde_json::from_slice(&rt.block_on(files.read("tiles/51_60.json")).unwrap()).unwrap();
    let mut nav = Navigation::default();
    let _roads = nav
        .drive
        .add_batch(serde_json::from_value(raw["drive"].clone()).unwrap())
        .unwrap();
    let ids = CityIds::new(nav.drive.budget(), 1024).unwrap();
    let mut traffic = NativeTraffic::new(&nav.drive, ids.clone(), Default::default()).unwrap();
    let motion =
        native_motion::NativeMotion::with_graph(Default::default(), nav.drive.budget()).unwrap();
    let mut wanted = Some(Wanted::new(nav.drive.budget(), 16.).unwrap());
    let mut state = State::new_inner(
        &nav,
        &traffic,
        &motion,
        assets,
        16.,
        &mut wanted,
        true,
        Some(123),
    )
    .unwrap();
    let mut scene = Box::new(
        Scene::new(
            1,
            index,
            Arc::new(
                bins::Assets::prepare(Arc::new(
                    sop_world::models::furniture_bins::PreparedBins::prepare().unwrap(),
                ))
                .unwrap(),
            ),
            Limits {
                shape_bytes: R2_SHAPE_BYTES,
                ..Default::default()
            },
        )
        .unwrap(),
    );
    scene.configure_r2_budget().unwrap();
    let ticket = Ticket {
        tile: id,
        generation: 1,
    };
    scene.expect(1, ticket).unwrap();
    scene
        .install(
            1,
            ticket,
            Cooked::prepare(
                tile.physics.as_ref().unwrap().as_ref().unwrap(),
                CookLimits::default(),
                || false,
            )
            .unwrap(),
        )
        .unwrap();
    let edge = nav.drive.get("338798772>338798773>0").unwrap().clone();
    let sampler =
        SpawnSampler::new(&nav.drive, vec![edge], SpawnKind::Explicit("police".into())).unwrap();
    let admit = |state: &mut State, traffic: &mut NativeTraffic, r: f64| {
        let mut random = || r;
        let c = traffic
            .prepare_police_patrol(&nav.drive, &sampler, &mut random, &mut |_, _, _| true)
            .unwrap()
            .unwrap();
        let SpawnOutcome::Spawned(key) = traffic
            .admit_police_patrol(&nav.drive, c, &mut || true, &mut random)
            .unwrap()
        else {
            panic!("real Traffic patrol")
        };
        let v = traffic.vehicle_mut(key).unwrap();
        v.support.track(world, v.car.x, v.car.y);
        state.reserve_crew(key).unwrap();
        key
    };
    let car = admit(&mut state, &mut traffic, 0.25);
    let intent = traffic.agents()[0].motion_intent();
    let v = traffic.vehicle_mut(car).unwrap();
    let handle = solve(&mut scene, v, world, Intent::Traffic(intent));
    let goal = [v.car.x, v.car.y];
    let pose = v.car.origin;
    let stamp = v.car.external_motion.unwrap();
    assert_eq!(stamp.sequence, 1);
    traffic.install_r2_movers(1, 1, [car]).unwrap();
    state.install_r2_movers(1, 1, [car].into_iter()).unwrap();
    assert!(traffic.owns_mover(car, (1, 1)));
    assert_eq!(
        state
            .enlist_patrols(&mut traffic, world, goal, 0, 0, 1)
            .unwrap(),
        0
    );
    assert_eq!(
        state
            .enlist_patrols(&mut traffic, world, [goal[0] + 251., goal[1]], 1, 0, 1)
            .unwrap(),
        0
    );
    let second = admit(&mut state, &mut traffic, 0.55);
    let newest = admit(&mut state, &mut traffic, 0.8);
    assert_eq!(
        state
            .enlist_patrols(&mut traffic, world, goal, 2, 0, 3)
            .unwrap(),
        2
    );
    assert_eq!(
        state
            .cars
            .iter()
            .map(|c| c.vehicle.id())
            .collect::<Vec<_>>(),
        [car, second]
    );
    assert!(traffic.vehicle(newest).is_some() && state.vehicle(newest).is_none());
    assert!(!traffic.owns_mover(car, (1, 1)) && traffic.vehicle(car).is_none());
    assert_eq!(state.source_storage.as_ref().unwrap().movers, [car]);
    let v = state.vehicle_mut(car).unwrap();
    assert_eq!(v.car.origin, pose);
    assert_eq!(v.car.external_motion.unwrap().sequence, 1);
    assert_eq!(
        solve(
            &mut scene,
            v,
            world,
            Intent::Police(Some(Controls::default()))
        ),
        handle
    );
    assert_eq!(v.car.external_motion.unwrap().sequence, 2);
    state.install_r2_movers(1, 2, [car].into_iter()).unwrap();
    let edge = nav.drive.get("338798772>338798773>0").unwrap().clone();
    let before = state.vehicle(car).unwrap().car.origin;
    assert!(state.return_patrol(0, &mut traffic, &nav.drive, edge.clone(), 0., &mut || panic!("stale frame")).is_err());
    traffic.install_r2_movers(1, 2, [car]).unwrap();
    assert!(!traffic.owns_mover(car, (1, 2)));
    assert!(state.return_patrol(0, &mut traffic, &nav.drive, edge.clone(), -1., &mut || panic!("invalid station")).is_err());
    assert_eq!(state.source_storage.as_ref().unwrap().movers, [car]);
    assert!(traffic.vehicle(car).is_none());
    state.return_patrol(0, &mut traffic, &nav.drive, edge, 0., &mut || 0.45).unwrap();
    assert!(state.vehicle(car).is_none() && state.source_storage.as_ref().unwrap().movers.is_empty());
    assert!(traffic.owns_mover(car, (1, 2)));
    let intent = traffic.agents().iter().find(|a| a.vehicle().id() == car).unwrap().motion_intent();
    let v = traffic.vehicle_mut(car).unwrap();
    assert_eq!(v.car.origin, before);
    assert_eq!(v.car.external_motion.unwrap().sequence, 2);
    assert_eq!(solve(&mut scene, v, world, Intent::Traffic(intent)), handle);
    assert_eq!(v.car.external_motion.unwrap().sequence, 3);
    assert!(ids.is_live(car));
}
