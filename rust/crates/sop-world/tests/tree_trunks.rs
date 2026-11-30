// Export is coordinated with the concurrent canvas lane before integration.
#[path = "../src/tree_trunks.rs"]
mod tree_trunks;
use serde_json::Value;
use sop_core::network::{GraphBudget, GraphLimits};
use std::{
    alloc::{GlobalAlloc, Layout, System},
    cell::Cell,
    collections::BTreeMap,
    io::Read,
};
use tree_trunks::*;
thread_local! { static COUNTS:Cell<Option<usize>>=const {Cell::new(None)}; }
struct Counted;
fn count() {
    let _ = COUNTS.try_with(|n| {
        if let Some(v) = n.get() {
            n.set(Some(v + 1));
        }
    });
}
unsafe impl GlobalAlloc for Counted {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 {
        count();
        unsafe { System.alloc(l) }
    }
    unsafe fn alloc_zeroed(&self, l: Layout) -> *mut u8 {
        count();
        unsafe { System.alloc_zeroed(l) }
    }
    unsafe fn realloc(&self, p: *mut u8, l: Layout, n: usize) -> *mut u8 {
        count();
        unsafe { System.realloc(p, l, n) }
    }
    unsafe fn dealloc(&self, p: *mut u8, l: Layout) {
        count();
        unsafe { System.dealloc(p, l) }
    }
}
#[global_allocator]
static ALLOCATOR: Counted = Counted;
fn fixture() -> Value {
    let mut bytes = Vec::new();
    flate2::read::GzDecoder::new(
        include_bytes!("../../../tests/fixtures/tree-trunks.json.gz").as_slice(),
    )
    .read_to_end(&mut bytes)
    .unwrap();
    serde_json::from_slice(&bytes).unwrap()
}
type FixtureInput = (
    Geo,
    usize,
    usize,
    Vec<u8>,
    LooseCells,
    Vec<[f32; 16]>,
    [usize; 3],
);
fn input(v: &Value) -> FixtureInput {
    let array = |v: &Value| serde_json::from_value(v.clone()).unwrap();
    let geo = Geo {
        size: array(&v["geo"]["size"]),
        origin: array(&v["geo"]["origin"]),
    };
    let loose: Vec<(usize, Vec<u32>)> = serde_json::from_value(v["loose"].clone()).unwrap();
    (
        geo,
        v["width"].as_u64().unwrap() as usize,
        v["height"].as_u64().unwrap() as usize,
        serde_json::from_value(v["cells"].clone()).unwrap(),
        loose.into_iter().collect(),
        serde_json::from_value(v["matrices"].clone()).unwrap(),
        [
            v["big"].as_u64().unwrap() as usize,
            v["shrubs"].as_u64().unwrap() as usize,
            v["conifers"].as_u64().unwrap() as usize,
        ],
    )
}
#[test]
fn actual_worker_cells_loose_owners_identity_and_ground_order() {
    let f = fixture();
    let budget = GraphBudget::new(GraphLimits::default());
    for c in f["cases"].as_array().unwrap() {
        let (geo, w, h, cells, loose, matrices, [big, shrubs, conifers]) = input(&c["input"]);
        let mut queries = Vec::new();
        let out = stamp(
            Raster {
                geo,
                width: w,
                height: h,
                cells: &cells,
                loose: &loose,
            },
            Trees {
                matrices: &matrices,
                big,
                shrubs,
                conifers,
            },
            &budget,
            Limits::default(),
            |x, y| {
                queries.push([x, y]);
                Ok(12.5 + x * 0.03 - y * 0.017)
            },
        )
        .unwrap();
        let expected = &c["output"];
        let name = c["name"].as_str().unwrap();
        assert_eq!(out.width, w);
        assert_eq!(out.height, h);
        assert_eq!(
            serde_json::to_value(&out.cells).unwrap(),
            expected["cells"],
            "{name} cells"
        );
        assert_eq!(
            serde_json::to_value(out.loose.iter().collect::<Vec<_>>()).unwrap(),
            expected["loose"],
            "{name} loose"
        );
        let b: Vec<f32> = serde_json::from_value(expected["breakable"].clone()).unwrap();
        assert_eq!(out.breakable, b, "{name} breakable");
        assert_eq!(
            serde_json::to_value(queries).unwrap(),
            expected["queries"],
            "{name} ground queries"
        );
        let expected_owners: Vec<(usize, usize)> =
            serde_json::from_value(expected["ownerCells"].clone()).unwrap();
        let mut ids: Vec<&sop_core::tree_escape::Trunk> = Vec::new();
        let mut actual = Vec::new();
        for (cell, trunk) in out.owners() {
            let id = ids.iter().position(|t| t.same(trunk)).unwrap_or_else(|| {
                ids.push(trunk);
                ids.len() - 1
            });
            actual.push((cell, id));
            assert!(out.trunk_at(cell).unwrap().same(trunk));
        }
        assert_eq!(actual, expected_owners, "{name} identity");
        for (id, t) in ids.iter().enumerate() {
            let shape = t.shape();
            let e = &expected["shapes"][id];
            for (n, a) in [("x", shape.x), ("y", shape.y), ("radius", shape.radius)] {
                assert!(a == e[n].as_f64().unwrap(), "{name} {n}: {a} != {}", e[n]);
            }
        }
        assert!(out.retained_bytes() <= Limits::default().bytes);
        drop(ids);
        drop(out);
        assert_eq!(budget.usage().points, 0);
        assert_eq!(budget.usage().bytes, 0);
    }
}
#[test]
fn failed_preparation_preserves_inputs_and_releases_partial_identity_leases() {
    let geo = Geo {
        size: [8., 8.],
        origin: [4., 4.],
    };
    let cells = vec![0; 256];
    let loose = BTreeMap::new();
    let matrix = |x: f32| {
        let mut m = [0.; 16];
        m[0] = 2.;
        m[12] = x;
        m[15] = 1.;
        m
    };
    let matrices = [matrix(-2.), matrix(2.)];
    let trees = Trees {
        matrices: &matrices,
        big: 0,
        shrubs: 0,
        conifers: 0,
    };
    let raster = Raster {
        geo,
        width: 16,
        height: 16,
        cells: &cells,
        loose: &loose,
    };
    let empty = GraphBudget::new(GraphLimits {
        points: 1,
        ..GraphLimits::default()
    });
    assert_eq!(
        stamp(raster, trees, &empty, Limits::default(), |_, _| Ok(0.)).err(),
        Some(Error::Identity)
    );
    assert_eq!(empty.usage().points, 0);
    let ample = GraphBudget::new(GraphLimits::default());
    let mut calls = 0;
    assert_eq!(
        stamp(
            raster,
            trees,
            &ample,
            Limits {
                work: 1,
                ..Limits::default()
            },
            |_, _| {
                calls += 1;
                Ok(0.)
            }
        )
        .err(),
        Some(Error::Limit)
    );
    assert_eq!(calls, 0);
    assert_eq!(
        stamp(raster, trees, &ample, Limits::default(), |_, _| Err(
            Error::Ground
        ))
        .err(),
        Some(Error::Ground)
    );
    assert_eq!(
        stamp(
            raster,
            trees,
            &ample,
            Limits {
                bytes: 256,
                ..Limits::default()
            },
            |_, _| Ok(0.)
        )
        .err(),
        Some(Error::Limit)
    );
    assert_eq!(cells, vec![0; 256]);
    assert!(loose.is_empty());
    assert_eq!(ample.usage().points, 0);
    let a = stamp(raster, trees, &ample, Limits::default(), |_, _| Ok(0.)).unwrap();
    let b = stamp(raster, trees, &ample, Limits::default(), |_, _| Ok(0.)).unwrap();
    let (cell, trunk) = a.owners().next().unwrap();
    assert!(!trunk.same(b.trunk_at(cell).unwrap()));
    let retained = trunk.clone();
    COUNTS.with(|n| n.set(Some(0)));
    for i in 0..20_000 {
        let t = std::hint::black_box(a.trunk_at(if i % 2 == 0 { cell } else { usize::MAX }));
        std::hint::black_box(t.map(|t| (t.same(&retained), t.shape())));
    }
    let allocations = COUNTS.with(|n| n.replace(None).unwrap());
    assert_eq!(allocations, 0);
    drop(a);
    drop(b);
    assert_eq!(ample.usage().points, 1);
    drop(retained);
    assert_eq!(ample.usage().points, 0);
}
