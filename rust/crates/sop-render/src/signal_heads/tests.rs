use super::*;
use sop_core::{Camera, signals::Light};
fn camera() -> Camera {
    Camera {
        eye: [-1099., 18., -700.],
        target: [-1098., 17., -704.],
        up: [0., 1., 0.],
        fov: 55.,
        near: 0.055,
    }
}
fn input(key: u64, walk: bool) -> Instance {
    Instance {
        key,
        walk,
        phase: Light::Red,
        down: false,
        root: (glam::DMat4::from_translation(glam::dvec3(-1100., 15., -710.))
            * glam::DMat4::from_rotation_y(1.468))
        .to_cols_array_2d(),
    }
}
#[test]
fn shared_fallen_pole_accepts_only_rigid_motion_and_marks_both_lenses_dark() {
    let f = Frame::new(camera(), 1.5, false, 1., 43200.).unwrap();
    let mut b = frame::Staging::new();
    let mut pair = [input(1,false),input(2,true)];
    for head in &mut pair {
        head.root = (glam::DMat4::from_cols_array_2d(&head.root)
            * glam::DMat4::from_rotation_x(1.3)).to_cols_array_2d();
    }
    assert!(b.prepare(&f,pair).is_err());
    for head in &mut pair { head.down = true; }
    b.prepare(&f,pair).unwrap();
    for p in &b.poses {
        let words = bytemuck::cast_slice::<_,u32>(std::slice::from_ref(p));
        assert_eq!(words[22],1);
    }
    pair[0].root[1][0] += 0.1;
    assert!(b.prepare(&f,pair).is_err());
}
#[test]
fn actual_source_materials_geometry_and_logical_bounds() {
    let s = PreparedSignalHeads::prepare().unwrap();
    let m = Materials::new(&s).unwrap();
    assert_eq!(m.wear, [[0.8, 0.85, 0.6, 0.], [0., 0., 0.3, 0.4]]);
    assert_eq!(m.mottle, [0.2, 0.1, 0., 0.]);
    let prepared = plan(&s, &wgpu::Limits::default()).unwrap();
    assert_eq!(prepared.retained_buffers, 141184);
    assert_eq!(prepared.retained_textures, 262144);
    assert_eq!(
        prepared.retained_buffers + prepared.retained_textures,
        OWNED_GPU_BYTES
    );
    assert_eq!(prepared.mip_passes, 15);
    for (a, w, h) in [
        (sop_world::models::signal_heads::Atlas::Car, 128, 128),
        (sop_world::models::signal_heads::Atlas::Pedestrian, 256, 128),
    ] {
        let (t, bytes) = s.atlas(a);
        assert_eq!((t.width, t.height), (w, h));
        assert_eq!(bytes.len(), w * h * 4);
        assert!(
            t.color_space.is_empty() && !t.flip_y && !t.premultiply_alpha && t.generate_mipmaps
        );
    }
    let l = wgpu::Limits {
        max_storage_buffer_binding_size: 76799,
        ..Default::default()
    };
    assert!(plan(&s, &l).is_err());
    let l = wgpu::Limits {
        max_sampled_textures_per_shader_stage: 5,
        ..Default::default()
    };
    assert!(plan(&s, &l).is_err());
    assert!(!PreparedSignalHeads::prepare().unwrap().owns(&s.identity()));
}
#[test]
fn bounded_publication_reorders_source_cohorts_and_preserves_previous_on_rejection() {
    let f = Frame::new(camera(), 1.5, true, 1., 43200.).unwrap();
    let mut b = frame::Staging::new();
    b.prepare(&f, [input(9, true), input(3, false)]).unwrap();
    assert_eq!((b.status.heads, b.status.cars, b.status.walks), (2, 1, 1));
    assert_eq!(&b.status.keys[..2], &[3, 9]);
    assert_eq!(b.status.cue_counts(),[0,0],"street keeps genuine detailed solid lenses only");
    let published = bytemuck::cast_slice::<_, u8>(&b.poses).to_vec();
    let uniform = bytemuck::bytes_of(&b.uniform).to_vec();
    for invalid in [
        vec![input(3, false), input(3, true)],
        vec![Instance {
            root: glam::DMat4::from_scale(glam::DVec3::splat(1.1)).to_cols_array_2d(),
            ..input(4, false)
        }],
        vec![input(0, false); MAX_HEADS + 1],
    ] {
        assert!(b.prepare(&f, invalid).is_err());
        assert_eq!(published, bytemuck::cast_slice::<_, u8>(&b.poses));
        assert_eq!(uniform, bytemuck::bytes_of(&b.uniform));
        assert_eq!(b.status.heads, 2);
    }
    let p = bytemuck::cast_slice::<_, f32>(&b.poses);
    assert_eq!(p[12], -1.);
    assert_eq!(p[13], -3.);
    assert_eq!(p[14], -10.);
    assert_eq!(&p[16..19], &[-1100., 15., -710.]);
    assert!(Frame::new(camera(), 0., true, 1., 43200.).is_err());
    assert!(Frame::new(camera(), 1., true, 1., 604800.).is_err());
    assert!(Frame::new(camera(), 1., true, 1.1, 0.).is_err());
    let mut c = camera();
    c.target = c.eye;
    assert!(Frame::new(c, 1., true, 1., 0.).is_err());
}
#[test]
fn signal_writes_follow_changed_slots_after_stable_partition() {
    let mut b = frame::Staging::new();
    let f = Frame::new(camera(),1.5,false,1.,43200.).unwrap();
    let mut rows = [input(1,true),input(2,false),input(3,false),input(4,true)];
    assert_eq!(b.prepare(&f,rows).unwrap(),0..4);
    let next = Frame::new(camera(),1.5,false,1.,43201.).unwrap();
    assert_eq!(b.prepare(&next,rows).unwrap(),0..0);
    assert_eq!(b.status.time,43201.);
    rows[0].phase = Light::Green;
    assert_eq!(b.prepare(&next,rows).unwrap(),2..3);
    rows[2].phase = Light::Ready;
    rows[3].down = true;
    assert_eq!(b.prepare(&next,rows).unwrap(),1..4);
    assert!(b.prepare(&next,[rows[0];2]).is_err());
    assert_eq!(b.prepare(&next,rows).unwrap(),0..0);
    assert_eq!(b.prepare(&next,rows[..3].iter().copied()).unwrap(),0..0);
    assert_eq!(b.prepare(&next,rows).unwrap(),3..4);
    let mut moved=camera();
    moved.eye[0]+=0.5;
    let moving=Frame::new(moved,1.5,true,1.,43202.).unwrap();
    assert_eq!(b.prepare(&moving,rows).unwrap(),0..4);
    assert_eq!(b.prepare(&moving,[]).unwrap(),0..0);
    assert_eq!(b.prepare(&moving,rows).unwrap(),0..4);
}
#[test]
fn full_staging_has_no_hot_allocation_and_exact_source_camera() {
    let f = Frame::new(camera(), 1.5, false, 0.5, 43200.).unwrap();
    let mut b = frame::Staging::new();
    let inputs: Vec<_> = (0..MAX_HEADS)
        .map(|i| input(i as u64, i % 2 == 0))
        .collect();
    crate::city_cars::tests::ALLOCS.set(Some(0));
    for _ in 0..10 {
        b.prepare(&f, inputs.iter().copied()).unwrap();
    }
    let allocations = crate::city_cars::tests::ALLOCS.replace(None);
    assert_eq!(allocations, Some(0));
    assert_eq!(
        bytemuck::bytes_of(&b.camera),
        bytemuck::bytes_of(&crate::CameraUniform::new(camera(), 1.5))
    );
    assert_eq!(b.poses.len() * 96, 76800);
    assert_eq!(b.status.cars, 400);
    assert_eq!(b.status.walks, 400);
    assert_eq!(b.status.cue_counts(),[400,400]);
    assert_eq!(CUE_BLEND.alpha.src_factor,wgpu::BlendFactor::Zero);
    assert_eq!(CUE_BLEND.alpha.dst_factor,wgpu::BlendFactor::One);
    assert_eq!(CUE_BLEND.color.src_factor,wgpu::BlendFactor::SrcAlpha);
    assert_eq!(CUE_BLEND.color.dst_factor,wgpu::BlendFactor::One);
    #[cfg(not(target_arch="wasm32"))]
    assert_eq!(<ReadySignalHeads as crate::antialiasing::visit::Visit>::STATIC_SLOTS,12);
    assert!(b.cpu_bytes() < 200000);
}
#[test]
fn source_family_shaders_layouts_and_literal_mips_validate_without_device() {
    for profile in [
        SourceProfile::BaseLightingNoPost,
        SourceProfile::BaseLightingAtmosphereNoPost,
    ] {
        let code = shader(profile).unwrap();
        let module = wgpu::naga::front::wgsl::parse_str(&code)
            .unwrap_or_else(|e| panic!("{}", e.emit_to_string(&code)));
        wgpu::naga::valid::Validator::new(
            wgpu::naga::valid::ValidationFlags::all(),
            wgpu::naga::valid::Capabilities::empty(),
        )
        .validate(&module)
        .unwrap();
        for (name, expected) in [("Pose", 96), ("View", 80), ("Materials", 176)] {
            let t = module
                .types
                .iter()
                .find(|(_, t)| t.name.as_deref() == Some(name))
                .unwrap()
                .1;
            let wgpu::naga::TypeInner::Struct { span, .. } = t.inner else {
                panic!("struct")
            };
            assert_eq!(span, expected);
        }
        assert_eq!(module.entry_points.len(), 14);
        for entry in ["vs_signal_glow","vs_signal_flare","fs_signal_glow","fs_signal_flare"]{assert!(module.entry_points.iter().any(|e|e.name==entry));}
        assert!(!code.contains("SIGNAL_LAMP_ON"));
        assert!(code.contains(if profile==SourceProfile::BaseLightingAtmosphereNoPost{"f*f*(.9+.5*lamp_frame.control.y)"}else{"f*f*(.9+.5*light.control.z)"}));
        assert!(code.contains("let centre=pose.relative*vec4(0.,up,0.,1.);"));
        assert!(code.contains("up-along*(up-.05),.5+along*2.2"));
        assert!(code.contains("2.85-.3*f32(lamp)"));
        assert!(code.contains("2.44-.28*f32(lamp)"));
        assert!(code.contains("vec2((uv.x+f32(lamp))*.5,uv.y)"));
        assert!(code.contains("out.local_y=position.y"));
    }
    let module = wgpu::naga::front::wgsl::parse_str(crate::building_plaster_mips::WGSL).unwrap();
    wgpu::naga::valid::Validator::new(
        wgpu::naga::valid::ValidationFlags::all(),
        wgpu::naga::valid::Capabilities::empty(),
    )
    .validate(&module)
    .unwrap();
    fn compile_send(r: &Renderer, s: &PreparedSignalHeads) {
        fn send(_: impl Send) {}
        send(r.prepare_signal_heads(s));
    }
    let _ = compile_send;
}
