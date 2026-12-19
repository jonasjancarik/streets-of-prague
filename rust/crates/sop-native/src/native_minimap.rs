//! Source minimap cadence and bounded copied raw-road picture. No graph leases,
//! gameplay gate, file reads, actor inventions or per-frame allocation.
use crate::navigation::KnownRoads;
use anyhow::{Result, ensure};
use sop_core::network::DriveEdge;
use sop_render::minimap::{Frame, Layer, MAX_SEGMENTS, RADIUS, Segment};
use std::mem::size_of;
const MAX_ROADS: usize = 16_384;
const MAX_INPUTS: usize = 131_072;
const MAX_WORK: usize = 2_000_000;
const TABLE: usize = 65_536;
const TICK: f64 = 1. / 12.;
#[derive(Clone, Copy, Debug)]
pub struct Actor {
    pub x: f64,
    pub y: f64,
    pub h: f64,
}
#[derive(Clone, Copy)]
struct Tagged {
    segment: Segment,
    group: usize,
}
#[derive(Clone, Copy, Default, Debug, serde::Serialize)]
pub struct Status {
    pub ready: bool,
    pub visible: bool,
    pub revision: u64,
    pub looks: u64,
    pub rebuilds: u64,
    pub refusals: u64,
    pub known_tiles: usize,
    pub missing_tiles: usize,
    pub roads: usize,
    pub segments: usize,
    pub learnt: u64,
    pub target: Option<[f64; 2]>,
}
pub struct Builder<'a> {
    centre: [f64; 2],
    staging: &'a mut Vec<Tagged>,
    seen: &'a mut [u64],
    inputs: usize,
    work: usize,
    roads: usize,
}
impl Builder<'_> {
    fn charge(&mut self, n: usize) -> Result<()> {
        self.work = self
            .work
            .checked_add(n)
            .filter(|n| *n <= MAX_WORK)
            .ok_or_else(|| anyhow::anyhow!("minimap work budget"))?;
        Ok(())
    }
    fn slot(&mut self, serial: u64) -> Result<usize> {
        // Graph serials are nonzero. Fixed table cannot grow or retain a lease.
        ensure!(serial != 0, "invalid minimap graph serial");
        let mut i = (serial.wrapping_mul(11400714819323198485) >> 48) as usize;
        loop {
            self.charge(1)?;
            if self.seen[i] == 0 || self.seen[i] == serial {
                return Ok(i);
            }
            i = (i + 1) & (TABLE - 1);
        }
    }
    pub fn add(&mut self, edge: &DriveEdge) -> Result<()> {
        self.inputs += 1;
        ensure!(self.inputs <= MAX_INPUTS, "minimap receipt input budget");
        let serial = edge.serial().0;
        let slot = self.slot(serial)?;
        if self.seen[slot] == serial {
            return Ok(());
        }
        if let Some(twin) = edge.twin() {
            let i = self.slot(twin.0)?;
            if self.seen[i] == twin.0 {
                return Ok(());
            }
        }
        ensure!(self.roads < MAX_ROADS, "minimap unique road budget");
        let raw = edge.raw();
        let group = match raw.hw.as_str() {
                "motorway" | "trunk" | "primary" | "motorway_link" | "trunk_link" | "primary_link" => 2,
                "secondary" | "tertiary" | "secondary_link" | "tertiary_link" => 1,
                _ => 0,
        };
        let segments = raw.pts.len().saturating_sub(1);
        self.charge(raw.pts.len() + segments)?;
        ensure!(
            segments <= MAX_SEGMENTS - self.staging.len(),
            "minimap segment budget"
        );
        // Exact source raw().pts, never the offset driving lane path.
        for pair in raw.pts.windows(2) {
            let local = |p: [f64; 2]| -> Result<[f32; 2]> {
                let v = [
                    (p[0] - self.centre[0]) as f32,
                    (p[1] - self.centre[1]) as f32,
                ];
                ensure!(
                    v.iter().all(|x| x.is_finite() && x.abs() <= 16_777_216.),
                    "minimap street coordinate budget"
                );
                Ok(v)
            };
            self.staging.push(Tagged {
                segment: Segment {
                    a: local(pair[0])?,
                    b: local(pair[1])?,
                },
                group,
            });
        }
        self.seen[slot] = serial;
        self.roads += 1;
        Ok(())
    }
}
/// Last picture accepted by this renderer. A new GPU starts empty. A
/// resized surface needs a new projection even between Source looks.
#[cfg(not(target_arch="wasm32"))]
#[derive(Default)]
pub struct Publication(Option<(u64, u64, u32, u32, bool)>);

#[cfg(not(target_arch="wasm32"))]
impl Publication {
    pub fn update(&mut self, map: &State, extent: [u32; 2], show: bool,
        publish: impl FnOnce(Option<Frame>) -> Result<()>) -> Result<()> {
        let frame = show.then(||map.frame(extent[0],extent[1])).flatten();
        let next = frame.map(|f|(map.status.revision, map.status.looks, f.width, f.height, f.touch));
        if next != self.0 {
            publish(frame)?;
            self.0 = next;
        }
        Ok(())
    }
}

pub struct State {
    segments: Vec<Segment>,
    staging: Vec<Tagged>,
    seen: Vec<u64>,
    ends: [u32; 3],
    centre: Option<[f64; 2]>,
    actor: Option<Actor>,
    goal: Option<[f32; 2]>,
    #[cfg(not(target_arch="wasm32"))]
    pub dots:Vec<sop_render::minimap::Dot>,
    #[cfg(not(target_arch="wasm32"))]
    pub job:bool,
    #[cfg(not(target_arch="wasm32"))]
    route: Option<(u64, f64)>,
    clock: f64,
    wait: f64,
    built_at: f64,
    dpr: f32,
    pub touch: bool,
    magnification: f32,
    status: Status,
}
impl State {
    pub fn new() -> Result<Self> {
        fn reserved<T>(n: usize) -> Result<Vec<T>> {
            let mut v = Vec::new();
            v.try_reserve_exact(n)?;
            Ok(v)
        }
        let mut seen = reserved(TABLE)?;
        seen.resize(TABLE, 0);
        Ok(Self {
            segments: reserved(MAX_SEGMENTS)?,
            staging: reserved(MAX_SEGMENTS)?,
            seen,
            ends: [0; 3],
            centre: None,
            actor: None,
            goal: None,
            #[cfg(not(target_arch="wasm32"))]
            dots:reserved(sop_render::minimap::MAX_DOTS)?,
            #[cfg(not(target_arch="wasm32"))]
            job:false,
            #[cfg(not(target_arch="wasm32"))]
            route:None,
            clock: 0.,
            wait: 0.,
            built_at: f64::NEG_INFINITY,
            dpr: 1.,
            touch: false,
            magnification: 1.,
            status: Status::default(),
        })
    }
    pub fn reset_scene(&mut self) {
        self.centre = None;
        self.actor = None;
        self.goal = None;
        #[cfg(not(target_arch="wasm32"))]
        self.clear_marks();
        self.segments.clear();
        self.ends = [0; 3];
        self.wait = 0.;
        self.clock = 0.;
        self.built_at = f64::NEG_INFINITY;
        // Only publication identity and lifetime counters span scenes.
        self.status = Status {
            revision: self.status.revision.checked_add(1).expect("minimap revision exhausted"),
            looks: self.status.looks,
            rebuilds: self.status.rebuilds,
            refusals: self.status.refusals,
            ..Status::default()
        };
    }
    /// Query runs only on a source road-picture rebuild. Failed preparation
    /// retains the old picture and never certifies missing receipts as empty.
    #[allow(dead_code, reason = "target-free adapter retained for existing CPU carriers")]
    pub fn update(
        &mut self,
        dt: f64,
        show: bool,
        actor: Actor,
        count: u64,
        dpr: f32,
        query: impl FnOnce([f64; 2], f64, &mut Builder<'_>) -> Result<KnownRoads>,
    ) -> Result<bool> {
        self.update_with_target(dt, show, actor, count, dpr, None, query)
    }
    /// Actual runtime step.at only; no plan/demand/navigation fallback. Goal
    /// sampling shares the existing look cadence and never rebuilds streets.
    #[allow(clippy::too_many_arguments)]
    pub fn update_with_target(
        &mut self,
        dt: f64,
        show: bool,
        actor: Actor,
        count: u64,
        dpr: f32,
        target: Option<[f64; 2]>,
        query: impl FnOnce([f64; 2], f64, &mut Builder<'_>) -> Result<KnownRoads>,
    ) -> Result<bool> {
        self.status.visible = show;
        if !show {
            return Ok(false);
        }
        ensure!(
            dt.is_finite()
                && dt >= 0.
                && dpr.is_finite()
                && dpr >= 0.5
                && (dpr * 0.5 * sop_render::minimap::MASK_SIZE as f32).is_finite()
                && [actor.x, actor.y, actor.h].iter().all(|x| x.is_finite()),
            "invalid minimap frame"
        );
        let goal = target.map(|p| [p[0] - actor.x, p[1] - actor.y]);
        ensure!(
            goal.is_none_or(|p| p
                .into_iter()
                .all(|v| v.is_finite() && v.abs() <= 16_777_216.)),
            "invalid minimap target"
        );
        self.clock += dt;
        self.wait -= dt;
        if self.wait > 0. {
            return Ok(false);
        }
        self.wait = TICK;
        // Source caps canvas pixels, while CSS still occupies 150 logical pixels.
        let magnification = (dpr * 0.5).max(1.);
        let dpr = dpr.min(2.);
        let resized = self.dpr != dpr;
        let far = self.centre.is_none_or(|c| {
            !((actor.x - c[0]).abs() < RADIUS * 0.45 && (actor.y - c[1]).abs() < RADIUS * 0.45)
        });
        if far || resized || (count != self.status.learnt && self.clock - self.built_at > 2.) {
            self.staging.clear();
            self.seen.fill(0);
            let mut builder = Builder {
                centre: [actor.x, actor.y],
                staging: &mut self.staging,
                seen: &mut self.seen,
                inputs: 0,
                work: TABLE,
                roads: 0,
            };
            let result =
                query([actor.x, actor.y], RADIUS * 3. * 0.75, &mut builder).and_then(|coverage| {
                    builder.charge(builder.staging.len() * 3)?;
                    Ok(coverage)
                });
            let roads = builder.roads;
            match result {
                Ok(coverage) if coverage.known_tiles > 0 => {
                    // Same stable three width groups; no sorting scratch.
                    self.segments.clear();
                    for group in 0..3 {
                        for item in &self.staging {
                            if item.group == group {
                                self.segments.push(item.segment);
                            }
                        }
                        self.ends[group] = self.segments.len() as u32;
                    }
                    self.centre = Some([actor.x, actor.y]);
                    self.built_at = self.clock;
                    self.status.learnt = count;
                    self.status.ready = true;
                    self.status.known_tiles = coverage.known_tiles;
                    self.status.missing_tiles = coverage.missing_tiles;
                    self.status.roads = roads;
                    self.status.segments = self.segments.len();
                    self.status.rebuilds += 1;
                    self.status.revision = self
                        .status
                        .revision
                        .checked_add(1)
                        .expect("minimap revision exhausted");
                }
                Ok(coverage) => {
                    // No receipts is not an empty road picture. Keep the
                    // entire previous look, including its projection and
                    // coverage. With no picture yet, report what's missing.
                    if !self.status.ready {
                        self.status.missing_tiles = coverage.missing_tiles;
                    }
                    return Ok(false);
                }
                Err(error) => {
                    self.status.refusals += 1;
                    return Err(error);
                }
            }
        }
        // A refused graph read cannot move the arrow or goal while
        // retaining the previous look's route station and police markers.
        #[cfg(not(target_arch="wasm32"))]
        self.clear_marks();
        self.dpr = dpr;
        self.magnification = magnification;
        self.actor = Some(actor);
        self.goal = goal.map(|p| [p[0] as f32, p[1] as f32]);
        self.status.target = target;
        self.status.looks += 1;
        Ok(true)
    }
    pub fn layer(&self) -> Option<Layer<'_>> {
        self.status.ready.then_some(Layer {
            revision: self.status.revision,
            segments: &self.segments,
            ends: self.ends,
        })
    }
    pub fn frame(&self, width: u32, height: u32) -> Option<Frame> {
        if !self.status.visible || !self.status.ready {
            return None;
        }
        let c = self.centre?;
        let a = self.actor?;
        Some(Frame {
            width,
            height,
            dpr: self.dpr,
            touch: self.touch,
            magnification: self.magnification,
            offset: [(a.x - c[0]) as f32, (a.y - c[1]) as f32],
            heading: a.h as f32,
            goal: self.goal,
        })
    }
    #[cfg(not(target_arch="wasm32"))]
    fn clear_marks(&mut self) {
        self.dots.clear();
        self.job = false;
        self.route = None;
    }

    /// Called only on the same 12 Hz look as the actor and goal. Source
    /// draws actual police cars first, then a job obscured by a custom route.
    #[cfg(not(target_arch="wasm32"))]
    pub fn sample_dots(&mut self,cars:impl IntoIterator<Item=[f64;2]>,mission:Option<[f64;2]>,job:bool)->Result<()> {
        let Some(me) = self.actor else { return Ok(()) };
        let secondary = mission.filter(|_| self.goal.is_some() && !job);
        // minimap.ts tests the projected canvas pixels, not a symmetric
        // world-space radius. The two edges can round differently at ±5.
        let size = f64::from((sop_render::minimap::SIZE * self.dpr).round());
        let scale = size / (2. * RADIUS);
        let visible = -5.0..=size + 5.;
        // The exclusive borrow lets us stage in the existing bounded buffer.
        self.dots.clear();
        let result: Result<()> = cars.into_iter().map(|p| (p, false))
            .chain(secondary.map(|p| (p, true)))
            .try_for_each(|([x, y], green)| {
                let (dx, dy) = (x - me.x, y - me.y);
                ensure!(dx.is_finite() && dy.is_finite(), "invalid minimap dot");
                let px = dx * scale + size * 0.5;
                let py = -dy * scale + size * 0.5;
                if !visible.contains(&px) || !visible.contains(&py) { return Ok(()); }
                ensure!(self.dots.len() < sop_render::minimap::MAX_DOTS, "minimap city dot limit");
                self.dots.push(sop_render::minimap::Dot::new([dx as f32, dy as f32], green));
                Ok(())
            });
        if let Err(error) = result {
            // Publication still runs on error. Unlike a refused road read,
            // the actor and possibly the street mask have already changed.
            // Withdraw this look, keeping the mask for the next 12 Hz sample.
            self.clear_marks();
            self.actor = None;
            self.goal = None;
            self.status.target = None;
            self.status.refusals += 1;
            return Err(error);
        }
        self.job = job;
        Ok(())
    }
    #[cfg(not(target_arch="wasm32"))]
    pub fn sample_route(&mut self, plan: u64, station: f64, drawn: bool) {
        self.route = drawn.then_some((plan, station));
    }
    #[cfg(not(target_arch="wasm32"))]
    pub fn route_station(&self, plan: u64) -> Option<f64> {
        self.route.filter(|(p,_)|*p==plan).map(|(_,s)|s)
    }
    pub fn sampled_actor(&self)->Option<Actor>{self.actor}
    pub fn status(&self) -> Status {
        self.status
    }
    pub fn retained_bytes(&self) -> usize {
        #[cfg(not(target_arch="wasm32"))]
        let marks=self.dots.capacity()*size_of::<sop_render::minimap::Dot>();
        #[cfg(target_arch="wasm32")]
        let marks=0;
        size_of::<Self>()+marks
            + self.segments.capacity() * size_of::<Segment>()
            + self.staging.capacity() * size_of::<Tagged>()
            + self.seen.capacity() * size_of::<u64>()
    }
}

#[cfg(all(test,not(target_arch="wasm32")))]
mod tests {
    use super::*;
    #[test]
    fn route_progress_uses_the_same_look_as_the_actor_and_replays_on_gpu_recovery() {
        let mut map=State::new().unwrap();
        let actor=Actor{x:100.,y:100.,h:0.};
        let roads=|_p,_r,_b:&mut Builder<'_>|Ok(KnownRoads{known_tiles:1,missing_tiles:0});
        let mut gpu=Publication::default();
        let mut uploads=0;
        for i in 0..120 {
            if map.update(1./120.,true,actor,1,1.,roads).unwrap() {
                map.sample_route(2, f64::from(i), true);
            }
            gpu.update(&map,[960,640],true,|f|{
                assert!(f.is_some());
                assert_eq!(map.route_station(2),Some(f64::from(i)));
                uploads+=1;
                Ok(())
            }).unwrap();
        }
        assert_eq!(uploads,map.status.looks);
        assert!(uploads < 15);
        let looks=map.status.looks;
        let mut changes=Vec::new();
        for touch in [true,true,false] {
            map.touch=touch;
            gpu.update(&map,[960,640],true,|f|{
                changes.push(f.unwrap().touch);
                Ok(())
            }).unwrap();
        }
        assert_eq!(changes,[true,false]);
        assert_eq!(map.status.looks,looks);
        assert_eq!(map.route_station(3),None);
        assert!(gpu.update(&map,[1200,900],true,|_|anyhow::bail!("device lost")).is_err());
        for stamp in [&mut gpu,&mut Publication::default()] {
            let mut shown=Vec::new();
            for show in [true,true,false,false,true] {
                stamp.update(&map,[1200,900],show,|f|{shown.push(f.is_some());Ok(())}).unwrap();
            }
            assert_eq!(shown,[true,false,true]);
        }
        map.reset_scene();
        assert_eq!(map.route_station(2),None);
    }
    #[test]
    fn publication_retries_rejections_and_deduplicates_only_accepted_frames() {
        let mut map = State::new().unwrap();
        let mut publication = Publication::default();
        let actor = Actor { x: 0., y: 0., h: 0. };
        let roads = |_, _, _: &mut Builder<'_>| Ok(KnownRoads { known_tiles: 1, missing_tiles: 0 });
        let size = [960, 640];
        let larger = [1200, 900];
        let reject = |_: Option<Frame>| -> Result<()> { anyhow::bail!("upload unavailable") };
        let duplicate = |_: Option<Frame>| -> Result<()> { panic!("already accepted") };
        map.update_with_target(0., true, actor, 1, 1., Some([10., 0.]), roads).unwrap();
        assert!(publication.update(&map, size, true, reject).is_err());
        let mut accepted = Vec::new();
        let mut accept = |frame: Option<Frame>| -> Result<()> {
            accepted.push(frame.map(|f| (f.width, f.goal)));
            Ok(())
        };
        publication.update(&map, size, true, &mut accept).unwrap();
        publication.update(&map, size, true, duplicate).unwrap();

        // The renderer returns errors before changing its frame. A failed
        // withdrawal therefore leaves the same visible key accepted.
        assert!(publication.update(&map, size, false, reject).is_err());
        publication.update(&map, size, true, duplicate).unwrap();
        publication.update(&map, size, false, &mut accept).unwrap();
        publication.update(&map, size, true, &mut accept).unwrap();

        assert!(publication.update(&map, larger, true, reject).is_err());
        publication.update(&map, size, true, duplicate).unwrap();
        publication.update(&map, larger, true, &mut accept).unwrap();
        map.reset_scene();
        map.update_with_target(0., true, actor, 1, 1., Some([20., 0.]), roads).unwrap();
        assert!(publication.update(&map, larger, true, reject).is_err());
        publication.update(&map, larger, true, &mut accept).unwrap();
        publication.update(&map, larger, true, duplicate).unwrap();
        assert_eq!(accepted, [
            Some((960, Some([10., 0.]))), None, Some((960, Some([10., 0.]))),
            Some((1200, Some([10., 0.]))), Some((1200, Some([20., 0.]))),
        ]);
    }

    #[test]
    fn builder_refusals_never_publish_staged_roads_and_retry_at_the_same_centre() {
        let mut graph = sop_core::network::DriveGraph::default();
        let road = |id: &str, y: f64| -> sop_core::network::RawStreetEdge {
            serde_json::from_value(serde_json::json!({
                "id":id, "u":format!("{id}a"), "v":format!("{id}b"),
                "hw":"primary", "width":6, "pts":[[0.,y],[10.,y]]
            })).unwrap()
        };
        let old = graph.add_batch(vec![road("old", 1.)]).unwrap();
        let mut map = State::new().unwrap();
        let bytes = map.retained_bytes();
        let actor = Actor { x: 0., y: 0., h: 0. };
        let coverage = KnownRoads { known_tiles: 1, missing_tiles: 0 };
        map.update(0., true, actor, graph.count(), 1., |_, _, b| {
            b.add(&old.edges()[0])?;
            Ok(coverage)
        }).unwrap();
        let initial = map.status();
        let mut publication = Publication::default();
        let size = [960, 640];
        publication.update(&map, size, true, |_| Ok(())).unwrap();
        let new = graph.add_batch(vec![road("new", 2.)]).unwrap();
        for (inputs, reason) in [(true, "minimap receipt input budget"), (false, "minimap work budget")] {
            let dt = if inputs { 3. } else { TICK };
            let error = map.update(dt, true, actor, graph.count(), 1., |_, _, b| {
                b.add(&new.edges()[0])?;
                if inputs {
                    // Duplicate receipts still consume the bounded input count.
                    for _ in 1..MAX_INPUTS { b.add(&new.edges()[0])?; }
                    b.add(&old.edges()[0])?;
                } else {
                    // Exhaust the remaining work via the real charge path.
                    // The final three width-group passes must still be paid.
                    b.charge(MAX_WORK - b.work)?;
                }
                Ok(coverage)
            }).unwrap_err();
            assert_eq!(error.to_string(), reason);
            assert_eq!(map.status().revision, initial.revision);
            assert_eq!(map.status().looks, initial.looks);
            assert_eq!(map.status().learnt, initial.learnt);
            let layer = map.layer().unwrap();
            assert_eq!(layer.ends, [0, 0, 1]);
            assert_eq!(layer.segments[0].a, [0., 1.]);
            publication.update(&map, size, true, |_| panic!("partial roads")).unwrap();
        }
        assert!(map.update(TICK, true, actor, graph.count(), 1., |centre, _, b| {
            assert_eq!(centre, [0., 0.]);
            b.add(&old.edges()[0])?;
            b.add(&new.edges()[0])?;
            Ok(coverage)
        }).unwrap());
        assert_eq!(map.status().refusals, 2);
        assert_eq!(map.status().revision, initial.revision + 1);
        assert_eq!(map.status().learnt, graph.count());
        let layer = map.layer().unwrap();
        assert_eq!(layer.ends, [0, 0, 2]);
        assert_eq!(layer.segments[0].a, [0., 1.]);
        assert_eq!(layer.segments[1].a, [0., 2.]);
        let mut uploads = 0;
        for _ in 0..2 {
            publication.update(&map, size, true, |_| { uploads += 1; Ok(()) }).unwrap();
        }
        assert_eq!(uploads, 1);
        assert_eq!(map.retained_bytes(), bytes);
    }

    #[test]
    fn learned_roads_retry_after_two_visible_seconds_and_publish_once() {
        let edge = |id: &str, hw: &str, y: f64, reverse: bool| -> sop_core::network::RawStreetEdge {
            let (x, end) = if reverse { (10., 0.) } else { (0., 10.) };
            serde_json::from_value(serde_json::json!({
                "id":id, "u":format!("{x}-{y}"), "v":format!("{end}-{y}"),
                "hw":hw, "width":6, "pts":[[x,y],[end,y]]
            })).unwrap()
        };
        let mut graph = sop_core::network::DriveGraph::default();
        let initial = graph.add_batch(vec![
            edge("wide", "primary_link", 6., false),
            edge("thin", "residential", 2., false),
            edge("mid", "secondary", 4., false),
        ]).unwrap();
        let mut map = State::new().unwrap();
        let bytes = map.retained_bytes();
        let actor = Actor { x: 0., y: 0., h: 0. };
        let goal = Some([80., 0.]);
        let old_count = graph.count();
        assert!(map.update_with_target(0., true, actor, old_count, 1., goal, |_, _, b| {
            for e in initial.edges() { b.add(e)?; }
            Ok(KnownRoads { known_tiles: 1, missing_tiles: 1 })
        }).unwrap());
        let next = graph.add_batch(vec![
            edge("reverse", "primary_link", 6., true),
            edge("mid2", "tertiary_link", 3., false),
            edge("thin2", "service", 1., false),
            edge("wide2", "trunk", 5., false),
        ]).unwrap();
        assert_eq!(next.edges()[0].twin(), Some(initial.edges()[0].serial()));
        let count = graph.count();
        let no_query = |_, _, _: &mut Builder<'_>| -> Result<KnownRoads> { panic!("premature rebuild") };
        assert!(!map.update_with_target(90., false, actor, count, 1., None, no_query).unwrap());
        // Exactly two visible seconds allows a new look but not a rebuild.
        assert!(map.update_with_target(2., true, actor, count, 1., goal, no_query).unwrap());
        assert_eq!(map.status().learnt, old_count);
        map.sample_dots([[4., 5.]], None, false).unwrap();
        map.sample_route(3, 10., true);
        let mut publication = Publication::default();
        let extent = [960, 640];
        let before = map.frame(960, 640).unwrap();
        publication.update(&map, extent, true, |frame| {
            assert_eq!(frame, Some(before));
            Ok(())
        }).unwrap();

        let moved = Actor { x: 1., ..actor };
        let half = 1. / 24.;
        assert!(!map.update_with_target(half, true, moved, count, 1., None, no_query).unwrap());
        assert!(map.update_with_target(half, true, moved, count, 1., None, |_, _, b| {
            b.add(&next.edges()[0])?;
            anyhow::bail!("receipt unavailable")
        }).is_err());
        assert_eq!(map.frame(960, 640), Some(before));
        assert_eq!(map.layer().unwrap().segments[2].a, [0., 6.]);
        assert_eq!(map.status().missing_tiles, 1);
        assert_eq!(map.status().learnt, old_count);
        assert_eq!(map.route_station(3), Some(10.));
        assert_eq!(map.dots[0].offset, [4., 5.]);
        assert!(!map.update_with_target(half, true, moved, count, 1., None, no_query).unwrap());
        publication.update(&map, extent, true, |_| panic!("refusal published")).unwrap();

        // The reverse edge arrives first this time. Keep that raw direction
        // once and preserve encounter order within each Source width group.
        assert!(map.update_with_target(half, true, moved, count, 1., None, |centre, _, b| {
            assert_eq!(centre, [1., 0.]);
            for e in next.edges().iter().chain(initial.edges()) {
                b.add(e)?;
                b.add(e)?;
            }
            Ok(KnownRoads { known_tiles: 2, missing_tiles: 0 })
        }).unwrap());
        let s = map.status();
        assert_eq!((s.looks, s.rebuilds, s.refusals), (3, 2, 1));
        assert_eq!((s.learnt, s.known_tiles, s.missing_tiles), (count, 2, 0));
        assert_eq!((s.roads, s.segments), (6, 6));
        let layer = map.layer().unwrap();
        assert_eq!(layer.ends, [2, 4, 6]);
        for (segment, y) in layer.segments.iter().zip([1., 2., 3., 4., 6., 5.]) {
            assert_eq!(segment.a[1], y);
        }
        assert_eq!((layer.segments[4].a, layer.segments[4].b), ([9., 6.], [-1., 6.]));
        assert!(map.dots.is_empty() && map.route_station(3).is_none());
        let mut uploads = 0;
        for _ in 0..2 {
            publication.update(&map, extent, true, |frame| {
                uploads += 1;
                assert_eq!(frame.unwrap().goal, None);
                Ok(())
            }).unwrap();
        }
        assert_eq!(uploads, 1);
        assert_eq!(map.retained_bytes(), bytes);
    }

    #[test]
    fn recenter_threshold_is_per_axis_and_waits_for_the_next_look() {
        let mut map = State::new().unwrap();
        let roads = |_, _, _: &mut Builder<'_>| Ok(KnownRoads { known_tiles: 1, missing_tiles: 0 });
        let no_query = |_, _, _: &mut Builder<'_>| -> Result<KnownRoads> { panic!("early recenter") };
        for [x, y] in [[252., 0.], [-252., 0.], [0., 252.], [0., -252.]] {
            map.reset_scene();
            let origin = Actor { x: 0., y: 0., h: 0. };
            let goal = Some([x, y]);
            assert!(map.update_with_target(0., true, origin, 1, 1., goal, roads).unwrap());
            let revision = map.status().revision;
            let inside = Actor { x: 251.99, y: -251.99, h: 0. };
            assert!(map.update_with_target(1. / 12., true, inside, 1, 1., goal, no_query).unwrap());
            let edge = Actor { x, y, h: 0. };
            assert!(!map.update_with_target(1. / 24., true, edge, 1, 1., None, no_query).unwrap());
            assert!(!map.update_with_target(60., false, edge, 1, 1., None, no_query).unwrap());
            assert!(!map.update_with_target(0., true, edge, 1, 1., None, no_query).unwrap());
            assert_eq!(map.status().target, goal);
            assert!(map.update_with_target(1. / 24., true, edge, 1, 1., None, |centre, _, _| {
                assert_eq!(centre, [x, y]);
                Ok(KnownRoads { known_tiles: 1, missing_tiles: 0 })
            }).unwrap());
            assert_eq!(map.status().revision, revision + 1);
            let frame = map.frame(960, 640).unwrap();
            assert_eq!((frame.offset, frame.goal), ([0., 0.], None));
        }
    }

    #[test]
    fn reset_retires_road_statistics_even_when_the_new_graph_has_the_same_count() {
        let mut graph = sop_core::network::DriveGraph::default();
        let edge = |id: &str, y: f64| -> sop_core::network::RawStreetEdge {
            serde_json::from_value(serde_json::json!({
                "id":id, "u":"a", "v":"b", "hw":"residential", "width":6,
                "pts":[[0.,y],[10.,y]]
            })).unwrap()
        };
        let old = graph.add_batch(vec![edge("old", 2.)]).unwrap();
        let mut map = State::new().unwrap();
        let actor = Actor { x: 0., y: 0., h: 0. };
        let count = graph.count();
        let known = KnownRoads { known_tiles: 1, missing_tiles: 2 };
        assert!(map.update_with_target(0., true, actor, count, 1., Some([5., 2.]), |_, _, b| {
            b.add(&old.edges()[0])?;
            Ok(known)
        }).unwrap());
        assert!(map.update(TICK, true, actor, count, 2., |_, _, _| anyhow::bail!("refused")).is_err());
        let before = map.status();
        assert_eq!((before.known_tiles, before.missing_tiles, before.roads, before.segments, before.learnt),
            (1, 2, 1, 1, count));
        map.reset_scene();
        let reset = map.status();
        assert_eq!(reset.revision, before.revision + 1);
        assert_eq!((reset.looks, reset.rebuilds, reset.refusals), (1, 1, 1));
        assert!(!reset.visible && !reset.ready && reset.target.is_none());
        let check_empty = |map: &State, missing: usize| {
            let s = map.status();
            assert_eq!(s.revision, reset.revision);
            assert_eq!((s.known_tiles, s.missing_tiles, s.roads, s.segments, s.learnt),
                (0, missing, 0, 0, 0));
            assert!(!s.ready && map.layer().is_none() && map.frame(960, 640).is_none());
        };
        check_empty(&map, 0);
        assert!(map.update(0., true, actor, count, 1., |_, _, _| anyhow::bail!("loading")).is_err());
        check_empty(&map, 0);
        assert!(!map.update_with_target(TICK, true, actor, count, 1., Some([5., 8.]), |_, _, _|
            Ok(KnownRoads { known_tiles: 0, missing_tiles: 3 })).unwrap());
        check_empty(&map, 3);
        assert!(map.sampled_actor().is_none() && map.status().target.is_none());
        assert_eq!(map.status().looks, reset.looks);

        let mut replacement = sop_core::network::DriveGraph::default();
        let new = replacement.add_batch(vec![edge("new", 8.)]).unwrap();
        assert_eq!(replacement.count(), count);
        assert!(map.update(TICK, true, actor, count, 1., |_, _, b| {
            b.add(&new.edges()[0])?;
            Ok(known)
        }).unwrap());
        let after = map.status();
        assert_eq!(after.revision, reset.revision + 1);
        assert_eq!((after.rebuilds, after.refusals, after.learnt), (2, 2, count));
        assert_eq!(map.layer().unwrap().segments[0].a, [0., 8.]);
    }

    #[test]
    fn hidden_map_withdraws_once_and_reopens_before_next_look() {
        let mut map = State::new().unwrap();
        let mut gpu = Publication::default();
        let actor = Actor { x: 1., y: 2., h: 3. };
        let mut published = Vec::new();
        for (dt, show) in [(0., true), (15., false), (2., false), (0., true)] {
            map.update(dt, show, actor, 1, 1., |_, _, _| {
                Ok(KnownRoads { known_tiles: 1, missing_tiles: 0 })
            }).unwrap();
            assert_eq!(map.frame(960, 640).is_some(), show);
            gpu.update(&map, [960, 640], show, |frame| {
                published.push(frame.is_some());
                Ok(())
            }).unwrap();
        }
        assert_eq!(published, [true, false, true]);
        assert_eq!(map.status.looks, 1);
        assert_eq!(map.clock, 0.);
    }
    #[test]
    fn unknown_recentre_keeps_one_complete_look_across_hide_and_reopen() {
        let mut map = State::new().unwrap();
        let mut publication = Publication::default();
        let mut uploads = Vec::new();
        let mut publish = |map: &State, show| {
            publication.update(map, [960, 640], show, |frame| {
                uploads.push(frame);
                Ok(())
            }).unwrap();
        };
        let known = |_, _, _: &mut Builder<'_>| Ok(KnownRoads { known_tiles: 2, missing_tiles: 1 });
        let unknown = |_, _, _: &mut Builder<'_>| Ok(KnownRoads { known_tiles: 0, missing_tiles: 4 });
        let actor = Actor { x: 0., y: 0., h: 0. };
        let next = Actor { x: 300., y: 0., h: 1. };
        let goal = Some([70., 0.]);
        assert!(map.update_with_target(0., true, actor, 5, 1., goal, known).unwrap());
        map.sample_dots([[10., 0.]], goal, true).unwrap();
        map.sample_route(3, 25., true);
        let before = map.status();
        let old = map.frame(960, 640).unwrap();
        publish(&map, true);

        // Each move alone requires a new mask. Neither can submit fresh
        // marks or a new scale against a mask prepared for the old actor.
        for (pose, scale) in [(next, 1.), (actor, 2.)] {
            assert!(!map.update(TICK, true, pose, 5, scale, unknown).unwrap());
            assert_eq!(map.frame(960, 640), Some(old));
            assert_eq!(map.sampled_actor().unwrap().x, actor.x);
            assert_eq!(map.status().target, goal);
            assert_eq!(map.route_station(3), Some(25.));
            assert!(map.job);
            assert_eq!(map.dots[0].offset, [10., 0.]);
            assert_eq!(map.status().looks, before.looks);
            assert_eq!(map.status().revision, before.revision);
            assert_eq!((map.status().known_tiles, map.status().missing_tiles), (2, 1));
            publish(&map, true);
        }
        assert!(!map.update(10., false, next, 5, 2., |_, _, _| panic!("hidden")).unwrap());
        publish(&map, false);
        assert!(!map.update(0., true, next, 5, 2., |_, _, _| panic!("between looks")).unwrap());
        publish(&map, true);

        assert!(map.update(TICK, true, next, 5, 2., known).unwrap());
        map.sample_dots([[305., 0.]], None, false).unwrap();
        map.sample_route(3, 32., true);
        let fresh = map.frame(960, 640).unwrap();
        assert_eq!((fresh.dpr, fresh.heading, fresh.goal), (2., 1., None));
        assert_eq!(map.status().revision, before.revision + 1);
        assert_eq!(map.status().looks, before.looks + 1);
        assert_eq!(map.dots[0].offset, [5., 0.]);
        assert!(!map.job);
        assert_eq!(map.route_station(3), Some(32.));
        publish(&map, true);
        assert_eq!(uploads, [Some(old), None, Some(old), Some(fresh)]);
    }

    #[test]
    fn failed_recentre_retains_the_sample_and_scale_only_changes_reuse_the_mask() {
        let mut map=State::new().unwrap();
        let mut actor=Actor{x:0.,y:0.,h:0.};
        let roads=|_p,_r,_b:&mut Builder<'_>|Ok(KnownRoads{known_tiles:1,missing_tiles:0});
        map.update_with_target(0.,true,actor,1,1.,Some([90.,0.]),roads).unwrap();
        map.sample_route(7,12.,true);
        map.sample_dots([[30.,0.]],None,false).unwrap();
        let before=map.frame(1600,900);
        actor.x=300.;
        assert!(map.update_with_target(0.1,true,actor,1,3.,None,|_,_,_|anyhow::bail!("missing")).is_err());
        assert_eq!(map.frame(1600,900),before);
        assert_eq!(map.status.looks,1);
        assert_eq!(map.status.target,Some([90.,0.]));
        assert_eq!(map.route_station(7),Some(12.));
        assert_eq!(map.dots[0].offset,[30.,0.]);
        assert!(map.update(0.1,true,actor,1,3.,roads).unwrap());
        assert!(map.update(0.1,true,actor,1,4.,|_,_,_|panic!("backing already at 2x")).unwrap());
        let shown=map.frame(1600,900).unwrap();
        assert_eq!((shown.dpr,shown.magnification),(2.,2.));
        assert_eq!(map.status.rebuilds,2);
    }
    #[test]
    fn rejected_dots_withdraw_the_whole_look_until_a_complete_sample() {
        let mut map = State::new().unwrap();
        let retained = map.retained_bytes();
        let roads = |_, _, _: &mut Builder<'_>| Ok(KnownRoads { known_tiles: 1, missing_tiles: 0 });
        let mut actor = Actor { x: 0., y: 0., h: 0. };
        let goal = Some([310., 0.]);
        let mut publication = Publication::default();
        let extent = [960, 640];
        map.update_with_target(0., true, actor, 1, 1., goal, roads).unwrap();
        map.sample_dots([[1., 0.]], goal, true).unwrap();
        map.sample_route(7, 42., true);
        let mut shown = Vec::new();
        publication.update(&map, extent, true, |frame| { shown.push(frame.is_some()); Ok(()) }).unwrap();

        actor.x = 300.;
        assert!(map.update_with_target(TICK, true, actor, 1, 1., goal, roads).unwrap());
        assert!(map.sample_dots([[302., 0.], [f64::NAN, 0.]], goal, true).is_err());
        assert!(map.dots.is_empty() && !map.job);
        assert!(map.sampled_actor().is_none() && map.status().target.is_none());
        assert_eq!(map.route_station(7), None);
        publication.update(&map, extent, true, |frame| { shown.push(frame.is_some()); Ok(()) }).unwrap();
        assert_eq!(shown, [true, false]);

        // A bad secondary or the last dot exceeding capacity must also
        // reject all preceding police dots, even after a successful recenter.
        for overflow in [false, true] {
            assert!(map.update_with_target(TICK, true, actor, 1, 1., goal, roads).unwrap());
            let n = if overflow { sop_render::minimap::MAX_DOTS } else { 1 };
            let mission = if overflow { goal } else { Some([301., f64::INFINITY]) };
            assert!(map.sample_dots(std::iter::repeat_n([303., 0.], n), mission, false).is_err());
            assert!(map.dots.is_empty() && !map.job);
            assert!(map.frame(960, 640).is_none());
            publication.update(&map, extent, true, |_| panic!("already withdrawn")).unwrap();
        }
        assert_eq!(map.status().refusals, 3);
        assert!(map.update_with_target(TICK, true, actor, 1, 1., goal, roads).unwrap());
        map.sample_dots([[304., 0.]], goal, true).unwrap();
        map.sample_route(7, 50., true);
        publication.update(&map, extent, true, |frame| { shown.push(frame.is_some()); Ok(()) }).unwrap();
        assert_eq!(shown, [true, false, true]);
        assert_eq!(map.dots.len(), 1);
        assert_eq!(map.dots[0].offset, [4., 0.]);
        assert!(map.job);
        assert_eq!(map.route_station(7), Some(50.));
        assert_eq!(map.status().rebuilds, 2);
        assert_eq!(map.retained_bytes(), retained);
    }

    #[test]
    fn dot_margin_uses_rounded_backing_pixels_before_converting_to_f32() {
        let mut map = State::new().unwrap();
        let actor = Actor { x: 0., y: 0., h: 0. };
        let roads = |_, _, _: &mut Builder<'_>| Ok(KnownRoads { known_tiles: 1, missing_tiles: 0 });
        // Source canvas sizes 188, 225 and 300. For 225 the negative
        // edge projects to -5.000000000000014, while the positive is 230.
        for (dpr, edge, negative_in) in [
            (1.25, 589.7872340425532_f64, true),
            (1.5, 584.8888888888889, false),
            (3.5, 578.6666666666666, true),
        ] {
            assert!(map.update(TICK, true, actor, 1, dpr, roads).unwrap());
            map.sample_dots([
                [edge, 0.], [0., -edge], [-edge, 0.], [0., edge],
                [edge + 0.001, 0.], [0., -edge - 0.001],
                [-edge - 0.001, 0.], [0., edge + 0.001],
            ], None, false).unwrap();
            assert_eq!(map.dots.len(), if negative_in { 4 } else { 2 });
            assert_eq!(map.dots[0].offset, [edge as f32, 0.]);
            assert_eq!(map.dots[1].offset, [0., -edge as f32]);
            if negative_in {
                assert_eq!(map.dots[2].offset, [-edge as f32, 0.]);
                assert_eq!(map.dots[3].offset, [0., edge as f32]);
            }
        }
        // One representable step farther still rounds to S + 5 on the
        // capped canvas. The next step exceeds the inclusive cutoff.
        let x = 578.6666666666667;
        map.sample_dots([[x, 1.], [578.6666666666669, 2.]], None, false).unwrap();
        assert_eq!(map.dots.len(), 1);
        assert_eq!(map.dots[0].offset, [x as f32, 1.]);
    }

    #[test]
    fn reopening_replays_police_then_obscured_job_until_the_next_look() {
        let mut map = State::new().unwrap();
        let roads = |_, _, _: &mut Builder<'_>| Ok(KnownRoads { known_tiles: 1, missing_tiles: 0 });
        let mut actor = Actor { x: 10., y: 20., h: 0. };
        let police = [[12., 23.], [900., 20.], [15., 26.]];
        let mission = Some([18., 29.]);
        let picked = Some([100., 110.]);
        assert!(map.update_with_target(0., true, actor, 1, 1.25, picked, roads).unwrap());
        map.sample_dots(police, mission, false).unwrap();
        let frame = map.frame(960, 640).unwrap();
        actor.x += 1.;
        assert!(!map.update_with_target(10., false, actor, 1, 2., mission, roads).unwrap());
        assert!(map.frame(960, 640).is_none());
        assert!(!map.update_with_target(0., true, actor, 1, 2., mission, roads).unwrap());
        assert_eq!(map.frame(960, 640), Some(frame));
        assert!(!map.job);
        assert_eq!(map.dots.len(), 3);
        assert_eq!(map.dots[0].offset, [2., 3.]);
        assert_eq!(map.dots[1].offset, [5., 6.]);
        assert_eq!(map.dots[2].offset, [8., 9.]);

        // No secondary when the job itself is selected or navigation
        // is quiet. Both looks still retain actual police in input order.
        for (target, job) in [(mission, true), (None, false)] {
            assert!(map.update_with_target(TICK, true, actor, 1, 2., target, roads).unwrap());
            map.sample_dots(police, mission, job).unwrap();
            assert_eq!(map.job, job);
            assert_eq!(map.status().target, target);
            assert_eq!(map.dots.len(), 2);
            assert_eq!(map.dots[0].offset, [1., 3.]);
            assert_eq!(map.dots[1].offset, [4., 6.]);
        }
    }

    #[test]
    fn city_marks_share_look_and_recentre_without_retaining_a_stale_job(){
        let mut state=State::new().unwrap();
        let initial=state.retained_bytes();
        let mut actor=Actor{x:500.,y:-250.,h:0.};
        let mission=Some([520.,-260.]);
        let roads=|_p,_r,_b:&mut Builder<'_>|Ok(KnownRoads{known_tiles:1,missing_tiles:0});
        assert!(state.update_with_target(0.,true,actor,1,1.,Some([900.,0.]),roads).unwrap());
        state.sample_dots([[501.,-249.],[1099.,-250.]],mission,false).unwrap();
        assert_eq!(state.dots.len(),2);
        assert_eq!(state.dots[0].offset,[1.,1.]);
        assert_eq!(state.dots[1].offset,[20.,-10.]);
        actor.x+=300.;
        assert!(!state.update_with_target(0.01,true,actor,1,1.,mission,roads).unwrap());
        assert_eq!(state.dots[0].offset,[1.,1.]);
        assert!(state.update_with_target(0.09,true,actor,1,1.,mission,roads).unwrap());
        state.sample_dots([[501.,-249.]],mission,true).unwrap();
        assert_eq!(state.dots.len(),1);
        assert_eq!(state.dots[0].offset,[-299.,1.]);
        assert_eq!(state.status.rebuilds,2);
        state.sample_dots(std::iter::repeat_n([800.,-250.],1024),mission,false).unwrap();
        assert_eq!(state.dots.len(),1025);
        assert_eq!(state.retained_bytes(),initial);
        state.reset_scene();
        assert!(state.dots.is_empty());
    }
}
