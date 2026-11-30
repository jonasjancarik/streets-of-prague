#[path = "../src/building_stone_texture.rs"]
mod building_stone_texture;
#[path = "../src/canonical_hash.rs"]
mod canonical_hash;
use building_stone_texture::*;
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
const ENCODED: &[u8] = include_bytes!("../../../../public/street-plaster.webp");
#[test]
fn canonical_identity_decode_chain_and_measured_peak() {
    let (_, s) = counted(|| CpuPlaster::validate_encoded(ENCODED, 2048).unwrap());
    assert_eq!(s.allocations, 0);
    let (p, s) = counted(|| CpuPlaster::decode(ENCODED, 2048).unwrap());
    assert!(s.peak + ENCODED.len() < CANONICAL_PEAK_BUDGET);
    assert_eq!(p.pixel_bytes(), CHAIN_BYTES);
    assert_eq!(p.planned_gpu_bytes(), 2_250_088);
    assert_eq!(
        s.live,
        p.retained_cpu_bytes() - std::mem::size_of::<CpuPlaster>()
    );
    assert_eq!(
        p.levels()
            .iter()
            .map(|m| (m.width(), m.height()))
            .collect::<Vec<_>>(),
        [640, 320, 160, 80, 40, 20, 10, 5, 2, 1].map(|d| (d, d))
    );
    assert!(
        p.levels()
            .iter()
            .all(|m| m.rgba().as_chunks::<4>().0.iter().all(|p| p[3] == 255))
    );
    println!(
        "canonical plaster CPU candidate base_sha256={:02x?}, requested-heap peak={} + encoded overlap={}, retained={} (incl metadata), allocations={}; GPU upload/mips UNQUALIFIED",
        p.base_sha256(),
        s.peak,
        ENCODED.len(),
        p.retained_cpu_bytes(),
        s.allocations
    );
    let mut bad = ENCODED.to_vec();
    for at in [0, 4, 12, 20, 64, ENCODED.len() - 1] {
        bad[at] ^= 1;
        let (r, s) = counted(|| CpuPlaster::decode(&bad, 2048));
        assert!(r.is_err());
        assert!(s.peak < 1024, "decoder must not be reached");
        bad[at] ^= 1;
    }
    assert!(CpuPlaster::validate_encoded(&ENCODED[..ENCODED.len() - 1], 2048).is_err());
    assert!(CpuPlaster::validate_encoded(ENCODED, 639).is_err());
    assert!(CpuPlaster::validate_encoded(ENCODED, 640).is_ok());
    assert_eq!(ENCODED.len(), ENCODED_BYTES);
    assert_eq!(canonical_hash::sha256(ENCODED), ORIGINAL_SHA256);
}
#[test]
fn actual_loader_sampler_defaults_are_linear_data() {
    let bytes = sop_world::unpack(include_bytes!(
        "../../../tests/fixtures/building-stone.json.gz"
    ))
    .unwrap();
    let f: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
    let t = &f["texture"];
    let s = SOURCE_SAMPLING;
    assert_eq!(t["wrap_s"], 1000);
    assert_eq!(t["wrap_t"], 1000);
    assert!(s.repeat_s && s.repeat_t);
    assert_eq!(t["flip_y"], s.flip_y);
    assert_eq!(t["anisotropy"], s.anisotropy);
    assert_eq!(t["mag"], 1006);
    assert_eq!(t["min"], 1008);
    assert!(s.linear_mag && s.linear_mip_min);
    assert_eq!(t["color_space"], "");
    assert!(s.no_color_space);
    assert_eq!(t["premultiply_alpha"], s.premultiply_alpha);
    assert_eq!(t["generate_mipmaps"], s.generate_mipmaps);
    // Distinguishes NoColorSpace averaging from sRGB decode/filter/encode.
    assert_eq!(
        linear_mip(
            2,
            2,
            &[
                0, 0, 0, 255, 255, 255, 255, 255, 0, 0, 0, 255, 255, 255, 255, 255
            ],
            1,
            1
        )
        .unwrap(),
        [128, 128, 128, 255]
    );
    let mut odd = vec![0; 5 * 4];
    for i in 0..5 {
        odd[i * 4] = i as u8 * 40;
    }
    let out = linear_mip(5, 1, &odd, 2, 1).unwrap();
    assert_eq!([out[0], out[4]], [30, 130]);
    assert!(linear_mip(5, 1, &odd, 3, 1).is_err());
}
