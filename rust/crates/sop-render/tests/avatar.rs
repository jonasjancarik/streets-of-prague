//! CPU-only GPU admission/layout/source-state checks. Never requests an adapter.
use sop_render::avatar::{MaterialUniform, sampler, validate_source, vertex_layouts};
use sop_world::models::avatar::{AvatarAppearance, AvatarChoice, PreparedAvatar};
#[allow(dead_code,reason="Exercise the actual independently owned Inspector picture without a device")]
#[path="../../sop-native/src/native_inspector_view.rs"]
mod inspector_view;
#[allow(dead_code,reason="Exercise the actual retained browser frame and nominal presentation drain")]
#[path="../../sop-web/src/host/frame.rs"]
mod browser_host_frame;
fn prepared() -> PreparedAvatar {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../public/rocketbox");
    let read = |n| std::fs::read(root.join(n)).unwrap();
    PreparedAvatar::prepare(
        AvatarChoice::new(0).unwrap(),
        &read("female-adult-01.glb"),
        &read("clips.bin"),
        &read("actions.bin"),
        AvatarAppearance {
            look: None,
            outfit: 0,
        },
    )
    .unwrap()
}
#[test]
fn actual_materials_authored_chains_and_unchanged_streams_fit_native_and_portable_limits() {
    let mut p = prepared();
    let native = validate_source(&p, &wgpu::Limits::default()).unwrap();
    let portable = validate_source(&p, &wgpu::Limits::downlevel_webgl2_defaults()).unwrap();
    assert_eq!(native.total(), portable.total());
    assert_eq!(native.buffers, 306624);
    assert_eq!(native.textures, 19573416);
    assert_eq!(native.total(), 19880040);
    for i in 0..3 {
        let m = MaterialUniform::body(&p, i);
        assert_eq!(m.base, [1.; 4]);
        assert_eq!(m.surface[..2], [1., -1.]);
        assert_eq!(m.surface[3], 0.62_f32);
        assert_eq!(m.flags[3], 0.);
        assert_eq!(m.flags[1], f32::from(i == 0));
        assert_eq!(m.flags[0], f32::from(i < 2));
        assert_eq!(m.surface[2], if i == 2 { 0.5 } else { -1. });
    }
    let s = sampler();
    assert_eq!(s.address_mode_u, wgpu::AddressMode::Repeat);
    assert_eq!(s.address_mode_v, wgpu::AddressMode::Repeat);
    assert_eq!(s.mag_filter, wgpu::FilterMode::Linear);
    assert_eq!(s.min_filter, wgpu::FilterMode::Linear);
    assert_eq!(s.mipmap_filter, wgpu::MipmapFilterMode::Linear);
    assert_eq!(s.anisotropy_clamp, 1);
    let layout = vertex_layouts();
    assert_eq!(layout[0].array_stride, 68);
    assert_eq!(layout[1].array_stride, 12);
    assert_eq!(layout[0].attributes.len(), 5);
    assert_eq!(
        layout[1]
            .attributes
            .iter()
            .map(|a| (a.shader_location, a.offset))
            .collect::<Vec<_>>(),
        vec![(5, 0), (6, 8)]
    );
    for bad in [
        wgpu::Limits {
            max_uniform_buffer_binding_size: 5375,
            ..Default::default()
        },
        wgpu::Limits {
            max_texture_dimension_2d: 512,
            ..Default::default()
        },
        wgpu::Limits {
            max_vertex_attributes: 6,
            ..Default::default()
        },
        wgpu::Limits {
            max_bind_groups: 2,
            ..Default::default()
        },
        wgpu::Limits {
            max_inter_stage_shader_variables: 4,
            ..Default::default()
        },
    ] {
        assert!(validate_source(&p, &bad).is_err());
    }
    p.source.indices[0] = u32::MAX;
    assert!(validate_source(&p, &wgpu::Limits::default()).is_err());
    p.source.indices[0] = 0;
    p.release_upload_pixels();
    assert!(validate_source(&p, &wgpu::Limits::default()).is_err());
}
#[test]
fn all80_shared_pose_material_layouts_and_both_entrypoints_validate_without_gpu() {
    use wgpu::naga::{self, TypeInner};
    let module =
        naga::front::wgsl::parse_str(include_str!("../../../shaders/avatar.wgsl")).unwrap();
    naga::valid::Validator::new(
        naga::valid::ValidationFlags::all(),
        naga::valid::Capabilities::empty(),
    )
    .validate(&module)
    .unwrap();
    for (name, size, offsets) in [
        ("Camera", 80, vec![0, 64]),
        ("Body", 5264, vec![0, 64, 112, 128, 144]),
        ("Pose", 5376, vec![0, 5264, 5328]),
        ("Regions", 384, vec![0, 256, 320, 352, 368]),
        ("Material", 432, vec![0, 384, 400, 416]),
    ] {
        let (_, ty) = module
            .types
            .iter()
            .find(|(_, t)| t.name.as_deref() == Some(name))
            .unwrap();
        let TypeInner::Struct { members, span } = &ty.inner else {
            panic!("uniform struct")
        };
        assert_eq!(*span, size);
        assert_eq!(
            members.iter().map(|m| m.offset).collect::<Vec<_>>(),
            offsets
        );
    }
    assert_eq!(std::mem::size_of::<MaterialUniform>(), 432);
    assert_eq!(
        module
            .entry_points
            .iter()
            .map(|e| e.name.as_str())
            .collect::<Vec<_>>(),
        vec!["vs_body", "vs_phone", "fs_body", "fs_phone"]
    );
}
// Compile-time Send check for native async host loading. No instance is called.
#[cfg(not(target_arch = "wasm32"))]
fn preparation_is_send(renderer: &sop_render::Renderer, source: &PreparedAvatar) {
    fn send(_: impl std::future::Future + Send) {}
    send(renderer.prepare_avatar(source));
}
#[test]
#[cfg(not(target_arch = "wasm32"))]
fn preparation_future_retains_no_non_send_error_scope_guard() {
    let _ = preparation_is_send;
}

#[test]
#[ignore="requires actual Source M013, motion and actions; SOP_NATIVE_PUBLIC"]
fn actual_r192_inspector_picture_uses_nominal_time_after_scaled_bus_hold_and_recovery()->anyhow::Result<()>{
    use browser_host_frame::{BodyOwner,DT,State,ViewTime};
    use sop_core::{Camera,city_identity::CityIds,crowd::Look,driving::Controls,network::GraphBudget,player::AnimationState,presentation::Transform};
    use std::{path::PathBuf,sync::Arc};
    let root=PathBuf::from(std::env::var_os("SOP_NATIVE_PUBLIC").expect("actual public assets")).join("rocketbox");
    let read=|name:&str|std::fs::read(root.join(name));
    let source=Arc::new(PreparedAvatar::prepare(AvatarChoice::new(9)?,&read("male-adult-07.glb")?,&read("clips.bin")?,&read("actions.bin")?,AvatarAppearance{look:None,outfit:-1})?);
    let budget=GraphBudget::new(Default::default());let ids=CityIds::new(&budget,2)?;let lease=ids.allocate()?;
    let mut view=inspector_view::View::prepare(source.clone(),&budget)?;
    let camera=Camera{eye:[-4363.,17.,-2106.],target:[-4365.,16.,-2106.],up:[0.,1.,0.],fov:55.,near:0.2};
    let mut person=inspector_view::Person{id:lease.id(),look:Look{hex:[0x987654,0x345678,0x456789,0x234567],sleeves:true},animation:AnimationState::default(),transform:Transform{origin:[-4365.,2106.,15.],axes:[[1.,0.,0.],[0.,1.,0.],[0.,0.,1.]]}};
    let bytes=view.status()["cpu_bytes"].clone();let owner=BodyOwner{epoch:1,id:Some(lease.id().encoded()),role:1,original:false};
    let mut frames=State::default();let mut world=0;let mut accumulator=DT*0.37;
    for (batch,active) in [(6,false),(8,true),(64,true)]{
        for nominal in 0..batch{
            accumulator+=DT*12.;frames.begin(Controls{run:true,..Default::default()},DT,12.,world,accumulator)?;
            for accepted in 0..12{
                world+=1;accumulator=(accumulator-DT).max(0.);frames.accept_world(owner,DT);
                if accepted==3&&nominal==0{
                    // Same retained frame/Source hold: no view time is offered,
                    // and repeated readiness polls acknowledge no new ticks.
                    frames.end_call(world,accumulator);let serial=frames.receipt().serial;
                    for _ in 0..3{frames.begin_call(world,accumulator);assert_eq!(frames.receipt().serial,serial);assert_eq!(frames.receipt().world_accepted,4);}
                }
            }
            frames.finish(world,accumulator)?;frames.defer_view(DT);
        }
        let shown=frames.take_presentation(owner);assert!((shown.world-batch as f64*12.*DT).abs()<1e-10);
        assert!((shown.view.seconds-batch as f64*DT).abs()<1e-12);
        let actual=active.then_some(person);
        let before=view.status();assert!(view.update(actual,camera,shown.world,true,true).is_err(),"scaled aggregate still fails the unchanged real-picture guard");assert_eq!(view.status(),before);
        // Same production drain as City.picture; action time remains the
        // authoritative logical snapshot, never rescheduled by this view.
        person.animation.t=world as f64*DT;
        let actual=active.then_some(person);let mut real=0.;
        for dt in shown.view.steps(){assert!(dt<=8.*DT);real+=dt;view.update(actual,camera,dt,true,true)?;}
        assert!((real-batch as f64*DT).abs()<1e-12);assert_eq!(view.status()["cpu_bytes"],bytes);
        assert_eq!(view.status()["id"].is_object(),active);assert_eq!(frames.take_presentation(owner).world,0.);
    }
    // Paused recovery reuses this actual controller/identity without a tick or
    // caught-up debt. The current action snapshot remains unchanged.
    let held=view.status();for dt in (ViewTime{seconds:0.}).steps(){view.update(Some(person),camera,dt,true,true)?;}assert_eq!(view.status(),held);
    frames.accept_world(owner,DT);frames.defer_view(DT);frames.reset();assert_eq!(frames.take_presentation(owner).view.seconds,0.);
    view.update(None,camera,0.,true,true)?;assert!(view.status()["id"].is_null());assert!(view.instance().is_none());assert_eq!(view.status()["extra_gameplay_random_draws"],0);
    Ok(())
}
