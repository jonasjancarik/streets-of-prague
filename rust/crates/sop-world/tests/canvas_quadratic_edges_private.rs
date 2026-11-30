// Private analytic state traces only: no Canvas AA/Draw admission.
type Point = [f32; 2];
use sop_world::canvas_lines::Error;
#[path = "../src/canvas_lines/curve/quadratic.rs"]
mod quadratic;
use flate2::read::GzDecoder;
use quadratic::{QuadState, Segment};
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
    bits: [u32; 6],
    mode: u8,
    expected: Expected,
}
#[derive(Deserialize)]
struct Expected {
    accepted: bool,
    states: Vec<State>,
}
#[derive(Deserialize)]
struct State {
    advance: Option<i32>,
    ok: Option<bool>,
    values: [i64; 21],
}
fn input(b: [u32; 6]) -> [Point; 3] {
    [
        [f32::from_bits(b[0]), f32::from_bits(b[1])],
        [f32::from_bits(b[2]), f32::from_bits(b[3])],
        [f32::from_bits(b[4]), f32::from_bits(b[5])],
    ]
}
fn values(e: &Segment, q: &QuadState) -> [i64; 21] {
    [
        i64::from(e.x),
        i64::from(e.dx),
        i64::from(e.upper_x),
        i64::from(e.y),
        i64::from(e.upper_y),
        i64::from(e.lower_y),
        i64::from(e.dy),
        i64::from(e.winding),
        i64::from(q.qx),
        i64::from(q.qy),
        i64::from(q.qdx),
        i64::from(q.qdy),
        i64::from(q.qddx),
        i64::from(q.qddy),
        i64::from(q.last_x),
        i64::from(q.last_y),
        i64::from(q.snapped_x),
        i64::from(q.snapped_y),
        i64::from(q.count),
        i64::from(q.shift),
        i64::from(q.smooth()),
    ]
}

#[test]
fn pinned_analytic_states_match_setup_updates_and_continuity() {
    assert_eq!(std::mem::size_of::<QuadState>(), 44);
    let mut bytes = Vec::new();
    GzDecoder::new(
        include_bytes!("../../../tests/fixtures/canvas-quadratic-edges-private.json.gz").as_slice(),
    )
    .take(64 * 1024 * 1024 + 1)
    .read_to_end(&mut bytes)
    .unwrap();
    assert!(bytes.len() <= 64 * 1024 * 1024);
    let mut f: Fixture = serde_json::from_slice(&bytes).unwrap();
    assert_eq!(f.samples.len(), 5010);
    assert_eq!(
        f.samples
            .iter()
            .map(|s| s.expected.states.len())
            .sum::<usize>(),
        14298
    );
    let mut boundary = Vec::new();
    GzDecoder::new(
        include_bytes!("../../../tests/fixtures/canvas-quadratic-quantum-boundaries.json.gz")
            .as_slice(),
    )
    .take(1024 * 1024 + 1)
    .read_to_end(&mut boundary)
    .unwrap();
    assert!(boundary.len() <= 1024 * 1024);
    let boundary: Fixture = serde_json::from_slice(&boundary).unwrap();
    assert_eq!(boundary.samples.len(), 64);
    assert_eq!(
        boundary
            .samples
            .iter()
            .map(|s| s.expected.states.len())
            .sum::<usize>(),
        192
    );
    f.samples.extend(boundary.samples);
    for sample in f.samples.iter().chain(f.samples.iter().rev()) {
        ALLOCS.with(|n| n.set(0));
        TRACK.with(|v| v.set(true));
        let setup = QuadState::setup(input(sample.bits), &mut |_| Ok(()));
        TRACK.with(|v| v.set(false));
        assert_eq!(ALLOCS.with(Cell::get), 0);
        let setup = setup.unwrap();
        assert_eq!(setup.is_some(), sample.expected.accepted, "{}", sample.name);
        if let Some((mut edge, mut q)) = setup {
            assert!(q.original_quad);
            assert_eq!(
                values(&edge, &q),
                sample.expected.states[0].values,
                "{}:setup",
                sample.name
            );
            for expected in &sample.expected.states[1..] {
                TRACK.with(|v| v.set(true));
                if let Some(y) = expected.advance {
                    edge.go(y);
                    q.keep_continuous(&edge);
                }
                let updated = q.update(&mut edge, &mut |_| Ok(()));
                TRACK.with(|v| v.set(false));
                assert_eq!(ALLOCS.with(Cell::get), 0);
                assert_eq!(updated.unwrap(), expected.ok.unwrap());
                assert_eq!(
                    values(&edge, &q),
                    expected.values,
                    "{}:mode{}",
                    sample.name,
                    sample.mode
                );
                assert!(q.original_quad);
            }
        }
    }
}

fn run(points: [Point; 3], work: &mut impl FnMut(usize) -> Result<(), Error>) -> Result<(), Error> {
    if let Some((mut edge, mut q)) = QuadState::setup(points, work)? {
        let mut count = 0;
        while q.count > 0 {
            count += 1;
            assert!(count <= 64);
            edge.go(edge.lower_y);
            q.keep_continuous(&edge);
            if !q.update(&mut edge, work)? {
                break;
            }
        }
    }
    Ok(())
}
#[test]
fn all_bounded_update_work_failures_and_invalid_inputs_are_explicit() {
    let points = [[16.0, 16.0], [4000.0, 16.0], [4000.0, 4000.0]];
    let mut needed = 0;
    run(points, &mut |n| {
        needed += n;
        Ok(())
    })
    .unwrap();
    for limit in 0..needed {
        let mut remaining = limit;
        assert_eq!(
            run(points, &mut |n| {
                remaining = remaining.checked_sub(n).ok_or(Error::Limit)?;
                Ok(())
            }),
            Err(Error::Limit)
        );
    }
    for value in [-1.0, 4096.004] {
        let mut bad = points;
        bad[0][0] = value;
        assert_eq!(QuadState::setup(bad, &mut |_| Ok(())), Err(Error::Limit));
    }
    for value in [f32::NAN, f32::INFINITY] {
        let mut bad = points;
        bad[0][0] = value;
        assert_eq!(QuadState::setup(bad, &mut |_| Ok(())), Err(Error::Invalid));
    }
    assert_eq!(
        QuadState::setup([[0.0, 0.0], [1.0, 2.0], [2.0, 1.0]], &mut |_| Ok(())),
        Err(Error::Invalid)
    );
    assert!(
        QuadState::setup([[0.0, 0.0], [1.0, 0.0], [2.0, 0.0]], &mut |_| Ok(()))
            .unwrap()
            .is_none()
    );
}
