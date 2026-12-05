//! Reuse the captured road/Scene fixture; no second traffic mover.
use super::*;
use sop_core::traffic::{MotionIntent, SignalAhead, SpawnKind, SpawnOutcome, SpawnSampler};

#[test]
fn actual_drtinova_finite_traffic_restarts_from_source_stop_in_dry_and_wet() {
    let files =
        Files(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../public/data/praha_now"));
    let index = Arc::new(MapIndex::decode(&ready(files.read("index.json")).unwrap()).unwrap());
    let id = TileId(51, 60);
    let raw: serde_json::Value =
        serde_json::from_slice(&ready(files.read("tiles/51_60.json")).unwrap()).unwrap();
    let context = Arc::new(ready(sop_world::tile_sources::TileSources::fetch(&files)).unwrap());
    let tile = ready(TileBytes::fetch(&files, &index, id))
        .unwrap()
        .build_r1(index.clone(), Some(context), None, || false)
        .unwrap();
    for (kind, wet, pavement) in [
        ("hatch", 0., false),
        ("hatch", 1., false),
        ("bike", 0., false),
        ("moto", 1., false),
        ("hatch", 0., true),
        ("hatch", 1., true),
    ] {
        let mut graph = DriveGraph::default();
        let _roads = graph
            .add_batch(serde_json::from_value(raw["drive"].clone()).unwrap())
            .unwrap();
        let edge = graph
            .edges()
            .iter()
            .find(|e| e.raw().id == "338798772>338798773>0")
            .unwrap()
            .clone();
        let sampler =
            SpawnSampler::new(&graph, vec![edge.clone()], SpawnKind::Explicit(kind.into()))
                .unwrap();
        let ids = if pavement {
            CityIds::new_with_parked_pool(graph.budget(), 1024, 2416, 1).unwrap()
        } else {
            CityIds::new(graph.budget(), 1024).unwrap()
        };
        let mut traffic = Traffic::new(&graph, ids.clone(), TrafficLimits::default()).unwrap();
        traffic
            .prepare_controller(&graph, ControllerLimits::default())
            .unwrap();
        // Fixed constructor inputs exercise the actual Source constructors.
        // They are not a private movement RNG or a recorded trajectory.
        let mut random = || 0.25;
        let actor = if pavement {
            let pool = ids.parked_pool().unwrap();
            let station = 4. + 0.25 * (edge.path().length() - 8.);
            let p = edge.path().at(station);
            let (profile, paint) = sop_core::traffic::source_constructor_profile(
                sop_core::vehicle::FourWheelClass::Hatch,
                &mut random,
            )
            .unwrap();
            let car = sop_core::driving::Car::from_profile(
                profile,
                p.x + p.ang.sin() * 1.5,
                p.y - p.ang.cos() * 1.5,
                p.ang,
            )
            .unwrap();
            let mut support = sop_core::support::Support::default();
            support.track(tile.world.as_ref(), car.x, car.y);
            let mut count = pool.reserve_capacity(1).unwrap();
            let parked =
                sop_core::traffic::ParkedCar::from_prepared(&pool, &mut count, car, support, paint)
                    .unwrap();
            let id = parked.id();
            let run = sop_core::traffic::PavementRun::choose(
                parked.car(),
                edge.clone(),
                station,
                &mut random,
            )
            .unwrap()
            .expect("actual captured Drtinova has a full Source pavement run");
            let activation = parked.prepare_activation(graph.budget()).unwrap();
            let adoption = traffic
                .prepare_pavement(&graph, &pool, id, parked.car(), &run, &mut random)
                .unwrap();
            let vehicle = parked
                .activate(activation)
                .unwrap_or_else(|_| panic!("actual parked activation"));
            traffic.adopt_pavement(vehicle, adoption).unwrap();
            assert!(traffic.agents()[0].on_pavement());
            assert!(traffic.agents()[0].vehicle().pavement_driver());
            assert!(id.slot() >= 3440);
            id
        } else {
            let candidate = traffic
                .prepare_candidate(&graph, &sampler, &mut random, &mut |_, _, _| true)
                .unwrap()
                .unwrap();
            let actor = match traffic
                .admit_vehicle(
                    &graph,
                    candidate,
                    &mut |_| true,
                    &mut random,
                    Default::default(),
                )
                .unwrap()
            {
                SpawnOutcome::Spawned(id) => id,
                other => panic!("actual road constructor: {other:?}"),
            };
            actor
        };
        traffic.track_support(tile.world.as_ref()).unwrap();
        let assets = Arc::new(
            bins::Assets::prepare(Arc::new(
                sop_world::models::furniture_bins::PreparedBins::prepare().unwrap(),
            ))
            .unwrap(),
        );
        let mut scene = Box::new(
            Scene::new(
                1,
                index.clone(),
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
        let input = actors::Inputs::default();
        let initial = traffic.agents()[0].motion_intent();
        assert!(
            ridden::controls(
                &traffic.agents()[0].vehicle().car,
                Some(driver::Intent::Traffic(initial))
            )
            .is_ok()
        );
        let mut intent = MotionIntent {
            speed: 0.,
            braking: true,
            ..initial
        };
        let mut handle = None;
        let mut run_start = None;
        let mut restart_start = None;
        let mut run_distance = 0.;
        let mut restart_distance = 0.;
        let mut maximum: f64 = 0.;
        for frame in 0..960 {
            {
                let v = traffic.vehicle_mut(actor).unwrap();
                let prepared = vec![Some(ridden::Prepared {
                    matrix: matrix(v, tile.world.as_ref()),
                    vehicle: v,
                    intent: Some(driver::Intent::Traffic(intent)),
                })];
                scene.set_r2_ridden_footprints(&prepared).unwrap();
                scene.prepare_r2_original(1, None, &input).unwrap();
                scene.prepare_r2_ridden(1, &prepared, &[]).unwrap();
            }
            {
                let v = traffic.vehicle_mut(actor).unwrap();
                let m = matrix(v, tile.world.as_ref());
                let mut borrowed = vec![Some(ridden::Input {
                    vehicle: v,
                    matrix: m,
                    intent: Some(driver::Intent::Traffic(intent)),
                })];
                scene
                    .run_r2_without_original(
                        1,
                        None,
                        &input,
                        sop_core::vehicle::RoadConditions {
                            wet,
                            ..Default::default()
                        },
                        &mut borrowed,
                    )
                    .unwrap();
            }
            assert_eq!(scene.steps(), frame + 1);
            let status = scene.r2_status();
            let rows = if kind == "hatch" {
                &status["nearby_four_wheel"]
            } else {
                &status["ridden_bikes"]
            };
            let row = &rows[0];
            assert_eq!(row["id"], serde_json::to_value(actor).unwrap());
            if let Some(old) = &handle {
                assert_eq!(old, &row["body_handle"]);
            } else {
                handle = Some(row["body_handle"].clone());
            }
            let c = &traffic.agents()[0].vehicle().car;
            assert!(c.physical.is_none());
            assert_eq!(c.external_motion.unwrap().sequence, scene.steps());
            let weather = match c.kind() {
                sop_core::driving::VehicleKind::FourWheel(_) => {
                    c.four_wheel().unwrap().physical_spec.weather
                }
                sop_core::driving::VehicleKind::TwoWheel(k) => {
                    sop_core::two_wheel::profile(k).spec().weather
                }
            };
            let tires = if kind == "hatch" {
                &row["state"]
            } else {
                &row["state"]["tires"]
            };
            assert_eq!(
                tires["applied"]["multiplier"].as_f64().unwrap(),
                1. - 0.25 * wet * weather
            );
            let at = [c.x, c.y];
            if frame == 59 {
                assert!(c.speed() < 0.1);
                run_start = Some(at);
            }
            if frame == 299 {
                let a = run_start.unwrap();
                run_distance = (at[0] - a[0]).hypot(at[1] - a[1]);
            }
            if frame == 719 {
                assert!(
                    c.speed() < 0.15,
                    "real brake must stop before restart: {}",
                    c.speed()
                );
                restart_start = Some(at);
            }
            if frame == 959 {
                let a = restart_start.unwrap();
                restart_distance = (at[0] - a[0]).hypot(at[1] - a[1]);
            }
            maximum = maximum.max(c.speed());
            let frozen = (c.x, c.y, c.h, c.vx, c.vy, c.origin, c.axes);
            let stop = frame < 59 || (299..719).contains(&frame);
            let mut near = |_, _, _: &mut ObstacleBuffer| Ok(());
            let mut signal = |_: &sop_core::routing::Route, _, _| {
                Ok(SignalAhead {
                    distance: if stop { 0. } else { f64::INFINITY },
                    held: stop,
                })
            };
            let mut source = ControllerInputs {
                near: &mut near,
                parked_cars: None,
                external_cars: &[],
                emergencies: &[],
                signals: SignalProvider::Query(&mut signal),
            };
            traffic
                .update_guarded_with_external(
                    &graph,
                    DT,
                    &mut source,
                    &mut random,
                    &mut |_| true,
                    &mut |_| true,
                )
                .unwrap();
            let a = &traffic.agents()[0];
            let c = &a.vehicle().car;
            assert_eq!(
                (c.x, c.y, c.h, c.vx, c.vy, c.origin, c.axes),
                frozen,
                "Source AI must not move its finite chassis"
            );
            intent = a.motion_intent();
            let ctl = ridden::controls(c, Some(driver::Intent::Traffic(intent)))
                .unwrap()
                .unwrap();
            assert!(ctl.cap.is_none());
            assert_eq!(ctl.handbrake, intent.speed == 0.);
            drain(&mut scene);
            traffic.track_support(tile.world.as_ref()).unwrap();
        }
        assert!(
            run_distance > 2.,
            "Source positive intent must move actual {kind}: {run_distance}"
        );
        assert!(
            restart_distance > 2.,
            "same body must restart after real stop: {restart_distance}"
        );
        assert!(ids.is_live(actor));
        eprintln!(
            "actual Drtinova {kind} wet={wet}: run={run_distance:.3}m restart={restart_distance:.3}m max={maximum:.3}m/s; full-ID={actor:?}, same body for960 sole Scene steps"
        );
    }
}
