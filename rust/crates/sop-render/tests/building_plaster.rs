#[allow(dead_code)] // Same cold acknowledgement used by the included mip producer.
#[path = "../src/gpu_ready.rs"]
mod gpu_ready;
#[path = "../src/building_plaster_base.rs"]
mod building_plaster_base;
#[path = "../src/building_plaster_mips.rs"]
mod building_plaster_mips;
#[path = "../src/canonical_hash.rs"]
mod canonical_hash;
#[allow(dead_code)] // include-only carrier exercises a subset of device-loss helpers
#[path = "../src/device_loss.rs"]
mod device_loss;
use building_plaster_base::*;
use building_plaster_mips as m;
use std::{
    alloc::{GlobalAlloc, Layout, System},
    cell::Cell,
    sync::Arc,
};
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
const ENCODED: &[u8] = include_bytes!("../../../../public/street-plaster.webp");
#[test]
fn exact_canonical_base_upload_orientation_and_measured_decode_overlap() {
    let (_, s) = counted(|| CanonicalPlasterBase::validate_encoded(ENCODED, 2048).unwrap());
    assert_eq!(s.allocations, 0);
    let (p, s) = counted(|| CanonicalPlasterBase::decode(ENCODED, 2048).unwrap());
    assert_eq!(p.rgba_upload().len(), BASE_BYTES);
    assert_eq!(canonical_hash::sha256(p.rgba_upload()), UPLOAD_SHA256);
    assert_eq!(p.source_version(), SOURCE_VERSION);
    assert_eq!(s.live + std::mem::size_of_val(&p), p.retained_cpu_bytes());
    assert!(s.peak + ENCODED_BYTES < CANONICAL_DECODE_REGRESSION_BUDGET);
    assert_eq!(s.peak, 2_867_200);
    assert_eq!(s.live, BASE_BYTES);
    assert_eq!(WIDTH, 640);
    assert_eq!(LEVELS, 10);
    assert_eq!(MIP_BYTES, 2_184_520);
    let mut changed = ENCODED.to_vec();
    for i in [0, 4, 12, 20, 64, ENCODED_BYTES - 1] {
        changed[i] ^= 1;
        let (r, s) = counted(|| CanonicalPlasterBase::decode(&changed, 2048));
        assert!(r.is_err());
        assert!(s.peak < 1024, "decoder must not be invoked");
        changed[i] ^= 1;
    }
    assert!(CanonicalPlasterBase::decode(&ENCODED[..ENCODED_BYTES - 1], 2048).is_err());
    assert!(CanonicalPlasterBase::decode(ENCODED, 639).is_err());
    assert_eq!(canonical_hash::sha256(ENCODED), ENCODED_SHA256);
    println!(
        "canonical base requested heap peak={} + encoded overlap={}; retained pixels={} metadata={}; allocations={}; no CPU mips/GPU claim",
        s.peak,
        ENCODED_BYTES,
        s.live,
        std::mem::size_of_val(&p),
        s.allocations
    );
}
fn format() -> wgpu::TextureFormatFeatures {
    wgpu::TextureFormatFeatures {
        allowed_usages: m::USAGES,
        flags: wgpu::TextureFormatFeatureFlags::FILTERABLE,
    }
}
#[test]
fn bounded_mip_plan_native_portable_format_sampling_and_downlevel_requirements() {
    for l in [
        wgpu::Limits::default(),
        wgpu::Limits::downlevel_webgl2_defaults(),
    ] {
        assert_eq!(m::validate_limits(&l).unwrap(), m::PLAN);
    }
    for l in [
        wgpu::Limits {
            max_texture_dimension_2d: 639,
            ..Default::default()
        },
        wgpu::Limits {
            max_uniform_buffer_binding_size: 3,
            ..Default::default()
        },
        wgpu::Limits {
            max_color_attachment_bytes_per_sample: 7,
            ..Default::default()
        },
        wgpu::Limits {
            max_inter_stage_shader_variables: 1,
            ..Default::default()
        },
    ] {
        assert!(m::validate_limits(&l).is_err());
    }
    let full = wgpu::DownlevelFlags::all();
    assert!(m::validate_format(format(), full).is_ok());
    for missing in [
        wgpu::DownlevelFlags::ANISOTROPIC_FILTERING,
        wgpu::DownlevelFlags::NON_POWER_OF_TWO_MIPMAPPED_TEXTURES,
    ] {
        assert!(m::validate_format(format(), full - missing).is_err());
    }
    for usage in [
        wgpu::TextureUsages::COPY_SRC,
        wgpu::TextureUsages::COPY_DST,
        wgpu::TextureUsages::RENDER_ATTACHMENT,
        wgpu::TextureUsages::TEXTURE_BINDING,
    ] {
        let mut f = format();
        f.allowed_usages -= usage;
        assert!(m::validate_format(f, full).is_err());
    }
    let mut f = format();
    f.flags = wgpu::TextureFormatFeatureFlags::empty();
    assert!(m::validate_format(f, full).is_err());
    assert_eq!(m::PLAN.uploaded_base_bytes, 1_638_400);
    assert_eq!(m::PLAN.retained_texture_bytes, 2_184_520);
    assert_eq!(m::PLAN.temporary_uniform_bytes, 16);
    assert_eq!(m::PLAN.passes, 9);
    assert_eq!(m::PLAN.temporary_views, 18);
    assert_eq!(m::PLAN.temporary_binds, 9);
    assert_eq!(m::PLAN.temporary_bundles, 0);
    assert_eq!(m::PREPARATION_WAIT, std::time::Duration::from_secs(30));
    let s = m::mip_sampler();
    assert_eq!(s.min_filter, wgpu::FilterMode::Linear);
    assert_eq!(s.mag_filter, wgpu::FilterMode::Nearest);
    assert_eq!(s.mipmap_filter, wgpu::MipmapFilterMode::Nearest);
    assert_eq!(s.address_mode_u, wgpu::AddressMode::ClampToEdge);
    assert_eq!(s.address_mode_v, wgpu::AddressMode::ClampToEdge);
    assert_eq!(s.anisotropy_clamp, 1);
    assert_eq!(s.lod_min_clamp, 0.);
    assert_eq!(s.lod_max_clamp, 32.);
    let s = m::material_sampler();
    assert_eq!(s.anisotropy_clamp, 4);
    assert_eq!(s.address_mode_u, wgpu::AddressMode::Repeat);
    assert_eq!(s.address_mode_v, wgpu::AddressMode::Repeat);
    assert_eq!(s.mag_filter, wgpu::FilterMode::Linear);
    assert_eq!(s.mipmap_filter, wgpu::MipmapFilterMode::Linear);
    for i in 0..9 {
        let src = m::source_view(i).unwrap();
        let dst = m::destination_view(i + 1).unwrap();
        assert_eq!(src.dimension, Some(wgpu::TextureViewDimension::D2Array));
        assert_eq!(dst.dimension, Some(wgpu::TextureViewDimension::D2));
        assert_eq!(src.base_mip_level, i);
        assert_eq!(dst.base_mip_level, i + 1);
        assert_eq!(src.mip_level_count, Some(1));
        assert_eq!(dst.mip_level_count, Some(1));
        assert_eq!(src.array_layer_count, Some(1));
    }
    assert!(m::source_view(9).is_err());
    assert!(m::destination_view(0).is_err());
    assert!(m::destination_view(10).is_err());
    assert_eq!(m::layout_entries().map(|e| e.binding), [0, 1, 2]);
    assert_eq!(m::FORMAT, wgpu::TextureFormat::Rgba8Unorm);
}
#[test]
fn literal_shader_parses_validates_and_retains_implicit_sampling_array_and_flat_layer() {
    let module = wgpu::naga::front::wgsl::parse_str(m::WGSL).unwrap();
    wgpu::naga::valid::Validator::new(
        wgpu::naga::valid::ValidationFlags::all(),
        wgpu::naga::valid::Capabilities::empty(),
    )
    .validate(&module)
    .unwrap();
    assert_eq!(module.entry_points.len(), 2);
    assert!(
        m::WGSL
            .contains("textureSample( img2dArray, imgSampler, Varys.vTex, Varys.vBaseArrayLayer )")
    );
    assert!(m::WGSL.contains("@interpolate(flat, either)"));
    assert!(!m::WGSL.contains("textureSampleLevel"));
    assert!(!m::WGSL.contains("textureLoad"));
}
#[test]
fn gpu_api_owner_accessors_and_send_are_compile_checked_without_a_device() {
    fn access(r: &m::ReadyPlaster, o: &Arc<()>) {
        let _ = r.check_owner(o);
        let _ = (r.texture(), r.mip_count(), r.source_version(), r.plan());
    }
    fn signature(
        d: &wgpu::Device,
        q: &wgpu::Queue,
        o: &Arc<()>,
        loss: &device_loss::DeviceLossState,
        b: &CanonicalPlasterBase,
    ) {
        #[cfg(not(target_arch = "wasm32"))]
        fn send<T: Send>(_: T) {}
        let future = m::prepare(d, q, o, loss, b, format(), wgpu::DownlevelFlags::all());
        #[cfg(not(target_arch = "wasm32"))]
        send(future);
        #[cfg(target_arch = "wasm32")]
        std::mem::drop(future);
    }
    let _ = access;
    let _ = signature;
    let _ = device_loss::DeviceLossState::install_at_creation;
    let _ = device_loss::DeviceLossState::is_lost;
    let _ = device_loss::DeviceLossState::poll_and_check;
}
