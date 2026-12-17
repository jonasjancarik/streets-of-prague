use sop_render::{
    display_textures::{self, CanonicalDisplayTextures},
    lighting::*,
    native_display, native_stone,
    shared_lighting::LightingUniform,
};
use std::{
    alloc::{GlobalAlloc, Layout, System},
    cell::Cell,
};
#[path = "support/shader_math.rs"]
mod shader_math;
const SHOPS: &[u8] = include_bytes!("../../../../public/e0af0444/shop-displays.webp");
const STRIPS: &[u8] = include_bytes!("../../../../public/reflections.webp");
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
fn canonical_source_texture_bytes_decode_overlap_and_limits() {
    let (_, s) =
        counted(|| CanonicalDisplayTextures::validate_encoded(SHOPS, STRIPS, 8192).unwrap());
    assert_eq!(s.allocations, 0);
    let (p, s) = counted(|| CanonicalDisplayTextures::decode(SHOPS, STRIPS, 8192).unwrap());
    assert_eq!(p.shops().len(), 1024 * 5120 * 4);
    assert_eq!(p.strips().len(), 1024 * 896 * 4);
    assert_eq!(s.live, display_textures::BASE_BYTES);
    assert_eq!(p.retained_cpu_bytes(), s.live + std::mem::size_of_val(&p));
    assert!(
        s.peak + SHOPS.len() + STRIPS.len() < display_textures::CANONICAL_DECODE_REGRESSION_BYTES
    );
    assert!(
        p.strips().as_chunks::<4>().0.iter().any(|p| p[3] != 255),
        "source directional alpha must be retained"
    );
    println!(
        "canonical display decode peak={} encoded overlap={} retained={} allocations={}",
        s.peak,
        SHOPS.len() + STRIPS.len(),
        s.live,
        s.allocations
    );
    let mut changed = SHOPS.to_vec();
    let end = changed.len() - 1;
    changed[end] ^= 1;
    let (r, s) = counted(|| CanonicalDisplayTextures::decode(&changed, STRIPS, 8192));
    assert!(r.is_err());
    assert!(s.peak < 1024);
    assert!(CanonicalDisplayTextures::decode(SHOPS, &STRIPS[..STRIPS.len() - 1], 2048).is_err());
    assert!(CanonicalDisplayTextures::validate_encoded(SHOPS, STRIPS, 5119).is_err());
    let bytes = |mut w: u64, mut h: u64| {
        let mut sum = 0;
        loop {
            sum += w * h * 4;
            if w == 1 && h == 1 {
                break;
            }
            w = (w / 2).max(1);
            h = (h / 2).max(1);
        }
        sum
    };
    assert_eq!(
        bytes(1024, 5120) + bytes(1024, 896),
        display_textures::GPU_TEXTURE_BYTES
    );
}
fn camera() -> sop_core::Camera {
    sop_core::Camera {
        eye: [1., 2., 3.],
        target: [2., 1., -5.],
        up: [0., 1., 0.],
        fov: 55.,
        near: 0.055,
    }
}
fn light(sec: f64) -> LightingUniform {
    LightingUniform::from_snapshot(
        &source_lighting(
            SourceLightingInput {
                sec_of_day: sec,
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
    .unwrap()
}
#[test]
fn display_snapshot_and_shader_layout_have_no_frame_allocation() {
    let c = camera();
    let l = light(43200.);
    let stone = native_stone::NativeStoneFrame::new(c, 1.25, &l, 0.3, true).unwrap();
    let (_, s) = counted(|| {
        for _ in 0..64 {
            let display = native_display::NativeDisplayFrame::new(stone, true);
            display.check(stone.camera(), &l).unwrap();
            let f: &[f32] = bytemuck::cast_slice(display.uniform_bytes());
            assert_eq!(f, [0., 0., 0., 0., 0.3, 1., 0., 0.]);
        }
    });
    assert_eq!(s.allocations, 0);
    let d = native_display::NativeDisplayFrame::new(stone, false);
    assert!(
        d.check(&sop_render::CameraUniform::new(c, 1.3), &l)
            .is_err()
    );
    assert!(d.check(stone.camera(), &light(70000.)).is_err());
    let m = wgpu::naga::front::wgsl::parse_str(native_display::WGSL).unwrap();
    wgpu::naga::valid::Validator::new(
        wgpu::naga::valid::ValidationFlags::all(),
        wgpu::naga::valid::Capabilities::empty(),
    )
    .validate(&m)
    .unwrap();
    assert_eq!(std::mem::size_of::<native_display::DisplayUniform>(), 32);
    native_display::validate_limits(&wgpu::Limits::default()).unwrap();
    for l in [
        wgpu::Limits {
            max_sampled_textures_per_shader_stage: 6,
            ..Default::default()
        },
        wgpu::Limits {
            max_bindings_per_bind_group: 7,
            ..Default::default()
        },
        wgpu::Limits {
            max_samplers_per_shader_stage: 4,
            ..Default::default()
        },
    ] {
        assert!(native_display::validate_limits(&l).is_err());
    }
    let shop = native_display::sampler(false);
    let strip = native_display::sampler(true);
    assert_eq!(shop.anisotropy_clamp, 4);
    assert_eq!(strip.anisotropy_clamp, 1);
    assert_eq!(strip.address_mode_u, wgpu::AddressMode::Repeat);
    assert_eq!(strip.address_mode_v, wgpu::AddressMode::ClampToEdge);
    assert_eq!(shop.mipmap_filter, wgpu::MipmapFilterMode::Linear);
}
#[test]
fn executed_source_room_ray_plan_matches_actual_wgsl_helper() {
    use shader_math::{Value as V, run};
    let source: serde_json::Value = serde_json::from_slice(include_bytes!(
        "../../../tests/fixtures/display-material.json"
    ))
    .unwrap();
    let m = wgpu::naga::front::wgsl::parse_str(native_display::WGSL).unwrap();
    let vector = |v: &serde_json::Value| {
        V::vector(
            &v.as_array()
                .unwrap()
                .iter()
                .map(|v| v.as_f64().unwrap())
                .collect::<Vec<_>>(),
        )
    };
    for c in source["cases"].as_array().unwrap() {
        let input = &c["input"];
        let raw = input["facade"].as_array().unwrap();
        let f = [
            raw[0].as_f64().unwrap(),
            raw[1].as_f64().unwrap(),
            raw[2].as_f64().unwrap() % 1024.,
            raw[3].as_f64().unwrap(),
        ];
        let closed = run(
            &m,
            "shutter_at",
            &[
                V::vector(&f),
                V::float(c["output"]["bays"].as_f64().unwrap()),
                V::float(input["windows"].as_f64().unwrap()),
            ],
        )
        .components()[0];
        assert!((closed - c["output"]["shutter"].as_f64().unwrap() as f32).abs() < 2e-6);
        let color = run(
            &m,
            "display_color",
            &[
                V::float(f[1]),
                V::float(input["detail"][1].as_f64().unwrap()),
                V::float(input["wet"].as_f64().unwrap()),
                V::Float(closed),
            ],
        )
        .components();
        for (i, a) in color.iter().enumerate() {
            let b = c["output"]["color"][i].as_f64().unwrap() as f32;
            assert!((a - b).abs() < 2e-6, "display base source {a} != {b}");
        }
        let t = &c["output"]["trace"][0];
        let result = run(
            &m,
            "box_times",
            &[
                vector(&t["face"]),
                V::vector(&[
                    t["width"][0].as_f64().unwrap(),
                    t["height"][0].as_f64().unwrap(),
                ]),
                V::float(1.05),
                vector(&t["ray"]),
            ],
        )
        .components();
        for (a, k) in result.iter().zip(["tx", "ty", "tz", "travel"]) {
            let b = t[k][0].as_f64().unwrap() as f32;
            assert!(
                (a - b).abs() < 1e-5 + 2e-6 * b.abs(),
                "source {k}: {a} vs {b}"
            );
        }
        let p = run(&m, "pick", &[V::float(17.), V::float(-3.), V::float(10.)]).components()[0];
        assert_eq!(p, c["output"]["pick"].as_f64().unwrap() as f32);
        assert_eq!(c["output"]["color"][3].as_f64(), Some(1.));
    }
    assert!(
        source["cases"]
            .as_array()
            .unwrap()
            .iter()
            .any(|c| c["output"]["shutter"] == 1.)
    );
    assert!(
        source["cases"]
            .as_array()
            .unwrap()
            .iter()
            .any(|c| c["output"]["shutter"] == 0.)
    );
    let result = std::process::Command::new("node")
        .arg(
            std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
                .join("../../../scripts/rust-reference-display-material.mjs"),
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
fn display_prepare_future_is_send_without_running_a_device() {
    fn send<T: Send>(_: T) {}
    fn check(
        r: &mut sop_render::Renderer,
        a: &CanonicalDisplayTextures,
        f: &native_display::NativeDisplayFrame,
    ) {
        send(r.prepare_native_displays(a, f));
    }
    let _ = check
        as fn(
            &mut sop_render::Renderer,
            &CanonicalDisplayTextures,
            &native_display::NativeDisplayFrame,
        );
}
