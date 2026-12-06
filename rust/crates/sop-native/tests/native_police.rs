//! CPU carrier for actual police owners/assets. No device/game acceptance.
#[allow(dead_code)]
#[path="../src/native_avatar_donor_data.rs"]
mod native_avatar_donor_data;
#[path="../src/native_avatar_roles.rs"]
mod native_avatar_roles;
#[path="../src/native_car_environment.rs"]
pub mod native_car_environment;
#[allow(dead_code)]
#[path="../src/native_crowd_view.rs"]
mod native_crowd_view;
#[allow(dead_code)]
#[path="../src/native_inspector_view.rs"]
mod native_inspector_view;
#[allow(dead_code)]
#[path = "../src/native_crowd.rs"]
mod native_crowd;
#[allow(dead_code)]
#[path = "../src/native_motion.rs"]
mod native_motion;
#[allow(dead_code)]
#[path = "../src/native_police.rs"]
mod native_police;
#[allow(dead_code)]
#[path = "../src/native_police_assets.rs"]
mod native_police_assets;
#[allow(dead_code)]
#[path = "../src/native_police_routes.rs"]
mod native_police_routes;
#[allow(dead_code)]
#[path = "../src/native_traffic.rs"]
mod native_traffic;
#[allow(dead_code)]
#[path = "../src/navigation.rs"]
mod navigation;

#[allow(dead_code)]
#[path = "../src/native_funicular_passenger.rs"]
mod native_funicular_passenger;
#[allow(dead_code)]
#[path = "../src/native_person_contacts.rs"]
mod native_person_contacts;

#[allow(dead_code)]
#[path = "../src/assets.rs"]
mod assets;
#[allow(dead_code)]
#[path = "../src/native_footfall.rs"]
mod native_footfall;
#[allow(dead_code)]
#[path = "../src/native_onfoot_arrival.rs"]
mod native_onfoot_arrival;
#[allow(dead_code)]
#[path = "../src/native_player_vehicle.rs"]
mod native_player_vehicle;

#[allow(dead_code)]
#[path = "../src/native_police_view.rs"]
mod native_police_view;

#[allow(dead_code)]
#[path = "../src/native_police_metadata.rs"]
mod native_police_metadata;

#[allow(dead_code)]
#[path = "../src/native_mission_route.rs"]
mod native_mission_route;

#[test]
fn inspector_canonical_picture_keeps_full_identity_look_and_retained_owner(){
 use std::sync::Arc;
 use sop_core::{city_identity::CityIds,network::{GraphBudget,GraphLimits},player::AnimationState,presentation::Transform,Camera};
 use native_inspector_view::{View,Person};
 let runtime=tokio::runtime::Runtime::new().unwrap();
 let assets=assets::Assets::new(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../public").to_str().unwrap()).unwrap();
 let source=runtime.block_on(native_crowd_view::prepare(&assets)).unwrap();
 let budget=GraphBudget::new(Default::default());let ids=CityIds::new(&budget,3).unwrap();
 let civilian=ids.allocate().unwrap();let rider=ids.allocate().unwrap();let inspector=ids.allocate().unwrap();
 let before=budget.usage().bytes;let mut view=View::prepare(source.clone(),&budget).unwrap();assert!(view.owns(&source));
 assert_eq!(budget.usage().bytes-before,view.status()["cpu_bytes"].as_u64().unwrap()as usize);
 let look=sop_core::crowd::Look{hex:[0xc08eaa,0x2326ae,0xd4a683,0xb9bba6],sleeves:true};
 let person=Person{id:inspector.id(),look,animation:AnimationState::default(),transform:Transform{origin:[10.,20.,3.],axes:[[1.,0.,0.],[0.,1.,0.],[0.,0.,1.]]}};
 let camera=Camera{eye:[8.,4.7,-20.],target:[10.,4.7,-20.],up:[0.,1.,0.],fov:55.,near:0.055};
 view.update(Some(person),camera,1./60.,true,true).unwrap();
 let packet=view.instance().unwrap();assert_eq!(packet.id,inspector.id());assert!(packet.packet.owns(&source.source));
 let expected=source.wardrobe.wear(3).unwrap();assert_eq!(packet.packet.uniform().body.dye.top,expected.top);assert_eq!(packet.packet.uniform().body.dye.bottom,expected.bottom);
 let bytes=packet.packet.bytes().to_vec();let state=view.status();assert_eq!(state["outfit"],3);assert_eq!(state["look"],serde_json::to_value(look).unwrap());
 view.update(Some(person),camera,0.,true,true).unwrap();assert_eq!(view.instance().unwrap().packet.bytes(),bytes);
 let mut wrong=person;wrong.look.hex[0]^=1;assert!(view.update(Some(wrong),camera,0.,true,true).is_err());assert_eq!(view.status(),state);
 view.update(Some(person),camera,0.,false,false).unwrap();assert!(view.instance().is_none());
 view.update(Some(person),camera,0.,true,true).unwrap();assert_eq!(view.instance().unwrap().id,inspector.id());
 let foreign=runtime.block_on(native_crowd_view::prepare(&assets)).unwrap();assert!(!Arc::ptr_eq(&source,&foreign));assert!(!view.owns(&foreign));
 view.update(None,camera,0.,true,true).unwrap();assert!(view.instance().is_none());assert!(ids.is_live(civilian.id())&&ids.is_live(rider.id())&&ids.is_live(inspector.id()));
 drop(view);assert_eq!(budget.usage().bytes,before);
 let blocked=GraphBudget::new(GraphLimits{bytes:1,..Default::default()});assert!(View::prepare(source,&blocked).is_err());assert_eq!(blocked.usage().bytes,0);
}

#[cfg(feature="rapier-physics")]
#[test]
fn actual_officer_skin_bounds_reuse_the_same_source_pose() {
    let runtime = tokio::runtime::Runtime::new().unwrap();
    let input = assets::Assets::new(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../../public")
            .to_str()
            .unwrap(),
    )
    .unwrap();
    let prepared = runtime
        .block_on(native_police_assets::Assets::prepare(&input))
        .unwrap();
    let gpu = sop_render::city_avatars::police_people_pair_gpu_bytes(
        prepared.roles(),
        &wgpu::Limits::default(),
    )
    .unwrap();
    let coordinators = prepared
        .roles()
        .iter()
        .map(|role| sop_render::city_avatars::police_people_cpu_capacity_bytes(role))
        .sum::<usize>();
    assert!(
        prepared.retained_bytes() + coordinators <= native_police_assets::Assets::staging_bound()
    );
    eprintln!(
        "complete actual police donors CPU={} GPU-coordinator-bound={coordinators} GPU-buffers={} GPU-textures={} sequential-upload-overlap={}",
        prepared.retained_bytes(),
        gpu.buffers,
        gpu.textures,
        std::mem::size_of::<sop_world::models::avatar::AvatarUniform>()
    );
    for (member, vertices) in [2285, 3295].into_iter().enumerate() {
        let role = prepared.role(member);
        let controller = role.civilian_controller(1, 0).unwrap();
        assert!(
            prepared.role(1 - member).pose(&controller).is_err(),
            "foreign role controller accepted"
        );
        let mut cache = None;
        let bounds = native_police::r2_bounds::bounds(&mut cache, role, &controller).unwrap();
        assert_eq!(
            cache.as_ref().unwrap().vertices,
            vertices,
            "actual Source uniform geometry changed"
        );
        assert!(bounds[1][1] - bounds[0][1] > 1. && bounds[1][1] - bounds[0][1] < 3.);
        assert_eq!(
            native_police::r2_bounds::bounds(&mut cache, role, &controller).unwrap(),
            bounds
        );
        assert_eq!(
            cache.as_ref().unwrap().scans,
            1,
            "unchanged retained palette must not reskin"
        );
        eprintln!(
            "actual police ordinal donor{member}: choice={} retained={} vertices={vertices}",
            role.source.choice.id(),
            role.retained_bytes()
        );
    }
}
#[allow(dead_code)]
#[path="../src/native_medical_assets.rs"]
mod native_medical_assets;

#[allow(dead_code)]
#[path="../src/native_medical_pose.rs"]
mod native_medical_pose;

#[allow(dead_code)]
#[path="../src/native_medical_people.rs"]
mod native_medical_people;

#[allow(dead_code)]
#[path="../src/native_medical.rs"]
mod native_medical;

#[allow(dead_code)]
#[path="../src/native_medical_view.rs"]
mod native_medical_view;

#[test]
fn actual_source_medic_members_have_distinct_roles_and_bounded_resources(){
    use std::sync::atomic::AtomicBool;
    let runtime=tokio::runtime::Runtime::new().unwrap();
    let input=assets::Assets::new(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../public").to_str().unwrap()).unwrap();
    let prepared=runtime.block_on(native_medical_assets::Assets::prepare(&input,&AtomicBool::new(false))).unwrap();
    assert_eq!(prepared.medics[0].source.choice.id(),"male-adult-10");
    assert_eq!(prepared.medics[1].source.choice.id(),"female-adult-05");
    assert!(!prepared.medics[0].source.owns(&prepared.medics[1].source.identity()));
    assert_eq!(native_medical_assets::Assets::staging_bound(),208*1024*1024);
    let retained=prepared.retained_bytes();
    assert!(retained<=16*1024*1024+2*sop_world::models::avatar::MAX_FOREGROUND_AVATAR_CPU_BYTES);
    let gpu_extra=if retained+sop_render::ambulance_service::PREPARATION_CPU_BYTES>native_medical_assets::Assets::staging_bound(){sop_render::ambulance_service::PREPARATION_CPU_BYTES}else{0};
    let mut gpu=0;
    for (member,role) in prepared.medics.iter().enumerate(){
        let bytes=sop_render::city_avatars::medical_people_gpu_bytes(role,&wgpu::Limits::default(),1024).unwrap();
        gpu+=bytes.total();
        eprintln!("actual member{member} {} vertices={} retained={} GPU_buffers={} GPU_textures={}",role.source.choice.id(),role.source.vertices.len(),role.retained_bytes(),bytes.buffers,bytes.textures);
    }
    eprintln!("actual medic pair assets={retained} GPU_roles={gpu} worker={} GPU_phase={} conditional_extra={gpu_extra}; owner={} scratch={}",native_medical_assets::Assets::staging_bound(),sop_render::ambulance_service::PREPARATION_CPU_BYTES,std::mem::size_of::<native_medical::State>(),std::mem::size_of::<native_medical_pose::Scratch>());
    #[cfg(feature="rapier-physics")]
    eprintln!("actual Rapier medical phase={}",std::mem::size_of::<native_crowd::rigid_contacts::Frame<16>>());
}

// The real aggregate responder adapter now includes Fire and shares the same
// packet scratch. Compile those actual owners here, without the application.
#[allow(dead_code)]
#[path="../src/native_fire.rs"]
mod native_fire;
#[allow(dead_code)]
#[path="../src/native_fire_assets.rs"]
mod native_fire_assets;
#[allow(dead_code)]
#[path="../src/native_fire_people.rs"]
mod native_fire_people;
#[allow(dead_code)]
#[path="../src/native_fire_pose.rs"]
mod native_fire_pose;
#[allow(dead_code)]
#[path="../src/native_fires.rs"]
mod native_fires;
#[allow(dead_code)]
#[path="../src/native_service_packets.rs"]
mod native_service_packets;
