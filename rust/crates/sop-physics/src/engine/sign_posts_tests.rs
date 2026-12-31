use super::*;
use sop_world::{
    AssetSource, MapIndex,
    streaming::{Budget, Cache, Demand},
    tile_job::TileBytes,
};
use std::{
    future::Future,
    path::PathBuf,
    task::{Context as TaskContext, Poll, Waker},
};
struct Files(PathBuf);

fn sign_files(prague: bool) -> Files {
    let (key, area) = if prague {
        ("SOP_PRAGUE_DATA", "praha_now")
    } else {
        ("SOP_ACTUAL_UJEZD", "ujezd_now")
    };
    Files(std::env::var_os(key).map(PathBuf::from).unwrap_or_else(||
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../public/data").join(area)
    ))
}

impl AssetSource for Files {
    async fn read(&self, p: &str) -> anyhow::Result<Vec<u8>> {
        sop_world::validate_path(p)?;
        let p = self.0.join(p);
        anyhow::ensure!(
            std::fs::metadata(&p)?.len() <= sop_world::MAX_ASSET_BYTES as u64,
            "actual sign source transport"
        );
        Ok(std::fs::read(p)?)
    }
    async fn read_optional(&self, p: &str) -> anyhow::Result<Option<Vec<u8>>> {
        if self.0.join(p).exists() {
            self.read(p).await.map(Some)
        } else {
            Ok(None)
        }
    }
}
fn ready<F: Future>(f: F) -> F::Output {
    let mut f = std::pin::pin!(f);
    match f.as_mut().poll(&mut TaskContext::from_waker(Waker::noop())) {
        Poll::Ready(v) => v,
        _ => panic!("immediate real sign Source fixture"),
    }
}
#[test]
#[ignore = "requires actual Home original Source/IPR; Root runs the focused real Scene filter"]
fn actual_home_sign_same_body_knock_grid_release_and_retirement() {
    actual_sign_strike(false, None);
}

#[test]
#[ignore = "requires actual Praha original Source gantry"]
fn actual_praha_fixed_gantry_applies_one_wall_impact() {
    actual_sign_strike(true, None);
}

#[test]
#[ignore = "requires actual Prague 52_58 sign and terrain"]
fn actual_lidicka_detached_sign_retains_road_contact() {
    // Production group 20, including a diagonal approach toward the frontage
    // and both grazing sides. Only initial car inputs vary.
    for (heading, offset) in [(0., -1.15), (0., 0.75), (5.18, 0.), (4.92, 0.)] {
        actual_sign_strike(false, Some((heading, offset)));
    }
}

#[test]
#[ignore = "requires SOP_PRAGUE_DATA for the Seifertova sign and road across 63_63 and 64_63"]
fn actual_seifertova_sign_stays_on_the_road_after_detaching() {
    use super::super::actors::{Inputs, Key, Primitive, Proxies, Snapshot, TramKey};
    use sop_core::{play::Ground, support::Support, trams::{STEP, SECTION, TramId}};
    let files = sign_files(true);
    let index = Arc::new(MapIndex::decode(&ready(files.read("index.json")).unwrap()).unwrap());
    let context = Arc::new(ready(sop_world::tile_sources::TileSources::fetch(&files)).unwrap());
    let mut cache = Cache::new(Budget {
        jobs: 2, cpu_bytes: 1024 * 1024 * 1024, ..Default::default()
    }).unwrap();
    let scope = cache.reserve_temporary_cpu(
        NATIVE_R2_SHAPE_BYTES + R2_OWNER_RECORD_BYTES,
    ).unwrap();
    let _source = cache.reserve_temporary_cpu(
        index.retained_bytes().unwrap() + context.retained_bytes(),
    ).unwrap();
    let assets = Arc::new(bins::Assets::prepare(Arc::new(
        sop_world::models::furniture_bins::PreparedBins::prepare().unwrap(),
    )).unwrap());
    let mut scene = Scene::new_with_memory_profile(1, index.clone(), assets, Limits {
        props: NATIVE_R2_PROP_CAPACITY, chunks: NATIVE_R2_SOURCE_CHUNKS,
        shape_bytes: NATIVE_R2_SHAPE_BYTES, ..Default::default()
    }, SceneMemoryProfile::NativeFullCityCache49).unwrap();
    scene.configure_r2_budget().unwrap();
    let ids = [TileId(63, 63), TileId(64, 63)];
    cache.reconcile(ids.map(|tile| Demand {
        cpu_required: false, gpu_requested: true, tile, priority: 0, required: true,
    })).unwrap();
    for ticket in cache.requests() {
        let mut bytes = ready(TileBytes::fetch(&files, &index, ticket.tile)).unwrap();
        ready(bytes.fetch_traffic_signs(&files, &index, &context, Default::default(), &|| false)).unwrap();
        let tile = bytes.build_r1(index.clone(), Some(context.clone()), None, || false).unwrap();
        let source = tile.physics.as_ref().unwrap().as_ref().unwrap();
        let limits = CookLimits::for_source(source);
        let _conversion = cache.reserve_temporary_cpu(
            Cooked::conversion_bytes(source).unwrap() + limits.reservation_bytes,
        ).unwrap();
        let cooked = Cooked::prepare(source, limits, || false).unwrap();
        scene.expect(1, ticket).unwrap();
        scene.prepare_install(1, ticket, cooked).unwrap().publish();
        let bytes = tile.cpu_budget_bytes;
        assert!(cache.finish(ticket, Ok((tile, bytes))));
    }
    let resident = cache.resident(ids[0]).unwrap();
    let ticket = resident.ticket;
    let tile = resident.payload.as_ref().unwrap();
    let receipt = tile.world.traffic_signs.get().unwrap();
    let part = sop_world::traffic_signs::post::Part::Knock(9);
    let descriptor = cache.reserve_temporary_cpu(Lamp::reservation_bytes(receipt, part).unwrap()).unwrap();
    let post = Lamp::prepare(
        ticket, &tile.world, receipt, tile.source_digest, part, descriptor.bytes(),
    ).unwrap();
    let scratch = cache.reserve_temporary_cpu(Scene::sign_post_construction_bytes()).unwrap();
    let sources = [LiveSource { ticket, world: &tile.world, descriptor: &post }];
    scene.prepare_sign_posts(
        1, &sources, std::slice::from_ref(&post), None,
        Work::prepare(&cache, &scope, &scratch).unwrap(),
    ).unwrap().publish();

    // Same physical release and shape as an impact in tile 63_63.
    // The following tests vary the pose on the adjacent tile, where a
    // detached sign fell through the road during service 1798692855450.
    let body = scene.props[0].body;
    let world = cache.resident(ids[1]).unwrap().payload.as_ref().unwrap().world.as_ref();
    let floor = world.height(-1300.30, 2789.18);
    let car = scene.backend.insert_prop([1.; 3], [-1340., floor + 3., -2750.], [0., 0., 0., 1.], 1300.);
    scene.backend.detach(car);
    scene.backend.world.bodies[car.body].set_linvel(Vector::new(10., 0., 0.), true);
    detach(&mut scene.backend, &mut scene.props[0], car, 10., [1., 0., 0.]).unwrap();
    scene.backend.remove(car);

    // Reconstruct the eastbound section frames from the rail and both
    // bogies. The last contact was already missing from the recording.
    let mut proxies = Proxies::default();
    let mut input = Inputs::default();
    let mut support = Support::default();
    let heading = (-26.16_f64).atan2(147.70);
    let (s, c) = heading.sin_cos();
    let rail = |d: f64| [-1300.30 + c * d, 2798.98 - 47.55 * 26.16 / 147.70 + s * d];
    let (roof, bottom) = (3.42, 0.28);
    let mut pass = |approach: f64, speed: f64, side: f64, angle: f64, ticks: usize| {
        let q = glam::DQuat::from_rotation_y(heading + angle)
            * glam::DQuat::from_rotation_z(std::f64::consts::FRAC_PI_2);
        let [u, v] = rail(0.);
        let (x, y) = (u + s * side, v - c * side);
        let b = &mut scene.backend.world.bodies[body.body];
        let at = Vector::new(x, world.height(x, y) + 0.38, -y);
        b.set_position(RigidTransform::from_parts(at, Rotation::from_array(q.to_array())), true);
        b.set_linvel(Vector::ZERO, true);
        b.set_angvel(Vector::ZERO, true);
        input.clear();
        proxies.prepare(&mut scene.backend, &input).unwrap();
        for _ in 0..35 {
            scene.backend.step_with_sources(&scene.chunks);
        }
        for tick in 0..ticks {
            let at = approach + speed * tick as f64 / 60.;
            input.clear();
            let parts = std::array::from_fn(|part| {
                let d = at + (part as f64 - 2.) * STEP;
                let [x, y] = rail(d);
                let [xf, yf] = rail(d + 3.5);
                let [xb, yb] = rail(d - 3.5);
                support.track_tram(world, x, y);
                let front = support.sample_bogie(world, xf, yf);
                let back = support.sample_bogie(world, xb, yb);
                let pitch = (front - back).atan2(7.);
                let matrix = glam::DMat4::from_translation(glam::dvec3(x, (front + back) / 2., -y))
                    * glam::DMat4::from_rotation_y(heading)
                    * glam::DMat4::from_rotation_z(pitch);
                Snapshot {
                    key: Key::Tram(TramKey::for_prepared_actor(1, TramId(139), part).unwrap()),
                    primitive: Primitive::Box {
                        half: [SECTION / 2., (roof - bottom) / 2., 1.25],
                        offset: [0., (roof + bottom) / 2., 0.],
                    },
                    matrix: matrix.to_cols_array_2d(),
                    velocity: [c * speed, 0., -s * speed],
                    angular_velocity: [0.; 3], mass: 0.,
                }
            });
            input.push_tram_group(parts).unwrap();
            let b = &mut scene.backend;
            proxies.prepare(b, &input).unwrap();
            proxies.before(b, &input).unwrap();
            b.step_with_sources(&scene.chunks);
            proxies.restore_frozen_sources(b).unwrap();
            let [x, h, z] = b.pose(body).0;
            let gap = h - world.height(x, -z);
            assert!(gap > 0.,
                "sign under road {gap}, at {approach} speed {speed} side {side} angle {angle} tick {tick}");
            if at > 38. { break; }
        }
    };
    // The failure depends on previous activations of the tram bodies.
    // Exercise both a new scene and one with repeated tram activations.
    for warm in [false, true] {
        if warm {
            for _ in 0..160 { pass(3., 7., 1.3, 0.6, 1); }
        }
        for (along, speed, angle) in [(3., 13., 0.6), (3., 13., 1.2), (5., 7., 1.2), (5., 13., 0.6)] {
            pass(along, speed, 0., angle, 465);
            pass(along, speed, 1.3, angle, 465);
        }
    }
}

#[test]
fn signs_use_default_furniture_launch_parameters() {
    // src/signFalls.ts passes no override for by or keep.
    for mass in [25., 60.] {
        let expected = 1.15 * 7. / (1. / 1300. + 1. / mass);
        assert_eq!(sign_impulse(10., mass, false), expected);
    }
    assert_eq!(sign_impulse(10., 80., true), 1.15 * 5. / (1. / 1300. + 1. / 80.));
}

#[test]
#[ignore = "requires actual Praha 52_57, Zborovská placement and combined stop Canvas bank"]
fn actual_zborovska_stop_uses_one_body_and_its_own_fixing() {
    for h in [0.14214678216889712, -1.43] {
        strike(true,None,false,Some((h,0.)));
    }
}

fn actual_sign_strike(gantry: bool, lidicka: Option<(f64, f64)>) {
    strike(false,None,gantry,lidicka);
}

#[test]
#[ignore = "requires actual Praha 52_58 and signals.json"]
fn actual_lidicka_signal_pole_detaches_once_with_shared_rigid_delta() {
    // At 0.1421 rad the old overlap-only witness missed a real solver
    // contact by 5.3 mm. Check both directions across the actual junction.
    for h in [0.,0.14214678216889712,-1.43,1.71,3.2837] {
        strike(false,Some(13.),false,Some((h,0.)));
    }
    strike(false,Some(3.),false,Some((-1.43,0.)));
    strike(false,Some(13.),false,Some((-1.43,1.4)));
}

fn strike(stop:bool,signal_speed:Option<f64>,gantry: bool, lidicka: Option<(f64, f64)>) {
    strike_with_retirement(stop, signal_speed, gantry, lidicka, false);
}

#[test]
#[ignore = "requires actual Home original Source/IPR"]
fn actual_home_sign_approach_retains_exact_body_after_retirement() {
    strike_with_retirement(false, None, false, None, true);
}

fn strike_with_retirement(stop: bool, signal_speed: Option<f64>, gantry: bool,
    lidicka: Option<(f64, f64)>, retire: bool) {
    let signal=signal_speed.is_some();
    let slow=signal_speed.is_some_and(|v|v<=4.);
    let miss=signal && lidicka.is_some_and(|(_,offset)|offset!=0.);
    let files = sign_files(gantry || lidicka.is_some());
    let index = Arc::new(MapIndex::decode(&ready(files.read("index.json")).unwrap()).unwrap());
    let context = Arc::new(ready(sop_world::tile_sources::TileSources::fetch(&files)).unwrap());
    let mut cache = Cache::new(Budget {
        jobs: 2,
        cpu_bytes: 768 * 1024 * 1024,
        ..Default::default()
    })
    .unwrap();
    let scope = cache
        .reserve_temporary_cpu(super::super::R2_SHAPE_BYTES + super::super::R2_OWNER_RECORD_BYTES)
        .unwrap();
    let _source = cache
        .reserve_temporary_cpu(index.retained_bytes().unwrap() + context.retained_bytes())
        .unwrap();
    let assets = Arc::new(
        bins::Assets::prepare(Arc::new(
            sop_world::models::furniture_bins::PreparedBins::prepare().unwrap(),
        ))
        .unwrap(),
    );
    let mut scene = Scene::new(
        1,
        index.clone(),
        assets,
        Limits {
            shape_bytes: super::super::R2_SHAPE_BYTES,
            ..Default::default()
        },
    )
    .unwrap();
    scene.configure_r2_budget().unwrap();
    // The full-speed signal run and the detached mast can cross the
    // seam into 52_59 before the last readback.
    let origin = if stop {
        TileId(52, 57)
    } else if lidicka.is_some() {
        TileId(52, 58)
    } else if gantry {
        TileId(49, 57)
    } else {
        TileId(2, 1)
    };
    cache.reconcile(std::iter::once(origin)
        .chain(signal.then_some(TileId(52, 59)))
        .map(|tile| Demand {
            cpu_required: false,
            gpu_requested: true,
            tile,
            priority: 0,
            required: true,
        })).unwrap();
    for ticket in cache.requests() {
        let mut bytes = ready(TileBytes::fetch(&files, &index, ticket.tile)).unwrap();
        ready(bytes.fetch_traffic_signs(&files, &index, &context, Default::default(), &|| false))
            .unwrap();
        let tile = bytes
            .build_r1(index.clone(), Some(context.clone()), None, || false)
            .unwrap();
        let source = tile.physics.as_ref().unwrap().as_ref().unwrap();
        let _conversion = cache
            .reserve_temporary_cpu(Cooked::conversion_bytes(source).unwrap())
            .unwrap();
        let cooked = Cooked::prepare(source, CookLimits::default(), || false).unwrap();
        scene.expect(1, ticket).unwrap();
        scene.prepare_install(1, ticket, cooked).unwrap().publish();
        let bytes = tile.cpu_budget_bytes;
        assert!(cache.finish(ticket, Ok((tile, bytes))));
    }
    let ticket = cache.resident(origin).unwrap().ticket;
    let tile = cache
        .resident(ticket.tile)
        .unwrap()
        .payload
        .as_ref()
        .unwrap();
    assert!(
        tile.world.traffic_signs_error.get().is_none(),
        "{:?}",
        tile.world.traffic_signs_error.get()
    );
    let receipt = tile.world.traffic_signs.get().expect("actual Source signs");
    let (group, part) = if signal {
        (0,sop_world::traffic_signs::post::Part::Signal(1))
    } else if stop {
        (0,sop_world::traffic_signs::post::Part::Stop(3264))
    } else if lidicka.is_some() {
        (20, sop_world::traffic_signs::post::Part::Knock(20))
    } else if gantry {
        let i = receipt
            .worker()
            .directions
            .bodies
            .iter()
            .position(|b| b.gantry.is_some() && !b.wall)
            .unwrap();
        (
            i,
            sop_world::traffic_signs::post::Part::FixedGantry(i as u32),
        )
    } else {
        let (group, _) = receipt
            .worker()
            .groups
            .iter()
            .enumerate()
            .map(|(i, g)| {
                let row = receipt.worker().sign_post_list[g.posts[0] as usize];
                (
                    i,
                    (f64::from(row[0]) + 2.6).hypot(f64::from(row[1]) + 208.8),
                )
            })
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .unwrap();
        (
            group,
            sop_world::traffic_signs::post::Part::Knock(group as u32),
        )
    };
    let descriptor = cache
        .reserve_temporary_cpu(if signal {Lamp::signal_reservation_bytes()} else if stop {Lamp::stop_reservation_bytes()} else {Lamp::reservation_bytes(receipt, part).unwrap()})
        .unwrap();
    let strong = Arc::strong_count(&tile.world);
    let post = if signal {
        let graph=sop_core::network::DriveGraph::default();
        let data=ready(files.read("signals.json")).unwrap();
        let catalogue=sop_world::signals::Source::decode(index.clone(),&data,graph.budget()).unwrap();
        let point=catalogue.catalogue().signal("13090628775>13094018301>0").unwrap().poles[0];
        let pole=sop_world::traffic_signs::post::SignalPole{id:1,point,bridge:false};
        let make=|bytes|Lamp::prepare_signal(ticket,&tile.world,tile.source_digest,&catalogue,pole,bytes);
        assert!(make(descriptor.bytes()-1).is_err());
        let p=make(descriptor.bytes()).unwrap();
        assert_eq!((p.mass(),p.tough(),p.give(),p.radius()),(80.,4.,0.12,0.1));
        for (h,expected) in p.half().into_iter().zip([0.25,1.55,0.25]) {
            assert!((h-expected).abs()<1e-10);
        }
        p
    } else if stop {
        use sop_world::{asset_hash::sha256,models::{stop_bank::Bank,stop_signs::Expected},timetables::buses::{Routes,Stops}};
        use std::{io::{Read,Seek,SeekFrom},fs::File};
        let path=PathBuf::from(std::env::var_os("SOP_COMBINED_STOPS").unwrap());
        let buses=ready(files.read("buses.json")).unwrap();
        let routes=Routes::decode(&buses).unwrap();
        let stops=Stops::prepare(&routes);
        let bank=Bank::decode(&std::fs::read(path.join("stop-bank-v2.json")).unwrap(),
            Expected{catalog_sha256:sha256(&buses),routes:&routes,stops:&stops}).unwrap();
        let decode=|i:usize|{
            let image=&bank.images[i];
            let mut f=File::open(path.join("stop-images-v2.bin")).unwrap();
            f.seek(SeekFrom::Start(image.offset)).unwrap();
            let mut data=vec![0;image.bytes];
            f.read_exact(&mut data).unwrap();
            bank.decode_image(i,&data,&||false).unwrap()
        };
        let template=bank.template_with_trams(decode(bank.distant),decode(bank.icon),Some(bank.tram_shared.unwrap().map(decode))).unwrap();
        // Queue 8198 from the R541 rain journey. Original TramStops key 162.
        let make=|bytes|Lamp::prepare_stop(ticket,&tile.world,tile.source_digest,&bank,&template,3264,
            [-4112.579866071771,1420.5868486072834],0.14214678216889712,bytes);
        assert!(make(descriptor.bytes()-1).is_err());
        let p=make(descriptor.bytes()).unwrap();
        assert_eq!((p.mass(),p.tough(),p.give(),p.radius()),(50.,4.,0.1,0.25));
        assert!(p.half().iter().all(|v|*v>=0.1));
        p
    } else { Lamp::prepare(
        ticket,
        &tile.world,
        receipt,
        tile.source_digest,
        part,
        descriptor.bytes(),
    )
    .unwrap() };
    assert_eq!(strong, Arc::strong_count(&tile.world));
    if !gantry && lidicka.is_none() {
        assert_eq!((post.mass(), post.tough(), post.give()), (25., 3.5, 0.06));
    }
    let scratch = cache
        .reserve_temporary_cpu(Scene::sign_post_construction_bytes())
        .unwrap();
    let wanted = [post.clone()];
    let sources = [LiveSource {
        ticket,
        world: &tile.world,
        descriptor: &post,
    }];
    let before = scene.status().shape_reservation_bytes;
    let centre = post.centre();
    let walker = Some([centre[0], -centre[2]]);
    assert!(matches!(scene.prepare_sign_posts(1, &[], &wanted, walker,
        Work::prepare(&cache, &scope, &scratch).unwrap()), Err(Error::ForeignSource)));
    scene
        .prepare_sign_posts(
            1,
            &sources,
            &wanted,
            None,
            Work::prepare(&cache, &scope, &scratch).unwrap(),
        )
        .unwrap()
        .publish();
    assert_eq!(scene.props.len(), 1);
    assert!(scene.props[0].row.is_none());
    assert_eq!(scene.status().shape_reservation_bytes, before + 2048);
    let body = scene.props[0].body;
    if !scene.can_retire_sign_post(1, &post, walker).unwrap() {
        scene.prepare_sign_posts(1, &[], &wanted, walker,
            Work::prepare(&cache, &scope, &scratch).unwrap()).unwrap().publish();
        assert_eq!(scene.props[0].body.body, body.body);
        assert_eq!(scene.status().shape_reservation_bytes, before + 2048);
    }
    let shape = scene.backend.world.colliders[body.collider]
        .shape()
        .as_compound()
        .expect("same group legs");
    assert_eq!(shape.shapes().len(), post.legs().len());
    assert!(!super::super::raycast_vehicle::support_collider(
        body.collider,
        &scene.backend.world.colliders[body.collider]
    ));
    if gantry {
        assert!(post.fixed());
        let root = post.root();
        eprintln!("gantry legs {:?}", post.legs());
        let mut car = sop_core::driving::Car::new(root[0] + 3., -root[2], std::f64::consts::PI);
        car.vx = -8.;
        let inputs = actors::Inputs::default();
        let mut support = sop_core::support::Support::default();
        for _ in 0..30 {
            support.track(&*tile.world, car.x, car.y);
            let m = sop_core::presentation::car_transform(&car, &support, &*tile.world)
                .unwrap()
                .render_matrix_f64()
                .to_cols_array_2d();
            scene.prepare_r2(1, &car, m, &inputs).unwrap();
            let before = car.damage;
            let step = scene
                .run_r2(
                    1,
                    &mut car,
                    Some(Default::default()),
                    &inputs,
                    Default::default(),
                )
                .unwrap();
            assert_eq!(scene.take_sign_post_knocks(1).unwrap().records().count(), 0);
            scene.take_r2_prop_impacts(1).unwrap();
            scene.acknowledge_r2(1).unwrap();
            assert_eq!(scene.props[0].body.body, body.body);
            assert!(!scene.props[0].detached);
            if let Some(hit) = step
                .impacts
                .iter()
                .find(|r| r.kind == sop_core::driving::motion::ImpactKind::Wall)
            {
                let distance = (hit.x - root[0]).hypot(hit.y + root[2]);
                let damage = (hit.speed - car.four_wheel().unwrap().toughness).max(0.) * 0.85;
                eprintln!(
                    "gantry hit {} distance {} damage {} expected {} empty {}",
                    hit.speed,
                    distance,
                    car.damage - before,
                    damage,
                    step.impacts.is_empty()
                );
                assert!(distance < 0.6 && damage > 0.);
                assert_eq!(step.impacts.iter().count(), 1);
                assert!((car.damage - before - damage).abs() < 1e-10);
                assert!(!step.impacts.is_empty());
                return;
            }
        }
        panic!("no actual gantry contact");
    }
    assert!(!receipt.occupancy.group_down(group));
    let root = post.root();
    let mut car = if let Some((h, offset)) = lidicka {
        let mut c = sop_core::driving::Car::new(
            root[0] - h.cos() * 4. - h.sin() * offset,
            -root[2] - h.sin() * 4. + h.cos() * offset,
            h,
        );
        c.vx = signal_speed.unwrap_or(13.) * h.cos();
        c.vy = signal_speed.unwrap_or(13.) * h.sin();
        c
    } else {
        // Start the retirement case inside the 2 m approach sweep but
        // beyond the immediate contact sweep of the Hatch's front bumper.
        let distance = if retire { 4. } else { 3. };
        let mut c = sop_core::driving::Car::new(root[0] + distance, -root[2], std::f64::consts::PI);
        c.vx = -14.;
        c
    };
    let mut support = sop_core::support::Support::default();
    let inputs = actors::Inputs::default();
    let mut detached = None;
    let mut closest=f64::INFINITY;
    let mut post_hit=false;
    for tick in 0..if slow || miss {70} else if lidicka.is_some() { 145 } else { 90 } {
        support.track(&*tile.world, car.x, car.y);
        let m = sop_core::presentation::car_transform(&car, &support, &*tile.world)
            .unwrap()
            .render_matrix_f64()
            .to_cols_array_2d();
        scene.prepare_r2(1, &car, m, &inputs).unwrap();
        let step=scene
            .run_r2(
                1,
                &mut car,
                Some(sop_core::driving::Controls {
                    throttle: if slow {0.} else {1.},
                    ..Default::default()
                }),
                &inputs,
                Default::default(),
            )
            .unwrap();
        closest=closest.min((car.x-root[0]).hypot(car.y+root[2]));
        post_hit|=step.impacts.iter().any(|i|matches!(i.kind,sop_core::driving::motion::ImpactKind::Post));
        let batch = scene.take_sign_post_knocks(1).unwrap();
        for hit in batch.records() {
            if hit.kind == Kind::Detachment {
                assert!(detached.is_none(), "one Source fixing receipt");
                detached = Some((hit.speed, hit.mass));
            }
        }
        scene.take_r2_prop_impacts(1).unwrap();
        // A detached post can hit the car again. Consume the loose-body
        // sounds before the next solve, as the native host does.
        scene.take_loose_cues(1, false, |_| {}).unwrap();
        scene.acknowledge_r2(1).unwrap();
        if retire {
            assert!(detached.is_none());
            assert!(scene.can_retire_sign_post(1, &post, None).unwrap());
            assert!(post.legs().iter().any(|&leg| scene.sign_queries()(leg, true)));
            // The first R2 solve has also installed the player's vehicle.
            let charged = scene.status().shape_reservation_bytes;
            // A live ticket still requires its validated source.
            assert!(matches!(scene.prepare_sign_posts(1, &[], &wanted, None,
                Work::prepare(&cache, &scope, &scratch).unwrap()), Err(Error::ForeignSource)));
            assert_eq!(cache.reconcile([]).unwrap(), [ticket]);
            scene.prepare_sign_posts(1, &[], &wanted, None,
                Work::prepare(&cache, &scope, &scratch).unwrap()).unwrap().publish();
            assert_eq!(scene.props[0].body.body, body.body);
            assert_eq!(scene.status().shape_reservation_bytes, charged);
            return;
        }
        if detached.is_some() {
            if lidicka.is_none() {
                break;
            }
            assert_eq!(scene.props[0].body.body, body.body);
            let pos = scene.backend.pose(body).0;
            assert!(pos[1] > root[1] - 2., "sign escaped the street at tick {tick}: {pos:?}");
        }
    }
    if slow || miss {
        assert!(detached.is_none());
        assert_eq!(scene.signal_delta(1,&post).unwrap(),None);
        assert!(closest<2.2,"did not approach pole: {closest}");
        assert_eq!(post_hit,slow);
        return;
    }
    let (speed, mass) = detached.expect("actual canonical Hatch must detach actual Source sign");
    assert!(speed > post.tough());
    if lidicka.is_some() {
        assert_eq!(scene.backend.world.bodies[body.body].colliders(), &[body.collider]);
        if signal {
            assert_eq!(mass,80.);
            assert!(!receipt.occupancy.group_down(group));
            let (c,q)=scene.backend.pose(body);
            assert_eq!(scene.signal_delta(1,&post).unwrap(),Some(post.pose(c,q).unwrap()));
            assert!(car.damage>=post.give()*2.*0.85);
        } else if stop {
            assert_eq!(mass,40.);
            assert!(!receipt.occupancy.group_down(group));
            let (down,delta,_)=scene.sign_post_state(1,&post).unwrap().unwrap();
            assert!(down && delta!=post.rest());
        } else {
            assert!(receipt.occupancy.group_down(group));
        }
        return;
    }
    assert_eq!(
        mass, 30.,
        "Source signFalls crash defaults its explicit30kg mass"
    );
    assert!(car.damage >= post.give() * 2. * 0.85);
    assert_eq!(scene.props[0].body.body, body.body);
    assert!(scene.props[0].detached);
    assert!(receipt.occupancy.group_down(group));
    assert_eq!(
        scene.take_sign_post_knocks(1).unwrap().records().count(),
        0,
        "drained exact once"
    );
    let (c, _) = scene.backend.pose(body);
    assert!(
        !scene
            .can_retire_sign_post(1, &post, Some([c[0], -c[2]]))
            .unwrap()
    );
    assert!(
        matches!(scene.prepare_sign_posts(1,&[],&[],Some([c[0],-c[2]]),Work::prepare(&cache,&scope,&scratch).unwrap()),Err(Error::Pinned(t))if t==ticket.tile)
    );
    assert_eq!(scene.props[0].body.body, body.body);
    assert!(matches!(scene.sign_post_state(2, &post), Err(Error::Epoch)));
    eprintln!(
        "actual Source sign group={group}, parts={}, vertices={}, descriptor={}, records={}, same32/onebody",
        post.legs().len(),
        post.vertices().len(),
        post.retained_bytes(),
        Scene::sign_post_record_capacity_bytes()
    );
}

#[test]
#[ignore = "requires actual Praha sign/furniture Source; focused Native union qualification"]
fn actual_praha_standing_union_preserves_base32_and_each_post_family() {
    let files = sign_files(true);
    let index=Arc::new(MapIndex::decode(&ready(files.read("index.json")).unwrap()).unwrap());
    let context=Arc::new(ready(sop_world::tile_sources::TileSources::fetch(&files)).unwrap());
    let catalogue=Arc::new(sop_world::native_bins::Catalogue::decode(index.clone(),&ready(files.read("street-furniture.json")).unwrap(),&ready(files.read("lamps.bin.gz")).unwrap()).unwrap());
    let assets=Arc::new(bins::Assets::prepare(Arc::new(sop_world::models::furniture_bins::PreparedBins::prepare().unwrap())).unwrap());
    let limits=Limits{props:NATIVE_R2_PROP_CAPACITY,chunks:NATIVE_R2_SOURCE_CHUNKS,shape_bytes:NATIVE_R2_SHAPE_BYTES,..Default::default()};
    // The identity bank can borrow free slots from the same 160
    // prepaid bodies. It does not add another 64 to the arena.
    assert_eq!(NATIVE_R2_PROP_CAPACITY, BASE_PROP_CAPACITY
        + wire_poles::CAPACITY + lamp_posts::CAPACITY + NATIVE_SLOTS);
    assert_eq!(CAPACITY, 2 * NATIVE_SLOTS);
    assert!(matches!(Scene::new(2,index.clone(),assets.clone(),limits),Err(Error::Limit)),"Shared32 stays unchanged");
    assert!(matches!(Scene::new_with_memory_profile(2,index.clone(),assets.clone(),Limits{props:NATIVE_R2_PROP_CAPACITY+1,..limits},SceneMemoryProfile::NativeFullCityCache49),Err(Error::Limit)));
    let mut scene=Scene::new_with_memory_profile(2,index.clone(),assets.clone(),limits,SceneMemoryProfile::NativeFullCityCache49).unwrap();scene.configure_r2_budget().unwrap();
    let donors = [
        TileId(52, 59), TileId(52, 61), TileId(52, 58), TileId(63, 63), TileId(52, 57),
    ];
    let mut cache=Cache::new(Budget{jobs:donors.len(),cpu_bytes:2*1024*1024*1024,..Default::default()}).unwrap();
    let scope=cache.reserve_temporary_cpu(NATIVE_R2_SHAPE_BYTES+R2_OWNER_RECORD_BYTES).unwrap();
    let source_credit=cache.reserve_temporary_cpu(index.retained_bytes().unwrap()+context.retained_bytes()+catalogue.retained_bytes()+assets.source_bytes()).unwrap();
    cache.reconcile(donors.map(|tile|Demand{cpu_required:false,gpu_requested:true,tile,priority:0,required:true})).unwrap();
    for ticket in cache.requests(){
        let mut bytes=ready(TileBytes::fetch(&files,&index,ticket.tile)).unwrap().with_ground_work(sop_world::ground_work::Profile::NativeFullCityCache49);
        ready(bytes.fetch_traffic_signs(&files,&index,&context,Default::default(),&||false)).unwrap();
        let tile=bytes.build_r1(index.clone(),Some(context.clone()),Some(catalogue.clone()),||false).unwrap();
        let source=tile.physics.as_ref().unwrap().as_ref().unwrap();
        let construction=cache.reserve_temporary_cpu(Cooked::conversion_bytes(source).unwrap()+CookLimits::for_source(source).reservation_bytes).unwrap();
        let cooked=Cooked::prepare(source,CookLimits::for_source(source),||false).unwrap();
        scene.expect(2,ticket).unwrap();scene.prepare_install(2,ticket,cooked).unwrap().publish();drop(construction);
        let n=tile.cpu_budget_bytes;assert!(cache.finish(ticket,Ok((tile,n))));
    }
    let home=cache.resident(TileId(52,61)).unwrap().payload.as_ref().unwrap();let bins=home.bins.as_ref().unwrap().as_ref().unwrap();
    assert!(bins.instances().len()>=2);
    for row in bins.instances().iter().take(2){scene.add_bin(2,bins::Seed::from_receipt(bins.clone(),row.row,&assets).unwrap()).unwrap();}
    let tile=cache.resident(TileId(52,59)).unwrap().payload.as_ref().unwrap();
    let mut wanted=Vec::new();let mut descriptor_credit=Vec::new();
    for donor in donors {
        if wanted.len() == CAPACITY { break; }
        let resident = cache.resident(donor).unwrap();
        let ticket = resident.ticket;
        let tile = resident.payload.as_ref().unwrap();
        let receipt = tile.world.traffic_signs.get().unwrap();
    for group in 0..receipt.worker().groups.len(){
        let part=sop_world::traffic_signs::post::Part::Knock(group as u32);let credit=cache.reserve_temporary_cpu(Lamp::reservation_bytes(receipt,part).unwrap()).unwrap();
        let post=Lamp::prepare(ticket,&tile.world,receipt,tile.source_digest,part,credit.bytes()).unwrap();let root=post.root();
        // Each donor is loaded in isolation, so keep its support footprint on tile.
        if [-8., 8.].iter().any(|d|
            scene.pins.at([root[0] + d, -root[2] + d]) != Some(ticket.tile)
        ) {
            continue;
        }
        wanted.push(post);descriptor_credit.push(credit);if wanted.len()==CAPACITY{break;}
    }
    }
    assert_eq!(wanted.len(),CAPACITY,"actual Praha full sign-family envelope");
    let sources:Vec<_>=wanted.iter().map(|descriptor| {
        let ticket = descriptor.key().ticket;
        let world = &cache.resident(ticket.tile).unwrap().payload.as_ref().unwrap().world;
        LiveSource {ticket, world, descriptor}
    }).collect();
    let scratch=cache.reserve_temporary_cpu(Scene::sign_post_construction_bytes()).unwrap();
    let before=scene.status();
    {let _cancel=scene.prepare_sign_posts(2,&sources,&wanted,None,Work::prepare(&cache,&scope,&scratch).unwrap()).unwrap();}
    assert_eq!(scene.status().props,2,"cancel keeps both real bins and installs nothing");
    scene.prepare_sign_posts(2,&sources,&wanted,None,Work::prepare(&cache,&scope,&scratch).unwrap()).unwrap().publish();
    assert_eq!(scene.status().props, 2 + CAPACITY);
    assert_eq!(scene.sign_post_capacity(), CAPACITY);
    let remaining = NATIVE_R2_PROP_CAPACITY - (2 + CAPACITY);
    assert_eq!(scene.wire_pole_capacity(), remaining.min(wire_poles::CAPACITY));
    assert_eq!(scene.lamp_post_capacity(), remaining.min(lamp_posts::CAPACITY));
    assert_eq!(scene.base_prop_count(),2);assert_eq!(scene.status().shape_reservation_bytes,before.shape_reservation_bytes+CAPACITY*2048);
    scene.refresh_poses().unwrap();assert_eq!(scene.with_render_poses(|p|p.len()).unwrap(),2,"bin renderer sees genuine bin subset");
    // Existing exact current authority refuses a foreign epoch and an oversized family.
    assert!(matches!(scene.prepare_sign_posts(3,&sources,&wanted,None,Work::prepare(&cache,&scope,&scratch).unwrap()),Err(Error::Epoch)));
    let mut excessive=wanted.clone();excessive.push(wanted[0].clone());
    assert!(matches!(scene.prepare_sign_posts(2,&sources,&excessive,None,Work::prepare(&cache,&scope,&scratch).unwrap()),Err(Error::Limit)));assert_eq!(scene.status().props,2+CAPACITY);
    let body=scene.props.last().unwrap().body;let last=wanted.last().unwrap();let(c,_)=scene.backend.pose(body);
    assert!(!scene.can_retire_sign_post(2,last,Some([c[0],-c[2]])).unwrap());
    assert!(matches!(scene.prepare_sign_posts(2,&sources,&wanted[..CAPACITY-1],Some([c[0],-c[2]]),Work::prepare(&cache,&scope,&scratch).unwrap()),Err(Error::Pinned(_))));
    assert_eq!(scene.props.last().unwrap().body.body,body.body);
    // The Native rail near query borrows this full same-Scene iterator rather
    // than truncating it through a second32-centre host array.
    let centres:Vec<_>=scene.r2_prop_centres().collect();assert_eq!(centres.len(),2+CAPACITY);let last_centre=centres[1+CAPACITY];
    assert!(scene.r2_prop_centres().any(|at|(at[0]-last_centre[0]).abs()<=16.&&(at[1]-last_centre[1]).abs()<=16.));
    let plan=driver::Plan::default();scene.begin_r2_person_queries(2,&plan,false,None).unwrap();
    let queries=scene.person_queries.as_deref().unwrap();
    assert!(queries.unknown_relevant(&scene.backend,last_centre,0.3,None,2,1).unwrap());
    assert_eq!(queries.unknown_relevant(&scene.backend,last_centre,0.3,None,3,1),Err(Error::ForeignSource));
    // A real sole-Scene fixed step exercises the complete >32 presolve/readback path.
    let root=wanted[0].root();let mut car=sop_core::driving::Car::new(root[0]+8.,-root[2],0.);let mut support=sop_core::support::Support::default();support.track(&*tile.world,car.x,car.y);
    let matrix=sop_core::presentation::car_transform(&car,&support,&*tile.world).unwrap().render_matrix_f64().to_cols_array_2d();let inputs=actors::Inputs::default();
    scene.prepare_r2(2,&car,matrix,&inputs).unwrap();scene.run_r2(2,&mut car,Some(Default::default()),&inputs,Default::default()).unwrap();
    scene.take_sign_post_knocks(2).unwrap();
    scene.take_r2_prop_impacts(2).unwrap();
    scene.take_loose_cues(2, false, |_| {}).unwrap();
    scene.acknowledge_r2(2).unwrap();
    let r2_status=scene.r2_status();assert_eq!(r2_status["local_envelope"]["footprint_inputs"].as_u64().unwrap() as usize,NATIVE_R2_PROP_CAPACITY+5+actors::PROXY_CAPACITY);
    // Exact R212Windows captured map/header + this actual changed R2 invoice.
    let records=Scene::r2_record_capacity_bytes(scene.limits);let captured_total=19_666_484usize.checked_add_signed(records as isize-19_160_065isize).unwrap();assert!(captured_total<=R2_OWNER_RECORD_BYTES);
    eprintln!("NATIVE_PROP_QUERY_QUOTE {}",serde_json::json!({"records":records,"captured_aggregate":captured_total,"limit":R2_OWNER_RECORD_BYTES,"envelope":r2_status["local_envelope"]}));
    // The test car may be inside the swept support of a different
    // post in this dense set. End its lease before retiring the set.
    scene.retire_r2_car(2, None).unwrap();
    scene.prepare_sign_posts(2,&sources,&[],None,Work::prepare(&cache,&scope,&scratch).unwrap()).unwrap().publish();assert_eq!(scene.status().props,2);
    let status=scene.status();assert!(status.owned_bytes<=R2_OWNER_RECORD_BYTES);assert!(status.shape_reservation_bytes<=NATIVE_R2_SHAPE_BYTES);
    eprintln!("Native aggregate={} base32+pole32+lamp32+sign{NATIVE_SLOTS} with sign capacity {CAPACITY}, actual union{}; records={} recordLimit={} sourcePropDelta={} shape={} preserved2bins/{CAPACITY}posts/oneStep/cancel/pinnedRetirement",NATIVE_R2_PROP_CAPACITY,2+CAPACITY,status.owned_bytes,R2_OWNER_RECORD_BYTES,Scene::prop_record_capacity_bytes(NATIVE_R2_PROP_CAPACITY).unwrap()-Scene::prop_record_capacity_bytes(BASE_PROP_CAPACITY).unwrap(),status.shape_reservation_bytes);
    drop(scene);drop(scratch);drop(sources);drop(wanted);drop(descriptor_credit);drop(source_credit);drop(scope);cache.reconcile([]).unwrap();assert_eq!(cache.counts().cpu_bytes,0);
}
