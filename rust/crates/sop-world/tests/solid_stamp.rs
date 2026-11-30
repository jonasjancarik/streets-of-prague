use serde::Deserialize;
use std::{
    alloc::{GlobalAlloc, Layout, System},
    cell::Cell,
};
#[derive(Clone, Copy, Default)]
struct Heap {
    live: usize,
    peak: usize,
}
thread_local! {static HEAP:Cell<Option<Heap>>=const{Cell::new(None)};}
struct Counted;
fn heap_change(old: usize, new: usize) {
    let _ = HEAP.try_with(|s| {
        if let Some(mut h) = s.get() {
            h.live = h.live.checked_sub(old).unwrap() + new;
            h.peak = h.peak.max(h.live);
            s.set(Some(h));
        }
    });
}
unsafe impl GlobalAlloc for Counted {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 {
        let p = unsafe { System.alloc(l) };
        if !p.is_null() {
            heap_change(0, l.size());
        }
        p
    }
    unsafe fn dealloc(&self, p: *mut u8, l: Layout) {
        heap_change(l.size(), 0);
        unsafe { System.dealloc(p, l) }
    }
    unsafe fn realloc(&self, p: *mut u8, l: Layout, n: usize) -> *mut u8 {
        let p = unsafe { System.realloc(p, l, n) };
        if !p.is_null() {
            heap_change(l.size(), n);
        }
        p
    }
}
#[global_allocator]
static ALLOCATOR: Counted = Counted;
use sop_world::{
    raster::Geo,
    solid_stamp::{self, Error, Limits, Solid},
};
#[derive(Deserialize)]
struct Output {
    cells: Vec<u8>,
    loose: Vec<(u32, Vec<u32>)>,
}
#[derive(Deserialize)]
struct RawGeo {
    size: [f64; 2],
    origin: [f64; 2],
}
#[derive(Deserialize)]
struct Case {
    name: String,
    geo: RawGeo,
    cells: Vec<u8>,
    solids: Vec<Solid>,
    width: usize,
    height: usize,
    output: Output,
}
#[derive(Deserialize)]
struct Fixture {
    cases: Vec<Case>,
}
#[test]
fn actual_source_furniture_post_cells_and_ordered_shared_owners() {
    let bytes = sop_world::unpack(include_bytes!(
        "../../../tests/fixtures/solid-stamp.json.gz"
    ))
    .unwrap();
    let f: Fixture = serde_json::from_slice(&bytes).unwrap();
    for c in f.cases {
        let r = solid_stamp::stamp(
            Geo {
                size: c.geo.size,
                origin: c.geo.origin,
            },
            &c.cells,
            &c.solids,
            Limits::default(),
        )
        .unwrap_or_else(|e| panic!("{}: {e}", c.name));
        assert_eq!([r.width, r.height], [c.width, c.height]);
        assert_eq!(r.cells, c.output.cells, "{} cells", c.name);
        let actual = r
            .loose_order
            .iter()
            .map(|i| (*i, r.loose[&(*i as usize)].clone()))
            .collect::<Vec<_>>();
        assert_eq!(
            actual, c.output.loose,
            "{} ordered map and owner arrays",
            c.name
        );
        assert!(r.retained_bytes() <= Limits::default().bytes);
        assert!(r.work <= Limits::default().work);
    }
}
#[test]
fn rejected_preparation_preserves_the_complete_input_grid() {
    let geo = Geo {
        size: [8., 8.],
        origin: [4., 4.],
    };
    let cells = vec![254; 256];
    assert!(matches!(
        solid_stamp::stamp(
            geo,
            &cells,
            &[],
            Limits {
                work: 0,
                ..Limits::default()
            }
        ),
        Err(Error::Limit)
    ));
    let solid = Solid {
        x: 0.,
        y: 0.,
        angle: 0.,
        size: [0.95, 0.42],
        spot: 0,
    };
    for limits in [
        Limits {
            cells: 255,
            ..Limits::default()
        },
        Limits {
            solids: 0,
            ..Limits::default()
        },
        Limits {
            bytes: 512,
            ..Limits::default()
        },
        Limits {
            work: 0,
            ..Limits::default()
        },
    ] {
        assert!(matches!(
            solid_stamp::stamp(geo, &cells, &[solid], limits),
            Err(Error::Limit)
        ));
        assert!(cells.iter().all(|v| *v == 254));
    }
    for bad in [
        Solid {
            x: f64::NAN,
            ..solid
        },
        Solid {
            size: [-1., 0.],
            ..solid
        },
        Solid { spot: -2, ..solid },
        Solid {
            spot: 1 << 21,
            ..solid
        },
    ] {
        assert!(matches!(
            solid_stamp::stamp(geo, &cells, &[bad], Limits::default()),
            Err(Error::Invalid)
        ));
    }
    // Fails after some private stamping, still never changes the source slice.
    assert!(matches!(
        solid_stamp::stamp(
            geo,
            &cells,
            &[solid],
            Limits {
                bytes: 1024,
                ..Limits::default()
            }
        ),
        Err(Error::Limit)
    ));
    assert!(cells.iter().all(|v| *v == 254));
}
#[test]
fn actual_source_preparation_peak_and_failure_cleanup_stay_within_admitted_bytes() {
    let bytes = sop_world::unpack(include_bytes!(
        "../../../tests/fixtures/solid-stamp.json.gz"
    ))
    .unwrap();
    let f: Fixture = serde_json::from_slice(&bytes).unwrap();
    for c in f.cases.iter().step_by(7) {
        for budget in [512, 1024, 4096, 16384, 65536, 262144] {
            HEAP.with(|h| h.set(Some(Heap::default())));
            let result = solid_stamp::stamp(
                Geo {
                    size: c.geo.size,
                    origin: c.geo.origin,
                },
                &c.cells,
                &c.solids,
                Limits {
                    bytes: budget,
                    ..Limits::default()
                },
            );
            let charged = result.as_ref().map(|r| r.retained_bytes()).unwrap_or(0);
            let retained = HEAP.with(|h| h.get().unwrap().live);
            drop(result);
            let heap = HEAP.with(|h| h.replace(None).unwrap());
            assert_eq!(heap.live, 0, "{} error/success cleanup", c.name);
            assert!(
                retained <= charged,
                "{} actual retained {} > charged {}",
                c.name,
                retained,
                charged
            );
            assert!(
                heap.peak <= budget,
                "{} actual peak {} > admitted {}",
                c.name,
                heap.peak,
                budget
            );
        }
    }
}
