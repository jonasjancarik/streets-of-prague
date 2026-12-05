use serde::Deserialize;
use serde_json::Value;
use sop_world::{
    ground_subdivision::{
        self as source, BendSettings, BendSource, Error, Geometry, Limits, Raster,
        RefinementSettings, RefinementSource,
    },
    road_height::Side,
};
use std::{
    alloc::{GlobalAlloc, Layout, System},
    cell::Cell,
};
thread_local! { static HEAP:Cell<Option<(isize,usize)>>=const{Cell::new(None)}; }
struct Allocator;
fn change(old: usize, new: usize) {
    let _ = HEAP.try_with(|h| {
        if let Some((live, peak)) = h.get() {
            let next = live + new as isize - old as isize;
            h.set(Some((next, peak.max(next.max(0) as usize))));
        }
    });
}
unsafe impl GlobalAlloc for Allocator {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 {
        change(0, l.size());
        unsafe { System.alloc(l) }
    }
    unsafe fn dealloc(&self, p: *mut u8, l: Layout) {
        change(l.size(), 0);
        unsafe { System.dealloc(p, l) }
    }
    unsafe fn realloc(&self, p: *mut u8, l: Layout, n: usize) -> *mut u8 {
        change(l.size(), n);
        unsafe { System.realloc(p, l, n) }
    }
}
#[global_allocator]
static ALLOCATOR: Allocator = Allocator;
#[derive(Deserialize)]
struct RasterInput {
    #[serde(rename = "box")]
    box_: [f64; 4],
    width: usize,
    height: usize,
    cells: Vec<u8>,
}
#[derive(Deserialize)]
struct Input {
    pos: Vec<[f64; 3]>,
    idx: Vec<usize>,
    extra: Option<Vec<f64>>,
    fine: f64,
    flat: f64,
    boxes: Option<Vec<[f64; 4]>>,
    sides: bool,
    afloat: bool,
    raster: Option<RasterInput>,
}
#[derive(Deserialize)]
#[serde(tag = "kind", rename_all = "lowercase")]
enum Call {
    Side {
        x: Value,
        y: Value,
        value: u8,
    },
    Height {
        x: Value,
        y: Value,
        side: Option<Side>,
        value: Value,
    },
    Triplet {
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
    extra: Option<Vec<Value>>,
    calls: Vec<Call>,
}
#[derive(Deserialize)]
struct Fixture {
    cases: Vec<Case>,
}
fn load() -> Fixture {
    serde_json::from_slice(
        &sop_world::unpack(include_bytes!(
            "../../../tests/fixtures/ground-refinement.json.gz"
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
        extra: i.extra.clone(),
    }
}
fn settings(i: &Input) -> RefinementSettings<'_> {
    RefinementSettings {
        bend: BendSettings {
            fine: i.fine,
            flat: i.flat,
            road_boxes: i.boxes.as_deref(),
            has_sides: i.sides,
        },
        afloat: i.afloat,
        raster: i.raster.as_ref().map(|r| Raster {
            box_: r.box_,
            width: r.width,
            height: r.height,
            cells: &r.cells,
        }),
    }
}
struct Provider<'a> {
    calls: &'a [Call],
    at: usize,
    fail: Option<usize>,
}
impl Provider<'_> {
    fn next(&mut self) -> Result<&Call, ()> {
        let n = self.at;
        self.at += 1;
        if self.fail == Some(n) {
            return Err(());
        }
        Ok(&self.calls[n])
    }
}
fn coords(x: f64, y: f64, ex: &Value, ey: &Value) {
    assert!(
        same(x, value(ex)) && same(y, value(ey)),
        "source call coords {x:?},{y:?} != {ex:?},{ey:?}"
    );
}
impl BendSource for Provider<'_> {
    type Error = ();
    fn side(&mut self, x: f64, y: f64) -> Result<u8, ()> {
        let Call::Side {
            x: ex,
            y: ey,
            value,
        } = self.next()?
        else {
            panic!("source side order")
        };
        coords(x, y, ex, ey);
        Ok(*value)
    }
    fn heights(&mut self, x: f64, y: f64, s: Side) -> Result<[f64; 3], ()> {
        let Call::Triplet {
            x: ex,
            y: ey,
            side,
            values,
        } = self.next()?
        else {
            panic!("source bend height order")
        };
        coords(x, y, ex, ey);
        assert_eq!(s, *side);
        Ok(values.each_ref().map(value))
    }
}
impl RefinementSource for Provider<'_> {
    fn height(&mut self, x: f64, y: f64, s: Option<Side>) -> Result<f64, ()> {
        let Call::Height {
            x: ex,
            y: ey,
            side,
            value: v,
        } = self.next()?
        else {
            panic!("source raster height order")
        };
        coords(x, y, ex, ey);
        assert_eq!(s, *side);
        Ok(value(v))
    }
}
#[test]
fn actual_source_all_predicates_call_order_and_complete_geometry_match() {
    let (mut max_heap, mut max_work) = (0, 0);
    for c in load().cases {
        for render in [false,true] {
        let mut p = Provider {
            calls: &c.calls,
            at: 0,
            fail: None,
        };
        HEAP.with(|h| h.set(Some((0, 0))));
        let out = if render{source::prepare_refined_render(geometry(&c.input),settings(&c.input),&mut p,Limits::default())}else{source::prepare_refined(geometry(&c.input),settings(&c.input),&mut p,Limits::default())}.unwrap();
        assert_eq!(p.at, c.calls.len(), "{} call count", c.name);
        assert_eq!(out.geometry.indices, c.idx, "{} topology", c.name);
        assert_eq!(
            out.geometry.positions.len(),
            c.pos.len(),
            "{} positions",
            c.name
        );
        for (a, z) in out.geometry.positions.iter().zip(&c.pos) {
            for (a, z) in a.iter().zip(z) {
                assert!(same(*a, value(z)), "{} position", c.name);
            }
        }
        assert_eq!(out.geometry.extra.is_some(), c.extra.is_some());
        if let (Some(a), Some(z)) = (&out.geometry.extra, &c.extra) {
            assert_eq!(a.len(), z.len());
            for (a, z) in a.iter().zip(z) {
                assert!(same(*a, value(z)), "{} alpha", c.name);
            }
        }
        let peak = out.peak_bytes;
        max_work = max_work.max(out.work);
        drop(out);
        let (live, actual) = HEAP.with(|h| h.replace(None).unwrap());
        assert_eq!(live, 0);
        assert!(actual <= peak, "{} actual{actual} > bound{peak}", c.name);
        max_heap = max_heap.max(actual);
        }
    }
    eprintln!("refinement maximum requested heap {max_heap} bytes, cumulative work {max_work}");
}
#[test]
fn whole_refinement_frontiers_and_late_errors_release_all_staging() {
    let c = load()
        .cases
        .into_iter()
        .find(|c| c.name == "wave:covered:4:8:true:true:false")
        .unwrap();
    let mut p = Provider {
        calls: &c.calls,
        at: 0,
        fail: None,
    };
    let out = source::prepare_refined(
        geometry(&c.input),
        settings(&c.input),
        &mut p,
        Limits::default(),
    )
    .unwrap();
    let (work, bytes) = (out.work, out.peak_bytes);
    drop(out);
    for k in 0..7 {
        let mut limits = Limits::default();
        let fail = match k {
            0 => {
                limits.work = work - 1;
                None
            }
            1 => {
                limits.bytes = bytes - 1;
                None
            }
            2 => Some(0),
            3 => Some(c.calls.len() / 2),
            4 => Some(c.calls.len() - 1),
            5 => {
                limits.vertices = 4;
                None
            }
            _ => {
                limits.indices = 3;
                None
            }
        };
        let mut p = Provider {
            calls: &c.calls,
            at: 0,
            fail,
        };
        HEAP.with(|h| h.set(Some((0, 0))));
        let result =
            source::prepare_refined(geometry(&c.input), settings(&c.input), &mut p, limits);
        assert!(result.is_err(), "frontier{k}");
        if let Some(at) = fail {
            assert!(matches!(result, Err(Error::Refine(()))));
            assert_eq!(p.at, at + 1);
        }
        drop(result);
        let (live, _) = HEAP.with(|h| h.replace(None).unwrap());
        assert_eq!(live, 0, "frontier{k} cleanup");
    }
    let mut p = Provider {
        calls: &c.calls,
        at: 0,
        fail: None,
    };
    assert!(
        source::prepare_refined(
            geometry(&c.input),
            settings(&c.input),
            &mut p,
            Limits {
                work,
                bytes,
                ..Limits::default()
            }
        )
        .is_ok()
    );
    for k in 0..5 {
        let mut s = settings(&c.input);
        let mut r = s.raster.unwrap();
        match k {
            0 => r.width = 2049,
            1 => r.cells = &[],
            2 => r.box_[0] = f64::NAN,
            3 => r.height = 0,
            _ => s.bend.fine = f64::NAN,
        };
        s.raster = Some(r);
        let mut p = Provider {
            calls: &c.calls,
            at: 0,
            fail: None,
        };
        assert!(source::prepare_refined(geometry(&c.input), s, &mut p, Limits::default()).is_err());
        assert_eq!(p.at, 0);
    }
}
