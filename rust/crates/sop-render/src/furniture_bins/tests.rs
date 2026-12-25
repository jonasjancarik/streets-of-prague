use super::*;
mod rigid;

const EXPECTED_GPU_BYTES: u64 = 37_558_896 + (4_314 - 1_122) * 44
    + (589 + 24 * 21 - 16 * 17) * 132 + 7 * 5_592_432 - 80
    + 4_096 * 64 + sop_world::native_bins::street_props::BYTES as u64;

fn camera() -> Camera {
    Camera {
        eye: [0., 2., 8.],
        target: [0., 0.4, 0.],
        up: [0., 1., 0.],
        fov: 60.,
        near: 0.1,
    }
}
const BOUNDS: [[f32; 3]; 2] = [[-0.31, 0.02, -0.31], [0.31, 0.868, 0.31]];

#[test]
fn basket_fittings_obey_street_lod_and_exhaust_no_pose_storage() {
    let cam = CameraUniform::new(camera(),1.5);
    let mut frame = Frame::new();
    frame.next.push(glam::Mat4::IDENTITY.to_cols_array_2d());
    frame.next.push(glam::Mat4::from_translation(glam::Vec3::Z * -30.).to_cols_array_2d());
    let mut status = Status::default();
    frame.prepare_fittings(&cam, &mut status);
    assert_eq!(status.fittings_visible, [0, 0]);
    status.street = true;
    frame.prepare_fittings(&cam, &mut status);
    assert_eq!(status.fittings_visible, [1, 0]);
    let retained = frame.bytes();
    frame.paving.resize(paving::CAPACITY, [0.; 16]);
    frame.prepare_fittings(&cam, &mut status);
    assert_eq!(frame.bytes(), retained);
    assert_eq!(status.fittings_visible, [1, 0]);
}

#[test]
fn a_camera_standing_still_keeps_the_rows_before_the_adverts() {
    let mut frame = Frame::new();
    for still in [false, true, true] {
        let (cam, mut status, options) = frame
            .prepare_with_rigid(camera(), 1.5, true, 1., BOUNDS, [], |_| true, &[])
            .unwrap();
        assert_eq!(frame.reused, still);
        if !still {
            // Five mapped rows and a basket near enough for its fittings.
            frame.paving.resize(5, [0.; 16]);
            frame.next.push(glam::Mat4::IDENTITY.to_cols_array_2d());
        }
        frame.prepare_extras(&cam, [0., 1.], true, &mut status);
        assert_eq!(status.fittings_visible, [1, 0]);
        assert_eq!(frame.props.first as usize, MAX_INSTANCES + 6);
        assert_eq!((frame.kept(), frame.paving.len()), if still { (6, 0) } else { (0, 6) });
        frame.publish(cam, status, options);
    }
}

#[test]
fn open_carton_back_wall_is_visible_from_inside_and_outside() {
    let mut bytes = Vec::new();
    rubbish::append(&mut bytes);
    let mut ranges = rubbish::ranges();
    let first = ranges.next().unwrap().0;
    let (start, count) = ranges.next().unwrap();
    let carton = &bytes[((start - first) * 44) as usize..][..(count * 44) as usize];
    let mut faces = [0; 2];
    for tri in carton.chunks_exact(3 * 44) {
        let points = bytemuck::pod_read_unaligned::<[[f32; 11]; 3]>(tri);
        if points.iter().all(|v| v[2] == -0.125) {
            let [a, b, c] = points.map(|v| glam::Vec3::from_slice(&v));
            let facing = (b - a).cross(c - a).z;
            assert!(facing * points[0][5] > 0.);
            faces[usize::from(facing > 0.)] += 1;
        }
    }
    assert_eq!(faces, [2, 2]);
}

#[test]
fn both_source_profiles_validate_unchanged_shared_camera_and_material_bindings() {
    for profile in [
        SourceProfile::BaseLightingNoPost,
        SourceProfile::BaseLightingAtmosphereNoPost,
    ] {
        let code = shader(profile);
        let module = wgpu::naga::front::wgsl::parse_str(&code)
            .unwrap_or_else(|e| panic!("{}", e.emit_to_string(&code)));
        wgpu::naga::valid::Validator::new(
            wgpu::naga::valid::ValidationFlags::all(),
            wgpu::naga::valid::Capabilities::empty(),
        )
        .validate(&module)
        .unwrap();
        let camera = module
            .global_variables
            .iter()
            .find(|(_, v)| v.name.as_deref() == Some("camera"))
            .unwrap()
            .1;
        assert_eq!(
            camera.binding.as_ref().map(|b| (b.group, b.binding)),
            Some((0, 0))
        );
        assert!(matches!(
            module.types[camera.ty].inner,
            wgpu::naga::TypeInner::Struct { span: 80, .. }
        ));
        let models = module
            .global_variables
            .iter()
            .find(|(_, v)| v.name.as_deref() == Some("models"))
            .unwrap()
            .1;
        assert!(matches!(
            module.types[models.ty].inner,
            wgpu::naga::TypeInner::Array { stride: 64, .. }
        ));
        assert_eq!(
            models.binding.as_ref().map(|b| (b.group, b.binding)),
            Some((1, 0))
        );
        assert_eq!(module.entry_points.len(), 7); // the last two: panes of glass, and the shadow of leaves
        assert!(code.contains("o.depth=o.clip.w"));
        assert!(code.contains("bins_fog(vec4(color+glow,1.),i.depth)"));
        assert!(code.contains("select(.86,.58,plastic)"));
        assert!(!code.contains("srgb_oetf")); // One encoding remains in SourceScene's output pass.
    }
    assert_eq!(size_of::<CameraUniform>(), 80);
    assert_eq!(size_of::<[[f32; 4]; 4]>(), 64);
    // Six kinds of litter have 589 triangles, and the sack went from 16 sides of 17 to 24 of 21.
    // The street props add their mesh bank and two sheets of posters, plants and inscriptions with mips. The tree grate
    // went from 1,122 vertices to 4,314.
    assert_eq!(OWNED_GPU_BYTES, EXPECTED_GPU_BYTES);
    gpu::validate_limits(&wgpu::Limits::default()).unwrap();
    let low = wgpu::Limits {
        max_storage_buffer_binding_size: 65535,
        ..Default::default()
    };
    assert!(gpu::validate_limits(&low).is_err());
}

#[test]
fn packing_is_retained_and_culls_actual_source_bounds_without_hot_allocations() {
    let mut f = Frame::new();
    let before = f.bytes();
    let clip = glam::Mat4::from_cols_array_2d(&camera().matrix(1.5));
    crate::city_cars::tests::ALLOCS.set(Some(0));
    for _ in 0..16 {
        f.next.clear();
        f.ids.clear();
        let mut status = Status::default();
        for i in 0..MAX_INSTANCES {
            f.push(
                i as u32,
                glam::Mat4::IDENTITY.to_cols_array_2d(),
                BOUNDS,
                clip,
                &mut status,
            )
            .unwrap();
        }
        f.push(
            65535,
            glam::Mat4::from_translation(glam::vec3(10000., 0., 0.)).to_cols_array_2d(),
            BOUNDS,
            clip,
            &mut status,
        )
        .unwrap();
        assert_eq!(
            (status.visible, status.culled, status.candidates),
            (MAX_INSTANCES, 1, MAX_INSTANCES + 1)
        );
    }
    let n = crate::city_cars::tests::ALLOCS.replace(None).unwrap();
    assert_eq!(n, 0);
    assert_eq!(f.bytes(), before);
}

#[test]
fn oversize_invalid_and_empty_frames_preserve_published_state_until_commit() {
    let mut f = Frame::new();
    let (c, mut status, o) = f
        .prepare(camera(), 1.5, true, 1., BOUNDS, [], |_| false)
        .unwrap();
    status.visible = 1;
    f.publish(c, status, o);
    let clip = glam::Mat4::from_cols_array_2d(&camera().matrix(1.5));
    let mut next = Status::default();
    for i in 0..MAX_INSTANCES {
        f.push(
            i as u32,
            glam::Mat4::IDENTITY.to_cols_array_2d(),
            BOUNDS,
            clip,
            &mut next,
        )
        .unwrap();
    }
    assert!(
        f.push(
            1024,
            glam::Mat4::IDENTITY.to_cols_array_2d(),
            BOUNDS,
            clip,
            &mut next
        )
        .is_err()
    );
    assert_eq!(f.next.len(), MAX_INSTANCES);
    assert_eq!(f.status.visible, 1);
    for wear in [f32::NAN, -0.1, 1.1] {
        assert!(
            f.prepare(camera(), 1.5, true, wear, BOUNDS, [], |_| false)
                .is_err()
        );
    }
    assert!(
        f.prepare(camera(), 0., true, 1., BOUNDS, [], |_| false)
            .is_err()
    );
    assert_eq!(f.status.visible, 1);
    for m in [
        glam::Mat4::from_scale(glam::vec3(2., 1., 1.)),
        glam::Mat4::from_scale(glam::vec3(-1., 1., 1.)),
        glam::Mat4::from_rotation_x(0.1),
    ] {
        assert!(
            f.push(1, m.to_cols_array_2d(), BOUNDS, clip, &mut next)
                .is_err()
        );
    }
    let (c, s, o) = f
        .prepare(camera(), 1.5, false, 0., BOUNDS, [], |_| false)
        .unwrap();
    assert_eq!(s.visible, 0);
    assert!(!s.street);
    f.publish(c, s, o);
    assert_eq!(f.status.visible, 0);
    f.clear();
    assert!(f.camera.is_none());
    assert_eq!(f.status.visible, 0);
}

#[test]
fn candidate_limit_includes_offscreen_rows_and_does_not_expand_storage() {
    let mut f = Frame::new();
    let before = f.bytes();
    let mut s = Status::default();
    let clip = glam::Mat4::from_cols_array_2d(&camera().matrix(1.5));
    let model = glam::Mat4::from_translation(glam::vec3(10000., 0., 0.)).to_cols_array_2d();
    for i in 0..MAX_CANDIDATES {
        f.push(i as u32, model, BOUNDS, clip, &mut s).unwrap();
    }
    assert!(f.push(0, model, BOUNDS, clip, &mut s).is_err());
    assert_eq!(s.visible, 0);
    assert_eq!(s.culled, MAX_CANDIDATES);
    assert_eq!(f.bytes(), before);
}

#[test]
fn canonical_atlas_rejects_replacements_before_decode() {
    assert!(CanonicalBinAtlas::decode(&[]).is_err());
    assert!(CanonicalBinAtlas::decode(&vec![0; 219260]).is_err());
}

#[test]
#[ignore = "actual public source asset; CPU decode only"]
fn actual_source_atlas_is_flipped_once_with_source_alpha_and_retained_owner() {
    use image::ImageDecoder;
    let bytes = std::fs::read(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../../public/e0af0444/furniture-surfaces.webp"
    ))
    .unwrap();
    let atlas = CanonicalBinAtlas::decode(&bytes).unwrap();
    let d = image::codecs::webp::WebPDecoder::new(std::io::Cursor::new(&bytes)).unwrap();
    let channels = if d.color_type() == image::ColorType::Rgb8 {
        3
    } else {
        4
    };
    let mut raw = vec![0; 1024 * 1024 * channels];
    d.read_image(&mut raw).unwrap();
    assert_eq!(atlas.upload.len(), textures::BASE_BYTES);
    for (y, row) in atlas.upload.as_chunks::<{ 1024 * 4 }>().0.iter().enumerate() {
        for (x, p) in row.as_chunks::<4>().0.iter().enumerate() {
            let i = ((1023 - y) * 1024 + x) * channels;
            assert_eq!(&p[..3], &raw[i..i + 3]);
            assert_eq!(p[3], if channels == 4 { raw[i + 3] } else { 255 });
        }
    }
    assert_eq!(
        atlas.retained_bytes(),
        textures::BASE_BYTES + size_of::<CanonicalBinAtlas>() + 2 * size_of::<usize>()
    );
    let model = PreparedBins::prepare().unwrap();
    assert_eq!((model.street().len(), model.overview().len()), (3576, 108));
}

// Ensure scopes are popped before either await: native host owns a Send worker future.
#[allow(dead_code)]
fn preparation_is_send(r: &Renderer, s: &PreparedBins, a: &CanonicalBinAtlas) {
    fn send(_: impl std::future::Future + Send) {}
    send(r.prepare_furniture_bins(s, a));
}
