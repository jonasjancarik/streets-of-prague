use serde::Deserialize;
use sop_world::canvas_lines::{Cap, Draw, Error, Limits, Paint, Polygon, Ring, render_opaque};
use std::{
    alloc::{GlobalAlloc, Layout, System},
    cell::Cell,
    io::Read,
};
thread_local! {static TRACK:Cell<bool>=const{Cell::new(false)};static LIVE:Cell<usize>=const{Cell::new(0)};static PEAK:Cell<usize>=const{Cell::new(0)};}
struct Allocator;
fn increase(n: usize) {
    if TRACK.try_with(Cell::get).unwrap_or(false) {
        let _ = LIVE.try_with(|v| {
            v.set(v.get() + n);
            let _ = PEAK.try_with(|p| p.set(p.get().max(v.get())));
        });
    }
}
fn decrease(n: usize) {
    if TRACK.try_with(Cell::get).unwrap_or(false) {
        let _ = LIVE.try_with(|v| v.set(v.get() - n));
    }
}
unsafe impl GlobalAlloc for Allocator {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 {
        let p = unsafe { System.alloc(l) };
        if !p.is_null() {
            increase(l.size());
        }
        p
    }
    unsafe fn alloc_zeroed(&self, l: Layout) -> *mut u8 {
        let p = unsafe { System.alloc_zeroed(l) };
        if !p.is_null() {
            increase(l.size());
        }
        p
    }
    unsafe fn realloc(&self, p: *mut u8, l: Layout, n: usize) -> *mut u8 {
        let next = unsafe { System.realloc(p, l, n) };
        if !next.is_null() {
            decrease(l.size());
            increase(n);
        }
        next
    }
    unsafe fn dealloc(&self, p: *mut u8, l: Layout) {
        decrease(l.size());
        unsafe { System.dealloc(p, l) }
    }
}
#[global_allocator]
static ALLOCATOR: Allocator = Allocator;
#[derive(Deserialize)]
struct Golden {
    browser: String,
    cases: Vec<Case>,
}
#[derive(Deserialize)]
struct Case {
    name: String,
    width: usize,
    height: usize,
    device: Vec<Command>,
    red: Vec<u8>,
}
#[derive(Deserialize)]
#[serde(tag = "kind", rename_all = "lowercase")]
enum Command {
    Fill {
        polys: Vec<Polygon>,
        paint: String,
    },
    Stroke {
        lines: Vec<Ring>,
        width: f32,
        cap: String,
        paint: String,
    },
}
fn paint(s: &str) -> Paint {
    match s {
        "black" => Paint::Black,
        "white" => Paint::White,
        _ => panic!("source paint"),
    }
}
fn draws(commands: &[Command]) -> Vec<Draw<'_>> {
    commands
        .iter()
        .map(|c| match c {
            Command::Fill { polys, paint: p } => Draw::Fill {
                polygons: polys,
                paint: paint(p),
            },
            Command::Stroke {
                lines,
                width,
                cap,
                paint: p,
            } => Draw::Stroke {
                lines,
                width: *width,
                cap: match cap.as_str() {
                    "butt" => Cap::Butt,
                    "square" => Cap::Square,
                    _ => panic!("source cap"),
                },
                paint: paint(p),
            },
        })
        .collect()
}
fn decoded(gzip: &[u8]) -> Golden {
    const CAP: usize = 64 * 1024 * 1024;
    let mut bytes = Vec::new();
    flate2::read::GzDecoder::new(gzip)
        .take(CAP as u64 + 1)
        .read_to_end(&mut bytes)
        .unwrap();
    assert!(bytes.len() <= CAP);
    serde_json::from_slice(&bytes).unwrap()
}
fn load() -> Golden {
    decoded(include_bytes!(
        "../../../tests/fixtures/canvas-strokes.json.gz"
    ))
}
#[test]
fn wider_source_furniture_strokes_match_every_opaque_byte() {
    let f = decoded(include_bytes!(
        "../../../tests/fixtures/canvas-wide-strokes.json.gz"
    ));
    assert_eq!(f.browser, "158.0.8127.89");
    assert_eq!(f.cases.len(), 775);
    assert_eq!(
        f.cases.iter().map(|c| c.red.len()).sum::<usize>(),
        10_312_376
    );
    let mut failures = Vec::new();
    for c in f.cases {
        let r = render_opaque(c.width, c.height, &draws(&c.device), Limits::default())
            .unwrap_or_else(|e| panic!("{}: {e}", c.name));
        let errors = r
            .red
            .iter()
            .zip(&c.red)
            .enumerate()
            .filter(|(_, (a, b))| a != b)
            .take(8)
            .map(|(i, (a, b))| (i % c.width, i / c.width, a, b))
            .collect::<Vec<_>>();
        assert_eq!(r.red.len(), c.red.len());
        if !errors.is_empty() {
            failures.push(format!("{}: {errors:?}", c.name));
        }
    }
    assert!(
        failures.is_empty(),
        "{} wide failures: {:#?}",
        failures.len(),
        &failures[..failures.len().min(20)]
    );
}
#[test]
fn actual_source_butt_square_miter_strokes_match_every_opaque_byte() {
    let g = load();
    assert_eq!(g.browser, "158.0.8127.89");
    assert_eq!(g.cases.len(), 1117);
    let mut pixels = 0;
    let mut failures = Vec::new();
    for c in g.cases {
        match render_opaque(c.width, c.height, &draws(&c.device), Limits::default()) {
            Err(e) => failures.push(format!("{}: {e:?}", c.name)),
            Ok(image) => {
                assert_eq!(image.red.len(), c.red.len());
                let mut count = 0;
                let mut first = Vec::new();
                for (i, (a, b)) in image.red.iter().zip(&c.red).enumerate() {
                    if a != b {
                        count += 1;
                        if first.len() < 5 {
                            first.push((i, *a, *b));
                        }
                    }
                }
                if count > 0 {
                    failures.push(format!("{}: {count} differences {first:?}", c.name));
                }
            }
        }
        pixels += c.red.len();
    }
    eprintln!(
        "Canvas strokes: {pixels} raw bytes, {} failed cases",
        failures.len()
    );
    assert_eq!(pixels, 10_421_633);
    for f in &failures {
        eprintln!("{f}");
    }
    assert!(failures.is_empty());
}

#[test]
fn stroke_owned_geometry_is_budgeted_and_failure_releases_every_prepared_buffer() {
    let g = load();
    for name in [
        "synthetic:right:1.8:square:white",
        "synthetic:crossing:27:square:black",
        "real-walls:centrum:0",
        "real-passages:ujezd:0",
    ] {
        let c = g.cases.iter().find(|c| c.name == name).unwrap();
        let commands = draws(&c.device);
        let good = render_opaque(c.width, c.height, &commands, Limits::default()).unwrap();
        LIVE.with(|v| v.set(0));
        PEAK.with(|p| p.set(0));
        TRACK.with(|t| t.set(true));
        let image = render_opaque(c.width, c.height, &commands, Limits::default()).unwrap();
        let retained = LIVE.with(Cell::get);
        let peak = PEAK.with(Cell::get);
        drop(image);
        let after_drop = LIVE.with(Cell::get);
        TRACK.with(|t| t.set(false));
        assert_eq!(retained, c.width * c.height);
        assert!(peak <= Limits::default().scratch_bytes);
        assert_eq!(after_drop, 0);
        LIVE.with(|v| v.set(0));
        TRACK.with(|t| t.set(true));
        let failure = render_opaque(
            c.width,
            c.height,
            &commands,
            Limits {
                work: good.work - 1,
                ..Default::default()
            },
        );
        let after_failure = LIVE.with(Cell::get);
        TRACK.with(|t| t.set(false));
        assert!(matches!(failure, Err(Error::Limit)));
        assert_eq!(after_failure, 0);
    }
    // The source one-edge clipped branch and the maximum admitted open width
    // share the same owned-geometry/scan budget, including failure cleanup.
    let wide = decoded(include_bytes!(
        "../../../tests/fixtures/canvas-wide-strokes.json.gz"
    ));
    for name in [
        "join:0:-1e-7:1:square",
        "synthetic:clipped-diagonal:64:square:white",
    ] {
        let c = wide.cases.iter().find(|c| c.name == name).unwrap();
        let commands = draws(&c.device);
        let good = render_opaque(c.width, c.height, &commands, Limits::default()).unwrap();
        LIVE.with(|v| v.set(0));
        PEAK.with(|v| v.set(0));
        TRACK.with(|v| v.set(true));
        let image = render_opaque(c.width, c.height, &commands, Limits::default()).unwrap();
        let retained = LIVE.with(Cell::get);
        let peak = PEAK.with(Cell::get);
        drop(image);
        let released = LIVE.with(Cell::get);
        TRACK.with(|v| v.set(false));
        assert_eq!(retained, c.width * c.height);
        assert!(peak <= Limits::default().scratch_bytes);
        assert_eq!(released, 0);
        LIVE.with(|v| v.set(0));
        TRACK.with(|v| v.set(true));
        let failure = render_opaque(
            c.width,
            c.height,
            &commands,
            Limits {
                work: good.work - 1,
                ..Default::default()
            },
        );
        let released = LIVE.with(Cell::get);
        TRACK.with(|v| v.set(false));
        assert!(matches!(failure, Err(Error::Limit)));
        assert_eq!(released, 0);
    }
}
#[test]
fn stroke_admission_refuses_hairlines_invalid_data_and_generated_geometry_limits() {
    let line = vec![vec![[2., 3.], [8., 10.], [14., 3.]]];
    for width in [0.25, 1., 64.00001] {
        let d = [Draw::Stroke {
            lines: &line,
            width,
            cap: Cap::Butt,
            paint: Paint::White,
        }];
        assert!(matches!(
            render_opaque(16, 16, &d, Limits::default()),
            Err(Error::Unsupported)
        ));
    }
    for width in [0., -1., f32::NAN] {
        let d = [Draw::Stroke {
            lines: &line,
            width,
            cap: Cap::Butt,
            paint: Paint::White,
        }];
        assert!(matches!(
            render_opaque(16, 16, &d, Limits::default()),
            Err(Error::Invalid)
        ));
    }
    let d = [Draw::Stroke {
        lines: &line,
        width: 1.8,
        cap: Cap::Butt,
        paint: Paint::White,
    }];
    let good = render_opaque(16, 16, &d, Limits::default()).unwrap();
    assert!(good.red.contains(&255));
    for limits in [
        Limits {
            vertices: 25,
            ..Default::default()
        },
        Limits {
            edges: 79,
            ..Default::default()
        },
        Limits {
            scratch_bytes: 1,
            ..Default::default()
        },
        Limits {
            work: good.work - 1,
            ..Default::default()
        },
    ] {
        assert!(matches!(
            render_opaque(16, 16, &d, limits),
            Err(Error::Limit)
        ));
    }
    assert_eq!(
        render_opaque(
            16,
            16,
            &d,
            Limits {
                work: good.work,
                ..Default::default()
            }
        )
        .unwrap()
        .red,
        good.red
    );
    let over = vec![vec![[8191., 0.], [8191., 2.]]];
    assert!(matches!(
        render_opaque(
            16,
            16,
            &[Draw::Stroke {
                lines: &over,
                width: 2.,
                cap: Cap::Square,
                paint: Paint::White
            }],
            Limits::default()
        ),
        Err(Error::Limit)
    ));
    let invalid = vec![vec![[f32::NAN, 0.], [1., 0.]]];
    assert!(matches!(
        render_opaque(
            16,
            16,
            &[Draw::Stroke {
                lines: &invalid,
                width: 2.,
                cap: Cap::Square,
                paint: Paint::White
            }],
            Limits::default()
        ),
        Err(Error::Invalid)
    ));
    let mut tangent = vec![[8., 8.]; 500];
    tangent.push([8. + 1. / 32768., 8.]);
    assert!(matches!(
        render_opaque(
            16,
            16,
            &[Draw::Stroke {
                lines: &[tangent],
                width: 1.8,
                cap: Cap::Square,
                paint: Paint::White
            }],
            Limits {
                work: 3000,
                ..Default::default()
            }
        ),
        Err(Error::Limit)
    ));
}
