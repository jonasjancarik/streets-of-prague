use serde::Deserialize;
use serde_json::Value;
use sop_world::{
    bounded::Polygon,
    ground_subdivision::{
        Cut, CutSource, Error, Geometry, Limits, Prepared, prepare_cut, prepare_cut_controlled,
    },
};
use std::{
    alloc::{GlobalAlloc, Layout, System},
    cell::Cell,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
};
thread_local! {static HEAP:Cell<Option<(isize,usize)>>=const {Cell::new(None)};}
struct Allocator;
fn bytes(old: usize, new: usize) {
    let _ = HEAP.try_with(|h| {
        if let Some((live, peak)) = h.get() {
            let live = live + new as isize - old as isize;
            h.set(Some((live, peak.max(live.max(0) as usize))));
        }
    });
}
unsafe impl GlobalAlloc for Allocator {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 {
        let p = unsafe { System.alloc(l) };
        if !p.is_null() {
            bytes(0, l.size());
        }
        p
    }
    unsafe fn dealloc(&self, p: *mut u8, l: Layout) {
        bytes(l.size(), 0);
        unsafe { System.dealloc(p, l) }
    }
    unsafe fn realloc(&self, p: *mut u8, l: Layout, n: usize) -> *mut u8 {
        let next = unsafe { System.realloc(p, l, n) };
        if !next.is_null() {
            bytes(l.size(), n);
        }
        next
    }
}
#[global_allocator]
static ALLOCATOR: Allocator = Allocator;
#[derive(Deserialize)]
struct Fixture {
    cases: Vec<Case>,
}
#[derive(Deserialize)]
struct Case {
    name: String,
    outlines: Vec<Polygon>,
    jobs: Vec<Job>,
}
#[derive(Deserialize)]
struct Job {
    input: Input,
    pos: Vec<Value>,
    idx: Vec<usize>,
    side: Vec<u8>,
    extra: Option<Vec<Value>>,
    calls: Vec<(Value, Value, u8)>,
}
#[derive(Deserialize)]
struct Input {
    pos: Vec<[Value; 3]>,
    idx: Vec<usize>,
    extra: Option<Vec<Value>>,
}
fn load() -> Fixture {
    serde_json::from_slice(
        &sop_world::unpack(include_bytes!("../../../tests/fixtures/ground-cut.json.gz")).unwrap(),
    )
    .unwrap()
}
fn number(v: &Value) -> f64 {
    v.as_f64().unwrap_or_else(|| match v.as_str().unwrap() {
        "nan" => f64::NAN,
        "inf" => f64::INFINITY,
        "-inf" => f64::NEG_INFINITY,
        "-zero" => -0.,
        _ => panic!("scalar"),
    })
}
fn same(a: f64, b: f64) -> bool {
    a.to_bits() == b.to_bits() || a.is_nan() && b.is_nan()
}
fn input(j: &Job) -> Geometry {
    Geometry {
        positions: j
            .input
            .pos
            .iter()
            .map(|p| p.each_ref().map(number))
            .collect(),
        indices: j.input.idx.clone(),
        extra: j
            .input
            .extra
            .as_ref()
            .map(|a| a.iter().map(number).collect()),
    }
}
fn copy(g: &Geometry) -> Geometry {
    Geometry {
        positions: g.positions.clone(),
        indices: g.indices.clone(),
        extra: g.extra.clone(),
    }
}
struct Provider<'a> {
    calls: &'a [(Value, Value, u8)],
    cursor: usize,
    fail: Option<usize>,
}
impl CutSource for Provider<'_> {
    type Error = usize;
    fn label(&mut self, x: f64, y: f64) -> Result<u8, usize> {
        if self.fail == Some(self.cursor) {
            return Err(self.cursor);
        }
        let (a, b, label) = &self.calls[self.cursor];
        assert!(
            same(x, number(a)) && same(y, number(b)),
            "ordered call{} ({x},{y}) != ({a},{b})",
            self.cursor
        );
        self.cursor += 1;
        Ok(*label)
    }
}
fn run(
    g: &Geometry,
    outlines: &[Polygon],
    calls: &[(Value, Value, u8)],
    limits: Limits,
    work: u64,
    peak: usize,
    fail: Option<usize>,
) -> Result<Cut, Error<usize>> {
    prepare_cut(
        Prepared {
            geometry: copy(g),
            work,
            peak_bytes: peak,
            passes: 3,
        },
        outlines.to_vec(),
        &mut Provider {
            calls,
            cursor: 0,
            fail,
        },
        limits,
    )
}
fn matches(out: &Cut, j: &Job) {
    let g = &out.prepared.geometry;
    assert_eq!(g.indices, j.idx);
    assert_eq!(out.sides, j.side);
    assert_eq!(g.positions.len() * 3, j.pos.len());
    for (a, b) in g.positions.iter().flatten().zip(&j.pos) {
        assert!(same(*a, number(b)), "position {a:?}!={b}");
    }
    match (&g.extra, &j.extra) {
        (Some(a), Some(b)) => {
            assert_eq!(a.len(), b.len());
            for (a, b) in a.iter().zip(b) {
                assert!(same(*a, number(b)), "alpha {a:?}!={b}");
            }
        }
        (None, None) => {}
        _ => panic!("extra presence"),
    }
}
#[test]
fn complete_bounded_source_cut_arrays_query_order_and_requested_heap() {
    let (mut jobs, mut maximum_heap, mut maximum_charge, mut maximum_work) = (0, 0, 0, 0);
    for c in load().cases {
        for j in c.jobs {
            let g = input(&j);
            let mut provider = Provider {
                calls: &j.calls,
                cursor: 0,
                fail: None,
            };
            HEAP.with(|h| h.set(Some((0, 0))));
            let out = prepare_cut(
                Prepared {
                    geometry: copy(&g),
                    work: 123,
                    peak_bytes: 999,
                    passes: 3,
                },
                c.outlines.clone(),
                &mut provider,
                Limits::default(),
            )
            .unwrap();
            assert_eq!(provider.cursor, j.calls.len(), "{} calls", c.name);
            matches(&out, &j);
            assert_eq!(out.prepared.passes, 3);
            let charge = out.prepared.peak_bytes;
            let work = out.prepared.work;
            drop(out);
            let (live, peak) = HEAP.with(|h| h.replace(None).unwrap());
            assert_eq!(live, 0, "{} retirement", c.name);
            assert!(peak <= charge, "{} actual {peak}>charge{charge}", c.name);
            maximum_heap = maximum_heap.max(peak);
            maximum_charge = maximum_charge.max(charge);
            maximum_work = maximum_work.max(work);
            jobs += 1;
        }
    }
    assert_eq!(jobs, 216);
    eprintln!(
        "bounded full cut jobs={jobs}, max requested heap={maximum_heap}, charged={maximum_charge}, cumulative work={maximum_work}"
    );
}
#[test]
fn cumulative_frontiers_provider_failures_and_invalid_inputs_are_atomic() {
    for c in load().cases {
        for j in c.jobs {
            let g = input(&j);
            let out = run(&g, &c.outlines, &j.calls, Limits::default(), 123, 999, None).unwrap();
            let (peak, work) = (out.prepared.peak_bytes, out.prepared.work);
            matches(
                &run(
                    &g,
                    &c.outlines,
                    &j.calls,
                    Limits {
                        bytes: peak,
                        work,
                        ..Limits::default()
                    },
                    123,
                    999,
                    None,
                )
                .unwrap(),
                &j,
            );
            assert!(
                matches!(
                    run(
                        &g,
                        &c.outlines,
                        &j.calls,
                        Limits {
                            bytes: peak - 1,
                            ..Limits::default()
                        },
                        123,
                        999,
                        None
                    ),
                    Err(Error::Limit)
                ),
                "{} byte frontier",
                c.name
            );
            assert!(
                matches!(
                    run(
                        &g,
                        &c.outlines,
                        &j.calls,
                        Limits {
                            work: work - 1,
                            ..Limits::default()
                        },
                        123,
                        999,
                        None
                    ),
                    Err(Error::Limit)
                ),
                "{} work frontier",
                c.name
            );
            for fail in 0..j.calls.len() {
                HEAP.with(|h| h.set(Some((0, 0))));
                let result = run(
                    &g,
                    &c.outlines,
                    &j.calls,
                    Limits::default(),
                    123,
                    999,
                    Some(fail),
                );
                let (live, _) = HEAP.with(|h| h.replace(None).unwrap());
                assert!(matches!(result,Err(Error::Refine(n)) if n==fail));
                assert_eq!(live, 0, "{} provider failure{fail}", c.name);
            }
        }
    }
    let mut g = Geometry {
        positions: vec![[0., 0., 0.]],
        indices: vec![0, 1, 0],
        extra: None,
    };
    assert!(matches!(
        run(&g, &[], &[], Limits::default(), 0, 0, None),
        Err(Error::Invalid)
    ));
    g.indices.clear();
    g.positions[0][0] = f64::NAN;
    assert!(matches!(
        run(&g, &[], &[], Limits::default(), 0, 0, None),
        Err(Error::Invalid)
    ));
    assert!(matches!(
        run(&g, &[], &[], Limits::default(), 100_000_001, 0, None),
        Err(Error::Limit)
    ));
}

#[test]
fn large_plain_index_growth_and_repeated_cut_scratch_stay_bounded() {
    struct Labels {
        calls: usize,
        square: bool,
    }
    impl CutSource for Labels {
        type Error = std::convert::Infallible;
        fn label(&mut self, x: f64, y: f64) -> Result<u8, Self::Error> {
            self.calls += 1;
            Ok(if self.square && x > -2. && x < 2. && y > -2. && y < 2. {
                2
            } else {
                3
            })
        }
    }
    let mut g = Geometry::default();
    for y in 0..=32 {
        for x in 0..=32 {
            g.positions.push([x as f64, 7., -(y as f64)]);
        }
    }
    for y in 0..32 {
        for x in 0..32 {
            let a = y * 33 + x;
            g.indices.extend([a, a + 1, a + 34, a, a + 34, a + 33]);
        }
    }
    let mut labels = Labels {
        calls: 0,
        square: false,
    };
    let cut = prepare_cut(
        Prepared {
            geometry: g,
            work: 0,
            peak_bytes: 0,
            passes: 0,
        },
        Vec::new(),
        &mut labels,
        Limits::default(),
    )
    .unwrap();
    assert_eq!(cut.prepared.geometry.positions.len(), 1089);
    assert_eq!(cut.prepared.geometry.indices.len(), 6144);
    assert!(cut.sides.iter().all(|&v| v == 3));
    assert!(labels.calls <= 1089);
    let repeated = Geometry {
        positions: vec![[-8., 7., 8.], [8., 8., 8.], [8., 9., -8.]],
        indices: [0, 1, 2].repeat(1000),
        extra: Some(vec![0., 0.5, 1.]),
    };
    let outlines = vec![vec![vec![[-2., -2.], [2., -2.], [2., 2.], [-2., 2.]]]];
    let mut labels = Labels {
        calls: 0,
        square: true,
    };
    HEAP.with(|h| h.set(Some((0, 0))));
    let cut = prepare_cut(
        Prepared {
            geometry: copy(&repeated),
            work: 0,
            peak_bytes: 0,
            passes: 0,
        },
        outlines.clone(),
        &mut labels,
        Limits {
            bytes: 2 * 1024 * 1024,
            ..Limits::default()
        },
    )
    .unwrap();
    assert!(cut.prepared.geometry.indices.len() > 3000);
    assert!(cut.sides.contains(&2) && cut.sides.contains(&3));
    let peak = cut.prepared.peak_bytes;
    let work = cut.prepared.work;
    drop(cut);
    let (live, actual) = HEAP.with(|h| h.replace(None).unwrap());
    assert_eq!(live, 0);
    assert!(actual <= peak);
    assert!(peak < 2 * 1024 * 1024);
    eprintln!("1000 repeated cuts requested peak={actual}, charged={peak}, work={work}");
}

#[test]
fn known_input_capacities_and_optional_empty_alpha_are_preserved() {
    struct Plain;
    impl CutSource for Plain {
        type Error = std::convert::Infallible;
        fn label(&mut self, _: f64, _: f64) -> Result<u8, Self::Error> {
            Ok(0)
        }
    }
    let previous = |geometry| Prepared {
        geometry,
        work: 0,
        peak_bytes: 0,
        passes: 0,
    };
    let mut geometry = Geometry::default();
    geometry.positions.reserve_exact(8192);
    geometry
        .positions
        .extend([[0., 0., 0.], [1., 0., 0.], [0., 0., -1.]]);
    geometry.indices.extend([0, 1, 2]);
    assert!(matches!(
        prepare_cut(
            previous(geometry),
            Vec::new(),
            &mut Plain,
            Limits {
                bytes: 50000,
                ..Limits::default()
            }
        ),
        Err(Error::Limit)
    ));
    let mut ring = Vec::with_capacity(8192);
    ring.extend([[0., 0.], [1., 0.], [1., 1.]]);
    assert!(matches!(
        prepare_cut(
            previous(Geometry::default()),
            vec![vec![ring]],
            &mut Plain,
            Limits {
                bytes: 50000,
                ..Limits::default()
            }
        ),
        Err(Error::Limit)
    ));
    let outlines = Vec::with_capacity(8192);
    assert!(matches!(
        prepare_cut(
            previous(Geometry::default()),
            outlines,
            &mut Plain,
            Limits {
                bytes: 50000,
                ..Limits::default()
            }
        ),
        Err(Error::Limit)
    ));
    let cut = prepare_cut(
        previous(Geometry {
            extra: Some(Vec::new()),
            ..Geometry::default()
        }),
        Vec::new(),
        &mut Plain,
        Limits::default(),
    )
    .unwrap();
    assert!(cut.prepared.geometry.extra.unwrap().is_empty());
    assert!(cut.sides.is_empty());
}

#[test]
fn cancellation_at_every_source_query_retires_the_whole_candidate() {
    struct Cancelling<'a> {
        inner: Provider<'a>,
        at: usize,
        flag: Arc<AtomicBool>,
    }
    impl CutSource for Cancelling<'_> {
        type Error = usize;
        fn label(&mut self, x: f64, y: f64) -> Result<u8, usize> {
            let label = self.inner.label(x, y)?;
            if self.inner.cursor == self.at + 1 {
                self.flag.store(true, Ordering::Relaxed);
            }
            Ok(label)
        }
    }
    let mut cancellations = 0;
    for c in load().cases {
        for j in c.jobs {
            let g = input(&j);
            for at in 0..j.calls.len() {
                let flag = Arc::new(AtomicBool::new(false));
                let mut source = Cancelling {
                    inner: Provider {
                        calls: &j.calls,
                        cursor: 0,
                        fail: None,
                    },
                    at,
                    flag: flag.clone(),
                };
                HEAP.with(|h| h.set(Some((0, 0))));
                let result = prepare_cut_controlled(
                    Prepared {
                        geometry: copy(&g),
                        work: 123,
                        peak_bytes: 999,
                        passes: 0,
                    },
                    c.outlines.clone(),
                    &mut source,
                    Limits::default(),
                    flag.clone(),
                );
                let (live, _) = HEAP.with(|h| h.replace(None).unwrap());
                assert!(
                    matches!(result, Err(Error::Cancelled)),
                    "{} cancellation{at}",
                    c.name
                );
                assert_eq!(live, 0);
                cancellations += 1;
            }
            let flag = Arc::new(AtomicBool::new(true));
            let mut source = Provider {
                calls: &j.calls,
                cursor: 0,
                fail: None,
            };
            assert!(matches!(
                prepare_cut_controlled(
                    Prepared {
                        geometry: copy(&g),
                        work: 0,
                        peak_bytes: 0,
                        passes: 0
                    },
                    c.outlines.clone(),
                    &mut source,
                    Limits::default(),
                    flag
                ),
                Err(Error::Cancelled)
            ));
            assert_eq!(source.cursor, 0);
        }
    }
    assert_eq!(cancellations, 3576);
}
