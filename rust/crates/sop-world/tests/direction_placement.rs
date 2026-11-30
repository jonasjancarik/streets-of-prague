use flate2::read::GzDecoder;
use serde::Deserialize;
use serde_json::Value;
use sop_world::sign_placement::{self, DirectionSign, FaceKind, Limits, Rect};
use sop_world::sign_placement::{Catalogue, Environment, Error, ProviderError, WorkerInput};
use std::io::Read;
use std::{
    alloc::{GlobalAlloc, Layout, System},
    cell::Cell,
};
thread_local! {static LIVE:Cell<usize>=const{Cell::new(0)};static PEAK:Cell<usize>=const{Cell::new(0)};static TRACK:Cell<bool>=const{Cell::new(false)};}
struct Allocator;
fn allocation(n: usize, add: bool) {
    let _ = TRACK.try_with(|t| {
        if t.get() {
            LIVE.with(|l| {
                let next = if add { l.get() + n } else { l.get() - n };
                l.set(next);
                PEAK.with(|p| p.set(p.get().max(next)));
            })
        }
    });
}
unsafe impl GlobalAlloc for Allocator {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 {
        let p = unsafe { System.alloc(l) };
        if !p.is_null() {
            allocation(l.size(), true);
        }
        p
    }
    unsafe fn dealloc(&self, p: *mut u8, l: Layout) {
        allocation(l.size(), false);
        unsafe { System.dealloc(p, l) }
    }
    unsafe fn realloc(&self, p: *mut u8, l: Layout, n: usize) -> *mut u8 {
        let q = unsafe { System.realloc(p, l, n) };
        if !q.is_null() {
            allocation(l.size(), false);
            allocation(n, true);
        }
        q
    }
}
#[global_allocator]
static ALLOCATOR: Allocator = Allocator;
#[derive(Deserialize)]
struct ExpectedFace {
    kind: FaceKind,
    w: f64,
    h: f64,
    px: f64,
    point: i8,
    source_sign: usize,
    branch: Option<usize>,
    panel: Option<usize>,
    places: Vec<String>,
    refs: Vec<String>,
}
#[derive(Deserialize)]
struct ExpectedLayout {
    width: usize,
    height: usize,
    faces: Vec<ExpectedFace>,
    rects: Vec<Rect>,
}
#[derive(Deserialize)]
struct Case {
    name: String,
    directions: Vec<DirectionSign>,
    layout: ExpectedLayout,
    ground: bool,
    signs: Option<Traffic>,
    queries: Vec<Call>,
    placements: Vec<Value>,
    gantries: Vec<Value>,
    worker_posts: Vec<Value>,
    solid: Vec<Value>,
    sign_post_bits: Vec<u32>,
    direction_posts: Option<Vec<u32>>,
    direction_parts: Option<Vec<u32>>,
    groups: Value,
}
#[derive(Deserialize)]
struct Traffic {
    names: Vec<String>,
    cols: usize,
    points_bits: Vec<u32>,
}
#[derive(Deserialize)]
struct Call {
    kind: String,
    x: Value,
    y: Value,
    value: Value,
}
struct Recorded<'a> {
    calls: &'a [Call],
    at: usize,
    error: String,
    fail: Option<usize>,
}
fn number(v: &Value) -> f64 {
    match v.as_str() {
        Some("nan") => f64::NAN,
        Some("inf") => f64::INFINITY,
        Some("-inf") => f64::NEG_INFINITY,
        Some("-0") => -0.,
        _ => v.as_f64().unwrap(),
    }
}
fn same(a: f64, b: f64) -> bool {
    a.is_nan() && b.is_nan() || a.to_bits() == b.to_bits()
}
impl Recorded<'_> {
    fn call(&mut self, kind: &str, x: f64, y: f64) -> Result<&Value, ProviderError> {
        self.at += 1;
        if self.fail == Some(self.at) {
            return Err(ProviderError::Unready);
        }
        let Some(q) = self.calls.get(self.at - 1) else {
            self.error = format!("extra {kind}({x:?},{y:?})");
            return Err(ProviderError::Invalid);
        };
        if q.kind != kind || !same(x, number(&q.x)) || !same(y, number(&q.y)) {
            self.error = format!(
                "query{} {kind}({x:?},{y:?}) expected{}({:?},{:?})",
                self.at,
                q.kind,
                number(&q.x),
                number(&q.y)
            );
            return Err(ProviderError::Invalid);
        }
        Ok(&q.value)
    }
}
impl Environment for Recorded<'_> {
    fn on_road(&mut self, x: f64, y: f64) -> Result<bool, ProviderError> {
        Ok(self.call("road", x, y)?.as_bool().unwrap())
    }
    fn inside(&mut self, x: f64, y: f64) -> Result<bool, ProviderError> {
        Ok(self.call("inside", x, y)?.as_bool().unwrap())
    }
    fn height(&mut self, x: f64, y: f64) -> Result<f64, ProviderError> {
        Ok(number(self.call("height", x, y)?))
    }
}
#[derive(Deserialize)]
struct Fixture {
    cases: Vec<Case>,
}
fn fixture() -> Fixture {
    let mut bytes = Vec::new();
    GzDecoder::new(&include_bytes!("../../../tests/fixtures/direction-placement.json.gz")[..])
        .take(64 * 1024 * 1024 + 1)
        .read_to_end(&mut bytes)
        .unwrap();
    assert!(bytes.len() <= 64 * 1024 * 1024);
    serde_json::from_slice(&bytes).unwrap()
}
#[test]
fn actual_source_all_faces_shelf_rectangles_and_utf16_metrics_match() {
    let mut faces = 0;
    for c in fixture().cases {
        let layout = sign_placement::prepare_layout(&c.directions, Limits::default()).unwrap();
        assert_eq!(
            [layout.width, layout.height],
            [c.layout.width, c.layout.height],
            "{}",
            c.name
        );
        assert_eq!(layout.rects, c.layout.rects, "{}", c.name);
        assert_eq!(layout.faces.len(), c.layout.faces.len(), "{}", c.name);
        for (f, e) in layout.faces.iter().zip(c.layout.faces) {
            assert_eq!(
                (f.kind, f.point, f.source_sign, f.branch, f.panel),
                (e.kind, e.point, e.source_sign, e.branch, e.panel),
                "{}",
                c.name
            );
            assert_eq!(
                [f.w, f.h, f.px].map(f64::to_bits),
                [e.w, e.h, e.px].map(f64::to_bits),
                "{} face metrics",
                c.name
            );
            if f.blank {
                assert_eq!(e.places, [""]);
            } else {
                assert_eq!(
                    layout.face_places(f).unwrap(),
                    e.places,
                    "{} labels",
                    c.name
                );
            }
            assert_eq!(layout.face_refs(f).unwrap(), e.refs, "{} refs", c.name);
            faces += 1;
        }
    }
    eprintln!("Direction layout: {faces} exact source faces");
}
#[test]
fn fractional_raw_projection_reaches_source_layout_and_worker_unchanged() {
    use sop_world::sign_placement::raw::{
        AdmissionLimits, ReaderLimits, admit_native, decode_source,
    };
    let c = fixture()
        .cases
        .into_iter()
        .find(|c| c.name == "fractional-gantry")
        .unwrap();
    // Same actual source record as the existing directionGeometry/worker oracle,
    // expressed in the asset's raw JSON row format. No integer-only consumer
    // exists: lane count and first/last are source Float64 geometry inputs.
    let input=br#"{"signs":[],"points":[],"directions":[[1.123456789,2.987654321,0,"gantry",[[0.5,2.5,"Praha","D1","","green","through"],[3,3.5,"Praha","D1","","green","through"]],4.5,null,7.25]]}"#;
    let raw = decode_source(input, ReaderLimits::default())
        .unwrap()
        .unwrap();
    let native = admit_native(&raw, AdmissionLimits::default()).unwrap();
    assert_eq!(
        serde_json::to_value(native.directions()).unwrap(),
        serde_json::to_value(&c.directions).unwrap()
    );
    let layout = sign_placement::prepare_layout(native.directions(), Limits::default()).unwrap();
    assert_eq!(
        [layout.width, layout.height],
        [c.layout.width, c.layout.height]
    );
    assert_eq!(layout.rects, c.layout.rects);
    assert_eq!(layout.faces.len(), c.layout.faces.len());
    for (a, b) in layout.faces.iter().zip(&c.layout.faces) {
        assert_eq!(
            [a.w, a.h, a.px].map(f64::to_bits),
            [b.w, b.h, b.px].map(f64::to_bits)
        );
        assert_eq!(layout.face_places(a).unwrap(), b.places);
        assert_eq!(layout.face_refs(a).unwrap(), b.refs);
    }
    let mut e = Recorded {
        calls: &c.queries,
        at: 0,
        error: String::new(),
        fail: None,
    };
    let worker = sign_placement::prepare_worker(
        WorkerInput {
            catalogue: Some(native.catalogue()),
            points: native.points(),
            directions: native.directions(),
        },
        &mut e,
        Limits::default(),
    )
    .unwrap_or_else(|error| panic!("{error:?}: {}", e.error));
    assert_eq!(e.at, c.queries.len());
    assert!(e.error.is_empty());
    assert_eq!(
        worker
            .sign_post_list
            .iter()
            .flat_map(|r| r.map(f32::to_bits))
            .collect::<Vec<_>>(),
        c.sign_post_bits
    );
    assert_eq!(
        worker
            .directions
            .posts
            .iter()
            .flat_map(|r| r.map(f32::to_bits))
            .collect::<Vec<_>>(),
        c.direction_posts.unwrap()
    );
    assert_eq!(
        worker
            .directions
            .post_parts
            .iter()
            .map(|&p| (p as f32).to_bits())
            .collect::<Vec<_>>(),
        c.direction_parts.unwrap()
    );
    let g = worker.directions.layout.signs[0].gantry.as_ref().unwrap();
    assert_eq!(g.lanes, 4.5);
    assert_eq!(
        [g.panels[0].first, g.panels[0].last, g.panels[1].last],
        [0.5, 2.5, 3.5]
    );
    worker.validate_native_data().unwrap();
}
#[test]
fn whole_layout_text_and_slot_budgets_preflight_before_publication() {
    let f = fixture();
    let c = f.cases.iter().find(|c| c.name == "plates:flat:0").unwrap();
    let good = sign_placement::prepare_layout(&c.directions, Limits::default()).unwrap();
    for limits in [
        Limits {
            directions: 0,
            ..Default::default()
        },
        Limits {
            branches: 1,
            ..Default::default()
        },
        Limits {
            labels: 1,
            ..Default::default()
        },
        Limits {
            faces: 1,
            ..Default::default()
        },
        Limits {
            text: 1,
            ..Default::default()
        },
        Limits {
            bytes: 1,
            ..Default::default()
        },
        Limits {
            work: good.work - 1,
            ..Default::default()
        },
    ] {
        assert!(matches!(
            sign_placement::prepare_layout(&c.directions, limits),
            Err(sign_placement::Error::Limit)
        ));
    }
    assert_eq!(
        sign_placement::prepare_layout(
            &c.directions,
            Limits {
                work: good.work,
                ..Default::default()
            }
        )
        .unwrap()
        .work,
        good.work
    );
    let mut value = serde_json::to_value(&c.directions).unwrap();
    value[0]["angle"] = Value::from(1e7);
    let bad: Vec<DirectionSign> = serde_json::from_value(value).unwrap();
    assert!(matches!(
        sign_placement::prepare_layout(&bad, Limits::default()),
        Err(sign_placement::Error::Invalid)
    ));
}
#[test]
fn actual_source_all_placement_calls_float32_requeries_posts_groups_and_solids_match() {
    let (mut queries, mut posts, mut failures) = (0, 0, Vec::new());
    for c in fixture().cases {
        let catalogue = c
            .signs
            .as_ref()
            .map(|s| Catalogue::new(s.names.clone(), s.cols, Limits::default()).unwrap());
        let points: Vec<[f32; 4]> = c
            .signs
            .as_ref()
            .map_or(&[][..], |s| &s.points_bits)
            .as_chunks::<4>()
            .0
            .iter()
            .map(|r| r.map(f32::from_bits))
            .collect();
        let mut e = Recorded {
            calls: &c.queries,
            at: 0,
            error: String::new(),
            fail: None,
        };
        let result = if c.ground {
            sign_placement::prepare_worker(
                WorkerInput {
                    catalogue: catalogue.as_ref(),
                    points: &points,
                    directions: &c.directions,
                },
                &mut e,
                Limits::default(),
            )
        } else {
            sign_placement::source_ground_absent(Limits::default())
        };
        let out = match result {
            Ok(out) => out,
            Err(error) => {
                failures.push(format!("{}: {error:?} {}", c.name, e.error));
                continue;
            }
        };
        if e.at != c.queries.len() {
            failures.push(format!(
                "{}: {} !={} queries",
                c.name,
                e.at,
                c.queries.len()
            ));
        }
        let actual: Vec<u32> = out
            .sign_post_list
            .iter()
            .flat_map(|r| r.map(f32::to_bits))
            .collect();
        if actual != c.sign_post_bits {
            failures.push(format!("{}: signPostList", c.name));
        }
        if let Some(expected) = c.direction_posts {
            let actual: Vec<u32> = out
                .directions
                .posts
                .iter()
                .flat_map(|r| r.map(f32::to_bits))
                .collect();
            if actual != expected {
                failures.push(format!("{}: direction posts", c.name));
            }
        }
        if let Some(expected) = c.direction_parts
            && out
                .directions
                .post_parts
                .iter()
                .map(|&n| (n as f32).to_bits())
                .collect::<Vec<_>>()
                != expected
        {
            failures.push(format!("{}: direction parts", c.name));
        }
        if out.posts.len() != c.worker_posts.len()
            || out.solids.len() != c.solid.len()
            || out.directions.bodies.len() != c.placements.len()
        {
            failures.push(format!("{}: post/solid/body lengths", c.name));
            continue;
        }
        for (p, q) in out.posts.iter().zip(&c.worker_posts) {
            if !same(p.x, number(&q["x"]))
                || !same(p.y, number(&q["y"]))
                || !same(p.z, number(&q["z"]))
                || p.mesh != q["mesh"].as_u64().unwrap() as u8
                || p.part != q["part"].as_i64().unwrap() as i32
            {
                failures.push(format!("{}: worker post", c.name));
            }
        }
        for (p, q) in out.solids.iter().zip(&c.solid) {
            if !same(p.x, number(&q["x"]))
                || !same(p.y, number(&q["y"]))
                || p.angle != number(&q["angle"])
                || p.spot != q["spot"].as_i64().unwrap() as i32
                || p.size != serde_json::from_value::<[f64; 2]>(q["size"].clone()).unwrap()
            {
                failures.push(format!("{}: solid", c.name));
            }
        }
        for (p, q) in out.directions.bodies.iter().zip(&c.placements) {
            if p.source_sign != q["source_sign"].as_u64().unwrap() as usize
                || p.part != q["part"].as_u64().unwrap() as usize
                || ![p.x, p.y, p.z, p.angle]
                    .into_iter()
                    .zip(["x", "y", "z", "angle"])
                    .all(|(v, k)| same(v, number(&q[k])))
            {
                failures.push(format!("{}: body placement", c.name));
            }
        }
        let gantries: Vec<_> = out
            .directions
            .bodies
            .iter()
            .filter_map(|p| p.gantry.as_ref().map(|g| (p.source_sign, g)))
            .collect();
        assert_eq!(gantries.len(), c.gantries.len());
        for ((source, g), q) in gantries.iter().zip(c.gantries) {
            if *source != q["source_sign"].as_u64().unwrap() as usize
                || g.arm != q["arm"].as_bool().unwrap()
                || ![g.left, g.right, g.lw, g.z, g.from, g.bottom, g.top]
                    .into_iter()
                    .zip(["left", "right", "lw", "z", "from", "bottom", "top"])
                    .all(|(v, k)| same(v, number(&q[k])))
                || g.legs
                    .iter()
                    .zip(q["legs"].as_array().unwrap())
                    .any(|(&v, q)| !same(v, number(q)))
                || g.chords != serde_json::from_value::<[f64; 2]>(q["chords"].clone()).unwrap()
            {
                failures.push(format!("{}: gantry derivation", c.name));
            }
        }
        let groups:Value=out.groups.iter().map(|g|serde_json::json!({"mesh":g.mesh,"part":g.part,"posts":g.posts,"owners":g.owners})).collect::<Vec<_>>().into();
        if groups != c.groups {
            failures.push(format!("{}: source SignFalls groups", c.name));
        }
        let invalid = c
            .sign_post_bits
            .as_chunks::<5>()
            .0
            .iter()
            .any(|r| !f32::from_bits(r[2]).is_finite());
        assert_eq!(
            out.validate_native_data().is_err(),
            invalid,
            "{} native data",
            c.name
        );
        queries += e.at;
        posts += out.posts.len();
    }
    for f in &failures {
        eprintln!("{f}");
    }
    eprintln!(
        "Direction worker: {queries} source queries, {posts} posts, {} failures",
        failures.len()
    );
    assert!(failures.is_empty());
}
#[test]
fn full_worker_retained_staging_limits_and_provider_errors_are_atomic() {
    let f = fixture();
    let c = f
        .cases
        .iter()
        .find(|c| c.name == "full-worker-traffic-and-directions")
        .unwrap();
    let s = c.signs.as_ref().unwrap();
    let catalogue = Catalogue::new(s.names.clone(), s.cols, Limits::default()).unwrap();
    let points: Vec<[f32; 4]> = s
        .points_bits
        .as_chunks::<4>()
        .0
        .iter()
        .map(|r| r.map(f32::from_bits))
        .collect();
    let mut e = Recorded {
        calls: &c.queries,
        at: 0,
        error: String::new(),
        fail: None,
    };
    LIVE.with(|v| v.set(0));
    PEAK.with(|v| v.set(0));
    TRACK.with(|v| v.set(true));
    let out = sign_placement::prepare_worker(
        WorkerInput {
            catalogue: Some(&catalogue),
            points: &points,
            directions: &c.directions,
        },
        &mut e,
        Limits::default(),
    );
    TRACK.with(|v| v.set(false));
    let out = out.unwrap();
    let work = out.work;
    let peak = PEAK.with(Cell::get);
    assert_eq!(
        LIVE.with(Cell::get) + std::mem::size_of_val(&out),
        out.retained_bytes()
    );
    TRACK.with(|v| v.set(true));
    drop(out);
    TRACK.with(|v| v.set(false));
    assert_eq!(LIVE.with(Cell::get), 0);
    for fail in [
        None,
        Some(1),
        Some(c.queries.len() / 2),
        Some(c.queries.len()),
    ] {
        let mut e = Recorded {
            calls: &c.queries,
            at: 0,
            error: String::new(),
            fail,
        };
        LIVE.with(|v| v.set(0));
        TRACK.with(|v| v.set(true));
        let out = sign_placement::prepare_worker(
            WorkerInput {
                catalogue: Some(&catalogue),
                points: &points,
                directions: &c.directions,
            },
            &mut e,
            Limits {
                work: if fail.is_none() {
                    work - 1
                } else {
                    Limits::default().work
                },
                ..Default::default()
            },
        );
        TRACK.with(|v| v.set(false));
        assert!(matches!(
            out,
            Err(Error::Limit | Error::Provider(ProviderError::Unready))
        ));
        assert_eq!(LIVE.with(Cell::get), 0);
        assert!(e.error.is_empty());
        if let Some(at) = fail {
            assert_eq!(e.at, at);
        }
    }
    let mut e = Recorded {
        calls: &c.queries,
        at: 0,
        error: String::new(),
        fail: None,
    };
    assert!(
        sign_placement::prepare_worker(
            WorkerInput {
                catalogue: Some(&catalogue),
                points: &points,
                directions: &c.directions
            },
            &mut e,
            Limits {
                work,
                ..Default::default()
            }
        )
        .is_ok()
    );
    let (mut lo, mut hi) = (0, Limits::default().bytes);
    while lo < hi {
        let mid = lo + (hi - lo) / 2;
        let mut e = Recorded {
            calls: &c.queries,
            at: 0,
            error: String::new(),
            fail: None,
        };
        match sign_placement::prepare_worker(
            WorkerInput {
                catalogue: Some(&catalogue),
                points: &points,
                directions: &c.directions,
            },
            &mut e,
            Limits {
                bytes: mid,
                ..Default::default()
            },
        ) {
            Ok(_) => hi = mid,
            Err(Error::Limit) => lo = mid + 1,
            _ => panic!("unexpected byte frontier"),
        }
    }
    let mut e = Recorded {
        calls: &c.queries,
        at: 0,
        error: String::new(),
        fail: None,
    };
    LIVE.with(|v| v.set(0));
    PEAK.with(|v| v.set(0));
    TRACK.with(|v| v.set(true));
    let out = sign_placement::prepare_worker(
        WorkerInput {
            catalogue: Some(&catalogue),
            points: &points,
            directions: &c.directions,
        },
        &mut e,
        Limits {
            bytes: lo - 1,
            ..Default::default()
        },
    );
    TRACK.with(|v| v.set(false));
    assert!(matches!(out, Err(Error::Limit)));
    assert!(PEAK.with(Cell::get) > 0);
    assert_eq!(LIVE.with(Cell::get), 0);
    eprintln!("Direction full worker tracked new-owned peak {peak} bytes, charged work {work}");
}
#[test]
fn all_worker_outputs_release_their_owned_staging_and_empty_labels_are_metered() {
    let f = fixture();
    let mut peak = 0;
    let mut max_work = (String::new(), 0);
    for c in f.cases {
        let table = c
            .signs
            .as_ref()
            .map(|s| Catalogue::new(s.names.clone(), s.cols, Limits::default()).unwrap());
        let points: Vec<[f32; 4]> = c
            .signs
            .as_ref()
            .map_or(&[][..], |s| &s.points_bits)
            .as_chunks::<4>()
            .0
            .iter()
            .map(|r| r.map(f32::from_bits))
            .collect();
        let mut e = Recorded {
            calls: &c.queries,
            at: 0,
            error: String::new(),
            fail: None,
        };
        LIVE.with(|v| v.set(0));
        PEAK.with(|v| v.set(0));
        TRACK.with(|v| v.set(true));
        let out = if c.ground {
            sign_placement::prepare_worker(
                WorkerInput {
                    catalogue: table.as_ref(),
                    points: &points,
                    directions: &c.directions,
                },
                &mut e,
                Limits::default(),
            )
        } else {
            sign_placement::source_ground_absent(Limits::default())
        };
        TRACK.with(|v| v.set(false));
        let out = out.unwrap();
        assert_eq!(
            LIVE.with(Cell::get) + std::mem::size_of_val(&out),
            out.retained_bytes(),
            "{} retained",
            c.name
        );
        peak = peak.max(PEAK.with(Cell::get));
        if out.work > max_work.1 {
            max_work = (c.name.clone(), out.work);
        }
        TRACK.with(|v| v.set(true));
        drop(out);
        TRACK.with(|v| v.set(false));
        assert_eq!(LIVE.with(Cell::get), 0, "{} drop", c.name);
    }
    let signs = vec![DirectionSign {
        x: 0.,
        y: 0.,
        angle: 0.,
        kind: sign_placement::DirectionKind::Plates,
        branches: vec![sign_placement::Branch {
            turn: 0.,
            places: vec![String::new(); 1000],
            refs: Vec::new(),
            symbol: String::new(),
            colour: sign_placement::PlateColour::Blue,
        }],
        gantry: None,
    }];
    assert!(matches!(
        sign_placement::prepare_layout(
            &signs,
            Limits {
                work: 1001,
                ..Default::default()
            }
        ),
        Err(Error::Limit)
    ));
    let mut layout = sign_placement::prepare_layout(&signs, Limits::default()).unwrap();
    layout.faces[0].source_sign = usize::MAX;
    assert!(matches!(
        layout.face_places(&layout.faces[0]),
        Err(Error::Invalid)
    ));
    assert!(matches!(
        layout.face_refs(&layout.faces[0]),
        Err(Error::Invalid)
    ));
    eprintln!(
        "All direction worker cases peak {peak} new-owned bytes, maximum charged work {max_work:?}"
    );
}
