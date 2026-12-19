use sop_render::native_setts::assets as a;
use std::{
    alloc::{GlobalAlloc, Layout, System},
    cell::Cell,
};
const MASK: &[u8] = include_bytes!("../../../../public/street-setts.webp");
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
fn actual_setts_decode_and_refusal_fit_initial_envelope() {
    let (p, s) = counted(|| a::Prepared::decode(MASK).unwrap());
    assert_eq!(p.close().len(), a::BASE_BYTES);
    assert_eq!(s.live, a::BASE_BYTES);
    assert!(s.peak + MASK.len() <= 12 * 1024 * 1024);
    println!(
        "actual setts decoder peak={} encoded={} retained={}",
        s.peak,
        MASK.len(),
        s.live
    );
    assert!(
        p.close()
            .as_chunks::<4>()
            .0
            .iter()
            .any(|p| p[0] != p[1] && p[1] != p[2])
    );
    assert!(p.close().chunks_exact(4).any(|p| p[3] < 128));
    let mut bad = MASK.to_vec();
    bad[32] ^= 1;
    let (r, s) = counted(|| a::Prepared::decode(&bad));
    assert!(r.is_err() && s.peak < 1024);
    assert!(a::Prepared::decode(&MASK[..MASK.len() - 1]).is_err());
    let mip = (0..11)
        .map(|l| u64::from((1024u32 >> l).max(1)).pow(2) * 4)
        .sum::<u64>();
    assert_eq!(mip, a::GPU_BYTES);
}
#[test]
fn complete_setts_and_tinted_asphalt_shaders_validate() {
    for code in [
        sop_render::native_setts::shader().unwrap(),
        sop_render::native_asphalt::shader().unwrap(),
    ] {
        let m = wgpu::naga::front::wgsl::parse_str(&code).unwrap();
        wgpu::naga::valid::Validator::new(
            wgpu::naga::valid::ValidationFlags::all(),
            wgpu::naga::valid::Capabilities::all(),
        )
        .validate(&m)
        .unwrap();
    }
}
