//! Finite city bus services on their captured roads through the existing Scene.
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

fn bus_files() -> Files {
    Files(
        std::env::var_os("SOP_PRAGUE_DATA")
            .map(PathBuf::from)
            .unwrap_or_else(|| {
                PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../public/data/praha_now")
            }),
    )
}

fn bus_scene(index: Arc<MapIndex>, id: TileId, cooked: Cooked) -> Box<Scene> {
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
    scene
}

fn step_bus(
    scene: &mut Scene,
    traffic: &mut Traffic,
    bus: sop_core::city_identity::CityActorId,
    world: &impl Ground,
    input: &actors::Inputs,
    stop: bool,
) {
    let mut request = traffic.bus_agent(bus).unwrap().motion_intent();
    if stop {
        request.speed = 0.;
        request.braking = true;
    }
    step_driver(scene, traffic, bus, world, input, request);
}

fn step_driver(
    scene: &mut Scene,
    traffic: &mut Traffic,
    actor: sop_core::city_identity::CityActorId,
    world: &impl Ground,
    input: &actors::Inputs,
    request: sop_core::traffic::MotionIntent,
) {
    step_driver_on(scene, traffic, actor, world, input, request, Default::default());
}

fn step_driver_on(
    scene: &mut Scene,
    traffic: &mut Traffic,
    actor: sop_core::city_identity::CityActorId,
    world: &impl Ground,
    input: &actors::Inputs,
    request: sop_core::traffic::MotionIntent,
    road: sop_core::vehicle::RoadConditions,
) {
    let intent = driver::Intent::Traffic(request);
    {
        let v = traffic.vehicle_mut(actor).unwrap();
        let m = matrix(v, world);
        let prepared = vec![Some(ridden::Prepared {
            vehicle: v,
            matrix: m,
            intent: Some(intent),
        })];
        scene.set_r2_ridden_footprints(&prepared).unwrap();
        scene.prepare_r2_original(1, None, input).unwrap();
        scene.prepare_r2_ridden(1, &prepared, &[]).unwrap();
    }
    let before = scene.steps();
    {
        let v = traffic.vehicle_mut(actor).unwrap();
        let m = matrix(v, world);
        let mut borrowed = vec![Some(ridden::Input {
            vehicle: v,
            matrix: m,
            intent: Some(intent),
        })];
        scene
            .run_r2_without_original(1, None, input, road, &mut borrowed)
            .unwrap();
    }
    assert_eq!(scene.steps(), before + 1);
}

#[path = "traffic_rail_tests.rs"]
mod traffic_rail_tests;

struct BusApproach {
    scene: Box<Scene>,
    graph: DriveGraph,
    _roads: sop_core::network::DriveBatch,
    traffic: Traffic,
    world: Arc<sop_world::bounded::World>,
    bus: sop_core::city_identity::CityActorId,
}

// Project the scheduled service on its actual approach, before any braking.
fn bus_approach(
    id: TileId, reference: &str, first_stop: &str, along: f64, expected_edge: &str,
) -> BusApproach {
    bus_on_lane(id, reference, first_stop, |graph, line| {
        let starts = Starts::prepare(graph, std::slice::from_ref(&line), graph.edges()).unwrap();
        let start = starts
            .at(graph, line, along, along + 1., &mut |_, _| true)
            .unwrap()
            .unwrap();
        assert_eq!(start.edge.raw().id, expected_edge);
        start
    })
}

fn bus_on_lane(
    id: TileId, reference: &str, first_stop: &str,
    start: impl FnOnce(&mut DriveGraph, Arc<sop_core::buses::Line>) -> sop_core::buses::Start,
) -> BusApproach {
    let files = bus_files();
    let index = Arc::new(MapIndex::decode(&ready(files.read("index.json")).unwrap()).unwrap());
    let path = format!("tiles/{}_{}.json", id.0, id.1);
    let raw: serde_json::Value =
        serde_json::from_slice(&ready(files.read(&path)).unwrap()).unwrap();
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
    let line = service
        .lines
        .iter()
        .find(|line| {
            line.reference == reference && line.stops.first().is_some_and(|s| s.name == first_stop)
        })
        .expect("missing bus service")
        .clone();
    let start = start(&mut graph, line);
    let context = Arc::new(ready(sop_world::tile_sources::TileSources::fetch(&files)).unwrap());
    let tile = ready(TileBytes::fetch(&files, &index, id))
        .unwrap()
        .build_r1(index.clone(), Some(context), None, || false)
        .unwrap();
    let cooked = Cooked::prepare(
        tile.physics.as_ref().unwrap().as_ref().unwrap(),
        CookLimits::default(),
        || false,
    )
    .unwrap();
    let scene = bus_scene(index, id, cooked);
    let ids = CityIds::new(graph.budget(), 1024).unwrap();
    let mut traffic = Traffic::new(&graph, ids, TrafficLimits::default()).unwrap();
    traffic
        .prepare_controller(&graph, ControllerLimits::default())
        .unwrap();
    traffic.prepare_buses(&graph).unwrap();
    let bus = traffic.add_bus(&graph, start, &mut || 0.5).unwrap();
    BusApproach { scene, graph, _roads, traffic, world: tile.world.clone(), bus }
}

#[test]
fn actual_ae_avoids_the_far_post_on_the_left_from_opletalova() {
    // At the last start the nose is already crossing the tram lines.
    for wet in [0., 1.] {
        for (holds, limit) in [(&[][..], f64::INFINITY), (&[2944.5, 2946.9, 2949.9][..], 1.8)] {
            let gap = ae_post(holds, wet, limit);
            eprintln!("Opletalova restarts={} wet={wet} post gap={gap:.3}", holds.len());
            assert!(gap >= 0.30);
        }
    }
}

fn ae_post(holds: &[f64], wet: f64, limit: f64) -> f64 {
    let BusApproach { mut scene, graph, _roads, mut traffic, world, bus } = bus_approach(
        TileId(60, 64), "AE", "Náměstí Republiky", 187., "1166042420>5066391878>0",
    );
    let world = world.as_ref();
    let mut random = || 0.5;
    // First recorded halt in the Opletalova queue. From this point
    // only the brakes simulate the queue. R2 owns the pose and tyres.
    let c = &mut traffic.vehicle_mut(bus).unwrap().car;
    (c.x, c.y, c.h) = (-2213.7577, 2939.8995, 1.16626);
    (c.vx, c.vy) = (0., 0.);
    traffic.track_support(world).unwrap();
    assert!(ridden::admitted(&traffic.vehicle_mut(bus).unwrap().car));
    let input = actors::Inputs::default();
    scene.prepare_r2_original(1, None, &input).unwrap();
    let mut closest = f64::INFINITY;
    let mut done = 0;
    let mut brake_until = 100;
    for frame in 0..2100 {
        let a = traffic.bus_agent(bus).unwrap();
        let c = &a.vehicle().car;
        if frame > brake_until && holds.get(done).is_some_and(|&y| c.y >= y) {
            brake_until = frame + 100;
            done += 1;
        }
        let mut request = a.motion_intent();
        if c.y > 2947. && c.x > -2219. && request.speed > limit {
            request.speed = limit;
            request.braking = true;
        }
        if frame < brake_until {
            request.speed = 0.;
            request.braking = true;
        }
        step_driver_on(&mut scene, &mut traffic, bus, world, &input, request,
            sop_core::vehicle::RoadConditions { wet, ..Default::default() });
        let mut source = ControllerInputs {
            near: &mut |_, _, _| Ok(()), parked_cars: None, external_cars: &[],
            emergencies: &[], signals: SignalProvider::Absent,
        };
        traffic.update_guarded_with_external(
            &graph, DT, &mut source, &mut random, &mut |_| true, &mut |_| true,
        ).unwrap();
        let a = traffic.bus_agent(bus).unwrap();
        let c = &a.vehicle().car;
        let (s, f) = c.h.sin_cos();
        let d = c.dimensions();
        let (dx, dy) = (-2217.696 - c.x, 2962.237 - c.y);
        let along = (dx * f + dy * s).abs() - d.length * 0.5;
        let side = (dy * f - dx * s).abs() - d.width * 0.5;
        closest = closest.min(along.max(0.).hypot(side.max(0.)) - 0.5);
        drain(&mut scene);
        if c.x < -2232. {
            assert_eq!(a.route().head().raw().id, "25655177>8346382207>0");
            assert_eq!(done, holds.len());
            return closest;
        }
        traffic.track_support(world).unwrap();
    }
    let a = traffic.bus_agent(bus).unwrap();
    let c = &a.vehicle().car;
    panic!("AE stopped on {} at {:.2}, {:.2}", a.route().head().raw().id, c.x, c.y);
}

#[test]
fn actual_253_turn_from_postovka_crosses_tram_tracks_into_plzenska() {
    postovka(Postovka::Through, None, false);
    postovka(Postovka::Recorded, None, false);
}

#[test]
fn actual_253_restarts_beside_waiting_car_on_plzenska() {
    postovka(Postovka::Recorded, Some(950.13), false);
}

#[test]
fn actual_253_restarts_beside_a_driver_already_assigned_the_exit_edge() {
    postovka(Postovka::Recorded, Some(950.13), true);
}

#[test]
fn actual_253_approach_to_the_queue_on_plzenska() {
    postovka(Postovka::Through, Some(970.), false);
}

#[test]
fn actual_253_clears_the_posts_after_braking_partway_through_the_turn() {
    for stop in [954.5, 953.5, 952.5, 951.5] {
        postovka(Postovka::Brake(stop), None, false);
    }
}

enum Postovka {
    Through,
    Brake(f64),
    Recorded,
}

fn postovka(run: Postovka, obstruction: Option<f64>, registered: bool) {
    let captured = matches!(run, Postovka::Recorded);
    let restart = !matches!(run, Postovka::Through);
    let stop_y = match run {
        Postovka::Brake(y) => y,
        _ => obstruction.unwrap_or(949.),
    };
    let queue = obstruction.is_some();
    use sop_core::{
        driving::Car,
        traffic::{CarKey, CarMode, ExternalCar, Obstacle, ObstacleKind},
        vehicle::{FourWheelClass, profile},
    };
    // A car reached the side of the stalled bus from the west. Hold
    // it at its first observed stop. Do not let the bus push it aside.
    let car = Car::from_profile(
        profile(FourWheelClass::Hatch, None).unwrap(),
        -8271.26,
        946.81,
        -0.05,
    )
    .unwrap();
    let mut driver = ExternalCar {
        key: CarKey(38654705675),
        mode: CarMode::Traffic,
        h: car.h,
        length: car.dimensions().length,
        working: false,
        bin_round: false,
    };
    let mut minimum = f64::INFINITY;
    let BusApproach { mut scene, graph, _roads, mut traffic, world, bus } = bus_approach(
        TileId(36, 56), "253", "Kavalírka", 396., "67408945>8003089661>0",
    );
    let world = world.as_ref();
    let mut random = || 0.5;
    if registered {
        // Keep the observed stationary car and its assigned road edge.
        // An external obstacle alone cannot exercise the routing/merge
        // rule that retains a stopped driver on our outgoing edge.
        use sop_core::traffic::{SpawnKind, SpawnOutcome, SpawnSampler};
        let edge = graph.edges().iter()
            .find(|e| e.raw().id == "67409028>12042378657>0")
            .unwrap();
        let roll = (6.926844675461524 - 4.) / (edge.path().length() - 8.);
        let sampler = SpawnSampler::new(
            &graph, vec![edge.clone()], SpawnKind::Explicit("hatch".into()),
        ).unwrap();
        let candidate = traffic.prepare_candidate(
            &graph, &sampler, &mut || roll, &mut |_, _, _| true,
        ).unwrap().unwrap();
        assert!((candidate.station() - 6.926844675461524).abs() < 1e-6);
        let SpawnOutcome::Spawned(id) = traffic.admit_vehicle(
            &graph, candidate, &mut |_| true, &mut || 0.96, Default::default(),
        ).unwrap() else { panic!("missing driver on Plzenska") };
        let other = &mut traffic.vehicle_mut(id).unwrap().car;
        (other.x, other.y, other.h) = (car.x, car.y, car.h);
        driver.key = CarKey(id.encoded());
    }
    traffic.track_support(world).unwrap();
    assert!(ridden::admitted(&traffic.vehicle_mut(bus).unwrap().car));
    let input = actors::Inputs::default();
    scene.prepare_r2_original(1, None, &input).unwrap();
    let mut crossed = false;
    let mut stop_start = None;
    let mut yield_start = None;
    let mut nearest = f64::INFINITY;
    for frame in 0_i32..2700 {
        // Brake on approach to the observed standstill, then let the
        // normal route controller pull away. The real bus, steering,
        // suspension, support and gear stay active during the stop.
        let prior = &traffic.bus_agent(bus).unwrap().vehicle().car;
        // The crossing queue stopped the bus earlier than the kerb did.
        if restart && prior.y < stop_y {
            stop_start.get_or_insert(frame);
        }
        let stop = stop_start.is_some_and(|at| frame < at + 180);
        if stop_start == Some(frame - 180) {
            assert!(prior.speed() < 0.1);
        }
        if captured && stop_start == Some(frame - 180) {
            let (x, y, h, tolerance) = if queue {
                (-8268.1505, 949.2286, -0.91374, 0.5)
            } else {
                (-8268.708, 947.173, -1.222, 3.)
            };
            let d = (prior.x - x).hypot(prior.y - y);
            eprintln!(
                "Postovka restart: offset={d:.3} m x={:.3} y={:.3} h={:.3} v={:.3} station={:.3}",
                prior.x,
                prior.y,
                prior.h,
                prior.speed(),
                traffic.bus_agent(bus).unwrap().route().station()
            );
            assert!(d < tolerance);
            if queue {
                assert!((prior.h - h).abs() < 0.12);
            }
        }
        // In the other order the car is in view well before the
        // junction. Let it leave only after the bus has yielded.
        if queue && !restart && prior.y < 962. && prior.speed() < 0.1 {
            yield_start.get_or_insert(frame);
        }
        let waiting = obstruction.is_some_and(|at| {
            if restart {
                stop_start.is_some_and(|start| frame >= start + 180)
            } else {
                prior.y < at && yield_start.is_none_or(|start| frame < start + 90)
            }
        });
        // For the standstill fixtures keep the captured incoming heading
        // until the bus is on the crossing. An earlier turn would miss the
        // original restart position. The uninterrupted approaches above
        // use the ordinary controller for the entire turn.
        if captured && prior.y < 958. && (stop_start.is_none() || stop) {
            let mut request = traffic.bus_agent(bus).unwrap().motion_intent();
            let heading = if prior.y >= 953.4 {
                -1.45
            } else if queue {
                -0.914
            } else {
                -1.222
            };
            let aim = prior.h + ((heading - prior.h) * 0.8).clamp(-0.2, 0.2);
            request.target = [prior.x + 3. * aim.cos(), prior.y + 3. * aim.sin()];
            if stop {
                request.speed = 0.;
                request.braking = true;
            }
            step_driver(&mut scene, &mut traffic, bus, world, &input, request);
        } else {
            step_bus(&mut scene, &mut traffic, bus, world, &input, stop);
        }
        let mut near = |_, _, buffer: &mut ObstacleBuffer| {
            if waiting {
                for offset in car.collision_offsets() {
                    buffer.push(Obstacle {
                        x: car.x + offset * car.h.cos(),
                        y: car.y + offset * car.h.sin(),
                        z: Some(77.889),
                        r: car.collision_radius(),
                        vx: 0.,
                        vy: 0.,
                        kind: ObstacleKind::Car,
                        car_key: Some(driver.key),
                        piece_key: None,
                    })?;
                }
            }
            Ok(())
        };
        let mut source = ControllerInputs {
            near: &mut near,
            parked_cars: None,
            external_cars: if registered { &[] } else { std::slice::from_ref(&driver) },
            emergencies: &[],
            signals: SignalProvider::Absent,
        };
        traffic
            .update_guarded_with_external(
                &graph,
                DT,
                &mut source,
                &mut random,
                &mut |a| a.vehicle().id() == bus,
                &mut |a| a.vehicle().id() == bus,
            )
            .unwrap();
        let a = traffic.bus_agent(bus).unwrap();
        let c = &a.vehicle().car;
        let edge = a.route().legs()[0].edge().map(|e| e.raw().id.as_str());
        assert_eq!(c.external_motion.unwrap().sequence, scene.steps());
        if waiting {
            // Check the whole oriented body, including both overhangs.
            let mut gap = f64::NEG_INFINITY;
            for h in [c.h, car.h] {
                for (u, v) in [(h.cos(), h.sin()), (-h.sin(), h.cos())] {
                    let extent = |a: &Car| {
                        let d = a.dimensions();
                        (d.length * (a.h.cos() * u + a.h.sin() * v).abs()
                            + d.width * (a.h.cos() * v - a.h.sin() * u).abs())
                            * 0.5
                    };
                    let distance = ((c.x - car.x) * u + (c.y - car.y) * v).abs();
                    gap = gap.max(distance - extent(c) - extent(&car));
                }
            }
            minimum = minimum.min(gap);
            assert!(gap > 0.1, "car clearance {gap} at frame {frame}");
        }
        // The captured restarts above deliberately reproduce the old
        // approach beside the hatch. For a normal approach, check the
        // swept box against the actual sign and lamp cylinders as well.
        if !captured {
            let (s, f) = c.h.sin_cos();
            let shape = c.dimensions();
            for (x, y, radius) in [
                (-8264.90039, 943.40002, 0.5),
                (-8264.87988, 942.29846, sop_world::lamp_post_source::RADIUS),
                (-8266.52832, 940.99451, 0.5),
            ] {
                let (dx, dy) = (x - c.x, y - c.y);
                let along = (dx * f + dy * s).abs() - shape.length * 0.5;
                let side = (dy * f - dx * s).abs() - shape.width * 0.5;
                let gap = along.max(0.).hypot(side.max(0.)) - radius;
                nearest = nearest.min(gap);
            }
        }
        let clear = c.x > -8244. && c.h.cos() > 0.9;
        crossed |= edge == Some("8001215645>67409028>0");
        drain(&mut scene);
        if clear {
            if queue {
                assert_eq!(yield_start.is_some(), !restart);
                assert!(minimum.is_finite());
                eprintln!("Postovka queue clearance {minimum:.3} m");
            }
            assert!(crossed);
            assert_eq!(restart, stop_start.is_some());
            assert_eq!(edge, Some("67409028>12042378657>0"));
            eprintln!(
                "Postovka restart={restart} cleared after {} steps",
                frame + 1
            );
            if !captured {
                assert!(nearest > 0.1, "post clearance {nearest:.3} m");
                eprintln!("Postovka post clearance {nearest:.3} m");
            }
            return;
        }
        traffic.track_support(world).unwrap();
    }
    let a = traffic.bus_agent(bus).unwrap();
    let c = &a.vehicle().car;
    panic!(
        "Postovka restart={restart}: bus at ({}, {}), h {}, v {}, intent {}",
        c.x,
        c.y,
        c.h,
        c.speed(),
        a.motion_intent().speed
    );
}

#[test]
fn actual_176_finite_service_keeps_stop_doors_and_same_taken_body() {
    let files = bus_files();
    let index = Arc::new(MapIndex::decode(&ready(files.read("index.json")).unwrap()).unwrap());
    let id = TileId(51, 60);
    let raw: serde_json::Value =
        serde_json::from_slice(&ready(files.read("tiles/51_60.json")).unwrap()).unwrap();
    let mut graph = DriveGraph::default();
    let _roads = graph
        .add_batch(serde_json::from_value(raw["drive"].clone()).unwrap())
        .unwrap();
    // The route picker also needs the continuation beyond the western
    // tile seam. Without it, it flags the bus as lost before its first
    // step and disables stop control at Švandovo divadlo.
    let _ahead = ["tiles/50_60.json", "tiles/50_59.json"].map(|path| {
        let raw: serde_json::Value =
            serde_json::from_slice(&ready(files.read(path)).unwrap()).unwrap();
        graph
            .add_batch(serde_json::from_value(raw["drive"].clone()).unwrap())
            .unwrap()
    });
    let service = sop_world::bus_service::Prepared::prepare(
        index.clone(),
        &graph,
        &ready(files.read("buses.json")).unwrap(),
        &|| false,
    )
    .unwrap();
    let line = service
        .lines
        .iter()
        .find(|line| {
            line.reference == "176"
                && line
                    .stops
                    .get(3)
                    .is_some_and(|s| s.name == "Švandovo divadlo")
        })
        .expect("176 via Švandovo divadlo in SOP_PRAGUE_DATA")
        .clone();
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
    let mut scene = bus_scene(index, id, cooked);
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
        step_bus(&mut scene, &mut traffic, bus, world, &input, false);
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
            parked_cars: None,
            external_cars: &[],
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
