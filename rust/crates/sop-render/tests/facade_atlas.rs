use sop_render::{facade_atlas as a, native_windows as w};
#[path = "support/shader_math.rs"]
mod shader_math;
use std::{
    alloc::{GlobalAlloc, Layout, System},
    cell::Cell,
};
const COLOR: &[u8] = include_bytes!("../../../../public/facades.webp");
const MASK: &[u8] = include_bytes!("../../../../public/facades-mask.webp");
#[derive(Clone, Copy, Default)]
struct Stats {
    on: bool,
    live: usize,
    peak: usize,
    allocations: usize,
}
thread_local! {static STATS:Cell<Stats>=const{Cell::new(Stats{on:false,live:0,peak:0,allocations:0})};}
struct Alloc;
fn plus(n: usize) {
    let _ = STATS.try_with(|c| {
        let mut s = c.get();
        if s.on {
            s.live += n;
            s.peak = s.peak.max(s.live);
            s.allocations += 1;
            c.set(s);
        }
    });
}
fn minus(n: usize) {
    let _ = STATS.try_with(|c| {
        let mut s = c.get();
        if s.on {
            s.live -= n;
            c.set(s);
        }
    });
}
unsafe impl GlobalAlloc for Alloc {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 {
        let p = unsafe { System.alloc(l) };
        if !p.is_null() {
            plus(l.size());
        }
        p
    }
    unsafe fn alloc_zeroed(&self, l: Layout) -> *mut u8 {
        let p = unsafe { System.alloc_zeroed(l) };
        if !p.is_null() {
            plus(l.size());
        }
        p
    }
    unsafe fn dealloc(&self, p: *mut u8, l: Layout) {
        minus(l.size());
        unsafe { System.dealloc(p, l) }
    }
    unsafe fn realloc(&self, p: *mut u8, l: Layout, n: usize) -> *mut u8 {
        let q = unsafe { System.realloc(p, l, n) };
        if !q.is_null() {
            minus(l.size());
            plus(n);
        }
        q
    }
}
#[global_allocator]
static ALLOC: Alloc = Alloc;
fn counted<T>(f: impl FnOnce() -> T) -> (T, Stats) {
    STATS.with(|c| {
        c.set(Stats {
            on: true,
            ..Stats::default()
        })
    });
    let out = f();
    let s = STATS.with(|c| {
        let s = c.get();
        c.set(Stats::default());
        s
    });
    (out, s)
}
#[test]
fn authenticated_source_atlas_is_bounded_sequential_and_retained_once() {
    let (_, s) = counted(|| a::CanonicalFacadeAtlas::validate_encoded(COLOR, MASK).unwrap());
    assert_eq!(s.allocations, 0);
    let (p, s) = counted(|| a::CanonicalFacadeAtlas::decode(COLOR, MASK).unwrap());
    assert_eq!(p.rgba_layers().len(), a::BASE_BYTES);
    assert_eq!(s.live, a::BASE_BYTES);
    assert_eq!(p.retained_cpu_bytes(), s.live + std::mem::size_of_val(&p));
    assert!(s.peak + COLOR.len() + MASK.len() <= a::PREPARATION_BYTES);
    assert!(p.rgba_layers().as_chunks::<4>().0.iter().any(|p| p[3] != 0));
    assert!(
        p.rgba_layers()
            .as_chunks::<4>()
            .0
            .iter()
            .any(|p| p[3] == 0 && p[0] > 0)
    );
    println!(
        "canonical atlas decode requested peak={} +encoded{};retained={};allocs={}",
        s.peak,
        COLOR.len() + MASK.len(),
        s.live,
        s.allocations
    );
    let mut bad = COLOR.to_vec();
    bad[64] ^= 1;
    let (r, s) = counted(|| a::CanonicalFacadeAtlas::decode(&bad, MASK));
    assert!(r.is_err());
    assert!(s.peak < 1024);
    assert!(a::CanonicalFacadeAtlas::decode(COLOR, &MASK[..MASK.len() - 1]).is_err());
    let mut bytes = 0;
    let (mut x, mut y) = (a::WIDTH as u64, a::HEIGHT as u64);
    for _ in 0..a::LEVELS {
        bytes += x * y * 4 * a::LAYERS as u64;
        x = (x / 2).max(1);
        y = (y / 2).max(1);
    }
    assert_eq!(bytes, a::GPU_BYTES);
}
#[test]
fn actual_source_tables_and_window_shader_are_valid_and_capped() {
    let m = wgpu::naga::front::wgsl::parse_str(w::WGSL).unwrap();
    wgpu::naga::valid::Validator::new(
        wgpu::naga::valid::ValidationFlags::all(),
        wgpu::naga::valid::Capabilities::empty(),
    )
    .validate(&m)
    .unwrap();
    w::validate_limits(&wgpu::Limits::default()).unwrap();
    for l in [
        wgpu::Limits {
            max_texture_array_layers: 143,
            ..Default::default()
        },
        wgpu::Limits {
            max_bindings_per_bind_group: 10,
            ..Default::default()
        },
        wgpu::Limits {
            max_uniform_buffer_binding_size: 2175,
            ..Default::default()
        },
        wgpu::Limits {
            max_sampled_textures_per_shader_stage: 7,
            ..Default::default()
        },
    ] {
        assert!(w::validate_limits(&l).is_err());
    }
    assert_eq!(w::sampler().anisotropy_clamp, 8);
    assert_eq!(w::sampler().address_mode_u, wgpu::AddressMode::ClampToEdge);
    let result = std::process::Command::new("node")
        .arg(
            std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
                .join("../../../scripts/rust-generate-facade-tables.mjs"),
        )
        .arg("--check")
        .output()
        .unwrap();
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
}
#[test]
fn native_window_prepare_is_send_without_running_a_device() {
    fn send<T: Send>(_: T) {}
    fn check(r: &mut sop_render::Renderer, a: &a::CanonicalFacadeAtlas, f: &w::NativeWindowFrame) {
        send(r.prepare_native_windows(a, f));
    }
    let _ = check as fn(&mut sop_render::Renderer, &a::CanonicalFacadeAtlas, &w::NativeWindowFrame);
}
#[test]
fn actual_source_layers_joinery_and_room_math_remain_faithful() {
    use shader_math::{Value as V, run};
    let j: serde_json::Value = serde_json::from_slice(include_bytes!(
        "../../../tests/fixtures/window-material.json"
    ))
    .unwrap();
    let m = wgpu::naga::front::wgsl::parse_str(w::WGSL).unwrap();
    let vector = |j: &serde_json::Value| {
        V::vector(
            &j.as_array()
                .unwrap()
                .iter()
                .map(|x| x.as_f64().unwrap())
                .collect::<Vec<_>>(),
        )
    };
    for c in j["cases"].as_array().unwrap() {
        for s in c["samples"].as_array().unwrap() {
            let layer = s["layer"].as_f64().unwrap();
            assert!((0. ..144.).contains(&layer) && layer.fract() == 0.);
            assert!(
                s["uv"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .all(|v| (0. ..=1.).contains(&v.as_f64().unwrap()))
            );
        }
        if c["input"]["kind"] == 5 {
            assert!(
                c["emission"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .all(|x| x.as_f64() == Some(0.))
            );
        }
        for r in c["rooms"].as_array().unwrap() {
            let value = run(
                &m,
                "room_at",
                &[
                    vector(&r["at"]),
                    vector(&r["size"]),
                    vector(&r["along"]),
                    vector(&r["ray"]),
                    vector(&r["n"]),
                    V::float(r["pick"][0].as_f64().unwrap()),
                ],
            )
            .components();
            for (i, a) in value.iter().enumerate() {
                let b = r["value"][i].as_f64().unwrap() as f32;
                assert!((a - b).abs() < 1e-5, "source room {a} vs {b}");
            }
        }
    }
    let result = std::process::Command::new("node")
        .arg(
            std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
                .join("../../../scripts/rust-reference-window-material.mjs"),
        )
        .arg("--check")
        .output()
        .unwrap();
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
}
#[test]
fn window_packet_derives_same_display_wet_relief_and_allocates_nothing() {
    use sop_render::{
        CameraUniform, lighting::*, native_display::NativeDisplayFrame,
        native_stone::NativeStoneFrame, shared_lighting::LightingUniform,
    };
    let camera = sop_core::Camera {
        eye: [1., 2., 3.],
        target: [2., 1., -5.],
        up: [0., 1., 0.],
        fov: 55.,
        near: 0.055,
    };
    let light = LightingUniform::from_snapshot(
        &source_lighting(
            SourceLightingInput {
                sec_of_day: 70000.,
                day_of_year: 150.,
                weather: LightingWeather {
                    cloud: 0.,
                    mist: 0.,
                    cover: 0.,
                    flash: 0.,
                },
                street: true,
                real_seconds: 0.,
                curve: true,
            },
            LightTune::SOURCE,
            GradeTune::SOURCE,
        )
        .unwrap(),
    )
    .unwrap();
    let display = NativeDisplayFrame::new(
        NativeStoneFrame::new(camera, 1.25, &light, 0.3, true).unwrap(),
        true,
    );
    let (_, s) = counted(|| {
        for _ in 0..64 {
            let f = w::NativeWindowFrame::new(display, true);
            f.check(&CameraUniform::new(camera, 1.25), &light).unwrap();
            assert_eq!(
                bytemuck::cast_slice::<_, f32>(f.uniform_bytes()),
                [0., 0., 0., 0., 0.3, 1., 1., 0.]
            );
        }
    });
    assert_eq!(s.allocations, 0);
    assert!(
        w::NativeWindowFrame::new(display, true)
            .check(&CameraUniform::new(camera, 1.4), &light)
            .is_err()
    );
}
