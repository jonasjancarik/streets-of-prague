//! Retained route values from the actual plan and composed NativeKnown ground.
//! Loaded level boundaries use surfaceAt. Missing World data breaks the strip.
use anyhow::{Result, ensure};
use sop_core::{
    network::{GraphBudget, GraphMemory},
    play::Ground,
    satnav::Way,
};
use sop_render::{
    minimap::{MAX_ROUTE_SEGMENTS, Route, RouteSegment},
    navigation_route::{Geometry, MAX_INDICES, MAX_VERTICES, Vertex},
};
const STEP: f64 = 2.5;
// Limit per-frame probes independently of the actual number of resident
// vertices. Unloaded gaps on long plans must not consume GPU capacity.
const PROBES_PER_SLICE: usize = MAX_VERTICES / 2;
const MAX_PROBES: usize = 1 << 20;
use sop_world::streaming::TileId;
pub struct Tiles<'a> {
    pub at: &'a dyn Fn([f64;2]) -> Option<TileId>,
    pub resident: &'a dyn Fn(TileId) -> bool,
}
struct Span {
    tile: Option<TileId>,
    end: u32,
}
struct Index {
    key: (u64, u64),
    spans: Vec<Span>,
    memory: GraphMemory,
}
impl Index {
    fn new(budget: &GraphBudget, key: (u64,u64), probes: usize) -> Result<Self> {
        let memory = budget.reserve_memory(probes * std::mem::size_of::<Span>())?;
        let mut spans = Vec::new();
        spans.try_reserve_exact(probes)?;
        ensure!(spans.capacity() == probes, "route tile index capacity");
        Ok(Self { key, spans, memory })
    }
    fn push(&mut self, tile: Option<TileId>, end: usize) {
        if let Some(last) = self.spans.last_mut() && last.tile == tile {
            last.end = end as u32;
        } else {
            self.spans.push(Span { tile, end: end as u32 });
        }
    }
}
struct Build {
    stamp: (u64, u64, u64),
    next: usize,
    seg: usize,
    previous: Option<u32>,
    missing: usize,
}
const BYTES: usize = 3 * 1024 * 1024;
const BASE_POINTS: usize = 8192;
// Both banks can hold a route after consecutive replans. Charge their
// high-water mark before growing either, leaving short routes unchanged.
fn line_bytes(points: usize) -> usize {
    BYTES + 2 * points.saturating_sub(BASE_POINTS) * std::mem::size_of::<RouteSegment>()
}
/// Cache-backed consumers need to fund the same graph leases before
/// constructing a private route budget.
#[cfg(target_arch="wasm32")]
pub fn reservation(way: Option<&Way>) -> usize {
    let base = line_bytes(way.map_or(0, |w| w.line().pts().len()));
    let Some(Way::Drive(w)) = way else { return base };
    let n = (w.line().length() / STEP).ceil().max(1.);
    if n < MAX_PROBES as f64 && n >= PROBES_PER_SLICE as f64 {
        base + (n as usize + 1) * std::mem::size_of::<Span>()
    } else {
        base
    }
}
struct Values {
    vertices: Vec<Vertex>,
    indices: Vec<u32>,
    map: Vec<RouteSegment>,
    origin: [f64; 2],
}
impl Values {
    fn new() -> Result<Self> {
        let mut vertices = Vec::new();
        vertices.try_reserve_exact(MAX_VERTICES)?;
        let mut indices = Vec::new();
        indices.try_reserve_exact(MAX_INDICES)?;
        let mut map = Vec::new();
        map.try_reserve_exact(BASE_POINTS)?;
        Ok(Self {
            vertices,
            indices,
            map,
            origin: [0.; 2],
        })
    }
    fn bytes(&self) -> usize {
        self.vertices.capacity() * std::mem::size_of::<Vertex>()
            + self.indices.capacity() * 4
            + self.map.capacity() * std::mem::size_of::<RouteSegment>()
    }
}
struct Resources {
    front: Values,
    stage: Values,
    _memory: GraphMemory,
}
#[derive(Default)]
pub struct State {
    resources: Option<Resources>,
    stamp: Option<(u64, u64, u64)>,
    revision: u64,
    visible: bool,
    drive: bool,
    samples: usize,
    missing: usize,
    building: Option<Build>,
    index: Option<Index>,
}
impl State {
    pub fn reset(&mut self) {
        *self = Default::default();
    }
    #[allow(clippy::too_many_arguments)]
    pub fn update(
        &mut self,
        budget: &GraphBudget,
        owner: u64,
        plan: u64,
        terrain: u64,
        way: Option<&Way>,
        ground: &impl Ground,
        tiles: Tiles<'_>,
    ) -> Result<()> {
        self.visible = false;
        let Some(way) = way else { self.building = None; self.index = None; return Ok(()) };
        self.drive = matches!(way, Way::Drive(_));
        // Elevation affects the driving ribbon only. The minimap polyline
        // belongs to the path, and a walking path has no ground ribbon.
        let same_plan = self.stamp.is_some_and(|(o, p, _)| (o, p) == (owner, plan));
        if same_plan && (!self.drive || self.stamp == Some((owner, plan, terrain))) {
            self.building = None;
            self.visible = true;
            return Ok(());
        }
        ensure!(
            way.line().pts().len() >= 2 && way.line().pts().len() <= MAX_ROUTE_SEGMENTS,
            "route map points"
        );
        if self.resources.is_none() {
            let memory = budget.reserve_memory(BYTES)?;
            let r = Resources {
                front: Values::new()?,
                stage: Values::new()?,
                _memory: memory,
            };
            ensure!(
                r.front.bytes() + r.stage.bytes() + std::mem::size_of::<Resources>() <= BYTES,
                "route retained byte allowance"
            );
            self.resources = Some(r);
        }
        let r = self.resources.as_mut().unwrap();
        if !same_plan && self.index.as_ref().is_some_and(|i| i.key != (owner, plan)) {
            self.index = None;
        }
        let s = &mut r.stage;
        let stamp = (owner, plan, terrain);
        let mut build = self.building.take().filter(|b| (b.stamp.0,b.stamp.1) == (owner,plan)).unwrap_or(Build {
            stamp, next: 0, seg: 1, previous: None, missing: 0,
        });
        s.vertices.clear();
        s.indices.clear();
        if !same_plan && build.next == 0 {
            let points = way.line().pts().len();
            if points > s.map.capacity() {
                r._memory.grow_to(line_bytes(points))?;
                // This is unpublished staging. Release it before replacement
                // so the two-bank reservation covers the allocation peak.
                s.map = Vec::new();
                s.map.try_reserve_exact(points)?;
            }
            s.map.clear();
            s.origin = way.line().pts()[0];
            for (i, pair) in way.line().pts().windows(2).enumerate() {
                s.map.push(RouteSegment {
                    a: [
                        (pair[0][0] - s.origin[0]) as f32,
                        (pair[0][1] - s.origin[1]) as f32,
                    ],
                    b: [
                        (pair[1][0] - s.origin[0]) as f32,
                        (pair[1][1] - s.origin[1]) as f32,
                    ],
                    stations: [way.line().cum()[i] as f32, way.line().cum()[i + 1] as f32],
                });
            }
        }
        if let Way::Drive(w) = way {
            let intervals = (w.line().length() / STEP).ceil().max(1.);
            ensure!(intervals < MAX_PROBES as f64, "route sampling work bound");
            let wanted = intervals as usize + 1;
            // The tile address of each station belongs to the plan. A join
            // changes heights and availability, never these addresses. Finish
            // the index across joins, then sample a single resident snapshot.
            if wanted > PROBES_PER_SLICE {
                if self.index.as_ref().is_none_or(|idx| idx.key != (owner, plan)) {
                    self.index = None;
                    self.index = Some(Index::new(budget, (owner,plan), wanted)?);
                }
                let index = self.index.as_mut().unwrap();
                let first = index.spans.last().map_or(0, |span| span.end as usize);
                let end = wanted.min(first + PROBES_PER_SLICE);
                for i in first..end {
                    let p = w.line().at((i as f64 * STEP).min(w.line().length()));
                    index.push((tiles.at)([p.x,p.y]), i+1);
                }
                if end < wanted {
                    build.next = end;
                    self.building = Some(build);
                    return Ok(());
                }
            } else {
                self.index = None;
            }
            let mut first = 0;
            let spans = self.index.as_ref().map(|idx|idx.spans.as_slice()).unwrap_or_default();
            let runs = spans.iter().map(|span| (span.end as usize, span.tile.is_some_and(tiles.resident)))
                .chain(spans.is_empty().then_some((wanted, true)));
            for (end, resident) in runs {
                let start = first;
                first = end;
                if !resident {
                    build.missing += end - start;
                    build.previous = None;
                    continue;
                }
                for i in start..end {
                    let station = i as f64 * STEP;
                    let d = station.min(w.line().length());
                    let p = w.line().at(d);
                    while build.seg < w.line().cum().len() - 1 && w.line().cum()[build.seg] < d {
                        build.seg += 1;
                    }
                    let level = w.levels()[build.seg - 1];
                    let h = if ground.ready(p.x, p.y) {
                        let z = ground.level_height(p.x, p.y, level);
                        if z.is_finite() { z } else { ground.terrain_height(p.x, p.y) }
                    } else {
                        f64::NAN
                    };
                    if !h.is_finite() {
                        build.missing += 1;
                        build.previous = None;
                        continue;
                    }
                    let (nx, ny) = (-p.ang.sin(), p.ang.cos());
                    ensure!(s.vertices.len() + 2 <= MAX_VERTICES, "resident route vertex capacity");
                    let start = s.vertices.len() as u32;
                    s.vertices.push(Vertex {
                        position: [(p.x + nx) as f32, (h + 0.25) as f32, (-p.y - ny) as f32],
                        uv: [(d / 3.) as f32, 1.],
                        station: station as f32,
                    });
                    s.vertices.push(Vertex {
                        position: [(p.x - nx) as f32, (h + 0.25) as f32, (-p.y + ny) as f32],
                        uv: [(d / 3.) as f32, 0.],
                        station: station as f32,
                    });
                    if let Some(a) = build.previous {
                        s.indices
                            .extend_from_slice(&[a, a + 1, start, a + 1, start + 1, start]);
                    }
                    build.previous = Some(start);
                }
            }
            build.next = wanted;
        } else {
            self.index = None;
        }
        Geometry {
            owner,
            revision: 0,
            vertices: &s.vertices,
            indices: &s.indices,
        }
        .validate()?;
        if same_plan {
            // Commit the new terrain only after validation. The retained
            // minimap values never left the front bank.
            std::mem::swap(&mut r.front.vertices, &mut s.vertices);
            std::mem::swap(&mut r.front.indices, &mut s.indices);
        } else {
            std::mem::swap(&mut r.front, &mut r.stage);
        }
        self.samples = build.next;
        self.missing = build.missing;
        self.revision = self
            .revision
            .checked_add(1)
            .expect("route display revision exhausted");
        self.stamp = Some((owner, plan, terrain));
        self.visible = true;
        Ok(())
    }
    pub fn geometry(&self) -> Option<Geometry<'_>> {
        let r = self.resources.as_ref()?;
        let (owner, _, _) = self.stamp?;
        (self.visible && self.drive).then_some(Geometry {
            owner,
            revision: self.revision,
            vertices: &r.front.vertices,
            indices: &r.front.indices,
        })
    }
    pub fn minimap(&self, me: [f64; 2], station: f64, job: bool) -> Option<Route<'_>> {
        let r = self.resources.as_ref()?;
        // The entire map line is ready before the first terrain slice.
        let (owner, plan, _) = self.building.as_ref().map(|b| b.stamp).or(self.stamp)?;
        let bank = if self.stamp.is_some_and(|(o, p, _)| (o, p) == (owner, plan)) {
            &r.front
        } else {
            &r.stage
        };
        (self.visible || self.building.is_some()).then_some(Route {
            owner,
            revision: plan,
            segments: &bank.map,
            offset: [me[0] - bank.origin[0], me[1] - bank.origin[1]],
            station,
            job,
        })
    }
    pub fn status(&self) -> serde_json::Value {
        let index = self.index.as_ref().map_or(0, |idx|idx.memory.bytes());
        serde_json::json!({"profile":"native_known_source_route_values","visible":self.visible,"driving":self.drive,"revision":self.revision,"stamp":self.stamp,"samples":self.samples,"unready_samples":self.missing,"omitted_samples":0,"preparing_samples":self.building.as_ref().map(|b|b.next),"vertices":self.resources.as_ref().map_or(0,|r|r.front.vertices.len()),"triangles":self.resources.as_ref().map_or(0,|r|r.front.indices.len()/3),"retained_bytes":index+self.resources.as_ref().map_or(0,|r|r.front.bytes()+r.stage.bytes()+std::mem::size_of::<Resources>()),"reserved_bytes":self.resources.as_ref().map_or(0,|r|r._memory.bytes()+index)})
    }
}
