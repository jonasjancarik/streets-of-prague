use serde::Deserialize;
use serde_json::Value;
use sop_world::{
    ground_subdivision::{self as source, BendSettings, BendSource, Error, Geometry, Limits},
    road_height::Side,
};
use std::{
    alloc::{GlobalAlloc, Layout, System},
    cell::Cell,
};
thread_local! {static HEAP:Cell<Option<(isize,usize)>>=const{Cell::new(None)};}
struct Allocator;
fn bytes(old: usize, new: usize) {
    let _ = HEAP.try_with(|h| {
        if let Some((live, peak)) = h.get() {
            h.set(Some((
                live + new as isize - old as isize,
                peak.max((live + new as isize).max(0) as usize),
            )));
        }
    });
}
unsafe impl GlobalAlloc for Allocator {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 {
        bytes(0, l.size());
        unsafe { System.alloc(l) }
    }
    unsafe fn dealloc(&self, p: *mut u8, l: Layout) {
        bytes(l.size(), 0);
        unsafe { System.dealloc(p, l) }
    }
    unsafe fn realloc(&self, p: *mut u8, l: Layout, n: usize) -> *mut u8 {
        bytes(l.size(), n);
        unsafe { System.realloc(p, l, n) }
    }
}
#[global_allocator]
static ALLOCATOR: Allocator = Allocator;
#[derive(Deserialize)]
struct Input {
    pos: Vec<[f64; 3]>,
    idx: Vec<usize>,
    extra: Vec<f64>,
    fine: f64,
    flat: f64,
    boxes: Option<Vec<[f64; 4]>>,
    sides: bool,
}
#[derive(Deserialize)]
#[serde(tag = "kind", rename_all = "lowercase")]
enum Call {
    Side {
        x: Value,
        y: Value,
        value: u8,
    },
    Heights {
        x: Value,
        y: Value,
        side: Side,
        values: [Value; 3],
    },
}
#[derive(Deserialize)]
struct Case {
    name: String,
    input: Input,
    pos: Vec<[Value; 3]>,
    idx: Vec<usize>,
    extra: Vec<Value>,
    calls: Vec<Call>,
}
#[derive(Deserialize)]
struct Fixture {
    cases: Vec<Case>,
}
fn load() -> Fixture {
    serde_json::from_slice(
        &sop_world::unpack(include_bytes!(
            "../../../tests/fixtures/ground-bending.json.gz"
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
fn same(a: f64, b: f64) -> bool {
    a.is_nan() && b.is_nan() || a.to_bits() == b.to_bits()
}
fn geometry(i: &Input) -> Geometry {
    Geometry {
        positions: i.pos.clone(),
        indices: i.idx.clone(),
        extra: Some(i.extra.clone()),
    }
}
fn settings(i: &Input) -> BendSettings<'_> {
    BendSettings {
        fine: i.fine,
        flat: i.flat,
        road_boxes: i.boxes.as_deref(),
        has_sides: i.sides,
    }
}
struct Provider<'a> {
    calls: &'a [Call],
    at: usize,
    fail: Option<usize>,
}
impl Provider<'_> {
    fn next(&mut self) -> Result<&Call, ()> {
        let at = self.at;
        self.at += 1;
        if self.fail == Some(at) {
            return Err(());
        }
        Ok(&self.calls[at])
    }
}
impl BendSource for Provider<'_> {
    type Error = ();
    fn side(&mut self, x: f64, y: f64) -> Result<u8, ()> {
        let Call::Side {
            x: ex,
            y: ey,
            value: label,
        } = self.next()?
        else {
            panic!("expected source side call")
        };
        assert!(
            same(x, value(ex)) && same(y, value(ey)),
            "side: ({x:?},{y:?}) expected ({ex:?},{ey:?})"
        );
        Ok(*label)
    }
    fn heights(&mut self, x: f64, y: f64, side: Side) -> Result<[f64; 3], ()> {
        let Call::Heights {
            x: ex,
            y: ey,
            side: es,
            values,
        } = self.next()?
        else {
            panic!("expected source height triple")
        };
        assert!(
            same(x, value(ex)) && same(y, value(ey)),
            "height: ({x:?},{y:?}) expected ({ex:?},{ey:?})"
        );
        assert_eq!(side, *es);
        Ok(values.each_ref().map(value))
    }
}
#[test]
fn actual_source_bender_caches_sides_triplets_edges_and_all_topology_match() {
    let (mut peak_max, mut work_max) = (0, 0);
    for c in load().cases {
        let mut p = Provider {
            calls: &c.calls,
            at: 0,
            fail: None,
        };
        HEAP.with(|h| h.set(Some((0, 0))));
        let out = source::prepare_bent(
            geometry(&c.input),
            settings(&c.input),
            &mut p,
            Limits::default(),
        )
        .unwrap();
        assert_eq!(p.at, c.calls.len(), "{} source ordered queries", c.name);
        assert_eq!(out.geometry.indices, c.idx, "{} source topology", c.name);
        assert_eq!(out.geometry.positions.len(), c.pos.len());
        for (a, b) in out.geometry.positions.iter().zip(&c.pos) {
            for (a, b) in a.iter().zip(b) {
                assert!(same(*a, value(b)), "{} coordinate", c.name)
            }
        }
        for (a, b) in out.geometry.extra.as_ref().unwrap().iter().zip(&c.extra) {
            assert!(same(*a, value(b)))
        }
        let declared = out.peak_bytes;
        work_max = work_max.max(out.work);
        drop(out);
        let (live, peak) = HEAP.with(|h| h.replace(None).unwrap());
        assert_eq!(live, 0);
        assert!(peak <= declared);
        peak_max = peak_max.max(peak);
    }
    eprintln!("bent subdivision requested peak {peak_max} bytes, charged work {work_max}");
}
#[test]
fn caches_and_subdivision_share_one_work_byte_budget_and_release_failed_staging() {
    let c = load()
        .cases
        .into_iter()
        .find(|c| c.name == "terrain:true:16")
        .unwrap();
    let mut p = Provider {
        calls: &c.calls,
        at: 0,
        fail: None,
    };
    let out = source::prepare_bent(
        geometry(&c.input),
        settings(&c.input),
        &mut p,
        Limits::default(),
    )
    .unwrap();
    let (work, peak) = (out.work, out.peak_bytes);
    drop(out);
    for failure in 0..5 {
        let mut limits = Limits::default();
        let fail = match failure {
            0 => {
                limits.work = work - 1;
                None
            }
            1 => {
                limits.bytes = peak - 1;
                None
            }
            2 => Some(0),
            3 => Some(10),
            _ => Some(c.calls.len() - 1),
        };
        let mut p = Provider {
            calls: &c.calls,
            at: 0,
            fail,
        };
        HEAP.with(|h| h.set(Some((0, 0))));
        let result = source::prepare_bent(geometry(&c.input), settings(&c.input), &mut p, limits);
        assert!(result.is_err());
        if let Some(at) = fail {
            assert!(matches!(result, Err(Error::Refine(()))));
            assert_eq!(p.at, at + 1)
        }
        drop(result);
        let (live, _) = HEAP.with(|h| h.replace(None).unwrap());
        assert_eq!(live, 0, "failure {failure} cleanup");
    }
    let mut p = Provider {
        calls: &c.calls,
        at: 0,
        fail: None,
    };
    let out = source::prepare_bent(
        geometry(&c.input),
        settings(&c.input),
        &mut p,
        Limits {
            work,
            bytes: peak,
            ..Limits::default()
        },
    )
    .unwrap();
    assert_eq!(out.geometry.indices, c.idx);
}

/// A mesh has about three edges for each point, and every one of them is remembered.
#[test]
fn edge_answers_fit_a_mesh_that_fills_its_points() {
    struct Level;
    impl BendSource for Level {
        type Error = ();
        fn side(&mut self, _: f64, _: f64) -> Result<u8, ()> {
            Ok(0)
        }
        fn heights(&mut self, _: f64, _: f64, _: Side) -> Result<[f64; 3], ()> {
            Ok([0.; 3])
        }
    }
    const N: usize = 16;
    let mut g = Geometry::default();
    for y in 0..=N {
        for x in 0..=N {
            g.positions.push([x as f64 * 3., 0., y as f64 * -3.]);
        }
    }
    for y in 0..N {
        for x in 0..N {
            let a = y * (N + 1) + x;
            let b = a + N + 1;
            g.indices.extend([a, a + 1, b, a + 1, b + 1, b]);
        }
    }
    let (positions, indices) = (g.positions.clone(), g.indices.clone());
    // 289 points: a table sized for those has room for 512 answers, and there are 800 edges.
    let limits = Limits { vertices: positions.len(), indices: indices.len(), ..Limits::default() };
    let settings = BendSettings { fine: 2., flat: 8., road_boxes: None, has_sides: false };
    let out = source::prepare_bent(g, settings, &mut Level, limits)
        .unwrap_or_else(|_| panic!("the edge table was sized for points"));
    assert_eq!((out.geometry.positions, out.geometry.indices), (positions, indices));
}
