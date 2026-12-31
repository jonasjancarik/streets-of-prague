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
fn actual_ujezd_lamp150_one_body_outage_pose_and_birth_retirement() {
    ujezd_lamp150(false);
}
#[test]
fn rapier_substeps_lamp_midpoint_detaches_once_on_the_same_body() {
    ujezd_lamp150(true);
}
fn diagonal_lamp_sweep(scene: &mut Scene, point: [f64; 3]) {
    // At 45 degrees both a side lamp and a pole almost 9 m off
    // the centreline are inside the rectangular source query.
    let origin = Vector::from_array(point);
    let angle = std::f64::consts::FRAC_PI_4;
    let rotation = Rotation::from_rotation_y(angle);
    let forward = rotation * Vector::X;
    let side = rotation * Vector::Z;
    let body = scene.backend.world.insert(
        RigidBodyBuilder::dynamic().translation(origin).rotation(Vector::Y * angle)
            .linvel(forward * 12.),
        ColliderBuilder::cuboid(6., 1.5, 1.2).mass(11000.),
    ).0;
    let outside = (origin + side * 8.5).to_array();
    let nose = (origin + forward * (8. + 24. * DT - 0.001)).to_array();
    let kerb = (origin + side * 3.199).to_array();
    assert!(scene.wire_pole_interested(outside));
    assert!(!scene.lamp_post_interested(outside));
    for wanted in [point, nose, kerb] {
        assert!(scene.lamp_post_interested(wanted));
        let [x, y, z] = wanted;
        let mut offered = false;
        scene.visit_lamp_post_bounds(&mut |[x0, y0, x1, y1], h, reaches| {
            offered |= (h-y).abs() <= 2.5 && x0 <= x && x <= x1 && y0 <= -z && -z <= y1
                && reaches([x, -z]);
        });
        assert!(offered);
    }
    let turning = (origin + side * 3.4).to_array();
    assert!(!scene.lamp_post_interested(turning));
    scene.backend.world.bodies[body].set_angvel(Vector::Y * 2., true);
    assert!(scene.lamp_post_interested(turning));
    // Keep an actual pitched and rolled collider's full silhouette,
    // including the outer corners on the leading end of its sweep.
    let rot = rotation * Rotation::from_rotation_x(0.1) * Rotation::from_rotation_z(-0.2);
    scene.backend.world.bodies[body].set_position(RigidTransform::from_parts(origin, rot), true);
    for a in [-6., 6.] {
        for b in [-1.5, 1.5] {
            for c in [-1.2, 1.2] {
                let p = origin + rot * Vector::new(a, b, c) + forward * (24. * DT);
                assert!(scene.lamp_post_interested([p.x, point[1], p.z]));
            }
        }
    }
    scene.backend.world.remove_body(body);
}

fn ujezd_lamp150(midpoint: bool) {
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
    let home = TileId(2, 1);
    let neighbor = TileId(1, 1);
    cache
        .reconcile([home, neighbor, TileId(2,2)].map(|tile| Demand { cpu_required: false, gpu_requested: true,
            tile,
            priority: 0,
            required: true,
        }))
        .unwrap();
    // Three genuine pages, but the existing Cache admits only two jobs at
    // once. Finish each batch before asking for the remaining real request.
    loop {
      let requests=cache.requests();
      if requests.is_empty(){break;}
      for ticket in requests {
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
    }
    let resident = cache.resident(home).unwrap();
    let ticket = resident.ticket;
    let tile = resident.payload.as_ref().unwrap();
    let world = &tile.world;
    let source = sop_world::street_lamps::Source::decode(
        &index,
        &ready(files.read("lamps.bin.gz")).unwrap(),
        &sop_core::network::GraphBudget::new(Default::default()),
    )
    .unwrap();
    let row = *source.rows().iter().find(|r| r.id == 1085).unwrap();
    assert_eq!(row.kind, 0);
    let models = Arc::new(sop_world::models::street_lamps::Prepared::prepare().unwrap());
    let ground = world
        .lamp_deck(row.point[0], row.point[1])
        .unwrap()
        .unwrap_or_else(|| world.lamp_terrain(row.point[0], row.point[1]).unwrap());
    // Actual nearest Source road segment. Both resident contexts retain the
    // real road points; this is the same strict30m Source facing selection.
    let (mut best, mut angle) = (30., None);
    for resident in cache.residents() {
        for road in &resident.payload.as_ref().unwrap().world.tiles[0]
            .metadata
            .drive
        {
            if road.tunnel {
                continue;
            }
            for line in road.pts.windows(2) {
                let ex = line[1][0] - line[0][0];
                let ey = line[1][1] - line[0][1];
                let d = ex * ex + ey * ey;
                let t = (((row.point[0] - line[0][0]) * ex + (row.point[1] - line[0][1]) * ey)
                    / if d == 0. { 1. } else { d })
                .clamp(0., 1.);
                let dx = line[0][0] + ex * t - row.point[0];
                let dy = line[0][1] + ey * t - row.point[1];
                let distance = dx.hypot(dy);
                if distance < best {
                    best = distance;
                    angle = Some(dy.atan2(dx));
                }
            }
        }
    }
    let style = crate::native_lamp_post_source::Style {
        ground,
        angle: angle.unwrap(),
        model: 0,
    };
    let strong = Arc::strong_count(world);
    let lamp = Lamp::survey(
        &source,
        row,
        crate::native_lamp_post_source::Owner {
            ticket,
            world,
            digest: tile.source_digest,
        },
        &models,
        style,
    )
    .unwrap();
    assert_eq!(strong, Arc::strong_count(world), "no birth World pin");
    assert_eq!(lamp.half(), [0.18, 3.75, 0.18]);
    assert_eq!(lamp.point(), row.point);
    if !midpoint { diagonal_lamp_sweep(&mut scene, lamp.root()); }
    let descriptor_charge = cache.reserve_temporary_cpu(lamp.retained_bytes()).unwrap();
    let scratch = cache
        .reserve_temporary_cpu(Scene::lamp_post_construction_bytes())
        .unwrap();
    let sources = [LiveSource {
        ticket,
        world,
        descriptor: &lamp,
    }];
    let wanted = [lamp.clone()];
    let shape_before = scene.status().shape_reservation_bytes;
    scene
        .prepare_lamp_posts(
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
    assert_eq!(proxy.shape().as_cylinder().unwrap().radius, 0.15);
    assert!(!super::super::raycast_vehicle::support_collider(
        body.collider,
        proxy
    ));
    assert_eq!(scene.status().shape_reservation_bytes, shape_before + 128);
    // The failed Praha pair59311/76890 is this SAME authenticated physical
    // survey pair475/601 in the already qualified Ujezd2_2 projection. Both
    // genuine standing proxies used to pin each other forever through the
    // conservative0.15m retirement margin, exhausting the SAME32 props.
    let pair_owner=cache.resident(TileId(2,2)).unwrap();
    let pair_ticket=pair_owner.ticket;
    let pair_tile=pair_owner.payload.as_ref().unwrap();
    let pair_credit=cache.reserve_temporary_cpu(2*Lamp::reservation_bytes()).unwrap();
    let pair=[475,601].map(|id|{
        let row=*source.rows().iter().find(|r|r.id==id).unwrap();
        let ground=pair_tile.world.lamp_deck(row.point[0],row.point[1]).unwrap()
            .unwrap_or_else(||pair_tile.world.lamp_terrain(row.point[0],row.point[1]).unwrap());
        // The standing canonical cylinder is angle-independent; its real
        // authored position/height/model and World/digest remain authenticated.
        Lamp::survey(&source,row,crate::native_lamp_post_source::Owner{ticket:pair_owner.ticket,world:&pair_tile.world,digest:pair_tile.source_digest},&models,
            crate::native_lamp_post_source::Style{ground,angle:0.,model:0}).unwrap()
    });
    let distance=(pair[0].point()[0]-pair[1].point()[0]).hypot(pair[0].point()[1]-pair[1].point()[1]);
    assert!((distance-0.35535154323872653).abs()<1e-8,"actual Source pair moved");
    let pair_sources=[LiveSource{ticket,world,descriptor:&lamp},LiveSource{ticket:pair_owner.ticket,world:&pair_tile.world,descriptor:&pair[0]},LiveSource{ticket:pair_owner.ticket,world:&pair_tile.world,descriptor:&pair[1]}];
    let pair_wanted=[lamp.clone(),pair[0].clone(),pair[1].clone()];
    scene.prepare_lamp_posts(1,&pair_sources,&pair_wanted,None,Work::prepare(&cache,&scope,&scratch).unwrap()).unwrap().publish();
    assert_eq!(scene.props.len(),3);
    assert!(scene.can_retire_lamp_post(1,&pair[0],None).unwrap(),"authentic standing Source pair must not mutually pin temporary leases");
    assert!(scene.can_retire_lamp_post(1,&pair[1],None).unwrap());
    assert!(!scene.can_retire_lamp_post(1,&pair[0],Some(pair[0].point())).unwrap(),"actual walker remains a supporter");
    let peer=scene.backend.world.insert(RigidBodyBuilder::fixed().translation(Vector::from_array(pair[0].root())),ColliderBuilder::ball(0.5).mass(1.)).0;
    assert!(!scene.can_retire_lamp_post(1,&pair[0],None).unwrap(),"unknown fixed gameplay owner cannot be discarded by its body type");
    scene.backend.world.bodies[peer].set_body_type(RigidBodyType::Dynamic,true);
    scene.backend.world.bodies[peer].sleep();
    assert!(!scene.can_retire_lamp_post(1,&pair[0],None).unwrap(),"sleeping dynamic supporter remains live");
    scene.backend.world.bodies[peer].set_body_type(RigidBodyType::KinematicPositionBased,true);
    assert!(!scene.can_retire_lamp_post(1,&pair[0],None).unwrap(),"legacy kinematic peer remains live");
    scene.backend.world.remove_body(peer);
    scene.prepare_lamp_posts(1,&sources,&wanted,None,Work::prepare(&cache,&scope,&scratch).unwrap()).unwrap().publish();
    assert_eq!(scene.props.len(),1,"both unneeded Source leases retire atomically without changing any standing art/world source");
    drop(pair_wanted);drop(pair);drop(pair_credit);
    // The pair is no longer admitted. Return the auxiliary IR before the
    // original single-lamp collision/detachment lifecycle continues.
    let pair_shape=scene.chunks.iter().find(|c|c.ticket==pair_ticket).unwrap().bytes;
    scene.retire(1,pair_ticket).unwrap();
    let shape_before=shape_before.checked_sub(pair_shape).unwrap();
    assert_eq!(scene.status().shape_reservation_bytes,shape_before+128,"only the exact retired auxiliary IR leaves the standing-lamp invoice");
    let contact_peer = scene.backend.world.insert(
        RigidBodyBuilder::dynamic().translation(Vector::from_array(lamp.root())),
        ColliderBuilder::ball(0.5).mass(1.),
    ).0;
    scene.backend.world.bodies[contact_peer].sleep();
    assert!(!scene.can_retire_lamp_post(1, &lamp, None).unwrap());
    // R107b: a standing post can leave the current offer scan while a real
    // contact still retains it in `wanted`. Omitting its live source is not a
    // retirement or a valid transaction. The exact wanted/current union below
    // authenticates it again without replacing its one existing body.
    assert!(matches!(
        scene.prepare_lamp_posts(
            1, &[], &wanted, None,
            Work::prepare(&cache, &scope, &scratch).unwrap(),
        ),
        Err(Error::ForeignSource)
    ));
    assert_eq!(scene.props[0].body.body, body.body);
    scene
        .prepare_lamp_posts(
            1,
            &sources,
            &wanted,
            None,
            Work::prepare(&cache, &scope, &scratch).unwrap(),
        )
        .unwrap()
        .publish();
    assert_eq!(scene.props[0].body.body, body.body);
    scene.backend.world.remove_body(contact_peer);
    // No standing contact proxy cap is accepted by the real support query.
    scene
        .backend
        .world
        .detect_collisions(&super::super::trunks::root_proxy::Hooks, &());
    let origin = Vector::from_array(lamp.root());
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
    let p = [row.point[0], row.point[1], ground];
    let mut car = sop_core::driving::Car::new(p[0] + 3., p[1], std::f64::consts::PI);
    car.vx = -14.;
    if midpoint {
        // The bumper starts outside the standing witness margin, but reaches
        // the real post during solve one, before the next 60 Hz city tick.
        let gap = -car.vx * super::super::DT * 0.25;
        car.x = p[0] + car.dimensions().length * 0.5 + crate::native_lamp_post_source::RADIUS + gap;
    }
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
        if midpoint {
            scene.backend.split = Some(super::super::backend::substeps::Split::new());
            assert!(standing_contact(&scene.backend, scene.r2_body().unwrap(), &scene.props[0])
                .unwrap().is_none(), "must not already qualify before the first half");
        }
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
        let batch = scene.take_lamp_post_knocks(1).unwrap();
        for r in batch.records() {
            if r.kind == Kind::Detachment {
                assert!(fixing.is_none(), "once-only Source fixing");
                fixing = Some((r.speed, r.mass, r.point));
            }
        }
        scene.take_r2_prop_impacts(1).unwrap();
        scene.acknowledge_r2(1).unwrap();
        if midpoint {
            assert_eq!(scene.steps(), 1);
            assert!(scene.r2_midpoint(1, 1, None).unwrap()[3][0] < m[3][0]);
            assert!(fixing.is_some(), "the second solve must not arrest the car on a missed fixing");
            assert!(scene.props[0].pending_fixing.is_none());
            assert_eq!(scene.props[0].heard_step, Some(1));
            assert!(scene.r2.as_ref().unwrap().loose.release_order().eq([0]));
        }
        if fixing.is_some() {
            break;
        }
    }
    let fixing = fixing.expect("actual R2 Hatch must detach actual Source lamp1085");
    assert!(fixing.0 > TOUGH * GIVE);
    assert_eq!(fixing.1, car.mass());
    assert!(car.damage >= GIVE * 2. * 0.85);
    assert_eq!(scene.props[0].body.body, body.body);
    assert!(scene.props[0].detached);
    assert!(scene.post_support_body(body.body,&scene.backend.world.bodies[body.body]),"actual detached Source prop remains a live supporter");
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
        lamp.half()
    );
    assert!((scene.backend.world.bodies[body.body].mass() - MASS).abs() < 1e-8);
    assert_eq!(
        scene.status().shape_reservation_bytes,
        shape_before + super::super::r2::SHAPE_CAPACITY_BYTES
    );
    let (_, delta, _) = scene.lamp_post_state(1, &lamp).unwrap().unwrap();
    assert!(delta.iter().flatten().all(|v| v.is_finite()));
    assert_ne!(
        delta,
        lamp.rest(),
        "draw follows actual moved body, not the standing matrix"
    );
    // Actual sleeping support prevents retirement even when every visual page is gone.
    let parked = scene
        .backend
        .world
        .insert(
            RigidBodyBuilder::dynamic().translation(Vector::from_array(lamp.centre())),
            ColliderBuilder::ball(0.5).mass(1.),
        )
        .0;
    scene.backend.world.bodies[parked].sleep();
    assert!(!scene.can_retire_lamp_post(1, &lamp, None).unwrap());
    scene.backend.world.remove_body(parked);
    // Move the existing sole actor to another real tile; no provenance-only pin
    // is added for its birth. Current swept support still uses the normal Pins.
    let chassis = scene.r2_body().unwrap();
    scene.backend.world.bodies[chassis.body].set_enabled(false);
    scene.backend.world.bodies[body.body]
        .set_translation(Vector::new(-120., p[2] + 2., 190.), true);
    scene.backend.world.bodies[body.body].set_linvel(Vector::ZERO, true);
    scene.backend.world.bodies[body.body].sleep();
    scene.prepare_pins(None, None).unwrap();
    assert!(!scene.support_demands().any(|d| d.tile == home));
    scene.retire(1, ticket).unwrap();
    assert_eq!(scene.props[0].body.body, body.body);
    assert!(scene.lamp_post_state(1, &lamp).unwrap().unwrap().0);
    // An unchanged detached authority uses its own exact retained descriptor;
    // unlike a standing post, it no longer needs a birth World witness.
    scene.prepare_lamp_posts(
        1, &[], &wanted, None,
        Work::prepare(&cache, &scope, &scratch).unwrap(),
    ).unwrap().publish();
    assert_eq!(scene.props[0].body.body, body.body);
    let dead = Arc::downgrade(world);
    let retired = cache
        .reconcile([Demand { cpu_required: false, gpu_requested: true,
            tile: neighbor,
            priority: 0,
            required: true,
        }])
        .unwrap();
    assert_eq!(retired, [ticket,pair_ticket],"both genuinely prepared unneeded Cache pages retire");
    assert!(
        dead.upgrade().is_none(),
        "independent lamp must not pin birth World after real Cache+Scene retire"
    );
    assert!(lamp.rest().iter().flatten().all(|n| n.is_finite()));
    assert!(scene.lamp_post_state(1, &lamp).unwrap().unwrap().0);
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
    let retarget = Lamp::survey(
        &source,
        row,
        crate::native_lamp_post_source::Owner {
            ticket: next,
            world: &returned.world,
            digest: returned.source_digest,
        },
        &models,
        style,
    )
    .unwrap();
    assert!(lamp.same_body(&retarget));
    let current = [LiveSource {
        ticket: next,
        world: &returned.world,
        descriptor: &retarget,
    }];
    let kept = [retarget.clone()];
    scene
        .prepare_lamp_posts(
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
        "Source lamp descriptor={}B, records={}B, construction={}B, future128B, props={}B PropSource={}B, provenance strong additions at creation=0, later birth strong={}, half={:?}",
        descriptor_charge.bytes(),
        Scene::lamp_post_record_capacity_bytes(),
        Scene::lamp_post_construction_bytes(),
        size_of::<Prop>(),
        size_of::<PropSource>(),
        dead.strong_count(),
        lamp.half()
    );
}
