// Private pure conversion only; no circle Draw/AA admission.
type Point = [f32; 2];
use sop_world::canvas_lines::Error;
#[path = "../src/canvas_lines/curve/conic.rs"]
mod conic;

use flate2::read::GzDecoder;
use serde::Deserialize;
use std::{
    alloc::{GlobalAlloc, Layout, System},
    cell::Cell,
    io::Read,
};
thread_local! {static TRACK:Cell<bool>=const{Cell::new(false)};static ALLOCS:Cell<usize>=const{Cell::new(0)};}
struct Allocator;
fn allocation() {
    if TRACK.try_with(Cell::get).unwrap_or(false) {
        let _ = ALLOCS.try_with(|n| n.set(n.get() + 1));
    }
}
unsafe impl GlobalAlloc for Allocator {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        allocation();
        unsafe { System.alloc(layout) }
    }
    unsafe fn alloc_zeroed(&self, layout: Layout) -> *mut u8 {
        allocation();
        unsafe { System.alloc_zeroed(layout) }
    }
    unsafe fn realloc(&self, p: *mut u8, layout: Layout, size: usize) -> *mut u8 {
        allocation();
        unsafe { System.realloc(p, layout, size) }
    }
    unsafe fn dealloc(&self, p: *mut u8, layout: Layout) {
        unsafe { System.dealloc(p, layout) }
    }
}
#[global_allocator]
static ALLOCATOR: Allocator = Allocator;

#[derive(Deserialize)]
struct Fixture {
    samples: Vec<Sample>,
    chromium_config: String,
}
#[derive(Deserialize)]
struct Sample {
    name: String,
    bits: [u32; 7],
    expected: Expected,
}
#[derive(Deserialize)]
struct Expected {
    power: u32,
    count: usize,
    points: Vec<[u32; 2]>,
}

fn input(bits: [u32; 7]) -> conic::Conic {
    conic::Conic {
        points: [
            [f32::from_bits(bits[0]), f32::from_bits(bits[1])],
            [f32::from_bits(bits[2]), f32::from_bits(bits[3])],
            [f32::from_bits(bits[4]), f32::from_bits(bits[5])],
        ],
        weight: f32::from_bits(bits[6]),
    }
}

#[test]
fn actual_configured_source_quads_match_every_bit_and_allocate_nothing() {
    let mut decoded = Vec::new();
    GzDecoder::new(
        include_bytes!("../../../tests/fixtures/canvas-conics-private.json.gz").as_slice(),
    )
    .take(64 * 1024 * 1024 + 1)
    .read_to_end(&mut decoded)
    .unwrap();
    assert!(decoded.len() <= 64 * 1024 * 1024);
    let fixture: Fixture = serde_json::from_slice(&decoded).unwrap();
    assert!(
        fixture
            .chromium_config
            .contains("SK_SUPPORT_LEGACY_CONIC_CHOP")
    );
    assert_eq!(fixture.samples.len(), 34235);
    let mut powers = [0; 6];
    let mut out = [[0.0; 2]; conic::MAX_POINTS];
    let mut work = 0;
    for sample in fixture.samples.iter().chain(fixture.samples.iter().rev()) {
        let c = input(sample.bits);
        assert_eq!(conic::power(c), sample.expected.power, "{}", sample.name);
        ALLOCS.with(|n| n.set(0));
        TRACK.with(|v| v.set(true));
        let result = conic::quads(c, &mut out, conic::MAX_QUADS, &mut |n| {
            work += n;
            Ok(())
        });
        TRACK.with(|v| v.set(false));
        assert_eq!(ALLOCS.with(Cell::get), 0);
        let count = result.unwrap();
        assert_eq!(count, sample.expected.count, "{}", sample.name);
        assert_eq!(count * 2 + 1, sample.expected.points.len());
        for (actual, expected) in out[..count * 2 + 1].iter().zip(&sample.expected.points) {
            assert_eq!(actual.map(f32::to_bits), *expected, "{}", sample.name);
        }
        powers[sample.expected.power as usize] += 1;
    }
    assert_eq!(powers, [2170, 65594, 278, 160, 176, 92]);
    assert!(work > 0);
}

#[test]
fn all_work_and_quad_caps_fail_explicitly() {
    let c = conic::Conic {
        points: [[0.0, 0.0], [8192.0, 0.0], [8192.0, 8192.0]],
        weight: f32::from_bits(0x3f3504f3),
    };
    let mut out = [[0.0; 2]; conic::MAX_POINTS];
    let mut needed = 0;
    let count = conic::quads(c, &mut out, conic::MAX_QUADS, &mut |n| {
        needed += n;
        Ok(())
    })
    .unwrap();
    for limit in 0..needed {
        let mut remaining = limit;
        assert_eq!(
            conic::quads(c, &mut out, conic::MAX_QUADS, &mut |n| {
                remaining = remaining.checked_sub(n).ok_or(Error::Limit)?;
                Ok(())
            }),
            Err(Error::Limit)
        );
    }
    for limit in 0..count {
        assert_eq!(
            conic::quads(c, &mut out, limit, &mut |_| Ok(())),
            Err(Error::Limit)
        );
    }
    for weight in [0.0, -1.0, f32::NAN, f32::INFINITY] {
        assert_eq!(
            conic::quads(conic::Conic { weight, ..c }, &mut out, 32, &mut |_| Ok(())),
            Err(Error::Invalid)
        );
    }
    for axis in 0..2 {
        for point in 0..3 {
            let mut invalid = c;
            invalid.points[point][axis] = f32::NAN;
            assert_eq!(
                conic::quads(invalid, &mut out, 32, &mut |_| Ok(())),
                Err(Error::Invalid)
            );
        }
    }
}
