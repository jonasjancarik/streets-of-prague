use serde::Deserialize;
use sop_world::canvas_lines::{Error, Limits, Polygon, rasterize};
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
struct Golden {
    browser: String,
    cases: Vec<Case>,
}
#[derive(Deserialize)]
struct Case {
    name: String,
    width: usize,
    height: usize,
    device: Vec<Polygon>,
    polys: Vec<Vec<Vec<[f64; 2]>>>,
    #[serde(rename = "box")]
    bounds: [f64; 4],
    cells: Vec<u8>,
}
fn load() -> Golden {
    const CAP: usize = 32 * 1024 * 1024;
    let mut bytes = Vec::new();
    flate2::read::GzDecoder::new(
        &include_bytes!("../../../tests/fixtures/canvas-masks.json.gz")[..],
    )
    .take(CAP as u64 + 1)
    .read_to_end(&mut bytes)
    .unwrap();
    assert!(bytes.len() <= CAP);
    serde_json::from_slice(&bytes).unwrap()
}
#[test]
fn actual_pinned_chrome_line_masks_match_every_cell() {
    let g = load();
    assert_eq!(g.browser, "158.0.8127.89");
    assert_eq!(g.cases.len(), 598);
    let (mut cells, mut failures, mut max_work) = (0usize, Vec::new(), 0u64);
    for c in g.cases {
        assert_eq!(c.device.len(), c.polys.len());
        for (device, local) in c.device.iter().zip(&c.polys) {
            assert_eq!(device.len(), local.len());
            for (device, local) in device.iter().zip(local) {
                assert_eq!(device.len(), local.len());
                for (device, local) in device.iter().zip(local) {
                    assert_eq!(
                        device[0].to_bits(),
                        (((local[0] - c.bounds[0]) * 2.) as f32).to_bits()
                    );
                    assert_eq!(
                        device[1].to_bits(),
                        (((c.bounds[3] - local[1]) * 2.) as f32).to_bits()
                    );
                }
            }
        }
        let got = rasterize(c.width, c.height, &c.device, Limits::default());
        match got {
            Err(e) => failures.push(format!("{}: {e:?}", c.name)),
            Ok(mask) => {
                max_work = max_work.max(mask.work);
                assert_eq!(mask.cells.len(), c.cells.len());
                let differences = mask
                    .cells
                    .iter()
                    .zip(&c.cells)
                    .enumerate()
                    .filter(|(_, (a, b))| a != b)
                    .map(|(i, (a, b))| (i, *a, *b))
                    .collect::<Vec<_>>();
                if !differences.is_empty() {
                    failures.push(format!(
                        "{}: {} differences {:?}",
                        c.name,
                        differences.len(),
                        &differences[..differences.len().min(5)]
                    ));
                }
            }
        }
        cells += c.cells.len();
    }
    eprintln!(
        "Canvas: {cells} cells, {} failed masks, maximum charged work {max_work}",
        failures.len()
    );
    assert_eq!(cells, 7_866_982);
    for row in &failures {
        eprintln!("{row}");
    }
    assert!(failures.is_empty());
}

#[test]
fn all_admission_limits_and_work_exhaustion_return_errors_without_partial_output() {
    let polygon = vec![vec![vec![[1., 1.], [8., 1.], [4., 9.]]]];
    let good = rasterize(16, 16, &polygon, Limits::default()).unwrap();
    assert!(good.cells.contains(&255));
    assert_eq!((good.width, good.height), (16, 16));
    for limits in [
        Limits {
            cells: 255,
            ..Default::default()
        },
        Limits {
            dimension: 15,
            ..Default::default()
        },
        Limits {
            polygons: 0,
            ..Default::default()
        },
        Limits {
            contours: 0,
            ..Default::default()
        },
        Limits {
            vertices: 2,
            ..Default::default()
        },
        Limits {
            edges: 10,
            ..Default::default()
        },
        Limits {
            coordinate: 8.,
            ..Default::default()
        },
        Limits {
            scratch_bytes: 1,
            ..Default::default()
        },
        Limits {
            work: 0,
            ..Default::default()
        },
        Limits {
            work: good.work - 1,
            ..Default::default()
        },
    ] {
        assert!(matches!(
            rasterize(16, 16, &polygon, limits),
            Err(Error::Limit)
        ));
    }
    assert!(matches!(
        rasterize(usize::MAX, 2, &polygon, Limits::default()),
        Err(Error::Limit)
    ));
    assert!(matches!(
        rasterize(
            4097,
            1,
            &polygon,
            Limits {
                dimension: usize::MAX,
                ..Default::default()
            }
        ),
        Err(Error::Limit)
    ));
    assert!(matches!(
        rasterize(0, 16, &polygon, Limits::default()),
        Err(Error::Invalid)
    ));
    assert!(matches!(
        rasterize(
            16,
            16,
            &polygon,
            Limits {
                coordinate: f32::NAN,
                ..Default::default()
            }
        ),
        Err(Error::Invalid)
    ));
    let invalid = vec![vec![vec![[f32::NAN, 0.], [1., 1.], [1., 0.]]]];
    assert!(matches!(
        rasterize(16, 16, &invalid, Limits::default()),
        Err(Error::Invalid)
    ));
    let over = vec![vec![vec![[8193., 0.], [1., 1.], [1., 0.]]]];
    assert!(matches!(
        rasterize(16, 16, &over, Limits::default()),
        Err(Error::Limit)
    ));
    let again = rasterize(
        16,
        16,
        &polygon,
        Limits {
            work: good.work,
            ..Default::default()
        },
    )
    .unwrap();
    assert_eq!(again.cells, good.cells);
    assert_eq!(again.work, good.work);
}

#[test]
fn bounded_self_intersections_and_extreme_admitted_coordinates_never_panic() {
    let mut seed = 11u32;
    for i in 0..1000 {
        let n = 3 + i % 31;
        let mut ring = Vec::with_capacity(n);
        for _ in 0..n {
            let mut p = [0.; 2];
            for v in &mut p {
                seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
                *v = ((seed >> 8) as f32 / (1u32 << 24) as f32) * 200. - 100.;
            }
            ring.push(p);
        }
        let result = rasterize(32, 32, &[vec![ring]], Limits::default());
        assert!(result.is_ok() || matches!(result, Err(Error::Limit)));
    }
    for p in [
        [[-8192., -8192.], [8192., 8192.], [-8192., 8192.]],
        [[0., 0.], [4096., 0.25], [0., 4096.]],
    ] {
        let _ = rasterize(32, 32, &[vec![p.to_vec()]], Limits::default()).unwrap();
    }
}

#[test]
fn raster_work_uses_six_prepared_buffers_and_never_allocates_per_edge_or_trapezoid() {
    let g = load();
    for name in [
        "triangle:3",
        "self-star:13",
        "outside-clip:7",
        "original:ujezd-4_2:1:1",
    ] {
        let Some(c) = g.cases.iter().find(|c| c.name == name) else {
            panic!("missing actual reference case {name}");
        };
        ALLOCS.with(|n| n.set(0));
        TRACK.with(|t| t.set(true));
        let mask = rasterize(c.width, c.height, &c.device, Limits::default()).unwrap();
        TRACK.with(|t| t.set(false));
        assert_eq!(ALLOCS.with(Cell::get), 6, "{name}");
        assert_eq!(mask.cells, c.cells);
    }
    let c = &g.cases[0];
    ALLOCS.with(|n| n.set(0));
    TRACK.with(|t| t.set(true));
    let result = rasterize(
        c.width,
        c.height,
        &c.device,
        Limits {
            work: 0,
            ..Default::default()
        },
    );
    TRACK.with(|t| t.set(false));
    assert!(matches!(result, Err(Error::Limit)));
    assert_eq!(ALLOCS.with(Cell::get), 0);
}

#[test]
fn pre_curve_line_work_and_draw_abi_remain_unchanged() {
    #[derive(Deserialize)]
    struct Baseline {
        draw_bytes: usize,
        pointer_bytes: usize,
        work: Vec<(String, u64)>,
    }
    let baseline: Baseline = serde_json::from_slice(include_bytes!(
        "../../../tests/fixtures/canvas-line-work-baseline.json"
    ))
    .unwrap();
    if std::mem::size_of::<usize>() == baseline.pointer_bytes {
        assert_eq!(
            std::mem::size_of::<sop_world::canvas_lines::Draw<'_>>(),
            baseline.draw_bytes
        );
    }
    let g = load();
    assert_eq!(baseline.work.len(), g.cases.len());
    let mut total = 0;
    for (c, (name, work)) in g.cases.iter().zip(&baseline.work) {
        assert_eq!(&c.name, name);
        let image = rasterize(c.width, c.height, &c.device, Limits::default()).unwrap();
        assert_eq!(image.work, *work, "{}", c.name);
        total += image.work;
    }
    assert_eq!(total, 19_280_902);
}
