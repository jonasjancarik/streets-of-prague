use super::*;
fn camera() -> sop_core::Camera {
    sop_core::Camera {
        eye: [0., 2., 6.],
        target: [0., 1., 0.],
        up: [0., 1., 0.],
        fov: 55.,
        near: 0.2,
    }
}
#[test]
fn source_phong_glass_shader_and_shared_pose_layout_validate_without_device() {
    assert_eq!(size_of::<crate::hatch::HatchPose>(), 144);
    // Pinned coupe vertices and indices, plus the weather uniform.
    assert_eq!(OWNED_GPU_BYTES, 33_693 * 52 + 147_540 * 4 + 16);
    for profile in [
        SourceProfile::BaseLightingNoPost,
        SourceProfile::BaseLightingAtmosphereNoPost,
    ] {
        let code = shader(profile).unwrap();
        let m = wgpu::naga::front::wgsl::parse_str(&code)
            .unwrap_or_else(|e| panic!("{}", e.emit_to_string(&code)));
        wgpu::naga::valid::Validator::new(
            wgpu::naga::valid::ValidationFlags::all(),
            wgpu::naga::valid::Capabilities::empty(),
        )
        .validate(&m)
        .unwrap();
        let pose = m
            .types
            .iter()
            .find(|(_, t)| t.name.as_deref() == Some("Hatch"))
            .unwrap()
            .1;
        let wgpu::naga::TypeInner::Struct { span, members } = &pose.inner else {
            panic!("shared pose")
        };
        assert_eq!(*span, 144);
        assert_eq!(
            members.iter().map(|m| m.offset).collect::<Vec<_>>(),
            [0, 64, 80, 96, 112, 128]
        );
        assert_eq!(m.entry_points.len(), 3);
        // The lacquer's own sun: full on glass, by the paint's coat elsewhere, once, and as
        // small, sharp and shadowed as car_environment says.
        assert_eq!(code.matches("car_highlight(c,n,v,select(i.coat,1.,glass),cloud)").count(), 1);
        assert_eq!(code.matches("fn car_highlight(").count(), 1);
        use crate::car_environment::frame::constants::{SUN, SUN_SHARP};
        assert!(SUN[0] < SUN[1] && SUN[1] < 0.045 && SUN_SHARP > 45.);
        assert!(code.contains(&format!(
            "vec3(mix({:?},{:?},car_environment.control.y)*coat),{:?},sun)",
            SUN[0], SUN[1], SUN_SHARP
        )));
        assert!(!code.contains("vec3(spec)"));
        assert!(code.contains("alpha=.7"));
        assert!(!code.contains("street_glazing("));
        assert!(!code.contains("alpha=.085+grazing*.26"));
        assert!(
            !code.contains("normalize(roll.xy)")
                && !code.contains("uInstruments")
                && !code.contains("fn physical(")
        );
        assert!(code.contains("out.wear_local=position;out.wear_original=color;"));
        assert!(code.contains("out.finish=round(fract(painted)*16.)"));
        assert!(code.contains("source_car_wear(c,i.wear_local,i.world,i.wear_original,n,weather.z)"));
        assert_eq!(code.matches("fn source_car_wear(").count(),1);
        assert!(code.contains("glass)*car_coat("));
        crate::hero_sky::assert_source_contract(&code,profile);
    }
    fn send(r: &Renderer, s: &PreparedFormedCoupe) {
        fn check(_: impl Send) {}
        check(r.prepare_formed_coupe(s));
    }
    let _ = send;
    crate::hero_sky::assert_portable_layout(&crate::city_cars::near::formed_pose_layout_entries(crate::road_pose::Mode::UintTexture),&material_entries());
}
#[test]
fn actual_native_frame_is_bounded_and_allocation_free() {
    let weather = Weather::new(0.3, 0.2).unwrap();
    let f = Frame::new(camera(), 1.5, weather, 1.).unwrap();
    assert_eq!(f.weather, [0.3, 0.2, 1., 0.]);
    assert_eq!(
        bytemuck::bytes_of(&f.camera),
        bytemuck::bytes_of(&CameraUniform::new(camera(), 1.5))
    );
    for aspect in [0., f32::NAN] {
        assert!(Frame::new(camera(), aspect, weather, 1.).is_err());
    }
    assert!(Frame::new(camera(), 1.5, weather, f32::NAN).is_err());
    assert!(Frame::new(camera(), 1.5, weather, 1.1).is_err());
    crate::city_cars::tests::ALLOCS.set(Some(0));
    for _ in 0..100 {
        std::hint::black_box(Frame::new(camera(), 1.5, weather, 1.).unwrap());
    }
    assert_eq!(crate::city_cars::tests::ALLOCS.replace(None), Some(0));
}
#[test]
#[ignore = "requires actual original-source Coupe cache, no GPU"]
fn actual_complete_asset_preflights_without_copied_pose_or_new_textures() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../..");
    let cache = std::fs::read(
        std::env::var_os("SOP_FORMED_COUPE_CACHE")
            .map(std::path::PathBuf::from)
            .unwrap_or_else(|| root.join(".codex-attachments/cache-e0af0444/formed-coupe-v1.bin")),
    )
    .unwrap();
    let mut source = PreparedFormedCoupe::decode(
        &cache,
        &std::fs::read(root.join("public/e0af0444/cars.glb")).unwrap(),
        &std::fs::read(root.join("public/e0af0444/coupe-street.glb")).unwrap(),
    )
    .unwrap();
    validate_source(&source, &wgpu::Limits::default()).unwrap();
    let small = wgpu::Limits {
        max_buffer_size: 1024,
        ..Default::default()
    };
    assert!(validate_source(&source, &small).is_err());
    source.provenance.materials[0].shininess = 68.;
    assert!(validate_source(&source, &wgpu::Limits::default()).is_err());
    source.provenance.materials[0].shininess = 45.;
    source.body.vertices[0].position[0] += 0.01;
    assert!(validate_source(&source, &wgpu::Limits::default()).is_err());
}
