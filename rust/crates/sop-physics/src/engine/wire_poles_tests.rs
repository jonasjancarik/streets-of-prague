use super::*;
use sop_world::{
    AssetSource, MapIndex,
    streaming::{Budget, Cache, Demand},
    tile_job::TileBytes,
};
use std::{
    future::Future,
    path::PathBuf,
    task::{Context, Poll, Waker},
};
struct Files(PathBuf);
impl AssetSource for Files {
    async fn read(&self, p: &str) -> anyhow::Result<Vec<u8>> {
        let p = self.0.join(p);
        assert!(std::fs::metadata(&p)?.len() <= 16 * 1024 * 1024);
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
    match f.as_mut().poll(&mut Context::from_waker(Waker::noop())) {
        Poll::Ready(v) => v,
        _ => panic!("immediate real source"),
    }
}
#[test]
fn actual_ujezd_source_post_one_body_fallen_support_and_birth_retirement() {
    let files =
        Files(std::env::var_os("SOP_TEST_UJEZD_DATA").map(PathBuf::from).unwrap_or_else(||
            PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../public/data/ujezd_now")));
    let index = Arc::new(MapIndex::decode(&ready(files.read("index.json")).unwrap()).unwrap());
    let context = Arc::new(ready(sop_world::tile_sources::TileSources::fetch(&files)).unwrap());
    let mut cache = Cache::new(Budget {
        cpu_bytes: 768 * 1024 * 1024,
        ..Default::default()
    })
    .unwrap();
    let scope = cache
        .reserve_temporary_cpu(super::super::R2_SHAPE_BYTES + super::super::R2_OWNER_RECORD_BYTES)
        .unwrap();
    let _source_inputs = cache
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
    let home = TileId(1, 2);
    let neighbor = TileId(1, 1);
    cache
        .reconcile([home, neighbor].map(|tile| Demand { cpu_required: false, gpu_requested: true,
            tile,
            priority: 0,
            required: true,
        }))
        .unwrap();
    for ticket in cache.requests() {
        let tile = ready(TileBytes::fetch(&files, &index, ticket.tile))
            .unwrap()
            .with_source_ground()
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
    let resident = cache.resident(home).unwrap();
    let ticket = resident.ticket;
    let tile = resident.payload.as_ref().unwrap();
    let receipt = tile.wires.as_ref().unwrap().clone();
    let world = &tile.world;
    let strong = Arc::strong_count(world);
    let pole = Pole::prepare(ticket, world, &receipt, 0).unwrap();
    assert_eq!(strong, Arc::strong_count(world), "no birth World pin");
    assert!(pole.matches_receipt(ticket, world, &receipt));
    assert_eq!(pole.vertices(), 0..240);
    // The original 1_2 fixture starts this span after 146 contact
    // segments (876 vertices in the single-ribbon reference). The
    // native mesh has two crossed ribbons per segment and nine rods
    // per arm. Both ends share the complete breakable span.
    let [x, y, _] = pole.point();
    assert!((x + 172.210_006_521).abs() < 1e-5 && (y - 2.366_942_277).abs() < 1e-5,
        "first pole at ({x}, {y})");
    let first = 146 * 12;
    let count = (6 + 2 * 9) * 12;
    assert_eq!(pole.span(), first..first + count);
    assert_eq!(receipt.geometry.standing[1].span, pole.span());
    // The real admitted long Bus body crosses this authenticated tile edge
    // before its model root is within the former5m preparation radius.
    let edge = [world.bounds[0], pole.point()[1]];
    let bus_car = sop_core::driving::Car::from_profile(
        sop_core::vehicle::profile(sop_core::vehicle::FourWheelClass::Bus, None).unwrap(),
        edge[0] - 5.5,
        edge[1],
        0.,
    )
    .unwrap();
    let bus_matrix =
        glam::DMat4::from_translation(glam::DVec3::new(bus_car.x, pole.point()[2], -bus_car.y))
            .to_cols_array_2d();
    let bus = super::super::hatch::Hatch::insert_owned_four_wheel(
        &mut scene.backend,
        &bus_car,
        bus_matrix,
        0,
    )
    .unwrap();
    assert!(scene.backend.world.bodies[bus.body()].translation().x < world.bounds[0] - 5.);
    assert!(
        scene.wire_pole_source_interest(world.bounds),
        "actual long Bus silhouette must demand its neighboring pole Source"
    );
    assert!(
        scene.wire_pole_interested([edge[0], pole.point()[2], -edge[1]]),
        "actual long Bus front must prepare Source post before reaching it"
    );
    scene.backend.world.bodies[bus.body()].set_translation(
        Vector::new(bus_car.x, pole.point()[2] + 2.500001, -bus_car.y),
        true,
    );
    assert!(
        !scene.wire_pole_interested([edge[0], pole.point()[2], -edge[1]]),
        "actual model-root vertical gate is unchanged"
    );
    scene.backend.world.remove_body(bus.body());
    let descriptor_charge = cache.reserve_temporary_cpu(pole.retained_bytes()).unwrap();
    let scratch = cache
        .reserve_temporary_cpu(Scene::wire_pole_construction_bytes())
        .unwrap();
    let sources = [LiveSource {
        ticket,
        world,
        receipt: &receipt,
    }];
    let wanted = [pole.clone()];
    let shape_before = scene.status().shape_reservation_bytes;
    scene
        .prepare_wire_poles(
            1,
            &sources,
            &wanted,
            None,
            Work::prepare(&cache, &scope, &scratch).unwrap(),
        )
        .unwrap()
        .publish();
    assert_eq!(scene.props.len(), 1);
    assert_eq!(scene.props[0].row, None);
    assert!(scene.props[0].bin().is_none());
    let body = scene.props[0].body;
    let proxy = &scene.backend.world.colliders[body.collider];
    assert_eq!(proxy.shape().as_cylinder().unwrap().radius, 0.18);
    assert!(!super::super::raycast_vehicle::support_collider(
        body.collider,
        proxy
    ));
    assert_eq!(scene.status().shape_reservation_bytes, shape_before + 128);
    scene
        .prepare_wire_poles(
            1,
            &sources,
            &wanted,
            None,
            Work::prepare(&cache, &scope, &scratch).unwrap(),
        )
        .unwrap()
        .publish();
    assert_eq!(scene.props[0].body.body, body.body);
    // No standing contact proxy cap is accepted by the real support query.
    scene
        .backend
        .world
        .detect_collisions(&super::super::trunks::root_proxy::Hooks, &());
    let origin = Vector::from_array(pole.ground_origin());
    let ray = Ray::new(origin + Vector::Y * 6., Vector::NEG_Y);
    let q = scene.backend.world.broad_phase.as_query_pipeline(
        scene.backend.world.narrow_phase.query_dispatcher(),
        &scene.backend.world.bodies,
        &scene.backend.world.colliders,
        QueryFilter::default().predicate(&super::super::raycast_vehicle::support_collider),
    );
    if let Some((hit, _)) = q.cast_ray(&ray, 12., true) {
        assert_ne!(hit, body.collider);
    }
    let p = pole.point();
    let mut car = sop_core::driving::Car::new(p[0] + 3., p[1], std::f64::consts::PI);
    car.vx = -14.;
    let mut support = sop_core::support::Support::default();
    let inputs = actors::Inputs::default();
    let mut fixing = None;
    for _ in 0..90 {
        support.track(&**world, car.x, car.y);
        let m = sop_core::presentation::car_transform(&car, &support, &**world)
            .unwrap()
            .render_matrix_f64()
            .to_cols_array_2d();
        scene.prepare_r2(1, &car, m, &inputs).unwrap();
        scene
            .run_r2(
                1,
                &mut car,
                Some(sop_core::driving::Controls {
                    throttle: 1.,
                    ..Default::default()
                }),
                &inputs,
                Default::default(),
            )
            .unwrap();
        let batch = scene.take_wire_pole_knocks(1).unwrap();
        for r in batch.records() {
            if r.kind == Kind::Detachment {
                assert!(fixing.is_none(), "once-only Source fixing");
                fixing = Some((r.speed, r.mass, r.point));
            }
        }
        scene.take_r2_prop_impacts(1).unwrap();
        scene.acknowledge_r2(1).unwrap();
        if fixing.is_some() {
            break;
        }
    }
    let fixing = fixing.expect("actual R2 Hatch must detach actual Source pole0");
    assert!(fixing.0 > TOUGH * GIVE);
    assert_eq!(fixing.1, car.mass());
    assert!(car.damage >= GIVE * 2. * 0.85);
    assert_eq!(scene.props[0].body.body, body.body);
    assert!(scene.props[0].detached);
    let collider = &scene.backend.world.colliders[body.collider];
    assert_eq!(collider.user_data, 0);
    assert!(collider.active_hooks().is_empty());
    assert!(super::super::raycast_vehicle::support_collider(
        body.collider,
        collider
    ));
    assert_eq!(
        collider
            .shape()
            .as_cuboid()
            .unwrap()
            .half_extents
            .to_array(),
        pole.half()
    );
    assert!((scene.backend.world.bodies[body.body].mass() - MASS).abs() < 1e-8);
    assert_eq!(
        scene.status().shape_reservation_bytes,
        shape_before + super::super::r2::SHAPE_CAPACITY_BYTES
    );
    let (_, delta, _) = scene.wire_pole_state(1, &pole).unwrap().unwrap();
    assert!(delta.iter().flatten().all(|v| v.is_finite()));
    // Actual sleeping support prevents retirement even when every visual page is gone.
    let parked = scene
        .backend
        .world
        .insert(
            RigidBodyBuilder::dynamic().translation(Vector::from_array(pole.centre())),
            ColliderBuilder::ball(0.5).mass(1.),
        )
        .0;
    scene.backend.world.bodies[parked].sleep();
    assert!(!scene.can_retire_wire_pole(1, &pole, None).unwrap());
    scene.backend.world.remove_body(parked);
    // Move the existing sole actor to another real tile; no provenance-only pin
    // is added for its birth. Current swept support still uses the normal Pins.
    let chassis = scene.r2_body().unwrap();
    scene.backend.world.bodies[chassis.body].set_enabled(false);
    scene.backend.world.bodies[body.body]
        .set_translation(Vector::new(-172., p[2] + 2., -world.bounds[1] + 10.), true);
    scene.backend.world.bodies[body.body].set_linvel(Vector::ZERO, true);
    scene.backend.world.bodies[body.body].sleep();
    scene.prepare_pins(None, None).unwrap();
    assert!(!scene.support_demands().any(|d| d.tile == home));
    scene.retire(1, ticket).unwrap();
    assert_eq!(scene.props[0].body.body, body.body);
    assert!(scene.wire_pole_state(1, &pole).unwrap().unwrap().0);
    let dead = Arc::downgrade(world);
    drop(receipt); // The fixture must release its own baked Source receipt too.
    let retired = cache
        .reconcile([Demand { cpu_required: false, gpu_requested: true,
            tile: neighbor,
            priority: 0,
            required: true,
        }])
        .unwrap();
    assert_eq!(retired, [ticket]);
    assert!(
        dead.upgrade().is_none(),
        "independent pole must not pin birth World after real Cache+Scene retire"
    );
    assert_eq!(pole.authored().len(), 240);
    assert!(scene.wire_pole_state(1, &pole).unwrap().unwrap().0);
    cache
        .reconcile([home, neighbor].map(|tile| Demand { cpu_required: false, gpu_requested: true,
            tile,
            priority: 0,
            required: true,
        }))
        .unwrap();
    let next = cache.requests()[0];
    assert_ne!(next, ticket);
    let returned = ready(TileBytes::fetch(&files, &index, home))
        .unwrap()
        .with_source_ground()
        .build_r1(index.clone(), Some(context.clone()), None, || false)
        .unwrap();
    let physics = returned.physics.as_ref().unwrap().as_ref().unwrap();
    let _conversion = cache
        .reserve_temporary_cpu(Cooked::conversion_bytes(physics).unwrap())
        .unwrap();
    let cooked = Cooked::prepare(physics, CookLimits::default(), || false).unwrap();
    let bytes = returned.cpu_budget_bytes;
    assert!(cache.finish(next, Ok((returned, bytes))));
    scene.expect(1, next).unwrap();
    scene.prepare_install(1, next, cooked).unwrap().publish();
    let returned = cache.resident(home).unwrap().payload.as_ref().unwrap();
    let new_receipt = returned.wires.as_ref().unwrap();
    let retarget = Pole::prepare(next, &returned.world, new_receipt, 0).unwrap();
    assert!(
        pole.same_source(&retarget) && pole.matches_receipt(next, &returned.world, new_receipt)
    );
    let current = [LiveSource {
        ticket: next,
        world: &returned.world,
        receipt: new_receipt,
    }];
    let kept = [retarget.clone()];
    scene
        .prepare_wire_poles(
            1,
            &current,
            &kept,
            None,
            Work::prepare(&cache, &scope, &scratch).unwrap(),
        )
        .unwrap()
        .publish();
    assert_eq!(scene.props[0].body.body, body.body);
    assert!(scene.props[0].detached);
    assert_eq!(of(&scene.props[0]).unwrap().key().ticket, next);
    eprintln!(
        "Source pole descriptor={}B, records={}B, construction={}B, future128B, props={}B PropSource={}B, provenance strong additions at creation=0, later birth strong={}, span={:?}",
        descriptor_charge.bytes(),
        Scene::wire_pole_record_capacity_bytes(),
        Scene::wire_pole_construction_bytes(),
        size_of::<Prop>(),
        size_of::<PropSource>(),
        dead.strong_count(),
        pole.span()
    );
}
