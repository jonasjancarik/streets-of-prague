//! Canonical CPU preparation and packet checks only: no device or game.
use sop_render::formed_sedan::{self, textures};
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
struct Counted;
fn add(n: usize) {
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
fn sub(n: usize) {
    let _ = STATS.try_with(|c| {
        let mut s = c.get();
        if s.on {
            s.live -= n;
            c.set(s);
        }
    });
}
unsafe impl GlobalAlloc for Counted {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 {
        let p = unsafe { System.alloc(l) };
        if !p.is_null() {
            add(l.size());
        }
        p
    }
    unsafe fn alloc_zeroed(&self, l: Layout) -> *mut u8 {
        let p = unsafe { System.alloc_zeroed(l) };
        if !p.is_null() {
            add(l.size());
        }
        p
    }
    unsafe fn dealloc(&self, p: *mut u8, l: Layout) {
        sub(l.size());
        unsafe { System.dealloc(p, l) }
    }
    unsafe fn realloc(&self, p: *mut u8, l: Layout, n: usize) -> *mut u8 {
        let q = unsafe { System.realloc(p, l, n) };
        if !q.is_null() {
            sub(l.size());
            add(n);
        }
        q
    }
}
#[global_allocator]
static ALLOC: Counted = Counted;
fn counted<T>(f: impl FnOnce() -> T) -> (T, Stats) {
    STATS.with(|c| {
        c.set(Stats {
            on: true,
            ..Stats::default()
        })
    });
    let out = f();
    let s = STATS.with(|c| c.replace(Stats::default()));
    (out, s)
}
const WEAVE: &[u8] = include_bytes!("../../../../public/sedan-upholstery.webp");
#[test]
fn canonical_actual_weave_decodes_once_with_bounded_measured_heap_and_linear_source_state() {
    let (pixels, s) = counted(|| textures::decode_upholstery(WEAVE).unwrap());
    assert_eq!(pixels.len(), textures::UPHOLSTERY_BASE_BYTES);
    assert!(pixels.as_chunks::<4>().0.iter().all(|p| p[3] == 255));
    assert_eq!(s.live, pixels.capacity());
    assert!(s.peak + WEAVE.len() < textures::CANONICAL_DECODE_REGRESSION_BYTES);
    assert_eq!(
        textures::sampler(false).address_mode_u,
        wgpu::AddressMode::Repeat
    );
    assert_eq!(
        textures::sampler(true).address_mode_u,
        wgpu::AddressMode::ClampToEdge
    );
    assert_eq!(textures::sampler(false).anisotropy_clamp, 4);
    assert!(textures::decode_upholstery(&[]).is_err());
    let mut bad = WEAVE.to_vec();
    bad[20] ^= 1;
    assert!(textures::decode_upholstery(&bad).is_err());
    println!(
        "canonical upholstery encoded={} requestedHeapPeak={} retainedBase={} source=NoColorSpace/flipY/repeat/aniso4 futureGPUmips={} (noGPU)",
        WEAVE.len(),
        s.peak,
        pixels.len(),
        textures::mip_bytes(512, 512)
    );
}
#[test]
fn source_pose_and_ignition_packing_have_no_per_refresh_allocations() {
    let budget = sop_core::network::GraphBudget::new(sop_core::network::GraphLimits::default());
    let ids = sop_core::city_identity::CityIds::new(&budget, 1).unwrap();
    let lease = ids.allocate().unwrap();
    let pose = sop_render::hatch::HatchPose {
        model: glam::Mat4::IDENTITY.to_cols_array_2d(),
        paint: [0.2, 0.3, 0.4, 48.],
        doors: [0., 0.3, 0., 0.],
        roll: [0.6, 0.8, 0.2, -123456.],
        level: [0., 0., 0., 1.],
        shift: [0.; 4],
    };
    let ((), stats) = counted(|| {
        for i in 0..2048 {
            let p = formed_sedan::Instance {
                dents:Default::default(),
                id: lease.id(),
                pose,
                physical: true,
                occupied: i % 2 == 0,
                forward_speed: i as f64 / 100.,
            }
            .packed()
            .unwrap();
            std::hint::black_box(bytemuck::bytes_of(&p));
        }
    });
    assert_eq!(stats.allocations, 0);
}
