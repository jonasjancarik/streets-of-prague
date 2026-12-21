//! CPU resource admission/layout checks; no adapter, device or scene.
use sop_render::{
    Renderer,
    lighting::{GradeTune, LightTune, LightingWeather, SourceLightingInput, source_lighting},
    shared_lighting::{
        CLOUD_R8, LightingBytes, LightingUniform, ReadyLighting, STATIC_SOURCE_BYTES,
        layout_entries, sampler, validate_formats, validate_limits,
    },
};
fn snapshot() -> sop_render::lighting::SourceLightingSnapshot {
    source_lighting(
        SourceLightingInput {
            sec_of_day: 43200.,
            day_of_year: 172.,
            weather: LightingWeather {
                cloud: 0.,
                mist: 0.,
                cover: 0.,
                flash: 0.,
            },
            street: true,
            real_seconds: 1234.,
            curve: true,
        },
        LightTune::SOURCE,
        GradeTune::SOURCE,
    )
    .unwrap()
}
#[test]
fn uniform128_carries_only_agreed_state_and_validates_float_boundaries() {
    let s = snapshot();
    let u = LightingUniform::from_snapshot(&s).unwrap();
    assert_eq!(std::mem::size_of::<LightingUniform>(), 128);
    assert_eq!(u.bytes().len(), 128);
    assert_eq!(u.upload_bytes(), 128);
    let v: &[[f32; 4]] = bytemuck::cast_slice(u.bytes());
    assert_eq!(v.len(), 8);
    assert_eq!(
        v[0],
        [
            s.sun_direction[0] as f32,
            s.sun_direction[1] as f32,
            s.sun_direction[2] as f32,
            0.
        ]
    );
    assert_eq!(v[1][0], s.sun_radiance[0] as f32);
    let below = s.ground_light();
    assert_eq!(v[3], [below[0] as f32, below[1] as f32, below[2] as f32, 0.]);
    for i in 0..3 {
        assert!(below[i] > s.hemi_ground[i] && below[i] < s.hemi_sky[i], "shade stays shade");
    }
    assert_eq!(
        v[6],
        [
            s.cloud[0] as f32,
            s.cloud[1] as f32,
            s.cloud[2] as f32,
            2400.
        ]
    );
    assert_eq!(
        v[7],
        [
            s.exposure as f32,
            s.night as f32,
            s.dark as f32,
            s.windows as f32
        ]
    );
    let mut bad = s;
    bad.sun_direction = [0.; 3];
    assert!(LightingUniform::from_snapshot(&bad).is_err());
    bad = s;
    bad.sun_radiance[1] = f64::MAX;
    assert!(LightingUniform::from_snapshot(&bad).is_err());
    bad = s;
    bad.cloud[2] = f64::NAN;
    assert!(LightingUniform::from_snapshot(&bad).is_err());
    bad = s;
    bad.hemi_ground[0] = -1.;
    assert!(LightingUniform::from_snapshot(&bad).is_err());
    let mut boundary = s;
    boundary.cloud[0] = 1. - 1e-12;
    assert!(LightingUniform::from_snapshot(&boundary).is_ok());
}
#[test]
fn native_and_portable_aggregate_limits_and_format_failures_are_explicit() {
    for l in [
        wgpu::Limits::default(),
        wgpu::Limits::downlevel_webgl2_defaults(),
    ] {
        let b = validate_limits(&l).unwrap();
        assert_eq!(b, LightingBytes::SOURCE);
        assert_eq!(b.total(), 66688);
        assert_eq!(b.textures(), 66560);
    }
    assert_eq!(STATIC_SOURCE_BYTES, 66560);
    for which in 0..9 {
        let mut l = wgpu::Limits::default();
        match which {
            0 => l.max_bind_groups = 3,
            1 => l.max_bindings_per_bind_group = 4,
            2 => l.max_uniform_buffers_per_shader_stage = 3,
            3 => l.max_sampled_textures_per_shader_stage = 3,
            4 => l.max_samplers_per_shader_stage = 2,
            5 => l.max_texture_dimension_2d = 255,
            6 => l.max_uniform_buffer_binding_size = 127,
            7 => l.max_bind_groups_plus_vertex_buffers = 5,
            _ => l.max_buffers_and_acceleration_structures_per_shader_stage = 3,
        };
        assert!(validate_limits(&l).is_err());
    }
    let valid = wgpu::TextureFormatFeatures {
        allowed_usages: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        flags: wgpu::TextureFormatFeatureFlags::FILTERABLE,
    };
    assert!(validate_formats(valid, valid).is_ok());
    let mut bad = valid;
    bad.flags = wgpu::TextureFormatFeatureFlags::empty();
    assert!(validate_formats(bad, valid).is_err());
    bad = valid;
    bad.allowed_usages = wgpu::TextureUsages::TEXTURE_BINDING;
    assert!(validate_formats(valid, bad).is_err());
}
#[test]
fn retained_group_and_sampler_state_match_source_and_entire_node_chrome_cloud_table() {
    let entries = layout_entries();
    for (i, e) in entries.iter().enumerate() {
        assert_eq!(e.binding, i as u32);
        assert_eq!(e.visibility, wgpu::ShaderStages::FRAGMENT);
        assert_eq!(e.count, None);
    }
    assert_eq!(
        entries[0].ty,
        wgpu::BindingType::Buffer {
            ty: wgpu::BufferBindingType::Uniform,
            has_dynamic_offset: false,
            min_binding_size: wgpu::BufferSize::new(128)
        }
    );
    for repeat in [false, true] {
        let s = sampler(repeat);
        let wrap = if repeat {
            wgpu::AddressMode::Repeat
        } else {
            wgpu::AddressMode::ClampToEdge
        };
        assert_eq!(s.address_mode_u, wrap);
        assert_eq!(s.address_mode_v, wrap);
        assert_eq!(s.min_filter, wgpu::FilterMode::Linear);
        assert_eq!(s.mag_filter, wgpu::FilterMode::Linear);
        assert_eq!(s.lod_min_clamp, 0.);
        assert_eq!(s.lod_max_clamp, 0.);
        assert_eq!(s.anisotropy_clamp, 1);
    }
    let f: serde_json::Value = serde_json::from_slice(
        &sop_world::unpack(include_bytes!(
            "../../../tests/fixtures/cloud-source.json.gz"
        ))
        .unwrap(),
    )
    .unwrap();
    assert_eq!(f["three"], "187");
    assert_eq!(f["node"]["sha256"], f["chrome"]["sha256"]);
    assert_eq!(f["chrome"]["version"]["product"], "Chrome/158.0.8127.89");
    assert_eq!(f["chrome"]["version"]["jsVersion"], "15.8.62.31");
    assert_eq!(f["r8"].as_array().unwrap().len(), 65536);
    for (a, b) in CLOUD_R8.iter().zip(f["r8"].as_array().unwrap()) {
        assert_eq!(u64::from(*a), b.as_u64().unwrap());
    }
    assert_eq!(
        f["sampler"],
        serde_json::json!({"width":256,"height":256,"format":1028,"type":1009,"wrap_s":1000,"wrap_t":1000,"min":1006,"mag":1006,"mips":false,"flip_y":false,"unpack_alignment":1,"color_space":""})
    );
}
#[test]
fn preparation_future_is_send_without_running_device_work() {
    fn send(_: impl std::future::Future<Output = anyhow::Result<ReadyLighting>> + Send) {}
    fn check(r: &Renderer, u: &LightingUniform) {
        send(r.prepare_lighting(u));
    }
    let _: fn(&Renderer, &LightingUniform) = check;
}
