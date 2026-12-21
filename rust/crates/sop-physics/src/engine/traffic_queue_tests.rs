//! Source driver following a real, stopped lead car. Both keep finite
//! Rapier bodies on the same captured road throughout braking and restart.
use super::*;
use sop_core::traffic::{
    CarKey, Obstacle, ObstacleKind, SignalAhead, SpawnKind, SpawnOutcome, SpawnSampler,
};

#[test]
fn drtinova_physical_queue_stops_and_restarts_without_a_shunt() {
    queue(TileId(51, 60), "338798772>338798773>0");
}
#[test]
fn vrchlickeho_physical_queue_stops_and_restarts_without_a_shunt() {
    queue(TileId(46, 57), "2197198>31850410>0");
}
fn queue(tile_id: TileId, lane: &str) {
    let files =
        Files(std::env::var_os("SOP_PRAGUE_DATA").map(PathBuf::from).unwrap_or_else(||
            PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../public/data/praha_now")));
    let index = Arc::new(MapIndex::decode(&ready(files.read("index.json")).unwrap()).unwrap());
    let raw: serde_json::Value = serde_json::from_slice(
        &ready(files.read(&format!("tiles/{}_{}.json", tile_id.0, tile_id.1))).unwrap(),
    )
    .unwrap();
    let context = Arc::new(ready(sop_world::tile_sources::TileSources::fetch(&files)).unwrap());
    let tile = ready(TileBytes::fetch(&files, &index, tile_id))
        .unwrap()
        .build_r1(index.clone(), Some(context), None, || false)
        .unwrap();
    let world = tile.world.as_ref();
    let mut graph = DriveGraph::default();
    let _roads = graph
        .add_batch(serde_json::from_value(raw["drive"].clone()).unwrap())
        .unwrap();
    let edge = graph
        .edges()
        .iter()
        .find(|e| e.raw().id == lane)
        .unwrap()
        .clone();

    let mut failures = Vec::new();
    for (kind, wet, snow) in [
        ("hatch", 0., 0.),
        ("suv", 1., 0.),
        ("taxi", 0., 0.),
        ("hatch", 1., 0.),
        ("hatch", 0., 1.),
        ("suv", 0., 1.),
    ] {
        let ids = CityIds::new(graph.budget(), 1024).unwrap();
        let mut traffic = Traffic::new(&graph, ids.clone(), TrafficLimits::default()).unwrap();
        traffic
            .prepare_controller(&graph, ControllerLimits::default())
            .unwrap();
        for (model, roll) in [(kind, 0.12), ("hatch", 0.57)] {
            let sampler = SpawnSampler::new(
                &graph,
                vec![edge.clone()],
                SpawnKind::Explicit(model.into()),
            )
            .unwrap();
            let candidate = traffic
                .prepare_candidate(&graph, &sampler, &mut || roll, &mut |_, _, _| true)
                .unwrap()
                .unwrap();
            assert!(matches!(
                traffic
                    .admit_vehicle(
                        &graph,
                        candidate,
                        &mut |_| true,
                        &mut || 0.96,
                        Default::default()
                    )
                    .unwrap(),
                SpawnOutcome::Spawned(_)
            ));
        }
        traffic.track_support(world).unwrap();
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
            tile: tile_id,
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

        let mut intents = traffic
            .agents()
            .iter()
            .map(|a| {
                let mut i = a.motion_intent();
                i.speed = 0.;
                i.braking = true;
                i
            })
            .collect::<Vec<_>>();
        let stop_line = traffic.agents()[1].route().station() - 1.;
        let mut handles = None;
        let mut peak = 0_f64;
        let mut gap = f64::INFINITY;
        let mut waiting = None;
        let mut resumed = false;
        for frame in 0..1250 {
            let prepared = traffic
                .vehicles_mut()
                .zip(&intents)
                .map(|(v, &i)| {
                    Some(ridden::Prepared {
                        matrix: matrix(v, world),
                        vehicle: v,
                        intent: Some(driver::Intent::Traffic(i)),
                    })
                })
                .collect::<Vec<_>>();
            scene.set_r2_ridden_footprints(&prepared).unwrap();
            scene.prepare_r2_original(1, None, &input).unwrap();
            scene.prepare_r2_ridden(1, &prepared, &[]).unwrap();
            drop(prepared);
            let mut borrowed = traffic
                .vehicles_mut()
                .zip(&intents)
                .map(|(v, &i)| {
                    Some(ridden::Input {
                        matrix: matrix(v, world),
                        vehicle: v,
                        intent: Some(driver::Intent::Traffic(i)),
                    })
                })
                .collect::<Vec<_>>();
            scene
                .run_r2_without_original(
                    1,
                    None,
                    &input,
                    sop_core::vehicle::RoadConditions {
                        wet,
                        snow,
                        street_snow: snow,
                        ..Default::default()
                    },
                    &mut borrowed,
                )
                .unwrap();
            drop(borrowed);
            assert_eq!(scene.steps(), frame + 1);
            let status = scene.r2_status();
            let rows = status["nearby_four_wheel"].as_array().unwrap();
            assert_eq!(rows.len(), 2);
            let now = rows
                .iter()
                .map(|row| (row["id"].clone(), row["body_handle"].clone()))
                .collect::<Vec<_>>();
            assert_eq!(&now, handles.get_or_insert(now.clone()));
            let mut obstacles = Vec::new();
            for a in traffic.agents() {
                let v = a.vehicle();
                let c = &v.car;
                assert_eq!(c.external_motion.unwrap().sequence, scene.steps());
                for d in v.collision_offsets() {
                    obstacles.push(Obstacle {
                        x: c.x + d * c.h.cos(),
                        y: c.y + d * c.h.sin(),
                        vx: c.vx,
                        vy: c.vy,
                        z: v.support.height,
                        r: v.collision_radius(),
                        kind: ObstacleKind::Car,
                        car_key: Some(CarKey(v.id().encoded())),
                        piece_key: None,
                    });
                }
            }
            let a = &traffic.agents()[0].vehicle().car;
            let b = &traffic.agents()[1].vehicle().car;
            let clear = (a.x - b.x).hypot(a.y - b.y)
                - (a.dimensions().length + b.dimensions().length) * 0.5;
            gap = gap.min(clear);
            peak = peak.max(a.speed());
            if !status["contacts"].as_array().unwrap().is_empty() {
                eprintln!(
                    "{kind} wet={wet} snow={snow} contact frame={frame} speed={} gap={gap} peak={peak}",
                    a.speed()
                );
                break;
            }
            if frame == 995 && a.speed() < 0.2 && b.speed() < 0.2 && clear < 4. {
                waiting = Some([a.x, a.y]);
            }
            if waiting.is_some_and(|[x, y]| (a.x - x).hypot(a.y - y) > 4.) {
                resumed = true;
                drain(&mut scene);
                break;
            }
            let mut near = |_, _, out: &mut ObstacleBuffer| {
                for &o in &obstacles {
                    out.push(o)?;
                }
                Ok(())
            };
            let mut signal = |route: &sop_core::routing::Route, _, _| {
                let held = frame < 59 || (frame < 1000 && route.station() > stop_line);
                Ok(SignalAhead {
                    distance: if held { 0. } else { f64::INFINITY },
                    held,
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
                    &mut || 0.65,
                    &mut |_| true,
                    &mut |_| true,
                )
                .unwrap();
            for (i, a) in intents.iter_mut().zip(traffic.agents()) {
                *i = a.motion_intent();
            }
            drain(&mut scene);
            traffic.track_support(world).unwrap();
        }
        eprintln!(
            "{kind} wet={wet} snow={snow} speed={peak} gap={gap} waited={waiting:?} resumed={resumed}"
        );
        if !resumed || peak < 7. || gap <= 0. {
            failures.push((kind, wet, snow));
        }
    }
    assert!(failures.is_empty(), "{failures:?}");
}
