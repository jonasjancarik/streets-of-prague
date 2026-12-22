//! One actual route176/Švandovo source lifecycle through the existing Scene.
use super::*;
use sop_core::{
    buses::{Ride, Starts},
    city_identity::CityIds,
    network::DriveGraph,
    play::Ground,
    traffic::{
        ControllerInputs, ControllerLimits, ObstacleBuffer, SignalProvider, Traffic, TrafficLimits,
    },
};
use sop_world::{AssetSource, tile_job::TileBytes};
use std::{
    future::Future,
    path::PathBuf,
    task::{Context, Poll, Waker},
};

#[path = "traffic_control_tests.rs"]
mod traffic_control_tests;

#[path = "traffic_queue_tests.rs"]
mod traffic_queue_tests;

#[path = "traffic_retreat_tests.rs"]
mod traffic_retreat_tests;

#[path = "traffic_heavy_tests.rs"]
mod traffic_heavy_tests;

struct Files(PathBuf);
impl AssetSource for Files {
    async fn read(&self, p: &str) -> anyhow::Result<Vec<u8>> {
        Ok(std::fs::read(self.0.join(p))?)
    }
    async fn read_optional(&self, p: &str) -> anyhow::Result<Option<Vec<u8>>> {
        match std::fs::read(self.0.join(p)) {
            Ok(v) => Ok(Some(v)),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
            Err(e) => Err(e.into()),
        }
    }
}
fn ready<F: Future>(f: F) -> F::Output {
    let mut f = std::pin::pin!(f);
    match f.as_mut().poll(&mut Context::from_waker(Waker::noop())) {
        Poll::Ready(v) => v,
        Poll::Pending => panic!("immediate actual source"),
    }
}
fn matrix(v: &sop_core::traffic::CityVehicle, world: &impl Ground) -> [[f64; 4]; 4] {
    sop_core::presentation::car_transform(&v.car, &v.support, world)
        .unwrap()
        .render_matrix_f64()
        .to_cols_array_2d()
}
fn drain(scene: &mut Scene) {
    {
        let _batch = scene.take_r2_prop_impacts(1).unwrap();
        let _npc = scene.take_r2_npc_prop_impacts(1).unwrap();
    }
    scene.acknowledge_r2(1).unwrap();
}

#[test]
fn actual_176_finite_service_keeps_stop_doors_and_same_taken_body() {
    let files =
        Files(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../public/data/praha_now"));
    let index = Arc::new(MapIndex::decode(&ready(files.read("index.json")).unwrap()).unwrap());
    let id = TileId(51, 60);
    let raw: serde_json::Value =
        serde_json::from_slice(&ready(files.read("tiles/51_60.json")).unwrap()).unwrap();
    let mut graph = DriveGraph::default();
    let _roads = graph
        .add_batch(serde_json::from_value(raw["drive"].clone()).unwrap())
        .unwrap();
    let service = sop_world::bus_service::Prepared::prepare(
        index.clone(),
        &graph,
        &ready(files.read("buses.json")).unwrap(),
        &|| false,
    )
    .unwrap();
    let line = service.lines[152].clone();
    assert_eq!(line.reference, "176");
    assert_eq!(line.stops[3].name, "Švandovo divadlo");
    let starts = Starts::prepare(&graph, std::slice::from_ref(&line), graph.edges()).unwrap();
    let start = starts
        .at(
            &graph,
            line.clone(),
            line.stops[3].along - 35.,
            line.stops[3].along - 20.,
            &mut |_, _| true,
        )
        .unwrap()
        .unwrap();
    let context = Arc::new(ready(sop_world::tile_sources::TileSources::fetch(&files)).unwrap());
    let tile = ready(TileBytes::fetch(&files, &index, id))
        .unwrap()
        .build_r1(index.clone(), Some(context), None, || false)
        .unwrap();
    let world = tile.world.as_ref();
    let cooked = Cooked::prepare(
        tile.physics.as_ref().unwrap().as_ref().unwrap(),
        CookLimits::default(),
        || false,
    )
    .unwrap();
    let assets = Arc::new(
        bins::Assets::prepare(Arc::new(
            sop_world::models::furniture_bins::PreparedBins::prepare().unwrap(),
        ))
        .unwrap(),
    );
    let mut scene = Box::new(
        Scene::new(
            1,
            index,
            assets,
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
    scene.install(1, ticket, cooked).unwrap();
    let ids = CityIds::new(graph.budget(), 1024).unwrap();
    let mut traffic = Traffic::new(&graph, ids.clone(), TrafficLimits::default()).unwrap();
    traffic
        .prepare_controller(&graph, ControllerLimits::default())
        .unwrap();
    traffic.prepare_buses(&graph).unwrap();
    let mut draws = 0;
    let mut random = || {
        draws += 1;
        0.5
    };
    let bus = traffic.add_bus(&graph, start, &mut random).unwrap();
    traffic.track_support(world).unwrap();
    assert!(ridden::admitted(&traffic.vehicle_mut(bus).unwrap().car));
    let input = actors::Inputs::default();
    scene.prepare_r2_original(1, None, &input).unwrap();
    let mut handle = None;
    let mut arrival = None;
    for frame in 0..2400 {
        let intent = driver::Intent::Traffic(traffic.bus_agent(bus).unwrap().motion_intent());
        {
            let v = traffic.vehicle_mut(bus).unwrap();
            let m = matrix(v, world);
            let prepared = vec![Some(ridden::Prepared {
                vehicle: v,
                matrix: m,
                intent: Some(intent),
            })];
            scene.set_r2_ridden_footprints(&prepared).unwrap();
            scene.prepare_r2_original(1, None, &input).unwrap();
            scene.prepare_r2_ridden(1, &prepared, &[]).unwrap();
        }
        let before = scene.steps();
        {
            let v = traffic.vehicle_mut(bus).unwrap();
            let m = matrix(v, world);
            let mut borrowed = vec![Some(ridden::Input {
                vehicle: v,
                matrix: m,
                intent: Some(intent),
            })];
            scene
                .run_r2_without_original(1, None, &input, Default::default(), &mut borrowed)
                .unwrap();
        }
        assert_eq!(scene.steps(), before + 1);
        let state = scene.r2_status();
        let row = &state["nearby_four_wheel"][0];
        assert_eq!(row["id"], serde_json::to_value(bus).unwrap());
        assert!((row["readback"]["mass"].as_f64().unwrap() - 12000.).abs() < 1e-6);
        assert!(
            state["proxies"]
                .as_array()
                .unwrap()
                .iter()
                .all(|p| p["key"]["Car"] != serde_json::to_value(bus).unwrap())
        );
        if let Some(old) = &handle {
            assert_eq!(old, &row["body_handle"]);
        } else {
            handle = Some(row["body_handle"].clone());
        }
        let v = traffic.vehicle_mut(bus).unwrap();
        assert!(v.car.physical.is_none());
        assert_eq!(v.car.external_motion.unwrap().sequence, scene.steps());
        let frozen = (
            v.car.x,
            v.car.y,
            v.car.h,
            v.car.vx,
            v.car.vy,
            v.car.origin,
            v.car.axes,
        );
        let mut near = |_, _, _: &mut ObstacleBuffer| Ok(());
        let mut source = ControllerInputs {
            near: &mut near,
            parked_cars:None, external_cars: &[],
            emergencies: &[],
            signals: SignalProvider::Absent,
        };
        let previous_dwell = traffic.bus_agent(bus).unwrap().bus().unwrap().dwell;
        let arrival_speed = traffic.bus_agent(bus).unwrap().vehicle().car.speed();
        traffic
            .update_guarded_with_external(
                &graph,
                DT,
                &mut source,
                &mut random,
                &mut |_| true,
                &mut |a| a.vehicle().id() == bus,
            )
            .unwrap();
        let a = traffic.bus_agent(bus).unwrap();
        let c = &a.vehicle().car;
        assert_eq!(
            (c.x, c.y, c.h, c.vx, c.vy, c.origin, c.axes),
            frozen,
            "Source policy must not advance the finite bus"
        );
        assert_eq!(c.external_motion.unwrap().sequence, scene.steps());
        if previous_dwell <= 0. && a.bus().unwrap().dwell > 0. {
            assert!(
                arrival_speed < 0.6,
                "Source dwell must use the actual physical arrival speed"
            );
        }
        if a.bus().unwrap().dwell > 1.6
            && c.speed() < 0.6
            && c.door.is_some_and(|d| d[6] == 1.45 && d[7] == 1.45)
        {
            assert!(
                c.speed() < 0.6,
                "actual stop speed={} forward={} vx={} vy={} heading={} frame={frame}",
                c.speed(),
                a.speed(),
                c.vx,
                c.vy,
                c.h
            );
            arrival = Some((frame, a.bus().unwrap().stop, a.bus().unwrap().dwell));
            drain(&mut scene);
            break;
        }
        drain(&mut scene);
        traffic.track_support(world).unwrap();
    }
    if arrival.is_none() {
        let a = traffic.bus_agent(bus).unwrap();
        eprintln!(
            "failed actual176 final pose=({},{},{}) speed={} intent={:?} stop={:?} scene={}",
            a.vehicle().car.x,
            a.vehicle().car.y,
            a.vehicle().car.h,
            a.vehicle().car.speed(),
            a.motion_intent(),
            a.bus(),
            scene.r2_status()
        );
    }
    let arrival = arrival
        .expect("real route176 finite bus must reach its genuine stop and open passenger leaves");
    assert_eq!(arrival.1, 3);
    let mut ride = Ride::new(&graph);
    let at = {
        let c = &traffic.bus_agent(bus).unwrap().vehicle().car;
        [c.x, c.y]
    };
    ride.board(&mut traffic, bus, at).unwrap();
    let permit = ride.takeover_permit(&traffic).unwrap();
    ride.leave(&mut traffic).unwrap();
    let (vehicle, driver) = permit.release(&mut traffic).unwrap();
    let (car, support, mut owner) = vehicle.into_parts();
    owner.release_bus_driver(driver).unwrap();
    let vehicle = owner.join(car, support);
    assert!(vehicle.empty_source_bus());
    assert!(traffic.bus_agent(bus).is_none());
    assert!(ids.is_live(bus));
    let m = matrix(&vehicle, world);
    scene
        .prepare_r2_owned_original(1, bus, &vehicle.car, m, None)
        .unwrap();
    assert_eq!(
        scene.r2_status()["owned_four_wheel"]["body_handle"],
        handle.unwrap()
    );
    assert!(
        scene.r2_status()["nearby_four_wheel"]
            .as_array()
            .unwrap()
            .is_empty()
    );
    assert!(vehicle.car.physical.is_none());
    assert_eq!(vehicle.id(), bus);
    eprintln!(
        "actual176 finite stop={arrival:?}; same full-ID/body through passenger F; Source RNG draws={draws}; shapes={} records={}",
        scene.status().shape_reservation_bytes,
        Scene::r2_record_capacity_bytes(Limits::default())
    );
}
