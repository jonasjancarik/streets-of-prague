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
    let (p, s) = counted(|| a::CanonicalFacadeAtlas::decode_source(COLOR, MASK).unwrap());
    assert_eq!(p.rgba_layers().len(), a::BASE_BYTES);
    assert_eq!(s.live, a::BASE_BYTES);
    assert_eq!(p.retained_cpu_bytes(), s.live + std::mem::size_of_val(&p));
    assert!(s.peak + COLOR.len() + MASK.len() <= a::PREPARATION_BYTES);
    assert!(s.peak + COLOR.len() + MASK.len() <= a::CANONICAL_SOURCE_PREPARATION_BYTES);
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
#[ignore="requires actual canonical Source materials; SOP_NATIVE_PUBLIC"]
fn actual_r190_material_recovery_decodes_inside_same_cache_and_restores_scene(){
    use sop_world::{AssetSource,streaming::{Budget,Cache}};
    use std::{future::Future,path::PathBuf,task::{Context,Poll,Waker}};
    struct Files(PathBuf);
    impl AssetSource for Files{async fn read(&self,p:&str)->anyhow::Result<Vec<u8>>{let pinned=self.0.join("e0af0444").join(p);Ok(std::fs::read(if pinned.is_file(){pinned}else{self.0.join(p)})?)}}
    fn ready<F:Future>(f:F)->F::Output{let mut f=std::pin::pin!(f);match f.as_mut().poll(&mut Context::from_waker(Waker::noop())){Poll::Ready(v)=>v,Poll::Pending=>panic!("immediate canonical files")}}
    let files=Files(PathBuf::from(std::env::var_os("SOP_NATIVE_PUBLIC").unwrap()));
    let cold=sop_render::source_material_assets::Prepared::cold_bound()+sop_render::source_material_assets::META_CPU_BYTES;
    assert_eq!(cold,226_793_518);assert_eq!(a::PREPARATION_BYTES,256*1024*1024);
    assert_eq!(a::CANONICAL_SOURCE_READER,"image0.25.8/image-webp0.2.4 WebPDecoder");
    use sop_render::native_passages::assets as passage;
    // The existing material owner pays these resources before the same cold
    // and replacement-renderer constructor. Its largest immutable Queue band
    // and GPU-preparation child already cover this later sequential family.
    assert_eq!(passage::GPU_BYTES,5_592_820);
    assert!(passage::GPU_BYTES+2*passage::CPU_BYTES as u64+8<=passage::PREPARATION_BYTES);
    assert!(passage::PREPARATION_BYTES<=sop_render::source_material_assets::GPU_PREPARATION_CPU_BYTES as u64);
    assert!(passage::GPU_BYTES<=sop_render::source_material_assets::Prepared::upload_overlap_bound());
    let m=wgpu::naga::front::wgsl::parse_str(&sop_render::native_passages::shader().unwrap()).unwrap();
    wgpu::naga::valid::Validator::new(wgpu::naga::valid::ValidationFlags::all(),wgpu::naga::valid::Capabilities::empty()).validate(&m).unwrap();
    let mut wrong=std::fs::read(files.0.join("passage-finishes.webp")).unwrap();wrong[0]^=1;

    assert!(passage::Prepared::decode(&wrong).is_err());drop(wrong);
    use sop_render::source_material_assets::{STOCK_CPU_DELTA,STOCK_GPU_DELTA};
    let gpu_cache=Cache::<()>::new(Budget{gpu_bytes:512*1024*1024+STOCK_GPU_DELTA,..Default::default()}).unwrap();
    let current=gpu_cache.reserve_temporary_gpu(491_489_618+20_556_500+22_369_628).unwrap();
    let kit=gpu_cache.reserve_temporary_gpu(passage::GPU_BYTES as usize).unwrap();
    assert_eq!(gpu_cache.counts().external_gpu_bytes,523_231_086+STOCK_GPU_DELTA);
    drop((kit,current));assert_eq!(gpu_cache.counts().external_gpu_bytes,0);
    for (label,used,shapes) in [("R190",571_530_791,12_893_128),("R193",631_049_065,63_624_624)]{
    let cache=Cache::<()>::new(Budget{cpu_bytes:768*1024*1024+STOCK_CPU_DELTA,..Default::default()}).unwrap();
    let full=152_124_960;let other=cache.reserve_temporary_cpu(used-full).unwrap();
    let mut scene=cache.reserve_temporary_cpu(full).unwrap();
    let base=cache.cpu_headroom();let unused=125*1024*1024-shapes;
    if label=="R193"{assert_eq!(base,174_257_303+STOCK_CPU_DELTA);assert!(cold<=174_257_303+unused);assert_eq!(unused,67_447_376);assert!(299_906_880-base>unused,"historical invoice cannot legally borrow enough R193 shape room");}
    let borrowed=cold.saturating_sub(base);assert!(borrowed<=unused);
    let mut permit=cache.reserve_temporary_cpu(base.min(cold)).unwrap();scene.move_bytes_to(&mut permit,borrowed).unwrap();
    let (pixels,allocation)=counted(||ready(sop_render::source_material_assets::Prepared::fetch(&files,8192)).unwrap());
    // Includes every sequential raw file, pinned decoder allocation and old
    // retained family at the actual full production fetch boundary. META pays
    // the same fixed outer/Arc/request headers before any pixels escape.
    assert!(allocation.peak+sop_render::source_material_assets::META_CPU_BYTES<=cold);
    let retained=pixels.retained_bytes()+sop_render::source_material_assets::META_CPU_BYTES;
    assert!(retained<=base,"complete actual pixels must fit beside the restored Scene charge");
    let total=cache.counts().cpu_bytes;permit.move_bytes_to(&mut scene,borrowed).unwrap();assert_eq!(scene.bytes(),full);assert_eq!(cache.counts().cpu_bytes,total);
    permit.shrink_to(retained).unwrap();
    // Same next Host recovery phase: completed pixels stay paid beside all
    // simultaneous material, rain/snow and portable volume CPU children.
    // This is a CPU admission proof, not a Queue/device acknowledgement.
    let gpu=cache.reserve_temporary_cpu(sop_render::source_material_assets::GPU_PREPARATION_CPU_BYTES).unwrap();
    let precipitation=cache.reserve_temporary_cpu(sop_render::precipitation::PREPARATION_CPU_BYTES).unwrap();
    let volume=cache.reserve_temporary_cpu(sop_render::local_mist::PORTABLE_PREPARATION_CPU_BYTES).unwrap();
    let prepare_head=cache.cpu_headroom();drop((gpu,precipitation,volume));
    assert_eq!(pixels.atlas.rgba_layers().len(),a::BASE_BYTES);assert!(pixels.atlas.rgba_layers().as_chunks::<4>().0.iter().any(|p|p[3]!=0));
    assert_eq!(pixels.passages.retained_bytes(),sop_render::native_passages::assets::CPU_BYTES);
    assert!(prepare_head>0);assert_eq!(retained,136_591_456+STOCK_CPU_DELTA);
    eprintln!("actual {label} canonical materials reader={}: cold={cold} peak={} meta={} base={base} unused_shape={unused} borrowed={borrowed} loan_margin={} retained={retained} scene={} final_head={} simultaneous_gpu_preparation_head={prepare_head}",a::CANONICAL_SOURCE_READER,allocation.peak,sop_render::source_material_assets::META_CPU_BYTES,unused-borrowed,scene.bytes(),cache.cpu_headroom());
    drop(pixels);drop(permit);assert_eq!(cache.counts().cpu_bytes,used);
    drop((scene,other));assert_eq!(cache.counts().cpu_bytes,0);
    }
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
