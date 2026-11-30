use flate2::read::GzDecoder;
use serde_json::Value;
use sop_world::sign_placement::{
    Catalogue, DirectionSign, Environment, Limits, ProviderError, WorkerInput,
    geometry::{mount::*, *},
};
use std::alloc::{GlobalAlloc, Layout as AllocLayout, System};
use std::{cell::Cell, io::Read, sync::Arc};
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

fn load(bytes: &[u8]) -> Value {
    let mut v = Vec::new();
    GzDecoder::new(bytes)
        .take(64 * 1024 * 1024 + 1)
        .read_to_end(&mut v)
        .unwrap();
    assert!(v.len() <= 64 * 1024 * 1024);
    serde_json::from_slice(&v).unwrap()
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
    calls: &'a [Value],
    at: usize,
}
impl Replay<'_> {
    fn next(&mut self, k: &str, x: f64, y: f64) -> &Value {
        let v = &self.calls[self.at];
        assert_eq!(v["kind"], k);
        assert!(same(x, number(&v["x"])));
        assert!(same(y, number(&v["y"])));
        self.at += 1;
        &v["value"]
    }
}
impl Environment for Replay<'_> {
    fn on_road(&mut self, x: f64, y: f64) -> Result<bool, ProviderError> {
        Ok(self.next("road", x, y).as_bool().unwrap())
    }
    fn inside(&mut self, x: f64, y: f64) -> Result<bool, ProviderError> {
        Ok(self.next("inside", x, y).as_bool().unwrap())
    }
    fn height(&mut self, x: f64, y: f64) -> Result<f64, ProviderError> {
        Ok(number(self.next("height", x, y)))
    }
}
fn ints(v: &Value) -> Vec<u32> {
    v.as_array()
        .unwrap()
        .iter()
        .map(|v| v.as_u64().unwrap() as u32)
        .collect()
}
fn floats(v: &Value) -> Vec<f32> {
    ints(v).into_iter().map(f32::from_bits).collect()
}
fn slots(v: &Value) -> Slots {
    let a = |v: &Value| {
        if v.is_null() {
            None
        } else {
            Some(WallArrays {
                position: floats(&v["position"]),
                normal: floats(&v["normal"]),
            })
        }
    };
    Slots {
        ipr: a(&v[0]),
        roof: a(&v[1]),
    }
}
fn empty() -> Slots {
    Slots {
        ipr: None,
        roof: None,
    }
}
fn base(c: &Value) -> Arc<RecordedPacket> {
    let cat = if c["signs"].is_null() {
        None
    } else {
        Some(
            Catalogue::new(
                serde_json::from_value(c["signs"]["names"].clone()).unwrap(),
                c["signs"]["cols"].as_u64().unwrap() as usize,
                Limits::default(),
            )
            .unwrap(),
        )
    };
    let points: Vec<[f32; 4]> = if cat.is_some() {
        floats(&c["signs"]["points_bits"])
            .as_chunks::<4>()
            .0
            .to_vec()
    } else {
        vec![]
    };
    let dirs: Vec<DirectionSign> = serde_json::from_value(c["directions"].clone()).unwrap();
    let mut env = Replay {
        calls: c["expected"]["queries"].as_array().unwrap(),
        at: 0,
    };
    let p = if c["ground"].as_bool().unwrap() {
        prepare_recorded(
            WorkerInput {
                catalogue: cat.as_ref(),
                points: &points,
                directions: &dirs,
            },
            &mut env,
            GeometryLimits::default(),
            &NeverCancel,
        )
    } else {
        prepare_recorded_absent(GeometryLimits::default(), &NeverCancel)
    }
    .unwrap();
    assert_eq!(env.at, env.calls.len());
    Arc::new(p)
}
fn fixture() -> (Value, Value) {
    (
        load(include_bytes!(
            "../../../tests/fixtures/sign-geometry.json.gz"
        )),
        load(include_bytes!("../../../tests/fixtures/sign-mount.json.gz")),
    )
}
fn bits(a: &[f32], v: &Value, label: &str) {
    let b = ints(v);
    assert_eq!(a.len(), b.len(), "{label}");
    for (i, (a, b)) in a.iter().zip(b).enumerate() {
        assert_eq!(
            a.to_bits(),
            b,
            "{label}[{i}] {a} source{}",
            f32::from_bits(b)
        );
    }
}
fn check(s: &RecordedMountSnapshot, e: &Value) {
    assert_eq!(
        s.moved(),
        [
            e["moved"][0].as_u64().unwrap() as usize,
            e["moved"][1].as_u64().unwrap() as usize
        ]
    );
    for i in 0..2 {
        let v = &e["meshes"][i];
        if v.is_null() {
            assert!(s.position(i).is_none());
            continue;
        }
        let a: Vec<_> = s.position(i).unwrap().iter().flatten().copied().collect();
        bits(&a, &v["position"], "position");
        if v["applied"].is_null() {
            assert!(s.applied(i).is_none())
        } else {
            bits(s.applied(i).unwrap(), &v["applied"], "applied")
        }
        let sphere = s.sphere(i).unwrap();
        for (a, b) in sphere
            .center
            .into_iter()
            .zip(v["sphere"]["center"].as_array().unwrap())
        {
            assert!(same(a, number(b)), "center {a} source{}", number(b));
        }
        assert!(
            same(sphere.radius, number(&v["sphere"]["radius"])),
            "radius {} source{}",
            sphere.radius,
            number(&v["sphere"]["radius"])
        );
    }
}
#[test]
fn actual_source_complete_positions_applied_bounds_and_retained_attributes() {
    let (f, m) = fixture();
    let (mut vertices, mut steps, mut max_work, mut max_bytes) = (0, 0, 0, 0);
    for c in m["cases"].as_array().unwrap() {
        let original = f["cases"]
            .as_array()
            .unwrap()
            .iter()
            .find(|b| b["source_case"] == c["source_case"])
            .unwrap();
        let p = base(original);
        let mut walls =
            RecordedWallsOwner::new(p.clone(), empty(), MountLimits::default()).unwrap();
        let mut owner = RecordedMountOwner::new(p.clone(), MountLimits::default()).unwrap();
        for step in c["steps"].as_array().unwrap() {
            walls
                .replace(slots(&step["slots"]), MountLimits::default())
                .unwrap();
            let candidate = owner
                .prepare_recorded(
                    RecordedWallsInput::Ready(&walls.snapshot()),
                    MountLimits::default(),
                    &NeverCancel,
                )
                .unwrap();
            let s = owner
                .commit(&walls, candidate)
                .unwrap_or_else(|_| panic!("commit"));
            check(&s, step);
            steps += 1;
            vertices += (0..2)
                .filter_map(|i| s.position(i))
                .map(|p| p.len())
                .sum::<usize>();
            max_work = max_work.max(s.work());
            max_bytes = max_bytes.max(s.charged_bytes());
            for i in 0..2 {
                if let Some(mesh) = if i == 0 {
                    p.data().traffic()
                } else {
                    p.data().directions()
                } {
                    let a = &original["expected"]["arrays"][i];
                    for (name, data) in [
                        (
                            "normal",
                            mesh.normal().iter().flatten().copied().collect::<Vec<_>>(),
                        ),
                        ("uv", mesh.uv().iter().flatten().copied().collect()),
                        ("color", mesh.color().iter().flatten().copied().collect()),
                        ("posts", mesh.posts().iter().flatten().copied().collect()),
                        ("ranges", mesh.ranges().iter().flatten().copied().collect()),
                        ("mounts", mesh.mounts().iter().flatten().copied().collect()),
                    ] {
                        bits(&data, &a[name], name)
                    }
                }
            }
        }
        assert!(
            owner.snapshot().validate_numbers().is_err(),
            "source NaN outputs retained, never silently dropped"
        );
    }
    println!(
        "{steps} source mount steps/{vertices} complete vertices, max work {max_work}, bytes {max_bytes}"
    );
    assert_eq!(steps, 105);
}
struct StopAfter(Cell<usize>);
impl Control for StopAfter {
    fn cancelled(&self) -> bool {
        let n = self.0.get();
        self.0.set(n.saturating_sub(1));
        n == 0
    }
}
#[test]
fn cancellation_caps_failures_and_stale_or_foreign_candidates_are_atomic() {
    let (f, m) = fixture();
    let c = &m["cases"][0];
    let original = f["cases"]
        .as_array()
        .unwrap()
        .iter()
        .find(|b| b["source_case"] == c["source_case"])
        .unwrap();
    let p = base(original);
    let mut w = RecordedWallsOwner::new(
        p.clone(),
        slots(&c["steps"][2]["slots"]),
        MountLimits::default(),
    )
    .unwrap();
    let mut o = RecordedMountOwner::new(p.clone(), MountLimits::default()).unwrap();
    let before = o.snapshot();
    for input in [
        RecordedWallsInput::Unready,
        RecordedWallsInput::Failed(ProviderError::Invalid),
    ] {
        assert!(matches!(
            o.prepare_recorded(input, MountLimits::default(), &NeverCancel),
            Err(MountError::Data(
                sop_world::sign_placement::Error::Provider(_)
            ))
        ));
        assert!(o.snapshot().same_version(&before));
    }
    for n in 0..30 {
        let r = o.prepare_recorded(
            RecordedWallsInput::Ready(&w.snapshot()),
            MountLimits::default(),
            &StopAfter(Cell::new(n)),
        );
        if let Err(e) = r {
            assert_eq!(e, MountError::Cancelled)
        }
        assert!(o.snapshot().same_version(&before));
    }
    for l in [
        MountLimits {
            shared: Limits {
                bytes: before.charged_bytes(),
                ..Limits::default()
            },
            ..MountLimits::default()
        },
        MountLimits {
            shared: Limits {
                work: 1,
                ..Limits::default()
            },
            ..MountLimits::default()
        },
        MountLimits {
            wall_vertices: 0,
            ..MountLimits::default()
        },
    ] {
        assert!(matches!(
            o.prepare_recorded(RecordedWallsInput::Ready(&w.snapshot()), l, &NeverCancel),
            Err(MountError::Data(sop_world::sign_placement::Error::Limit))
        ));
    }
    let candidate = o
        .prepare_recorded(
            RecordedWallsInput::Ready(&w.snapshot()),
            MountLimits::default(),
            &NeverCancel,
        )
        .unwrap();
    w.replace(empty(), MountLimits::default()).unwrap();
    let rejected = o.commit(&w, candidate).err().unwrap();
    assert_eq!(rejected.reason, MountError::Stale);
    assert!(o.snapshot().same_version(&before));
    drop(rejected);
    let candidate = o
        .prepare_recorded(
            RecordedWallsInput::Ready(&w.snapshot()),
            MountLimits::default(),
            &NeverCancel,
        )
        .unwrap();
    let w2 = RecordedWallsOwner::new(p.clone(), empty(), MountLimits::default()).unwrap();
    let rejected = o.commit(&w2, candidate).err().unwrap();
    assert_eq!(rejected.reason, MountError::Foreign);
    let state = o
        .commit(&w, rejected.candidate)
        .unwrap_or_else(|_| panic!("correct owner remains committable"));
    assert!(
        state.applied(1).is_none(),
        "all absent slots retain lazy absence"
    );
    assert!(
        o.prepare_recorded(
            RecordedWallsInput::Ready(&w2.snapshot()),
            MountLimits::default(),
            &NeverCancel
        )
        .is_err()
    );
    let retained = w.snapshot();
    let bytes = retained.retained_bytes();
    w.replace(slots(&c["steps"][2]["slots"]), MountLimits::default())
        .unwrap();
    assert!(retained.retained_bytes() > bytes);
    let retired = w.retire();
    drop(retained);
    drop(state);
    drop(o);
    assert!(retired.retained_bytes() > 0);
    drop(retired);
    let foreign = base(original);
    let fw = RecordedWallsOwner::new(foreign, empty(), MountLimits::default()).unwrap();
    let o = RecordedMountOwner::new(p, MountLimits::default()).unwrap();
    assert!(
        o.prepare_recorded(
            RecordedWallsInput::Ready(&fw.snapshot()),
            MountLimits::default(),
            &NeverCancel
        )
        .is_err()
    );
}

#[test]
fn complete_frontiers_retirement_and_malformed_replacements() {
    let (f, m) = fixture();
    let c = &m["cases"][0];
    let original = f["cases"]
        .as_array()
        .unwrap()
        .iter()
        .find(|b| b["source_case"] == c["source_case"])
        .unwrap();
    let p = base(original);
    let weak = Arc::downgrade(&p);
    let mut w = RecordedWallsOwner::new(
        p.clone(),
        slots(&c["steps"][2]["slots"]),
        MountLimits::default(),
    )
    .unwrap();
    let o = RecordedMountOwner::new(p.clone(), MountLimits::default()).unwrap();
    let prior = w.snapshot();
    let charged = prior.retained_bytes();
    assert!(matches!(
        w.replace(
            Slots {
                ipr: Some(WallArrays {
                    position: vec![0.; 3],
                    normal: vec![]
                }),
                roof: None
            },
            MountLimits::default()
        ),
        Err(MountError::Data(sop_world::sign_placement::Error::Invalid))
    ));
    assert!(w.snapshot().same_version(&prior));
    assert_eq!(prior.retained_bytes(), charged);
    let candidate = o
        .prepare_recorded(
            RecordedWallsInput::Ready(&w.snapshot()),
            MountLimits::default(),
            &NeverCancel,
        )
        .unwrap();
    let s = candidate.snapshot();
    let (work, bytes) = (s.work(), s.charged_bytes());
    drop(s);
    drop(candidate);
    for (bytes, work, pass) in [
        (bytes, work, true),
        (bytes - 1, work, false),
        (bytes, work - 1, false),
    ] {
        let l = MountLimits {
            shared: Limits {
                bytes,
                work,
                ..Limits::default()
            },
            ..MountLimits::default()
        };
        let r = o.prepare_recorded(RecordedWallsInput::Ready(&w.snapshot()), l, &NeverCancel);
        assert_eq!(r.is_ok(), pass, "byte/work frontier {bytes}/{work}");
        if let Err(e) = r {
            assert_eq!(e, MountError::Data(sop_world::sign_placement::Error::Limit));
        }
    }
    let candidate = o
        .prepare_recorded(
            RecordedWallsInput::Ready(&w.snapshot()),
            MountLimits::default(),
            &NeverCancel,
        )
        .unwrap();
    let state = candidate.snapshot();
    let retirement = o.retire();
    let walls = w.retire();
    drop(p);
    drop(prior);
    drop(retirement);
    drop(walls);
    assert!(weak.upgrade().is_some());
    drop(candidate);
    assert!(weak.upgrade().is_some());
    drop(state);
    assert!(
        weak.upgrade().is_none(),
        "retired packet released only after final mounted snapshot"
    );
}

#[test]
fn fresh_allocations_release_after_publish_cancel_and_retirement() {
    let (f, m) = fixture();
    let c = &m["cases"][0];
    let original = f["cases"]
        .as_array()
        .unwrap()
        .iter()
        .find(|b| b["source_case"] == c["source_case"])
        .unwrap();
    let p = base(original);
    let mut charged = 0;
    let peak = measured(|| {
        let mut w = RecordedWallsOwner::new(
            p.clone(),
            slots(&c["steps"][2]["slots"]),
            MountLimits::default(),
        )
        .unwrap();
        let mut o = RecordedMountOwner::new(p.clone(), MountLimits::default()).unwrap();
        let old = o.snapshot();
        let candidate = o
            .prepare_recorded(
                RecordedWallsInput::Ready(&w.snapshot()),
                MountLimits::default(),
                &NeverCancel,
            )
            .unwrap();
        let first = o.commit(&w, candidate).unwrap_or_else(|_| panic!("commit"));
        w.replace(slots(&c["steps"][4]["slots"]), MountLimits::default())
            .unwrap();
        let candidate = o
            .prepare_recorded(
                RecordedWallsInput::Ready(&w.snapshot()),
                MountLimits::default(),
                &NeverCancel,
            )
            .unwrap();
        let s = candidate.snapshot();
        charged = s.charged_bytes();
        let retained = o.commit(&w, candidate).unwrap_or_else(|_| panic!("commit"));
        drop(o.retire());
        drop(w.retire());
        drop(first);
        drop(old);
        drop(retained);
        drop(s);
    });
    assert!(peak <= charged, "fresh peak{peak} charged{charged}");
    let cancelled_peak = measured(|| {
        for n in 0..40 {
            let w = RecordedWallsOwner::new(
                p.clone(),
                slots(&c["steps"][2]["slots"]),
                MountLimits::default(),
            )
            .unwrap();
            let o = RecordedMountOwner::new(p.clone(), MountLimits::default()).unwrap();
            drop(o.prepare_recorded(
                RecordedWallsInput::Ready(&w.snapshot()),
                MountLimits::default(),
                &StopAfter(Cell::new(n)),
            ));
        }
    });
    println!(
        "mount fresh allocation peak {peak} <= charged {charged}; cancellation peak {cancelled_peak}"
    );
}

struct CountChecks(Cell<usize>);
impl Control for CountChecks {
    fn cancelled(&self) -> bool {
        self.0.set(self.0.get() + 1);
        false
    }
}
#[test]
fn every_cancellation_boundary_and_retained_wall_budget_are_qualified() {
    let (f, m) = fixture();
    let c = &m["cases"][0];
    let original = f["cases"]
        .as_array()
        .unwrap()
        .iter()
        .find(|b| b["source_case"] == c["source_case"])
        .unwrap();
    let p = base(original);
    let mut walls = RecordedWallsOwner::new(
        p.clone(),
        slots(&c["steps"][2]["slots"]),
        MountLimits::default(),
    )
    .unwrap();
    let owner = RecordedMountOwner::new(p.clone(), MountLimits::default()).unwrap();
    let before = owner.snapshot();
    let count = CountChecks(Cell::new(0));
    let candidate = owner
        .prepare_recorded(
            RecordedWallsInput::Ready(&walls.snapshot()),
            MountLimits::default(),
            &count,
        )
        .unwrap();
    drop(candidate);
    let checks = count.0.get();
    for at in 0..checks {
        let result = owner.prepare_recorded(
            RecordedWallsInput::Ready(&walls.snapshot()),
            MountLimits::default(),
            &StopAfter(Cell::new(at)),
        );
        assert!(
            matches!(result, Err(MountError::Cancelled)),
            "check {at}/{checks}"
        );
        assert!(owner.snapshot().same_version(&before));
    }
    let held = walls.snapshot();
    let one = held.retained_bytes();
    walls
        .replace(slots(&c["steps"][2]["slots"]), MountLimits::default())
        .unwrap();
    let bound = MountLimits {
        shared: Limits {
            bytes: p.data().charged_bytes() + 2 * one,
            ..Limits::default()
        },
        ..MountLimits::default()
    };
    let current = walls.snapshot();
    assert!(matches!(
        walls.replace(slots(&c["steps"][2]["slots"]), bound),
        Err(MountError::Data(sop_world::sign_placement::Error::Limit))
    ));
    assert!(walls.snapshot().same_version(&current));
    drop(held);
    assert_eq!(walls.snapshot().retained_bytes(), one);
    walls
        .replace(slots(&c["steps"][2]["slots"]), bound)
        .unwrap();
    assert_eq!(
        walls.snapshot().retained_bytes(),
        2 * one,
        "current old revision still held externally"
    );
    drop(current);
    assert_eq!(walls.snapshot().retained_bytes(), one);
    println!(
        "all {checks} cancellation boundaries, retired wall bytes {one} remain charged until last drop"
    );
}

#[test]
fn constructor_metadata_is_preflighted_before_fresh_allocation() {
    let (f, m) = fixture();
    let c = &m["cases"][0];
    let original = f["cases"]
        .as_array()
        .unwrap()
        .iter()
        .find(|b| b["source_case"] == c["source_case"])
        .unwrap();
    let p = base(original);
    let l = MountLimits {
        shared: Limits {
            bytes: 0,
            ..Limits::default()
        },
        ..MountLimits::default()
    };
    let peak = measured(|| {
        assert!(matches!(
            RecordedWallsOwner::new(p.clone(), empty(), l),
            Err(MountError::Data(sop_world::sign_placement::Error::Limit))
        ));
        assert!(matches!(
            RecordedMountOwner::new(p.clone(), l),
            Err(MountError::Data(sop_world::sign_placement::Error::Limit))
        ));
    });
    assert_eq!(peak, 0);
}
