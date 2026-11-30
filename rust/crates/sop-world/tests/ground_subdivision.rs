use serde::Deserialize;
use serde_json::Value;
use sop_world::ground_subdivision::{self as source, Error, Geometry, Limits};
use std::{
    alloc::{GlobalAlloc, Layout, System},
    cell::Cell,
};
thread_local! {static HEAP:Cell<Option<(isize,usize,usize,usize)>>=const{Cell::new(None)};}
struct Allocator;
fn change(old: usize, new: usize, a: bool, f: bool) {
    let _ = HEAP.try_with(|h| {
        if let Some((live, peak, alloc, free)) = h.get() {
            h.set(Some((
                live + new as isize - old as isize,
                peak.max((live + new as isize).max(0) as usize),
                alloc + usize::from(a),
                free + usize::from(f),
            )));
        }
    });
}
unsafe impl GlobalAlloc for Allocator {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 {
        change(0, l.size(), true, false);
        unsafe { System.alloc(l) }
    }
    unsafe fn dealloc(&self, p: *mut u8, l: Layout) {
        change(l.size(), 0, false, true);
        unsafe { System.dealloc(p, l) }
    }
    unsafe fn realloc(&self, p: *mut u8, l: Layout, n: usize) -> *mut u8 {
        change(l.size(), n, true, true);
        unsafe { System.realloc(p, l, n) }
    }
}
#[global_allocator]
static ALLOCATOR: Allocator = Allocator;
#[derive(Deserialize)]
struct Input {
    pos: Vec<[Value; 3]>,
    idx: Vec<usize>,
    extra: Option<Vec<Value>>,
    max: f64,
    rule: u8,
}
#[derive(Deserialize)]
struct Case {
    name: String,
    input: Input,
    pos: Vec<[Value; 3]>,
    idx: Vec<usize>,
    extra: Option<Vec<Value>>,
    calls: Vec<(usize, usize, f64)>,
}
#[derive(Deserialize)]
struct Fixture {
    cases: Vec<Case>,
}
fn load() -> Fixture {
    serde_json::from_slice(
        &sop_world::unpack(include_bytes!(
            "../../../tests/fixtures/ground-subdivision.json.gz"
        ))
        .unwrap(),
    )
    .unwrap()
}
fn value(v: &Value) -> f64 {
    match v.as_str() {
        Some("nan") => f64::NAN,
        Some("inf") => f64::INFINITY,
        Some("-inf") => f64::NEG_INFINITY,
        Some("-zero") => -0.,
        _ => v.as_f64().unwrap(),
    }
}
fn geometry(i: &Input) -> Geometry {
    Geometry {
        positions: i.pos.iter().map(|p| p.each_ref().map(value)).collect(),
        indices: i.idx.clone(),
        extra: i.extra.as_ref().map(|a| a.iter().map(value).collect()),
    }
}
fn same(a: f64, b: f64) -> bool {
    a.is_nan() && b.is_nan() || a.to_bits() == b.to_bits()
}
fn refine(rule: u8, p: &[[f64; 3]], i: usize, j: usize, d2: f64) -> bool {
    match rule {
        1 => (i + j).is_multiple_of(3) && d2 > 0.49,
        2 => d2 > 4. && p[i][0].min(p[j][0]) <= 2. && p[i][0].max(p[j][0]) >= -1.,
        _ => false,
    }
}
type NoRefine = fn(&[[f64; 3]], usize, usize, f64) -> Result<bool, ()>;
#[test]
fn actual_source_all_topology_extra_and_ordered_short_circuit_calls_match() {
    let mut max_peak = 0;
    let mut max_work = 0;
    for c in load().cases {
        let rule = c.input.rule;
        let mut at = 0;
        let also = |p: &[[f64; 3]], i, j, d2: f64| {
            let (ei, ej, ed) = c.calls[at];
            at += 1;
            assert_eq!((i, j), (ei, ej), "{} ordered edge", c.name);
            assert!(same(d2, ed), "{} ordered distance", c.name);
            Ok::<_, ()>(refine(rule, p, i, j, d2))
        };
        HEAP.with(|h| h.set(Some((0, 0, 0, 0))));
        let prepared = source::prepare(
            geometry(&c.input),
            c.input.max,
            (rule != 0).then_some(also),
            Limits::default(),
        )
        .unwrap();
        assert_eq!(at, c.calls.len());
        assert_eq!(prepared.geometry.indices, c.idx, "{} topology", c.name);
        assert_eq!(prepared.geometry.positions.len(), c.pos.len());
        for (a, b) in prepared.geometry.positions.iter().zip(&c.pos) {
            for (a, b) in a.iter().zip(b) {
                assert!(same(*a, value(b)), "{} position {a:?}!={b:?}", c.name);
            }
        }
        match (&prepared.geometry.extra, &c.extra) {
            (Some(a), Some(b)) => {
                assert_eq!(a.len(), b.len());
                for (a, b) in a.iter().zip(b) {
                    assert!(same(*a, value(b)), "{} extra", c.name);
                }
            }
            (None, None) => {}
            _ => panic!("{} source extra presence", c.name),
        }
        if c.name == "twelve-pass-source-return" {
            assert_eq!(prepared.passes, 12);
        }
        assert!(prepared.peak_bytes <= Limits::default().bytes);
        let declared_peak = prepared.peak_bytes;
        max_work = max_work.max(prepared.work);
        drop(prepared);
        let (live, peak, _, _) = HEAP.with(|h| h.replace(None).unwrap());
        assert_eq!(live, 0, "{} all owned source geometry released", c.name);
        assert!(
            peak <= declared_peak,
            "{} requested heap {peak}>{declared_peak}",
            c.name
        );
        max_peak = max_peak.max(peak);
    }
    eprintln!(
        "ground subdivision maximum observed requested peak {max_peak} bytes, work {max_work}"
    );
}
#[test]
fn malformed_geometry_and_unsupported_limits_cannot_publish_partial_geometry() {
    for case in 0..6 {
        let mut g = Geometry {
            positions: vec![[0., 0., 0.], [1., 0., 0.], [0., 0., 1.]],
            indices: vec![0, 1, 2],
            extra: None,
        };
        let mut max = 1.;
        let mut limits = Limits::default();
        match case {
            0 => g.indices[1] = usize::MAX,
            1 => g.indices.push(0),
            2 => g.positions[1][2] = f64::NAN,
            3 => g.extra = Some(vec![]),
            4 => max = 0.,
            _ => limits.bytes += 1,
        }
        let result = source::prepare(g, max, None::<NoRefine>, limits);
        assert!(matches!(result, Err(Error::Invalid) | Err(Error::Limit)));
    }
}
#[test]
fn shared_limits_provider_errors_and_owned_cleanup_are_explicit() {
    let c = load()
        .cases
        .into_iter()
        .find(|c| c.name == "shared-reversed")
        .unwrap();
    let raw=serde_json::to_vec(&serde_json::json!({"pos":c.input.pos,"idx":c.input.idx,"extra":c.input.extra,"max":c.input.max,"rule":c.input.rule})).unwrap();
    for failure in 0..6 {
        HEAP.with(|h| h.set(Some((0, 0, 0, 0))));
        {
            let input: Input = serde_json::from_slice(&raw).unwrap();
            let g = geometry(&input);
            let mut limits = Limits::default();
            match failure {
                0 => limits.vertices = g.positions.len(),
                1 => limits.indices = 3,
                2 => limits.bytes = g.retained_bytes() + 128,
                3 => limits.work = 100,
                4 => {}
                _ => limits.work = 1,
            }
            let mut calls = 0;
            let result = source::prepare(
                g,
                input.max,
                Some(|_: &[[f64; 3]], _, _, _| {
                    calls += 1;
                    Err::<bool, _>(17u8)
                }),
                limits,
            );
            assert!(result.is_err());
            if failure == 4 {
                assert!(matches!(result, Err(Error::Refine(17))));
                assert_eq!(calls, 1);
            }
        }
        let (live, peak, _, _) = HEAP.with(|h| h.replace(None).unwrap());
        assert_eq!(live, 0, "all failure {failure} staging freed");
        assert!(peak < Limits::default().bytes);
    }
    HEAP.with(|h| h.set(Some((0, 0, 0, 0))));
    let (peak_bytes, work, retained) = {
        let i: Input = serde_json::from_slice(&raw).unwrap();
        let p = source::prepare(geometry(&i), i.max, None::<NoRefine>, Limits::default()).unwrap();
        (p.peak_bytes, p.work, p.geometry.retained_bytes())
    };
    let (live, peak, _, _) = HEAP.with(|h| h.replace(None).unwrap());
    assert_eq!(live, 0);
    assert!(peak < peak_bytes + raw.len() * 16);
    let i: Input = serde_json::from_slice(&raw).unwrap();
    let exact = source::prepare(
        geometry(&i),
        i.max,
        None::<NoRefine>,
        Limits {
            bytes: peak_bytes,
            work,
            ..Limits::default()
        },
    )
    .unwrap();
    assert_eq!(exact.geometry.retained_bytes(), retained);
    assert!(matches!(
        source::prepare(
            geometry(&i),
            i.max,
            None::<NoRefine>,
            Limits {
                bytes: peak_bytes - 1,
                ..Limits::default()
            }
        ),
        Err(Error::Limit)
    ));
    assert!(matches!(
        source::prepare(
            geometry(&i),
            i.max,
            None::<NoRefine>,
            Limits {
                work: work - 1,
                ..Limits::default()
            }
        ),
        Err(Error::Limit)
    ));
}
