#[allow(dead_code)]
#[path = "../src/native_signal_placement.rs"]
mod native_signal_placement;
use native_signal_placement::*;
use serde_json::Value;
use sop_core::{network::*, play::Ground};
use sop_world::{MapIndex, signals::Source};
use std::{
    alloc::{GlobalAlloc, Layout, System},
    cell::Cell,
    sync::Arc,
};
struct Count;
thread_local! { static COUNT:Cell<Option<usize>>=const{Cell::new(None)}; }
unsafe impl GlobalAlloc for Count {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 {
        COUNT.with(|n| {
            if let Some(v) = n.get() {
                n.set(Some(v + 1))
            }
        });
        unsafe { System.alloc(l) }
    }
    unsafe fn dealloc(&self, p: *mut u8, l: Layout) {
        unsafe { System.dealloc(p, l) }
    }
    unsafe fn realloc(&self, p: *mut u8, l: Layout, n: usize) -> *mut u8 {
        COUNT.with(|c| {
            if let Some(v) = c.get() {
                c.set(Some(v + 1))
            }
        });
        unsafe { System.realloc(p, l, n) }
    }
}
#[global_allocator]
static ALLOC: Count = Count;
fn fixture() -> Value {
    // Existing bounded Source fixture, unpacked by the actual world codec.
    let raw = sop_world::unpack(include_bytes!("../../../tests/fixtures/signals.json.gz")).unwrap();
    assert!(raw.len() < 128 * 1024);
    serde_json::from_slice(&raw).unwrap()
}
fn setup(raw: Option<Value>) -> (Value, DriveGraph, DriveBatch, Arc<MapIndex>, Arc<Source>) {
    let f = fixture();
    let mut graph = DriveGraph::default();
    let batch = graph
        .add_batch(serde_json::from_value(f["roads"].clone()).unwrap())
        .unwrap();
    let index = Arc::new(MapIndex::decode(&serde_json::to_vec(&f["index"]).unwrap()).unwrap());
    let bytes = raw
        .map(|v| serde_json::to_vec(&v).unwrap())
        .unwrap_or_else(|| f["raw_json"].as_str().unwrap().as_bytes().to_vec());
    let source = Arc::new(Source::decode(index.clone(), &bytes, graph.budget()).unwrap());
    (f, graph, batch, index, source)
}
struct Reference {
    ready: bool,
    road: Option<bool>,
    height: f64,
}
impl Ground for Reference {
    fn ready(&self, _: f64, _: f64) -> bool {
        self.ready
    }
    fn height(&self, _: f64, _: f64) -> f64 {
        99.
    }
    fn each_level(&self, x: f64, y: f64, visit: &mut dyn FnMut(i32, f64)) {
        visit(1, self.height(x, y));
    }
    fn terrain_height(&self, _: f64, _: f64) -> f64 {
        self.height
    }
    fn road_at(&self, _: f64, _: f64) -> Option<bool> {
        self.road
    }
    fn solid(&self, _: f64, _: f64) -> bool {
        false
    }
}
fn view() -> View {
    View {
        eye: [0., 20., 0.],
        radius: 500.,
        now_ms: 0.,
    }
}
impl State {
    fn update(
        &mut self, graph: &DriveGraph, index: &Arc<MapIndex>, ground: &impl Ground,
        view: View, emit: &mut impl FnMut(&Placed),
    ) -> anyhow::Result<Status> {
        self.gather(graph, index, ground, view)?;
        self.draw(ground, 43200. + view.now_ms / 1000., |p| {
            emit(&p);
            Ok(())
        })?;
        Ok(self.status())
    }
}
#[test]
fn actual_source_surveyed_heads_use_offset_raw_geometry_not_ai_lane_and_forget_real_owners() {
    let (_, mut g, b, index, source) = setup(None);
    let mut s = State::new(source.clone(), &index, &g).unwrap();
    s.sync_graph(&g, 1).unwrap();
    assert!(!s.gathering_ready());
    assert!(s.against([-165.8,60.],0.,22.,43200.).is_err());
    let mut out = Vec::new();
    let ground = Reference {
        ready: true,
        road: None,
        height: 7.,
    };
    let status = s
        .update(&g, &index, &ground, view(), &mut |p| out.push(*p))
        .unwrap();
    assert_eq!(status.drawn, 3);
    assert_eq!(status.pending_road, 0);
    assert!(s.gathering_ready());
    assert!(s.against([-165.8,60.],0.,22.,43200.).is_ok());
    // Literal actual Signals.add + THREE.Object3D source probe on the existing
    // first-junction fixture, height provider7. Not a real-world height claim.
    let expected = [
        [-165.8, 60., 0.9768604473281002, -0.21387769038855806],
        [-186.8, 13., -0.984458134678637, 0.17561942109305337],
        [-185.4, 42.2, -0.9986705457246938, 0.0515474645539614],
    ];
    for (p, e) in out.iter().zip(expected) {
        assert_eq!(p.root[3], [e[0], 7., e[1], 1.]);
        assert!((p.root[0][0] - e[2]).abs() < 1e-14);
        assert!((p.root[0][2] - e[3]).abs() < 1e-14);
        assert!(!p.walk);
        assert!(p.key.render_key().unwrap() > 0);
        let edge = g
            .edges()
            .iter()
            .find(|e| e.serial().0 == p.key.edge)
            .unwrap();
        let c = source.catalogue().signal(&edge.raw().id).unwrap();
        assert_eq!(
            p.phase,
            source
                .catalogue()
                .light(c.junction, c.phase, 43200.)
                .unwrap()
        );
    }
    COUNT.with(|n| n.set(Some(0)));
    for i in 1..=4 {
        let mut v = view();
        v.now_ms = f64::from(i);
        s.update(&g, &index, &ground, v, &mut |_| {}).unwrap();
    }
    let allocs = COUNT.with(|n| n.replace(None)).unwrap();
    assert_eq!(allocs, 0);
    assert_eq!(s.status().gathers, 1, "source stationary gather cache");
    let weak = Arc::downgrade(&g.edges()[0]);
    let gone = g.release(b).unwrap();
    s.forget(&gone);
    s.sync_graph(&g, 2).unwrap();
    assert_eq!(
        s.update(&g, &index, &ground, view(), &mut |_| panic!(
            "forgotten head"
        ))
        .unwrap()
        .drawn,
        0
    );
    drop(gone);
    assert!(weak.upgrade().is_none(), "forgotten edge owner must retire");
    let _next = g
        .add_batch(serde_json::from_value(fixture()["roads"].clone()).unwrap())
        .unwrap();
    s.sync_graph(&g, 3).unwrap();
    assert!(!s.gathering_ready(),"new graph heads invalidate policy queries before presentation refresh");
    assert!(s.against([-165.8,60.],0.,22.,43200.).is_err());
    let mut again = Vec::new();
    s.update(&g, &index, &ground, view(), &mut |p| again.push(*p))
        .unwrap();
    assert_eq!(again.len(), 3);
    assert!(again.iter().all(|p| !out.iter().any(|old|old.pole==p.pole)));
    assert!(s.gathering_ready());
    assert!(
        again
            .iter()
            .all(|p| !out.iter().any(|old| old.key == p.key)),
        "new actual edge lifetimes need new keys"
    );
    assert!(State::new(source, &index, &DriveGraph::default()).is_err());
}
#[test]
fn missing_road_height_tunnel_and_ped_phase_are_explicit_and_resume_without_reroll() {
    let f = fixture();
    let mut raw: Value = serde_json::from_str(f["raw_json"].as_str().unwrap()).unwrap();
    let id = f["first_edge"].as_str().unwrap();
    raw["edges"][id].as_array_mut().unwrap().truncate(3); // Fault-injected unsurveyed fallback.
    let row = raw["walk"]
        .as_object()
        .unwrap()
        .values()
        .next()
        .unwrap()
        .clone();
    raw["walk"][id] = row;
    let (_, g, _, index, source) = setup(Some(raw));
    let mut s = State::new(source.clone(), &index, &g).unwrap();
    s.sync_graph(&g, 1).unwrap();
    let mut ground = Reference {
        ready: false,
        road: None,
        height: f64::NAN,
    };
    let a = s
        .update(&g, &index, &ground, view(), &mut |_| {
            panic!("unready ground")
        })
        .unwrap();
    assert_eq!(a.pending_road, 1);
    assert!(!s.gathering_ready());
    assert!(s.against([-165.8,60.],0.,22.,43200.).is_err());
    assert!(a.pending_height > 0);
    ground.ready = true;
    assert_eq!(
        s.update(&g, &index, &ground, view(), &mut |_| panic!(
            "nonfinite support"
        ))
        .unwrap()
        .drawn,
        0
    );
    ground.height = 7.;
    let mut out = Vec::new();
    let b = s
        .update(&g, &index, &ground, view(), &mut |p| out.push(*p))
        .unwrap();
    assert_eq!(b.pending_road, 1);
    assert!(!s.gathering_ready(),"visible pedestrian heads do not certify unresolved car-head roads");
    assert!(out.iter().any(|p| p.walk));
    assert!(
        !out.iter()
            .any(|p| !p.walk && p.key.edge == g.get(id).unwrap().serial().0)
    );
    for p in out.iter().filter(|p| p.walk) {
        let w = source.catalogue().walk(id).unwrap().heads[p.key.ordinal as usize];
        assert_eq!(
            p.phase,
            source
                .catalogue()
                .light(w.junction, w.phase, 43200.)
                .unwrap()
        );
    }
    ground.road = Some(false);
    out.clear();
    let c = s
        .update(&g, &index, &ground, view(), &mut |p| out.push(*p))
        .unwrap();
    assert_eq!(c.pending_road, 0);
    assert!(s.gathering_ready());
    assert!(
        out.iter()
            .any(|p| !p.walk && p.key.edge == g.get(id).unwrap().serial().0)
    );
    ground.height = f64::NAN;
    assert_eq!(
        s.update(&g, &index, &ground, view(), &mut |_| panic!(
            "cached nonfinite support"
        ))
        .unwrap()
        .drawn,
        0
    );
    ground.height = 7.;
    ground.ready = false;
    assert_eq!(
        s.update(&g, &index, &ground, view(), &mut |_| panic!(
            "retired support"
        ))
        .unwrap()
        .drawn,
        0
    );
    assert!(
        HeadKey {
            edge: u64::MAX,
            walk: false,
            ordinal: 0
        }
        .render_key()
        .is_err()
    );
    assert_ne!(
        HeadKey {
            edge: 1,
            walk: false,
            ordinal: 0
        }
        .render_key()
        .unwrap(),
        HeadKey {
            edge: 1,
            walk: true,
            ordinal: 0
        }
        .render_key()
        .unwrap()
    );
    // Actual edge marked tunnel must never create visual heads (logical source remains).
    let mut roads: Vec<RawStreetEdge> = serde_json::from_value(f["roads"].clone()).unwrap();
    for e in &mut roads {
        e.tunnel = true;
    }
    let mut tunnel = DriveGraph::with_budget(g.budget().clone());
    let _batch = tunnel.add_batch(roads).unwrap();
    let mut empty = State::new(source.clone(), &index, &tunnel).unwrap();
    empty.sync_graph(&tunnel, 1).unwrap();
    assert_eq!(empty.status().heads, 0);
    let mut roads: Vec<RawStreetEdge> = serde_json::from_value(f["roads"].clone()).unwrap();
    for e in &mut roads {
        e.bridge = true;
    }
    let mut bridge = DriveGraph::with_budget(g.budget().clone());
    let _batch = bridge.add_batch(roads).unwrap();
    let mut raised = State::new(source, &index, &bridge).unwrap();
    raised.sync_graph(&bridge, 1).unwrap();
    ground.ready = true;
    // At the approach the deck is within the climb limit above terrain.
    ground.height = 98.;
    let mut emitted = 0;
    raised
        .update(&bridge, &index, &ground, view(), &mut |p| {
            assert_eq!(p.root[3][1], 99.);
            emitted += 1;
        })
        .unwrap();
    assert!(emitted > 0);
}
