//! Reuse the captured road/Scene fixture; no second traffic mover.
use super::*;
use sop_core::traffic::{MotionIntent, SignalAhead, SpawnKind, SpawnOutcome, SpawnSampler};

#[test]
fn actual_motorway_heavy_reference_and_finite_stop_go_preserve_body() {
    let files =
        Files(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../public/data/praha_now"));
    let index = Arc::new(MapIndex::decode(&ready(files.read("index.json")).unwrap()).unwrap());
    let id = TileId(0, 68);
    let raw: serde_json::Value =
        serde_json::from_slice(&ready(files.read("tiles/0_68.json")).unwrap()).unwrap();
    let context = Arc::new(ready(sop_world::tile_sources::TileSources::fetch(&files)).unwrap());
    let tile = ready(TileBytes::fetch(&files, &index, id))
        .unwrap()
        .build_r1(index.clone(), Some(context), None, || false)
        .unwrap();
    let models = sop_world::models::heavy_road::PreparedHeavyRoad::prepare().unwrap();
    for (kind, wet) in [("truck", 0.), ("artic", 0.), ("garbage", 0.)] {
        let mut graph = DriveGraph::default();
        let _roads = graph
            .add_batch(serde_json::from_value(raw["drive"].clone()).unwrap())
            .unwrap();
        let edge = graph
            .edges()
            .iter()
            .find(|e| e.raw().id == "320010093>1456002339>0")
            .unwrap()
            .clone();
        assert!(sop_core::traffic::lorry_road(&edge));
        let centre = [
            (raw["box"][0].as_f64().unwrap() + raw["box"][2].as_f64().unwrap()) / 2.,
            (raw["box"][1].as_f64().unwrap() + raw["box"][3].as_f64().unwrap()) / 2.,
        ];
        let at =
            sop_core::network::project(edge.path(), centre[0], centre[1], 0., edge.path().length());
        let fraction = (at.s - 4.) / (edge.path().length() - 8.);
        assert!((0. ..1.).contains(&fraction));
        let sampler =
            SpawnSampler::new(&graph, vec![edge], SpawnKind::Explicit(kind.into())).unwrap();
        let ids = CityIds::new(graph.budget(), 1024).unwrap();
        let mut traffic = Traffic::new(&graph, ids.clone(), TrafficLimits::default()).unwrap();
        traffic
            .prepare_controller(&graph, ControllerLimits::default())
            .unwrap();
        // Fixed constructor inputs exercise the actual Source constructors.
        // They are not a private movement RNG or a recorded trajectory.
        let mut draws = 0;
        let mut random = || {
            let n = draws;
            draws += 1;
            if n == 1 { fraction } else { 0.25 }
        };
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
        let birth_station = traffic.agents()[0].route().station();
        let car = &traffic.agents()[0].vehicle().car;
        let class = car.four_wheel().unwrap().class;
        let model = models
            .metadata
            .bodies
            .iter()
            .find(|m| m.class == class)
            .unwrap();
        assert_eq!(model.raw["heavy"], true);
        let wheelbase = model.raw["wheelbase"].as_f64().unwrap();
        // The constructor has already placed the centre ahead of the lane
        // cursor. The first solver readback must undo that offset only once.
        let route = traffic.agents()[0].route();
        let rear = route.lookahead(0.).p;
        let front = route.lookahead(wheelbase).p;
        let heading = if (front.x-rear.x).hypot(front.y-rear.y) > wheelbase / 2. {
            (front.y-rear.y).atan2(front.x-rear.x)
        } else { rear.ang };
        let offset = wheelbase * 0.42;
        assert!((car.x - rear.x - heading.cos()*offset)
            .hypot(car.y - rear.y - heading.sin()*offset) < 1e-9, "{kind}: birth centre");
        let preview = traffic.agents()[0]
            .route()
            .lookahead(2. + traffic.agents()[0].speed() * 0.4 + wheelbase * 0.42)
            .p;
        assert!((initial.target[0] - preview.x).hypot(initial.target[1] - preview.y) < 0.01);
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
                if frame==0{
                    let region=sop_core::play::native_car::readiness_region(&v.car,DT).unwrap();
                    assert_eq!(scene.r2_ridden_footprints[0].unwrap().1.bounds,[region[0][0],region[0][1],region[1][0],region[1][1]],"same actual Source extent must pin the whole heavy body");
                    if kind=="artic"{assert!(region[1][0]-v.car.x>12.,"Artic must retain its genuine full-body extent");}
                }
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
            let rows = &status["nearby_four_wheel"];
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
            let tires = &row["state"];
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
                parked_cars:None, external_cars: &[],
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
            if frame == 0 {
                let leg = &a.route().legs()[0];
                let projected = sop_core::network::project(
                    leg.path(), c.x - c.h.cos()*offset, c.y - c.h.sin()*offset,
                    leg.start(), leg.end(),
                );
                assert!((a.route().station()-projected.s).abs() < 1e-8, "{kind}: rear projection");
                assert!(
                    (birth_station - a.route().station()).abs() < 0.1,
                    "{kind}: cold body must keep its real pose and reproject its Source rear reference"
                );
            }
            if frame == 59 {
                let forward = c.vx * c.h.cos() + c.vy * c.h.sin();
                assert!(
                    (intent.speed - forward.max(0.) - 1.2 * DT).abs() < 1e-8,
                    "{kind}: Source heavy acceleration must be1.2, got {}",
                    (intent.speed - forward.max(0.)) / DT
                );
            }
            assert!((row["readback"]["mass"].as_f64().unwrap() - c.mass()).abs() < 1e-6);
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
            "actual motorway {kind} wet={wet}: run={run_distance:.3}m restart={restart_distance:.3}m max={maximum:.3}m/s; full-ID={actor:?}, same body for960 sole Scene steps; Source wheelbase={wheelbase}"
        );
    }
}
