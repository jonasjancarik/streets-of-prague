use sop_render::shop_signs as a;
use std::{
    alloc::{GlobalAlloc, Layout, System},
    cell::Cell,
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

#[test]
fn exact_source_print_words_rows_and_decode_envelope() {
    let source = include_str!("../../../../src/facadeFinishes.ts").replace("\r\n", "\n");
    assert_eq!(
        sop_world::asset_hash::sha256(source.as_bytes()),
        a::SOURCE_SHA256
    );
    assert_eq!(a::WORDS[3], "KERAMIKA");
    assert_eq!(a::WORDS.len(), 32);
    let (p, s) = counted(|| a::PreparedShopSigns::embedded().unwrap());
    assert_eq!(p.rgba().len(), a::BASE_BYTES);
    assert!(s.peak + a::PreparedShopSigns::encoded().len() <= a::PREPARATION_BYTES);
    println!(
        "shop-sign decode peak={} encoded={} retained={} allocations={}",
        s.peak,
        a::PreparedShopSigns::encoded().len(),
        s.live,
        s.allocations
    );
    assert!(
        p.rgba()
            .as_chunks::<4>()
            .0
            .iter()
            .all(|p| p[0] == p[1] && p[1] == p[2] && p[3] == 255)
    );
    for row in 0..32 {
        let lo = (31 - row) * 64 * 512 * 4;
        let hi = lo + 64 * 512 * 4;
        assert!(
            p.rgba()[lo..hi]
                .as_chunks::<4>()
                .0
                .iter()
                .filter(|p| p[0] > 128)
                .count()
                > 100,
            "source word row {row} has no ink"
        );
    }
    let (_, warm) = counted(|| a::PreparedShopSigns::embedded().unwrap());
    assert!(warm.peak + a::PreparedShopSigns::encoded().len() <= a::PREPARATION_BYTES);
    let mut bad = a::PreparedShopSigns::encoded().to_vec();
    bad[32] ^= 1;
    let (err, s) = counted(|| a::PreparedShopSigns::decode(&bad));
    assert!(err.is_err() && s.peak < 1024);
    assert!(a::PreparedShopSigns::decode(&bad[..40]).is_err());
    assert_eq!(
        (0..a::LEVELS)
            .map(|l| u64::from((a::WIDTH >> l).max(1)) * u64::from((a::HEIGHT >> l).max(1)) * 4)
            .sum::<u64>(),
        a::GPU_BYTES
    );
}

#[test]
fn actual_sign_shader_and_single_raw_format_validate_without_device() {
    let code = sop_render::native_shop_signs::shader();
    let m = wgpu::naga::front::wgsl::parse_str(&code)
        .unwrap_or_else(|e| panic!("{}", e.emit_to_string(&code)));
    wgpu::naga::valid::Validator::new(
        wgpu::naga::valid::ValidationFlags::all(),
        wgpu::naga::valid::Capabilities::empty(),
    )
    .validate(&m)
    .unwrap();
    assert!(m.entry_points.iter().any(|e| e.name == "fs_shop_signs"));
    assert_eq!(
        sop_render::native_shop_signs::MASK_FORMAT,
        sop_render::native_masonry::MASK_FORMAT
    );
    assert_eq!(
        sop_render::native_shop_signs::MASK_FORMAT,
        wgpu::TextureFormat::Rgba8Unorm
    );
    sop_render::native_shop_signs::validate_limits(&wgpu::Limits::default()).unwrap();
    let low = wgpu::Limits {
        max_samplers_per_shader_stage: 7,
        ..Default::default()
    };
    assert!(sop_render::native_shop_signs::validate_limits(&low).is_err());
    fn send(r: &mut sop_render::Renderer, p: &a::PreparedShopSigns) {
        fn is_send(_: impl Send) {}
        is_send(r.prepare_native_shop_signs(p));
    }
    let _ = send;
}
