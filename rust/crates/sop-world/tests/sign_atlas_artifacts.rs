use std::alloc::{GlobalAlloc, Layout as AllocLayout, System};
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

use sop_world::sign_placement::{
    geometry::{self, Control, NeverCancel, atlas::*},
    parking,
};
use std::{cell::Cell, sync::Arc};
#[path = "support/atlas_packet.rs"]
mod atlas_packet;
const BASE: &[u8] = include_bytes!("../../../tests/fixtures/atlas-local/base.atlas");
const GROWN: &[u8] = include_bytes!("../../../tests/fixtures/atlas-local/grown.atlas");
fn request(p: &Arc<geometry::Packet>) -> AtlasRequest {
    AtlasRequest::prepare(p, AtlasLimits::default(), &NeverCancel)
        .unwrap()
        .unwrap()
}
fn bind(r: &AtlasRequest, c: AtlasCandidate) -> BoundLocalAtlasPixels {
    r.bind(c).unwrap_or_else(|e| panic!("{:?}", e.reason))
}
#[test]
fn genuine_whole_artifacts_bind_real_packets_and_source_growth_preserves_cells() {
    let mut f = atlas_packet::Fixture::new();
    let p = f.packet("?noparkingsigns");
    let q = f.packet("");
    assert_eq!(p.data().worker().directions.layout.faces.len(), 2);
    assert_eq!(p.data().worker().directions.bodies.len(), 1);
    assert!(p.data().worker().directions.layout.faces[1].blank);
    let a = request(&p);
    let b = request(&q);
    assert_eq!(
        a.descriptor(),
        include_bytes!("../../../tests/fixtures/atlas-local/base.req")
    );
    assert_eq!(
        b.descriptor(),
        include_bytes!("../../../tests/fixtures/atlas-local/grown.req")
    );
    assert_eq!(p.data().traffic_atlas().unwrap().names().len(), 1);
    assert_eq!(q.data().traffic_atlas().unwrap().names().len(), 3);
    assert_eq!(p.data().traffic_atlas().unwrap().cols(), 10);
    assert_eq!(q.data().traffic_atlas().unwrap().cols(), 10);
    let x = bind(
        &a,
        a.decode(BASE, AtlasLimits::default(), &NeverCancel)
            .unwrap(),
    );
    let y = bind(
        &b,
        b.decode(GROWN, AtlasLimits::default(), &NeverCancel)
            .unwrap(),
    );
    assert_eq!(x.scope(), Scope::LocalSourceReferenceOnly);
    assert_eq!(x.profile().scope(), Scope::LocalSourceReferenceOnly);
    let before = x.traffic_for(&p).unwrap().unwrap();
    let after = y.traffic_for(&q).unwrap().unwrap();
    assert_eq!(before[0].width, 1280);
    assert_eq!(after[0].width, 1280);
    assert_ne!(before[0].rgba, after[0].rgba);
    for role in 0..2 {
        for row in 0..128 {
            let begin = (row * 1280 + 128) * 4;
            assert_eq!(
                &before[role].rgba[begin..begin + 128 * 4],
                &after[role].rgba[begin..begin + 128 * 4],
                "source old stop cell"
            );
        }
    }
    assert!(matches!(
        x.traffic_for(&q),
        Err(AccessError::InsufficientPrefix)
    ));
    assert!(y.traffic_for(&p).unwrap().is_some());
    assert!(x.direction_for(&p).unwrap().is_some());
    assert!(matches!(
        y.direction_for(&p),
        Err(AccessError::ForeignPacket)
    ));
    let mut foreign = atlas_packet::Fixture::new();
    let foreign_packet = foreign.packet("?noparkingsigns");
    let foreign_request = request(&foreign_packet);
    assert_eq!(a.descriptor(), foreign_request.descriptor());
    assert!(matches!(
        x.traffic_for(&foreign_packet),
        Err(AccessError::ForeignPacket)
    ));
    assert!(matches!(
        x.direction_for(&foreign_packet),
        Err(AccessError::ForeignPacket)
    ));
    let candidate = a
        .decode(BASE, AtlasLimits::default(), &NeverCancel)
        .unwrap();
    let rejection = foreign_request.bind(candidate).err().unwrap();
    assert_eq!(rejection.reason, AtlasError::ForeignRequest);
    drop(bind(&a, rejection.candidate));
    assert!(matches!(
        a.decode(GROWN, AtlasLimits::default(), &NeverCancel),
        Err(AtlasError::ArtifactMismatch)
    ));
    drop(x);
    drop(y);
    drop(a);
    drop(b);
    drop(foreign_request);
    drop(foreign_packet);
    foreign.release();
    drop(p);
    drop(q);
    f.release();
}
struct Stop(Cell<usize>);
impl Control for Stop {
    fn cancelled(&self) -> bool {
        let n = self.0.get();
        self.0.set(n.saturating_sub(1));
        n == 0
    }
}
struct Count(Cell<usize>);
impl Control for Count {
    fn cancelled(&self) -> bool {
        self.0.set(self.0.get() + 1);
        false
    }
}
#[test]
fn missing_recipe_true_absence_caps_foreign_requests_and_cancelled_output_do_not_publish() {
    let mut f = atlas_packet::Fixture::new();
    let p = f.packet("?noparkingsigns");
    let r = request(&p);
    let baseline = r.retained_bytes();
    let mut changed = BASE.to_vec();
    changed[0] ^= 1;
    assert!(matches!(
        r.decode(&changed, AtlasLimits::default(), &NeverCancel),
        Err(AtlasError::ArtifactMismatch)
    ));
    assert_eq!(r.retained_bytes(), baseline);
    for l in [
        AtlasLimits {
            descriptor_bytes: 0,
            ..AtlasLimits::default()
        },
        AtlasLimits {
            text_units: 0,
            ..AtlasLimits::default()
        },
        AtlasLimits {
            artifact_bytes: BASE.len() - 1,
            ..AtlasLimits::default()
        },
        AtlasLimits {
            dimension: 1279,
            ..AtlasLimits::default()
        },
        AtlasLimits {
            image_pixels: 0,
            ..AtlasLimits::default()
        },
        AtlasLimits {
            bundle_pixels: 0,
            ..AtlasLimits::default()
        },
        AtlasLimits {
            shared: sop_world::sign_placement::Limits {
                work: 1,
                ..Default::default()
            },
            ..AtlasLimits::default()
        },
    ] {
        assert!(matches!(
            r.decode(BASE, l, &NeverCancel),
            Err(AtlasError::Data(sop_world::sign_placement::Error::Limit))
        ));
        assert_eq!(r.retained_bytes(), baseline);
    }
    let c = Count(Cell::new(0));
    let candidate = r.decode(BASE, AtlasLimits::default(), &c).unwrap();
    let (work, bytes) = (candidate.work(), candidate.charged_bytes());
    drop(candidate);
    for (work, bytes, ok) in [
        (work, bytes, true),
        (work - 1, bytes, false),
        (work, bytes - 1, false),
    ] {
        let result = r.decode(
            BASE,
            AtlasLimits {
                shared: sop_world::sign_placement::Limits {
                    work,
                    bytes,
                    ..Default::default()
                },
                ..AtlasLimits::default()
            },
            &NeverCancel,
        );
        assert_eq!(result.is_ok(), ok);
        drop(result);
        assert_eq!(r.retained_bytes(), baseline);
    }
    let checks = c.0.get();
    for at in [
        0,
        1,
        2,
        3,
        5,
        10,
        checks / 3,
        checks / 2,
        checks - 2,
        checks - 1,
    ] {
        assert!(
            matches!(
                r.decode(BASE, AtlasLimits::default(), &Stop(Cell::new(at))),
                Err(AtlasError::Cancelled)
            ),
            "cancellation {at}/{checks}"
        );
        assert_eq!(r.retained_bytes(), baseline);
    }
    let current = request(&p);
    let candidate = r
        .decode(BASE, AtlasLimits::default(), &NeverCancel)
        .unwrap();
    let rejection = current.bind(candidate).err().unwrap();
    assert_eq!(rejection.reason, AtlasError::ForeignRequest);
    drop(bind(&r, rejection.candidate));
    drop(current);
    let old = f
        .inputs
        .replace(
            &f.graph,
            &f.batch,
            vec![parking::Section {
        bays: None,
                code: "P2-100".into(),
                category: "MIX".into(),
                polys: vec![vec![vec![
                    [-100., -100.],
                    [500., -100.],
                    [500., 100.],
                    [-100., 100.],
                ]]],
            }],
            vec![],
            [-100., -100., 500., 100.],
            parking::ParkingLimits::default(),
        )
        .unwrap();
    drop(old);
    let unknown = f.packet("");
    let unknown_request = request(&unknown);
    assert!(matches!(
        unknown_request.decode(GROWN, AtlasLimits::default(), &NeverCancel),
        Err(AtlasError::MissingArtifact)
    ));
    let absent = f.packet("?nosigns&noparkingsigns");
    assert!(
        AtlasRequest::prepare(&absent, AtlasLimits::default(), &NeverCancel)
            .unwrap()
            .is_none()
    );
    println!(
        "local decode: {work} work/{bytes} peak bytes/{checks} cooperative checks, source graph leases retained"
    );
    drop(absent);
    drop(unknown_request);
    drop(unknown);
    drop(r);
    drop(p);
    f.release();
}

#[test]
fn request_frontiers_retained_leases_and_actual_allocation_cleanup() {
    let mut f = atlas_packet::Fixture::new();
    let p = f.packet("?noparkingsigns");
    let r = request(&p);
    let baseline = r.retained_bytes();
    let mut charge = 0;
    let peak = measured(|| {
        let c = r
            .decode(BASE, AtlasLimits::default(), &NeverCancel)
            .unwrap();
        charge = c.charged_bytes();
        drop(bind(&r, c));
    });
    assert!(peak <= charge, "allocated{peak} charged{charge}");
    assert_eq!(r.retained_bytes(), baseline);
    let cancelled_peak = measured(|| {
        for at in [0, 1, 2, 3, 10, 25, 50, 500, 840] {
            drop(r.decode(BASE, AtlasLimits::default(), &Stop(Cell::new(at))))
        }
    });
    assert_eq!(r.retained_bytes(), baseline);
    let (work, bytes) = (r.work(), r.charged_bytes());
    for (work, bytes, yes) in [
        (work, bytes, true),
        (work - 1, bytes, false),
        (work, bytes - 1, false),
    ] {
        let value = AtlasRequest::prepare(
            &p,
            AtlasLimits {
                shared: sop_world::sign_placement::Limits {
                    work,
                    bytes,
                    ..Default::default()
                },
                ..AtlasLimits::default()
            },
            &NeverCancel,
        );
        assert_eq!(value.is_ok(), yes);
    }
    let count = Count(Cell::new(0));
    drop(AtlasRequest::prepare(&p, AtlasLimits::default(), &count).unwrap());
    for at in 0..count.0.get() {
        assert!(matches!(
            AtlasRequest::prepare(&p, AtlasLimits::default(), &Stop(Cell::new(at))),
            Err(AtlasError::Cancelled)
        ));
    }
    let bound = bind(
        &r,
        r.decode(BASE, AtlasLimits::default(), &NeverCancel)
            .unwrap(),
    );
    let weak = Arc::downgrade(&p);
    drop(r);
    drop(p);
    let atlas_packet::Fixture {
        catalogue,
        mut graph,
        batch,
        inputs,
    } = f;
    drop(catalogue);
    drop(inputs.retire());
    let batch = match Arc::try_unwrap(batch) {
        Ok(_) => panic!("bound actual packet must retain graph receipt"),
        Err(batch) => batch,
    };
    assert!(weak.upgrade().is_some());
    drop(bound);
    assert!(weak.upgrade().is_none());
    let batch = Arc::try_unwrap(batch).unwrap_or_else(|_| panic!("atlas left stale graph lease"));
    graph.release(batch).unwrap();
    println!(
        "actual local decode allocation peak{peak} <= charged{charge}; cancellation peak{cancelled_peak}; request checks{}",
        count.0.get()
    );
}
#[test]
fn concurrent_decodes_reserve_inflight_output_before_allocation() {
    use std::sync::{
        Barrier,
        atomic::{AtomicBool, Ordering},
    };
    struct Gate<'a> {
        request: &'a AtlasRequest,
        base: usize,
        entered: &'a Barrier,
        release: &'a Barrier,
        once: AtomicBool,
    }
    impl Control for Gate<'_> {
        fn cancelled(&self) -> bool {
            if self.request.retained_bytes() > self.base && !self.once.swap(true, Ordering::Relaxed)
            {
                self.entered.wait();
                self.release.wait();
            }
            false
        }
    }
    let mut f = atlas_packet::Fixture::new();
    let p = f.packet("?noparkingsigns");
    let r = request(&p);
    let c = r
        .decode(BASE, AtlasLimits::default(), &NeverCancel)
        .unwrap();
    let peak = c.charged_bytes();
    drop(c);
    let baseline = r.retained_bytes();
    let entered = Barrier::new(2);
    let release = Barrier::new(2);
    let gate = Gate {
        request: &r,
        base: baseline,
        entered: &entered,
        release: &release,
        once: AtomicBool::new(false),
    };
    let l = AtlasLimits {
        shared: sop_world::sign_placement::Limits {
            bytes: peak,
            ..Default::default()
        },
        ..AtlasLimits::default()
    };
    std::thread::scope(|scope| {
        let first = scope.spawn(|| r.decode(BASE, l, &gate));
        entered.wait();
        assert!(r.retained_bytes() > baseline);
        let second = r.decode(BASE, l, &NeverCancel);
        assert!(matches!(
            second,
            Err(AtlasError::Data(sop_world::sign_placement::Error::Limit))
        ));
        release.wait();
        drop(first.join().unwrap().unwrap());
    });
    assert_eq!(r.retained_bytes(), baseline);
    drop(r);
    drop(p);
    f.release();
}

#[test]
fn source_producer_profile_and_complete_growth_report_are_real_and_local_only() {
    use sop_world::asset_hash::sha256;
    let report: serde_json::Value = serde_json::from_slice(include_bytes!(
        "../../../tests/fixtures/atlas-local/source-build.json"
    ))
    .unwrap();
    let hex = |v: [u8; 32]| {
        v.into_iter()
            .map(|b| format!("{b:02x}"))
            .collect::<String>()
    };
    assert_eq!(
        report["producer"],
        hex(sha256(include_bytes!(
            "../../../../scripts/rust-build-sign-atlas.mjs"
        )))
    );
    assert_eq!(report["profile"], hex(local_source_profile().sha256()));
    assert_eq!(sha256(PROFILE_BYTES), local_source_profile().sha256());
    assert_eq!(report["fresh_processes"], 2);
    assert!(report["scope"].as_str().unwrap().contains("not authorized"));
    let a = &report["report"][0];
    let b = &report["report"][1];
    assert_eq!(a["observed"]["proof"]["append"], false);
    assert_eq!(b["observed"]["proof"]["append"], true);
    assert_eq!(
        b["observed"]["proof"]["before"],
        b["observed"]["proof"]["after"]
    );
    assert_eq!(
        a["observed"]["proof"]["cols"],
        b["observed"]["proof"]["cols"]
    );
    assert_eq!(a["images"].as_array().unwrap().len(), 3);
    assert_eq!(b["images"].as_array().unwrap().len(), 3);
    assert_eq!(
        b["observed"]["proof"]["events"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|e| e["kind"] == "dispose-texture")
            .count(),
        2
    );
    assert!(report["producer_budget"]["bytes"].as_u64().unwrap() <= 128 * 1024 * 1024);
    assert!(report["producer_budget"]["work"].as_u64().unwrap() <= 100_000_000);
}
