//! Source signal add/forget/gather on actual live graph owners. No render, posts,
//! replacement world, file IO or phase clock is created here.
use anyhow::{Context, Result, ensure};
use glam::{DMat4, DVec3};
use sop_core::{
    network::{DriveEdge, DriveGraph, Polyline, offset_line},
    play::Ground,
    signals::Light,
};
use sop_world::{MapIndex, signals::Source};
use std::{collections::BTreeMap, mem::size_of, sync::Arc};
use sop_world::traffic_signs::post::SignalPole;

// signals.ts poleAt: the first pole survives removal of its own head
// until the last car or pedestrian head in this cell has gone.
const POLE_BYTES: usize = 192; // BTree keys, values, links and allocator
#[derive(Default)]
struct Poles {
    cells: BTreeMap<[i32; 2], (SignalPole, usize)>,
    next: u32,
}
fn cell(point: [f64; 2]) -> [i32; 2] {
    point.map(|v| (v / 0.4 + 0.5).floor() as i32)
}
impl Poles {
    fn bind(&mut self, h: &mut Head) -> Result<()> {
        if h.road || h.pole.is_some() { return Ok(()); }
        let entry = match self.cells.entry(cell(h.point)) {
            std::collections::btree_map::Entry::Occupied(e) => e.into_mut(),
            std::collections::btree_map::Entry::Vacant(e) => {
                let id = self.next;
                self.next = id.checked_add(1).context("signal pole serial exhausted")?;
                e.insert((SignalPole {id, point:h.point, bridge:h.bridge}, 0))
            }
        };
        entry.1 += 1;
        h.pole = Some(entry.0.id);
        Ok(())
    }
    fn release(&mut self, h: &Head) {
        if let Some(id) = h.pole {
            let key = cell(h.point);
            let entry = self.cells.get_mut(&key).expect("bound signal pole");
            debug_assert_eq!(id,entry.0.id);
            entry.1 -= 1;
            if entry.1 == 0 { self.cells.remove(&key); }
        }
    }
}
const MAX_HEADS: usize = 65_536;
const MAX_EDGES: usize = 32_768;
const MAX_WORK: usize = 1_000_000;
const MAX_DRAW: usize = 800;
const MAX_BYTES: usize = 32 * 1024 * 1024;

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize)]
pub struct HeadKey {
    pub edge: u64,
    pub walk: bool,
    pub ordinal: u32,
}
impl HeadKey {
    pub fn render_key(self) -> Result<u64> {
        ensure!(
            self.edge != 0 && self.ordinal <= 65_535,
            "signal key domain"
        );
        self.edge
            .checked_mul(1 << 17)
            .and_then(|n| n.checked_add((u64::from(self.walk) << 16) + u64::from(self.ordinal)))
            .ok_or_else(|| anyhow::anyhow!("signal key overflow"))
    }
}
#[derive(Clone, Copy, Debug)]
pub struct Placed {
    pub pole: u32,
    pub root: [[f64; 4]; 4],
    pub phase: Light,
    pub walk: bool,
    pub key: HeadKey,
}
#[derive(Clone, Copy)]
pub struct View {
    pub eye: [f64; 3],
    /// Actual Source view radius +10, not a new placement radius policy.
    pub radius: f64,
    pub now_ms: f64,
    pub clock_t: f64,
}
#[derive(Clone, Copy, Default, Debug, serde::Serialize)]
pub struct Status {
    pub revision: Option<u64>,
    pub edges: usize,
    pub heads: usize,
    pub near: usize,
    pub drawn: usize,
    pub pending_road: usize,
    pub pending_height: usize,
    pub gathers: u64,
    pub retained_bytes: usize,
}
#[derive(Clone, Copy)]
struct Head {
    pole: Option<u32>,
    key: HeadKey,
    point: [f64; 2],
    heading: f64,
    bridge: bool,
    junction: usize,
    phase: u8,
    road: bool,
}
#[derive(Clone, Copy)]
struct Near {
    head: usize,
    root: Option<[[f64; 4]; 4]>,
}
pub struct State {
    poles: Poles,
    source: Arc<Source>,
    edges: BTreeMap<u64, Arc<DriveEdge>>,
    heads: Vec<Head>,
    staging: Vec<Head>,
    staged_edges: Vec<Arc<DriveEdge>>,
    near: Vec<Near>,
    outputs: Vec<Placed>,
    at: Option<View>,
    gathered_radius: f64,
    dirty: bool,
    status: Status,
    edge_cap: usize,
    head_cap: usize,
    _memory:sop_core::network::GraphMemory,
}
fn work(work: &mut usize, n: usize) -> Result<()> {
    *work = work
        .checked_add(n)
        .filter(|n| *n <= MAX_WORK)
        .ok_or_else(|| anyhow::anyhow!("signal placement work cap"))?;
    Ok(())
}
impl State {
    pub fn new(source: Arc<Source>, index: &Arc<MapIndex>, graph: &DriveGraph) -> Result<Self> {
        ensure!(
            source.owns(index) && source.uses_budget(graph.budget()),
            "signal placement map/budget owner"
        );
        let d = source.catalogue().definitions();
        let head_cap = d
            .walks
            .iter()
            .map(|w| w.heads.len())
            .sum::<usize>()
            .checked_add(d.cars.iter().map(|c| c.poles.len().max(1)).sum())
            .ok_or_else(|| anyhow::anyhow!("signal head count overflow"))?;
        let edge_cap = d.cars.len() + d.walks.len();
        ensure!(
            head_cap <= MAX_HEADS && edge_cap <= MAX_EDGES,
            "signal placement counts"
        );
        let bytes=size_of::<Self>()+head_cap*(2*size_of::<Head>()+POLE_BYTES)+edge_cap*(size_of::<Arc<DriveEdge>>()+128)+MAX_DRAW*(size_of::<Near>()+size_of::<Placed>())+64;
        let memory=graph.budget().reserve_memory(bytes)?;
        let mut heads = Vec::new();
        heads.try_reserve_exact(head_cap)?;
        let mut staging = Vec::new();
        staging.try_reserve_exact(head_cap)?;
        let mut staged_edges = Vec::new();
        staged_edges.try_reserve_exact(edge_cap)?;
        let mut near = Vec::new();
        near.try_reserve_exact(MAX_DRAW)?;
        let mut outputs = Vec::new();
        outputs.try_reserve_exact(MAX_DRAW)?;
        let state = Self {
            poles: Poles::default(),
            source,
            edges: BTreeMap::new(),
            heads,
            staging,
            staged_edges,
            near,
            outputs,
            at: None,
            gathered_radius: 0.,
            dirty: true,
            status: Status::default(),
            edge_cap,
            head_cap,
            _memory:memory,
        };
        ensure!(
            state.retained_bytes() <= MAX_BYTES,
            "signal placement storage cap"
        );
        Ok(state)
    }
    fn check(&self, graph: &DriveGraph, index: &Arc<MapIndex>) -> Result<()> {
        ensure!(
            self.source.owns(index) && self.source.uses_budget(graph.budget()),
            "signal placement foreign map/budget"
        );
        Ok(())
    }
    /// Cold actual Navigation revision. Existing heads keep Source arrival order.
    pub fn sync_graph(&mut self, graph: &DriveGraph, revision: u64) -> Result<()> {
        ensure!(
            self.source.uses_budget(graph.budget()),
            "signal placement foreign budget"
        );
        if self.status.revision == Some(revision) {
            return Ok(());
        }
        // Retirement releases only our actual Arc owners, not graph references.
        self.edges.retain(|_, edge| {
            graph
                .get(&edge.raw().id)
                .is_some_and(|live| Arc::ptr_eq(live, edge))
        });
        self.heads.retain(|h| {
            let keep = self.edges.contains_key(&h.key.edge);
            if !keep { self.poles.release(h); }
            keep
        });
        self.near.clear();
        self.outputs.clear();
        self.dirty = true;
        self.register(graph, graph.edges())?;
        self.status.revision = Some(revision);
        Ok(())
    }
    /// Explicit receipt seam, if the caller already owns actual install order.
    pub fn register(&mut self, graph: &DriveGraph, edges: &[Arc<DriveEdge>]) -> Result<()> {
        let result = self.register_inner(graph, edges);
        if result.is_err() {
            self.staging.clear();
            self.staged_edges.clear();
        }
        result
    }
    fn register_inner(&mut self, graph: &DriveGraph, edges: &[Arc<DriveEdge>]) -> Result<()> {
        ensure!(
            self.source.uses_budget(graph.budget()),
            "signal placement foreign budget"
        );
        self.staging.clear();
        self.staged_edges.clear();
        let mut effort = 0;
        for e in edges {
            work(&mut effort, 1)?;
            ensure!(
                graph.owns_edge(e) && graph.get(&e.raw().id).is_some_and(|v| Arc::ptr_eq(v, e)),
                "signal placement non-live edge"
            );
            let id = e.serial().0;
            if e.raw().tunnel || self.edges.contains_key(&id) {
                continue;
            }
            let cat = self.source.catalogue();
            let car = cat.signal(&e.raw().id);
            let walks = cat.walk(&e.raw().id);
            if car.is_none() && walks.is_none() {
                continue;
            }
            work(&mut effort, self.staged_edges.len())?;
            if self.staged_edges.iter().any(|v| Arc::ptr_eq(v, e)) {
                continue;
            }
            let start = self.staging.len();
            let needed =
                walks.map_or(0, |w| w.heads.len()) + car.map_or(0, |c| c.poles.len().max(1));
            work(&mut effort, needed)?;
            ensure!(
                self.heads.len() + start + needed <= self.head_cap,
                "signal head cap"
            );
            ensure!(
                self.edges.len() + self.staged_edges.len() < self.edge_cap,
                "signal edge cap"
            );
            if let Some(w) = walks {
                for (ordinal, h) in w.heads.iter().enumerate() {
                    self.staging.push(Head {
                        pole: None,
                        key: HeadKey {
                            edge: id,
                            walk: true,
                            ordinal: ordinal as u32,
                        },
                        point: h.point,
                        heading: h.heading,
                        bridge: e.raw().bridge,
                        junction: h.junction,
                        phase: h.phase,
                        road: false,
                    });
                }
            }
            if let Some(c) = car {
                ensure!(e.raw().pts.len() <= 16_384, "signal offset point cap");
                work(&mut effort, e.raw().pts.len() * 4)?;
                let line = Polyline::new(offset_line(&e.raw().pts, e.raw().width / 2. + 0.6))?;
                let p = line.at(line.length() - c.stop);
                for ordinal in 0..c.poles.len().max(1) {
                    self.staging.push(Head {
                        pole: None,
                        key: HeadKey {
                            edge: id,
                            walk: false,
                            ordinal: ordinal as u32,
                        },
                        point: c.poles.get(ordinal).copied().unwrap_or([p.x, p.y]),
                        heading: p.ang,
                        bridge: e.raw().bridge,
                        junction: c.junction,
                        phase: c.phase,
                        road: c.poles.is_empty() && !e.raw().bridge,
                    });
                }
            }
            ensure!(
                self.heads.len() + self.staging.len() <= self.head_cap,
                "signal head cap"
            );
            for h in &self.staging[start..] {
                h.key.render_key()?;
            }
            self.staged_edges.push(e.clone());
        }
        for e in self.staged_edges.drain(..) {
            self.edges.insert(e.serial().0, e);
        }
        if !self.staging.is_empty() {
            ensure!(self.poles.next.checked_add(self.staging.len() as u32).is_some(), "signal pole serial exhausted");
            for head in &mut self.staging { self.poles.bind(head)?; }
            self.heads.append(&mut self.staging);
            self.dirty = true;
        }
        Ok(())
    }
    #[allow(
        dead_code,
        reason = "Explicit receipt API; production reconciles actual graph revisions"
    )]
    pub fn forget(&mut self, edges: &[Arc<DriveEdge>]) {
        for e in edges {
            if self
                .edges
                .get(&e.serial().0)
                .is_some_and(|v| Arc::ptr_eq(v, e))
            {
                self.edges.remove(&e.serial().0);
                self.dirty = true;
            }
        }
        self.heads.retain(|h| {
            let keep = self.edges.contains_key(&h.key.edge);
            if !keep { self.poles.release(h); }
            keep
        });
    }
    pub fn retained_bytes(&self) -> usize {
        size_of::<Self>() + self.head_cap*POLE_BYTES + (self.heads.capacity()+self.staging.capacity())*size_of::<Head>()
            + self.staged_edges.capacity()*size_of::<Arc<DriveEdge>>()
            // Conservative BTreeMap node/control/allocator reservation, not the
            // already-charged graph edge allocations or shared Source table.
            + self.edge_cap*128 + self.near.capacity()*size_of::<Near>()
            + self.outputs.capacity()*size_of::<Placed>()
    }
    /// Source Signals.against over the SAME retained gathered car heads.
    pub(crate) fn gathering_ready(&self)->bool{
        self.at.is_some()&&!self.dirty&&self.status.pending_road==0
    }
    pub fn against(&self,point:[f64;2],heading:f64,far:f64,time:f64)->Result<bool>{
        ensure!(point.into_iter().chain([heading,far,time]).all(f64::is_finite)&&far>=0.,"signal against input");
        ensure!(self.gathering_ready(),"signal head gathering unavailable");
        let(fx,fy)=(heading.cos(),heading.sin());
        for n in &self.near {let q=self.heads[n.head];if q.key.walk{continue;}
            let(dx,dy)=(q.point[0]-point[0],q.point[1]-point[1]);let ahead=dx*fx+dy*fy;
            if ahead > -2. && ahead<far && (dx*fy-dy*fx).abs()<8. && (q.heading-heading).cos()>0.7
                && self.source.catalogue().light(q.junction,q.phase,time)?!=Light::Green {return Ok(true);}
        }
        Ok(false)
    }
    /// Actual current Source pole locations, before camera/instance selection.
    /// A road-adjustment still awaiting its genuine World cannot be treated
    /// as an absent post by cold parked-car placement.
    pub(crate) fn prepare_parking_region(&mut self,ground:&impl Ground,bounds:[f64;4])->Result<bool>{
        let mut effort=0;let mut ready=true;
        for h in &mut self.heads{if h.point[0]>=bounds[0]&&h.point[0]<=bounds[2]&&h.point[1]>=bounds[1]&&h.point[1]<=bounds[3]{ready&=resolve_road(h,ground,&mut effort)?; self.poles.bind(h)?;}}
        Ok(ready)
    }
    #[cfg(feature="rapier-physics")]
    pub(crate) fn unresolved_contact(&self, query:impl Fn([f64;3],bool)->bool)->bool {
        // resolve_road can leave the original point or shift by 1..16.5 m.
        self.heads.iter().filter(|h|h.road).any(|h|{
            let (s,c)=h.heading.sin_cos();
            (0..=33).any(|i| {
                let d=f64::from(i)*0.5;
                query([h.point[0]+s*d,0.,-h.point[1]+c*d],false)
            })
        })
    }
    pub(crate) fn parking_recipe_count_bound(&self)->usize{self.heads.len()}
    pub(crate) fn parking_recipe_owns(&self,index:&Arc<MapIndex>)->bool{self.source.owns(index)}
    pub(crate) fn parking_ready_for(&self,bounds:[f64;4])->bool {
        !self.heads.iter().any(|h|h.road && inside(h.point,bounds))
    }
    pub(crate) fn parking_posts(&self,bounds:[f64;4],mut visit:impl FnMut([f64;2],u32))->Result<()>{
        ensure!(self.parking_ready_for(bounds), "parking actual signal pole pavement preparing");
        for (p,_) in self.poles.cells.values() {
            if inside(p.point,bounds) { visit(p.point,p.id); }
        }
        Ok(())
    }
    #[cfg(feature="rapier-physics")]
    pub(crate) fn nearby_poles(&self,[x,y]:[f64;2],reach:f64)->impl Iterator<Item=SignalPole>+'_ {
        self.poles.cells.range(cell([x-reach,y-reach])..=cell([x+reach,y+reach]))
            .map(|(_, (pole,_))| *pole)
            .filter(move |pole| (pole.point[0]-x).abs()<=reach && (pole.point[1]-y).abs()<=reach)
    }
    #[cfg(feature="rapier-physics")]
    pub(crate) fn signal_posts(&self) -> (&Source,impl Iterator<Item=SignalPole> + '_) {
        (&self.source,self.poles.cells.values().map(|(p,_)|*p))
    }
    #[cfg(feature="rapier-physics")]
    pub(crate) fn owns_pole(&self,point:[f64;2],id:u32)->bool {
        self.poles.cells.get(&cell(point)).is_some_and(|(p,_)|p.id==id)
    }
    pub fn status(&self) -> Status {
        Status {
            edges: self.edges.len(),
            heads: self.heads.len(),
            retained_bytes: self.retained_bytes(),
            ..self.status
        }
    }
    #[cfg(target_arch="wasm32")]
    pub(crate) fn source_ground_regions(&self)->impl Iterator<Item=[[f64;2];2]>+'_ {
        // The SAME unresolved Source perpendicular-road scan (at most16m),
        // followed by genuinely gathered head heights. No separate placement.
        self.heads.iter().filter(|h|h.road).map(|h|[[h.point[0]-17.,h.point[1]-17.],[h.point[0]+17.,h.point[1]+17.]])
            .chain(self.near.iter().map(|n|{let h=self.heads[n.head];[[h.point[0]-1.,h.point[1]-1.],[h.point[0]+1.,h.point[1]+1.]]}))
    }
    pub fn update(
        &mut self,
        graph: &DriveGraph,
        index: &Arc<MapIndex>,
        ground: &impl Ground,
        view: View,
        emit: &mut dyn FnMut(&Placed),
    ) -> Result<Status> {
        self.check(graph, index)?;
        ensure!(
            view.eye.iter().all(|n| n.is_finite())
                && view.radius.is_finite()
                && view.radius >= 0.
                && view.radius <= 1e6
                && view.now_ms.is_finite()
                && view.clock_t.is_finite(),
            "signal view/time domain"
        );
        let [x, _, z] = view.eye;
        let y = -z;
        let keep = self.at.is_some_and(|a| {
            sop_core::interaction::distance(x - a.eye[0], y + a.eye[2]) < 25.
                && view.radius + 25. <= self.gathered_radius
                && view.radius > a.radius * 0.6
                && view.now_ms - a.now_ms < 3000.
        });
        self.status.pending_height = 0;
        let mut effort = 0;
        if self.dirty || !keep || self.near.iter().any(|n| n.root.is_none()) {
            self.status.pending_road = 0;
            self.near.clear();
            let r = view.radius * 1.25 + 40.;
            // Source cars filter followed by walks filter, then slice(0,800).
            for walk in [false, true] {
                for (i, h) in self.heads.iter_mut().enumerate() {
                    work(&mut effort, 1)?;
                    if h.key.walk != walk {
                        continue;
                    }
                    if !resolve_road(h,ground,&mut effort)?{self.status.pending_road+=1;continue;}
                    self.poles.bind(h)?;
                    if (h.point[0] - x).abs() >= r
                        || (h.point[1] - y).abs() >= r
                        || self.near.len() == MAX_DRAW
                    {
                        continue;
                    }
                    self.near.push(Near {
                        head: i,
                        root: None,
                    });
                }
            }
            self.at = Some(view);
            self.gathered_radius = r;
            self.dirty = self.status.pending_road > 0;
            self.status.gathers = self.status.gathers.saturating_add(1);
            for n in &mut self.near {
                let h = self.heads[n.head];
                if !ground.ready(h.point[0], h.point[1]) {
                    continue;
                }
                let height = sop_world::traffic_signs::post::signal_height(ground, h.point, h.bridge);
                if !height.is_finite() {
                    continue;
                }
                let angle = (-h.heading.cos()).atan2(h.heading.sin());
                n.root = Some(
                    DMat4::from_rotation_translation(
                        glam::DQuat::from_rotation_y(angle),
                        DVec3::new(h.point[0], height, -h.point[1]),
                    )
                    .to_cols_array_2d(),
                );
            }
        }
        self.outputs.clear();
        for n in &self.near {
            let Some(root) = n.root else {
                self.status.pending_height += 1;
                continue;
            };
            let h = self.heads[n.head];
            if !ground.ready(h.point[0], h.point[1]) {
                self.status.pending_height += 1;
                self.dirty = true;
                continue;
            }
            let current_height = sop_world::traffic_signs::post::signal_height(ground, h.point, h.bridge);
            // A changed/retired CPU surface invalidates the cached placement;
            // never display a remembered finite matrix over unavailable data.
            if !current_height.is_finite() || current_height != root[3][1] {
                self.status.pending_height += 1;
                self.dirty = true;
                continue;
            }
            let phase = self
                .source
                .catalogue()
                .light(h.junction, h.phase, view.clock_t)?;
            self.outputs.push(Placed {
                pole: h.pole.context("signal head missing pole")?,
                root,
                phase,
                walk: h.key.walk,
                key: h.key,
            });
        }
        self.status.near = self.near.len();
        self.status.drawn = self.outputs.len();
        for p in &self.outputs {
            emit(p);
        }
        Ok(self.status())
    }
}

fn inside([x,y]:[f64;2],b:[f64;4])->bool {
    x>=b[0] && y>=b[1] && x<=b[2] && y<=b[3]
}
fn resolve_road(h:&mut Head,ground:&impl Ground,effort:&mut usize)->Result<bool>{
    if !h.road{return Ok(true);}
    let(nx,ny)=(h.heading.sin(),-h.heading.cos());let mut last=-1.;let mut s=0.;
    while s<16.&&s-last<=4.{work(effort,1)?;match ground.road_at(h.point[0]+nx*s,h.point[1]+ny*s){Some(true)=>last=s,Some(false)=>{},None=>return Ok(false),}s+=0.5;}
    if last>=0.{h.point[0]+=nx*(last+1.);h.point[1]+=ny*(last+1.);}h.road=false;Ok(true)
}

#[cfg(test)]
mod pole_tests {
    use super::*;
    #[test]
    fn first_support_survives_its_head_and_retires_only_after_last_reference() {
        let mut poles = Poles::default();
        let mut car = Head {
            key: HeadKey {edge:1,walk:false,ordinal:0},
            point:[-0.2,0.19], heading:0.,bridge:true,junction:0,phase:0,road:false,pole:None,
        };
        let mut walk = Head {
            key: HeadKey {edge:2,walk:true,ordinal:0},
            point:[0.18,-0.1],bridge:false,..car
        };
        let mut other = Head {point:[-0.201,0.19], road:true,..car};
        poles.bind(&mut car).unwrap();
        poles.bind(&mut walk).unwrap();
        poles.bind(&mut walk).unwrap();
        poles.bind(&mut other).unwrap();
        assert_eq!(other.pole,None);
        assert_eq!(car.pole,walk.pole);
        assert_eq!(poles.cells.len(),1);
        poles.release(&car);
        let (p,n) = poles.cells[&[0,0]];
        assert_eq!((p.point,p.bridge,n),(car.point,true,1));
        other.road=false;
        poles.bind(&mut other).unwrap();
        assert_ne!(other.pole,walk.pole);
        poles.release(&walk);
        poles.release(&other);
        assert!(poles.cells.is_empty());
    }
}
