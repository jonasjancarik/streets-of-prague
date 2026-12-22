//! Reuse the captured road/Scene fixture; no second traffic mover.
use super::*;
use sop_core::traffic::{MotionIntent, SignalAhead, SpawnKind, SpawnOutcome, SpawnSampler};

#[test]
fn actual_drtinova_finite_traffic_restarts_from_source_stop_in_dry_and_wet() {
    drtinova_runs(
        &[
            ("hatch", 0., false),
            ("hatch", 1., false),
            ("bike", 0., false),
            ("moto", 1., false),
            ("hatch", 0., true),
            ("hatch", 1., true),
        ],
        None,
        None,
    );
}

#[test]
fn actual_drtinova_hired_taxi_brakes_for_pickup_then_restarts_on_same_body() {
    use sop_core::traffic::taxi::Firm;
    for firm in [Firm::Street, Firm::Zipp, Firm::Hopla] {
        drtinova_runs(&[("taxi", 0., false), ("taxi", 1., false)], Some(firm), None);
    }
}

// At the actual T-junction both exits of Drtinova lead onto Holeckova.
// Run the real hiring, route planning, steering, tyres and readback together.
// Each case retains the original actor, collider and all authored floor layers.
#[test]
fn actual_hired_drtinova_east() {
    use sop_core::traffic::taxi::Firm;
    for firm in [Firm::Street, Firm::Zipp, Firm::Hopla] {
        drtinova_runs(&[("taxi", 0., false), ("taxi", 1., false)], Some(firm),
            Some(("338798773>21257660>0", 37.)));
    }
}

#[test]
fn actual_hired_drtinova_west() {
    use sop_core::traffic::taxi::Firm;
    for firm in [Firm::Street, Firm::Zipp, Firm::Hopla] {
        drtinova_runs(&[("taxi", 0., false), ("taxi", 1., false)], Some(firm),
            Some(("338798773>21257657>0", 10.)));
    }
}

fn drtinova_runs(cases: &[(&str, f64, bool)], firm: Option<sop_core::traffic::taxi::Firm>,
    turn: Option<(&str, f64)>) {
    city_runs(cases, firm, turn, false);
}

// Štefánikova south to Kartouzská. The SUV in front of the hired cab
// had already stopped here before boarding. Drive independently of a taxi.
#[test]
fn actual_andel_ordinary_driver_clears_two_short_connectors() {
    city_runs(&[("suv", 0., false), ("hatch", 0., false), ("suv", 1., false)], None, None, true);
}

#[test]
fn wilsonova_rider_straddles_two_named_bridge_decks() {
    use sop_core::{driving::Car, support::Support, traffic::CityVehicle};
    let files = Files(std::env::var_os("SOP_PRAGUE_DATA").map(PathBuf::from).unwrap_or_else(||
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../public/data/praha_now")));
    let index = Arc::new(MapIndex::decode(&ready(files.read("index.json")).unwrap()).unwrap());
    let context = Arc::new(ready(sop_world::tile_sources::TileSources::fetch(&files)).unwrap());
    let tile = ready(TileBytes::fetch(&files, &index, TileId(61, 64)))
        .unwrap().build_r1(index, Some(context), None, || false).unwrap();
    let world = tile.world.as_ref();
    // Centre recorded at step 3078, heading from the departing lane.
    let (x, y, h) = (-1980.1596523818364, 3150.640518321971, 1.5175279426184876_f64);
    let z = 23.54447327929143;
    let kind = sop_core::two_wheel::Kind::Bike;
    let front = sop_world::models::cycles::wheel_geometry(kind).front;
    let (fx, fy) = (x + h.cos() * front, y + h.sin() * front);
    assert!((world.raw_level_height(x, y, 1) - z).abs() < 1e-6);
    assert!(!world.raw_level_height(fx, fy, 1).is_finite());
    assert!((world.raw_level_height(fx, fy, 0) - z).abs() > 0.25);
    assert!((world.raw_level_height(fx, fy, 2) - z).abs() < 0.025);
    let graph = DriveGraph::default();
    let ids = CityIds::new(graph.budget(), 1).unwrap();
    let mut support = Support::default();
    support.level = Some(1);
    support.height = Some(z);
    let car = Car::from_two_wheel(kind, x, y, h).unwrap();
    let mut v = CityVehicle::from_restored_cycle(graph.budget(), &ids, car, support, "#123456").unwrap();
    v.car.seat_cycle(sop_core::crowd::Look::SOURCE_SELF).unwrap();
    for angle in [h, h - std::f64::consts::PI] {
        v.car.h = angle;
        assert!(driver::rider_level_supported(&v, world));
        let p = sop_core::presentation::car_transform(&v.car, &v.support, world).unwrap();
        assert!((p.origin[2] - z).abs() < 0.25);
    }
    v.support.height = Some(z + 0.26);
    assert!(!driver::rider_level_supported(&v, world));
}

fn city_runs(cases: &[(&str, f64, bool)], firm: Option<sop_core::traffic::taxi::Firm>,
    turn: Option<(&str, f64)>, andel: bool) {
    let files =
        Files(std::env::var_os("SOP_PRAGUE_DATA").map(PathBuf::from).unwrap_or_else(||
            PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../public/data/praha_now")));
    let index = Arc::new(MapIndex::decode(&ready(files.read("index.json")).unwrap()).unwrap());
    let (id, path, entry) = if andel {
        (TileId(51, 58), "tiles/51_58.json", "317872847>9108397269>0")
    } else {
        (TileId(51, 60), "tiles/51_60.json", "338798772>338798773>0")
    };
    let raw: serde_json::Value =
        serde_json::from_slice(&ready(files.read(path)).unwrap()).unwrap();
    let context = Arc::new(ready(sop_world::tile_sources::TileSources::fetch(&files)).unwrap());
    let tile = ready(TileBytes::fetch(&files, &index, id))
        .unwrap()
        .build_r1(index.clone(), Some(context), None, || false)
        .unwrap();
    for &(kind, wet, pavement) in cases {
        let mut graph = DriveGraph::default();
        let _roads = graph
            .add_batch(serde_json::from_value(raw["drive"].clone()).unwrap())
            .unwrap();
        let edge = graph
            .edges()
            .iter()
            .find(|e| e.raw().id == entry)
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
        let mut random = || if andel { 0.65 } else { 0.25 };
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
            match traffic
                .admit_vehicle(
                    &graph,
                    candidate,
                    &mut |_| true,
                    &mut || if andel { 0.91 } else { random() },
                    Default::default(),
                )
                .unwrap()
            {
                SpawnOutcome::Spawned(id) => id,
                other => panic!("actual road constructor: {other:?}"),
            }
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
        let kerb = edge.path().at(traffic.agents()[0].route().station() + 10.);
        let mut arrived = false;
        let mut final_gap = f64::INFINITY;
        let mut remaining = f64::INFINITY;
        let steps = if turn.is_some() { 3000 } else { 960 };
        for frame in 0..steps {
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
            let rows = if matches!(kind, "hatch" | "taxi" | "suv") {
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
            let tires = if matches!(kind, "hatch" | "taxi" | "suv") {
                &row["state"]
            } else {
                &row["state"]["tires"]
            };
            assert_eq!(
                tires["applied"]["multiplier"].as_f64().unwrap(),
                1. - 0.25 * wet * weather
            );
            let at = [c.x, c.y];
            if andel && c.x < -4454. {
                let route = traffic.agents()[0].route();
                assert_eq!(route.head().raw().id, "1030966804>9108397294>0");
                let p = route.lookahead(0.).p;
                assert!((c.x - p.x).hypot(c.y - p.y) < 1.);
                assert!(sop_core::network::turn_of(c.h, p.ang).abs() < 0.2);
                assert_eq!(c.damage, 0.);
                assert!(ids.is_live(actor));
                arrived = true;
                drain(&mut scene);
                break;
            }
            if frame == 59 {
                assert!(c.speed() < 0.1);
                run_start = Some(at);
            }
            if frame == 299 {
                let a = run_start.unwrap();
                run_distance = (at[0] - a[0]).hypot(at[1] - a[1]);
            }
            if !andel && frame == 719 {
                assert!(
                    c.speed() < 0.15,
                    "real brake must stop before restart: {}",
                    c.speed()
                );
                restart_start = Some(at);
            }
            if !andel && frame == 959 {
                let a = restart_start.unwrap();
                restart_distance = (at[0] - a[0]).hypot(at[1] - a[1]);
            }
            maximum = maximum.max(c.speed());
            let frozen = (c.x, c.y, c.h, c.vx, c.vy, c.origin, c.axes);
            if let Some(firm) = firm {
                use sop_core::routing::taxi::{Pickup, Stop};
                if frame == 59 {
                    let walker = [kerb.x, kerb.y];
                    let stop = Stop::nearest(&graph, graph.edges(), walker, 30., false)
                        .unwrap()
                        .unwrap();
                    let pickup = Pickup::new(&graph, stop, Default::default()).unwrap();
                    let book =
                        |t: &Traffic| pickup.nearest_free(t, firm, walker, None).unwrap().unwrap();
                    let b = book(&traffic);
                    assert_eq!(b.id(), actor);
                    assert!(
                        scene
                            .hire_taxi(1, &graph, &mut traffic, b, &mut || panic!("pending"))
                            .is_err()
                    );
                    drain(&mut scene);
                    let b = book(&traffic);
                    assert!(
                        scene
                            .hire_taxi(2, &graph, &mut traffic, b, &mut || panic!("epoch"))
                            .is_err()
                    );
                    let b = book(&traffic);
                    let mut rolls = 0;
                    assert!(
                        scene
                            .hire_taxi(1, &graph, &mut traffic, b, &mut || {
                                rolls += 1;
                                if firm == sop_core::traffic::taxi::Firm::Zipp {
                                    0.075
                                } else {
                                    0.975
                                }
                            })
                            .unwrap()
                    );
                    assert_eq!(rolls, usize::from(firm.app()));
                    let after = scene.r2_status();
                    let new = &after["nearby_four_wheel"][0];
                    for field in ["id", "body_handle"] {
                        assert_eq!(row[field], new[field]);
                    }
                    for field in [
                        "model",
                        "wheel_rotation",
                        "wheel_steering",
                        "wheel_contact",
                        "angular_velocity",
                    ] {
                        assert!(!new["readback"][field].is_null());
                        assert_eq!(row["readback"][field], new["readback"][field]);
                    }
                    for i in 0..3 {
                        assert!(
                            (row["readback"]["linear_velocity"][i].as_f64().unwrap()
                                - new["readback"]["linear_velocity"][i].as_f64().unwrap())
                            .abs()
                                < 1e-9
                        );
                    }
                    let mass = new["readback"]["mass"].as_f64().unwrap();
                    assert!((traffic.agents()[0].vehicle().car.mass() - mass).abs() < 1e-8);
                    if firm.app() {
                        assert!((row["readback"]["mass"].as_f64().unwrap() - mass).abs() > 10.);
                    }
                    eprintln!("taxi {firm:?} wet={wet} mass={mass}");
                } else if frame == 719 {
                    let a = &traffic.agents()[0];
                    let order = a.taxi_order().unwrap();
                    let left = order.stop.left(a.route());
                    let gap = (at[0] - kerb.x).hypot(at[1] - kerb.y);
                    assert!(
                        a.hired() && order.final_stop && left < 2. && gap < 2.,
                        "left={left} gap={gap}"
                    );
                    let p = if let Some((id, station)) = turn {
                        graph.edges().iter().find(|e| e.raw().id == id).unwrap().path().at(station)
                    } else {
                        edge.path().at(edge.path().length() - 12.)
                    };
                    let goal = [p.x, p.y];
                    let dest = Stop::nearest(&graph, graph.edges(), goal, 100., true)
                        .unwrap()
                        .unwrap();
                    if let Some((id, _)) = turn {
                        assert_eq!(dest.edge().raw().id, id, "Source nearest street");
                    }
                    assert!(
                        traffic
                            .route_taxi(&graph, actor, Some(dest), goal, &mut random)
                            .unwrap()
                    );
                }
            }
            let stop = frame < 59 || (!andel && kind != "taxi" && (299..719).contains(&frame));
            let mut near = |_, _, _: &mut ObstacleBuffer| Ok(());
            let mut signal = |_: &sop_core::routing::Route, _, _, app: bool| {
                assert_eq!(app, frame >= 59 && firm.is_some_and(|f| f.app()));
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
                signals: SignalProvider::Driver(&mut signal),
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
            if frame > 719 && let Some((id, _)) = turn {
                let order = a.taxi_order().unwrap();
                let p = order.stop.point();
                remaining = order.stop.left(a.route());
                final_gap = (c.x - p.x).hypot(c.y - p.y);
                assert_eq!(
                    tile.world.road_at(c.x, c.y), Some(true),
                    "taxi outside the actual carriageway on {id} at {frame} ({}, {})", c.x, c.y
                );
                if order.final_stop && remaining < 2. && c.speed() < 0.5 {
                    assert_eq!(order.stop.edge().raw().id, id);
                    assert_eq!(a.route().head().raw().id, id);
                    assert!(final_gap < 2., "physical arrival {id} gap={final_gap}");
                    eprintln!("arrival {id} wet={wet} {firm:?} step={frame} gap={final_gap:.3} speed={:.3} damage={:.3}",c.speed(), c.damage);
                    assert_eq!(c.damage, 0., "physical driver damaged an unopposed taxi");
                    arrived = true;
                    drain(&mut scene);
                    break;
                }
            }
            intent = a.motion_intent();
            if a.taxi_order().is_some() {
                driver::taxi_surface::approach(a, tile.world.as_ref(), &mut intent);
            }
            let ctl = ridden::controls(c, Some(driver::Intent::Traffic(intent)))
                .unwrap()
                .unwrap();
            assert!(ctl.cap.is_none());
            assert_eq!(ctl.handbrake, intent.speed == 0.);
            if frame != 59 || firm.is_none() {
                drain(&mut scene);
            }
            traffic.track_support(tile.world.as_ref()).unwrap();
        }
        if andel {
            assert!(arrived, "{kind} wet={wet} missed physical junction exit");
            continue;
        }
        assert!(turn.is_none() || arrived,
            "physical arrival missing {firm:?} {turn:?} wet={wet} left={remaining} gap={final_gap}");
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
            "actual Drtinova {kind} wet={wet}: run={run_distance:.3}m restart={restart_distance:.3}m max={maximum:.3}m/s; full-ID={actor:?}, same body for {} sole Scene steps", scene.steps()
        );
    }
}
