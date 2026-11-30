//! CPU-only GPU admission/layout/source-state checks. Never requests an adapter.
use sop_render::avatar::{MaterialUniform, sampler, validate_source, vertex_layouts};
use sop_world::models::avatar::{AvatarAppearance, AvatarChoice, PreparedAvatar};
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
