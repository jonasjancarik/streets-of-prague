//! Real road geometry, R2 control and fixed traffic obstacles from line 9.
use super::*;

struct StreetDriver {
    scene: Box<Scene>,
    graph: DriveGraph,
    _roads: sop_core::network::DriveBatch,
    traffic: Traffic,
    world: Arc<sop_world::bounded::World>,
    actor: sop_core::city_identity::CityActorId,
    input: actors::Inputs,
}

fn street_driver(id: TileId, entry: &str, kind: &str, sample: f64) -> StreetDriver {
    use sop_core::traffic::{SpawnKind, SpawnOutcome, SpawnSampler};
    let files = bus_files();
    let index = Arc::new(MapIndex::decode(&ready(files.read("index.json")).unwrap()).unwrap());
    let path = format!("tiles/{}_{}.json", id.0, id.1);
    let raw: serde_json::Value =
        serde_json::from_slice(&ready(files.read(&path)).unwrap()).unwrap();
    let mut graph = DriveGraph::default();
    let _roads = graph
        .add_batch(serde_json::from_value(raw["drive"].clone()).unwrap())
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
    let edge = graph
        .edges()
        .iter()
        .find(|e| e.raw().id == entry)
        .unwrap()
        .clone();
    let sampler =
        SpawnSampler::new(&graph, vec![edge.clone()], SpawnKind::Explicit(kind.into())).unwrap();
    let mut random = || sample;
    let SpawnOutcome::Spawned(actor) = traffic
        .spawn(
            &graph,
            &sampler,
            &mut random,
            &mut |_, _, _| true,
            &mut |_| true,
        )
        .unwrap()
    else {
        panic!("road constructor {kind}")
    };
    traffic.track_support(world).unwrap();
    assert!(ridden::admitted(&traffic.vehicle_mut(actor).unwrap().car));
    let input = actors::Inputs::default();
    scene.prepare_r2_original(1, None, &input).unwrap();
    StreetDriver {
        scene,
        graph,
        _roads,
        traffic,
        world: tile.world.clone(),
        actor,
        input,
    }
}

// On the western approach the Source path follower still owns the
// sedan. Use the actual upstream tile and keep the three opposing
// sections at the observed Senovážné stop beyond the next seam.
#[test]
fn actual_senovazne_approach_takes_its_track_before_rigid_contact() {
    use sop_core::traffic::{Obstacle, ObstacleKind};
    let StreetDriver { graph, _roads, mut traffic, world, actor, .. } =
        street_driver(TileId(59, 63), "25655163>25655180>0", "sedan", 0.26);
    let world = world.as_ref();
    let tram = [
        (-2280.51002, 2942.73679, -2.80568542_f64),
        (-2290.37599, 2939.29220, -2.80568542),
        (-2300.24195, 2935.84761, -2.80568542),
    ];
    let mut random = || 0.26;
    let mut previous = None::<f64>;
    for _ in 0..780 {
        let mut near = |_, _, buffer: &mut ObstacleBuffer| {
            for (x, y, h) in tram {
                let (s, f) = h.sin_cos();
                for i in -3..=3 {
                    let u = i as f64 * (5.1 - 1.25) / 3.;
                    buffer.push_rail(
                        Obstacle {
                            x: x + f * u,
                            y: y + s * u,
                            z: None,
                            r: 1.25,
                            vx: 0.,
                            vy: 0.,
                            kind: ObstacleKind::Tram,
                            car_key: None,
                            piece_key: None,
                        },
                        [f, s],
                    )?;
                }
            }
            Ok(())
        };
        let mut source = ControllerInputs {
            near: &mut near,
            parked_cars: None,
            external_cars: &[],
            emergencies: &[],
            signals: SignalProvider::Street {
                lights: None,
                rail_queue: &mut |_, _| Ok(None),
                rail_aim: &|a, at, tangent, right| {
                    sop_core::traffic::rail_crossing::paired_street(a, at, tangent, right, world)
                },
            },
        };
        traffic
            .update_guarded_with_external(
                &graph,
                DT,
                &mut source,
                &mut random,
                &mut |_| true,
                &mut |_| false,
            )
            .unwrap();
        let a = &traffic.agents()[0];
        let c = &a.vehicle().car;
        assert_eq!(a.vehicle().id(), actor);
        assert!(c.external_motion.is_none());
        let p = a.route().lookahead(0.).p;
        let side = (c.x - p.x) * p.ang.sin() - (c.y - p.y) * p.ang.cos();
        if let Some(old) = previous {
            assert!((side - old).abs() <= 1.61 * DT);
        }
        previous = Some(side);
        if c.x > -2318. {
            let (x, y, h) = tram[2];
            let across = ((c.y - y) * h.cos() - (c.x - x) * h.sin()).abs();
            assert!(side > 0.8 && side < 1.35 && across > 2.85,
                "approach {} {} side {side} track {across}", c.x, c.y);
            return;
        }
    }
    let c = &traffic.vehicle_mut(actor).unwrap().car;
    panic!("approach held {} {} {previous:?}", c.x, c.y);
}

// The stopped 15T at Senovážné náměstí. Follow its actual three
// section axes and present the same seven circles per section to the driver.
#[test]
fn actual_sedan_passes_the_opposing_tram_on_senovazne() {
    use sop_core::traffic::{Obstacle, ObstacleKind};
    let StreetDriver {
        mut scene,
        graph,
        _roads,
        mut traffic,
        world,
        actor,
        input,
    } = street_driver(TileId(60, 64), "25655163>25655180>0", "sedan", 0.69);
    let world = world.as_ref();
    let mut random = || 0.69;
    let tram = [
        (-2226.84470, 2953.10933, 3.11088837_f64),
        (-2237.27446, 2952.96494, -3.07981603),
        (-2247.66045, 2951.90194, -2.99724416),
    ];
    let mut minimum = f64::INFINITY;
    let mut east = false;
    for frame in 0..3600 {
        let request = traffic.agents()[0].motion_intent();
        step_driver(&mut scene, &mut traffic, actor, world, &input, request);
        let mut near = |_, _, buffer: &mut ObstacleBuffer| {
            for (x, y, h) in tram {
                let (s, f) = h.sin_cos();
                for i in -3..=3 {
                    let u = i as f64 * (5.1 - 1.25) / 3.;
                    buffer.push_rail(
                        Obstacle {
                            x: x + f * u,
                            y: y + s * u,
                            z: None,
                            r: 1.25,
                            vx: 0.,
                            vy: 0.,
                            kind: ObstacleKind::Tram,
                            car_key: None,
                            piece_key: None,
                        },
                        [f, s],
                    )?;
                }
            }
            Ok(())
        };
        let mut source = ControllerInputs {
            near: &mut near,
            parked_cars: None,
            external_cars: &[],
            emergencies: &[],
            signals: SignalProvider::Street {
                lights: None,
                rail_queue: &mut |_, _| Ok(None),
                rail_aim: &|a, at, tangent, right| {
                    sop_core::traffic::rail_crossing::paired_street(a, at, tangent, right, world)
                },
            },
        };
        traffic
            .update_guarded_with_external(
                &graph,
                DT,
                &mut source,
                &mut random,
                &mut |_| true,
                &mut |a| a.vehicle().id() == actor,
            )
            .unwrap();
        let a = &traffic.agents()[0];
        let c = &a.vehicle().car;
        drain(&mut scene);
        for (x, y, h) in tram {
            let (s, f) = h.sin_cos();
            let (sin, cos) = (c.h - h).sin_cos();
            let d = c.dimensions();
            let along = ((c.x - x) * f + (c.y - y) * s).abs()
                - 5.1
                - 0.5 * (cos.abs() * d.length + sin.abs() * d.width);
            let across = ((c.y - y) * f - (c.x - x) * s).abs()
                - 1.25
                - 0.5 * (sin.abs() * d.length + cos.abs() * d.width);
            minimum = minimum.min(along.max(across));
        }
        east |= a.route().head().raw().id == "8346382207>25655177>0";
        if c.x > -2219. {
            assert!(east);
            eprintln!("Senovazne passed in {frame} steps with clearance={minimum:.3}");
            assert!(minimum > 0.25, "side clearance {minimum}");
            return;
        }
    }
    panic!("did not pass the tram, minimum clearance {minimum}");
}

#[test]
fn actual_garbage_queue_on_vodickova_leaves_the_running_line_clear() {
    use sop_core::{
        traffic::{CarKey, CarMode, ExternalCar, Obstacle, ObstacleKind},
        vehicle::{FourWheelClass, profile},
    };
    let StreetDriver {
        mut scene,
        graph,
        _roads,
        mut traffic,
        world,
        actor,
        input,
    } = street_driver(TileId(57, 61), "25655303>4747985386>0", "garbage", 0.52);
    let world = world.as_ref();
    let mut random = || 0.52;
    let _round = traffic.configure_refuse(actor).unwrap();
    // The hatch waiting to turn, and the final kerbside car before it,
    // from the same observation. Leave them stationary for the queue.
    let car = |class, x, y, h| {
        sop_core::driving::Car::from_profile(profile(class, None).unwrap(), x, y, h).unwrap()
    };
    let bodies = [
        car(FourWheelClass::Hatch, -2899.749126, 2417.197557, 1.158689),
        car(FourWheelClass::Sedan, -2914.354235, 2396.116192, 0.891230),
    ];
    let metadata = [0, 1].map(|i| ExternalCar {
        key: [CarKey(30064771148), CarKey((5u64 << 32) + 6915)][i],
        mode: [CarMode::Traffic, CarMode::Loose][i],
        h: bodies[i].h,
        length: bodies[i].dimensions().length,
        working: false,
        bin_round: false,
    });
    let mut nearest = f64::INFINITY;
    for frame in 0..1200 {
        let request = traffic.agents()[0].motion_intent();
        step_driver(&mut scene, &mut traffic, actor, world, &input, request);
        let mut near = |_, _, buffer: &mut ObstacleBuffer| {
            for (i, c) in bodies.iter().enumerate() {
                for along in c.collision_offsets() {
                    buffer.push(Obstacle {
                        x: c.x + along * c.h.cos(),
                        y: c.y + along * c.h.sin(),
                        z: Some([17.48180, 17.51519][i]),
                        r: c.collision_radius(),
                        vx: 0.,
                        vy: 0.,
                        kind: ObstacleKind::Car,
                        car_key: Some(metadata[i].key),
                        piece_key: None,
                    })?;
                }
            }
            Ok(())
        };
        let mut source = ControllerInputs {
            near: &mut near,
            parked_cars: None,
            external_cars: &metadata,
            emergencies: &[],
            signals: SignalProvider::Street {
                lights: None,
                rail_queue: &mut |_, _| Ok(None),
                rail_aim: &|a, at, tangent, right| {
                    sop_core::traffic::rail_crossing::queue_line(a, at, tangent, right, world)
                },
            },
        };
        traffic
            .update_guarded_with_external(
                &graph,
                DT,
                &mut source,
                &mut random,
                &mut |_| true,
                &mut |a| a.vehicle().id() == actor,
            )
            .unwrap();
        let a = &traffic.agents()[0];
        let c = &a.vehicle().car;
        drain(&mut scene);
        for b in &bodies {
            for s in c.collision_offsets() {
                for t in b.collision_offsets() {
                    let x = c.x + s * c.h.cos() - b.x - t * b.h.cos();
                    let y = c.y + s * c.h.sin() - b.y - t * b.h.sin();
                    nearest = nearest.min(x.hypot(y) - c.collision_radius() - b.collision_radius());
                }
            }
        }
        let (s, f) = 0.8804113772530959_f64.sin_cos();
        let delta = c.h - 0.8804113772530959;
        let lateral = (c.x + 2915.71053855) * s - (c.y - 2402.19160222) * f;
        let side = lateral
            - c.dimensions().length * 0.5 * delta.sin().abs()
            - c.dimensions().width * 0.5 * delta.cos().abs()
            - 1.25;
        if frame == 1199 {
            assert!(c.speed() < 0.1 && (c.y - 2411.4).abs() < 3.);
            assert!(nearest > 0.25, "road clearance {nearest}");
            assert!(side > 0.25, "rail clearance {side}");
        }
    }
}

// Two seated drivers at the crossing after Hlušičkova. Use the actual
// street and the bumper contact pose as the initial conditions. The
// fixed sedan is a clearance constraint throughout, never moved by us.
#[test]
fn actual_vodickova_driver_rejoins_with_the_same_solved_car_and_stops_in_queue() {
    use sop_core::{
        driving::Car,
        traffic::{CarKey, CarMode, ExternalCar, MotionIntent, Obstacle, ObstacleKind},
        vehicle::{FourWheelClass, profile},
    };
    let StreetDriver { mut scene, graph, _roads, mut traffic, world, actor, input } =
        street_driver(TileId(57, 61), "4747985386>25655303>0", "mini", 0.27);
    let world = world.as_ref();
    let (x, y, h) = (-2921.4848879962806, 2399.2607463984023, -2.403930837471726_f64);
    let v = traffic.vehicle_mut(actor).unwrap();
    // Keep the actual traffic constructor variant. A generic Mini
    // without a variant is not an admitted R2 road body.
    v.car.x = x;
    v.car.y = y;
    v.car.h = h;
    v.car.vx = 0.;
    v.car.vy = 0.;
    v.car.damage = 2.;
    assert!(ridden::admitted(&v.car));
    let held = MotionIntent {
        speed: 0., heading: h, target: [x + h.cos() * 3., y + h.sin() * 3.], braking: true,
    };
    for _ in 0..120 {
        traffic.track_support(world).unwrap();
        step_driver(&mut scene, &mut traffic, actor, world, &input, held);
        drain(&mut scene);
    }
    let mut vehicle = traffic.detach_after_body_contact(actor).unwrap();
    assert!(vehicle.complete_source_contact_release());
    vehicle.publish_source_loose().unwrap();
    let before = &vehicle.car;
    let stamp = before.external_motion.unwrap();
    let pose = (before.x, before.y, before.h, before.damage);
    let mut random = || 0.27;
    assert!(traffic.rejoin_shared_lane(&graph, vehicle, &mut random).is_ok());
    let a = &traffic.agents()[0];
    assert_eq!(a.vehicle().id(), actor);
    let c = &a.vehicle().car;
    let m = c.external_motion.unwrap();
    assert_eq!((m.owner, m.sequence), (stamp.owner, stamp.sequence));
    assert_eq!((c.x, c.y, c.h, c.damage), pose);
    let traffic_ahead = graph.edges().iter()
        .find(|e| e.raw().id == "4747985386>25655303>0").unwrap().path().at(54.);
    let other = Car::from_profile(profile(FourWheelClass::Hatch, None).unwrap(),
        traffic_ahead.x, traffic_ahead.y, traffic_ahead.ang).unwrap();
    let car = ExternalCar {
        key: CarKey(30064771148), mode: CarMode::Traffic, h: other.h,
        length: other.dimensions().length, working: false, bin_round: false,
    };
    let mut near = |_, _, buffer: &mut ObstacleBuffer| {
        for along in other.collision_offsets() {
            buffer.push(Obstacle {
                x: other.x + along * other.h.cos(), y: other.y + along * other.h.sin(),
                z: Some(17.46), r: other.collision_radius(), vx: 0., vy: 0.,
                kind: ObstacleKind::Car, car_key: Some(car.key), piece_key: None,
            })?;
        }
        Ok(())
    };
    for frame in 0..720 {
        let mut source = ControllerInputs {
            near: &mut near, parked_cars: None, external_cars: std::slice::from_ref(&car),
            emergencies: &[],
            signals: SignalProvider::Street {
                lights: None, rail_queue: &mut |_, _| Ok(None),
                rail_aim: &|a, at, tangent, right| {
                    sop_core::traffic::rail_crossing::queue_line(a, at, tangent, right, world)
                },
            },
        };
        traffic.update_guarded_with_external(
            &graph, DT, &mut source, &mut random, &mut |_| true, &mut |a| a.vehicle().id() == actor,
        ).unwrap();
        let request = traffic.agents()[0].motion_intent();
        step_driver(&mut scene, &mut traffic, actor, world, &input, request);
        drain(&mut scene);
        let v = traffic.agents()[0].vehicle();
        assert_eq!(v.id(), actor);
        let c = &v.car;
        assert_eq!(c.damage, pose.3);
        assert_eq!(c.external_motion.unwrap().sequence, stamp.sequence + frame + 1);
        let gap = (other.x - c.x).hypot(other.y - c.y)
            - (other.dimensions().length + c.dimensions().length) * 0.5;
        let progress = (c.x - x).hypot(c.y - y);
        assert!(gap > 0., "queue contact at frame {frame}");
        if progress > 15. && c.speed() < 0.1 && gap < 6. {
            return;
        }
    }
    let c = &traffic.agents()[0].vehicle().car;
    panic!("failed to reach a safe stop: {} {} {}", c.x, c.y, c.speed());
}

// Vodičkova at Školská. The through lane shifts between the two map
// edges. Two lightly damaged cars came to rest side by side near the
// join. Both must keep their actual wheels and see each other on restart.
#[test]
fn actual_vodickova_pair_restarts_across_the_lateral_shift() {
    use sop_core::{
        driving::Car,
        traffic::{CarKey, MotionIntent, Obstacle, ObstacleKind, SpawnKind, SpawnOutcome, SpawnSampler},
    };
    let StreetDriver { mut scene, graph, _roads, mut traffic, world, actor, input } =
        street_driver(TileId(57, 61), "415004424>415004426>0", "hatch", 0.63);
    let world = world.as_ref();
    let edge = graph.edges().iter().find(|e| e.raw().id == "415004426>25655304>0").unwrap();
    let sampler = SpawnSampler::new(
        &graph, vec![edge.clone()], SpawnKind::Explicit("suv".into()),
    ).unwrap();
    let mut random = || 0.37;
    let SpawnOutcome::Spawned(other) = traffic.spawn(
        &graph, &sampler, &mut random, &mut |_, _, _| true, &mut |_| true,
    ).unwrap() else { panic!("second driver") };
    let starts = [
        (actor, -3014.117307765979, 2278.3825158065833, 1.0518362611965226, 2.),
        (other, -3012.1314635112108, 2277.4248709402477, 1.2509895338247565, 1.),
    ];
    for (id, x, y, h, damage) in starts {
        let c = &mut traffic.vehicle_mut(id).unwrap().car;
        (c.x, c.y, c.h, c.damage) = (x, y, h, damage);
        (c.vx, c.vy) = (0., 0.);
        assert!(ridden::admitted(c));
    }
    for frame in 0..1320 {
        traffic.track_support(world).unwrap();
        if frame == 120 {
            for (id, ..) in starts {
                let mut v = traffic.detach_after_body_contact(id).unwrap();
                assert!(v.complete_source_contact_release());
                v.publish_source_loose().unwrap();
                let before = (v.car.x, v.car.y, v.car.h, v.car.damage);
                assert!(traffic.rejoin_shared_lane(&graph, v, &mut random).is_ok(), "rejoin {id:?}");
                let c = &traffic.vehicle_mut(id).unwrap().car;
                assert_eq!((c.x, c.y, c.h, c.damage), before);
            }
        }
        if frame >= 120 {
            let mut cars = Vec::new();
            for a in traffic.agents() {
                let v = a.vehicle();
                let c = &v.car;
                for u in c.collision_offsets() {
                    cars.push(Obstacle {
                        x: c.x + u * c.h.cos(), y: c.y + u * c.h.sin(), z: v.support.height,
                        r: c.collision_radius(), vx: c.vx, vy: c.vy, kind: ObstacleKind::Car,
                        car_key: Some(CarKey(v.id().encoded())), piece_key: None,
                    });
                }
            }
            let mut near = |_, _, buffer: &mut ObstacleBuffer| {
                for &o in &cars { buffer.push(o)?; }
                Ok(())
            };
            let mut source = ControllerInputs {
                near: &mut near, parked_cars: None, external_cars: &[], emergencies: &[],
                signals: SignalProvider::Street {
                    lights: None, rail_queue: &mut |_, _| Ok(None),
                    rail_aim: &|a, at, tangent, right| {
                        sop_core::traffic::rail_crossing::queue_line(a, at, tangent, right, world)
                    },
                },
            };
            traffic.update_guarded_with_external(
                &graph, DT, &mut source, &mut random, &mut |_| true, &mut |_| true,
            ).unwrap();
        }
        assert_eq!(traffic.agents().len(), 2);
        let requests: Vec<_> = traffic.agents().iter().map(|a| {
            let v = a.vehicle();
            let c = &v.car;
            let command = if frame < 120 {
                MotionIntent {
                    speed: 0., heading: c.h, braking: true,
                    target: [c.x + c.h.cos() * 3., c.y + c.h.sin() * 3.],
                }
            } else {
                a.motion_intent()
            };
            (v.id(), Some(driver::Intent::Traffic(command)))
        }).collect();
        let intent = |v: &sop_core::traffic::CityVehicle| {
            requests.iter().find(|p| p.0 == v.id()).unwrap().1
        };
        {
            let prepared: Vec<_> = traffic.agents().iter().map(|a| {
                let v = a.vehicle();
                Some(ridden::Prepared {
                    vehicle: v, matrix: matrix(v, world), intent: intent(v),
                })
            }).collect();
            scene.set_r2_ridden_footprints(&prepared).unwrap();
            scene.prepare_r2_original(1, None, &input).unwrap();
            scene.prepare_r2_ridden(1, &prepared, &[]).unwrap();
        }
        {
            let mut moved: Vec<_> = traffic.vehicles_mut().map(|v| {
                Some(ridden::Input { matrix: matrix(v, world), intent: intent(v), vehicle: v })
            }).collect();
            scene.run_r2_without_original(1, None, &input, Default::default(), &mut moved).unwrap();
        }
        drain(&mut scene);
        let a = traffic.agents();
        let c = &a[0].vehicle().car;
        let car = &a[1].vehicle().car;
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
                gap = gap.max(distance - extent(c) - extent(car));
            }
        }
        assert!(gap > 0., "pair gap {gap} at frame {frame}");
        let mut clear = true;
        for (id, x, y, _, damage) in starts {
            let car = &traffic.vehicle_mut(id).unwrap().car;
            assert_eq!(car.external_motion.unwrap().sequence, scene.steps());
            assert_eq!(car.damage, damage);
            clear &= (car.x - x).hypot(car.y - y) > 14.;
        }
        if clear { return; }
    }
    for a in traffic.agents() {
        let c = &a.vehicle().car;
        eprintln!("pair {:?} at {} {} {} {:?}", a.vehicle().id(), c.x, c.y, c.h, a.motion_intent());
    }
    panic!("pair did not clear");
}

#[test]
fn actual_hatch_can_back_away_and_clear_both_tracks_after_hlusickova() {
    use sop_core::{
        driving::Car,
        traffic::{
            MotionIntent,
            rail_crossing::{Corridor, reposition::{Action, Reposition}},
        },
        vehicle::{FourWheelClass, profile},
    };
    let StreetDriver {
        mut scene,
        graph: _graph,
        _roads,
        mut traffic,
        world,
        actor,
        input,
    } = street_driver(TileId(25, 53), "10025607499>26005145>0", "hatch", 0.52);
    let world = world.as_ref();
    let hatch = Car::from_profile(
        profile(FourWheelClass::Hatch, None).unwrap(),
        -10883.584590378347,
        378.930588901666,
        1.7984985276125547,
    )
    .unwrap();
    let sedan = Car::from_profile(
        profile(FourWheelClass::Sedan, None).unwrap(),
        -10881.638665649703,
        382.85648528832803,
        -2.5417506680749034,
    )
    .unwrap();
    let tracks: [&[[f64; 2]]; 2] = [
        &[[-10891.88, 376.8], [-10886.12, 375.82], [-10877.93, 375.34], [-10869.8, 375.96]],
        &[[-10872.15, 378.95], [-10880.24, 378.62], [-10884.16, 378.87], [-10892.3, 380.22]],
    ];
    let clear = |lane: Corridor| lane.crossing(tracks).and_then(|l| l.paved_exit(world));
    assert!(clear(Corridor::new(&hatch)).unwrap().car(0., &sedan));
    assert!(clear(Corridor::backing(&hatch)).is_none());
    let turn = Reposition::new(&hatch, &sedan).unwrap();
    assert!(turn.paved(world));
    assert!(!clear(turn.exit()).unwrap().car(0., &sedan));
    traffic.vehicle_mut(actor).unwrap().car = hatch;
    let mut through: Option<Corridor> = None;
    let mut held = 0;
    for frame in 0..1500 {
        traffic.track_support(world).unwrap();
        let c = &traffic.agents()[0].vehicle().car;
        let brake = MotionIntent {
            heading: c.h,
            target: [c.x, c.y],
            speed: 0.,
            braking: true,
        };
        let request = if let Some(lane) = through {
            let [u, _] = lane.local(c.x, c.y);
            assert!(lane.paved(world, u));
            assert!(!lane.car(u, &sedan));
            if let Some(request) = lane.pedal(c.x, c.y, c.h) {
                request
            } else {
                assert!(u >= lane.distance());
                held += 1;
                brake
            }
        } else {
            match turn.action(c, &sedan).unwrap_or_else(|| {
                panic!("reverse {frame}: ({:.3},{:.3}) h={:.4} v={:.3}", c.x,c.y,c.h,c.speed())
            }) {
                Action::Reverse(request) => request,
                Action::Brake => brake,
                Action::Forward => {
                    let lane = clear(Corridor::new(c)).expect("paved forward exit");
                    assert!(!lane.car(0., &sedan));
                    eprintln!("Hlusickova reverse {frame} h={:.4}, forward {:.2} m", c.h, lane.distance());
                    through = Some(lane);
                    brake
                }
            }
        };
        step_driver(&mut scene, &mut traffic, actor, world, &input, request);
        drain(&mut scene);
        let c = &traffic.agents()[0].vehicle().car;
        assert_eq!(c.external_motion.unwrap().sequence, scene.steps());
        assert_eq!(world.road_at(c.x,c.y), Some(true));
        if held >= 120 {
            assert!(c.speed() < 0.08 && c.y > 382.5);
            assert!(Corridor::new(c).crossing(tracks).is_none());
            eprintln!("Hlusickova clear {frame} at {:.3}, {:.3}", c.x, c.y);
            return;
        }
    }
    panic!("failed to leave the tram crossing");
}
