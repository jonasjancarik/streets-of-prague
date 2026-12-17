use flate2::read::GzDecoder;
use serde::Deserialize;
use sop_core::network::{DriveGraph, RawStreetEdge};
use sop_world::sign_placement::{DirectionSign, parking::*, raw};
use std::{
    alloc::{GlobalAlloc, Layout, System},
    cell::Cell,
};
use std::{collections::BTreeMap, io::Read, sync::Arc};
thread_local! {static LIVE:Cell<usize>=const{Cell::new(0)};static PEAK:Cell<usize>=const{Cell::new(0)};static TRACK:Cell<bool>=const{Cell::new(false)};static UNDERFLOW:Cell<bool>=const{Cell::new(false)};}
struct Allocator;
fn allocation(n: usize, add: bool) {
    let _ = TRACK.try_with(|t| {
        if t.get() {
            LIVE.with(|v| {
                let value = if add {
                    v.get() + n
                } else {
                    v.get().checked_sub(n).unwrap_or_else(|| {
                        UNDERFLOW.with(|v| v.set(true));
                        0
                    })
                };
                v.set(value);
                PEAK.with(|p| p.set(p.get().max(value)));
            })
        }
    });
}
unsafe impl GlobalAlloc for Allocator {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 {
        let p = unsafe { System.alloc(l) };
        if !p.is_null() {
            allocation(l.size(), true)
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
            TRACK.with(|v| v.set(false));
        }
    }
    LIVE.with(|v| v.set(0));
    PEAK.with(|v| v.set(0));
    UNDERFLOW.with(|v| v.set(false));
    TRACK.with(|v| v.set(true));
    let stop = Stop;
    f();
    drop(stop);
    assert!(!UNDERFLOW.with(Cell::get));
    assert_eq!(
        LIVE.with(Cell::get),
        0,
        "temporary allocation survived output drop"
    );
    PEAK.with(Cell::get)
}
fn simple_asset() -> Arc<raw::Asset> {
    asset(br#"{"signs":["stop",""],"points":[]}"#)
}
fn simple_batch(g: &mut DriveGraph, id: &str) -> Arc<sop_core::network::DriveBatch> {
    Arc::new(g.add_batch(serde_json::from_value(serde_json::json!([{"id":id,"u":"u","v":"v","hw":"residential","width":8,"kerb":[6,6],"pts":[[0,0],[100,0]]}])).unwrap()).unwrap())
}
fn sections() -> Vec<Section> {
    vec![Section {
        bays: None,
        code: "P1-100".into(),
        category: "RES".into(),
        polys: vec![vec![vec![
            [-100., -100.],
            [500., -100.],
            [500., 100.],
            [-100., 100.],
        ]]],
    }]
}
fn inputs(g: &DriveGraph, b: &Arc<sop_core::network::DriveBatch>) -> TileInputs {
    TileInputs::new(
        g,
        b,
        sections(),
        vec![],
        [-100., -100., 500., 100.],
        ParkingLimits::default(),
    )
    .unwrap()
}
fn candidate(c: &CatalogueOwner, i: &TileInputs) -> Candidate {
    prepare_tile(
        &c.snapshot(),
        &i.snapshot(),
        Flags::from_search(""),
        ParkingLimits::default(),
    )
    .unwrap()
}
#[derive(Deserialize)]
struct AssetInput {
    bytes: String,
}
#[derive(Deserialize)]
struct Fixture {
    assets: BTreeMap<String, AssetInput>,
    cases: Vec<Case>,
}
#[derive(Deserialize)]
struct Case {
    name: String,
    asset: String,
    jobs: Vec<Job>,
}
#[derive(Deserialize)]
struct Job {
    edges: Vec<RawStreetEdge>,
    #[serde(default)]
    warm: Vec<RawStreetEdge>,
    sections: Vec<Section>,
    crossings: Vec<Vec<[f64; 2]>>,
    #[serde(rename = "box")]
    box_: [f64; 4],
    search: String,
    expected: Expected,
}
#[derive(Deserialize)]
struct Request {
    name: String,
    index: Option<u32>,
}
#[derive(Deserialize)]
struct Expected {
    before: Vec<String>,
    names: Vec<String>,
    cols: usize,
    requests: Vec<Request>,
    points_bits: Option<Vec<u32>>,
    directions: Option<Vec<DirectionSign>>,
    batch_n: Vec<u64>,
}
fn fixture() -> Fixture {
    let mut out = Vec::new();
    GzDecoder::new(&include_bytes!("../../../tests/fixtures/parking-signs.json.gz")[..])
        .take(64 * 1024 * 1024 + 1)
        .read_to_end(&mut out)
        .unwrap();
    assert!(out.len() <= 64 * 1024 * 1024);
    serde_json::from_slice(&out).unwrap()
}
fn bytes(s: &str) -> Vec<u8> {
    let mut out = Vec::new();
    let (mut word, mut bits) = (0u32, 0);
    for c in s.bytes() {
        let n = match c {
            b'A'..=b'Z' => c - b'A',
            b'a'..=b'z' => c - b'a' + 26,
            b'0'..=b'9' => c - b'0' + 52,
            b'+' => 62,
            b'/' => 63,
            b'=' => break,
            _ => panic!("base64"),
        };
        word = (word << 6) | n as u32;
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push((word >> bits) as u8);
        }
    }
    out
}
fn asset(input: &[u8]) -> Arc<raw::Asset> {
    let source = raw::decode_source(input, raw::ReaderLimits::default())
        .unwrap()
        .unwrap();
    Arc::new(raw::admit_native(&source, raw::AdmissionLimits::default()).unwrap())
}
#[test]
fn actual_source_full_tile_inputs_catalogue_requests_and_float32_delivery() {
    let f = fixture();
    let assets: BTreeMap<_, _> = f
        .assets
        .iter()
        .map(|(name, a)| (name.clone(), asset(&bytes(&a.bytes))))
        .collect();
    let (mut jobs, mut requests, mut peak, mut actual_peak) = (0, 0, 0, 0);
    for c in f.cases {
        let mut catalogue =
            CatalogueOwner::new(assets[&c.asset].clone(), ParkingLimits::default()).unwrap();
        for j in c.jobs {
            let e = j.expected;
            assert_eq!(
                catalogue.snapshot().catalogue().names(),
                e.before,
                "{} initial catalogue",
                c.name
            );
            let mut g = DriveGraph::default();
            let warm = g.add_batch(j.warm).unwrap();
            let batch = Arc::new(g.add_batch(j.edges).unwrap());
            assert_eq!(
                batch
                    .edges()
                    .iter()
                    .map(|e| e.serial().0)
                    .collect::<Vec<_>>(),
                e.batch_n,
                "{} actual batch",
                c.name
            );
            let inputs = TileInputs::new(
                &g,
                &batch,
                j.sections,
                j.crossings,
                j.box_,
                ParkingLimits::default(),
            )
            .unwrap();
            let old = catalogue.snapshot();
            let snapshot = inputs.snapshot();
            let mut charge = 0;
            let measured = measured(|| {
                let out = prepare_tile(
                    &old,
                    &snapshot,
                    Flags::from_search(&j.search),
                    ParkingLimits::default(),
                )
                .unwrap();
                charge = out.output().charged_bytes;
                drop(out);
            });
            assert!(
                measured <= charge,
                "{} actual{measured} charge{charge}",
                c.name
            );
            actual_peak = actual_peak.max(measured);
            let candidate = prepare_tile(
                &old,
                &snapshot,
                Flags::from_search(&j.search),
                ParkingLimits::default(),
            )
            .unwrap_or_else(|e| panic!("{}: {e:?}", c.name));
            assert_eq!(
                candidate.catalogue().names(),
                e.names,
                "{} appended names",
                c.name
            );
            assert_eq!(
                candidate.catalogue().cols(),
                e.cols,
                "{} fixed cols",
                c.name
            );
            let out = candidate.output();
            assert_eq!(
                out.requests().len(),
                e.requests.len(),
                "{} request count",
                c.name
            );
            for (a, b) in out.requests().iter().zip(&e.requests) {
                assert_eq!(
                    (&a.name, a.index),
                    (&b.name, b.index),
                    "{} request order",
                    c.name
                );
            }
            assert_eq!(
                out.points().map(|p| p
                    .iter()
                    .flat_map(|p| p.map(f32::to_bits))
                    .collect::<Vec<_>>()),
                e.points_bits,
                "{} final point bits",
                c.name
            );
            assert_eq!(
                serde_json::to_value(out.directions()).unwrap(),
                serde_json::to_value(&e.directions).unwrap(),
                "{} direction ownership",
                c.name
            );
            requests += out.requests().len();
            peak = peak.max(out.charged_bytes);
            let committed = catalogue.commit(&inputs, candidate).unwrap();
            assert_eq!(committed.catalogue().revision(), old.revision() + 1);
            drop(committed);
            drop(snapshot);
            drop(old);
            let retired = inputs.retire();
            drop(batch);
            let batch = Arc::try_unwrap(retired).expect("all snapshot leases released");
            drop(g.release(batch).unwrap());
            drop(g.release(warm).unwrap());
            let usage = g.budget().usage();
            assert_eq!(
                (usage.edges, usage.points, usage.bytes, usage.references),
                (0, 0, 0, 0)
            );
            jobs += 1;
        }
    }
    println!(
        "Parking source: {jobs} jobs/{requests} ordered index requests/max charged{peak}/actualnewpeak{actual_peak}"
    );
}
#[test]
fn private_owner_and_version_identity_rejects_foreign_and_stale_candidates() {
    let asset = simple_asset();
    let mut c = CatalogueOwner::new(asset.clone(), ParkingLimits::default()).unwrap();
    let mut other = CatalogueOwner::new(asset, ParkingLimits::default()).unwrap();
    let mut g = DriveGraph::default();
    let batch = simple_batch(&mut g, "edge");
    let i = inputs(&g, &batch);
    let foreign = inputs(&g, &batch);
    let prepared = candidate(&c, &i);
    let refusal = other.commit(&i, prepared).err().unwrap();
    assert_eq!(refusal.kind, RefusalKind::ForeignCatalogue);
    assert_eq!(other.snapshot().revision(), 0);
    let refusal = c.commit(&foreign, refusal.candidate).err().unwrap();
    assert_eq!(refusal.kind, RefusalKind::ForeignInput);
    assert_eq!(c.snapshot().revision(), 0);
    drop(c.commit(&i, refusal.candidate).unwrap());
    let first = candidate(&c, &i);
    let stale = candidate(&c, &i);
    drop(c.commit(&i, first).unwrap());
    let refusal = c.commit(&i, stale).err().unwrap();
    assert_eq!(refusal.kind, RefusalKind::StaleCatalogue);
    drop(refusal);
    let fresh = candidate(&c, &i);
    drop(c.commit(&i, fresh).unwrap());
    assert_eq!(c.snapshot().revision(), 3);
    drop(foreign.retire());
    drop(i.retire());
    let batch = Arc::try_unwrap(batch).unwrap();
    drop(g.release(batch).unwrap());
    assert_eq!(g.budget().usage().edges, 0);
}
#[test]
fn input_replacement_and_retirement_preserve_the_actual_graph_lease() {
    let mut c = CatalogueOwner::new(simple_asset(), ParkingLimits::default()).unwrap();
    let mut g = DriveGraph::default();
    let batch = simple_batch(&mut g, "old");
    let next = simple_batch(&mut g, "new");
    let mut i = inputs(&g, &batch);
    let snapshot = i.snapshot();
    let prepared = candidate(&c, &i);
    let retired = i
        .replace(
            &g,
            &next,
            sections(),
            vec![],
            [-100., -100., 500., 100.],
            ParkingLimits::default(),
        )
        .unwrap();
    let refusal = c.commit(&i, prepared).err().unwrap();
    assert_eq!(refusal.kind, RefusalKind::StaleInput);
    drop(batch);
    let retired = Arc::try_unwrap(retired).err().unwrap();
    assert_eq!(g.budget().usage().references, 2);
    drop(snapshot);
    let retired = Arc::try_unwrap(retired).err().unwrap();
    drop(refusal);
    let gone = g.release(Arc::try_unwrap(retired).unwrap()).unwrap();
    assert_eq!(g.budget().usage().edges, 2);
    drop(gone);
    assert_eq!(g.budget().usage().edges, 1);
    let snapshot = i.snapshot();
    let prepared = candidate(&c, &i);
    let retired = i.retire();
    drop(next);
    let retired = Arc::try_unwrap(retired).err().unwrap();
    drop(snapshot);
    let retired = Arc::try_unwrap(retired).err().unwrap();
    drop(prepared);
    let gone = g.release(Arc::try_unwrap(retired).unwrap()).unwrap();
    assert_eq!(g.budget().usage().references, 0);
    assert_eq!(g.budget().usage().edges, 1);
    drop(gone);
    let u = g.budget().usage();
    assert_eq!((u.edges, u.points, u.bytes, u.references), (0, 0, 0, 0));
}
#[test]
fn even_empty_batches_need_the_actual_graph_owner() {
    let mut g = DriveGraph::default();
    let other = DriveGraph::default();
    let empty = Arc::new(g.add_batch(vec![]).unwrap());
    assert!(g.owns_batch(&empty));
    assert!(!other.owns_batch(&empty));
    assert!(matches!(
        TileInputs::new(
            &other,
            &empty,
            vec![],
            vec![],
            [-1., -1., 1., 1.],
            ParkingLimits::default()
        ),
        Err(ParkingError::ForeignGraph)
    ));
    let i = TileInputs::new(
        &g,
        &empty,
        vec![],
        vec![],
        [-1., -1., 1., 1.],
        ParkingLimits::default(),
    )
    .unwrap();
    let mut c = CatalogueOwner::new(simple_asset(), ParkingLimits::default()).unwrap();
    drop(c.commit(&i, candidate(&c, &i)).unwrap());
    drop(i.retire());
    drop(g.release(Arc::try_unwrap(empty).unwrap()).unwrap());
    assert_eq!(g.budget().usage().references, 0);
}
#[test]
fn whole_job_resource_refusal_leaves_both_authoritative_owners_unchanged() {
    let c = CatalogueOwner::new(simple_asset(), ParkingLimits::default()).unwrap();
    let mut g = DriveGraph::default();
    let batch = simple_batch(&mut g, "edge");
    let i = inputs(&g, &batch);
    let ready = candidate(&c, &i);
    let work = ready.output().work;
    drop(ready);
    let default = ParkingLimits::default();
    let limits = [
        ParkingLimits {
            edges: 0,
            ..default
        },
        ParkingLimits {
            vertices: 0,
            ..default
        },
        ParkingLimits {
            sections: 0,
            ..default
        },
        ParkingLimits {
            polygons: 0,
            ..default
        },
        ParkingLimits {
            rings: 0,
            ..default
        },
        ParkingLimits {
            steps: 0,
            ..default
        },
        ParkingLimits {
            requests: 0,
            ..default
        },
        ParkingLimits {
            shared: sop_world::sign_placement::Limits {
                names: 0,
                ..default.shared
            },
            ..default
        },
        ParkingLimits {
            shared: sop_world::sign_placement::Limits {
                points: 0,
                ..default.shared
            },
            ..default
        },
        ParkingLimits {
            shared: sop_world::sign_placement::Limits {
                text: 0,
                ..default.shared
            },
            ..default
        },
        ParkingLimits {
            shared: sop_world::sign_placement::Limits {
                bytes: 1,
                ..default.shared
            },
            ..default
        },
        ParkingLimits {
            shared: sop_world::sign_placement::Limits {
                work: work - 1,
                ..default.shared
            },
            ..default
        },
    ];
    for limits in limits {
        let mut failed = false;
        measured(|| {
            failed = matches!(
                prepare_tile(&c.snapshot(), &i.snapshot(), Flags::from_search(""), limits),
                Err(ParkingError::Data(sop_world::sign_placement::Error::Limit))
            );
        });
        assert!(failed);
        assert_eq!(c.snapshot().revision(), 0);
        assert_eq!(c.snapshot().catalogue().names(), ["stop", ""]);
        assert_eq!(i.snapshot().revision(), 0);
    }
    assert!(
        prepare_tile(
            &c.snapshot(),
            &i.snapshot(),
            Flags::from_search(""),
            ParkingLimits {
                shared: sop_world::sign_placement::Limits {
                    work,
                    ..default.shared
                },
                ..default
            }
        )
        .is_ok()
    );
    // Find the byte admission frontier including temporary old/new catalogue
    // overlap, rather than assuming final retained bytes equal the peak charge.
    let (mut low, mut high) = (0, default.shared.bytes);
    while low < high {
        let mid = low + (high - low) / 2;
        let mut accepted = false;
        measured(|| {
            let out = prepare_tile(
                &c.snapshot(),
                &i.snapshot(),
                Flags::from_search(""),
                ParkingLimits {
                    shared: sop_world::sign_placement::Limits {
                        bytes: mid,
                        ..default.shared
                    },
                    ..default
                },
            );
            accepted = out.is_ok();
            drop(out);
        });
        if accepted { high = mid } else { low = mid + 1 }
    }
    for (bytes, expected) in [(low - 1, false), (low, true)] {
        let mut accepted = false;
        measured(|| {
            let out = prepare_tile(
                &c.snapshot(),
                &i.snapshot(),
                Flags::from_search(""),
                ParkingLimits {
                    shared: sop_world::sign_placement::Limits {
                        bytes,
                        ..default.shared
                    },
                    ..default
                },
            );
            accepted = out.is_ok();
            drop(out);
        });
        assert_eq!(accepted, expected);
    }
    assert_eq!(c.snapshot().revision(), 0);
    assert_eq!(i.snapshot().revision(), 0);
    let before = Arc::strong_count(&batch);
    let foreign = DriveGraph::default();
    assert!(matches!(
        TileInputs::new(
            &foreign,
            &batch,
            sections(),
            vec![],
            [-100., -100., 500., 100.],
            default
        ),
        Err(ParkingError::ForeignGraph)
    ));
    assert_eq!(Arc::strong_count(&batch), before);
    drop(i.retire());
    drop(g.release(Arc::try_unwrap(batch).unwrap()).unwrap());
}
