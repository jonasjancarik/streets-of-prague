// Private exact geometry only; no Canvas Draw/AA admission.
type Point = [f32; 2];
use sop_world::canvas_lines::Error;
#[path = "../src/canvas_lines/curve/clip.rs"]
mod clip;
use clip::{Clipped, Verb};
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
    unsafe fn alloc(&self, l: Layout) -> *mut u8 {
        allocation();
        unsafe { System.alloc(l) }
    }
    unsafe fn alloc_zeroed(&self, l: Layout) -> *mut u8 {
        allocation();
        unsafe { System.alloc_zeroed(l) }
    }
    unsafe fn realloc(&self, p: *mut u8, l: Layout, n: usize) -> *mut u8 {
        allocation();
        unsafe { System.realloc(p, l, n) }
    }
    unsafe fn dealloc(&self, p: *mut u8, l: Layout) {
        unsafe { System.dealloc(p, l) }
    }
}
#[global_allocator]
static ALLOCATOR: Allocator = Allocator;
#[derive(Deserialize)]
struct Fixture {
    samples: Vec<Sample>,
}
#[derive(Deserialize)]
struct Sample {
    name: String,
    bits: [u32; 10],
    can_cull: bool,
    expected: Expected,
}
#[derive(Deserialize)]
struct Expected {
    verbs: Vec<u8>,
    points: Vec<[u32; 2]>,
}
fn input(b: [u32; 10]) -> ([Point; 3], [f32; 4]) {
    let p = b.map(f32::from_bits);
    (
        [[p[0], p[1]], [p[2], p[3]], [p[4], p[5]]],
        [p[6], p[7], p[8], p[9]],
    )
}
#[test]
fn pinned_extrema_clip_verbs_and_controls_match_every_bit() {
    assert_eq!(std::mem::size_of::<Clipped>(), 472);
    let mut bytes = Vec::new();
    GzDecoder::new(
        include_bytes!("../../../tests/fixtures/canvas-quad-clipping-private.json.gz").as_slice(),
    )
    .take(64 * 1024 * 1024 + 1)
    .read_to_end(&mut bytes)
    .unwrap();
    assert!(bytes.len() <= 64 * 1024 * 1024);
    let f: Fixture = serde_json::from_slice(&bytes).unwrap();
    assert_eq!(f.samples.len(), 11108);
    assert_eq!(
        f.samples
            .iter()
            .map(|s| s.expected.verbs.len())
            .sum::<usize>(),
        5158
    );
    assert_eq!(
        f.samples
            .iter()
            .map(|s| s.expected.points.len())
            .sum::<usize>(),
        14512
    );
    let mut out = Clipped::default();
    for s in f.samples.iter().chain(f.samples.iter().rev()) {
        let (p, b) = input(s.bits);
        ALLOCS.with(|n| n.set(0));
        TRACK.with(|v| v.set(true));
        let result = clip::quad(p, b, s.can_cull, &mut out, 18, &mut |_| Ok(()));
        TRACK.with(|v| v.set(false));
        assert_eq!(ALLOCS.with(Cell::get), 0);
        result.unwrap();
        assert_eq!(out.verb_count, s.expected.verbs.len(), "{}", s.name);
        assert_eq!(out.point_count, s.expected.points.len(), "{}", s.name);
        for (actual, expected) in out.verbs[..out.verb_count].iter().zip(&s.expected.verbs) {
            assert_eq!(
                match actual {
                    Verb::Line => 1,
                    Verb::Quad => 2,
                },
                *expected,
                "{}",
                s.name
            );
        }
        for (actual, expected) in out.points[..out.point_count].iter().zip(&s.expected.points) {
            assert_eq!(actual.map(f32::to_bits), *expected, "{}", s.name);
        }
    }
}
#[test]
fn clip_limits_and_work_cleanup_are_bounded() {
    let p = [[-20.0, -20.0], [90.0, 80.0], [-10.0, 90.0]];
    let b = [0.0, 0.0, 64.0, 64.0];
    let mut out = Clipped::default();
    let mut needed = 0;
    clip::quad(p, b, false, &mut out, 18, &mut |n| {
        needed += n;
        Ok(())
    })
    .unwrap();
    let count = out.verb_count;
    let npoints = out.point_count;
    let points = out.points;
    let verbs = out.verbs;
    assert!(count > 0);
    for limit in 0..needed {
        let mut remaining = limit;
        assert_eq!(
            clip::quad(p, b, false, &mut out, 18, &mut |n| {
                remaining = remaining.checked_sub(n).ok_or(Error::Limit)?;
                Ok(())
            }),
            Err(Error::Limit)
        );
        clip::quad(p, b, false, &mut out, 18, &mut |_| Ok(())).unwrap();
        assert_eq!(out.point_count, npoints);
        assert_eq!(out.verb_count, count);
        assert_eq!(out.points[..npoints], points[..npoints]);
        assert_eq!(out.verbs[..count], verbs[..count]);
    }
    for limit in 0..count {
        assert_eq!(
            clip::quad(p, b, false, &mut out, limit, &mut |_| Ok(())),
            Err(Error::Limit)
        );
    }
    let mut bad = p;
    bad[1][0] = f32::NAN;
    assert_eq!(
        clip::quad(bad, b, false, &mut out, 18, &mut |_| Ok(())),
        Err(Error::Invalid)
    );
    bad[1][0] = 16385.0;
    assert_eq!(
        clip::quad(bad, b, false, &mut out, 18, &mut |_| Ok(())),
        Err(Error::Limit)
    );
    for bad in [
        [0.0, 0.0, 0.0, 64.0],
        [-1.0, 0.0, 64.0, 64.0],
        [0.0, 0.0, 4097.0, 64.0],
        [0.0, 0.0, 64.0, f32::INFINITY],
    ] {
        assert_eq!(
            clip::quad(p, bad, false, &mut out, 18, &mut |_| Ok(())),
            Err(Error::Invalid)
        );
    }
}
