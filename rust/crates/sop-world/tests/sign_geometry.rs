use flate2::read::GzDecoder;
use serde::Deserialize;
use serde_json::Value;
use sop_core::network::DriveGraph;
use sop_world::sign_placement::{
    Catalogue, DirectionSign, Environment, Limits, ProviderError, WorkerInput, geometry::*,
};
use sop_world::sign_placement::{parking, raw};
use std::io::Read;
use std::{
    alloc::{GlobalAlloc, Layout as AllocLayout, System},
    cell::Cell,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
};
thread_local! {static LIVE:Cell<usize>=const{Cell::new(0)};static PEAK:Cell<usize>=const{Cell::new(0)};static TRACK:Cell<bool>=const{Cell::new(false)};static UNDERFLOW:Cell<bool>=const{Cell::new(false)};}
struct Allocator;
fn allocation(n: usize, add: bool) {
    let _ = TRACK.try_with(|t| {
        if t.get() {
            LIVE.with(|v| {
                let next = if add {
                    v.get() + n
                } else {
                    v.get().checked_sub(n).unwrap_or_else(|| {
                        UNDERFLOW.with(|u| u.set(true));
                        0
                    })
                };
                v.set(next);
                PEAK.with(|p| p.set(p.get().max(next)));
            })
        }
    });
}
unsafe impl GlobalAlloc for Allocator {
    unsafe fn alloc(&self, l: AllocLayout) -> *mut u8 {
        let p = unsafe { System.alloc(l) };
        if !p.is_null() {
            allocation(l.size(), true)
        }
        p
    }
    unsafe fn dealloc(&self, p: *mut u8, l: AllocLayout) {
        allocation(l.size(), false);
        unsafe { System.dealloc(p, l) }
    }
    unsafe fn realloc(&self, p: *mut u8, l: AllocLayout, n: usize) -> *mut u8 {
        let q = unsafe { System.realloc(p, l, n) };
        if !q.is_null() {
            allocation(l.size(), false);
            allocation(n, true)
        }
        q
    }
}
#[global_allocator]
static ALLOCATOR: Allocator = Allocator;
fn measured(f: impl FnOnce()) -> usize {
    struct Stop;
    impl Drop for Stop {
        fn drop(&mut self) {
            TRACK.with(|t| t.set(false));
        }
    }
    LIVE.with(|v| v.set(0));
    PEAK.with(|v| v.set(0));
    UNDERFLOW.with(|v| v.set(false));
    TRACK.with(|t| t.set(true));
    let stop = Stop;
    f();
    drop(stop);
    assert!(!UNDERFLOW.with(Cell::get));
    assert_eq!(
        LIVE.with(Cell::get),
        0,
        "fresh geometry allocations leaked after drop/refusal"
    );
    PEAK.with(Cell::get)
}
#[derive(Deserialize)]
struct Fixture {
    cases: Vec<Case>,
}
#[derive(Deserialize)]
struct Case {
    source_case: String,
    directions: Vec<DirectionSign>,
    signs: Option<Traffic>,
    ground: bool,
    expected: Expected,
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
#[derive(Deserialize)]
struct Expected {
    queries: Vec<Call>,
    arrays: Vec<Option<Arrays>>,
    post_bits: Vec<u32>,
    groups: Vec<Group>,
}
#[derive(Deserialize)]
struct Arrays {
    position: Vec<u32>,
    normal: Vec<u32>,
    uv: Vec<u32>,
    color: Vec<u32>,
    posts: Vec<u32>,
    #[serde(rename = "postParts")]
    post_parts: Vec<u32>,
    ranges: Vec<u32>,
    mounts: Vec<u32>,
    sphere: Bounds,
}
#[derive(Deserialize)]
struct Bounds {
    center: Vec<Value>,
    radius: Value,
}
#[derive(Deserialize)]
struct Group {
    mesh: usize,
    part: usize,
    posts: Vec<u32>,
    owners: Vec<u32>,
    runs: Vec<usize>,
    was: Vec<u32>,
    was_normal: Vec<u32>,
}
fn fixture() -> Fixture {
    let mut out = Vec::new();
    GzDecoder::new(&include_bytes!("../../../tests/fixtures/sign-geometry.json.gz")[..])
        .take(64 * 1024 * 1024 + 1)
        .read_to_end(&mut out)
        .unwrap();
    assert!(out.len() <= 64 * 1024 * 1024);
    serde_json::from_slice(&out).unwrap()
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
    a.to_bits() == b.to_bits() || a.is_nan() && b.is_nan()
}
struct Replay<'a> {
    calls: &'a [Call],
    at: usize,
    problem: String,
}
// Explicit synthetic certified scene: source onPolygons([]) and constant ready
// height. This is a test input, never a missing native-world provider fallback.
struct Scene<'a> {
    queries: usize,
    cancel: Option<(&'a AtomicBool, usize)>,
}
impl Scene<'_> {
    fn called(&mut self) {
        self.queries += 1;
        if let Some((flag, at)) = self.cancel
            && self.queries == at
        {
            flag.store(true, Ordering::Relaxed);
        }
    }
}
impl Environment for Scene<'_> {
    fn on_road(&mut self, _x: f64, _y: f64) -> Result<bool, ProviderError> {
        self.called();
        Ok(false)
    }
    fn inside(&mut self, _x: f64, _y: f64) -> Result<bool, ProviderError> {
        self.called();
        Ok(false)
    }
    fn height(&mut self, _x: f64, _y: f64) -> Result<f64, ProviderError> {
        self.called();
        Ok(3.5)
    }
}
fn scene() -> Scene<'static> {
    Scene {
        queries: 0,
        cancel: None,
    }
}
fn source_asset() -> Arc<raw::Asset> {
    let raw=raw::decode_source(br#"{"signs":["stop"],"points":[[0,0,0,0]],"directions":[[0,10,0,"board",[[0,"Praha","","","blue"]]]]}"#,raw::ReaderLimits::default()).unwrap().unwrap();
    Arc::new(raw::admit_native(&raw, raw::AdmissionLimits::default()).unwrap())
}
fn sections(code: &str) -> Vec<parking::Section> {
    vec![parking::Section {
        bays: None,
        code: code.into(),
        category: "RES".into(),
        polys: vec![vec![vec![
            [-100., -100.],
            [500., -100.],
            [500., 100.],
            [-100., 100.],
        ]]],
    }]
}
fn setup() -> (
    parking::CatalogueOwner,
    DriveGraph,
    Arc<sop_core::network::DriveBatch>,
    parking::TileInputs,
) {
    let c =
        parking::CatalogueOwner::new(source_asset(), parking::ParkingLimits::default()).unwrap();
    let mut g = DriveGraph::default();
    let batch=Arc::new(g.add_batch(serde_json::from_str(r#"[{"id":"source","u":"u","v":"v","hw":"residential","width":8,"kerb":[6,6],"pts":[[0,0],[100,0]]}]"#).unwrap()).unwrap());
    let i = parking::TileInputs::new(
        &g,
        &batch,
        sections("P1-100"),
        vec![],
        [-100., -100., 500., 100.],
        parking::ParkingLimits::default(),
    )
    .unwrap();
    (c, g, batch, i)
}
fn committed(c: &mut parking::CatalogueOwner, i: &parking::TileInputs) -> parking::Committed {
    let p = parking::prepare_tile(
        &c.snapshot(),
        &i.snapshot(),
        parking::Flags::from_search(""),
        parking::ParkingLimits::default(),
    )
    .unwrap();
    c.commit(i, p).unwrap()
}
impl Replay<'_> {
    fn next(&mut self, kind: &str, x: f64, y: f64) -> Result<&Value, ProviderError> {
        let Some(c) = self.calls.get(self.at) else {
            self.problem = format!("extra {kind}({x},{y})");
            return Err(ProviderError::Invalid);
        };
        if kind != c.kind || !same(x, number(&c.x)) || !same(y, number(&c.y)) {
            self.problem = format!(
                "query{} {kind}({x},{y}) expected{}({},{})",
                self.at,
                c.kind,
                number(&c.x),
                number(&c.y)
            );
            return Err(ProviderError::Invalid);
        }
        self.at += 1;
        Ok(&c.value)
    }
}
impl Environment for Replay<'_> {
    fn on_road(&mut self, x: f64, y: f64) -> Result<bool, ProviderError> {
        Ok(self.next("road", x, y)?.as_bool().unwrap())
    }
    fn inside(&mut self, x: f64, y: f64) -> Result<bool, ProviderError> {
        Ok(self.next("inside", x, y)?.as_bool().unwrap())
    }
    fn height(&mut self, x: f64, y: f64) -> Result<f64, ProviderError> {
        Ok(number(self.next("height", x, y)?))
    }
}
fn bits<const N: usize>(a: &[[f32; N]]) -> Vec<u32> {
    a.iter().flat_map(|p| p.map(f32::to_bits)).collect()
}
fn compare_bits(a: &[u32], b: &[u32], label: &str) {
    assert_eq!(a.len(), b.len(), "{label} length");
    for (i, (a, b)) in a.iter().zip(b).enumerate() {
        assert_eq!(
            a,
            b,
            "{label}[{i}] native{} source{}",
            f32::from_bits(*a),
            f32::from_bits(*b)
        );
    }
}
fn compare(data: &PacketData, c: &Case) {
    let finite = c
        .expected
        .post_bits
        .iter()
        .all(|n| f32::from_bits(*n).is_finite())
        && c.expected.arrays.iter().flatten().all(|a| {
            a.position
                .iter()
                .chain(&a.normal)
                .chain(&a.uv)
                .chain(&a.color)
                .all(|n| f32::from_bits(*n).is_finite())
                && a.sphere.center.iter().all(|n| number(n).is_finite())
                && number(&a.sphere.radius).is_finite()
        });
    assert_eq!(
        data.validate_native_data().is_ok(),
        finite,
        "{} native numeric admission",
        c.source_case
    );
    assert_eq!(
        bits(&data.worker().sign_post_list),
        c.expected.post_bits,
        "{} posts",
        c.source_case
    );
    for (i, mesh) in [data.traffic(), data.directions()].into_iter().enumerate() {
        let e = c.expected.arrays[i].as_ref();
        assert_eq!(
            mesh.is_some(),
            e.is_some(),
            "{} mesh{i} existence",
            c.source_case
        );
        let (Some(mesh), Some(e)) = (mesh, e) else {
            continue;
        };
        for (name, a, b) in [
            ("position", bits(mesh.position()), &e.position),
            ("normal", bits(mesh.normal()), &e.normal),
            ("uv", bits(mesh.uv()), &e.uv),
            ("color", bits(mesh.color()), &e.color),
            ("posts", bits(mesh.posts()), &e.posts),
            (
                "postParts",
                mesh.post_parts().iter().map(|n| n.to_bits()).collect(),
                &e.post_parts,
            ),
            ("ranges", bits(mesh.ranges()), &e.ranges),
            ("mounts", bits(mesh.mounts()), &e.mounts),
        ] {
            compare_bits(&a, b, &format!("{} mesh{i} {name}", c.source_case));
        }
        let s = mesh.sphere();
        for (a, b) in s.center.into_iter().zip(&e.sphere.center) {
            assert!(
                same(a, number(b)),
                "{} center {a} !={}",
                c.source_case,
                number(b)
            );
        }
        assert!(
            same(s.radius, number(&e.sphere.radius)),
            "{} radius{} !={}",
            c.source_case,
            s.radius,
            number(&e.sphere.radius)
        );
    }
    assert_eq!(data.worker().groups.len(), c.expected.groups.len());
    for (a, b) in data.worker().groups.iter().zip(&c.expected.groups) {
        assert_eq!(
            (a.mesh as usize, a.part as usize, &a.posts, &a.owners),
            (b.mesh, b.part, &b.posts, &b.owners)
        );
        let mesh = if b.mesh == 0 {
            data.traffic()
        } else {
            data.directions()
        }
        .unwrap();
        let [first, count] = mesh.range(b.part).unwrap();
        assert_eq!([first, count], b.runs.as_slice());
        compare_bits(
            &bits(&mesh.position()[first..first + count]),
            &b.was,
            &format!("{} actual SignFalls was", c.source_case),
        );
        compare_bits(
            &bits(&mesh.normal()[first..first + count]),
            &b.was_normal,
            &format!("{} actual SignFalls normal", c.source_case),
        );
    }
}
#[test]
fn complete_source_three_attributes_ranges_mounts_bounds_and_signfalls_slices() {
    let (mut verts, mut parts, mut peak, mut max_charge, mut max_work) = (0, 0, 0, 0, 0);
    for c in fixture().cases {
        let cat = c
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
            .map(|p| p.map(f32::from_bits))
            .collect();
        let mut e = Replay {
            calls: &c.expected.queries,
            at: 0,
            problem: String::new(),
        };
        let mut charge = 0;
        let actual = measured(|| {
            let mut e = Replay {
                calls: &c.expected.queries,
                at: 0,
                problem: String::new(),
            };
            let p = if c.ground {
                prepare_recorded(
                    WorkerInput {
                        catalogue: cat.as_ref(),
                        points: &points,
                        directions: &c.directions,
                    },
                    &mut e,
                    GeometryLimits::default(),
                    &NeverCancel,
                )
            } else {
                prepare_recorded_absent(GeometryLimits::default(), &NeverCancel)
            }
            .unwrap();
            charge = p.data().charged_bytes();
            drop(p);
        });
        assert!(
            actual <= charge,
            "{} actual{actual} charged{charge}",
            c.source_case
        );
        peak = peak.max(actual);
        max_charge = max_charge.max(charge);
        let packet = if c.ground {
            prepare_recorded(
                WorkerInput {
                    catalogue: cat.as_ref(),
                    points: &points,
                    directions: &c.directions,
                },
                &mut e,
                GeometryLimits::default(),
                &NeverCancel,
            )
        } else {
            prepare_recorded_absent(GeometryLimits::default(), &NeverCancel)
        }
        .unwrap_or_else(|error| panic!("{}: {error:?} {}", c.source_case, e.problem));
        assert_eq!(e.at, e.calls.len(), "{} queries", c.source_case);
        compare(packet.data(), &c);
        max_work = max_work.max(packet.data().work());
        for m in [packet.data().traffic(), packet.data().directions()]
            .into_iter()
            .flatten()
        {
            verts += m.position().len();
            parts += m.ranges().len();
        }
    }
    println!(
        "Sign geometry: {verts} exact vertices/{parts} actual parts/peak{peak}/max charge{max_charge}/max work{max_work}"
    );
}
#[test]
fn authoritative_packets_keep_exact_origin_atlas_prefixes_and_graph_leases() {
    let (mut owner, mut graph, batch, mut input) = setup();
    let first = committed(&mut owner, &input);
    let a = prepare_packet(
        &first,
        &mut scene(),
        GeometryLimits::default(),
        &NeverCancel,
    )
    .unwrap();
    assert!(a.belongs_to(&first));
    a.data().validate_native_data().unwrap();
    let second = committed(&mut owner, &input);
    let b = prepare_packet(
        &second,
        &mut scene(),
        GeometryLimits::default(),
        &NeverCancel,
    )
    .unwrap();
    assert!(!a.belongs_to(&second));
    assert!(
        a.data()
            .traffic_atlas()
            .unwrap()
            .compatible_prefix(b.data().traffic_atlas().unwrap())
    );
    assert!(
        b.data()
            .traffic_atlas()
            .unwrap()
            .compatible_prefix(a.data().traffic_atlas().unwrap())
    );
    assert!(
        !a.data()
            .direction_atlas_key()
            .same_recipe(&b.data().direction_atlas_key())
    );
    let key = a.data().direction_atlas_key();
    assert!(key.same_recipe(&key.clone()));
    let old = input
        .replace(
            &graph,
            &batch,
            sections("P2-100"),
            vec![],
            [-100., -100., 500., 100.],
            parking::ParkingLimits::default(),
        )
        .unwrap();
    drop(old);
    let third = committed(&mut owner, &input);
    let c = prepare_packet(
        &third,
        &mut scene(),
        GeometryLimits::default(),
        &NeverCancel,
    )
    .unwrap();
    assert!(
        c.data()
            .traffic_atlas()
            .unwrap()
            .compatible_prefix(a.data().traffic_atlas().unwrap())
    );
    assert!(
        !a.data()
            .traffic_atlas()
            .unwrap()
            .compatible_prefix(c.data().traffic_atlas().unwrap())
    );
    let mut foreign =
        parking::CatalogueOwner::new(source_asset(), parking::ParkingLimits::default()).unwrap();
    let fourth = committed(&mut foreign, &input);
    let d = prepare_packet(
        &fourth,
        &mut scene(),
        GeometryLimits::default(),
        &NeverCancel,
    )
    .unwrap();
    assert!(
        !d.data()
            .traffic_atlas()
            .unwrap()
            .compatible_prefix(a.data().traffic_atlas().unwrap())
    );
    assert!(!a.belongs_to(&fourth));
    let retired = input.retire();
    drop(batch);
    drop(first);
    drop(second);
    drop(third);
    drop(fourth);
    drop(b);
    drop(c);
    drop(d);
    let retired = Arc::try_unwrap(retired).err().unwrap();
    assert_eq!(graph.budget().usage().edges, 1);
    drop(a);
    let gone = graph.release(Arc::try_unwrap(retired).unwrap()).unwrap();
    assert_eq!(graph.budget().usage().edges, 1);
    drop(gone);
    assert_eq!(graph.budget().usage().edges, 0);
}
struct Counter {
    calls: Cell<usize>,
    stop: usize,
}
impl Control for Counter {
    fn cancelled(&self) -> bool {
        let n = self.calls.get() + 1;
        self.calls.set(n);
        n >= self.stop
    }
}
#[test]
fn cancellation_limits_and_byte_frontier_discard_fresh_output() {
    let (mut owner, mut graph, batch, input) = setup();
    let source = committed(&mut owner, &input);
    let counter = Counter {
        calls: Cell::new(0),
        stop: usize::MAX,
    };
    let ready = prepare_packet(&source, &mut scene(), GeometryLimits::default(), &counter).unwrap();
    let work = ready.data().work();
    let polls = counter.calls.get();
    let vertices = ready.data().traffic().unwrap().position().len()
        + ready.data().directions().unwrap().position().len();
    drop(ready);
    for stop in [1, 2, 10, polls / 2, polls - 1] {
        let control = Counter {
            calls: Cell::new(0),
            stop,
        };
        let mut cancelled = false;
        measured(|| {
            cancelled = matches!(
                prepare_packet(&source, &mut scene(), GeometryLimits::default(), &control),
                Err(GeometryError::Cancelled)
            );
        });
        assert!(cancelled, "stop{stop}");
        assert_eq!(owner.snapshot().revision(), source.catalogue().revision());
    }
    let cancel = AtomicBool::new(false);
    let mut e = Scene {
        queries: 0,
        cancel: Some((&cancel, 4)),
    };
    let mut cancelled = false;
    measured(|| {
        cancelled = matches!(
            prepare_packet(&source, &mut e, GeometryLimits::default(), &cancel),
            Err(GeometryError::Cancelled)
        );
    });
    assert!(cancelled);
    assert_eq!(e.queries, 4);
    let default = GeometryLimits::default();
    for limits in [
        GeometryLimits {
            vertices: vertices - 1,
            ..default
        },
        GeometryLimits {
            parts: 0,
            ..default
        },
        GeometryLimits {
            primitives: 0,
            ..default
        },
        GeometryLimits {
            shared: Limits {
                work: work - 1,
                ..default.shared
            },
            ..default
        },
    ] {
        let mut refused = false;
        measured(|| {
            refused = matches!(
                prepare_packet(&source, &mut scene(), limits, &NeverCancel),
                Err(GeometryError::Data(sop_world::sign_placement::Error::Limit))
            );
        });
        assert!(refused);
    }
    let (mut low, mut high) = (0, default.shared.bytes);
    while low < high {
        let mid = low + (high - low) / 2;
        let mut accepted = false;
        measured(|| {
            let out = prepare_packet(
                &source,
                &mut scene(),
                GeometryLimits {
                    shared: Limits {
                        bytes: mid,
                        ..default.shared
                    },
                    ..default
                },
                &NeverCancel,
            );
            accepted = out.is_ok();
            drop(out);
        });
        if accepted { high = mid } else { low = mid + 1 }
    }
    for (bytes, expected) in [(low - 1, false), (low, true)] {
        let mut accepted = false;
        measured(|| {
            let out = prepare_packet(
                &source,
                &mut scene(),
                GeometryLimits {
                    shared: Limits {
                        bytes,
                        ..default.shared
                    },
                    ..default
                },
                &NeverCancel,
            );
            accepted = out.is_ok();
            drop(out);
        });
        assert_eq!(accepted, expected);
    }
    assert!(
        prepare_packet(
            &source,
            &mut scene(),
            GeometryLimits {
                shared: Limits {
                    work,
                    ..default.shared
                },
                ..default
            },
            &NeverCancel
        )
        .is_ok()
    );
    assert_eq!(
        source.catalogue().catalogue().names(),
        owner.snapshot().catalogue().names()
    );
    drop(source);
    drop(input.retire());
    drop(graph.release(Arc::try_unwrap(batch).unwrap()).unwrap());
    println!(
        "Bound geometry: {vertices} vertices,{work} work,{polls} cancellation checks,byte frontier{low}"
    );
}
struct Unready {
    queries: usize,
}
impl Unready {
    fn call(&mut self) -> Result<(), ProviderError> {
        self.queries += 1;
        if self.queries == 4 {
            Err(ProviderError::Unready)
        } else {
            Ok(())
        }
    }
}
impl Environment for Unready {
    fn on_road(&mut self, _x: f64, _y: f64) -> Result<bool, ProviderError> {
        self.call()?;
        Ok(false)
    }
    fn inside(&mut self, _x: f64, _y: f64) -> Result<bool, ProviderError> {
        self.call()?;
        Ok(false)
    }
    fn height(&mut self, _x: f64, _y: f64) -> Result<f64, ProviderError> {
        self.call()?;
        Ok(3.5)
    }
}
#[test]
fn provider_readiness_failure_is_not_empty_geometry_or_cancellation() {
    let (mut owner, mut graph, batch, input) = setup();
    let source = committed(&mut owner, &input);
    let mut e = Unready { queries: 0 };
    let mut unready = false;
    measured(|| {
        unready = matches!(
            prepare_packet(&source, &mut e, GeometryLimits::default(), &NeverCancel),
            Err(GeometryError::Data(
                sop_world::sign_placement::Error::Provider(ProviderError::Unready)
            ))
        );
    });
    assert!(unready);
    assert_eq!(e.queries, 4);
    assert_eq!(owner.snapshot().revision(), source.catalogue().revision());
    drop(source);
    drop(input.retire());
    drop(graph.release(Arc::try_unwrap(batch).unwrap()).unwrap());
}
