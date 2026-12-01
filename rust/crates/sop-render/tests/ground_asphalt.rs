use sop_render::native_asphalt::assets as a;
use std::{
    alloc::{GlobalAlloc, Layout, System},
    cell::Cell,
};
const MASK: &[u8] = include_bytes!("../../../../public/street-asphalt.webp");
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
    let (_, s) = counted(|| a::Prepared::validate_encoded(MASK).unwrap());
    assert_eq!(s.allocations, 0);
    let (p, s) = counted(|| a::Prepared::decode(MASK).unwrap());
    assert_eq!(p.scan().len(), a::SCAN_BYTES);
    assert_eq!(s.live, a::SCAN_BYTES + a::GRIT_BYTES);
    assert_eq!(p.grit().len(), a::GRIT_BYTES);
    assert!(s.peak + MASK.len() <= a::PREPARATION_BYTES);
    assert!(p.scan().as_chunks::<4>().0.iter().any(|p| p[0] != p[1]));
    println!(
        "canonical asphalt scan + GRIT peak={} encoded={} retained={} allocations={}",
        s.peak,
        MASK.len(),
        s.live,
        s.allocations
    );
    let (_, warm) = counted(|| a::Prepared::decode(MASK).unwrap());
    assert!(warm.peak + MASK.len() <= a::PREPARATION_BYTES);
    let mut bad = MASK.to_vec();
    bad[32] ^= 1;
    let (result, s) = counted(|| a::Prepared::decode(&bad));
    assert!(result.is_err() && s.peak < 1024);
    assert!(a::Prepared::decode(&MASK[..MASK.len() - 1]).is_err());
    let bytes = (0..a::LEVELS)
        .map(|l| u64::from((a::WIDTH >> l).max(1)) * u64::from((a::WIDTH >> l).max(1)) * 4)
        .sum::<u64>();
    assert_eq!(bytes * 3 / 2, a::GPU_BYTES);
}
#[test]
fn actual_asphalt_shader_and_source_frame_validate_without_device() {
    let code = sop_render::native_asphalt::shader().unwrap();
    let module = wgpu::naga::front::wgsl::parse_str(&code).unwrap();
    wgpu::naga::valid::Validator::new(
        wgpu::naga::valid::ValidationFlags::all(),
        wgpu::naga::valid::Capabilities::all(),
    )
    .validate(&module)
    .unwrap();
    use sop_render::native_asphalt::Input;
    assert!(Input::from_source(0., 0., 0., 0., 43200., true).is_ok());
    assert!(Input::from_source(0., 1., 0.8, 1., 604799., false).is_ok());
    assert!(Input::from_source(f64::NAN, 0., 0., 0., 0., true).is_err());
    assert!(Input::from_source(0., 0., 1.1, 0., 0., true).is_err());
}
