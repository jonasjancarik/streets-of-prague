// CPU source cooking and owner checks. Primitive fixtures below are explicit.
#[test]
fn actual_praha_tin_capture_cooks_without_native_map_admission() {
    use sop_world::{AssetSource, tile_job::TileBytes};
    use std::{
        future::Future,
        path::PathBuf,
        task::{Context, Poll, Waker},
    };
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
    let files =
        Files(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../public/data/praha_now"));
    let index = Arc::new(MapIndex::decode(&ready(files.read("index.json")).unwrap()).unwrap());
    let context = Arc::new(ready(sop_world::tile_sources::TileSources::fetch(&files)).unwrap());
    let tile = ready(TileBytes::fetch(&files, &index, TileId(52, 61)))
        .unwrap()
        .build_r1(index.clone(), Some(context), None, || false)
        .unwrap();
    let source = tile.physics.as_ref().unwrap().as_ref().unwrap();
    let cooked = Cooked::prepare(source, CookLimits::default(), || false).unwrap();
    assert_eq!(cooked.stats().triangles, source.stats().triangles);
    assert!(Arc::ptr_eq(&cooked.world, &tile.world));
    assert!(cooked.stats().shape_reservation_bytes <= 63 * 1024 * 1024);
    eprintln!("actualPraha52_61 cooked {:?}", cooked.stats());
    let assets = Arc::new(
        bins::Assets::prepare(Arc::new(
            sop_world::models::furniture_bins::PreparedBins::prepare().unwrap(),
        ))
        .unwrap(),
    );
    let mut scene = Scene::new(
        1,
        index,
        assets,
        Limits {
            shape_bytes: 63 * 1024 * 1024,
            ..Limits::default()
        },
    )
    .unwrap();
    let ticket = Ticket {
        tile: TileId(52, 61),
        generation: 1,
    };
    scene.expect(1, ticket).unwrap();
    scene.install(1, ticket, cooked).unwrap();
    assert!(scene.matches_source(ticket, source));
    assert_eq!(scene.status().chunks, 1);
    assert_eq!(scene.status().props, 0);
    assert_eq!(scene.steps(), 0);
    assert!(!scene.status().solve_timing_enabled);
    scene.prepare_step(1,None).unwrap().run().unwrap();
    assert_eq!(scene.status().solve_count,0,"ordinary pipeline timing stays off");
    scene.set_solve_timing(true);
    assert!(matches!(scene.prepare_step(2,None),Err(Error::Epoch)));
    drop(scene.prepare_step(1,None).unwrap());
    assert_eq!(scene.status().solve_count,0,"refused/dropped preparation did not solve");
    assert_eq!(scene.status().solve_ms,0.);
    scene.prepare_step(1,None).unwrap().run().unwrap();
    let timed=scene.status();
    assert_eq!(timed.solve_count,1);
    assert!(timed.solve_ms.is_finite()&&timed.solve_ms>0.);
    scene.set_solve_timing(false);
    scene.prepare_step(1,None).unwrap().run().unwrap();
    assert_eq!(scene.steps(),3,"diagnostics never skip actual pipeline steps");
    assert_eq!(scene.status().solve_count,timed.solve_count);
    assert_eq!(scene.status().solve_ms,timed.solve_ms);
    // No State/Home/Catalogue/native activation or gameplay/GPU claim.
}
#[test]
fn actual_ujezd_capture_cooks_within_existing_r1_caps() {
    use sop_world::{AssetSource, tile_job::TileBytes};
    use std::{
        future::Future,
        path::PathBuf,
        task::{Context, Poll, Waker},
    };
    struct Files(PathBuf);
    impl AssetSource for Files {
        async fn read(&self, p: &str) -> anyhow::Result<Vec<u8>> {
            sop_world::validate_path(p)?;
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
            Poll::Pending => panic!("fixture file source is immediate"),
        }
    }
    let files =
        Files(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../public/data/ujezd_now"));
    let index =
        Arc::new(MapIndex::decode(&std::fs::read(files.0.join("index.json")).unwrap()).unwrap());
    let catalogue = Arc::new(
        sop_world::native_bins::Catalogue::decode(
            index.clone(),
            &ready(files.read("street-furniture.json")).unwrap(),
            &ready(files.read("lamps.bin.gz")).unwrap(),
        )
        .unwrap(),
    );
    let context = Arc::new(ready(sop_world::tile_sources::TileSources::fetch(&files)).unwrap());
    let tile = ready(TileBytes::fetch(&files, &index, TileId(2, 1)))
        .unwrap()
        .build_with_sources_and_coverage_and_bins_and_physics(
            index.clone(),
            Some(context),
            &[],
            Some(catalogue.clone()),
            true,
            || false,
        )
        .unwrap();
    let source = tile.physics.as_ref().unwrap().as_ref().unwrap();
    let cooked = Cooked::prepare(source, CookLimits::default(), || false).unwrap();
    assert_eq!(cooked.stats().triangles, source.stats().triangles);
    assert_eq!(
        cooked.stats().degenerate_triangles,
        source.stats().degenerate_triangles
    );
    // Keep all seven prior solids and the additional R484 permanent
    // furniture cuboids. This cold, unmerged cook must retain both.
    let mut fixed=source.layers().iter().filter(|l|l.provenance()==sop_world::physics_source::Provenance::FixedFurniture);
    let faces=fixed.next().expect("actual Újezd 2_1 permanent furniture").triangles().len();
    assert!(faces>0 && faces.is_multiple_of(12));
    assert!(fixed.next().is_none());
    assert_eq!(cooked.stats().layers, 7+1);
    assert_eq!(cooked.colliders.len(), 7+1);
    assert!(Arc::ptr_eq(&cooked.world, &tile.world));
    eprintln!("actual 2_1 cooked {:?}", cooked.stats());
    let neighbor = ready(TileBytes::fetch(&files, &index, TileId(2, 2)))
        .unwrap()
        .build_r1(index, None, None, || false)
        .unwrap();
    let neighbor_source = neighbor.physics.as_ref().unwrap().as_ref().unwrap();
    let neighbor_cooked =
        Cooked::prepare(neighbor_source, CookLimits::default(), || false).unwrap();
    eprintln!(
        "actual2_2 cooked {:?}; combinedShape={}",
        neighbor_cooked.stats(),
        cooked.stats().shape_reservation_bytes + neighbor_cooked.stats().shape_reservation_bytes
    );
    let assets = Arc::new(
        bins::Assets::prepare(Arc::new(
            sop_world::models::furniture_bins::PreparedBins::prepare().unwrap(),
        ))
        .unwrap(),
    );
    let mut scene = Scene::new(
        1,
        tile.world.index.clone(),
        assets.clone(),
        Limits {
            shape_bytes: 63 * 1024 * 1024,
            ..Limits::default()
        },
    )
    .unwrap();
    let ticket = Ticket {
        tile: TileId(2, 1),
        generation: 1,
    };
    scene.expect(1, ticket).unwrap();
    scene.install(1, ticket, cooked).unwrap();
    let next = Ticket {
        tile: TileId(2, 2),
        generation: 1,
    };
    scene.expect(1, next).unwrap();
    scene.install(1, next, neighbor_cooked).unwrap();
    let receipt = tile.bins.as_ref().unwrap().as_ref().unwrap();
    // Real neighbouring resident, with 2_2 serving as the retained Home.
    // The 2_1 ticket must match before publishing any additional collider.
    let input=actors::Inputs::default();
    let mapped=receipt.instances().iter().find(|r|r.row==905).unwrap();
    let at=[f64::from(mapped.matrix[12]),-f64::from(mapped.matrix[14])];
    let bins_for=|t:Ticket|(t==ticket).then_some(receipt);
    scene.set_r2_walker_support(Some((at,[6.,0.]))).unwrap();
    scene.prepare_r2_support_original(None,None).unwrap();
    assert_eq!(scene.reconcile_bins(1,next.tile,&input,|_|None),Err(Error::StaleTicket));
    assert!(scene.poses().is_empty());
    scene.reconcile_bins(1,next.tile,&input,bins_for).unwrap();
    let fixed=scene.props.iter().find(|p|p.row==Some(905)).unwrap().body.body;
    assert!(!scene.backend.world.bodies[fixed].is_dynamic());
    scene.reconcile_bins(1,next.tile,&input,bins_for).unwrap();
    assert_eq!(scene.props.iter().find(|p|p.row==Some(905)).unwrap().body.body,fixed);
    scene.set_r2_walker_support(None).unwrap();
    scene.prepare_r2_support_original(None,None).unwrap();
    scene.reconcile_bins(1,next.tile,&input,bins_for).unwrap();
    assert!(!scene.backend.world.bodies.contains(fixed));
    assert!(scene.poses().is_empty());
    assert_eq!(scene.steps(),0);
    for row in [905, 906] {
        scene
            .add_bin(
                1,
                bins::Seed::from_receipt(receipt.clone(), row, &assets).unwrap(),
            )
            .unwrap();
    }
    scene
        .with_render_poses(|poses| {
            assert_eq!(poses.len(), 2);
            assert!(
                poses
                    .iter()
                    .all(|p| Arc::ptr_eq(p.source().catalogue(), &catalogue))
            );
        })
        .unwrap();
    scene.prepare_step(1, None).unwrap().run().unwrap();
    assert_eq!(scene.steps(), 1);
    assert!(scene.poses().iter().all(|p| !p.detached));
    assert!(matches!(
        scene.retire(1, ticket),
        Err(Error::Pinned(TileId(2, 1)))
    ));
    scene.retire(1, next).unwrap();
    assert!(!scene.matches_source(next, neighbor_source));
    assert!(scene.matches_source(ticket, source));
    // Same real Home/cooker above, one original Hatch and one shared Scene.
    // Controlled CPU contact setup, not an ordinary Prague driving receipt.
    // Genuine source row/model/cooker; start just OUTSIDE the fixed bin so
    // the sole pipeline, not the pre-overlap query, discovers first contact.
    let target=scene.props.iter().find(|p|p.row==Some(905)).unwrap();
    let centre=scene.backend.pose(target.body).0;
    let half_length=sop_core::driving::Car::new(0.,0.,0.).dimensions().length/2.;
    let mut car=sop_core::driving::Car::new(centre[0]-scene.assets.half()[0]-half_length-0.045,-centre[2],0.);
    car.vx=6.;
    let mut support=sop_core::support::Support::default();support.track(&*tile.world,car.x,car.y);
    let matrix=sop_core::presentation::car_transform(&car,&support,&*tile.world).unwrap().render_matrix_f64().to_cols_array_2d();
    let input=actors::Inputs::default();let before=scene.steps();
    scene.prepare_r2(1,&car,matrix,&input).unwrap();
    assert!(matches!(scene.prepare_step(1,None),Err(Error::ForeignSource)),"second legacy Scene authority must refuse");
    let mut accepted=None;
    for _ in 0..60{
        assert!(scene.prepare_r2_contact_budget(1).unwrap());
        scene.run_r2(1,&mut car,Some(sop_core::driving::Controls{handbrake:accepted.is_some(),..Default::default()}),&input,Default::default()).unwrap();
        assert_eq!(car.external_motion.unwrap().sequence,scene.steps(),"later R2 admission joins the existing R1 Scene clock");
        assert!(scene.acknowledge_r2(1).is_err(),"unconsumed prop batch must not disappear");
        assert!(scene.take_r2_prop_impacts(2).is_err(),"foreign epoch must not drain actual source");
        let batch=scene.take_r2_prop_impacts(1).unwrap();
        for r in batch.records(){if matches!(r.rule,prop_impacts::Rule::Detachment){assert!(accepted.is_none(),"fixing gameplay delivered twice");accepted=Some(*r);}}
        assert!(scene.take_r2_prop_impacts(1).is_err(),"same physical frame drained twice");
        scene.acknowledge_r2(1).unwrap();
    }
    let accepted=accepted.expect("actual fixed first contact must accept Source knock");
    assert_eq!(accepted.row,905);assert_eq!(accepted.source_digest,source.source_digest());
    assert!(accepted.impulse_to_prop.iter().map(|x|x*x).sum::<f64>()>0.);
    let speed=accepted.fixing_speed.unwrap();assert!(speed>2.5);
    assert!((accepted.damage-speed*0.05*0.5*0.85).abs()<1e-12);
    assert_eq!(accepted.dent_force,speed*0.05);
    assert_eq!(accepted.notice.is_some(),speed*0.3>=1.2);
    assert!(scene.props.iter().find(|p|p.row==Some(905)).unwrap().detached);
    // The second real row remains fixed through the car case. A walker
    // must use its existing lease and body, including across a repeated call.
    let target=scene.props.iter().find(|p|p.row==Some(906)).unwrap();
    assert!(!target.detached);
    let handle=target.body.body;
    let piece=|scene:&Scene|scene.loose_pieces(1).unwrap().collect::<Result<Vec<_>,_>>().unwrap();
    let initial=piece(&scene);
    assert_eq!(initial.len(),1);
    assert!(scene.loose_pieces(2).is_err());
    let fixed_pose=scene.poses().iter().find(|p|p.row==906).unwrap().model;
    let [x,y,z,_]=fixed_pose[3];
    let (c,s)=(fixed_pose[0][0],-fixed_pose[0][2]);
    let mut walker=sop_core::player::Walker{x:x-c*0.9,y:-z-s*0.9,vx:c*4.99,vy:s*4.99,..Default::default()};
    scene.kick_bins(1,&walker,(Some(y+0.04), 0),&mut||panic!("slow"),|_,_|panic!("slow")).unwrap();
    walker.vx=6.*c;
    walker.vy=6.*s;
    scene.kick_bins(1,&walker,(Some(y+2.), 0),&mut||panic!("above"),|_,_|panic!("above")).unwrap();
    let mut draws=0;
    let mut notes=0;
    for _ in 0..2 {
        scene.kick_bins(1,&walker,(Some(y+0.04), 0),&mut||{draws+=1;0.75},|k,_|{
            notes+=1;
            assert_eq!((k.row,k.spill),(906,7));
            assert!((k.speed-1.8).abs()<1e-8);
            let want=1.15*6./(1./80.+1./25.)/25.;
            assert!((k.velocity[0]-c*want).hypot(k.velocity[1]-s*want)<1e-7,"{:?}",k.velocity);
        }).unwrap();
    }
    assert_eq!((draws,notes),(1,1));
    let live=piece(&scene);
    assert_eq!(live.len(),2);
    let loose=live.iter().find(|p|p.piece_key!=initial[0].piece_key).unwrap();
    assert!(loose.piece_key>initial[0].piece_key);
    assert!(loose.car_key.is_none());
    assert_eq!(loose.kind,sop_core::traffic::ObstacleKind::Piece);
    let centre=scene.backend.world.bodies[handle].translation();
    assert_eq!([loose.x,loose.z.unwrap(),-loose.y],centre.to_array());
    let [a,_,b]=assets.half();
    assert_eq!(loose.r,(a.min(b)*0.6+a.max(b)*0.4).max(0.3)+0.25);
    let pose=scene.poses().iter().find(|p|p.row==906).unwrap();
    assert!(pose.detached && !pose.sleeping);
    assert_eq!(pose.model,fixed_pose);
    assert_eq!([loose.vx,-loose.vy],[pose.linear_velocity[0],pose.linear_velocity[2]]);
    assert!((pose.angular_velocity[1]-0.3).abs()<1e-7,"{:?}",pose.angular_velocity);
    assert_eq!(scene.props.iter().find(|p|p.row==Some(906)).unwrap().body.body,handle);
    let detached:Vec<_>=scene.props.iter().filter(|p|p.detached).map(|p|(p.row,p.body.body)).collect();
    assert!(detached.contains(&(Some(906),handle)));
    scene.reconcile_bins(1,next.tile,&input,bins_for).unwrap();
    assert_eq!(scene.props.iter().filter(|p|p.detached).map(|p|(p.row,p.body.body)).collect::<Vec<_>>(),detached);
    assert!(piece(&scene).iter().any(|o|o.piece_key==loose.piece_key));
    prop_impacts::exercise_pair_fixture(&assets,receipt);
    npc_prop_impacts::exercise_scene_fixture(&tile,assets.clone(),receipt);
    assert_eq!(scene.steps(),before+60);assert!(car.external_motion.unwrap().wheel_contact.into_iter().any(|v|v));
    // A non-helicopter descent shares this scene with the still-live hatch.
    // The target comes from the same Source step that drives the host.
    let mut w=sop_core::player::Walker{x:car.x,y:car.y,h:0.6,..Default::default()};
    let mut floor=sop_core::support::Support::default();
    floor.track(&*tile.world,w.x,w.y);
    let height=floor.height.unwrap()+8.;
    w.flight=Some(sop_core::flight::Flight{height,peak:height,vz:-4.,inflation:0.,open:false,from_x:w.x,from_y:w.y,deck:0,helicopter:false});
    let pose_at=|w:&sop_core::player::Walker|glam::DMat4::from_rotation_translation(glam::DQuat::from_rotation_y(w.h),glam::dvec3(w.x,w.flight.unwrap().height,-w.y)).to_cols_array_2d();
    let mut actor=actors::Snapshot{key:actors::Key::Walker,primitive:actors::Primitive::Capsule{radius:0.3,half_segment:0.5,offset:0.8},
        matrix:pose_at(&w),velocity:[0.;3],angular_velocity:[0.;3],mass:0.};
    let (result,landing)=w.try_update_swept(DT,sop_core::driving::Controls{steer:0.8,jump:true,..Default::default()},
        &mut floor,&*tile.world,|_,_|panic!("airborne"),sop_core::flight::MotionOptions{figure_size:1.,allow_deploy:true}).unwrap();
    assert!(w.flight.unwrap().open && w.flight.unwrap().height<height && landing.is_none() && !result.landed);
    let end=actors::Snapshot{matrix:pose_at(&w),..actor};
    assert!(scene.cast_flight_person(1,&actor,&end,None).unwrap().is_none());
    actor.velocity=std::array::from_fn(|i|(end.matrix[3][i]-actor.matrix[3][i])/DT);
    actor.angular_velocity[1]=sop_core::network::turn_of(0.6,w.h)/DT;
    let mut airborne=actors::Inputs::default();
    airborne.push_flight(actor).unwrap();
    let matrix=sop_core::presentation::car_transform(&car,&support,&*tile.world).unwrap().render_matrix_f64().to_cols_array_2d();
    scene.prepare_r2(1,&car,matrix,&airborne).unwrap();
    assert!(scene.prepare_r2_contact_budget(1).unwrap());
    scene.run_r2(1,&mut car,None,&airborne,Default::default()).unwrap();
    let (_,handle)=scene.r2.as_ref().unwrap().walker_body().unwrap();
    let(actual,q)=scene.backend.pose(handle);
    assert!(scene.flight_person_readback(1,before+61,&end),"step {} requested {actor:?} expected {end:?} read {actual:?} {q:?} v {:?}",scene.steps(),scene.backend.velocity(handle));
    assert!(!scene.flight_person_readback(1,before+61,&actor));
    scene.take_r2_prop_impacts(1).unwrap();
    scene.acknowledge_r2(1).unwrap();
    assert!(!scene.flight_person_readback(1,before+61,&end));
    assert!(scene.flight_contact_motion(1,before+61,&actor).is_none());
    // Separate controlled contact input at the actual current hatch roof.
    // Keep the real hatch and prop owners running throughout.
    let roof=&scene.backend.world.colliders[scene.r2_body().unwrap().collider];
    let top=roof.shape().compute_local_aabb().maxs.y;
    let here=roof.position().transform_point(rapier3d_f64::math::Vector::new(0.,top-0.01,0.));
    let falling=actors::Snapshot{matrix:glam::DMat4::from_translation(glam::DVec3::from_array(here.to_array())).to_cols_array_2d(),
        velocity:[0.,-9.,0.],angular_velocity:[0.;3],..actor};
    airborne.clear();
    let matrix=sop_core::presentation::car_transform(&car,&support,&*tile.world).unwrap().render_matrix_f64().to_cols_array_2d();
    scene.prepare_r2(1,&car,matrix,&airborne).unwrap();
    assert!(scene.r2.as_ref().unwrap().walker_body().is_none());
    airborne.push_flight(falling).unwrap();
    scene.prepare_r2(1,&car,matrix,&airborne).unwrap();
    assert!(scene.prepare_r2_contact_budget(1).unwrap());
    scene.run_r2(1,&mut car,None,&airborne,Default::default()).unwrap();
    let (position,velocity)=scene.flight_contact_motion(1,before+62,&falling).expect("physical roof contact");
    assert!(velocity[1]>-9. && position[1]>here.y-9.*DT);
    assert!(scene.flight_contact_motion(1,before+62,&actor).is_none());
    assert!(scene.flight_contact_motion(1,before+61,&falling).is_none());
    let mut solved=falling;
    solved.matrix[3][..3].copy_from_slice(&position);
    assert!(scene.flight_person_readback(1,before+62,&solved));
    scene.take_r2_prop_impacts(1).unwrap();
    scene.acknowledge_r2(1).unwrap();
    assert!(scene.status().owned_bytes<=R2_OWNER_RECORD_BYTES);assert!(scene.status().shape_reservation_bytes<=63*1024*1024);
    eprintln!("actual R2 Source Home owner={} shape={} primitiveCapacity={} records={}",scene.status().owned_bytes,scene.status().shape_reservation_bytes,r2::SHAPE_CAPACITY_BYTES,r2::records_capacity_bytes(scene.limits));
}
// Explicit primitive World fixture; no Prague producer completeness claim.
pub(super) fn primitive_source() -> sop_world::physics_source::Prepared {
    use sop_world::{
        HeightGrid, Mesh, TileMetadata,
        bounded::Tile,
        physics_source::{Collector, Kind, Provenance, Role},
    };
    let index=Arc::new(MapIndex::decode(br#"{"format":2,"area":"physics-cooker-fixture","built":"primitive","size":[20,20],"origin":[0,0],"tile":20,"cols":1,"rows":1,"tiles":[[0,0,0]],"terrain":{"n":3,"step":10}}"#).unwrap());
    let world = Arc::new(
        World::streamed_tile(
            index.clone(),
            Tile {
                metadata: TileMetadata::decode(br#"{"i":0,"j":0,"box":[0,0,20,20]}"#, &index, 0, 0)
                    .unwrap(),
                grid: HeightGrid {
                    n: 3,
                    step: 10.,
                    heights: vec![2.5; 9],
                    labels: None,
                },
            },
            Mesh::default(),
            0,
            0,
        )
        .unwrap(),
    );
    let mut source = Collector::new(
        index,
        TileId(0, 0),
        [7; 32],
        world.bounds,
        Default::default(),
    )
    .unwrap();
    let triangles = [
        [[0., 0., 2.5], [20., 0., 2.5], [0., 20., 2.5]],
        [[20., 0., 2.5], [20., 20., 2.5], [0., 20., 2.5]],
    ];
    for t in triangles {
        source
            .triangle(Kind::Terrain, Provenance::TerrainLattice, 0, Role::Solid, t)
            .unwrap();
    }
    source.complete(Kind::Terrain).unwrap();
    source
        .triangle(
            Kind::Road,
            Provenance::RoadDrape,
            0,
            Role::RoadOverlayTerrain,
            triangles[0],
        )
        .unwrap();
    source.complete(Kind::Road).unwrap();
    for kind in Kind::ALL {
        if kind != Kind::Terrain && kind != Kind::Road {
            source.absent(kind).unwrap();
        }
    }
    source.finish(world).unwrap()
}
#[test]
fn sealed_source_cooking_is_bounded_and_install_is_map_owned() {
    let source = primitive_source();
    assert!(matches!(
        Cooked::prepare(&source, CookLimits::default(), || true),
        Err(CookError::Cancelled)
    ));
    assert!(matches!(
        Cooked::prepare(
            &source,
            CookLimits {
                triangles: 0,
                ..Default::default()
            },
            || false
        ),
        Err(CookError::Limit)
    ));
    let cooked = Cooked::prepare(&source, CookLimits::default(), || false).unwrap();
    assert_eq!(cooked.stats().triangles, 2);
    assert_eq!(cooked.stats().overlap_triangles, 1);
    assert_eq!(cooked.colliders.len(), 1);
    assert!(
        cooked.stats().construction_reservation_bytes >= cooked.stats().shape_reservation_bytes
    );
    let mesh = cooked.colliders[0].shape().as_trimesh().unwrap();
    assert_eq!(mesh.vertices()[0].to_array(), [0., 2.5, -0.]);
    let mut foreign = scene();
    let ticket = Ticket {
        tile: TileId(0, 0),
        generation: 1,
    };
    foreign.expect(1, ticket).unwrap();
    assert_eq!(foreign.install(1, ticket, cooked), Err(Error::ForeignMap));
    assert_eq!(foreign.status().chunks, 0);
    let assets = Arc::new(
        bins::Assets::prepare(Arc::new(
            sop_world::models::furniture_bins::PreparedBins::prepare().unwrap(),
        ))
        .unwrap(),
    );
    // The Native opt-in does not relax Scene::new or an explicit smaller limit.
    let native=Limits{shape_bytes:NATIVE_R2_SHAPE_BYTES,..Default::default()};
    assert!(matches!(Scene::new(1,source.index().clone(),assets.clone(),native),Err(Error::Limit)));
    assert!(matches!(Scene::new_with_memory_profile(1,source.index().clone(),assets.clone(),Limits{shape_bytes:NATIVE_R2_SHAPE_BYTES+1,..native},SceneMemoryProfile::NativeFullCity),Err(Error::Limit)));
    assert!(matches!(Scene::new_with_memory_profile(1,source.index().clone(),assets.clone(),Limits{chunks:10,..native},SceneMemoryProfile::NativeFullCity),Err(Error::Limit)));
    let mut full=Scene::new_with_memory_profile(1,source.index().clone(),assets.clone(),native,SceneMemoryProfile::NativeFullCity).unwrap();
    full.configure_r2_budget().unwrap();
    assert_eq!(full.status().memory_profile,SceneMemoryProfile::NativeFullCity);
    assert_eq!((full.status().shape_limit_bytes,full.status().static_collider_limit),(192*1024*1024,128));
    assert_eq!(full.limits.chunks,9);assert_eq!(full.limits.props,32);
    let cache_limits=Limits{chunks:NATIVE_R2_SOURCE_CHUNKS,..native};
    let mut cache_owner=Scene::new_with_memory_profile(1,source.index().clone(),assets.clone(),cache_limits,SceneMemoryProfile::NativeFullCityCache49).unwrap();
    cache_owner.configure_r2_budget().unwrap();
    assert_eq!((cache_owner.status().chunk_limit,cache_owner.status().shape_limit_bytes,cache_owner.status().static_collider_limit),(49,192*1024*1024,128));
    assert_eq!(cache_owner.status().owned_bytes-full.status().owned_bytes,Scene::source_chunk_record_capacity_bytes(49).unwrap()-Scene::source_chunk_record_capacity_bytes(9).unwrap(),"actual persistent current owner vectors match the typed prepayment delta");
    assert!(matches!(Scene::new_with_memory_profile(1,source.index().clone(),assets.clone(),Limits{chunks:50,..cache_limits},SceneMemoryProfile::NativeFullCityCache49),Err(Error::Limit)));
    assert!(matches!(Scene::new_with_memory_profile(1,source.index().clone(),assets.clone(),Limits{shape_bytes:NATIVE_R2_SHAPE_BYTES+1,..cache_limits},SceneMemoryProfile::NativeFullCityCache49),Err(Error::Limit)));
    drop(cache_owner);
    let mut bounded=Scene::new_with_memory_profile(1,source.index().clone(),assets.clone(),Limits{shape_bytes:63*1024*1024,..native},SceneMemoryProfile::NativeFullCity).unwrap();
    bounded.configure_r2_budget().unwrap();assert_eq!(bounded.status().shape_limit_bytes,63*1024*1024);
    drop(full);drop(bounded);
    let mut owner = Scene::new(1, source.index().clone(), assets, Limits::default()).unwrap();
    owner.expect(1, ticket).unwrap();
    let prepared = owner
        .prepare_install(
            1,
            ticket,
            Cooked::prepare(&source, CookLimits::default(), || false).unwrap(),
        )
        .unwrap();
    drop(prepared);
    assert_eq!(
        owner.status().chunks,
        0,
        "abandoned preflight must not install a collider"
    );
    owner
        .install(
            1,
            ticket,
            Cooked::prepare(&source, CookLimits::default(), || false).unwrap(),
        )
        .unwrap();
    assert_eq!(owner.status().chunks, 1);
}

#[test]
fn actual_police_four_tile_retained_shapes_keep_source_support_and_atomic_replacement() {
    use sop_world::{
        AssetSource, native_bins::Catalogue, physics_source::Role, tile_job::TileBytes,
        tile_sources::TileSources,
    };
    use std::{
        future::Future,
        path::PathBuf,
        task::{Context, Poll, Waker},
    };
    struct Files(PathBuf);
    impl AssetSource for Files {
        async fn read(&self, p: &str) -> anyhow::Result<Vec<u8>> {
            Ok(std::fs::read(self.0.join(p))?)
        }
    }
    fn ready<F: Future>(f: F) -> F::Output {
        let mut f = std::pin::pin!(f);
        match f.as_mut().poll(&mut Context::from_waker(Waker::noop())) {
            Poll::Ready(v) => v,
            _ => panic!("immediate actual source"),
        }
    }
    let files =
        Files(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../public/data/praha_now"));
    let index = Arc::new(MapIndex::decode(&ready(files.read("index.json")).unwrap()).unwrap());
    let sources = Arc::new(ready(TileSources::fetch(&files)).unwrap());
    let catalogue = Arc::new(
        Catalogue::decode(
            index.clone(),
            &ready(files.read("street-furniture.json")).unwrap(),
            &ready(files.read("lamps.bin.gz")).unwrap(),
        )
        .unwrap(),
    );
    let assets = Arc::new(
        bins::Assets::prepare(Arc::new(
            sop_world::models::furniture_bins::PreparedBins::prepare().unwrap(),
        ))
        .unwrap(),
    );
    let prepare = |id| {
        ready(TileBytes::fetch(&files, &index, id))
            .unwrap()
            .build_r1(
                index.clone(),
                Some(sources.clone()),
                Some(catalogue.clone()),
                || false,
            )
            .unwrap()
    };
    let mut scene = Scene::new(
        2,
        index.clone(),
        assets.clone(),
        Limits {
            shape_bytes: 94 * 1024 * 1024,
            ..Default::default()
        },
    )
    .unwrap();
    let initial_shape_reservation = scene.status().shape_reservation_bytes;
    let mut historical_getter = 0;
    let mut leaf_storage = 0;
    let mut old_north = None;
    let mut historical = 0;
    let mut fixed = [0usize; 6];
    let mut home = None;
    for id in [
        TileId(52, 61),
        TileId(52, 62),
        TileId(52, 60),
        TileId(52, 59),
    ] {
        let tile = prepare(id);
        let source = tile.physics.as_ref().unwrap().as_ref().unwrap();
        let cooked = Cooked::prepare(source, CookLimits::default(), || false).unwrap();
        let stats = cooked.stats();
        historical += stats.construction_reservation_bytes;
        assert_eq!(cooked.colliders.len(),source.layers().iter().filter(|l|l.role()==Role::Solid).count());
        let mut measured = 0;
        for (collider, layer) in cooked
            .colliders
            .iter()
            .zip(source.layers().iter().filter(|l| l.role() == Role::Solid))
        {
            let mesh = collider.shape().as_trimesh().unwrap();
            assert!(mesh.flags().is_empty());
            assert_eq!(mesh.vertices().len(), layer.positions().len());
            assert_eq!(mesh.indices(), layer.triangles());
            for (v, p) in mesh.vertices().iter().zip(layer.positions()) {
                assert_eq!(*v, rapier3d_f64::math::Vector::new(p[0], p[2], -p[1]));
            }
            let getter = mesh.total_memory_size() + 4096;
            let missing = cook::unreported_leaf_storage(layer.triangles().len()).unwrap();
            if layer.provenance() == sop_world::physics_source::Provenance::FixedFurniture {
                let v = mesh.vertices().len();
                let t = mesh.indices().len();
                for (sum,value) in fixed.iter_mut().zip([1,v,t,4096+48*v+256*t,getter,missing]) {
                    *sum += value;
                }
            }
            historical_getter += getter;
            leaf_storage += missing;
            measured += getter + missing;
        }
        assert_eq!(stats.shape_reservation_bytes, measured);
        let ticket = Ticket {
            tile: id,
            generation: 1,
        };
        scene.expect(2, ticket).unwrap();
        scene.install(2, ticket, cooked).unwrap();
        if id == TileId(52, 61) {
            let receipt = tile.bins.as_ref().unwrap().as_ref().unwrap();
            for row in receipt.instances() {
                scene
                    .add_bin(
                        2,
                        bins::Seed::from_receipt(receipt.clone(), row.row, &assets).unwrap(),
                    )
                    .unwrap();
            }
            home = Some(tile);
        } else if id == TileId(52, 62) {
            old_north = Some(tile);
        }
    }
    // Keep the original four-tile invoice exact. The additional six
    // fixed fixtures form three separately cooked, fully charged layers.
    assert_eq!(fixed, [3,48,72,33_024,25_368,576]);
    assert_eq!(
        historical, 117_982_544 + fixed[3],
        "current four production tiles, complete construction quote"
    );
    assert_eq!(leaf_storage, 3_113_328 + fixed[5]);
    let retained = scene.status().shape_reservation_bytes;
    assert_eq!(
        historical_getter, 69_967_720 + fixed[4],
        "current four production tiles, topology before leaf storage"
    );
    assert_eq!(
        retained,
        historical_getter + leaf_storage + initial_shape_reservation
    );
    eprintln!(
        "corrected immutable four-tile retained={retained}, historical_getter={historical_getter}, missing_leaf_storage={leaf_storage}, initial_primitives={initial_shape_reservation}"
    );
    assert!(historical + 320_896 + r2::SHAPE_CAPACITY_BYTES > scene.limits.shape_bytes);
    assert!(
        retained + 2 * 431_552 + r2::SHAPE_CAPACITY_BYTES < scene.limits.shape_bytes,
        "same full geometry plus both worst tree banks fits94MiB"
    );
    let home = home.unwrap();
    let home_ticket = Ticket {
        tile: TileId(52, 61),
        generation: 1,
    };
    // Explicit CPU initial sleeping state of an actual unmoved Source bin.
    let body = scene.props[0].body;
    scene.backend.detach(body);
    scene.props[0].detached = true;
    scene.backend.world.bodies[body.body].sleep();
    assert_eq!(
        scene.retire(2, home_ticket),
        Err(Error::Pinned(home_ticket.tile))
    );
    let north = TileId(52, 62);
    let old = Ticket {
        tile: north,
        generation: 1,
    };
    let next = Ticket {
        tile: north,
        generation: 2,
    };
    let replacement = prepare(north);
    let source = replacement.physics.as_ref().unwrap().as_ref().unwrap();
    let candidate = Cooked::prepare(source, CookLimits::default(), || false).unwrap();
    let candidate_bytes = candidate.stats().shape_reservation_bytes;
    let production_limit = scene.limits.shape_bytes;
    let overlap = retained + candidate_bytes;
    eprintln!(
        "actual old/new overlap={overlap}, with two worst tree banks and actor primitives={}",
        overlap + 2 * 431_552 + r2::SHAPE_CAPACITY_BYTES
    );
    // Tighten this legal test boundary so the SAME actual geometry proves
    // both strict unbacked refusal and real staged publication, without adding
    // synthetic tree banks. Restore the production limit before the R2 step.
    scene.limits.shape_bytes = production_limit.min(overlap - 1);
    assert!(retained < scene.limits.shape_bytes);
    let mut cache = sop_world::streaming::Cache::new(sop_world::streaming::Budget {
        tiles: 1,
        jobs: 1,
        cpu_bytes: 768 * 1024 * 1024,
        gpu_bytes: 64 * 1024 * 1024,
    })
    .unwrap();
    cache
        .reconcile([sop_world::streaming::Demand { cpu_required: false, gpu_requested: true,
            tile: north,
            priority: 0,
            required: true,
        }])
        .unwrap();
    assert_eq!(cache.requests()[0], old);
    let old_payload = old_north.unwrap();
    let old_cpu = old_payload.cpu_budget_bytes;
    assert!(cache.finish(old, Ok((old_payload, old_cpu))));
    assert!(cache.coarse_ready(old, 0));
    let scene_credit = cache.reserve_temporary_cpu(96 * 1024 * 1024).unwrap();
    let key = cache.begin_replacement(old, 0).unwrap();
    assert_eq!(key.next(), next);
    let mut worker = cache.reserve_temporary_cpu(368 * 1024 * 1024).unwrap();
    let original_handles = scene
        .chunks
        .iter()
        .find(|c| c.ticket == old)
        .unwrap()
        .colliders
        .clone();
    scene.expect(2, next).unwrap();
    assert!(matches!(
        scene.prepare_install(2, next, candidate),
        Err(Error::Limit)
    ));
    let candidate = Cooked::prepare(source, CookLimits::default(), || false).unwrap();
    {
        let need = 64 * 1024 * 1024 + candidate.stats().converted_input_bytes;
        let mut insufficient = cache
            .reserve_temporary_cpu(old_cpu + replacement.cpu_budget_bytes + need - 1)
            .unwrap();
        let mut transaction = cache
            .prepare_reserved_replacement(&key, replacement.cpu_budget_bytes, 0, &mut insufficient)
            .unwrap();
        let (_, backing) = transaction.staging();
        assert_eq!(backing.remaining_bytes(), need - 1);
        assert_eq!(
            scene.can_install_staged(2, next, &candidate, &backing),
            Err(Error::Limit)
        );
    }
    {
        let mut transaction = cache
            .prepare_reserved_replacement(&key, replacement.cpu_budget_bytes, 0, &mut worker)
            .unwrap();
        let (_, backing) = transaction.staging();
        assert!(backing.same_cache_as(&scene_credit));
        assert!(
            backing.remaining_bytes() >= 64 * 1024 * 1024 + candidate.stats().converted_input_bytes
        );
        drop(
            scene
                .prepare_install_staged(2, next, candidate, backing)
                .unwrap(),
        );
    }
    assert!(scene.tickets().any(|t| t == old));
    assert!(!scene.tickets().any(|t| t == next));
    assert_eq!(scene.status().shape_reservation_bytes, retained);
    assert!(
        original_handles
            .iter()
            .all(|h| scene.backend.world.colliders.contains(*h))
    );
    assert!(scene.backend.world.bodies[body.body].is_sleeping());
    let candidate = Cooked::prepare(source, CookLimits::default(), || false).unwrap();
    let mut transaction = cache
        .prepare_reserved_replacement(&key, replacement.cpu_budget_bytes, 0, &mut worker)
        .unwrap();
    let (_, backing) = transaction.staging();
    scene
        .prepare_install_staged(2, next, candidate, backing)
        .unwrap()
        .publish();
    // Scene publish has consumed/dropped backing before cache transfers credit.
    transaction.publish(replacement);
    scene.limits.shape_bytes = production_limit;
    let source = cache
        .resident(north)
        .unwrap()
        .payload
        .as_ref()
        .unwrap()
        .physics
        .as_ref()
        .unwrap()
        .as_ref()
        .unwrap();
    assert!(scene.matches_source(next, source));
    assert!(
        original_handles
            .iter()
            .all(|h| !scene.backend.world.colliders.contains(*h))
    );
    assert!(scene.backend.world.bodies[body.body].is_sleeping());
    assert_eq!(scene.status().chunks, 4);
    let mut car = sop_core::driving::Car::new(-4191.708683119387, 2248.0276864637276, 0.);
    let matrix = sop_core::presentation::car_transform(
        &car,
        &sop_core::support::Support::default(),
        home.world.as_ref(),
    )
    .unwrap()
    .render_matrix_f64()
    .to_cols_array_2d();
    let input = actors::Inputs::default();
    scene.prepare_r2(2, &car, matrix, &input).unwrap();
    let handle = scene.r2_status()["body_handle"].clone();
    scene
        .run_r2(2, &mut car, None, &input, Default::default())
        .unwrap();
    let _ = scene.take_r2_prop_impacts(2).unwrap();
    let _ = scene.take_r2_npc_prop_impacts(2).unwrap();
    scene.acknowledge_r2(2).unwrap();
    assert_eq!(scene.steps(), 1);
    assert_eq!(scene.r2_status()["body_handle"], handle);
    assert!(!scene.status().fault);
    assert!(scene.status().owned_bytes <= R2_OWNER_RECORD_BYTES);
    assert!(scene.tickets().all(|t| {
        [
            TileId(52, 61),
            TileId(52, 62),
            TileId(52, 60),
            TileId(52, 59),
        ]
        .contains(&t.tile)
    }));
    eprintln!(
        "R18 immutable Source geometry: construction={historical}, retained={retained}, north overlap={candidate_bytes}, worst two tree banks=863104, primitive={}, cap={}; all4 source owners/real sleeping support retained, prepared-token cancellation + replacement + first fixed tick PASS",
        r2::SHAPE_CAPACITY_BYTES,
        scene.limits.shape_bytes
    );
}

#[cfg(not(target_arch="wasm32"))]
#[test]
fn actual_praha_47_60_native_capture_cooks_inside_charged_worker() {
    check_native_dense_tile(TileId(47,60));
}

#[cfg(not(target_arch="wasm32"))]
#[test]
fn actual_praha_49_58_native_capture_cooks_inside_charged_worker() {
    check_native_dense_tile(TileId(49,58));
}

#[cfg(not(target_arch="wasm32"))]
#[test]
fn actual_praha_50_68_stacked_tunnel_cooks_inside_charged_worker() {
    check_native_dense_tile(TileId(50,68));
}

#[cfg(not(target_arch="wasm32"))]
#[test]
fn actual_praha_horejsi_road_contact() {
    check_native_tile(TileId(53,58), false);
}

#[cfg(not(target_arch="wasm32"))]
#[test]
fn actual_wilsonova_road_supports_both_lanes_above_the_underpass() {
    check_native_tile(TileId(61,67), false);
}

#[cfg(not(target_arch="wasm32"))]
#[test]
fn actual_nusle_deck_keeps_the_shore_drivable_and_ground_below_the_span() {
    check_native_tile(TileId(59,53), false);
}

#[cfg(not(target_arch="wasm32"))]
#[test]
fn actual_wilsonova_glazing_cooks_and_retires() {
    check_native_tile(TileId(60,62), false);
}

#[cfg(not(target_arch="wasm32"))]
fn check_native_dense_tile(tile_id: TileId) {
    check_native_tile(tile_id, true);
}

#[cfg(not(target_arch="wasm32"))]
fn check_native_tile(tile_id: TileId, dense: bool) {
    use sop_world::{AssetSource,tile_job::TileBytes,ground_work::Profile,streaming::{Budget,Cache}};
    use std::{future::Future,path::PathBuf,task::{Context,Poll,Waker}};
    struct Files(PathBuf);
    impl AssetSource for Files {
        async fn read(&self,p:&str)->anyhow::Result<Vec<u8>>{Ok(std::fs::read(self.0.join(p))?)}
        async fn read_optional(&self,p:&str)->anyhow::Result<Option<Vec<u8>>>{match std::fs::read(self.0.join(p)){Ok(v)=>Ok(Some(v)),Err(e) if e.kind()==std::io::ErrorKind::NotFound=>Ok(None),Err(e)=>Err(e.into())}}
    }
    fn ready<F:Future>(f:F)->F::Output{let mut f=std::pin::pin!(f);match f.as_mut().poll(&mut Context::from_waker(Waker::noop())){Poll::Ready(v)=>v,_=>panic!("immediate actual Source")}}
    let public=std::env::var_os("SOP_NATIVE_PUBLIC_ROOT").map(PathBuf::from).unwrap_or_else(||PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../public"));
    let files=Files(public.join("data/praha_now"));
    let index=Arc::new(MapIndex::decode(&ready(files.read("index.json")).unwrap()).unwrap());
    let context=Arc::new(ready(sop_world::tile_sources::TileSources::fetch(&files)).unwrap());
    let mut cache=Cache::<sop_world::tile_job::PreparedTile>::new(Budget{tiles:49,jobs:1,cpu_bytes:2*1024*1024*1024,gpu_bytes:1024*1024*1024}).unwrap();
    let baseline=cache.cpu_headroom();
    cache.reconcile([sop_world::streaming::Demand{tile:tile_id,required:true,cpu_required:true,gpu_requested:false,priority:100}]).unwrap();
    let ticket=cache.requests()[0];
    let scene_credit=cache.reserve_temporary_cpu(NATIVE_R2_SHAPE_BYTES+R2_OWNER_RECORD_BYTES).unwrap();
    let worker=cache.reserve_temporary_cpu(sop_world::tile_job::physics_budget::WORKER_BYTES).unwrap();
    let mut bytes=ready(TileBytes::fetch(&files,&index,tile_id)).unwrap().with_ground_work(Profile::NativeFullCityCache49);
    ready(bytes.fetch_shell(&files,&index,sop_world::building_shell::Request::Requested));
    if matches!(tile_id, TileId(60,62) | TileId(61,67)) {
        bytes=bytes.with_ground_spacing(sop_world::ground_quality::Spacing{fine:2.,flat:8.}).unwrap();
    }
    let tile=bytes.build_r1(index.clone(),Some(context),None,||false).unwrap();
    let source=Arc::clone(tile.physics.as_ref().unwrap().as_ref().unwrap());
    if tile_id==TileId(60,62) {
        assert_eq!(source.layers().iter().filter(|l|l.provenance()==sop_world::physics_source::Provenance::StationGlass).map(|l|l.triangles().len()).sum::<usize>(),1632);
    }
    let stats=source.stats();eprintln!("{tile_id:?} capture {stats:?}; tile_cpu={}",tile.cpu_budget_bytes);
    assert_eq!(source.capture_profile(),Profile::NativeFullCityCache49);
    if dense { assert!(stats.triangles>262_144); }
    assert!(stats.triangles<=1_000_000);
    assert!(stats.vertices<=262_144 && stats.peak_bytes<=32*1024*1024 && stats.work<=32_000_000);
    for layer in source.layers(){eprintln!("{tile_id:?} layer {:?}/{:?} {:?}: vertices={} triangles={} construction={}",layer.kind(),layer.provenance(),layer.role(),layer.positions().len(),layer.triangles().len(),cook::layer_construction_bytes(layer.positions().len(),layer.triangles().len()).unwrap());}
    let limits=CookLimits::for_source(&source);
    let road_bytes:usize=source.layers().iter()
        .filter(|l| l.kind()==sop_world::physics_source::Kind::Road && l.role()==sop_world::physics_source::Role::Solid)
        .map(|l| 24*l.positions().len()+72*l.triangles().len()).sum();
    let ordinary=CookLimits::default().reservation_bytes;
    assert_eq!((limits.vertices,limits.layers,limits.source_bytes,ordinary),(262_144,64,32*1024*1024,64*1024*1024));
    assert!(limits.reservation_bytes >= ordinary);
    if tile_id == TileId(50,68) {
        assert_eq!(stats.triangles, 403_325);
        assert!(limits.reservation_bytes > ordinary + road_bytes);
    }
    let conversion=Cooked::conversion_bytes(&source).unwrap();
    assert!(tile.cpu_budget_bytes+conversion+limits.reservation_bytes<=worker.bytes());
    assert!(matches!(Cooked::prepare_with_conversion(&source,limits,conversion,||true),Err(CookError::Cancelled)));
    assert_eq!(CookLimits::default().triangles,262_144);
    if stats.triangles-stats.overlap_triangles>262_144 {assert!(matches!(Cooked::prepare_with_conversion(&source,CookLimits::default(),conversion,||false),Err(CookError::Limit)),"historical solid count limit must still refuse");}
    let cooked=Cooked::prepare_with_conversion(&source,limits,conversion,||false).unwrap();
    eprintln!("{tile_id:?} cooked {:?}; conversion={conversion}",cooked.stats());
    assert_exact_source_groups(&source,&cooked);
    if tile_id == TileId(59,53) {
        use rapier3d_f64::prelude::{Ray, Vector};
        // Actual southern joint on the exit to 5. kvetna. A 36 cm ridge
        // above the deck stopped the bonnet before the wheels reached it.
        for offset in [-2.15, -0.88, 0., 0.88] {
            let mut last: Option<f64> = None;
            for step in -12..=12 {
                let d = step as f64 * 0.125;
                let x = -2516.4 + offset - 0.030 * d;
                let y = 371.38 + d;
                let deck = tile.world.raw_level_height(x, y, 2);
                let ground = tile.world.ground(x, y);
                let ray = Ray::new(Vector::new(x, 61., -y), Vector::NEG_Y);
                let hit = cooked.colliders.iter()
                    .filter_map(|c| c.shape().cast_ray_and_get_normal(c.position(), &ray, 5., true))
                    .min_by(|a, b| a.time_of_impact.total_cmp(&b.time_of_impact))
                    .expect("missing bridge or approach");
                let z = 61. - hit.time_of_impact;
                assert!((z - deck.max(ground)).abs() < 0.05 && hit.normal.y > 0.95);
                assert!(last.is_none_or(|h| (z-h).abs() < 0.05));
                if step >= 1 { assert!((z-deck).abs() < 0.08 && deck > 59.); }
                if step == 12 { assert!(ground < deck - 0.4); }
                last = Some(z);
            }
        }
    }
    if tile_id == TileId(61,67) {
        use rapier3d_f64::prelude::{Ray, Vector};
        // Southbound Wilsonova. A long raw triangle extends past the
        // surveyed strip here. Test the actual wheel paths after clipping
        // and cooking, including the two previously impassable locations.
        let points: [[f64; 2]; 4] = [
            [-2038.87, 3756.89], [-2033.93, 3718.10],
            [-2032.07, 3703.68], [-2029.75, 3688.26],
        ];
        for segment in points.windows(2) {
            let [x, y] = segment[0];
            let (dx, dy) = (segment[1][0] - x, segment[1][1] - y);
            let d = dx.hypot(dy);
            for i in 0..=d.ceil() as usize {
                let t = (i as f64 / d).min(1.);
                for offset in [-3., -1.5, 0., 1.5, 3.] {
                    let x = x + dx * t + dy * offset / d;
                    let y = y + dy * t - dx * offset / d;
                    let h = tile.world.ground(x, y);
                    let ray = Ray::new(Vector::new(x, h + 1., -y), Vector::NEG_Y);
                    let hit = cooked.colliders.iter()
                        .filter_map(|c| c.shape().cast_ray_and_get_normal(c.position(), &ray, 6., true))
                        .min_by(|a, b| a.time_of_impact.total_cmp(&b.time_of_impact))
                        .expect("missing carriageway");
                    assert!((hit.time_of_impact - 1.).abs() < 0.15 && hit.normal.y > 0.95,
                            "carriageway discontinuity at {x},{y} height {h}, hit {hit:?}");
                }
            }
        }
    }
    let peak = cooked.stats().construction_live_peak_bytes;
    assert!(peak <= limits.reservation_bytes);
    // The station and the Nusle bridge joint also need the full native
    // worker. Both fit the triangle cap but exceed the old byte quota.
    if matches!(tile_id, TileId(50,68) | TileId(61,67) | TileId(59,53)) {
        assert!(peak > ordinary + road_bytes);
        assert!(matches!(Cooked::prepare_with_conversion(&source,
            CookLimits { reservation_bytes: ordinary + road_bytes, ..limits },
            conversion, ||false), Err(CookError::Limit)));
    } else {
        assert!(peak.saturating_sub(road_bytes) <= ordinary);
    }
    assert!(cooked.staging_floor().unwrap() >= peak + conversion);
    if dense {
        assert!(matches!(Cooked::prepare_with_conversion(&source,
            CookLimits {reservation_bytes:peak-1,..limits},conversion,||false),Err(CookError::Limit)));
    }
    assert!(Arc::ptr_eq(&cooked.world,&tile.world));
    let assets=Arc::new(bins::Assets::prepare(Arc::new(sop_world::models::furniture_bins::PreparedBins::prepare().unwrap())).unwrap());
    let mut scene=Scene::new_with_memory_profile(1,index,assets,Limits{chunks:49,shape_bytes:NATIVE_R2_SHAPE_BYTES,..Default::default()},SceneMemoryProfile::NativeFullCityCache49).unwrap();
    scene.expect(1,ticket).unwrap();
    let copy_credit=cache.reserve_temporary_cpu(cooked.owned_bytes_without_world().unwrap()).unwrap();
    let recipe=cooked.copy_prepared().unwrap();
    assert_exact_source_groups(&source,&recipe);
    assert_eq!(recipe.colliders.len(), cooked.colliders.len());
    assert!(recipe.colliders.iter().zip(&cooked.colliders).all(|(a,b)| std::ptr::eq(a.shape(),b.shape())));
    let token=scene.prepare_install(1,ticket,cooked).unwrap();drop(token);
    assert_eq!(scene.status().chunks,0,"cancelled candidate never publishes");
    let cooked=recipe;
    drop(copy_credit);
    let tile_bytes=tile.cpu_budget_bytes;assert!(cache.finish(ticket,Ok((tile,tile_bytes))));
    scene.prepare_install(1,ticket,cooked).unwrap().publish();
    assert!(scene.matches_source(ticket,&source));assert_eq!(scene.status().chunks,1);
    assert!(scene.status().shape_reservation_bytes<=NATIVE_R2_SHAPE_BYTES);
    scene.retire(1,ticket).unwrap();drop(scene);drop(source);
    cache.reconcile([]).unwrap();if cache.resident(ticket.tile).is_some(){assert!(cache.retire_optional_for_replacement(ticket));}
    drop(worker);drop(scene_credit);assert_eq!(cache.cpu_headroom(),baseline);
}


#[cfg(not(target_arch="wasm32"))]
fn assert_horejsi_road(mesh: &rapier3d_f64::parry::shape::TriMesh, origin: [f64; 3]) {
    use rapier3d_f64::{math::{Pose, Rotation, Vector}, parry::{
        query::{ContactManifold, DefaultQueryDispatcher, PersistentQueryDispatcher},
        shape::{Cuboid, TriMesh},
    }};
    // Narrow contact query across the surveyed dip on the Zipp approach.
    // These are chassis extents and a test volume, never a Scene transform.
    let yaw = Rotation::from_rotation_y(1.885189857422555);
    let forward = yaw * Vector::X;
    let rot = yaw * Rotation::from_rotation_x(-0.16);
    let point = Vector::new(-3997.88, 12.29, -1581.) - forward * 0.3;
    let pose = Pose::from_parts(point - Vector::from_array(origin) + rot * Vector::Y * 0.84, rot);
    let body = Cuboid::new(Vector::new(2.32, 0.66, 0.91));
    let opposing = |surface: &TriMesh| {
        let mut contacts: Vec<ContactManifold<(), ()>> = Vec::new();
        DefaultQueryDispatcher.contact_manifolds(&pose, surface, &body, 0.046, &mut contacts, &mut None).unwrap();
        contacts.iter().filter(|c| !c.points.is_empty())
            .map(|c| -forward.dot(c.local_n1)).reduce(f64::max).expect("road support retained")
    };
    let raw = TriMesh::new(mesh.vertices().to_vec(), mesh.indices().to_vec()).unwrap();
    assert!(opposing(&raw) > 0.99999);
    assert!(opposing(mesh) < 0.5);
}

#[cfg(not(target_arch="wasm32"))]
fn assert_lidicka_kerb(mesh: &rapier3d_f64::parry::shape::TriMesh, origin: [f64; 3]) {
    use rapier3d_f64::{math::{Pose, Rotation, Vector}, parry::{
        query::{ContactManifold, DefaultQueryDispatcher, PersistentQueryDispatcher},
        shape::{Cuboid, TriMesh},
    }};
    // Real R414 bicycle transform at tick 293, before the false sideways
    // impulse. Query the actual cooked mesh, without moving any Scene body.
    let model = glam::DMat4::from_cols_array_2d(&[
        [-0.8543967494873799, -0.03077209944847548, 0.5187092368185982, 0.],
        [0.07950440985208752, 0.9787494274240367, 0.1890201236143699, 0.],
        [-0.5135029145773864, 0.20273785096190974, -0.8337938117471704, 0.],
        [-4081.8796516555562, 15.088742265113286, -1437.9622352977271, 1.],
    ]);
    let (_, rot, trans) = model.to_scale_rotation_translation();
    let spec = sop_core::two_wheel::profile(sop_core::two_wheel::Kind::Bike).spec();
    let centre = trans + rot * glam::DVec3::Y * ((spec.height + 0.08) / 2.);
    let pose = Pose::from_parts(Vector::from_array((centre - glam::DVec3::from_array(origin)).to_array()),
                                Rotation::from_array(rot.to_array()));
    let bike = Cuboid::new(Vector::new(spec.length, spec.height - 0.08, spec.width) / 2.);
    let normals = |shape: &TriMesh| {
        let mut contacts: Vec<ContactManifold<(), ()>> = Vec::new();
        DefaultQueryDispatcher.contact_manifolds(&pose, shape, &bike, 0.046, &mut contacts, &mut None).unwrap();
        contacts.into_iter().filter(|c| !c.points.is_empty()).map(|c| c.local_n1).collect::<Vec<_>>()
    };
    let raw = TriMesh::new(mesh.vertices().to_vec(), mesh.indices().to_vec()).unwrap();
    let seam = Vector::new(-0.16261472834278728, 0.19981462653748164, -0.966245602912473);
    assert!(normals(&raw).iter().any(|n| n.dot(seam) > 0.999999));
    let fixed = normals(mesh);
    assert!(!fixed.is_empty() && fixed.iter().all(|n| n.y > 0.99));
}

#[cfg(not(target_arch="wasm32"))]
// Verify the escaping collider recipe independently of its grouping planner.
// Walk every Source layer in original order, checking complete local f64 words,
// index offsets/winding, exact origin and the separate parapet hook boundary.
fn assert_exact_source_groups(source:&sop_world::physics_source::Prepared,cooked:&Cooked){
    use sop_world::physics_source::{Role,Provenance};
    let mut layers=source.layers().iter().filter(|l|l.role()==Role::Solid).peekable();
    let mut groups=0;
    for collider in &cooked.colliders {
        if layers.peek().is_none(){break;}
        let mesh=collider.shape().as_trimesh().unwrap();
        let kind=layers.peek().unwrap().kind();
        let smooth=matches!(kind,sop_world::physics_source::Kind::Kerb|sop_world::physics_source::Kind::Road);
        use rapier3d_f64::parry::shape::TriMeshFlags;
        assert_eq!(mesh.flags(),if smooth{TriMeshFlags::FIX_INTERNAL_EDGES_TWO_SIDED}else{TriMeshFlags::empty()});
        let mut v=0;let mut t=0;let mut count=0;let mut parapet=false;let mut fence=false;
        while v<mesh.vertices().len(){
            let layer=layers.next().expect("group must not add geometry");count+=1;
            let [e,n,h]=layer.origin();assert_eq!(collider.translation().to_array().map(f64::to_bits),[e,h,-n].map(f64::to_bits));
            for (actual,p) in mesh.vertices()[v..v+layer.positions().len()].iter().zip(layer.positions()){
                assert_eq!(actual.to_array().map(f64::to_bits),[p[0],p[2],-p[1]].map(f64::to_bits));
            }
            for (actual,triangle) in mesh.indices()[t..t+layer.triangles().len()].iter().zip(layer.triangles()){
                assert_eq!(*actual,triangle.map(|i|i+v as u32));
            }
            fence|=layer.provenance()==Provenance::MappedFence;
            if layer.provenance()==Provenance::StationGlass {
                use rapier3d_f64::parry::query::{Ray,RayCast};
                // Query the actual cooked shape from just outside a first wall
                // panel and a crown triangle for each of the four drums.
                for drum in mesh.indices()[t..t+layer.triangles().len()].chunks_exact(408) {
                    for tri in [drum[0],drum[48]] {
                        let [a,b,c]=tri.map(|i|mesh.vertices()[i as usize]);
                        let n=(b-a).cross(c-a).normalize();
                        let ray=Ray::new((a+b+c)/3.+n*0.02,-n);
                        let distance=mesh.cast_local_ray(&ray,0.03,false).expect("Rapier station contact");
                        assert!((distance-0.02).abs()<1e-7);
                    }
                }
            }
            parapet|=layer.provenance()==Provenance::BridgeGroundParapet;
            v+=layer.positions().len();t+=layer.triangles().len();
        }
        assert_eq!(v,mesh.vertices().len());assert_eq!(t,mesh.indices().len());if smooth{
            assert_eq!(count,1);
            if kind==sop_world::physics_source::Kind::Road && source.tile()==TileId(53,58){
                assert_horejsi_road(mesh,collider.translation().to_array());
            }
            if kind==sop_world::physics_source::Kind::Kerb && source.tile()==TileId(52,58){assert_lidicka_kerb(mesh,collider.translation().to_array());}
        }
        if parapet{assert_eq!(count,1);assert_eq!(collider.user_data,super::bridge_opening::parapet_tag(source.tile()));assert_eq!(collider.active_hooks(),rapier3d_f64::prelude::ActiveHooks::MODIFY_SOLVER_CONTACTS);}
        else if fence{
            assert_eq!(count,1);
            assert_eq!(collider.user_data,super::fences::TAG);
            assert!(collider.active_hooks().is_empty());
            let sections=source.world().fence_sections.get().unwrap().sections();
            let hedges=sections.iter().filter(|s|s.kind==sop_world::mapped_fences::Kind::Hedge as u32).count();
            assert_eq!(t,4*(sections.len()-hedges)+36*hedges);
        }
        else{assert_eq!(collider.user_data,0);assert!(collider.active_hooks().is_empty());}
        groups+=1;
    }
    assert!(layers.next().is_none(),"group must not omit a Source layer");
    for pane in &cooked.panes{if let Some(index)=pane.collider_index{assert!(index>=groups,"mutable glass must stay outside immutable Source groups");}}
}

#[cfg(not(target_arch="wasm32"))]
#[test]
fn actual_native_district_shape_credit_follows_candidate_scene_and_retirement(){
    use sop_world::{AssetSource,tile_job::TileBytes,ground_work::Profile,streaming::{Budget,Cache,Demand}};
    use std::{future::Future,path::PathBuf,task::{Context,Poll,Waker}};
    struct Files(PathBuf);
    impl AssetSource for Files{
        async fn read(&self,p:&str)->anyhow::Result<Vec<u8>>{Ok(std::fs::read(self.0.join(p))?)}
        async fn read_optional(&self,p:&str)->anyhow::Result<Option<Vec<u8>>>{match std::fs::read(self.0.join(p)){Ok(v)=>Ok(Some(v)),Err(e)if e.kind()==std::io::ErrorKind::NotFound=>Ok(None),Err(e)=>Err(e.into())}}
    }
    fn ready<F:Future>(f:F)->F::Output{let mut f=std::pin::pin!(f);match f.as_mut().poll(&mut Context::from_waker(Waker::noop())){Poll::Ready(v)=>v,_=>panic!("immediate actual Source")}}
    let public=std::env::var_os("SOP_NATIVE_PUBLIC_ROOT").map(PathBuf::from).unwrap_or_else(||PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../public"));
    let files=Files(public.join("data/praha_now"));
    let index=Arc::new(MapIndex::decode(&ready(files.read("index.json")).unwrap()).unwrap());
    let context=Arc::new(ready(sop_world::tile_sources::TileSources::fetch(&files)).unwrap());
    let catalogue=Arc::new(sop_world::native_bins::Catalogue::decode(index.clone(),&ready(files.read("street-furniture.json")).unwrap(),&ready(files.read("lamps.bin.gz")).unwrap()).unwrap());
    let build=|id|{
        let mut bytes=ready(TileBytes::fetch(&files,&index,id)).unwrap().with_source_ground().with_ground_work(Profile::NativeFullCityCache49)
            .with_static_tram_request(sop_world::static_tram::Request::Requested).with_roof_clutter(false)
            .with_standing_request(sop_world::standing_trees::Request::Requested).with_land_use_request(sop_world::land_use::Request::Requested)
            .with_mapped_fences_request(sop_world::mapped_fences::Request::Requested).with_ground_relief_request(sop_world::ground_relief::Request::Requested)
            .with_ground_spacing(sop_world::ground_quality::Spacing{fine:4.,flat:8.}).unwrap();
        ready(bytes.fetch_shell(&files,&index,sop_world::building_shell::Request::Requested));ready(bytes.fetch_ground_relief(&files,&index));
        ready(bytes.fetch_traffic_signs(&files,&index,&context,Default::default(),&||false)).unwrap();
        bytes.build_r1(index.clone(),Some(context.clone()),Some(catalogue.clone()),||false).unwrap()
    };
    let ids=[TileId(52,61),TileId(52,60),TileId(51,61),TileId(51,58),TileId(51,60),TileId(51,59),TileId(52,59),TileId(52,58),TileId(53,59),TileId(53,58),TileId(54,59),TileId(52,57),TileId(53,57)];
    let mut cache=Cache::new(Budget{tiles:49,jobs:1,cpu_bytes:2*1024*1024*1024,gpu_bytes:1024*1024*1024}).unwrap();let baseline=cache.cpu_headroom();
    cache.reconcile(ids.into_iter().enumerate().map(|(i,tile)|Demand{tile,required:false,cpu_required:true,gpu_requested:false,priority:i as u64})).unwrap();
    let assets=Arc::new(bins::Assets::prepare(Arc::new(sop_world::models::furniture_bins::PreparedBins::prepare().unwrap())).unwrap());
    let mut scene=Scene::new_with_memory_profile(2,index.clone(),assets,Limits{chunks:49,props:NATIVE_R2_PROP_CAPACITY,shape_bytes:NATIVE_R2_SHAPE_BYTES,..Default::default()},SceneMemoryProfile::NativeFullCityCache49).unwrap();
    let scene_credit=cache.reserve_temporary_cpu(NATIVE_R2_SHAPE_BYTES+R2_OWNER_RECORD_BYTES).unwrap();
    scene.configure_r2_budget().unwrap();
    let mut worker=cache.reserve_temporary_cpu(sop_world::tile_job::physics_budget::WorkerBudget::Generated.bytes()).unwrap();let mut published=Vec::new();let mut sum=0;let mut funded=0;let mut original_layers=0;let mut installed_colliders=0;
    for id in ids{
        let old=cache.requests().into_iter().find(|t|t.tile==id).unwrap();
        let prior=build(id);let prior_bytes=prior.cpu_budget_bytes;assert!(cache.finish(old,Ok((prior,prior_bytes))));
        drop(worker);worker=cache.reserve_temporary_cpu(sop_world::tile_job::physics_budget::WorkerBudget::Generated.bytes()).unwrap();
        let tile=build(id);let source=tile.physics.as_ref().unwrap().as_ref().unwrap().clone();let limits=CookLimits::for_source(&source);
        assert!(matches!(Cooked::prepare(&source,limits,||true),Err(CookError::Cancelled)));
        let mut cooked=Cooked::prepare(&source,limits,||false).unwrap();assert_exact_source_groups(&source,&cooked);if published.is_empty(){
            let owners=Arc::strong_count(&tile.world);let checks=std::cell::Cell::new(0);
            assert!(matches!(Cooked::prepare(&source,limits,||{let n=checks.get()+1;checks.set(n);n==5}),Err(CookError::Cancelled)));
            assert_eq!(Arc::strong_count(&tile.world),owners,"cancelled private groups cannot retain World");
            let mut short=limits;short.reservation_bytes=cooked.stats().construction_live_peak_bytes-1;
            assert!(matches!(Cooked::prepare(&source,short,||false),Err(CookError::Limit)),"actual cold peak minus one must still refuse");
        }
        original_layers+=cooked.stats().layers;installed_colliders+=cooked.colliders.len();sum+=cooked.shape_bytes;eprintln!("district real {id:?}: {:?}; accumulated shapes={sum}",cooked.stats());
        let key=cache.begin_replacement(old,0).unwrap();let next=key.next();scene.expect(2,next).unwrap();
        let mut token=cache.prepare_reserved_replacement(&key,tile.cpu_budget_bytes,0,&mut worker).unwrap();let (view,backing)=token.staging();
        let need=scene.staged_shape_supplement(2,next,&cooked,&backing).unwrap();
        if need>0{
            funded+=1;assert!(matches!(scene.can_install_staged(2,next,&cooked,&backing),Err(Error::Limit)));
            let short=view.reserve_temporary_cpu(need-1).unwrap();assert!(matches!(scene.can_install_staged_funded(2,next,&cooked,&backing,Some(&short)),Err(Error::Limit)));drop(short);
            let foreign=Cache::<()>::new(Budget{tiles:1,jobs:1,cpu_bytes:need,gpu_bytes:1}).unwrap();let wrong=foreign.reserve_temporary_cpu(need).unwrap();assert!(matches!(scene.can_install_staged_funded(2,next,&cooked,&backing,Some(&wrong)),Err(Error::ForeignSource)));drop(wrong);
            let too_much=view.reserve_temporary_cpu(need+1).unwrap();assert!(matches!(scene.can_install_staged_funded(2,next,&cooked,&backing,Some(&too_much)),Err(Error::Limit)));drop(too_much);
        }
        let credit=if need==0{None}else{Some(view.reserve_temporary_cpu(need).unwrap())};
        assert!(matches!(scene.can_install_staged_funded(3,next,&cooked,&backing,credit.as_ref()),Err(Error::Epoch)));
        let credit=if need>0{
            let before=view.cpu_headroom()+need;let old_limit=scene.status().shape_limit_bytes;
            drop(scene.prepare_install_staged_funded(2,next,cooked,backing,credit).unwrap());
            assert_eq!(scene.status().shape_limit_bytes,old_limit,"cancelled publication cannot change current limit");
            cooked=Cooked::prepare(&source,limits,||false).unwrap();
            let (view,_)=token.staging();assert_eq!(view.cpu_headroom(),before,"cancelled candidate refunds only its own supplement");
            Some(view.reserve_temporary_cpu(need).unwrap())
        }else{credit};
        let (_,backing)=token.staging();
        scene.prepare_install_staged_funded(2,next,cooked,backing,credit).unwrap().publish();token.publish(tile);published.push(next);
        assert_eq!(scene.status().shape_limit_bytes,NATIVE_R2_SHAPE_BYTES+scene.supplementary_shape_bytes());assert!(scene.status().shape_reservation_bytes<=scene.status().shape_limit_bytes);
    }
    assert!(funded>0,"actual13-page Source union must exercise supplementary ownership");assert_eq!(scene.status().chunks,13);assert!(scene.supplementary_shape_bytes()>0);eprintln!("district complete real13 shape={} supplementary={} retainedcpu={}",scene.status().shape_reservation_bytes,scene.supplementary_shape_bytes(),baseline-cache.cpu_headroom());
    assert!(original_layers+17>128,"actual Source layers plus observed8trees/9benches must reproduce the old collider pressure");
    assert!(installed_colliders+17<=128,"complete district and observed dynamic banks must fit original collider ceiling");
    assert!(installed_colliders<original_layers);
    eprintln!("ACTUAL_DISTRICT_COLLIDERS original={original_layers} grouped={installed_colliders} observed_tree_bench=17 limit=128");
    // R227 ordinary resident recook completion is a DIFFERENT publication
    // path from a staged World replacement. Keep its full old+candidate peak.
    {
        let owner=cache.reserve_temporary_cpu(NATIVE_R2_SHAPE_BYTES+R2_OWNER_RECORD_BYTES).unwrap();
        let mut resident=Scene::new_with_memory_profile(2,index.clone(),scene.assets.clone(),Limits{chunks:49,props:NATIVE_R2_PROP_CAPACITY,shape_bytes:NATIVE_R2_SHAPE_BYTES,..Default::default()},SceneMemoryProfile::NativeFullCityCache49).unwrap();
        resident.configure_r2_budget().unwrap();let mut reached=0;
        for &ticket in &published{
            let source=cache.resident(ticket.tile).unwrap().payload.as_ref().unwrap().physics.as_ref().unwrap().as_ref().unwrap();
            resident.expect(2,ticket).unwrap();let cooked=Cooked::prepare(source,CookLimits::for_source(source),||false).unwrap();
            let need=resident.resident_shape_supplement(2,ticket,&cooked,&cache,&owner).unwrap();
            let before=cache.cpu_headroom();let old=resident.status().shape_reservation_bytes;
            if need>0{
                reached+=1;assert!(matches!(resident.can_install(2,ticket,&cooked),Err(Error::Limit)));
                assert!(matches!(resident.resident_shape_supplement(3,ticket,&cooked,&cache,&owner),Err(Error::Epoch)));
                let other=Cache::<sop_world::tile_job::PreparedTile>::new(Budget{cpu_bytes:owner.bytes()+need,..Default::default()}).unwrap();let foreign=other.reserve_temporary_cpu(owner.bytes()).unwrap();
                assert!(matches!(resident.resident_shape_supplement(2,ticket,&cooked,&cache,&foreign),Err(Error::ForeignSource)));
                let pressure=cache.reserve_temporary_cpu(before).unwrap();assert!(cache.reserve_temporary_cpu(need).is_none());drop(pressure);
                let unbacked=Cooked::prepare(source,CookLimits::for_source(source),||false).unwrap();
                assert!(matches!(resident.prepare_install_resident_funded(2,ticket,unbacked,&cache,&owner,None),Err(Error::Funding)));
                let wrong=other.reserve_temporary_cpu(need).unwrap();let foreign_cook=Cooked::prepare(source,CookLimits::for_source(source),||false).unwrap();
                assert!(matches!(resident.prepare_install_resident_funded(2,ticket,foreign_cook,&cache,&owner,Some(wrong)),Err(Error::ForeignSource)));
                let credit=cache.reserve_temporary_cpu(need).unwrap();
                drop(resident.prepare_install_resident_funded(2,ticket,cooked,&cache,&owner,Some(credit)).unwrap());
                assert_eq!(resident.status().shape_reservation_bytes,old);assert_eq!(cache.cpu_headroom(),before,"private cancelled cook cannot fund current Scene");
            }
            let cooked=Cooked::prepare(source,CookLimits::for_source(source),||false).unwrap();let credit=if need>0{Some(cache.reserve_temporary_cpu(need).unwrap())}else{None};
            resident.prepare_install_resident_funded(2,ticket,cooked,&cache,&owner,credit).unwrap().publish();
            assert!(resident.matches_source(ticket,source));assert!(resident.status().shape_reservation_bytes<=resident.status().shape_limit_bytes);
        }
        assert!(reached>0);assert_eq!(resident.status().chunks,13);
        let ticket=*published.last().unwrap();let source=cache.resident(ticket.tile).unwrap().payload.as_ref().unwrap().physics.as_ref().unwrap().as_ref().unwrap();
        resident.expect(2,ticket).unwrap();let cooked=Cooked::prepare(source,CookLimits::for_source(source),||false).unwrap();let need=resident.resident_shape_supplement(2,ticket,&cooked,&cache,&owner).unwrap();
        assert_eq!(need,cooked.shape_bytes,"resident old+candidate overlap is fully paid, never staged-old subtraction");
        let handles=resident.chunks.iter().find(|c|c.ticket==ticket).unwrap().colliders.clone();let shapes=resident.status().shape_reservation_bytes;let retained=resident.supplementary_shape_bytes();
        let credit=cache.reserve_temporary_cpu(need).unwrap();let before=cache.cpu_headroom();
        let private=resident.prepare_install_resident_funded(2,ticket,cooked,&cache,&owner,Some(credit)).unwrap();assert!(private.scene.backend.world.colliders.contains(handles[0]));private.publish();
        assert!(handles.iter().all(|h|!resident.backend.world.colliders.contains(*h)));assert_eq!(resident.status().shape_reservation_bytes,shapes);assert_eq!(resident.supplementary_shape_bytes(),retained);assert_eq!(cache.cpu_headroom(),before+need,"refund follows actual old collider destruction");
        eprintln!("R227 resident12 union shape={} credit={} replacement peak={} fully same-Cache paid",shapes,retained,shapes+need);
        for &ticket in &published{resident.retire(2,ticket).unwrap();}assert_eq!(resident.supplementary_shape_bytes(),0);drop(resident);drop(owner);
    }
    // Real same-tile replacement keeps OLD colliders alive while the candidate
    // is paid by staging. Only the exact final retained invoice is supplementary.
    let old=*published.last().unwrap();let mut bytes=ready(TileBytes::fetch(&files,&index,old.tile)).unwrap().with_ground_work(Profile::NativeFullCityCache49);ready(bytes.fetch_shell(&files,&index,sop_world::building_shell::Request::Requested));
    let tile=bytes.build_r1(index.clone(),Some(context.clone()),None,||false).unwrap();let source=tile.physics.as_ref().unwrap().as_ref().unwrap();let cooked=Cooked::prepare(source,CookLimits::for_source(source),||false).unwrap();
    drop(worker);worker=cache.reserve_temporary_cpu(sop_world::tile_job::physics_budget::WorkerBudget::Generated.bytes()).unwrap();let key=cache.begin_replacement(old,0).unwrap();let next=key.next();scene.expect(2,next).unwrap();
    assert!(matches!(scene.can_install(2,next,&cooked),Err(Error::Limit)),"unbacked old+candidate physical overlap still refuses");
    // This replacement lacks the district's optional layers. Only the exact
    // old-minus-new shape difference is refundable, and only on publication.
    let old_chunk=scene.chunks.iter().find(|c|c.ticket==old).unwrap();
    let refund=old_chunk.bytes.checked_sub(cooked.shape_bytes).unwrap();
    assert_eq!(refund,33_496);
    let old_handles=old_chunk.colliders.clone();let shapes=scene.status().shape_reservation_bytes;let supplement=scene.supplementary_shape_bytes();
    let mut token=cache.prepare_reserved_replacement(&key,tile.cpu_budget_bytes,0,&mut worker).unwrap();let (_,backing)=token.staging();assert_eq!(scene.staged_shape_supplement(2,next,&cooked,&backing).unwrap(),0);
    // Deliberately substitute a REAL foreign Cache receipt; keep the genuine
    // old receipt alive locally so no live geometry is ever refunded early.
    let foreign=Cache::<sop_world::tile_job::PreparedTile>::new(Budget{cpu_bytes:supplement,..Default::default()}).unwrap();let valid=scene.shape_credit.replace(foreign.reserve_temporary_cpu(supplement).unwrap()).unwrap();
    assert!(matches!(scene.can_install_staged_funded(2,next,&cooked,&backing,None),Err(Error::ForeignSource)),"retained supplement issuer is checked even with no incoming credit");drop(scene.shape_credit.replace(valid));

    assert!(old_handles.iter().all(|h|scene.backend.world.colliders.contains(*h)));assert_eq!(scene.status().shape_reservation_bytes,shapes);
    scene.prepare_install_staged_funded(2,next,cooked,backing,None).unwrap().publish();token.publish(tile);*published.last_mut().unwrap()=next;
    assert_eq!(scene.status().shape_reservation_bytes,shapes-refund);
    assert_eq!(scene.supplementary_shape_bytes(),supplement-refund);assert!(old_handles.iter().all(|h|!scene.backend.world.colliders.contains(*h)),"old colliders genuinely removed at publication");
    // R214a crossed installation then waited forever at the same exact limit.
    // Real configured R2 birth consumes its ALREADY reserved primitive bank.
    let before_birth=scene.status().shape_reservation_bytes;scene.prepare_r2_original(2,None,&actors::Inputs::default()).unwrap();assert_eq!(scene.status().shape_reservation_bytes,before_birth);
    // The genuine frozen Home survey row keeps actual map/World/source identity.
    let home=cache.resident(TileId(52,61)).unwrap();let lamp_ticket=home.ticket;let world=home.payload.as_ref().unwrap().world.clone();let digest=home.payload.as_ref().unwrap().source_digest;
    let survey=sop_world::street_lamps::Source::decode(&index,&ready(files.read("lamps.bin.gz")).unwrap(),&sop_core::network::GraphBudget::new(Default::default())).unwrap();let row=*survey.rows().iter().find(|r|r.id==137762).unwrap();
    let models=Arc::new(sop_world::models::street_lamps::Prepared::prepare().unwrap());let ground=world.lamp_deck(row.point[0],row.point[1]).unwrap().unwrap_or_else(||world.lamp_terrain(row.point[0],row.point[1]).unwrap());
    let mut facing=None;let mut best=30.;for resident in cache.residents(){for road in &resident.payload.as_ref().unwrap().world.tiles[0].metadata.drive{if road.tunnel{continue;}for line in road.pts.windows(2){let ex=line[1][0]-line[0][0];let ey=line[1][1]-line[0][1];let d=ex*ex+ey*ey;let t=(((row.point[0]-line[0][0])*ex+(row.point[1]-line[0][1])*ey)/if d==0.{1.}else{d}).clamp(0.,1.);let dx=line[0][0]+ex*t-row.point[0];let dy=line[0][1]+ey*t-row.point[1];if dx.hypot(dy)<best{best=dx.hypot(dy);facing=Some(dy.atan2(dx));}}}}
    let model=match row.kind{0=>0,2=>1,3=>4,_=>panic!("actual supported frozen lamp")};
    let lamp=crate::native_lamp_post_source::Lamp::survey(&survey,row,crate::native_lamp_post_source::Owner{ticket:lamp_ticket,world:&world,digest},&models,crate::native_lamp_post_source::Style{ground,angle:facing.unwrap(),model}).unwrap();
    let descriptor=cache.reserve_temporary_cpu(lamp.retained_bytes()).unwrap();let scratch=cache.reserve_temporary_cpu(Scene::lamp_post_construction_bytes()).unwrap();let wanted=[lamp.clone()];let sources=[lamp_posts::LiveSource{ticket:lamp_ticket,world:&world,descriptor:&lamp}];let shape_before=scene.status().shape_reservation_bytes;let credit_before=scene.supplementary_shape_bytes();let cpu_before=cache.cpu_headroom();
    assert_eq!(shape_before,scene.status().shape_limit_bytes,"real exact-limit post-install boundary");assert!(scene_credit.bytes()<scene.status().shape_limit_bytes+R2_OWNER_RECORD_BYTES,"old single-scope check would refuse genuine paid supplement");
    let obstruction=cache.reserve_temporary_cpu(cache.cpu_headroom()).unwrap();assert!(matches!(scene.prepare_lamp_posts(2,&sources,&wanted,None,lamp_posts::Work::prepare(&cache,&scene_credit,&scratch).unwrap()),Err(Error::Funding)));drop(obstruction);assert_eq!(cache.cpu_headroom(),cpu_before);assert_eq!(scene.supplementary_shape_bytes(),credit_before);
    drop(scene.prepare_lamp_posts(2,&sources,&wanted,None,lamp_posts::Work::prepare(&cache,&scene_credit,&scratch).unwrap()).unwrap());assert_eq!(cache.cpu_headroom(),cpu_before,"cancelled physical post candidate refunds its own256B loan");assert_eq!(scene.supplementary_shape_bytes(),credit_before);assert!(scene.lamp_post_status()["active"].as_array().unwrap().is_empty());
    scene.prepare_lamp_posts(2,&sources,&wanted,None,lamp_posts::Work::prepare(&cache,&scene_credit,&scratch).unwrap()).unwrap().publish();assert_eq!(scene.status().shape_reservation_bytes,shape_before+128);assert_eq!(scene.supplementary_shape_bytes(),credit_before+128);assert_eq!(cache.cpu_headroom(),cpu_before-128);assert_eq!(scene.lamp_post_status()["active"].as_array().unwrap().len(),1);
    scene.prepare_lamp_posts(2,&[],&[],None,lamp_posts::Work::prepare(&cache,&scene_credit,&scratch).unwrap()).unwrap().publish();assert_eq!(scene.supplementary_shape_bytes(),credit_before);assert_eq!(cache.cpu_headroom(),cpu_before,"authentic withdrawal removes backend shape before refund");
    drop(wanted);drop(lamp);drop(world);drop(models);drop(survey);drop(descriptor);drop(scratch);
    let before=cache.cpu_headroom();let old_supplement=scene.supplementary_shape_bytes();
    let reset_credit=cache.reserve_temporary_cpu(NATIVE_R2_SHAPE_BYTES+R2_OWNER_RECORD_BYTES).unwrap();
    let reset_scene=Scene::new_with_memory_profile(3,index,scene.assets.clone(),Limits{chunks:49,props:NATIVE_R2_PROP_CAPACITY,shape_bytes:NATIVE_R2_SHAPE_BYTES,..Default::default()},SceneMemoryProfile::NativeFullCityCache49).unwrap();
    assert_eq!(scene.supplementary_shape_bytes(),old_supplement,"new epoch must not refund old live colliders");assert_eq!(reset_scene.supplementary_shape_bytes(),0);drop(reset_scene);drop(reset_credit);assert_eq!(cache.cpu_headroom(),before);
    for ticket in published{scene.retire(2,ticket).unwrap();}assert_eq!(scene.supplementary_shape_bytes(),0);assert_eq!(scene.status().shape_limit_bytes,NATIVE_R2_SHAPE_BYTES);
    drop(scene);drop(worker);drop(scene_credit);cache.reconcile([]).unwrap();let tickets=cache.residents().map(|r|r.ticket).collect::<Vec<_>>();for t in tickets{assert!(cache.retire_optional_for_replacement(t));}assert_eq!(cache.cpu_headroom(),baseline);
}

#[test]
fn post_and_bench_batches_match_live_scalar_sweeps_and_overflow() {
    use rapier3d_f64::{math::Vector, prelude::{ColliderBuilder, RigidBodyBuilder}};
    let mut scene = scene();
    let mut n = 0;
    for count in [0, 1, 25, 256, 257, 384, 385] {
        while n < count {
            let at = Vector::new(n as f64 * 32., 0., 0.);
            scene.backend.world.insert(
                RigidBodyBuilder::dynamic().translation(at)
                    .linvel(Vector::new(0., 0., -15.))
                    .angvel(Vector::new(0., (n % 3) as f64, 0.)),
                ColliderBuilder::cuboid(2., 0.6, 1.).mass(1200.),
            );
            n += 1;
        }
        let posts = scene.post_queries();
        let signs = scene.sign_queries();
        let benches = scene.bench_queries();
        let x = (n as f64 - 1.) * 32.;
        for dx in [-5.5, -4., 0., 4., 4.01, 4.06, 4.12, 5.4999, 5.5, 6.] {
            for y in [0., 2.5, 2.500001] {
                for z in [0., -3.4, 3.4] {
                    let p = [x + dx, y, z];
                    assert_eq!(posts(p), scene.wire_pole_interested(p));
                    assert_eq!(signs(p,true),posts(p));
                    assert_eq!(signs(p,false),scene.wire_pole_source_interest([p[0],-z,p[0],-z]));
                    assert_eq!(benches(p), scene.bench_interested(p));
                }
            }
        }
        assert_eq!(posts([x, 0., 0.]), count > 0);
        assert_eq!(benches([x, 0., 0.]), count > 0);
        assert!(!benches([x + 5.5, 0., 0.]));
    }
}
