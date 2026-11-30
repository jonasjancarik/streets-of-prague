use super::*;
use serde::Deserialize;
use std::io::Read;
use std::{
    alloc::{GlobalAlloc, Layout, System},
    cell::Cell,
};
thread_local! {static TRACK:Cell<bool>=const{Cell::new(false)};static ALLOCS:Cell<usize>=const{Cell::new(0)};static LIVE:Cell<usize>=const{Cell::new(0)};static PEAK:Cell<usize>=const{Cell::new(0)};static FAIL_AT:Cell<usize>=const{Cell::new(0)};}
struct Allocator;
fn attempt() -> bool {
    if TRACK.try_with(Cell::get).unwrap_or(false) {
        let n = ALLOCS.with(|v| {
            v.set(v.get() + 1);
            v.get()
        });
        return FAIL_AT.with(|v| v.get() != n);
    }
    true
}
fn add(n: usize) {
    if TRACK.try_with(Cell::get).unwrap_or(false) {
        LIVE.with(|v| {
            v.set(v.get() + n);
            PEAK.with(|p| p.set(p.get().max(v.get())));
        });
    }
}
fn remove(n: usize) {
    if TRACK.try_with(Cell::get).unwrap_or(false) {
        LIVE.with(|v| v.set(v.get() - n));
    }
}
unsafe impl GlobalAlloc for Allocator {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 {
        if !attempt() {
            return std::ptr::null_mut();
        }
        let p = unsafe { System.alloc(l) };
        if !p.is_null() {
            add(l.size());
        }
        p
    }
    unsafe fn alloc_zeroed(&self, l: Layout) -> *mut u8 {
        if !attempt() {
            return std::ptr::null_mut();
        }
        let p = unsafe { System.alloc_zeroed(l) };
        if !p.is_null() {
            add(l.size());
        }
        p
    }
    unsafe fn realloc(&self, p: *mut u8, l: Layout, n: usize) -> *mut u8 {
        if !attempt() {
            return std::ptr::null_mut();
        }
        let next = unsafe { System.realloc(p, l, n) };
        if !next.is_null() {
            remove(l.size());
            add(n);
        }
        next
    }
    unsafe fn dealloc(&self, p: *mut u8, l: Layout) {
        remove(l.size());
        unsafe { System.dealloc(p, l) }
    }
}
#[global_allocator]
static ALLOCATOR: Allocator = Allocator;
#[derive(Debug)]
struct Stats {
    allocs: usize,
    peak: usize,
    live: usize,
}
fn measure<T, E>(f: impl FnOnce() -> Result<T, E>, fail_at: usize) -> (Result<T, E>, Stats) {
    ALLOCS.with(|n| n.set(0));
    LIVE.with(|n| n.set(0));
    PEAK.with(|n| n.set(0));
    FAIL_AT.with(|n| n.set(fail_at));
    TRACK.with(|n| n.set(true));
    let result = f();
    let stats = Stats {
        allocs: ALLOCS.with(Cell::get),
        peak: PEAK.with(Cell::get),
        live: LIVE.with(Cell::get),
    };
    TRACK.with(|n| n.set(false));
    (result, stats)
}

#[test]
fn terrain_triangulation_allocations_are_fallible_and_charged() {
    use crate::ground_subdivision::{Budget, Error as GroundError, Limits};
    use crate::terrain_cut::earcut::triangulate_in;
    let points = [
        [0., 0.],
        [8., 0.],
        [8., 8.],
        [0., 8.],
        [2., 2.],
        [6., 2.],
        [6., 6.],
        [2., 6.],
    ];
    let make = || Budget {
        cancel: None,
        limits: Limits::default(),
        bytes: 0,
        peak: 0,
        work: 0,
    };
    let mut b = make();
    let (out, stats) = measure(|| triangulate_in(&points, &[4], &mut b), 0);
    let out = out.unwrap();
    assert_eq!(out.len(), 24);
    assert!(stats.peak <= b.peak);
    assert_eq!(stats.live, out.capacity() * std::mem::size_of::<usize>());
    assert_eq!(b.bytes, stats.live);
    eprintln!(
        "Earcut allocation peak={} <= charged={}, allocations={}",
        stats.peak, b.peak, stats.allocs
    );
    drop(out);
    for fail in 1..=stats.allocs {
        let mut b = make();
        let (result, stats) = measure(|| triangulate_in(&points, &[4], &mut b), fail);
        assert!(
            matches!(result, Err(GroundError::Allocation)),
            "allocation {fail}"
        );
        assert_eq!(stats.live, 0);
        assert_eq!(b.bytes, 0);
    }
}

#[test]
fn terrain_arrangement_allocations_are_fallible_and_charged() {
    use crate::ground_subdivision::{Budget, Error as GroundError, Limits};
    use crate::terrain_cut::{
        Vertex,
        arrangement::{ClipPlane, arrange_in},
    };
    struct Plane([f64; 3]);
    impl ClipPlane for Plane {
        fn distance(&self, p: [f64; 2]) -> f64 {
            (p[0] - self.0[0]) * self.0[1] + p[1] * self.0[2]
        }
    }
    let tri = [[-4., -4.], [4., -4.], [0., 5.]].map(|p| Vertex { p, alpha: 0. });
    let planes = [
        Plane([0., 1., 0.]),
        Plane([0., 0., 1.]),
        Plane([1., 1., 0.]),
    ];
    let refs = planes.iter().collect::<Vec<_>>();
    let make = || Budget {
        cancel: None,
        limits: Limits::default(),
        bytes: 0,
        peak: 0,
        work: 0,
    };
    let mut b = make();
    let (result, stats) = measure(|| arrange_in(tri, &refs, &mut b), 0);
    let result = result.unwrap();
    assert!(result.parts().count() > 2);
    assert!(stats.peak <= b.peak);
    assert!(stats.live <= result.retained_bytes());
    assert_eq!(b.bytes, result.retained_bytes());
    eprintln!(
        "Arrangement allocation peak={} <= charged={}, allocations={}",
        stats.peak, b.peak, stats.allocs
    );
    drop(result);
    for fail in 1..=stats.allocs {
        let mut b = make();
        let (result, stats) = measure(|| arrange_in(tri, &refs, &mut b), fail);
        assert!(
            matches!(result, Err(GroundError::Allocation)),
            "allocation {fail}"
        );
        assert_eq!(stats.live, 0);
        assert_eq!(b.bytes, 0);
    }
}

#[test]
fn terrain_outline_allocations_are_fallible_and_charged() {
    use crate::ground_subdivision::{Budget, Error as GroundError, Limits};
    use crate::terrain_cut::{Vertex, arrangement::outline_in};
    let cells = (0..3)
        .flat_map(|x| {
            (0..3).filter_map(move |y| {
                if x == 1 && y == 1 {
                    None
                } else {
                    Some(
                        [
                            [x as f64, y as f64],
                            [x as f64 + 1., y as f64],
                            [x as f64 + 1., y as f64 + 1.],
                            [x as f64, y as f64 + 1.],
                        ]
                        .map(|p| Vertex { p, alpha: 0. }),
                    )
                }
            })
        })
        .collect::<Vec<_>>();
    let refs = cells.iter().map(|p| p.as_slice()).collect::<Vec<_>>();
    let make = || Budget {
        cancel: None,
        limits: Limits::default(),
        bytes: 0,
        peak: 0,
        work: 0,
    };
    let mut b = make();
    let (result, stats) = measure(|| outline_in(&refs, 1., &mut b), 0);
    let result = result.unwrap();
    assert_eq!(result.parts().count(), 2);
    assert!(stats.peak <= b.peak);
    assert!(stats.live <= result.retained_bytes());
    assert_eq!(b.bytes, result.retained_bytes());
    eprintln!(
        "Outline allocation peak={} <= charged={}, allocations={}",
        stats.peak, b.peak, stats.allocs
    );
    drop(result);
    for fail in 1..=stats.allocs {
        let mut b = make();
        let (result, stats) = measure(|| outline_in(&refs, 1., &mut b), fail);
        assert!(
            matches!(result, Err(GroundError::Allocation)),
            "allocation {fail}"
        );
        assert_eq!(stats.live, 0);
        assert_eq!(b.bytes, 0);
    }
}
#[derive(Deserialize)]
struct Fixture {
    cases: Vec<Case>,
}
#[derive(Deserialize)]
struct Case {
    name: String,
    width: usize,
    height: usize,
    red: u8,
    pixels: Vec<u8>,
    args: Vec<[f64; 3]>,
    #[serde(default)]
    paint: u8,
    #[serde(default)]
    paint_white: bool,
    #[serde(default)]
    ordered: bool,
    #[serde(default)]
    after_fill: bool,
}
fn rectangle(x: f32, y: f32, w: f32, h: f32) -> Vec<Polygon> {
    vec![vec![vec![[x, y], [x + w, y], [x + w, y + h], [x, y + h]]]]
}
#[test]
fn actual_admitted_source_circles_and_ordered_composition_match_every_byte() {
    let mut bytes = Vec::new();
    flate2::read::GzDecoder::new(
        include_bytes!("../../../../../tests/fixtures/canvas-circles-audit.json.gz").as_slice(),
    )
    .take(32 * 1024 * 1024 + 1)
    .read_to_end(&mut bytes)
    .unwrap();
    assert!(bytes.len() <= 32 * 1024 * 1024);
    let fixture: Fixture = serde_json::from_slice(&bytes).unwrap();
    assert_pixels(fixture, (117, 32));
}
#[test]
fn new_actual_source_curve_clip_and_canvas_boundaries_match_every_byte() {
    let mut bytes = Vec::new();
    flate2::read::GzDecoder::new(
        include_bytes!("../../../../../tests/fixtures/canvas-circle-boundaries.json.gz").as_slice(),
    )
    .take(32 * 1024 * 1024 + 1)
    .read_to_end(&mut bytes)
    .unwrap();
    assert!(bytes.len() <= 32 * 1024 * 1024);
    let fixture: Fixture = serde_json::from_slice(&bytes).unwrap();
    assert_pixels(fixture, (1522, 0));
}
fn assert_pixels(fixture: Fixture, expected: (usize, usize)) {
    let (mut admitted, mut unsupported) = (0, 0);
    for c in fixture.cases {
        let background = rectangle(0.0, 0.0, c.width as f32, c.height as f32);
        let left = rectangle(0.0, 0.0, 36.25, 64.0);
        let after = rectangle(32.25, 0.0, 31.75, 64.0);
        let line = vec![vec![[0.0, 26.75], [64.0, 26.75]]];
        let mut draws = vec![CurveDraw::Existing(Draw::Fill {
            polygons: &background,
            paint: Paint::Red(c.red),
        })];
        if c.ordered {
            draws.push(CurveDraw::Existing(Draw::Fill {
                polygons: &left,
                paint: Paint::Red(40),
            }));
            draws.push(CurveDraw::Existing(Draw::Stroke {
                lines: &line,
                width: 5.0,
                cap: Cap::Butt,
                paint: Paint::Black,
            }));
        }
        draws.extend(c.args.iter().map(|p| CurveDraw::FullCircle {
            center: [p[0], p[1]],
            radius: p[2],
            paint: if c.paint_white {
                Paint::White
            } else if c.paint == 0 {
                Paint::Black
            } else {
                Paint::Red(c.paint)
            },
        }));
        if c.after_fill {
            draws.push(CurveDraw::Existing(Draw::Fill {
                polygons: &after,
                paint: Paint::Red(120),
            }));
        }
        let image = render_opaque_curves(
            c.width,
            c.height,
            &draws,
            Limits::default(),
            CurveLimits::default(),
        );
        if let Some(p) = c.args.iter().find(|p| (p[2] as f32) < 1.0) {
            assert_eq!(
                image.unwrap_err(),
                if (p[2] as f32) < 0.0 {
                    Error::Invalid
                } else {
                    Error::Unsupported
                },
                "{}",
                c.name
            );
            unsupported += 1;
            continue;
        }
        let image = image.unwrap_or_else(|e| panic!("{}: {e:?}", c.name));
        let bad: Vec<_> = image
            .red
            .iter()
            .zip(&c.pixels)
            .enumerate()
            .filter(|(_, (a, b))| a != b)
            .map(|(i, (&a, &b))| (i % c.width, i / c.width, a, b))
            .take(16)
            .collect();
        assert!(bad.is_empty(), "{}: {bad:?}", c.name);
        assert_eq!(image.red.len(), c.pixels.len());
        admitted += 1;
    }
    assert_eq!((admitted, unsupported), expected);
}

#[test]
fn mixed_preflight_caps_discard_failed_images() {
    let bg = rectangle(0.0, 0.0, 32.0, 32.0);
    let draws = [
        CurveDraw::Existing(Draw::Fill {
            polygons: &bg,
            paint: Paint::Red(120),
        }),
        CurveDraw::FullCircle {
            center: [16.1, 16.2],
            radius: 4.0,
            paint: Paint::Black,
        },
    ];
    let good =
        render_opaque_curves(32, 32, &draws, Limits::default(), CurveLimits::default()).unwrap();
    for limits in [
        Limits {
            work: 0,
            ..Limits::default()
        },
        Limits {
            work: good.work - 1,
            ..Limits::default()
        },
        Limits {
            scratch_bytes: 1,
            ..Limits::default()
        },
        Limits {
            vertices: 1,
            ..Limits::default()
        },
        Limits {
            edges: 1,
            ..Limits::default()
        },
    ] {
        assert_eq!(
            render_opaque_curves(32, 32, &draws, limits, CurveLimits::default()).unwrap_err(),
            Error::Limit
        );
    }
    for limits in [
        CurveLimits {
            circles: 0,
            ..CurveLimits::default()
        },
        CurveLimits {
            conic_quads: 0,
            ..CurveLimits::default()
        },
        CurveLimits {
            curve_edges: 0,
            ..CurveLimits::default()
        },
        CurveLimits {
            curve_bytes: 0,
            ..CurveLimits::default()
        },
    ] {
        assert_eq!(
            render_opaque_curves(32, 32, &draws, Limits::default(), limits).unwrap_err(),
            Error::Limit
        );
    }
    assert_eq!(
        render_opaque_curves(32, 32, &draws, Limits::default(), CurveLimits::default())
            .unwrap()
            .red,
        good.red
    );
}

#[test]
fn one_shared_kit_optional_sidecar_and_allocation_failures_are_bounded() {
    let bg = rectangle(0.0, 0.0, 32.0, 32.0);
    let mut draws = vec![CurveDraw::Existing(Draw::Fill {
        polygons: &bg,
        paint: Paint::Red(120),
    })];
    for count in [1, 100] {
        draws.truncate(1);
        draws.extend((0..count).map(|i| CurveDraw::FullCircle {
            center: [8.125 + f64::from(i % 8), 8.375 + f64::from(i % 7)],
            radius: 4.0,
            paint: Paint::Black,
        }));
        let (image, stats) = measure(
            || render_opaque_curves(32, 32, &draws, Limits::default(), CurveLimits::default()),
            0,
        );
        let image = image.unwrap();
        assert_eq!(stats.allocs, 8, "{stats:?}");
        assert_eq!(stats.live, 32 * 32);
        assert!(stats.peak < 128 * 1024 * 1024);
        drop(image);
        for fail in 1..=8 {
            let (result, stats) = measure(
                || render_opaque_curves(32, 32, &draws, Limits::default(), CurveLimits::default()),
                fail,
            );
            assert_eq!(result.unwrap_err(), Error::Allocation, "{stats:?}");
            assert_eq!(stats.live, 0, "{stats:?}");
        }
    }
    let (mut low, mut high) = (0, Limits::default().scratch_bytes);
    while low < high {
        let mid = low + (high - low) / 2;
        if render_opaque_curves(
            32,
            32,
            &draws,
            Limits {
                scratch_bytes: mid,
                ..Limits::default()
            },
            CurveLimits::default(),
        )
        .is_ok()
        {
            high = mid;
        } else {
            low = mid + 1;
        }
    }
    let (result, stats) = measure(
        || {
            render_opaque_curves(
                32,
                32,
                &draws,
                Limits {
                    scratch_bytes: low,
                    ..Limits::default()
                },
                CurveLimits::default(),
            )
        },
        0,
    );
    assert!(result.is_ok());
    assert!(stats.peak <= low, "{stats:?}, admitted{low}");
    drop(result);
    let (result, stats) = measure(
        || {
            render_opaque_curves(
                32,
                32,
                &draws,
                Limits {
                    scratch_bytes: low - 1,
                    ..Limits::default()
                },
                CurveLimits::default(),
            )
        },
        0,
    );
    assert_eq!(result.unwrap_err(), Error::Limit);
    assert_eq!(stats.allocs, 0);
    assert_eq!(stats.live, 0);
    let (result, stats) = measure(
        || {
            super::super::render_opaque(
                32,
                32,
                &[Draw::Fill {
                    polygons: &bg,
                    paint: Paint::Red(120),
                }],
                Limits::default(),
            )
        },
        0,
    );
    assert!(result.is_ok());
    assert_eq!(stats.allocs, 6);
    drop(result);

    // Owned stroke fronts/backs/rings overlap the shared kit and arena. Every
    // fallible allocation must release all earlier prepared geometry on error.
    let line = vec![vec![[2.0, 4.0], [10.0, 20.0], [30.0, 25.0]]];
    let ring = vec![vec![[8.0, 8.0], [24.0, 8.0], [24.0, 24.0], [8.0, 24.0]]];
    draws.push(CurveDraw::Existing(Draw::Stroke {
        lines: &line,
        width: 4.0,
        cap: Cap::Square,
        paint: Paint::Red(80),
    }));
    draws.push(CurveDraw::Existing(Draw::ClosedStroke {
        rings: &ring,
        width: 2.0,
        paint: Paint::White,
    }));
    let (result, stats) = measure(
        || render_opaque_curves(32, 32, &draws, Limits::default(), CurveLimits::default()),
        0,
    );
    assert!(result.is_ok());
    assert!(stats.allocs > 8);
    let count = stats.allocs;
    drop(result);
    for fail in 1..=count {
        let (result, stats) = measure(
            || render_opaque_curves(32, 32, &draws, Limits::default(), CurveLimits::default()),
            fail,
        );
        assert_eq!(result.unwrap_err(), Error::Allocation, "{stats:?}");
        assert_eq!(stats.live, 0, "{stats:?}");
    }
    let (mut low, mut high) = (0, Limits::default().scratch_bytes);
    while low < high {
        let mid = low + (high - low) / 2;
        if render_opaque_curves(
            32,
            32,
            &draws,
            Limits {
                scratch_bytes: mid,
                ..Limits::default()
            },
            CurveLimits::default(),
        )
        .is_ok()
        {
            high = mid;
        } else {
            low = mid + 1;
        }
    }
    let (result, stats) = measure(
        || {
            render_opaque_curves(
                32,
                32,
                &draws,
                Limits {
                    scratch_bytes: low,
                    ..Limits::default()
                },
                CurveLimits::default(),
            )
        },
        0,
    );
    assert!(result.is_ok());
    assert!(stats.peak <= low, "{stats:?}, admitted{low}");
    drop(result);
    let (result, stats) = measure(
        || {
            render_opaque_curves(
                32,
                32,
                &draws,
                Limits {
                    scratch_bytes: low - 1,
                    ..Limits::default()
                },
                CurveLimits::default(),
            )
        },
        0,
    );
    assert_eq!(result.unwrap_err(), Error::Limit);
    assert_eq!(stats.allocs, 0);
    assert_eq!(stats.live, 0);
}
