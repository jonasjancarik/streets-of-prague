use sop_render::masonry_mask as a;
use std::{
    alloc::{GlobalAlloc, Layout, System},
    cell::Cell,
};
const MASK: &[u8] = include_bytes!("../../../../public/e0af0444/street-facade-masks.webp");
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
fn canonical_decode_resource_envelope_and_distinct_source_channels() {
    let (_, s) = counted(|| a::CanonicalMasonryMask::validate_encoded(MASK).unwrap());
    assert_eq!(s.allocations, 0);
    let (p, s) = counted(|| a::CanonicalMasonryMask::decode(MASK).unwrap());
    assert_eq!(p.rgba().len(), a::BASE_BYTES);
    assert_eq!(s.live, a::BASE_BYTES);
    assert!(s.peak + MASK.len() <= a::PREPARATION_BYTES);
    assert!(p.rgba().as_chunks::<4>().0.iter().any(|p| p[0] != p[1]));
    println!(
        "canonical masonry mask peak={} encoded={} retained={} allocations={}",
        s.peak,
        MASK.len(),
        s.live,
        s.allocations
    );
    let (_, warm) = counted(|| a::CanonicalMasonryMask::decode(MASK).unwrap());
    assert!(warm.peak + MASK.len() <= a::PREPARATION_BYTES);
    let mut bad = MASK.to_vec();
    bad[32] ^= 1;
    let (result, s) = counted(|| a::CanonicalMasonryMask::decode(&bad));
    assert!(result.is_err() && s.peak < 1024);
    assert!(a::CanonicalMasonryMask::decode(&MASK[..MASK.len() - 1]).is_err());
    let bytes = (0..a::LEVELS)
        .map(|l| u64::from((a::WIDTH >> l).max(1)) * u64::from((a::HEIGHT >> l).max(1)) * 4)
        .sum::<u64>();
    assert_eq!(bytes, a::GPU_BYTES);
}

#[test]
fn actual_source_masonry_shader_and_aggregate_caps_validate_without_device() {
    const {
        assert!(
            sop_render::native_masonry::PREPARATION_PAYLOAD_BYTES
                <= sop_render::native_masonry::PREPARATION_BYTES
        );
    }
    assert_eq!(
        sop_render::native_masonry::MASK_FORMAT,
        wgpu::TextureFormat::Rgba8Unorm,
        "Source mask NoColorSpace applies to allocation AND mip render target"
    );
    let code = sop_render::native_masonry::shader();
    let module = wgpu::naga::front::wgsl::parse_str(&code)
        .unwrap_or_else(|e| panic!("{}", e.emit_to_string(&code)));
    wgpu::naga::valid::Validator::new(
        wgpu::naga::valid::ValidationFlags::all(),
        wgpu::naga::valid::Capabilities::empty(),
    )
    .validate(&module)
    .unwrap();
    assert!(module.entry_points.iter().any(|e| e.name == "fs_masonry"));
    assert!(!module.entry_points.iter().any(|e| e.name == "fs_windows"));
    sop_render::native_masonry::validate_limits(&wgpu::Limits::default()).unwrap();
    let small = wgpu::Limits {
        max_texture_dimension_2d: 2048,
        ..Default::default()
    };
    assert!(sop_render::native_masonry::validate_limits(&small).is_err());
    fn send(r: &mut sop_render::Renderer, m: &a::CanonicalMasonryMask) {
        fn is_send(_: impl Send) {}
        is_send(r.prepare_native_masonry(m));
    }
    let _ = send;
}
