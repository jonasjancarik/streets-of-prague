use super::*;
use sop_core::{
    city_identity::CityIds,
    network::GraphBudget,
    support::Support,
    traffic::CityVehicle,
    vehicle::{self, FourWheelClass},
};
use sop_world::{AssetSource, tile_job::TileBytes};
struct Files(std::path::PathBuf);
impl Files {
    fn ujezd() -> Self {
        // Use the same complete sign bank and map survey as the native host tests.
        Self(std::env::var_os("SOP_TEST_UJEZD_DATA").map(std::path::PathBuf::from).unwrap_or_else(|| {
            std::env::var_os("SOP_NATIVE_PUBLIC").map(std::path::PathBuf::from).unwrap_or_else(||
                std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../public")
            ).join("data/ujezd_now")
        }))
    }
}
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
fn ready<F: std::future::Future>(f: F) -> F::Output {
    use std::task::{Context, Poll, Waker};
    let mut f = std::pin::pin!(f);
    match f.as_mut().poll(&mut Context::from_waker(Waker::noop())) {
        Poll::Ready(v) => v,
        _ => panic!("local files"),
    }
}
fn pose(c: &Car, s: &Support, w: &World) -> [[f64; 4]; 4] {
    sop_core::presentation::car_transform(c, s, w)
        .unwrap()
        .render_matrix_f64()
        .to_cols_array_2d()
}
#[test]
fn real_home_two_chassis_share_one_step_keys_support_and_wheels() {
    real_home_four_wheel_pair(FourWheelClass::Van,None);
}
#[test]
fn real_home_admitted_road_classes_keep_same_scene_and_actual_lease(){
    for (class,name) in [
        (FourWheelClass::Sedan,"Schade|Avanta|1.4 T"),
        (FourWheelClass::Suv,"Schade|Vexa|1.5 T"),
        (FourWheelClass::Estate,"Schade|Avanta Kombi|1.4 T"),
        (FourWheelClass::Coupe,"Kronberg|Silhouette|3.0 S"),
        (FourWheelClass::Pickup,"Prairie|Rancher|5.0 V8"),
        (FourWheelClass::Taxi,"Schade|Avanta|1.5 T"),
    ]{real_home_four_wheel_pair(class,Some(name));}
}
#[test]
fn real_home_canonical_heavy_owned_support_keeps_source_extent_and_same_scene(){
    for class in [FourWheelClass::Truck,FourWheelClass::Artic,FourWheelClass::Garbage]{real_home_four_wheel_pair(class,None);}
}
#[test]
fn real_home_moving_source_road_handoff_preserves_one_controller_and_retries(){
    for class in [FourWheelClass::Hatch,FourWheelClass::Truck,FourWheelClass::Artic,FourWheelClass::Bus]{real_home_four_wheel_pair_impl(class,None,true);}
}
fn real_home_four_wheel_pair(class:FourWheelClass,variant:Option<&str>){real_home_four_wheel_pair_impl(class,variant,false);}
fn real_home_four_wheel_pair_impl(class:FourWheelClass,variant:Option<&str>,import:bool){
    real_home_pair_mode(class, variant, import, false);
}

#[test]
fn rapier_substeps_real_home_pair_keeps_city_sequence_and_midpoint_ownership() {
    real_home_pair_mode(FourWheelClass::Van, None, false, true);
}

fn real_home_pair_mode(class:FourWheelClass,variant:Option<&str>,import:bool,split:bool){
    let files = Files::ujezd();
    let map = Arc::new(MapIndex::decode(&ready(files.read("index.json")).unwrap()).unwrap());
    let context = Arc::new(ready(sop_world::tile_sources::TileSources::fetch(&files)).unwrap());
    let tile = ready(TileBytes::fetch(&files, &map, TileId(2, 1)))
        .unwrap()
        .with_standing_request(sop_world::standing_trees::Request::Requested)
        .build_r1(map.clone(), Some(context), None, || false)
        .unwrap();
    let assets = Arc::new(
        bins::Assets::prepare(Arc::new(
            sop_world::models::furniture_bins::PreparedBins::prepare().unwrap(),
        ))
        .unwrap(),
    );
    let mut scene = Scene::new(
        1,
        map,
        assets,
        Limits {
            shape_bytes: 63 * 1024 * 1024,
            ..Default::default()
        },
    )
    .unwrap();
    let ticket = Ticket {
        tile: TileId(2, 1),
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
    if class==FourWheelClass::Artic{
        let mut support=Support::default();support.track(&*tile.world,2.7,-65.);
        let probe=Car::from_profile(vehicle::profile(class,None).unwrap(),2.7,-65.,std::f64::consts::FRAC_PI_2).unwrap();
        let matrix=pose(&probe,&support,&tile.world);
        let region=native_car::readiness_region(&probe,DT).unwrap();
        let footprint=source_support_footprint(&probe,matrix).unwrap();
        assert_eq!(footprint.bounds,[region[0][0],region[0][1],region[1][0],region[1][1]]);
        assert!((region[1][1]-probe.y-12.025).abs()<1e-10);
        assert!(region[1][1]>-56.12&&probe.y+8.< -56.12,"actual long body needs the adjoining2_2 support that an8m proxy missed");
        let before=(scene.steps(),scene.backend.world.bodies.len(),scene.backend.world.colliders.len());
        assert!(matches!(scene.prepare_r2_support_original(None,Some((&probe,matrix))),Err(Error::Support(TileId(2,2)))));
        assert!(scene.support_demands().any(|d|d.tile==TileId(2,2)&&d.required));
        assert_eq!((scene.steps(),scene.backend.world.bodies.len(),scene.backend.world.colliders.len()),before);
        let pins=scene.support_demands().map(|d|d.tile).collect::<Vec<_>>();
        let mut invalid=matrix;invalid[3][0]=f64::NAN;
        assert!(scene.prepare_r2_support_original(None,Some((&probe,invalid))).is_err());
        assert_eq!(scene.support_demands().map(|d|d.tile).collect::<Vec<_>>(),pins,"invalid preparation must not release the genuine missing-IR demand");
        scene.prepare_r2_support_original(None,None).unwrap();
    }
    let budget = GraphBudget::new(Default::default());
    let ids = CityIds::new(&budget, 2).unwrap();
    let mut hatch = Car::new(1., -179., std::f64::consts::FRAC_PI_2);
    let mut hs = Support::default();
    hs.track(&*tile.world, hatch.x, hatch.y);
    // Real first-credit order: choose full-roster queries before any R2 car is
    // installed. An unfunded R1-only owner still cannot allocate this bank.
    let cold_plan = driver::Plan::default();
    assert!(matches!(scene.begin_r2_person_queries(1, &cold_plan, true, None), Err(Error::ForeignSource)));
    scene.configure_r2_budget().unwrap();
    scene.begin_r2_person_queries(1, &cold_plan, true, None).unwrap();
    scene.r2_person_query_cold_car(1, None, &hatch, hs.height).unwrap();
    assert!(scene.r2.is_none());
    assert_eq!(scene.steps(), 0, "query bootstrap must not create/step a body");
    assert!(matches!(scene.r2_next_sequence(),Err(Error::ForeignSource)),"cold query ownership cannot mint a future sole-solve stamp");
    assert!(scene.cold_road_bodies_absent(1).unwrap());
    assert!(scene.cold_road_bodies_absent(2).is_err());
    let mut vs = Support::default();
    vs.track(&*tile.world, 2.7, -184.);
    let van = Car::from_profile(
        vehicle::profile(class, variant).unwrap(),
        2.7,
        -184.,
        std::f64::consts::FRAC_PI_2,
    )
    .unwrap();
    let paint=match class{FourWheelClass::Taxi=>CityVehicle::PLAYER_TAXI_PAINT,FourWheelClass::Garbage=>"#e8701e",FourWheelClass::Bus|FourWheelClass::Minibus=>CityVehicle::SOURCE_BUS_PAINT,_=>"#12AbEF"};
    let mut van = CityVehicle::from_restored_four_wheel(&budget, &ids, van, vs, paint).unwrap();
    let id = van.id();
    van.car.vy = 4.;
    // Both outlines of the four perimeter rings now fit the original byte cap.
    let source=if import{
        let d=van.car.dimensions();van.car.dent_at(van.car.four_wheel().unwrap().axles.front,d.width/2.,2.5,Some([-0.5,-1.])).unwrap();
        native_car::advance_on(&mut van.car,&mut van.support,&*tile.world,Some(Controls{throttle:0.4,steer:0.1,..Default::default()}),DT,Default::default(),Default::default()).unwrap();
        // Genuine committed Source corrections must enter the handoff; the old
        // published render matrix alone cannot silently discard them.
        van.car.x+=0.02;van.car.vx+=0.1;van.car.w+=0.01;
        let old=std::ptr::from_ref(van.car.physical.as_deref().unwrap());
        let frame=van.car.physical.as_ref().unwrap().handoff(&van.car).unwrap();
        assert!(frame.wheel_damage.iter().any(|w|w.grip<1.&&w.scrub>0.));
        assert_eq!(frame.bent_by,Some(van.car.damage_state().unwrap().version()));
        Some((old,frame))
    }else{None};
    let input = Inputs::default();
    let trees = Arc::new(sop_world::models::standing_trees::PreparedTrees::prepare().unwrap());
    let mut solved = false;
    for _ in 0..120 {
        let hm = pose(&hatch, &hs, &tile.world);
        let vm=if let Some(source)=&van.car.physical{
            let frame=source.handoff(&van.car).unwrap();sop_core::presentation::Transform{origin:frame.origin,axes:frame.axes}.render_matrix_f64().to_cols_array_2d()
        }else{pose(&van.car,&van.support,&tile.world)};
        if scene.steps()==1 {
            // Actual returned-body snapshot shape/pose, deliberately presented
            // as a contradictory legacy proxy. No Scene/car state may change.
            let d=van.car.dimensions();let motion=van.car.external_motion.unwrap();
            let mut duplicate=Inputs::default();duplicate.push(actors::Snapshot{
                key:actors::Key::Car(Some(id)),primitive:actors::Primitive::Box{half:[d.length/2.,d.height/2.,d.width/2.],offset:[0.,d.height/2.,0.]},
                matrix:vm,velocity:motion.linear_velocity,angular_velocity:motion.angular_velocity,mass:van.car.mass(),
            }).unwrap();
            let before=(scene.steps(),scene.backend.world.bodies.len(),scene.backend.world.colliders.len(),scene.r2_status(),hatch.external_motion,van.car.external_motion);
            assert!(matches!(scene.prepare_r2(1,&hatch,hm,&duplicate),Err(Error::ForeignSource)));
            assert!(matches!(scene.run_r2_pair(1,&mut hatch,None,Some((id,&mut van.car,None)),&duplicate,Default::default()),Err(Error::ForeignSource)));
            assert_eq!((scene.steps(),scene.backend.world.bodies.len(),scene.backend.world.colliders.len(),scene.r2_status(),hatch.external_motion,van.car.external_motion),before);
            let mut foreign_profile=if class==FourWheelClass::Hatch{Car::from_profile(vehicle::profile(FourWheelClass::Van,None).unwrap(),van.car.x,van.car.y,van.car.h).unwrap()}else{Car::new(van.car.x,van.car.y,van.car.h)};
            foreign_profile.external_motion=van.car.external_motion;
            assert!(matches!(scene.prepare_r2_owned(1,id,&foreign_profile,vm,&hatch,hm),Err(Error::ForeignSource)));
            assert_eq!((scene.steps(),scene.backend.world.bodies.len(),scene.backend.world.colliders.len(),scene.r2_status(),hatch.external_motion,van.car.external_motion),before);
            assert!(ids.is_live(id));
        }
        assert_eq!(scene.prepare_r2_trunks_pair(1,Some(&trees),&hatch,hm,&input,Some((&van.car,vm))).unwrap(),None);
        scene.prepare_r2(1, &hatch, hm, &input).unwrap();
        if split && scene.steps() == 0 {
            scene.backend.split = Some(backend::substeps::Split::new());
            assert!(scene.r2_midpoint(1, 0, None).is_none());
        }
        assert_eq!(scene.r2_next_sequence().unwrap(),scene.steps()+1,"the actual installed body now supplies the next solve sequence");
        assert!(!scene.cold_road_bodies_absent(1).unwrap(),"step zero cannot authorize replacement after actual body adoption");
        scene
            .prepare_r2_owned(1, id, &van.car, vm, &hatch, hm)
            .unwrap();
        let before = scene.steps();
        let handles = (
            scene.r2_body().unwrap().body,
            scene
                .r2
                .as_ref()
                .unwrap()
                .owned
                .as_ref()
                .unwrap()
                .hatch
                .body(),
        );
        assert_ne!(handles.0, handles.1);
        if before==0&&let Some((old,frame))=source{
            let state=(van.car.x,van.car.y,van.car.h,van.car.vx,van.car.vy,van.car.w,van.car.origin,van.car.axes);
            let counts=(scene.steps(),scene.backend.world.bodies.len(),scene.backend.world.colliders.len());
            assert_eq!(std::ptr::from_ref(van.car.physical.as_deref().unwrap()),old);assert!(van.car.external_motion.is_none());
            let controller=&scene.r2.as_ref().unwrap().owned.as_ref().unwrap().hatch;
            assert!(controller.legacy_import_pending());controller.validate_import_at(&scene.backend,&van.car,vm).unwrap();
            let body=&scene.backend.world.bodies[handles.1];let v=body.velocity_at_point(body.position().translation);
            for(a,b)in [v.x,-v.z,v.y].into_iter().zip(frame.linear_velocity){assert!((a-b).abs()<1e-8);}
            assert!((controller.stopped_reference_up()-frame.reference_up).abs()<1e-8);
            scene.prepare_r2_owned(1,id,&van.car,vm,&hatch,hm).unwrap();
            let mut changed=vm;changed[3][0]+=0.01;
            assert!(scene.prepare_r2_owned(1,id,&van.car,changed,&hatch,hm).is_err());
            let vx=van.car.vx;van.car.vx+=0.2;
            assert!(scene.prepare_r2_owned(1,id,&van.car,vm,&hatch,hm).is_err());van.car.vx=vx;
            assert!(scene.prepare_r2_owned(2,id,&van.car,vm,&hatch,hm).is_err());
            assert!(scene.run_r2_pair(1,&mut hatch,None,Some((id,&mut van.car,Some(Controls{throttle:f64::NAN,..Default::default()}))),&input,Default::default()).is_err());
            assert_eq!(std::ptr::from_ref(van.car.physical.as_deref().unwrap()),old);assert!(van.car.external_motion.is_none());
            assert_eq!((scene.steps(),scene.backend.world.bodies.len(),scene.backend.world.colliders.len()),counts);
            // Actual exit/adoption roles can change before the first solve,
            // while the same unstepped candidate and old authority remain.
            assert!(scene.handback_r2_owned(1,id,&van.car,vm).unwrap());
            let mut pending=super::super::ridden::empty_prepared();pending[0]=Some(super::super::ridden::Prepared{vehicle:&van,matrix:vm,intent:None});
            scene.set_r2_ridden_footprints(&pending).unwrap();scene.prepare_r2_ridden(1,&pending,&[]).unwrap();drop(pending);
            scene.prepare_r2_owned(1,id,&van.car,vm,&hatch,hm).unwrap();scene.set_r2_ridden_footprints(&Vec::new()).unwrap();
            assert_eq!(scene.r2.as_ref().unwrap().owned.as_ref().unwrap().hatch.body(),handles.1);
            assert_eq!((van.car.x,van.car.y,van.car.h,van.car.vx,van.car.vy,van.car.w,van.car.origin,van.car.axes),state);
            assert_eq!(std::ptr::from_ref(van.car.physical.as_deref().unwrap()),old);
        }
        assert_eq!(scene.steps(), before);
        if before == 0 {
            use rapier3d_f64::{parry::query::Ray, prelude::QueryFilter};
            let collider = scene
                .r2
                .as_ref()
                .unwrap()
                .owned
                .as_ref()
                .unwrap()
                .hatch
                .collider();
            let hit = scene
                .backend
                .world
                .broad_phase
                .as_query_pipeline(
                    scene.backend.world.narrow_phase.query_dispatcher(),
                    &scene.backend.world.bodies,
                    &scene.backend.world.colliders,
                    QueryFilter::only_dynamic().exclude_collider(scene.r2_body().unwrap().collider),
                )
                .cast_ray(
                    &Ray::new(
                        Vector::new(vm[3][0] - 4., vm[3][1] + 1., vm[3][2]),
                        Vector::X,
                    ),
                    8.,
                    true,
                )
                .unwrap();
            assert_eq!(
                hit.0, collider,
                "new actual Van collider must be query-visible before the first world step"
            );
        }
        scene
            .run_r2_pair(
                1,
                &mut hatch,
                None,
                Some((id, &mut van.car, Some(Controls::default()))),
                &input,
                Default::default(),
            )
            .unwrap();
        assert_eq!(scene.steps(), before + 1);
        assert_eq!(scene.backend.world.integration_parameters.dt, DT);
        if split {
            let mid = scene.r2_midpoint(1, before+1, Some(id)).unwrap();
            let original = scene.r2_midpoint(1, before+1, None).unwrap();
            assert!(mid.iter().flatten().chain(original.iter().flatten()).all(|v|v.is_finite()));
            assert_ne!(mid, original);
            assert!(scene.r2_midpoint(2, before+1, Some(id)).is_none());
            assert!(scene.r2_midpoint(1, before, Some(id)).is_none());
            if before == 0 {
                let end = scene.backend.world.bodies[handles.1].translation().z;
                assert!(vm[3][2] > mid[3][2] && mid[3][2] > end);
            }
            assert!(scene.r2_contacts().filter(|c| c.already_solved && c.source.is_none()
                && c.key == actors::Key::Car(Some(id))).count() <= 1);
        } else if !backend::substeps::enabled() {
            assert!(scene.r2_midpoint(1, before+1, None).is_none());
        }
        assert_eq!(scene.r2_owned_id(), Some(id));
        assert!(ids.is_live(id));
        for c in [&hatch, &van.car] {
            let m = c.external_motion.unwrap();
            assert_eq!((m.owner, m.sequence), (1, scene.steps()));
            assert!(c.physical.is_none());
            assert!(
                m.suspension_length
                    .into_iter()
                    .all(|v| v.is_finite() && v >= 0.)
            );
        }
        solved |= scene
            .r2_contacts()
            .any(|c| c.already_solved && c.source.is_none() && c.key == actors::Key::Car(Some(id)));
        scene.take_r2_prop_impacts(1).unwrap();
        scene.acknowledge_r2(1).unwrap();
        hs.track(&*tile.world, hatch.x, hatch.y);
        van.support.track(&*tile.world, van.car.x, van.car.y);
    }
    assert!(
        solved,
        "controlled CPU approach on genuine source terrain must exercise the actual dynamic pair"
    );
    let foreign = ids.allocate().unwrap();
    let before = scene.steps();
    assert!(matches!(
        scene.prepare_r2_owned(
            1,
            foreign.id(),
            &van.car,
            pose(&van.car, &van.support, &tile.world),
            &hatch,
            pose(&hatch, &hs, &tile.world)
        ),
        Err(Error::ForeignSource)
    ));
    assert_eq!(scene.steps(), before);
    assert!(matches!(scene.retire(1, ticket), Err(Error::Pinned(_))));
    let status = scene.status();
    assert!(status.owned_bytes < super::super::R2_OWNER_RECORD_BYTES && status.shape_reservation_bytes <= 63 * 1024 * 1024);
    eprintln!(
        "real owned Van shape={} records={} both sequences={} lease={:?}",
        status.shape_reservation_bytes,
        status.owned_bytes,
        scene.steps(),
        id
    );
    // The real arrest transition can retire Original while this exact leased
    // vehicle and the same physics world continue. Logical Car storage is
    // deliberately retained here and must never become another collider.
    let original_handle=scene.r2_body().unwrap().body;
    let owned_handle=scene.r2.as_ref().unwrap().owned.as_ref().unwrap().hatch.body();
    let storage=(hatch.x,hatch.y,hatch.external_motion);
    let steps=scene.steps();
    scene.retire_r2_car(1,None).unwrap();
    assert!(scene.r2_midpoint(1, steps, None).is_none());
    assert!(scene.r2_body().is_none());
    assert!(!scene.backend.world.bodies.contains(original_handle));
    assert!(scene.retire_r2_car(1,None).is_err(),"Original retirement is once only");
    scene.set_r2_walker_support(Some(([van.car.x,van.car.y],[0.,0.]))).unwrap();
    let vm=pose(&van.car,&van.support,&tile.world);
    scene.prepare_r2_support_original(None,Some((&van.car,vm))).unwrap();
    assert_eq!(scene.prepare_r2_trunks_original(1,Some(&trees),None,&input,Some((&van.car,vm)),&Vec::new()).unwrap(),None);
    scene.prepare_r2_original(1,None,&input).unwrap();
    scene.prepare_r2_owned_original(1,id,&van.car,vm,None).unwrap();
    scene.run_r2_without_original(1,Some((id,&mut van.car,None)),&input,Default::default(),&mut Vec::new()).unwrap();
    scene.take_r2_prop_impacts(1).unwrap();scene.acknowledge_r2(1).unwrap();
    assert_eq!(scene.steps(),steps+1);
    assert_eq!(scene.r2_contacts_stamp().unwrap(),(1,steps+1));
    assert_eq!(scene.r2.as_ref().unwrap().owned.as_ref().unwrap().hatch.body(),owned_handle);
    assert_eq!((hatch.x,hatch.y,hatch.external_motion),storage);
    assert!(!scene.r2_status()["original_present"].as_bool().unwrap());
    // Removing the other real chassis leaves the SAME World stepping rather
    // than resurrecting the retired Original from its logical storage.
    scene.retire_r2_car(1,Some(id)).unwrap();
    scene.prepare_r2_original(1,None,&input).unwrap();
    scene.run_r2_without_original(1,None,&input,Default::default(),&mut Vec::new()).unwrap();
    scene.take_r2_prop_impacts(1).unwrap();scene.acknowledge_r2(1).unwrap();
    assert_eq!(scene.steps(),steps+2);
    assert!(scene.r2_body().is_none()&&scene.r2_owned_id().is_none());
    if class==FourWheelClass::Van {
        let mut cold=Scene::new(1,scene.map.clone(),scene.assets.clone(),Limits{shape_bytes:63*1024*1024,..Default::default()}).unwrap();
        cold.expect(1,ticket).unwrap();
        cold.install(1,ticket,Cooked::prepare(tile.physics.as_ref().unwrap().as_ref().unwrap(),CookLimits::default(),||false).unwrap()).unwrap();
        cold.set_r2_walker_support(Some(([1.,-179.],[0.,0.]))).unwrap();
        assert!(matches!(cold.r2_next_sequence(),Err(Error::ForeignSource)));
        cold.prepare_r2_support_original(None,None).unwrap();
        cold.prepare_r2_original(1,None,&input).unwrap();
        assert_eq!((cold.steps(),cold.r2_next_sequence().unwrap()),(0,1));
        assert!(cold.r2_body().is_none());
        let bodies=cold.backend.world.bodies.len();
        cold.run_r2_without_original(1,None,&input,Default::default(),&mut Vec::new()).unwrap();
        cold.take_r2_prop_impacts(1).unwrap();cold.acknowledge_r2(1).unwrap();
        assert_eq!((cold.steps(),cold.backend.world.bodies.len()),(1,bodies));
        assert!(cold.r2_body().is_none());
        assert_eq!((hatch.x,hatch.y,hatch.external_motion),storage);
        real_home_parked_handback(&mut cold,&tile,&trees);
    }
}

#[test]
fn real_home_bike_and_original_share_one_step_lease_and_two_actual_wheels(){owned_two_wheel_home(sop_core::two_wheel::Kind::Bike);}
#[test]
fn real_home_moto_and_original_share_one_step_lease_and_two_actual_wheels(){owned_two_wheel_home(sop_core::two_wheel::Kind::Moto);}
fn owned_two_wheel_home(kind:sop_core::two_wheel::Kind) {
    let files = Files::ujezd();
    let map = Arc::new(MapIndex::decode(&ready(files.read("index.json")).unwrap()).unwrap());
    let context = Arc::new(ready(sop_world::tile_sources::TileSources::fetch(&files)).unwrap());
    let tile = ready(TileBytes::fetch(&files, &map, TileId(2, 1)))
        .unwrap()
        .with_standing_request(sop_world::standing_trees::Request::Requested)
        .build_r1(map.clone(), Some(context), None, || false)
        .unwrap();
    let assets = Arc::new(
        bins::Assets::prepare(Arc::new(
            sop_world::models::furniture_bins::PreparedBins::prepare().unwrap(),
        ))
        .unwrap(),
    );
    let mut scene = Scene::new(
        1,
        map,
        assets,
        Limits {
            shape_bytes: 63 * 1024 * 1024,
            ..Default::default()
        },
    )
    .unwrap();
    let ticket = Ticket {
        tile: TileId(2, 1),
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
    let budget = GraphBudget::new(Default::default());
    let ids = CityIds::new(&budget, 2).unwrap();
    let mut hatch = Car::new(1., -179., std::f64::consts::FRAC_PI_2);
    let mut hs = Support::default();
    hs.track(&*tile.world, hatch.x, hatch.y);
    let mut vs = Support::default();
    vs.track(&*tile.world, 1.8, -184.);
    let mut bike = Car::from_two_wheel(kind,1.8,-184.,std::f64::consts::FRAC_PI_2).unwrap();
    let courier=if kind==sop_core::two_wheel::Kind::Bike{sop_core::driving::cycle::bags::BagColour::Parcel}else{sop_core::driving::CourierColour::Blue.into()};
    bike.courier=Some(courier);
    let mut bike = CityVehicle::from_restored_cycle(&budget, &ids, bike, vs, "#12AbEF").unwrap();
    let id = bike.id();
    bike.car.vy = 4.;
    let input = Inputs::default();
    let trees = Arc::new(sop_world::models::standing_trees::PreparedTrees::prepare().unwrap());
    let mut solved = false;
    for _ in 0..120 {
        let hm = pose(&hatch, &hs, &tile.world);
        let vm = pose(&bike.car, &bike.support, &tile.world);
        if scene.steps()==1 {
            // Actual returned-body snapshot shape/pose, deliberately presented
            // as a contradictory legacy proxy. No Scene/car state may change.
            let d=bike.car.dimensions();let motion=bike.car.external_motion.unwrap();
            let mut duplicate=Inputs::default();duplicate.push(actors::Snapshot{
                key:actors::Key::Car(Some(id)),primitive:actors::Primitive::Box{half:[d.length/2.,d.height/2.,d.width/2.],offset:[0.,d.height/2.,0.]},
                matrix:vm,velocity:motion.linear_velocity,angular_velocity:motion.angular_velocity,mass:bike.car.mass(),
            }).unwrap();
            let before=(scene.steps(),scene.backend.world.bodies.len(),scene.backend.world.colliders.len(),scene.r2_status(),hatch.external_motion,bike.car.external_motion);
            assert!(matches!(scene.prepare_r2(1,&hatch,hm,&duplicate),Err(Error::ForeignSource)));
            assert!(matches!(scene.run_r2_pair(1,&mut hatch,None,Some((id,&mut bike.car,None)),&duplicate,Default::default()),Err(Error::ForeignSource)));
            assert_eq!((scene.steps(),scene.backend.world.bodies.len(),scene.backend.world.colliders.len(),scene.r2_status(),hatch.external_motion,bike.car.external_motion),before);
            assert!(ids.is_live(id));
        }
        assert_eq!(scene.prepare_r2_trunks_pair(1,Some(&trees),&hatch,hm,&input,Some((&bike.car,vm))).unwrap(),None);
        scene.prepare_r2(1, &hatch, hm, &input).unwrap();
        scene
            .prepare_r2_owned(1, id, &bike.car, vm, &hatch, hm)
            .unwrap();
        let before = scene.steps();
        let handles = (
            scene.r2_body().unwrap().body,
            scene
                .r2
                .as_ref()
                .unwrap()
                .owned
                .as_ref()
                .unwrap()
                .hatch
                .body(),
        );
        assert_ne!(handles.0, handles.1);
        assert_eq!(scene.steps(), before);
        if before == 0 {
            use rapier3d_f64::{parry::query::Ray, prelude::QueryFilter};
            let collider = scene
                .r2
                .as_ref()
                .unwrap()
                .owned
                .as_ref()
                .unwrap()
                .hatch
                .collider();
            let hit = scene
                .backend
                .world
                .broad_phase
                .as_query_pipeline(
                    scene.backend.world.narrow_phase.query_dispatcher(),
                    &scene.backend.world.bodies,
                    &scene.backend.world.colliders,
                    QueryFilter::only_dynamic().exclude_collider(scene.r2_body().unwrap().collider),
                )
                .cast_ray(
                    &Ray::new(
                        Vector::new(vm[3][0] - 4., vm[3][1] + 1., vm[3][2]),
                        Vector::X,
                    ),
                    8.,
                    true,
                )
                .unwrap();
            assert_eq!(
                hit.0, collider,
                "new actual Bike collider must be query-visible before the first world step"
            );
        }
        scene
            .run_r2_pair(
                1,
                &mut hatch,
                None,
                Some((id, &mut bike.car, Some(Controls::default()))),
                &input,
                Default::default(),
            )
            .unwrap();
        assert_eq!(scene.steps(), before + 1);
        assert_eq!(scene.r2_owned_id(), Some(id));
        assert_eq!(bike.car.courier,Some(courier),"Rapier readback must preserve the actual visual box");
        assert!(ids.is_live(id));
        assert_eq!(bike.car.external_motion.unwrap().wheel_count,2);
        assert!(bike.car.external_motion.unwrap().valid_wheels());
        assert!(bike.car.two_wheel().unwrap().wheels.is_none());
        for c in [&hatch, &bike.car] {
            let m = c.external_motion.unwrap();
            assert_eq!((m.owner, m.sequence), (1, scene.steps()));
            assert!(c.physical.is_none());
            assert!(
                m.suspension_length
                    .into_iter()
                    .all(|v| v.is_finite() && v >= 0.)
            );
        }
        solved |= scene
            .r2_contacts()
            .any(|c| c.already_solved && c.source.is_none() && c.key == actors::Key::Car(Some(id)));
        scene.take_r2_prop_impacts(1).unwrap();
        scene.acknowledge_r2(1).unwrap();
        hs.track(&*tile.world, hatch.x, hatch.y);
        bike.support.track(&*tile.world, bike.car.x, bike.car.y);
    }
    assert!(
        solved,
        "controlled CPU approach on genuine source terrain must exercise the actual dynamic pair"
    );
    let foreign = ids.allocate().unwrap();
    let before = scene.steps();
    assert!(matches!(
        scene.prepare_r2_owned(
            1,
            foreign.id(),
            &bike.car,
            pose(&bike.car, &bike.support, &tile.world),
            &hatch,
            pose(&hatch, &hs, &tile.world)
        ),
        Err(Error::ForeignSource)
    ));
    assert_eq!(scene.steps(), before);
    assert!(matches!(scene.retire(1, ticket), Err(Error::Pinned(_))));
    let status = scene.status();
    assert!(status.owned_bytes < super::super::R2_OWNER_RECORD_BYTES && status.shape_reservation_bytes <= 63 * 1024 * 1024);
    eprintln!(
        "real owned Bike shape={} records={} both sequences={} lease={:?}",
        status.shape_reservation_bytes,
        status.owned_bytes,
        scene.steps(),
        id
    );
}

#[test]
fn real_home_ridden_bike_replaces_proxy_solves_finite_mass_and_keeps_body_on_takeover(){ridden_two_wheel_home(sop_core::two_wheel::Kind::Bike);}
#[test]
fn real_home_ridden_moto_replaces_proxy_solves_finite_mass_and_keeps_body_on_takeover(){ridden_two_wheel_home(sop_core::two_wheel::Kind::Moto);}
fn ridden_two_wheel_home(kind:sop_core::two_wheel::Kind){
    ridden_vehicle_home(Car::from_two_wheel(kind,1.8,-184.,std::f64::consts::FRAC_PI_2).unwrap());
}
#[test]
fn real_home_nearby_sedan_keeps_finite_body_through_contact_and_takeover(){
    ridden_vehicle_home(Car::from_profile(vehicle::profile(FourWheelClass::Sedan,Some("Schade|Avanta|1.9 D")).unwrap(),1.8,-184.,std::f64::consts::FRAC_PI_2).unwrap());
}
#[test]
fn real_home_nearby_van_keeps_finite_body_through_contact_and_takeover(){
    ridden_vehicle_home(Car::from_profile(vehicle::profile(FourWheelClass::Van,None).unwrap(),1.8,-184.,std::f64::consts::FRAC_PI_2).unwrap());
}
#[test]
fn real_home_named_road_families_keep_same_finite_body_through_contact_and_takeover(){
    for (class,name) in [
        (FourWheelClass::Suv,"Schade|Vexa|1.5 T"),
        (FourWheelClass::Estate,"Schade|Avanta Kombi|1.4 T"),
        (FourWheelClass::Coupe,"Kronberg|Silhouette|3.0 S"),
        (FourWheelClass::Pickup,"Prairie|Rancher|5.0 V8"),
        (FourWheelClass::Taxi,CityVehicle::PLAYER_TAXI_NAME),
    ]{ridden_vehicle_home(Car::from_profile(vehicle::profile(class,Some(name)).unwrap(),1.8,-184.,std::f64::consts::FRAC_PI_2).unwrap());}
}
fn ridden_vehicle_home(car:Car){ridden_vehicle_home_impl(car,false);}
#[test]
fn real_home_two_city_controls_exchange_without_recreating_bodies(){
    ridden_vehicle_home_impl(Car::new(1.8,-184.,std::f64::consts::FRAC_PI_2),true);
}
#[test]
#[ignore = "requires the production tram bank and Ujezd tile"]
fn tram_shove_reads_back_loose_bicycle_in_the_same_step() {
    use crate::native_physics::{driver::Intent, ridden};
    use sop_core::trams::{SECTION, STEP, TramId};
    let (mut scene, tile, _) = ridden_home_scene();
    let budget = GraphBudget::new(Default::default());
    let ids = CityIds::new(&budget, 4).unwrap();
    let mut hatch = Car::new(1., -179., std::f64::consts::FRAC_PI_2);
    let mut hs = Support::default();
    hs.track(&*tile.world, hatch.x, hatch.y);
    let mut bs = Support::default();
    bs.track(&*tile.world, 1.8, -184.);
    let car = Car::from_two_wheel(sop_core::two_wheel::Kind::Bike, 1.8, -184., 0.).unwrap();
    let mut bike = CityVehicle::from_restored_cycle(&budget, &ids, car, bs, "#12AbEF").unwrap();
    bike.publish_source_loose().unwrap();
    let id = bike.id();
    let trees = Arc::new(sop_world::models::standing_trees::PreparedTrees::prepare().unwrap());
    let hm = pose(&hatch, &hs, &tile.world);
    let bm = pose(&bike.car, &bike.support, &tile.world);
    let public = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../public");
    let bank = std::env::var_os("SOP_NATIVE_TRAM_BANK").unwrap();
    let models = sop_world::models::tram_service::PreparedTrams::decode(
        &std::fs::read(bank).unwrap(),
        &std::fs::read(public.join("trams.glb")).unwrap(),
        &std::fs::read(public.join("car-drivers.glb")).unwrap(),
    )
    .unwrap();
    let model = &models.metadata.kinds[0];
    let bottom = model
        .sections
        .iter()
        .map(|s| s.layout["bottom"].as_f64().unwrap())
        .fold(f64::INFINITY, f64::min);
    let roof = model
        .sections
        .iter()
        .map(|s| s.layout["roof"].as_f64().unwrap())
        .fold(f64::NEG_INFINITY, f64::max);
    let tid = TramId(445);
    let nose = bike.car.x - bike.car.dimensions().length / 2. + 0.10;
    let mut input = Inputs::default();
    input
        .push_tram_group(std::array::from_fn(|part| actors::Snapshot {
            key: actors::Key::Tram(actors::TramKey::for_prepared_actor(1, tid, part).unwrap()),
            primitive: actors::Primitive::Box {
                half: [SECTION / 2., (roof - bottom) / 2., 1.25],
                offset: [0., (roof + bottom) / 2., 0.],
            },
            matrix: glam::DMat4::from_translation(glam::dvec3(
                nose - SECTION / 2. - (2 - part) as f64 * STEP,
                bm[3][1],
                bm[3][2],
            ))
            .to_cols_array_2d(),
            velocity: [0.; 3],
            angular_velocity: [0.; 3],
            mass: 0.,
        }))
        .unwrap();
    let intent = Some(Intent::SourceLoose);
    let mut prepared = ridden::empty_prepared();
    prepared[0] = Some(ridden::Prepared {
        vehicle: &bike,
        matrix: bm,
        intent,
    });
    scene.set_r2_ridden_footprints(&prepared).unwrap();
    assert_eq!(
        scene
            .prepare_r2_trunks_ridden(1, Some(&trees), &hatch, hm, &input, None, &prepared)
            .unwrap(),
        None
    );
    scene.prepare_r2(1, &hatch, hm, &input).unwrap();
    scene.prepare_r2_ridden(1, &prepared, &[]).unwrap();
    let h = scene
        .r2
        .as_ref()
        .unwrap()
        .riders
        .slots
        .iter()
        .flatten()
        .next()
        .unwrap()
        .bike
        .body();
    let mut bodies = ridden::empty_inputs();
    bodies[0] = Some(ridden::Input {
        vehicle: &mut bike,
        matrix: bm,
        intent,
    });
    scene
        .run_r2_pair_ridden(
            1,
            &mut hatch,
            None,
            None,
            &input,
            Default::default(),
            &mut bodies,
        )
        .unwrap();
    assert!(scene.r2_tram_overlap(1, tid, Some(id)).is_some());
    assert!(scene.r2_tram_overlap(1, tid, None).is_none());
    let p = *scene.backend.world.bodies[h].position();
    let prior = bike.car.external_motion.unwrap();
    // Bike::readback publishes velocity at the chassis origin. Angular
    // motion makes it different from the linear velocity at centre of mass.
    let com = scene.backend.world.bodies[h].linvel();
    let delta = 1.2 + prior.linear_velocity[1];
    assert!(delta > 0.);
    for _ in 0..2 {
        scene
            .r2_tram_shove(Some(id), &mut bike.car, [0., -1.])
            .unwrap();
        let body = &scene.backend.world.bodies[h];
        let motion = bike.car.external_motion.unwrap();
        assert_eq!(body.position(), &p);
        assert_eq!(scene.steps(), 1);
        assert_eq!(motion.sequence, prior.sequence);
        assert_eq!(motion.wheel_rotation, prior.wheel_rotation);
        let v = body.velocity_at_point(p.translation);
        assert!((body.linvel().z - com.z - delta).abs() < 1e-10);
        assert!((v.z - 1.2).abs() < 1e-10);
        assert!((motion.linear_velocity[1] + v.z).abs() < 1e-10);
        assert!((bike.car.vy + v.z).abs() < 1e-10);
    }
    scene.take_r2_prop_impacts(1).unwrap();
    scene.take_r2_npc_prop_impacts(1).unwrap();
    scene.acknowledge_r2(1).unwrap();
    assert!(scene.r2_tram_overlap(1, tid, Some(id)).is_none());
    assert!(
        scene
            .r2_tram_shove(Some(id), &mut bike.car, [0., -1.])
            .is_err()
    );
}
fn ridden_home_scene()->(Scene,sop_world::tile_job::PreparedTile,Ticket){
    let files=Files::ujezd();
    let map=Arc::new(MapIndex::decode(&ready(files.read("index.json")).unwrap()).unwrap());
    let context=Arc::new(ready(sop_world::tile_sources::TileSources::fetch(&files)).unwrap());
    let tile=ready(TileBytes::fetch(&files,&map,TileId(2,1))).unwrap().with_standing_request(sop_world::standing_trees::Request::Requested).build_r1(map.clone(),Some(context),None,||false).unwrap();
    let assets=Arc::new(bins::Assets::prepare(Arc::new(sop_world::models::furniture_bins::PreparedBins::prepare().unwrap())).unwrap());
    let mut scene=Scene::new(1,map,assets,Limits{shape_bytes:63*1024*1024,..Default::default()}).unwrap();
    let ticket=Ticket{tile:TileId(2,1),generation:1};scene.expect(1,ticket).unwrap();
    scene.install(1,ticket,Cooked::prepare(tile.physics.as_ref().unwrap().as_ref().unwrap(),CookLimits::default(),||false).unwrap()).unwrap();
    (scene,tile,ticket)
}
fn ridden_vehicle_home_impl(car:Car,exchange:bool){
    let (mut scene,tile,ticket)=ridden_home_scene();
    let budget=GraphBudget::new(Default::default());let ids=CityIds::new(&budget,4).unwrap();
    let mut hatch=Car::new(1.,-179.,std::f64::consts::FRAC_PI_2);let mut hs=Support::default();hs.track(&*tile.world,hatch.x,hatch.y);
    let mut bs=Support::default();bs.track(&*tile.world,1.8,-184.);
    let class=car.four_wheel().map(|c|c.class);let wheel_count=if car.two_wheel().is_some(){2}else{4};let mass=car.mass();
    let paint=if class==Some(FourWheelClass::Taxi){CityVehicle::PLAYER_TAXI_PAINT}else{"#12AbEF"};
    let mut bike=if wheel_count==2{let mut v=CityVehicle::from_restored_cycle(&budget,&ids,car,bs,paint).unwrap();v.car.seat_cycle(sop_core::crowd::Look::SOURCE_SELF).unwrap();v}else{CityVehicle::from_restored_four_wheel(&budget,&ids,car,bs,paint).unwrap()};
    bike.car.vy=4.;
    let id=bike.id();let input=Inputs::default();let trees=Arc::new(sop_world::models::standing_trees::PreparedTrees::prepare().unwrap());let mut solved=false;let mut handle=None;
    for _ in 0..120 {
        let hm=pose(&hatch,&hs,&tile.world);let bm=pose(&bike.car,&bike.support,&tile.world);
        let intent=Some(crate::native_physics::driver::Intent::Traffic(sop_core::traffic::MotionIntent{target:[bike.car.x,bike.car.y+4.],heading:std::f64::consts::FRAC_PI_2,speed:4.,braking:false}));
        let mut prepared=super::super::ridden::empty_prepared();prepared[0]=Some(super::super::ridden::Prepared{vehicle:&bike,matrix:bm,intent});
        scene.set_r2_ridden_footprints(&prepared).unwrap();assert_eq!(scene.prepare_r2_trunks_ridden(1,Some(&trees),&hatch,hm,&input,None,&prepared).unwrap(),None);scene.prepare_r2(1,&hatch,hm,&input).unwrap();scene.prepare_r2_ridden(1,&prepared,&[]).unwrap();
        let h=scene.r2.as_ref().unwrap().riders.slots.iter().flatten().next().unwrap().bike.body();
        if scene.steps()==0 && let Some(class)=class {let status=scene.r2_status();let id=serde_json::to_value(id).unwrap();assert_eq!(status["nearby_sedans"].as_array().unwrap().iter().any(|n|n["id"]==id),class==FourWheelClass::Sedan);let road=status["nearby_four_wheel"].as_array().unwrap().iter().find(|n|n["id"]==id).unwrap();assert_eq!(road["class"],class.body_key());assert_eq!(road["readback"]["wheel_count"],4);assert_eq!(road["readback"]["mass"],mass);}
        if let Some(old)=handle{assert_eq!(h,old);}handle=Some(h);
        assert!((scene.backend.world.bodies[h].mass()-mass).abs()<1e-10);
        assert!(!scene.r2.as_ref().unwrap().proxies.snapshots().any(|p|p.key==actors::Key::Car(Some(id))));
        let mut bodies=super::super::ridden::empty_inputs();bodies[0]=Some(super::super::ridden::Input{vehicle:&mut bike,matrix:bm,intent});
        let before=scene.steps();scene.run_r2_pair_ridden(1,&mut hatch,None,None,&input,Default::default(),&mut bodies).unwrap();assert_eq!(scene.steps(),before+1);
        solved|=scene.r2_contacts().any(|c|c.already_solved&&c.key==actors::Key::Car(Some(id))&&c.closing_speed>1.);
        assert!(bike.car.speed()<20.,"finite90kg Bike exploded: {}",bike.car.speed());
        let m=bike.car.external_motion.unwrap();assert_eq!((m.owner,m.sequence,m.wheel_count),(1,scene.steps(),wheel_count));assert!(m.valid_wheels());
        assert!(ids.is_live(id));scene.take_r2_prop_impacts(1).unwrap();scene.take_r2_npc_prop_impacts(1).unwrap();scene.acknowledge_r2(1).unwrap();
        hs.track(&*tile.world,hatch.x,hatch.y);bike.support.track(&*tile.world,bike.car.x,bike.car.y);
    }
    assert!(solved,"genuine floor approach must exercise solved finite pair");
    let hm=pose(&hatch,&hs,&tile.world);let bm=pose(&bike.car,&bike.support,&tile.world);
    let before=scene.backend.world.bodies.len();scene.prepare_r2_owned(1,id,&bike.car,bm,&hatch,hm).unwrap();
    assert_eq!(scene.backend.world.bodies.len(),before);assert_eq!(scene.r2.as_ref().unwrap().owned.as_ref().unwrap().hatch.body(),handle.unwrap());
    assert!(scene.r2_ridden_ids().next().is_none());assert_eq!(scene.r2_owned_id(),Some(id));
    assert!(matches!(scene.retire(1,ticket),Err(Error::Pinned(_))));
    eprintln!("same-Scene ridden actual shape={} records={}",scene.status().shape_reservation_bytes,scene.status().owned_bytes);
    assert!(scene.status().owned_bytes<super::super::R2_OWNER_RECORD_BYTES);
    if exchange {
        let mut support=Support::default();support.track(&*tile.world,5.5,-184.);
        let mut police=CityVehicle::from_restored_four_wheel(&budget,&ids,
            Car::from_profile(vehicle::profile(FourWheelClass::Police,None).unwrap(),5.5,-184.,std::f64::consts::FRAC_PI_2).unwrap(),
            support,"#c9ced2").unwrap();
        let other=police.id();
        let pm=pose(&police.car,&police.support,&tile.world);
        let mut prepared=super::super::ridden::empty_prepared();
        prepared[0]=Some(super::super::ridden::Prepared{vehicle:&police,matrix:pm,intent:None});
        scene.set_r2_ridden_footprints(&prepared).unwrap();
        scene.prepare_r2(1,&hatch,hm,&input).unwrap();
        scene.prepare_r2_ridden(1,&prepared,&[]).unwrap();
        let other_handle=scene.r2.as_ref().unwrap().riders.slots.iter().flatten().find(|r|r.id==other).unwrap().bike.body();
        let mut rows=super::super::ridden::empty_inputs();
        rows[0]=Some(super::super::ridden::Input{vehicle:&mut police,matrix:pm,intent:None});
        scene.run_r2_pair_ridden(1,&mut hatch,None,Some((id,&mut bike.car,None)),&input,Default::default(),&mut rows).unwrap();
        drop(rows);
        scene.take_r2_prop_impacts(1).unwrap();scene.take_r2_npc_prop_impacts(1).unwrap();scene.acknowledge_r2(1).unwrap();
        hs.track(&*tile.world,hatch.x,hatch.y);bike.support.track(&*tile.world,bike.car.x,bike.car.y);police.support.track(&*tile.world,police.car.x,police.car.y);
        let counts=(scene.steps(),scene.backend.world.bodies.len(),scene.backend.world.colliders.len());
        let hm=pose(&hatch,&hs,&tile.world);let bm=pose(&bike.car,&bike.support,&tile.world);let pm=pose(&police.car,&police.support,&tile.world);
        // Existing callers cannot silently replace an owned body. Wrong epoch
        // and stale previous-owner readbacks leave both controllers untouched.
        assert!(matches!(scene.prepare_r2_owned_original(1,other,&police.car,pm,Some((&hatch,hm))),Err(Error::ForeignSource)));
        assert!(scene.prepare_r2_owned_original_with_previous(2,other,&police.car,pm,Some((&hatch,hm)),Some((id,&bike.car,bm))).is_err());
        let stamp=bike.car.external_motion;bike.car.external_motion.as_mut().unwrap().sequence+=1;
        assert!(matches!(scene.prepare_r2_owned_original_with_previous(1,other,&police.car,pm,Some((&hatch,hm)),Some((id,&bike.car,bm))),Err(Error::ForeignSource)));
        bike.car.external_motion=stamp;
        assert_eq!(scene.r2_owned_id(),Some(id));
        assert_eq!((scene.steps(),scene.backend.world.bodies.len(),scene.backend.world.colliders.len()),counts);
        let before=(serde_json::to_value(&bike.car).unwrap(),serde_json::to_value(&police.car).unwrap());
        let mut prepared=super::super::ridden::empty_prepared();prepared[0]=Some(super::super::ridden::Prepared{vehicle:&bike,matrix:bm,intent:None});
        scene.set_r2_ridden_footprints(&prepared).unwrap();
        scene.prepare_r2_owned_original_with_previous(1,other,&police.car,pm,Some((&hatch,hm)),Some((id,&bike.car,bm))).unwrap();
        scene.prepare_r2_ridden(1,&prepared,&[]).unwrap();
        assert_eq!(scene.r2_owned_id(),Some(other));assert!(scene.r2_ridden_ids().any(|key|key==id));
        assert_eq!(scene.r2.as_ref().unwrap().owned.as_ref().unwrap().hatch.body(),other_handle);
        assert_eq!(scene.r2.as_ref().unwrap().riders.slots.iter().flatten().find(|r|r.id==id).unwrap().bike.body(),handle.unwrap());
        assert_eq!((scene.steps(),scene.backend.world.bodies.len(),scene.backend.world.colliders.len()),counts);
        assert_eq!((serde_json::to_value(&bike.car).unwrap(),serde_json::to_value(&police.car).unwrap()),before);
        let mut rows=super::super::ridden::empty_inputs();rows[0]=Some(super::super::ridden::Input{vehicle:&mut bike,matrix:bm,intent:None});
        scene.run_r2_pair_ridden(1,&mut hatch,None,Some((other,&mut police.car,None)),&input,Default::default(),&mut rows).unwrap();drop(rows);
        scene.take_r2_prop_impacts(1).unwrap();scene.take_r2_npc_prop_impacts(1).unwrap();scene.acknowledge_r2(1).unwrap();
        hs.track(&*tile.world,hatch.x,hatch.y);bike.support.track(&*tile.world,bike.car.x,bike.car.y);police.support.track(&*tile.world,police.car.x,police.car.y);
        assert_eq!(scene.steps(),counts.0+1);
        for car in [&bike.car,&police.car]{assert!(car.physical.is_none());let m=car.external_motion.unwrap();assert_eq!((m.owner,m.sequence),(1,scene.steps()));assert!(m.valid_wheels());}
        let hm=pose(&hatch,&hs,&tile.world);let bm=pose(&bike.car,&bike.support,&tile.world);let pm=pose(&police.car,&police.support,&tile.world);
        let mut prepared=super::super::ridden::empty_prepared();prepared[0]=Some(super::super::ridden::Prepared{vehicle:&police,matrix:pm,intent:None});scene.set_r2_ridden_footprints(&prepared).unwrap();
        scene.prepare_r2_owned_original_with_previous(1,id,&bike.car,bm,Some((&hatch,hm)),Some((other,&police.car,pm))).unwrap();scene.prepare_r2_ridden(1,&prepared,&[]).unwrap();
        assert_eq!(scene.r2.as_ref().unwrap().owned.as_ref().unwrap().hatch.body(),handle.unwrap());
        assert_eq!(scene.r2.as_ref().unwrap().riders.slots.iter().flatten().find(|r|r.id==other).unwrap().bike.body(),other_handle);
        assert_eq!((scene.backend.world.bodies.len(),scene.backend.world.colliders.len()),(counts.1,counts.2));
        assert!(ids.is_live(id)&&ids.is_live(other));
        assert!(scene.handback_r2_owned(1,id,&bike.car,bm).unwrap());
        assert_eq!(scene.r2_owned_id(),None);
        assert!(scene.r2_ridden_ids().any(|key|key==id)&&scene.r2_ridden_ids().any(|key|key==other));
        assert_eq!(scene.r2.as_ref().unwrap().riders.slots.iter().flatten().find(|r|r.id==id).unwrap().bike.body(),handle.unwrap());
        // Exact Source retirement can remove one returned body; repeating that
        // notice never removes the other actual lease/controller.
        scene.retire_r2_car(1,Some(other)).unwrap();scene.retire_r2_car(1,Some(other)).unwrap();
        assert!(!scene.r2_ridden_ids().any(|key|key==other));assert!(scene.r2_ridden_ids().any(|key|key==id));
        assert_eq!(scene.backend.world.bodies.len(),counts.1-1);
        assert_eq!(scene.r2.as_ref().unwrap().riders.slots.iter().flatten().find(|r|r.id==id).unwrap().bike.body(),handle.unwrap());
        eprintln!("same-Scene two-city controller exchange: original/Hatch/Police same handles, epoch1 step{}",scene.steps());
        return;
    }
    // A genuine new candidate footprint can require2_2 before Original does.
    // Missing collider IR publishes demand without adding/advancing a body.
    let mut support=Support::default();support.track(&*tile.world,1.8,-60.);
    let mut next=CityVehicle::from_restored_cycle(&budget,&ids,Car::from_two_wheel(sop_core::two_wheel::Kind::Bike,1.8,-60.,std::f64::consts::FRAC_PI_2).unwrap(),support,"#12AbEF").unwrap();next.car.seat_cycle(sop_core::crowd::Look::SOURCE_SELF).unwrap();
    let nm=pose(&next.car,&next.support,&tile.world);let mut pending=super::super::ridden::empty_prepared();pending[0]=Some(super::super::ridden::Prepared{vehicle:&next,matrix:nm,intent:None});
    let before=(scene.steps(),scene.backend.world.bodies.len(),scene.backend.world.colliders.len());scene.set_r2_ridden_footprints(&pending).unwrap();
    assert!(matches!(scene.prepare_r2_support(&hatch,hm,Some((&bike.car,bm))),Err(Error::Support(TileId(2,2)))));
    assert!(scene.support_demands().any(|d|d.tile==TileId(2,2)&&d.required));assert_eq!((scene.steps(),scene.backend.world.bodies.len(),scene.backend.world.colliders.len()),before);assert!(ids.is_live(next.id()));
}

#[test]
fn actual_sedan_mature_trunk_uses_same_world_scan_and_one_source_wall_notice(){sedan_intrinsic_on_actual_world(false);}
#[test]
fn actual_sedan_landing_reaches_full_id_batch_once(){sedan_intrinsic_on_actual_world(true);}
fn sedan_intrinsic_on_actual_world(drop:bool){
    let files = if drop { Files::ujezd() } else {
        Files(std::env::var_os("SOP_PRAGUE_DATA").map(std::path::PathBuf::from).unwrap_or_else(||
            std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../public/data/praha_now")))
    };
    let map=Arc::new(MapIndex::decode(&ready(files.read("index.json")).unwrap()).unwrap());
    let context=Arc::new(ready(sop_world::tile_sources::TileSources::fetch(&files)).unwrap());
    let world_tile=if drop{TileId(2,1)}else{TileId(52,61)};
    let tile=ready(TileBytes::fetch(&files,&map,world_tile)).unwrap().with_standing_request(sop_world::standing_trees::Request::Requested).build_r1(map.clone(),Some(context),None,||false).unwrap();
    let trees=Arc::new(sop_world::models::standing_trees::PreparedTrees::prepare().unwrap());
    let tree=tile.world.standing.as_ref().unwrap().instances.matrices[5];
    let(x,y)=if drop{(8.7,-184.)}else{(f64::from(tree[12]),-f64::from(tree[14]))};
    let assets=Arc::new(bins::Assets::prepare(Arc::new(sop_world::models::furniture_bins::PreparedBins::prepare().unwrap())).unwrap());
    let mut scene=Scene::new(1,map,assets,Limits{shape_bytes:63*1024*1024,..Default::default()}).unwrap();
    let ticket=Ticket{tile:world_tile,generation:1};scene.expect(1,ticket).unwrap();
    scene.install(1,ticket,Cooked::prepare(tile.physics.as_ref().unwrap().as_ref().unwrap(),CookLimits::default(),||false).unwrap()).unwrap();
    let budget=GraphBudget::new(Default::default());let ids=CityIds::new(&budget,1).unwrap();
    let mut hatch=Car::new(x-12.,y,0.);let mut hs=Support::default();hs.track(&*tile.world,hatch.x,hatch.y);
    let mut support=Support::default();let sx=if drop{x-6.}else{x-3.1};support.track(&*tile.world,sx,y);
    let car=Car::from_profile(vehicle::profile(FourWheelClass::Sedan,Some("Schade|Avanta|1.9 D")).unwrap(),sx,y,0.).unwrap();
    let mut sedan=CityVehicle::from_restored_four_wheel(&budget,&ids,car,support,"#12AbEF").unwrap();let id=sedan.id();
    // The unattended sedan brakes on approach. Keep the impact above the
    // 4 m/s wall damage threshold so this still exercises the damage notice.
    if !drop{sedan.car.vx=6.;}
    let input=Inputs::default();let mut observed=false;
    for _ in 0..120{
        let hm=pose(&hatch,&hs,&tile.world);let mut sm=pose(&sedan.car,&sedan.support,&tile.world);
        // Controlled CPU drop above the real prepared street, not an ordinary-control receipt.
        if drop&&scene.steps()==0{sm[3][1]+=2.;}
        let mut prepared=super::super::ridden::empty_prepared();prepared[0]=Some(super::super::ridden::Prepared{vehicle:&sedan,matrix:sm,intent:None});
        scene.set_r2_ridden_footprints(&prepared).unwrap();
        assert_eq!(scene.prepare_r2_trunks_ridden(1,Some(&trees),&hatch,hm,&input,None,&prepared).unwrap(),None);
        scene.prepare_r2(1,&hatch,hm,&input).unwrap();scene.prepare_r2_ridden(1,&prepared,&[]).unwrap();
        let mut bodies=super::super::ridden::empty_inputs();bodies[0]=Some(super::super::ridden::Input{vehicle:&mut sedan,matrix:sm,intent:None});
        scene.run_r2_pair_ridden(1,&mut hatch,None,None,&input,Default::default(),&mut bodies).unwrap();
        let status=scene.r2_status();let events=status["npc_prop_impacts"]["intrinsic"].as_array().unwrap();
        if !events.is_empty(){assert!(scene.acknowledge_r2(1).is_err());}
        scene.take_r2_prop_impacts(1).unwrap();let batch=scene.take_r2_npc_prop_impacts(1).unwrap();
        assert!(batch.events().next().is_none(),"world/trunk notices cannot masquerade as props");
        for e in batch.intrinsic(){assert_eq!(e.body,id);let hit=e.records[usize::from(!drop)];
            if let Some(hit)=hit{observed=true;assert_eq!(hit.kind,if drop{motion::ImpactKind::Car}else{motion::ImpactKind::Wall});assert!(hit.speed>if drop{0.8*2.2}else{1.2});assert_eq!(hit.mass,1450.);
                let expected=e.records[0].map_or(0.,|h|h.speed/2.2*2.*0.85)+e.records[1].map_or(0.,|h|(h.speed-4.).max(0.)*0.85);
                assert!((e.damage_after-e.damage_before-expected).abs()<1e-10);
            }
        }
        assert!(scene.take_r2_npc_prop_impacts(1).is_err());scene.acknowledge_r2(1).unwrap();
        hs.track(&*tile.world,hatch.x,hatch.y);sedan.support.track(&*tile.world,sedan.car.x,sedan.car.y);
    }
    assert!(observed,"actual Source geometry must produce the requested Sedan intrinsic outcome; drop={drop} damage={}",sedan.car.damage);
    if !drop{let bank=scene.r2_trunk_status();assert_eq!(bank["last_wall"]["ordinal"],5);assert!(bank["last_wall"]["damage"].as_f64().unwrap()>0.);}
    assert!(ids.is_live(id));assert!(scene.status().owned_bytes<super::super::R2_OWNER_RECORD_BYTES);
}
#[test]
fn actual_police_source_handoff_keeps_3d_motion_one_body_contacts_and_safe_return() {
    use sop_core::{network::DriveGraph, play::native_car, traffic::PoliceConstructor};
    let files = Files::ujezd();
    let map = Arc::new(MapIndex::decode(&ready(files.read("index.json")).unwrap()).unwrap());
    let sources = Arc::new(ready(sop_world::tile_sources::TileSources::fetch(&files)).unwrap());
    let tile = ready(TileBytes::fetch(&files, &map, TileId(2, 1)))
        .unwrap()
        .build_r1(map.clone(), Some(sources), None, || false)
        .unwrap();
    let assets = Arc::new(
        bins::Assets::prepare(Arc::new(
            sop_world::models::furniture_bins::PreparedBins::prepare().unwrap(),
        ))
        .unwrap(),
    );
    let mut scene = Scene::new(
        1,
        map,
        assets,
        Limits {
            shape_bytes: 63 * 1024 * 1024,
            ..Default::default()
        },
    )
    .unwrap();
    let ticket = Ticket {
        tile: TileId(2, 1),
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
    let mut graph = DriveGraph::with_budget(GraphBudget::new(Default::default()));
    let batch = graph
        .add_batch(tile.navigation.as_ref().unwrap().drive.clone())
        .unwrap();
    let edge = batch
        .edges()
        .iter()
        .filter(|e| !e.raw().bridge && !e.raw().tunnel && e.path().length() > 12.)
        .min_by(|a, b| {
            let d = |e: &sop_core::network::DriveEdge| {
                let p = e.path().at(e.path().length() / 2.);
                (p.x - 1.8).hypot(p.y + 184.)
            };
            d(a).total_cmp(&d(b))
        })
        .unwrap();
    let constructor =
        PoliceConstructor::on_source_edge(&graph, edge, edge.path().length() / 2., &mut || 0.8)
            .unwrap();
    let mut support = Support::default();
    support.track(&*tile.world, constructor.car().x, constructor.car().y);
    let ids = CityIds::new(graph.budget(), 4).unwrap();
    let mut police = constructor.adopt(&graph, &ids, support).unwrap();
    let id = police.id();
    assert_eq!(
        police.car.four_wheel().unwrap().body_style,
        sop_core::vehicle::BodyStyle::PoliceCity
    );
    assert_eq!(police.car.mass(), 1500.);
    // Explicit CPU initial speed, then the genuine Source solver on actual ground.
    police.car.vx = police.car.h.cos() * 4.;
    police.car.vy = police.car.h.sin() * 4.;
    native_car::advance_on(
        &mut police.car,
        &mut police.support,
        &*tile.world,
        Some(Controls::default()),
        DT,
        Default::default(),
        Default::default(),
    )
    .unwrap();
    let old = std::ptr::from_ref(police.car.physical.as_deref().unwrap());
    let handoff = police
        .car
        .physical
        .as_ref()
        .unwrap()
        .handoff(&police.car)
        .unwrap();
    let pm = sop_core::presentation::Transform {
        origin: handoff.origin,
        axes: handoff.axes,
    }
    .render_matrix_f64()
    .to_cols_array_2d();
    let f = [police.car.h.cos(), police.car.h.sin()];
    let mut hatch = Car::new(
        police.car.x + f[0] * 9.,
        police.car.y + f[1] * 9.,
        police.car.h,
    );
    let mut hs = Support::default();
    hs.track(&*tile.world, hatch.x, hatch.y);
    let input = Inputs::default();
    scene
        .prepare_r2(1, &hatch, pose(&hatch, &hs, &tile.world), &input)
        .unwrap();
    let intent = Some(super::super::driver::Intent::Police(Some(Controls {
        throttle: 1.,
        cap: Some(5.),
        ..Default::default()
    })));
    {
        let mut prepared = super::super::ridden::empty_prepared();
        prepared[0] = Some(super::super::ridden::Prepared {
            vehicle: &police,
            matrix: pm,
            intent,
        });
        scene.set_r2_ridden_footprints(&prepared).unwrap();
        scene.prepare_r2_ridden(1, &prepared, &[]).unwrap();
        scene.prepare_r2_ridden(1, &prepared, &[]).unwrap();
    }
    assert_eq!(scene.steps(), 0);
    assert_eq!(
        std::ptr::from_ref(police.car.physical.as_deref().unwrap()),
        old
    );
    assert!(police.car.external_motion.is_none());
    let controller = &scene
        .r2
        .as_ref()
        .unwrap()
        .riders
        .slots
        .iter()
        .flatten()
        .next()
        .unwrap()
        .bike;
    let handle = controller.body();
    controller
        .validate_import(&scene.backend, &police.car)
        .unwrap();
    assert_eq!(scene.r2_police_ids().collect::<Vec<_>>(), [id]);
    assert!(
        !scene
            .r2
            .as_ref()
            .unwrap()
            .proxies
            .snapshots()
            .any(|p| p.key == actors::Key::Car(Some(id)))
    );
    let mut contact = false;
    let mut returned = false;
    for _ in 0..240 {
        let hm = pose(&hatch, &hs, &tile.world);
        let pm = sop_core::presentation::Transform {
            origin: police.car.origin,
            axes: police.car.axes,
        }
        .render_matrix_f64()
        .to_cols_array_2d();
        let pm = if let Some(source) = &police.car.physical {
            let h = source.handoff(&police.car).unwrap();
            sop_core::presentation::Transform {
                origin: h.origin,
                axes: h.axes,
            }
            .render_matrix_f64()
            .to_cols_array_2d()
        } else {
            pm
        };
        let mut prepared = super::super::ridden::empty_prepared();
        prepared[0] = Some(super::super::ridden::Prepared {
            vehicle: &police,
            matrix: pm,
            intent,
        });
        scene.set_r2_ridden_footprints(&prepared).unwrap();
        scene.prepare_r2(1, &hatch, hm, &input).unwrap();
        scene.prepare_r2_ridden(1, &prepared, &[]).unwrap();
        let mut leased = super::super::ridden::empty_inputs();
        leased[0] = Some(super::super::ridden::Input {
            vehicle: &mut police,
            matrix: pm,
            intent,
        });
        scene
            .run_r2_pair_ridden(
                1,
                &mut hatch,
                None,
                None,
                &input,
                Default::default(),
                &mut leased,
            )
            .unwrap();
        assert!(police.car.physical.is_none());
        let m = police.car.external_motion.unwrap();
        assert_eq!((m.owner, m.sequence, m.wheel_count), (1, scene.steps(), 4));
        assert!(m.valid_wheels());
        if !returned {
            assert_eq!(
                scene
                    .r2
                    .as_ref()
                    .unwrap()
                    .riders
                    .slots
                    .iter()
                    .flatten()
                    .next()
                    .unwrap()
                    .bike
                    .body(),
                handle
            );
        }
        contact |= scene.r2_contacts().any(|c| {
            c.already_solved && c.key == actors::Key::Car(Some(id)) && c.closing_speed > 1.
        });
        assert!(
            scene
                .return_police_to_legacy(1, id, &mut police.car, &*tile.world)
                .is_err(),
            "pending contact owner cannot be removed"
        );
        scene.take_r2_prop_impacts(1).unwrap();
        scene.take_r2_npc_prop_impacts(1).unwrap();
        scene.acknowledge_r2(1).unwrap();
        hs.track(&*tile.world, hatch.x, hatch.y);
        police
            .support
            .track(&*tile.world, police.car.x, police.car.y);
        if !returned && scene.steps() >= 10 {
            let super::super::owned::Controller::FourWheel(h) = &scene
                .r2
                .as_ref()
                .unwrap()
                .riders
                .slots
                .iter()
                .flatten()
                .next()
                .unwrap()
                .bike
            else {
                panic!("actual four-wheel police")
            };
            let before = h.legacy_frame(&scene.backend, &police.car).unwrap();
            if scene
                .return_police_to_legacy(1, id, &mut police.car, &*tile.world)
                .unwrap()
            {
                assert!(!scene.backend.world.bodies.contains(handle));
                assert!(police.car.external_motion.is_none());
                let after = police
                    .car
                    .physical
                    .as_ref()
                    .unwrap()
                    .handoff(&police.car)
                    .unwrap();
                for (a, b) in before
                    .origin
                    .into_iter()
                    .chain(before.axes.into_iter().flatten())
                    .chain(before.linear_velocity)
                    .chain(before.angular_velocity)
                    .zip(
                        after
                            .origin
                            .into_iter()
                            .chain(after.axes.into_iter().flatten())
                            .chain(after.linear_velocity)
                            .chain(after.angular_velocity),
                    )
                {
                    assert!((a - b).abs() < 1e-8);
                }
                returned = true;
            }
        }
        if returned && contact {
            break;
        }
    }
    assert!(
        returned,
        "only actual Source-compatible wheel support permits the far return"
    );
    assert!(
        contact,
        "actual Source PoliceCity must solve finite contact in the same world"
    );
    assert!(ids.is_live(id));
    assert!(!scene.status().fault);
    assert!(scene.status().owned_bytes < super::super::R2_OWNER_RECORD_BYTES);
    eprintln!(
        "actual PoliceCity1500kg Source->R2 retry/commit, genuine static-support return, reimport and finite contact PASS; records={}",
        scene.status().owned_bytes
    );
}

#[test]
fn actual_home_sealed_placement_keeps_pending_receipt_and_swept_peers(){
 let files=Files::ujezd();
 let map=Arc::new(MapIndex::decode(&ready(files.read("index.json")).unwrap()).unwrap());
 let context=Arc::new(ready(sop_world::tile_sources::TileSources::fetch(&files)).unwrap());
 let tile=ready(TileBytes::fetch(&files,&map,TileId(2,1))).unwrap().build_r1(map.clone(),Some(context),None,||false).unwrap();
 let assets=Arc::new(bins::Assets::prepare(Arc::new(sop_world::models::furniture_bins::PreparedBins::prepare().unwrap())).unwrap());
 let mut scene=Scene::new(1,map,assets,Limits{shape_bytes:super::super::R2_SHAPE_BYTES,..Default::default()}).unwrap();
 scene.configure_r2_budget().unwrap();let ticket=Ticket{tile:TileId(2,1),generation:1};scene.expect(1,ticket).unwrap();
 scene.install(1,ticket,Cooked::prepare(tile.physics.as_ref().unwrap().as_ref().unwrap(),CookLimits::default(),||false).unwrap()).unwrap();
 let mut car=Car::new(1.,-179.,std::f64::consts::FRAC_PI_2);car.vy=30.;car.w=2.;let mut support=Support::default();support.track(&*tile.world,car.x,car.y);
 let input=Inputs::default();let matrix=pose(&car,&support,&tile.world);scene.prepare_r2(1,&car,matrix,&input).unwrap();
 assert!(scene.sealed_placement((1,1)).is_err(),"no invented solve stamp before actual step");
 scene.run_r2(1,&mut car,None,&input,Default::default()).unwrap();let stamp=scene.r2_contacts_stamp().unwrap();assert_eq!(stamp,(1,1));assert!(scene.r2_pending_contacts());
 let matrix=pose(&car,&support,&tile.world);assert_eq!(scene.car_placement_clear(1,&car,matrix),Err(Error::ForeignSource));
 let next=Car::new(car.x+car.h.cos()*(car.dimensions().length+0.4),car.y+car.h.sin()*(car.dimensions().length+0.4),car.h);
 let mut next_support=Support::default();next_support.track(&*tile.world,next.x,next.y);let next_matrix=pose(&next,&next_support,&tile.world);
 let mut random=sop_core::random::SessionRandom::default();
 let (empty,_paint)=sop_core::mission_car::place(FourWheelClass::Hatch,[2.7,-184.],None,&*tile.world,&mut ||random.draw(),&mut |_,_|Ok(false),&mut |candidate|{let mut support=Support::default();support.track(&*tile.world,candidate.x,candidate.y);let matrix=pose(candidate,&support,&tile.world);scene.sealed_placement(stamp).unwrap().clear(candidate,matrix).map_err(|_|sop_core::taxi_mission::Error::Invalid("actual sealed candidate query"))}).unwrap().expect("actual Source search finds clear supported Home candidate");
 let mut empty_support=Support::default();empty_support.track(&*tile.world,empty.x,empty.y);let empty_matrix=pose(&empty,&empty_support,&tile.world);eprintln!("actual Source clear Home placement {:?}, draws={}",[empty.x,empty.y,empty.h],random.draws());
 let before=(scene.steps(),scene.backend.world.bodies.len(),scene.backend.world.colliders.len(),scene.r2_status(),car.external_motion,car.origin,car.axes);
 for _ in 0..3 {
    let query=scene.sealed_placement(stamp).unwrap();
    assert!(query.region([[-5.,-190.],[10.,-170.]]).is_ok());
    assert!(!query.clear(&car,matrix).unwrap(),"actual occupied same chassis");
    assert!(!query.clear(&next,next_matrix).unwrap(),"actual linear/angular peer sweep protects first displacement");
    assert!(query.clear(&empty,empty_matrix).unwrap(),"genuine separated Home position");
    assert!(!query.car_peer_clear(&car,matrix,&car,matrix).unwrap(),"borrowed actual same chassis remains occupied");
    assert!(!query.car_peer_clear(&next,next_matrix,&car,matrix).unwrap(),"borrowed actual full linear/angular sweep matches Scene peer policy");
    assert!(query.car_peer_clear(&empty,empty_matrix,&car,matrix).unwrap(),"real separated Source constructor remains clear of the actual peer");
    assert!(matches!(query.region([[-130.,-180.],[-126.,-176.]]),Err(Error::Support(_))));
 }
 assert_eq!((scene.steps(),scene.backend.world.bodies.len(),scene.backend.world.colliders.len(),scene.r2_status(),car.external_motion,car.origin,car.axes),before);
 assert!(scene.sealed_placement((2,1)).is_err());assert!(scene.sealed_placement((1,2)).is_err());
 scene.take_r2_prop_impacts(1).unwrap();scene.take_r2_npc_prop_impacts(1).unwrap();scene.acknowledge_r2(1).unwrap();assert!(!scene.r2_pending_contacts());
 assert!(scene.sealed_placement(stamp).is_err(),"acknowledged receipt cannot authorize a Source callback");
 assert!(scene.car_placement_clear(1,&next,next_matrix).unwrap(),"ordinary query retains exact current geometry semantics");
 let matrix=pose(&car,&support,&tile.world);scene.prepare_r2(1,&car,matrix,&input).unwrap();scene.run_r2(1,&mut car,None,&input,Default::default()).unwrap();assert!(scene.sealed_placement(stamp).is_err());assert!(scene.sealed_placement((1,2)).is_ok());
 scene.take_r2_prop_impacts(1).unwrap();scene.take_r2_npc_prop_impacts(1).unwrap();scene.acknowledge_r2(1).unwrap();
 eprintln!("actual Home Source2_1 geometry; occupied/clear/swept +3read-only queries +epoch/sequence/ack reuse rejection PASS");
}

#[test]
fn actual_r225_refuse_birth_region_needs_new_source_during_same_sealed_step(){
 let public=std::env::var_os("SOP_NATIVE_PUBLIC").map(std::path::PathBuf::from).unwrap_or_else(||std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../public"));
 let files=Files(public.join("data/praha_now"));let map=Arc::new(MapIndex::decode(&ready(files.read("index.json")).unwrap()).unwrap());
 let context=Arc::new(ready(sop_world::tile_sources::TileSources::fetch(&files)).unwrap());
 let tiles=[TileId(52,61),TileId(52,60),TileId(52,59)];let mut worlds=Vec::new();
 for tile in tiles {worlds.push(ready(TileBytes::fetch(&files,&map,tile)).unwrap().with_ground_work(sop_world::ground_work::Profile::NativeFullCityCache49).with_source_ground().build_r1(map.clone(),Some(context.clone()),None,||false).unwrap());}
 let assets=Arc::new(bins::Assets::prepare(Arc::new(sop_world::models::furniture_bins::PreparedBins::prepare().unwrap())).unwrap());
 let limits=Limits{chunks:49,props:super::super::NATIVE_R2_PROP_CAPACITY,shape_bytes:super::super::NATIVE_R2_SHAPE_BYTES,..Default::default()};
 let mut scene=Scene::new_with_memory_profile(2,map,assets,limits,super::super::SceneMemoryProfile::NativeFullCityCache49).unwrap();scene.configure_r2_budget().unwrap();
 for i in 0..2 {let ticket=Ticket{tile:tiles[i],generation:1};scene.expect(2,ticket).unwrap();scene.install(2,ticket,Cooked::prepare(worlds[i].physics.as_ref().unwrap().as_ref().unwrap(),CookLimits::default(),||false).unwrap()).unwrap();}
 let mut car=Car::new(-4198.7807628849705,2246.692694554898,-1.5352215425071594);let mut support=Support::default();support.track(&*worlds[0].world,car.x,car.y);let input=Inputs::default();
 scene.prepare_r2(2,&car,pose(&car,&support,&worlds[0].world),&input).unwrap();scene.run_r2(2,&mut car,None,&input,Default::default()).unwrap();let scope=scene.r2_contacts_stamp().unwrap();assert_eq!(scope,(2,1));
 assert!(!scene.r2_acknowledged(2).unwrap(),"real pending Refuse Source still owns contact completion");assert!(scene.r2_acknowledged(3).is_err());
 let bounds=[[-4253.332641276197,1914.9995220679725],[-4237.332641276197,1930.9995220679725]];
 assert_eq!(scene.sealed_placement(scope).unwrap().region(bounds),Err(Error::Support(tiles[2])),"captured unpublished Refuse34:g2 requires its genuine52_59 collider, not more waiting on ready GPU pages");
 let before=(scene.steps(),scene.r2_status()["body_handle"].clone(),car.origin,car.axes,car.external_motion);
 assert!(scene.r2_additive_source_current(scope,tiles[2]).unwrap());assert!(scene.r2_additive_source_current((2,2),tiles[2]).is_err());assert!(scene.r2_additive_source_current((3,1),tiles[2]).is_err());assert!(!scene.r2_additive_source_current(scope,tiles[0]).unwrap());
 let ticket=Ticket{tile:tiles[2],generation:1};scene.expect(2,ticket).unwrap();let cooked=Cooked::prepare(worlds[2].physics.as_ref().unwrap().as_ref().unwrap(),CookLimits::default(),||false).unwrap();
 drop(scene.prepare_install(2,ticket,cooked).unwrap());assert!(matches!(scene.sealed_placement(scope).unwrap().region(bounds),Err(Error::Support(_))),"cancelled cook cannot fabricate the required Scene source");
 let cooked=Cooked::prepare(worlds[2].physics.as_ref().unwrap().as_ref().unwrap(),CookLimits::default(),||false).unwrap();scene.prepare_install(2,ticket,cooked).unwrap().publish();
 assert!(scene.sealed_placement(scope).unwrap().region(bounds).is_ok());assert_eq!(scene.r2_contacts_stamp().unwrap(),scope);assert!(scene.r2_pending_contacts());
 assert_eq!((scene.steps(),scene.r2_status()["body_handle"].clone(),car.origin,car.axes,car.external_motion),before,"fresh Source publication preserves the real solve/body/readback");
 scene.take_r2_prop_impacts(2).unwrap();scene.take_r2_npc_prop_impacts(2).unwrap();scene.acknowledge_r2(2).unwrap();assert!(scene.sealed_placement(scope).is_err());
 assert!(scene.r2_acknowledged(2).unwrap());assert_eq!(scene.r2_contacts_stamp().unwrap(),scope,"completed Source tail keeps actual physical frame, not a next-step clock");assert_ne!(scene.r2_contacts_stamp().unwrap(),(2,2));
 assert!(scene.status().owned_bytes<super::super::R2_OWNER_RECORD_BYTES);assert!(scene.status().shape_reservation_bytes<=scene.status().shape_limit_bytes);
 eprintln!("actual R225 Refuse query52_59+52_60: missing->cancel still missing->real cooked publication ready under same(2,1), oldbody/Source readback/ACK strict");
}

// Extends the existing authenticated Home case; no second map/reference corpus.
fn real_home_parked_handback(scene:&mut Scene,tile:&sop_world::tile_job::PreparedTile,trees:&Arc<sop_world::models::standing_trees::PreparedTrees>){
    use sop_core::traffic::ParkedCar;
    let world=&tile.world;
    let budget=GraphBudget::new(Default::default());let ids=CityIds::new_with_parked_pool(&budget,1024,2416,1).unwrap();let pool=ids.parked_pool().unwrap();
    let (profile,paint)=sop_core::traffic::source_constructor_profile(FourWheelClass::Hatch,&mut||0.5).unwrap();
    let car=Car::from_profile(profile,2.7,-184.,std::f64::consts::FRAC_PI_2).unwrap();let mut support=Support::default();support.track(&**world,car.x,car.y);
    let authored=[car.x,car.y];let mut capacity=pool.reserve_capacity(1).unwrap();let parked=ParkedCar::from_prepared(&pool,&mut capacity,car,support,paint).unwrap();let id=parked.id();assert!(id.slot()>=3440);
    let proof=parked.prepare_activation(&budget).unwrap();let mut vehicle=match parked.activate(proof){Ok(v)=>v,Err(_)=>panic!("actual parked activation")};assert_eq!(vehicle.source_parked_handback(),None);
    let input=Inputs::default();scene.configure_r2_budget().unwrap();let intent=Some(driver::Intent::Parked);
    for i in 0..12{
        let matrix=pose(&vehicle.car,&vehicle.support,world);
        let mut prepared=super::super::ridden::empty_prepared();prepared[0]=Some(super::super::ridden::Prepared{vehicle:&vehicle,matrix,intent});
        scene.set_r2_ridden_footprints(&prepared).unwrap();scene.prepare_r2_support_original(None,None).unwrap();
        assert_eq!(scene.prepare_r2_trunks_original(1,Some(trees),None,&input,None,&prepared).unwrap(),None);
        scene.prepare_r2_original(1,None,&input).unwrap();scene.prepare_r2_ridden(1,&prepared,&[]).unwrap();drop(prepared);
        if i==1{let h=scene.r2.as_ref().unwrap().riders.slots.iter().flatten().find(|r|r.id==id).unwrap().bike.body();scene.backend.world.bodies[h].apply_impulse(Vector::new(700.,0.,0.),true);}
        let mut actors=super::super::ridden::empty_inputs();actors[0]=Some(super::super::ridden::Input{vehicle:&mut vehicle,matrix,intent});
        scene.run_r2_without_original(1,None,&input,Default::default(),&mut actors).unwrap();drop(actors);
        assert!(!scene.parked_handback_ready(1,&vehicle).unwrap(),"unacknowledged contact phase cannot retire a chassis");
        scene.take_r2_prop_impacts(1).unwrap();scene.take_r2_npc_prop_impacts(1).unwrap();scene.acknowledge_r2(1).unwrap();
        vehicle.support.track(&**world,vehicle.car.x,vehicle.car.y);
    }
    assert!((vehicle.car.x-authored[0]).hypot(vehicle.car.y-authored[1])>0.01,"same actual Rapier chassis must move before handback");
    let r=scene.r2.as_mut().unwrap().riders.slots.iter_mut().flatten().find(|r|r.id==id).unwrap();let old=r.bike.body();
    // Explicit controller lifecycle fixture: settle this real same-body readback,
    // rather than pretend that authored coordinates are a solved sleeping state.
    scene.backend.world.bodies[old].sleep();r.bike.refresh_source_effect(&scene.backend,1,&mut vehicle.car).unwrap();
    let retained=(vehicle.car.origin,vehicle.car.axes,vehicle.car.external_motion,vehicle.car.damage);
    assert!(scene.parked_handback_ready(1,&vehicle).unwrap());assert!(scene.parked_handback_ready(2,&vehicle).is_err());
    let count=scene.backend.world.bodies.len();let witness=scene.handback_r2_parked(1,&vehicle).unwrap();assert_eq!(witness.id(),id);assert!(!scene.backend.world.bodies.contains(old));assert_eq!(scene.backend.world.bodies.len()+1,count);
    assert!(!scene.parked_handback_ready(1,&vehicle).unwrap());
    let parked=match ParkedCar::restore_settled(vehicle,&pool,witness.epoch(),witness.sequence()){Ok(v)=>v,Err(_)=>panic!("checked same-lease return")};assert_eq!((parked.car().origin,parked.car().axes,parked.car().external_motion,parked.car().damage),retained);assert!(ids.is_live(id));
    let proof=parked.prepare_activation(&budget).unwrap();let mut vehicle=match parked.activate(proof){Ok(v)=>v,Err(_)=>panic!("same parked lease reactivation")};
    let handback_stamp=Some((witness.epoch(),witness.sequence()));assert_eq!(vehicle.source_parked_handback(),handback_stamp);
    let matrix=pose(&vehicle.car,&vehicle.support,world);let mut prepared=super::super::ridden::empty_prepared();prepared[0]=Some(super::super::ridden::Prepared{vehicle:&vehicle,matrix,intent});
    scene.set_r2_ridden_footprints(&prepared).unwrap();scene.prepare_r2_original(1,None,&input).unwrap();scene.prepare_r2_ridden(1,&prepared,&[]).unwrap();drop(prepared);
    assert_eq!(scene.backend.world.bodies.len(),count);assert_eq!((vehicle.car.origin,vehicle.car.axes,vehicle.car.external_motion,vehicle.car.damage),retained);
    let new=scene.r2.as_ref().unwrap().riders.slots.iter().flatten().find(|r|r.id==id).unwrap().bike.body();assert_ne!(old,new);assert!(scene.backend.world.bodies[new].is_sleeping());assert_eq!(scene.r2_ridden_ids().collect::<Vec<_>>(),[id]);
    // The genuine reinstalled body must publish before a semantic stop can use it.
    let mut actors=super::super::ridden::empty_inputs();actors[0]=Some(super::super::ridden::Input{vehicle:&mut vehicle,matrix,intent});
    scene.run_r2_without_original(1,None,&input,Default::default(),&mut actors).unwrap();drop(actors);
    assert_eq!(vehicle.source_parked_handback(),handback_stamp,"actual current readback must retain the completed lease handback diagnostic");
    assert!(!scene.external_stop_epoch_ready(1).unwrap());
    scene.take_r2_prop_impacts(1).unwrap();scene.take_r2_npc_prop_impacts(1).unwrap();scene.acknowledge_r2(1).unwrap();
    assert!(scene.external_car_stop_ready(1,Some(id),&vehicle.car).unwrap());
    let stopped_state=(vehicle.car.origin,vehicle.car.axes,vehicle.car.external_motion,vehicle.car.damage);
    let source_save=serde_json::to_value(&vehicle.car).unwrap();
    let stop=vehicle.car.prepare_external_stop(&budget,Some(id),1,2,scene.external_car_stop_reference(1,Some(id),&vehicle.car).unwrap()).unwrap();vehicle.car.apply_external_stop(stop,Some(id),1,2).unwrap();
    assert_eq!(serde_json::to_value(&vehicle.car).unwrap(),source_save,"stopped runtime provenance changed Source serialization");
    let cloned_historical=vehicle.car.clone();assert!(cloned_historical.stopped_external_matches(Some(id),2));assert!(!cloned_historical.stopped_external_matches(Some(id),1));
    assert_eq!((vehicle.car.origin,vehicle.car.axes,vehicle.car.external_motion,vehicle.car.damage),stopped_state);
    scene.retire_r2_car(1,Some(id)).unwrap();
    let mut next=Scene::new(2,scene.map.clone(),scene.assets.clone(),Limits{shape_bytes:63*1024*1024,..Default::default()}).unwrap();
    next.configure_r2_budget().unwrap();let ticket=Ticket{tile:TileId(2,1),generation:1};next.expect(2,ticket).unwrap();
    next.install(2,ticket,Cooked::prepare(tile.physics.as_ref().unwrap().as_ref().unwrap(),CookLimits::default(),||false).unwrap()).unwrap();
    let matrix=pose(&vehicle.car,&vehicle.support,world);let mut prepared=super::super::ridden::empty_prepared();prepared[0]=Some(super::super::ridden::Prepared{vehicle:&vehicle,matrix,intent});
    next.set_r2_ridden_footprints(&prepared).unwrap();next.prepare_r2_support_original(None,None).unwrap();assert_eq!(next.prepare_r2_trunks_original(2,Some(trees),None,&input,None,&prepared).unwrap(),None);
    next.prepare_r2_original(2,None,&input).unwrap();next.prepare_r2_ridden(2,&prepared,&[]).unwrap();drop(prepared);
    assert!(!cloned_historical.stopped_external_matches(Some(id),2),"shared claim forbids a second body from an ordinary Car clone");
    let mut actors=super::super::ridden::empty_inputs();actors[0]=Some(super::super::ridden::Input{vehicle:&mut vehicle,matrix,intent});next.run_r2_without_original(2,None,&input,Default::default(),&mut actors).unwrap();drop(actors);
    assert!(!vehicle.car.requires_external_import());assert_eq!(vehicle.car.external_motion.unwrap().owner,2);assert_eq!(next.r2_ridden_ids().collect::<Vec<_>>(),[id]);
    next.take_r2_prop_impacts(2).unwrap();next.take_r2_npc_prop_impacts(2).unwrap();next.acknowledge_r2(2).unwrap();next.retire_r2_car(2,Some(id)).unwrap();
    let fresh=std::mem::replace(&mut vehicle.car,cloned_historical);let before=next.backend.world.bodies.len();let matrix=pose(&vehicle.car,&vehicle.support,world);
    let mut prepared=super::super::ridden::empty_prepared();prepared[0]=Some(super::super::ridden::Prepared{vehicle:&vehicle,matrix,intent});assert!(next.prepare_r2_ridden(2,&prepared,&[]).is_err());drop(prepared);assert_eq!(next.backend.world.bodies.len(),before);
    vehicle.car=fresh;drop(vehicle);assert!(!ids.is_live(id));
}

#[test]
fn actual_parked_source_retirement_refresh_keeps_survivor_support(){
    use sop_core::traffic::ParkedCar;
    let files=Files::ujezd();
    let map=Arc::new(MapIndex::decode(&ready(files.read("index.json")).unwrap()).unwrap());
    let context=Arc::new(ready(sop_world::tile_sources::TileSources::fetch(&files)).unwrap());
    let old_id=TileId(2,1);let new_id=TileId(3,1);
    let mut worlds=Vec::new();for id in [old_id,new_id]{worlds.push(ready(TileBytes::fetch(&files,&map,id)).unwrap().build_r1(map.clone(),Some(context.clone()),None,||false).unwrap());}
    let assets=Arc::new(bins::Assets::prepare(Arc::new(sop_world::models::furniture_bins::PreparedBins::prepare().unwrap())).unwrap());
    let mut scene=Scene::new(3,map.clone(),assets,Limits{shape_bytes:super::super::R2_SHAPE_BYTES,..Default::default()}).unwrap();scene.configure_r2_budget().unwrap();
    for (id,tile) in [old_id,new_id].into_iter().zip(&worlds){let ticket=Ticket{tile:id,generation:1};scene.expect(3,ticket).unwrap();scene.install(3,ticket,Cooked::prepare(tile.physics.as_ref().unwrap().as_ref().unwrap(),CookLimits::default(),||false).unwrap()).unwrap();}
    let budget=GraphBudget::new(Default::default());let ids=CityIds::new_with_parked_pool(&budget,4,1,2).unwrap();let pool=ids.parked_pool().unwrap();let mut room=pool.reserve_capacity(2).unwrap();let mut cars=Vec::new();
    for (at,w) in [([1.,-179.],&worlds[0].world),([200.,-179.],&worlds[1].world)]{
        let car=Car::new(at[0],at[1],std::f64::consts::FRAC_PI_2);let mut support=Support::default();support.track(&**w,car.x,car.y);
        let mut parked=ParkedCar::from_prepared(&pool,&mut room,car,support,"#123456").unwrap();parked.publish_source_loose().unwrap();let proof=parked.prepare_activation(&budget).unwrap();cars.push(parked.activate(proof).ok().unwrap());
    }
    let input=Inputs::default();let matrices=[pose(&cars[0].car,&cars[0].support,&worlds[0].world),pose(&cars[1].car,&cars[1].support,&worlds[1].world)];
    let mut prepared=super::super::ridden::empty_prepared();for i in 0..2{prepared[i]=Some(super::super::ridden::Prepared{vehicle:&cars[i],matrix:matrices[i],intent:Some(driver::Intent::Parked)});}
    scene.set_r2_ridden_footprints(&prepared).unwrap();scene.prepare_r2_support_original(None,None).unwrap();scene.prepare_r2_original(3,None,&input).unwrap();scene.prepare_r2_ridden(3,&prepared,&[]).unwrap();drop(prepared);
    let mut moving=super::super::ridden::empty_inputs();let (a,b)=cars.split_at_mut(1);moving[0]=Some(super::super::ridden::Input{vehicle:&mut a[0],matrix:matrices[0],intent:Some(driver::Intent::Parked)});moving[1]=Some(super::super::ridden::Input{vehicle:&mut b[0],matrix:matrices[1],intent:Some(driver::Intent::Parked)});
    scene.run_r2_without_original(3,None,&input,Default::default(),&mut moving).unwrap();drop(moving);
    assert!(scene.refresh_source_retirement_support(3).is_err(),"unacknowledged solve cannot retire support");
    // R194: a Police Source tail needs a NEW required query tile while this
    // very solved step remains pending. Adding it must not retire/replace any
    // collider or acknowledge the existing actor/contact owners.
    let scope=scene.r2_contacts_stamp().unwrap();let extra_id=TileId(2,2);
    assert!(scene.r2_additive_source_current(scope,extra_id).unwrap());
    assert!(!scene.r2_additive_source_current(scope,old_id).unwrap());
    assert!(scene.r2_additive_source_current((scope.0+1,scope.1),extra_id).is_err());
    assert!(scene.r2_additive_source_current((scope.0,scope.1+1),extra_id).is_err());
    let extra=ready(TileBytes::fetch(&files,&map,extra_id)).unwrap().build_r1(map.clone(),Some(context.clone()),None,||false).unwrap();
    let extra_ticket=Ticket{tile:extra_id,generation:1};scene.expect(3,extra_ticket).unwrap();
    let cooked=Cooked::prepare(extra.physics.as_ref().unwrap().as_ref().unwrap(),CookLimits::default(),||false).unwrap();
    let limits=scene.limits.shape_bytes;scene.limits.shape_bytes=scene.status().shape_reservation_bytes;
    assert_eq!(scene.can_install(3,extra_ticket,&cooked),Err(Error::Limit));scene.limits.shape_bytes=limits;
    let prior=scene.tickets().collect::<Vec<_>>();let handles=cars.iter().map(|c|scene.r2.as_ref().unwrap().riders.slots.iter().flatten().find(|r|r.id==c.id()).unwrap().bike.body()).collect::<Vec<_>>();
    scene.prepare_install(3,extra_ticket,cooked).unwrap().publish();
    assert!(scene.r2_pending_contacts());assert_eq!(scene.r2_contacts_stamp().unwrap(),scope);assert_eq!(scene.steps(),1);
    for ticket in prior{assert!(scene.tickets().any(|t|t==ticket));}
    for (c,handle)in cars.iter().zip(handles){assert_eq!(scene.r2.as_ref().unwrap().riders.slots.iter().flatten().find(|r|r.id==c.id()).unwrap().bike.body(),handle);}
    assert!(!scene.r2_additive_source_current(scope,extra_id).unwrap(),"new source cannot be replaced under pending contacts");
    scene.take_r2_prop_impacts(3).unwrap();scene.take_r2_npc_prop_impacts(3).unwrap();scene.acknowledge_r2(3).unwrap();
    let survivor=cars[1].id();let body=scene.r2.as_ref().unwrap().riders.slots.iter().flatten().find(|r|r.id==survivor).unwrap().bike.body();scene.backend.world.bodies[body].sleep();
    assert!(scene.support_demands().any(|d|d.tile==old_id));assert!(scene.support_demands().any(|d|d.tile==new_id));
    assert!(scene.retire(3,Ticket{tile:old_id,generation:1}).is_err());
    let wrong=CityIds::new_with_parked_pool(&budget,4,1,2).unwrap();assert!(scene.source_parked_retirement_ready(3,&map,&wrong,&cars[0]).is_err());assert!(scene.source_parked_retirement_ready(4,&map,&ids,&cars[0]).is_err());
    let old=cars[0].id();scene.retire_source_parked_car(3,&map,&ids,&cars[0]).unwrap();scene.refresh_source_retirement_support(3).unwrap();
    assert!(!scene.r2_ridden_ids().any(|id|id==old));assert!(scene.r2_ridden_ids().any(|id|id==survivor));assert!(scene.backend.world.bodies[body].is_sleeping());
    assert!(!scene.support_demands().any(|d|d.tile==old_id));assert!(scene.support_demands().any(|d|d.tile==new_id));
    scene.retire(3,Ticket{tile:old_id,generation:1}).unwrap();assert_eq!(scene.retire(3,Ticket{tile:new_id,generation:1}),Err(Error::Pinned(new_id)));assert_eq!(scene.steps(),1);
}
