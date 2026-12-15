//! Retained route values from the actual plan and composed NativeKnown ground.
//! Missing level/World data produces a visible gap, never ground zero or a join.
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
const BYTES: usize = 3 * 1024 * 1024;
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
        map.try_reserve_exact(MAX_ROUTE_SEGMENTS)?;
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
    omitted_samples: usize,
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
    ) -> Result<()> {
        self.visible = false;
        let Some(way) = way else { return Ok(()) };
        self.drive = matches!(way, Way::Drive(_));
        // Elevation affects the driving ribbon only. The minimap polyline
        // belongs to the path, and a walking path has no ground ribbon.
        let same_plan = self.stamp.is_some_and(|(o, p, _)| (o, p) == (owner, plan));
        if same_plan && (!self.drive || self.stamp == Some((owner, plan, terrain))) {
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
        let s = &mut r.stage;
        s.vertices.clear();
        s.indices.clear();
        if !same_plan {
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
        let mut missing = 0;
        let mut samples = 0;
        let mut omitted_samples = 0;
        if let Way::Drive(w) = way {
            let wanted = (w.line().length() / 2.5).ceil().max(1.) as usize + 1;
            let n = wanted.min(MAX_VERTICES / 2);
            omitted_samples = wanted - n;
            let (mut seg, mut previous) = (1usize, None);
            for i in 0..n {
                samples += 1;
                let d = (i as f64 * 2.5).min(w.line().length());
                let p = w.line().at(d);
                while seg < w.line().cum().len() - 1 && w.line().cum()[seg] < d {
                    seg += 1;
                }
                let level = w.levels()[seg - 1];
                let h = if ground.ready(p.x, p.y) {
                    ground.raw_level_height(p.x, p.y, level)
                } else {
                    f64::NAN
                };
                if !h.is_finite() {
                    missing += 1;
                    previous = None;
                    continue;
                }
                let (nx, ny) = (-p.ang.sin(), p.ang.cos());
                let start = s.vertices.len() as u32;
                s.vertices.push(Vertex {
                    position: [(p.x + nx) as f32, (h + 0.25) as f32, (-p.y - ny) as f32],
                    uv: [(d / 3.) as f32, 1.],
                    station: d as f32,
                });
                s.vertices.push(Vertex {
                    position: [(p.x - nx) as f32, (h + 0.25) as f32, (-p.y + ny) as f32],
                    uv: [(d / 3.) as f32, 0.],
                    station: d as f32,
                });
                if let Some(a) = previous {
                    s.indices
                        .extend_from_slice(&[a, a + 1, start, a + 1, start + 1, start]);
                }
                previous = Some(start);
            }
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
        self.samples = samples;
        self.omitted_samples = omitted_samples;
        self.missing = missing;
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
        let (owner, plan, _) = self.stamp?;
        self.visible.then_some(Route {
            owner,
            revision: plan,
            segments: &r.front.map,
            offset: [me[0] - r.front.origin[0], me[1] - r.front.origin[1]],
            station,
            job,
        })
    }
    pub fn status(&self) -> serde_json::Value {
        serde_json::json!({"profile":"native_known_source_route_values","visible":self.visible,"driving":self.drive,"revision":self.revision,"stamp":self.stamp,"samples":self.samples,"unready_samples":self.missing,"omitted_samples":self.omitted_samples,"vertices":self.resources.as_ref().map_or(0,|r|r.front.vertices.len()),"triangles":self.resources.as_ref().map_or(0,|r|r.front.indices.len()/3),"retained_bytes":self.resources.as_ref().map_or(0,|r|r.front.bytes()+r.stage.bytes()+std::mem::size_of::<Resources>()),"reserved_bytes":if self.resources.is_some(){BYTES}else{0}})
    }
}
