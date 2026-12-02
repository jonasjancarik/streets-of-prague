use serde_json::Value;
use sop_render::{
    CameraUniform, Renderer,
    atmosphere::{SourceAtmosphereInput, source_sky},
    lighting::{GradeTune, LightTune, LightingWeather, SourceLightingInput},
    shared_atmosphere::{self, AtmosphereUniform, AtmosphereView, ReadyAtmosphere},
    sky_admission::CanonicalSkyTextures,
    source_scene::{SourceExtent, SourceFramePacket, SourceProfile},
};
use std::{
    alloc::{GlobalAlloc, Layout, System},
    cell::Cell,
};
thread_local! {static COUNT:Cell<Option<usize>>=const {Cell::new(None)};}
struct Counted;
fn count() {
    let _ = COUNT.try_with(|x| {
        if let Some(n) = x.get() {
            x.set(Some(n + 1));
        }
    });
}
unsafe impl GlobalAlloc for Counted {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 {
        count();
        unsafe { System.alloc(l) }
    }
    unsafe fn alloc_zeroed(&self, l: Layout) -> *mut u8 {
        count();
        unsafe { System.alloc_zeroed(l) }
    }
    unsafe fn realloc(&self, p: *mut u8, l: Layout, n: usize) -> *mut u8 {
        count();
        unsafe { System.realloc(p, l, n) }
    }
    unsafe fn dealloc(&self, p: *mut u8, l: Layout) {
        unsafe { System.dealloc(p, l) }
    }
}
#[global_allocator]
static ALLOCATOR: Counted = Counted;
fn fixture() -> Value {
    serde_json::from_slice(
        &sop_world::unpack(include_bytes!(
            "../../../tests/fixtures/atmosphere-view.json.gz"
        ))
        .unwrap(),
    )
    .unwrap()
}
fn matrix(c: &Value, key: &str) -> [[f64; 4]; 4] {
    std::array::from_fn(|col| std::array::from_fn(|row| c[key][col * 4 + row].as_f64().unwrap()))
}
fn camera(c: &Value) -> CameraUniform {
    CameraUniform {
        view_projection: matrix(c, "view_projection").map(|c| c.map(|x| x as f32)),
        eye: [
            c["pose"]["eye"][0].as_f64().unwrap() as f32,
            c["pose"]["eye"][1].as_f64().unwrap() as f32,
            c["pose"]["eye"][2].as_f64().unwrap() as f32,
            1.,
        ],
    }
}
fn extent(c: &Value) -> SourceExtent {
    SourceExtent::new(
        c["extent"][0].as_u64().unwrap() as u32,
        c["extent"][1].as_u64().unwrap() as u32,
    )
    .unwrap()
}
fn input(k: u32) -> SourceAtmosphereInput {
    SourceAtmosphereInput {
        lighting: SourceLightingInput {
            sec_of_day: f64::from(k * 17 % 86400),
            day_of_year: f64::from(k % 365 + 1),
            weather: LightingWeather {
                cloud: f64::from(k % 101) / 100.,
                mist: 0.2,
                cover: 0.3,
                flash: 0.,
            },
            street: k.is_multiple_of(2),
            real_seconds: f64::from(k) * 0.125,
            curve: true,
        },
        rain: 0.,
        storm: 0.,
        snow: 0.,
        sky_height: 300.,
        eye_reach: 350.,
        mist_haze: 0.06,
        show_dome: k.is_multiple_of(2),
    }
}
#[test]
fn actual_camera_matrices_packet_coherence_profile_and_capture_mismatch_are_checked() {
    let f = fixture();
    assert_eq!(f["three"], "187");
    assert!(
        f["materials"]
            .as_object()
            .unwrap()
            .values()
            .all(|v| v == true)
    );
    for c in f["cases"].as_array().unwrap() {
        let cam = camera(c);
        let size = extent(c);
        let view = AtmosphereView::new(
            cam,
            matrix(c, "inverse_projection"),
            matrix(c, "camera_world"),
            size,
        )
        .unwrap();
        view.check_camera(&cam, size).unwrap();
        let frame = source_sky(input(5), LightTune::SOURCE, GradeTune::SOURCE).unwrap();
        let p = SourceFramePacket::from_sky_frame(&frame, true, view).unwrap();
        assert_eq!(p.upload_bytes(), 480);
        assert!(
            p.validate_profile(SourceProfile::BaseLightingAtmosphereNoPost)
                .is_ok()
        );
        assert!(
            p.validate_profile(SourceProfile::BaseLightingNoPost)
                .is_err()
        );
        let base =
            SourceFramePacket::from_snapshot(&frame.lighting, true, [0.38, 0.55, 0.72]).unwrap();
        assert!(
            base.validate_profile(SourceProfile::BaseLightingAtmosphereNoPost)
                .is_err()
        );
        assert_eq!(base.upload_bytes(), 176);
        let wrong = SourceExtent::new(size.width() + 1, size.height()).unwrap();
        assert!(view.check_camera(&cam, wrong).is_err());
        let mut wrong_cam = cam;
        wrong_cam.eye[1] += 0.01;
        assert!(view.check_camera(&wrong_cam, size).is_err());
        let mut offaxis = matrix(c, "inverse_projection");
        offaxis[3][0] = 0.1;
        assert!(AtmosphereView::new(cam, offaxis, matrix(c, "camera_world"), size).is_err());
        let mut far = matrix(c, "inverse_projection");
        far[2][3] = -far[3][3];
        assert!(AtmosphereView::new(cam, far, matrix(c, "camera_world"), size).is_err());
    }
}
#[test]
fn uniform_layout_family_caps_and_formats_are_explicit() {
    assert_eq!(std::mem::size_of::<AtmosphereUniform>(), 304);
    let bytes = shared_atmosphere::validate_limits(&wgpu::Limits::default()).unwrap();
    assert_eq!(bytes.total(), 17_840_240+16_777_216+32);
    assert_eq!(bytes.textures(), 17_839_936+16_777_216);
    assert!(
        shared_atmosphere::validate_limits(&wgpu::Limits::downlevel_webgl2_defaults()).is_err()
    );
    for i in 0..6 {
        let mut l = wgpu::Limits::default();
        match i {
            0 => l.max_uniform_buffers_per_shader_stage = 4,
            1 => l.max_sampled_textures_per_shader_stage = 5,
            2 => l.max_bindings_per_bind_group = 7,
            3 => l.max_texture_dimension_2d = 2759,
            4 => l.max_buffers_and_acceleration_structures_per_shader_stage = 4,
            _ => l.max_non_sampler_bindings = 5,
        }
        assert!(shared_atmosphere::validate_limits(&l).is_err());
    }
    let entries = shared_atmosphere::layout_entries();
    assert_eq!(entries.len(), 12);
    assert!(
        matches!(entries[5].ty,wgpu::BindingType::Buffer{min_binding_size:Some(n),..}if n.get()==304)
    );
    let good = wgpu::TextureFormatFeatures {
        allowed_usages: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        flags: wgpu::TextureFormatFeatureFlags::FILTERABLE,
    };
    assert!(shared_atmosphere::validate_formats(good, good).is_ok());
    let mut bad = good;
    bad.flags = wgpu::TextureFormatFeatureFlags::empty();
    assert!(shared_atmosphere::validate_formats(good, bad).is_err());
    let f = fixture();
    let c = &f["cases"][0];
    let view = AtmosphereView::new(
        camera(c),
        matrix(c, "inverse_projection"),
        matrix(c, "camera_world"),
        extent(c),
    )
    .unwrap();
    let mut clear = input(1);
    clear.lighting.weather.cloud = 0.;
    clear.lighting.weather.mist = 0.;
    let frame = source_sky(clear, LightTune::SOURCE, GradeTune::SOURCE).unwrap();
    assert!(!frame.atmosphere.fog.enabled);
    let uniform = AtmosphereUniform::from_sky_frame(&frame, view).unwrap();
    let words = bytemuck::cast_slice::<u8, f32>(uniform.bytes());
    assert_eq!(words.len(), 76);
    assert_eq!(
        &words[40..43],
        &frame.atmosphere.fog.color.map(|x| x as f32)
    );
    assert_eq!(&words[44..48], &[100000., 100000., 0., 0.]);
    assert_eq!(
        &words[48..64],
        &matrix(c, "inverse_projection")
            .into_iter()
            .flatten()
            .map(|x| x as f32)
            .collect::<Vec<_>>()
    );
    let mut invalid = frame;
    invalid.atmosphere.fog.near = 0.;
    assert!(AtmosphereUniform::from_sky_frame(&invalid, view).is_err());
    invalid = frame;
    invalid.atmosphere.dome.glow[0] = f64::NAN;
    assert!(AtmosphereUniform::from_sky_frame(&invalid, view).is_err());
}
#[test]
fn first_repeated_reordered_full_packets_and_views_allocate_no_heap() {
    let f = fixture();
    let c = &f["cases"][1];
    let cam = camera(c);
    let size = extent(c);
    let inv = matrix(c, "inverse_projection");
    let world = matrix(c, "camera_world");
    COUNT.with(|x| x.set(Some(0)));
    for i in 0..4096 {
        let k = if i % 2 == 0 { i } else { 4096 - i };
        let frame = source_sky(input(k), LightTune::SOURCE, GradeTune::SOURCE).unwrap();
        let view = AtmosphereView::new(cam, inv, world, size).unwrap();
        let p = SourceFramePacket::from_sky_frame(&frame, true, view).unwrap();
        std::hint::black_box(p);
    }
    let count = COUNT.with(|x| x.replace(None)).unwrap();
    assert_eq!(count, 0);
}
#[test]
fn resource_preparation_future_is_send_without_running_a_device() {
    fn send<T>(_: impl std::future::Future<Output = anyhow::Result<T>> + Send) {}
    fn prepare(r: &Renderer, c: &CanonicalSkyTextures, p: &SourceFramePacket) {
        send::<ReadyAtmosphere>(r.prepare_atmosphere(c, p));
    }
    let _: fn(&Renderer, &CanonicalSkyTextures, &SourceFramePacket) = prepare;
}
