//! Mapped Source survey owner. Cosmetic buffers are fixed at Source caps; no
//! traffic RNG or new simulation clock. The Source post adapter shares
//! this frame; generated fill retains the Source near/pool/marker caps.
use anyhow::{Context, Result, ensure};
use sop_render::street_lamps::{Glow, Input, Model, Pool};
use sop_world::{
    MapIndex,
    models::street_lamps::Prepared,
    street_lamps::{Position, Row, Source},
};
use std::{
    mem::size_of,
    sync::{Arc, Weak},
};
#[path = "native_street_lamps/facing.rs"]
mod facing;
#[cfg(feature="rapier-physics")]
#[path="native_street_lamps/posts.rs"]
mod posts;
pub const MAX_NEAR: usize = 5600;
const MAX_WORK: u64 = 20_000_000;
/// Immutable Source placement inputs, shared with the visual kit when present.
/// Preparing this owner never decodes models or creates a GPU resource.
pub struct Placement {
    pub survey: Source,
    pub lit: Option<sop_world::street_lamps::lit::Index>,
    pub lit_error: Option<String>,
    pub survey_lit_peak_bytes: usize,
}
impl Placement {
    pub fn decode(encoded:Vec<u8>,lit:Result<Option<Vec<u8>>,String>,index:Arc<MapIndex>)->Result<Self>{
        ensure!(encoded.len()<=sop_world::street_lamps::MAX_ENCODED,"lamp encoded input cap");
        let budget = sop_core::network::GraphBudget::new(sop_core::network::GraphLimits {
            bytes: 16 * 1024 * 1024,
            ..Default::default()
        });
        let survey = if index.is_source_anywhere()&&encoded.is_empty(){Source::source_anywhere_absent(&index,&budget)?}else{Source::decode(&index, &encoded, &budget)?};
        let survey_peak = survey.preparation_bytes() + encoded.capacity() - encoded.len()
            + lit
                .as_ref()
                .ok()
                .and_then(Option::as_ref)
                .map_or(0, Vec::capacity);
        ensure!(
            survey_peak <= 16 * 1024 * 1024,
            "lamp survey decode with waiting lit input"
        );
        drop(encoded);
        let (lit, lit_error) = match lit.and_then(|b| {
            b.map(|b| sop_world::street_lamps::lit::Index::decode(&index, b, &budget))
                .transpose()
                .map_err(|e| format!("{e:#}"))
        }) {
            Ok(lit) => (lit, None),
            Err(e) => (None, Some(e)),
        };
        if let Some(lit) = &lit {
            ensure!(
                survey.retained_bytes() + lit.preparation_bytes() <= 16 * 1024 * 1024,
                "lamp same-budget full survey/lit decode overlap"
            );
        }
        let survey_lit_peak_bytes = survey_peak
            .max(survey.retained_bytes() + lit.as_ref().map_or(0, |l| l.preparation_bytes()));
        Ok(Self{survey,lit,lit_error,survey_lit_peak_bytes})
    }
    pub fn retained_bytes(&self)->usize{size_of::<Self>()+32+self.survey.retained_bytes()+self.lit.as_ref().map_or(0,|l|l.retained_bytes())+self.lit_error.as_ref().map_or(0,String::capacity)}
}
pub struct Loaded {
    pub placement:Arc<Placement>,
    pub models: Arc<Prepared>,
    pub banners:Arc<sop_world::models::lamp_banners::Prepared>,
}
impl std::ops::Deref for Loaded {type Target=Placement;fn deref(&self)->&Placement{&self.placement}}
impl Loaded {
    pub async fn prepare(encoded:Vec<u8>,lit:Result<Option<Vec<u8>>,String>,index:Arc<MapIndex>)->Result<Arc<Self>>{
        tokio::task::spawn_blocking(move||{
            let placement=Arc::new(Placement::decode(encoded,lit,index)?);
            let models=Arc::new(Prepared::prepare()?);
            ensure!(models.retained_bytes()+sop_world::models::lamp_banners::Prepared::preparation_bytes()<=16*1024*1024,"whole lamp/banner model assets cold envelope");
            let banners=Arc::new(sop_world::models::lamp_banners::Prepared::prepare()?);
            Ok(Arc::new(Self{placement,models,banners}))
        }).await?
    }
    pub fn retained_bytes(&self)->usize{size_of::<Self>()+32+self.placement.retained_bytes()+self.models.retained_bytes()+self.banners.retained_bytes()}
}
pub use sop_render::source_viewpoint::{Actor,View,ViewOrigin};
#[derive(Clone, Copy, serde::Serialize)]
pub struct Sample {
    pub id: u32,
    pub point: [f64; 2],
    pub kind: u8,
    pub z: f64,
    pub angle: f64,
    pub known: bool,
    pub high: bool,
    pub distance: f64,
    pub down:bool,
    pub banner_design:Option<u8>,
}
#[derive(Clone, Copy)]
struct Placed {
    row: Row,
    z: f64,
    angle: f64,
    known: bool,
    high: bool,
    scale: f64,
}
/// Same-gather identity; pool/light height deliberately stays separate from
/// Source's model/deck ground. Matrices are materialized only in the final bank.
#[derive(Clone,Copy)]
struct PartRow{placed:u16,ground:f64}
const _:()=assert!(size_of::<PartRow>()==16&&MAX_NEAR<=u16::MAX as usize);
pub trait Environment {
    #[cfg(feature="rapier-physics")]
    fn post_owner(&self,_p:[f64;2])->Result<(sop_world::streaming::Ticket,Arc<sop_world::bounded::World>,[u8;32])>{anyhow::bail!("lamp post actual terrain World owner pending")}
    /// A matching current World/metadata query is required for a Charles row.
    fn rail(&self, _p: [f64; 2]) -> Result<Option<[f64; 3]>> {
        anyhow::bail!("Charles actual rail owner pending")
    }
    fn terrain(&self, p: [f64; 2]) -> Option<f64>;
    fn deck(&self, p: [f64; 2]) -> Result<Option<f64>>;
    fn support(&self, _p:[f64;2], _level:i32)->Result<Option<f64>> {
        anyhow::bail!("lamp support survey unavailable")
    }
    fn wall_mount(&self,_p:[f64;2])->Option<[f64;4]> { None }
    /// Only the live navigation owner can batch the exact road queries.
    fn facing_roads(&self) -> Option<&sop_core::network::DriveGraph> {
        None
    }
    fn facing(&self, p: [f64; 2], work: &mut u64) -> Result<Option<f64>> {
        match self.facing_roads() {
            Some(graph) => facing::single(graph, p, work),
            None => Ok(None),
        }
    }
}
#[derive(Clone, Copy, Default, serde::Serialize)]
pub struct Status {
    pub generated_ready: usize,
    pub near: usize,
    pub pending: usize,
    pub models: usize,
    pub close: usize,
    pub pools: usize,
    pub high: usize,
    pub glows: usize,
    pub gathers: u64,
    pub work: u64,
    pub cpu_bytes: usize,
    pub source_rows: usize,
    pub parapet_rows: usize,
    pub parapet_ready: usize,
    pub parapet_pending: usize,
    pub suppressed_rows: usize,
    pub suspended_replacements: usize,
}
pub struct State {
    pub generated: crate::native_generated_lamps::State,
    pub cable_state: crate::native_lamp_cables::State,
    pub cables: Vec<[f32; 3]>,
    pub vehicles: crate::native_vehicle_lights::State,
    pub trams: crate::native_tram_lights::State,
    owners: Vec<Weak<sop_world::bounded::World>>,
    owner_revision: u64,
    origin: ViewOrigin,
    placement_epoch:Option<u32>,
    placement_map:Weak<MapIndex>,
    pub view: Option<View>,
    last: Option<(View, f64, u64, u64, bool, u64)>,
    near: Vec<Row>,
    positions: Vec<Position>,
    rail_heights: Vec<(u32, Option<Option<f64>>)>,
    position_serial: u64,
    positions_initialized: bool,
    placed: Vec<Placed>,
    parts: [Vec<PartRow>; sop_world::models::street_lamps::CLOSE_PARTS.len()],
    pub models: Vec<Model>,
    pub pools: Vec<Pool>,
    pub glows: Vec<Glow>,
    pub counts: [u32; sop_world::models::street_lamps::CLOSE_PARTS.len()],
    pub banners:Vec<sop_world::models::lamp_banners::Banner>,
    pub input: Option<Input>,
    pub status: Status,
    pub error: Option<String>,
    parking_memory:Option<sop_world::streaming::TemporaryCpu>,
    #[cfg(feature="rapier-physics")]
    post_down:[Option<crate::native_lamp_post_source::Origin>;32],
    #[cfg(feature="rapier-physics")]
    post_down_end: usize,
}
fn reserve<T>(n: usize) -> Result<Vec<T>> {
    let mut v = Vec::new();
    v.try_reserve_exact(n)?;
    ensure!(v.capacity() == n, "lamp exact retained capacity");
    Ok(v)
}
pub fn charge(work: &mut u64) -> Result<()> {
    charge_many(work, 1)
}
fn charge_many(work: &mut u64, count: u64) -> Result<()> {
    *work = work.checked_add(count).context("lamp work overflow")?;
    ensure!(*work <= MAX_WORK, "lamp gather work limit");
    Ok(())
}
fn hash(id: u32) -> f64 {
    hash_seed(f64::from(id))
}
fn hash_seed(seed: f64) -> f64 {
    let n = (seed * 127.1 + 311.7).sin() * 43758.5453;
    n - n.floor()
}
fn seed(row: Row) -> f64 {
    if row.id >= crate::native_generated_lamps::FIRST {
        row.point[0] * 0.754877666 + row.point[1] * 0.569840296
    } else {
        f64::from(row.id)
    }
}
fn palette_key(row: Row, districts: bool) -> &'static str {
    match row.kind {
        2 | 8 => "GAS",
        4 => "FLOOD",
        7 => if hash_seed(seed(row)) < 0.7 { "WARM" } else { "SODIUM" },
        _ => {
            // The survey records fittings but no bulb temperature. Give arm
            // lamps in a 200 m neighbourhood the same generation of optics.
            // Use map positions, so streaming and camera changes cannot change it.
            let r = if districts && row.kind == 0 {
                let [x, y] = row.point.map(|v| (v / 200.).floor());
                hash_seed(128. * x + y)
            } else {
                hash_seed(seed(row))
            };
            if r < 0.55 { "WARM" } else if r < 0.85 { "SODIUM" } else { "NEUTRAL" }
        }
    }
}

fn lamp_districts() -> bool {
    static DISTRICTS: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *DISTRICTS.get_or_init(|| std::env::var("SOP_LAMP_DISTRICTS").as_deref() == Ok("1"))
}
fn colour(source: &Prepared, row: Row) -> [f32; 3] {
    source.metadata().palette[palette_key(row, lamp_districts())].map(|n| n as f32)
}
fn model(row: Row) -> Option<u8> {
    match row.kind {
        0 => Some(0),
        2 => Some(if hash(row.id + 7) < 0.5 { 1 } else { 2 }),
        1 => Some(3),
        3 => Some(4),
        7 => Some(5),
        8 => Some(6),
        _ => None,
    }
}
/// Match cable lights only. The street centreline and the tram span midpoint
/// can differ by a couple of metres. Reject lights on another deck.
fn replacement_head(
    row: Row, height: f64, heads: impl Iterator<Item=[f64;3]>, work: &mut u64,
) -> Result<Option<[f64;3]>> {
    if row.kind != 7 { return Ok(None); }
    let mut best = None;
    let mut limit = 2.5 * 2.5;
    for [x,y,z] in heads {
        charge(work)?;
        let d2 = (x-row.point[0]).powi(2) + (y-row.point[1]).powi(2);
        if d2 < limit && (z-height).abs() <= 2. {
            best = Some([x,y,z]);
            limit = d2;
        }
    }
    Ok(best)
}
fn matrix(p: Placed) -> Model {
    let (s, c) = p.angle.sin_cos();
    Model {
        matrix: [
            [c as f32, 0., -s as f32, 0.],
            [0., p.scale as f32, 0., 0.],
            [s as f32, 0., c as f32, 0.],
            [
                p.row.point[0] as f32,
                p.z as f32,
                -p.row.point[1] as f32,
                1.,
            ],
        ],
    }
}
// The last row of an affine transform is implicit on the GPU. Use its
// three spare words only for close electric optics, never for physics.
fn visible_model(source: &Prepared, p: Placed, close: bool) -> Model {
    let mut out = matrix(p);
    if close && matches!(model(p.row), Some(0 | 4 | 5)) {
        for (axis, component) in out.matrix.iter_mut().zip(colour(source, p.row)) {
            axis[3] = component;
        }
    }
    out
}
impl State {
    /// Source offscreen() uses the smoothed map centre, even when the
    /// rendered chase or cockpit eye is elsewhere. Lamp reach adds 10m.
    pub(crate) fn city_view(&self,epoch:u32,camera:sop_core::Camera,fallback:f64)->([f64;2],f64){
        if let Some(view)=self.view.filter(|_|self.origin.epoch()==Some(epoch)){
            (view.point,view.radius-10.)
        }else{
            ([camera.eye[0],-camera.eye[2]],fallback)
        }
    }
    pub(super) fn peer_view(&self,epoch:u32,cut:Option<[f32;4]>)->crate::native_vehicle_lights::PeerView{
        crate::native_vehicle_lights::PeerView{
            view:self.view.filter(|_|self.origin.epoch()==Some(epoch) && self.input.is_some() && self.error.is_none()),
            cut,
        }
    }
    pub(crate) fn models_above(&self,epoch:u32)->Option<View>{
        self.view.filter(|v|self.origin.epoch()==Some(epoch) && v.height<=180.)
    }
    pub fn for_profile(requested: bool) -> Result<Self> {
        if requested {
            return Self::new();
        }
        Ok(Self {
            generated: Default::default(),
            cable_state: Default::default(),
            cables: Vec::new(),
            vehicles: crate::native_vehicle_lights::State::default(),
            trams: crate::native_tram_lights::State::default(),
            owners: Vec::new(),
            owner_revision: 0,
            origin: ViewOrigin::default(),
            placement_epoch:None,
            placement_map:Weak::new(),
            view: None,
            last: None,
            near: Vec::new(),
            positions: Vec::new(),
            rail_heights: Vec::new(),
            position_serial: 0,
            positions_initialized: false,
            placed: Vec::new(),
            parts: std::array::from_fn(|_| Vec::new()),
            models: Vec::new(),
            pools: Vec::new(),
            glows: Vec::new(),
            counts: [0; sop_world::models::street_lamps::CLOSE_PARTS.len()],
            banners:Vec::new(),
            input: None,
            status: Status::default(),
            error: None,
            parking_memory:None,
            #[cfg(feature="rapier-physics")] post_down: [None; 32],
            #[cfg(feature="rapier-physics")] post_down_end: 0,
        })
    }
    pub fn new() -> Result<Self> {
        let mut parts: [Vec<PartRow>; sop_world::models::street_lamps::CLOSE_PARTS.len()] = std::array::from_fn(|_| Vec::new());
        for (i, p) in parts.iter_mut().enumerate() {
            *p = reserve(if sop_world::models::street_lamps::CLOSE_PARTS[i] {
                20
            } else {
                4000
            })?;
        }
        let mut s = Self {
            generated: crate::native_generated_lamps::State::new()?,
            cable_state: crate::native_lamp_cables::State::new()?,
            cables: reserve(crate::native_lamp_cables::VERTICES)?,
            vehicles: crate::native_vehicle_lights::State::new(true)?,
            trams: crate::native_tram_lights::State::new(true)?,
            owners: reserve(sop_world::streaming::NATIVE_CPU_WORLDS)?,
            owner_revision: 0,
            origin: ViewOrigin::default(),
            placement_epoch:None,
            placement_map:Weak::new(),
            view: None,
            last: None,
            near: reserve(MAX_NEAR)?,
            positions: reserve(128)?,
            rail_heights: reserve(128)?,
            position_serial: 0,
            positions_initialized: false,
            placed: reserve(MAX_NEAR)?,
            parts,
            models: reserve(28080)?,
            pools: reserve(6000)?,
            glows: reserve(8000)?,
            counts: [0; sop_world::models::street_lamps::CLOSE_PARTS.len()],
            banners:reserve(sop_world::models::lamp_banners::CAPACITY)?,
            input: None,
            status: Status::default(),
            error: None,
            parking_memory:None,
            #[cfg(feature="rapier-physics")] post_down: [None; 32],
            #[cfg(feature="rapier-physics")] post_down_end: 0,
        };
        s.status.cpu_bytes = sop_world::streaming::NATIVE_CPU_WORLDS
            * (size_of::<Weak<sop_world::bounded::World>>()
                + size_of::<sop_world::bounded::World>()
                + 16)
            + size_of::<Self>()
            + s.generated.status.bytes
            - size_of::<crate::native_generated_lamps::State>()
            + s.cable_state.status.bytes
            - size_of::<crate::native_lamp_cables::State>()
            + s.cables.capacity() * size_of::<[f32; 3]>()
            + s.vehicles.status.cpu_bytes
            - size_of::<crate::native_vehicle_lights::State>()
            + s.trams.status.cpu_bytes
            - size_of::<crate::native_tram_lights::State>()
            + s.banners.capacity()*size_of::<sop_world::models::lamp_banners::Banner>()
            + s.near.capacity() * size_of::<Row>()
            + s.positions.capacity() * size_of::<Position>()
            + s.rail_heights.capacity() * size_of::<(u32, Option<Option<f64>>)>()
            + s.placed.capacity() * size_of::<Placed>()
            + s.models.capacity() * size_of::<Model>()
            + s.parts.iter().map(Vec::capacity).sum::<usize>() * size_of::<PartRow>()
            + s.pools.capacity() * 48
            + s.glows.capacity() * 32;
        ensure!(
            s.status.cpu_bytes <= 8 * 1024 * 1024,
            "lamp retained CPU kit"
        );
        Ok(s)
    }
    pub fn samples(&self) -> [Option<Sample>; 8] {
        let mut out: [Option<Sample>; 8] = [None; 8];
        if let Some(view) = self.view {
            for p in &self.placed {
                let distance =
                    (p.row.point[0] - view.point[0]).hypot(p.row.point[1] - view.point[1]);
                let sample = Sample {
                    id: p.row.id,
                    point: p.row.point,
                    kind: p.row.kind,
                    z: p.z,
                    angle: p.angle,
                    known: p.known,
                    high: p.high,
                    distance,
                    banner_design:if p.row.kind==0{#[cfg(feature="rapier-physics")]{if self.post_is_down(p.row){None}else{sop_world::models::lamp_banners::at(p.row.point[0],p.row.point[1])}}#[cfg(not(feature="rapier-physics"))]{sop_world::models::lamp_banners::at(p.row.point[0],p.row.point[1])}}else{None},
                    down:{#[cfg(feature="rapier-physics")]{self.post_is_down(p.row)}#[cfg(not(feature="rapier-physics"))]{false}},
                };
                if let Some(i) = out
                    .iter()
                    .position(|v| v.is_none_or(|v| distance < v.distance))
                {
                    for j in (i + 1..8).rev() {
                        out[j] = out[j - 1];
                    }
                    out[i] = Some(sample);
                }
            }
        }
        out
    }
    /// Standing Source poles, including the actual generated ownership cohort;
    /// never the camera-near or capped rendered models. No draw/physics owner
    /// is created here, and existing full-origin knockdown masks remain valid.
    /// Immutable original placement recipes, not live post/down ownership.
    /// A typed parking candidate supplies its own epoch and authentic World.
    /// Same generated placement implementation as visual lamps, without any
    /// model/GPU requirement. Empty-profile storage is paid before allocation.
    pub(crate) fn prepare_parking_recipes<'a>(&mut self,source:&Placement,env:&impl Environment,cache:&sop_world::streaming::Cache<sop_world::tile_job::PreparedTile>,worlds:impl Iterator<Item=&'a Arc<sop_world::bounded::World>>)->Result<bool>{
        ensure!(source.lit_error.is_none(),"parking genuine lamp placement input failed");
        // Authenticate the complete actual cohort before changing accepted
        // recipe ownership. Preserve its original occurrence order.
        let mut current=[None;sop_world::streaming::NATIVE_CPU_WORLDS];let mut count=0;
        for world in worlds{ensure!(count<sop_world::streaming::NATIVE_CPU_WORLDS&&source.survey.owns(&world.index),"parking recipe actual survey/World map");current[count]=Some(world);count+=1;}
        let Some(world)=current[0]else{return Ok(false);};
        if !self.placement_map.ptr_eq(&Arc::downgrade(&world.index)){
            self.generated.clear();
            #[cfg(feature="rapier-physics")] self.set_post_down([None; 32]);
            self.placement_epoch=None;self.placement_map=Arc::downgrade(&world.index);
        }
        if !self.generated.allocated(){
            let bytes=crate::native_generated_lamps::State::preparation_bytes()+sop_world::streaming::NATIVE_CPU_WORLDS*size_of::<Weak<sop_world::bounded::World>>()+size_of::<sop_world::streaming::TemporaryCpu>();
            let Some(memory)=cache.reserve_temporary_cpu(bytes)else{return Ok(false);};
            let generated=crate::native_generated_lamps::State::new()?;
            let owners=reserve(sop_world::streaming::NATIVE_CPU_WORLDS)?;
            self.generated=generated;self.owners=owners;self.parking_memory=Some(memory);
        }
        self.sync_owners(Some(current[..count].iter().copied().flatten()))?;
        self.generated.sync(&source.survey,source.lit.as_ref(),&self.owners,env)?;Ok(true)
    }
    pub(crate) fn parking_live_epoch(&mut self,epoch:u32){self.origin.rebind_epoch(epoch);self.placement_epoch=Some(epoch);}
    pub(crate) fn parking_player_epoch(&mut self,epoch:u32,before:[f64;2],game:&sop_core::play::Game)->Result<()>{
        self.origin.rebind_player_epoch(epoch,before,player_point(game))?;
        if self.origin.epoch().is_none(){self.view=None;}
        // Parking publication/rebind acknowledges the Source placement now;
        // a genuinely relocated camera remains cold until its new view runs.
        self.placement_epoch=Some(epoch);Ok(())
    }
    pub(crate) fn parking_recipe_count_bound(&self,source:&Placement)->usize{source.survey.rows().len()+self.generated.parking_recipe_count_bound()}
    pub(crate) fn parking_recipe_ready(&self,source:&Placement,world:&Arc<sop_world::bounded::World>)->bool{
        source.survey.owns(&world.index)&&source.lit_error.is_none()&&self.owners.iter().any(|w|w.upgrade().is_some_and(|p|Arc::ptr_eq(&p,world)))
    }
    pub(crate) fn visit_pristine_parking_posts(&self,source:&Placement,world:&Arc<sop_world::bounded::World>,mut visit:impl FnMut(sop_world::parking_inputs::producer::Post))->Result<()>{
        ensure!(self.parking_recipe_ready(source,world),"parking immutable lamp placement recipe preparing");
        let b=world.bounds;let bounds=[b[0]-10.,b[1]-10.,b[2]+10.,b[3]+10.];
        let mut add=|r:Row|{if [0,2,3].contains(&r.kind)&&r.point[0]>=bounds[0]&&r.point[0]<=bounds[2]&&r.point[1]>=bounds[1]&&r.point[1]<=bounds[3]{visit(sop_world::parking_inputs::producer::Post{point:r.point,radius:0.15});}};
        for &row in source.survey.rows(){add(row);}self.generated.parking_posts(bounds,add);Ok(())
    }
    pub(crate) fn visit_parking_posts(&self,source:&Placement,epoch:u32,world:&Arc<sop_world::bounded::World>,mut visit:impl FnMut(sop_world::parking_inputs::producer::Post))->Result<()> {
        ensure!(self.placement_epoch==Some(epoch),"parking actual lamp placement epoch: acknowledged={:?}, requested={epoch}",self.placement_epoch);
        ensure!(self.placement_map.ptr_eq(&Arc::downgrade(&world.index))&&source.survey.owns(&world.index),"parking actual lamp survey map owner");
        ensure!(self.owners.iter().any(|w|w.upgrade().is_some_and(|p|Arc::ptr_eq(&p,world))),"parking actual lamp World owner");
        ensure!(source.lit_error.is_none(),"parking actual generated lamp source unavailable");
        let b=world.bounds;let bounds=[b[0]-10.,b[1]-10.,b[2]+10.,b[3]+10.];
        let mut add=|r:Row|{if ![0,2,3].contains(&r.kind)||r.point[0]<bounds[0]||r.point[0]>bounds[2]||r.point[1]<bounds[1]||r.point[1]>bounds[3]{return;}
            #[cfg(feature="rapier-physics")] if self.post_is_down(r){return;}
            visit(sop_world::parking_inputs::producer::Post{point:r.point,radius:0.15});
        };
        for &row in source.survey.rows(){add(row);}self.generated.parking_posts(bounds,add);Ok(())
    }
    pub fn generated_samples(&self) -> Vec<serde_json::Value> {
        let point = self.view.map_or([0.; 2], |v| v.point);
        let mut samples = self.generated.samples(point);
        for sample in &mut samples {
            let id = sample["id"].as_u64().unwrap() as u32;
            if let Some(p) = self.placed.iter().find(|p| p.row.id == id) {
                sample["pictured"] = true.into();
                sample["z"] = p.z.into();
                sample["angle"] = p.angle.into();
                sample["high"] = p.high.into();
            } else {
                sample["pictured"] = false.into();
            }
        }
        samples
    }
    pub fn sync_owners<'a>(
        &mut self,
        worlds: Option<impl Iterator<Item = &'a Arc<sop_world::bounded::World>>>,
    ) -> Result<u64> {
        let Some(worlds) = worlds else {
            return Ok(self.owner_revision);
        };
        let mut changed = false;
        let mut n = 0;
        for world in worlds {
            if n >= sop_world::streaming::NATIVE_CPU_WORLDS {
                self.last = None;
                anyhow::bail!("lamp resident owner cap");
            }
            if self
                .owners
                .get(n)
                .is_none_or(|old| !old.ptr_eq(&Arc::downgrade(world)))
            {
                changed = true;
                if n < self.owners.len() {
                    self.owners[n] = Arc::downgrade(world);
                } else {
                    self.owners.push(Arc::downgrade(world));
                }
            }
            n += 1;
        }
        if n != self.owners.len() {
            changed = true;
            self.owners.truncate(n);
        }
        if changed {
            self.owner_revision = self
                .owner_revision
                .checked_add(1)
                .expect("lamp owner revision exhausted");
        }
        Ok(self.owner_revision)
    }
    #[allow(
        clippy::too_many_arguments,
        reason = "Actual Source camera/Photo/timing inputs remain explicit"
    )]
    pub fn view(
        &mut self,
        epoch: u32,
        actor: Actor,
        zoom: f64,
        photo: Option<[f64; 2]>,
        street: bool,
        fov: f64,
        aspect: f64,
        dt: f64,
    ) -> Result<View> {
        self.begin_view(epoch);
        let v = self.origin.update(epoch, actor, zoom, photo, street, fov, aspect, dt)?;
        self.view = Some(v);
        Ok(v)
    }
    pub fn publish_view(&mut self,epoch:u32,point:[f64;2],height:f64,street:bool,fov:f64,aspect:f64)->Result<View>{
        self.begin_view(epoch);
        let v=self.origin.publish(epoch,point,height,street,fov,aspect)?;
        self.view=Some(v);
        Ok(v)
    }
    fn begin_view(&mut self,epoch:u32){
        if self.origin.epoch() != Some(epoch) {
            self.last = None;
            self.input = None;
            self.positions.clear();
            self.rail_heights.clear();
            self.position_serial = 0;
            self.positions_initialized = false;
            // Camera relocation does not replace the acknowledged map's
            // generated parking recipes or genuine knocked-post masks.
            if self.placement_epoch!=Some(epoch)||self.placement_map.upgrade().is_none(){
                #[cfg(feature="rapier-physics")] self.set_post_down([None; 32]);
                self.generated.clear();
            }
            self.cable_state.clear();
            self.cables.clear();
        }
    }
    #[allow(
        clippy::too_many_arguments,
        reason = "Actual Source gather/frame owners remain explicit"
    )]
    #[allow(dead_code, reason = "default-quality compatibility entry for direct source fixtures")]
    pub fn prepare(
        &mut self,
        source: &Loaded,
        env: &impl Environment,
        view: View,
        revision: u64,
        owners: u64,
        now_ms: f64,
        street: bool,
        on: f64,
        seconds: f64,
    ) -> Result<Input> {
        self.prepare_with_size(source,env,view,revision,owners,now_ms,street,on,seconds,sop_render::street_lamps::SIZE,0,std::iter::empty())
    }
    #[allow(clippy::too_many_arguments,reason="Actual Source gather, frame and admitted map size")]
    pub fn prepare_with_size(
        &mut self,
        source: &Loaded,
        env: &impl Environment,
        view: View,
        revision: u64,
        owners: u64,
        now_ms: f64,
        street: bool,
        on: f64,
        seconds: f64,
        map_size:u32,
        wire_revision: u64,
        heads: impl Iterator<Item=[f64;3]> + Clone,
    ) -> Result<Input> {
        ensure!(
            now_ms.is_finite() && now_ms >= 0.,
            "lamp actual performance time"
        );
        let gather = self.last.is_none_or(|(a, t, r, o, s, w)| {
            r != revision
                || w != wire_revision
                || o != owners
                || s != street
                || (view.point[0] - a.point[0]).hypot(view.point[1] - a.point[1]) >= 25.
                || view.radius + 25. > a.radius * 1.25 + 40.
                || view.radius <= a.radius * 0.6
                || now_ms - t >= 3000.
        });
        if gather {
            if source.lit_error.is_none() {
                self.generated
                    .sync(&source.survey, source.lit.as_ref(), &self.owners, env)?;
            } else {
                self.generated.clear();
            }
            self.cable_state
                .sync(&source.survey, &self.owners, view.point)?;
            self.cables.clear();
            self.near.clear();
            self.placed.clear();
            for p in &mut self.parts {
                p.clear();
            }
            self.models.clear();
            self.banners.clear();
            self.glows.clear();
            self.input = None;
            self.last = None;
            if !self.positions_initialized {
                for r in source.survey.rows().iter().filter(|r| r.kind == 8) {
                    ensure!(
                        self.positions.len() < 128,
                        "Charles finite relocation overlay"
                    );
                    self.positions.push(Position {
                        id: r.id,
                        point: r.point,
                        order: 0,
                    });
                }
                self.positions_initialized = true;
            }
            self.rail_heights.clear();
            self.positions.sort_unstable_by_key(|p| p.id);
            for p in &mut self.positions {
                let original = source.survey.rows()[p.id as usize].point;
                let h = match env.rail(original) {
                    Ok(Some(at)) => {
                        ensure!(
                            at.into_iter().all(f64::is_finite),
                            "Charles real foot finite"
                        );
                        let cell = |q: [f64; 2]| q.map(|v| (v / 100.).floor() as i64);
                        if cell(p.point) != cell([at[0], at[1]]) {
                            self.position_serial = self
                                .position_serial
                                .checked_add(1)
                                .context("Charles append order exhausted")?;
                            p.order = self.position_serial;
                        }
                        p.point = [at[0], at[1]];
                        Some(Some(at[2]))
                    }
                    Ok(None) => Some(None),
                    Err(_) => None,
                };
                self.rail_heights.push((p.id, h));
            }
            self.positions.sort_unstable_by_key(|p| (p.order, p.id));
            source.survey.near_with_positions(
                view.point,
                view.radius * 1.25 + 40.,
                MAX_NEAR,
                &self.positions,
                |r| self.near.push(r),
            )?;
            self.generated
                .merge_near(&mut self.near, view.point, view.radius * 1.25 + 40.);
            // Existing actual Source tests compare the old materialized bank
            // bit-for-bit. Production retains only the compact ordinal recipe.
            #[cfg(test)] let mut reference:[Vec<Model>; sop_world::models::street_lamps::CLOSE_PARTS.len()]=std::array::from_fn(|_|Vec::new());
            let mut work = 0;
            let mut pending = 0;
            let mut close = 0;
            let mut replacements = 0;
            let mut facings = env.facing_roads().map(|g| facing::Batch::new(g, &self.near));
            for (ordinal, row) in self.near.iter().enumerate() {
                charge(&mut work)?;
                let mount = if row.kind==1 {env.wall_mount(row.point)} else {None};
                let row = &Row {point:mount.map_or(row.point,|[x,y,_,_]|[x,y]),..*row};
                let Some(below) = env.terrain(row.point) else {
                    pending += 1;
                    continue;
                };
                let k = source.models.metadata().kinds[row.kind as usize];
                let rail_state = if row.kind == 8 {
                    self.rail_heights
                        .iter()
                        .find(|(id, _)| *id == row.id)
                        .and_then(|(_, h)| *h)
                } else {
                    Some(None)
                };
                if rail_state.is_none() {
                    pending += 1;
                    continue;
                }
                let mut deck = self
                    .generated
                    .lamp(row.id)
                    .and_then(|l| l.deck)
                    .or_else(|| rail_state.flatten());
                let mut missing = false;
                let reach = if k.raise != 0. {
                    8
                } else if k.head >= 3. && deck.is_none() && !self.generated.on_bridge_road(row.point,&mut work)? {
                    2
                } else {
                    0
                };
                if reach > 0 && deck.is_none() {
                    'rings: for r in (0..=reach).step_by(2) {
                        for j in 0..if r == 0 { 1 } else { 8 } {
                            charge(&mut work)?;
                            let a = f64::from(j) * std::f64::consts::TAU / 8.;
                            let p = [
                                row.point[0] + a.cos() * f64::from(r),
                                row.point[1] + a.sin() * f64::from(r),
                            ];
                            match env.deck(p) {
                                Ok(Some(h)) => {
                                    deck = Some(h);
                                    break 'rings;
                                }
                                Ok(None) => (),
                                Err(_) => {
                                    missing = true;
                                    break 'rings;
                                }
                            }
                        }
                    }
                }
                if missing {
                    pending += 1;
                    continue;
                }
                let ground = if let Some([_,_,z,_])=mount {
                    z
                } else if k.raise != 0. {
                    below
                } else {
                    deck.unwrap_or(below)
                };
                let rise = if k.raise != 0. {
                    if deck.is_none() { k.raise } else { 0. }
                } else {
                    ground - below
                };
                let replacement = replacement_head(*row, ground+k.head, heads.clone(), &mut work)?;
                self.cable_state.append(
                    &source.survey,
                    *row,
                    self.generated
                        .lamp(row.id)
                        .filter(|l| l.row.kind == 7)
                        .map(|l| (l.anchors, l.owner_count())),
                    ground,
                    k.head,
                    replacement.is_some(),
                    |other, z| Ok(replacement_head(other, z, heads.clone(), &mut work)?.is_some()),
                    env,
                    &mut self.cables,
                )?;
                if let Some([x,y,z]) = replacement {
                    // The wire batch owns the housing, lens and cable. Keep the
                    // existing pool, shadow and halo together at the new lens.
                    let mut light = *row;
                    light.point = [x,y];
                    let floor = below + rise;
                    self.placed.push(Placed {
                        row: light, z: floor, angle: 0., known: false,
                        high: ground - below > 4., scale: (z-floor)/k.head,
                    });
                    let c = colour(&source.models, light);
                    ensure!(self.glows.len() < 8000, "lamp Source halo cap");
                    self.glows.push(Glow {
                        at: [x as f32,z as f32,-y as f32,2.24],
                        colour: [c[0]*k.glow as f32,c[1]*k.glow as f32,c[2]*k.glow as f32,0.],
                    });
                    replacements += 1;
                    continue;
                }
                let known = match (mount, &mut facings) {
                    (Some([_, _, _, angle]), _) => Some(angle),
                    (None, Some(batch)) => batch.angle(ordinal, &mut work)?,
                    (None, None) => env.facing(row.point, &mut work)?,
                };
                let scale = if k.pole && deck.is_none() && reach==0 && k.head>=3. && k.raise==0. {
                    match env.deck(row.point) {
                        Ok(Some(roof)) if roof-ground>2. => ((roof-ground-1.2)/k.head).min(1.),
                        Ok(_) => 1.,
                        Err(_) => {pending+=1; continue;}
                    }
                } else {1.};
                let placed = Placed {
                    row: *row,
                    z: ground,
                    angle: known.unwrap_or_else(|| hash_seed(seed(*row)) * std::f64::consts::TAU),
                    known: known.is_some(),
                    high: ground - below > 4.,
                    scale,
                };
                self.placed.push(Placed {
                    z: below + rise,
                    ..placed
                });
                #[cfg(feature="rapier-physics")] if self.post_is_down(*row){continue;}
                if let Some(m) = model(*row) {
                    let detailed = street
                        && (row.point[0] - view.point[0]).hypot(row.point[1] - view.point[1])
                            <= 40.
                        && close < 20
                        && source.models.mesh(m, true).is_some();
                    let c = colour(&source.models, *row);
                    let shape = if detailed && m == 0 && c == source.models.metadata().palette["SODIUM"].map(|v| v as f32) {
                        7
                    } else { m };
                    let part = source
                        .models
                        .meshes()
                        .iter()
                        .position(|p| p.info.model == shape && p.info.close == detailed)
                        .context("lamp actual canonical model")?;
                    ensure!(
                        self.parts[part].len() < if detailed { 20 } else { 4000 },
                        "lamp Source model cap"
                    );
                    let local=self.parts[part].len()as u32;
                    #[cfg(test)] reference[part].push(visible_model(&source.models,placed,detailed));
                    self.parts[part].push(PartRow{placed:u16::try_from(self.placed.len()-1).context("lamp same-gather placed ordinal")?,ground:placed.z});
                    if scale==1.&&m==0&&let Some(design)=sop_world::models::lamp_banners::at(row.point[0],row.point[1]){ensure!(self.banners.len()<sop_world::models::lamp_banners::CAPACITY,"complete Source banner capacity");self.banners.push(sop_world::models::lamp_banners::Banner{matrix:local,design,part:part as u8});}
                    close += usize::from(detailed);
                    let (si, co) = placed.angle.sin_cos();
                    // The spare glow component selects camera-facing optics on electric
                    // arm lamps only. The halo changes size continuously across the LOD.
                    let (diameter, gain, optics) = if street && m == 0 && lamp_districts() {
                        let distance = (row.point[0] - view.point[0]).hypot(row.point[1] - view.point[1]);
                        let t = ((distance as f32 - 10.) / 65.).clamp(0., 1.);
                        let sodium = c == source.models.metadata().palette["SODIUM"].map(|v| v as f32);
                        (1.85 + 1.2 * t, 1.05 + 0.3 * t, if sodium { 2. } else { 1. })
                    } else if detailed {
                        (4. * 0.56, 1.05, 0.)
                    } else {
                        (4., 2., 0.)
                    };
                    let info = &source.models.mesh(m, false).unwrap().info;
                    for g in &info.glows {
                        ensure!(self.glows.len() < 8000, "lamp Source halo cap");
                        self.glows.push(Glow {
                            at: [
                                (row.point[0] + g[0] * co + g[2] * si) as f32,
                                (placed.z + g[1]*scale) as f32,
                                (-row.point[1] - g[0] * si + g[2] * co) as f32,
                                diameter,
                            ],
                            colour: [
                                c[0] * k.glow as f32 * gain,
                                c[1] * k.glow as f32 * gain,
                                c[2] * k.glow as f32 * gain,
                                optics,
                            ],
                        });
                    }
                }
            }
            let mut offsets=[0u32; sop_world::models::street_lamps::CLOSE_PARTS.len()];let mut first=0;for(i,part)in self.parts.iter().enumerate(){offsets[i]=first;first+=part.len()as u32;}for row in &mut self.banners{row.matrix+=offsets[row.part as usize];}
            for ((p, n), mesh) in self.parts.iter().zip(&mut self.counts).zip(source.models.meshes()) {
                *n = p.len() as u32;
                for row in p{
                    let placed=*self.placed.get(usize::from(row.placed)).context("lamp part current placed ordinal")?;
                    self.models.push(visible_model(&source.models,Placed{z:row.ground,..placed},mesh.info.close));
                }
            }
            #[cfg(test)] {
                let expected:Vec<_>=reference.iter().flatten().copied().collect();
                assert_eq!(self.models.len(),expected.len());
                assert!(self.models.iter().flat_map(|m|m.matrix.iter().flatten()).map(|v|v.to_bits())
                    .eq(expected.iter().flat_map(|m|m.matrix.iter().flatten()).map(|v|v.to_bits())),"complete Source part/pose/order bits changed");
                let mut offset=0usize;
                for(i,part)in reference.iter().enumerate(){assert_eq!(self.counts[i]as usize,part.len());offset+=part.len();}
                assert_eq!(offset,self.models.len());
                assert!(self.banners.iter().all(|b|b.matrix<self.models.len()as u32));
            }
            self.status.parapet_rows = source.survey.relocated;
            self.status.parapet_ready = self
                .rail_heights
                .iter()
                .filter(|(_, h)| h.is_some())
                .count();
            self.status.parapet_pending = self.rail_heights.len() - self.status.parapet_ready;
            self.status.suppressed_rows = source.survey.suppressed;
            self.status.near = self.near.len();
            self.status.generated_ready = self
                .placed
                .iter()
                .filter(|p| p.row.id >= crate::native_generated_lamps::FIRST)
                .count();
            self.status.pending = pending;
            self.status.models = self.models.len();
            self.status.suspended_replacements = replacements;
            self.status.close = close;
            self.status.glows = self.glows.len();
            self.status.gathers = self
                .status
                .gathers
                .checked_add(1)
                .context("lamp gather serial")?;
            self.status.work = work;
            self.last = Some((view, now_ms, revision, owners, street, wire_revision));
        }
        self.pools.clear();
        for p in &self.placed {
            let row = p.row;
            #[cfg(feature="rapier-physics")] if self.post_is_down(row){continue;}
            let k = source.models.metadata().kinds[row.kind as usize];
            if (row.point[0] - view.point[0]).abs() > view.radius + k.r
                || (row.point[1] - view.point[1]).abs() > view.radius + k.r
            {
                continue;
            }
            let towards = (row.kind == 0 || row.kind == 1) && p.known;
            let dir = if towards {
                [p.angle.cos(), -p.angle.sin()]
            } else {
                [1., 0.]
            };
            let arm = if towards {
                source.models.metadata().pool.arm[row.kind as usize]
            } else {
                0.
            };
            let c = colour(&source.models, row);
            let strength = k.i as f32;
            self.pools.push(Pool {
                at: [
                    (row.point[0] + dir[0] * arm) as f32,
                    (-row.point[1] + dir[1] * arm) as f32,
                    p.z as f32,
                    f32::from(p.high) * 2. + if row.kind == 4 { 8. } else { 0. },
                ],
                shape: [
                    dir[0] as f32,
                    dir[1] as f32,
                    (k.r * if towards { 0.75 } else { 1. }) as f32,
                    (k.r * if towards { 1.25 } else { 1. }) as f32,
                ],
                colour: [
                    c[0] * strength,
                    c[1] * strength,
                    c[2] * strength,
                    if k.raise != 0. || k.head*p.scale < 3. {
                        0.
                    } else {
                        (k.head*p.scale) as f32
                    },
                ],
            });
        }
        let reference = env
            .terrain(view.point)
            .context("lamp map reference terrain pending")?;
        let high = self.pools.iter().any(|p| p.at[3] % 4. >= 2.);
        let input = Input::from_source_with_size(
            view.point,
            view.radius,
            view.box_xy,
            reference,
            on,
            seconds,
            high,
            map_size,
        )?;
        self.status.source_rows = source.survey.rows().len();
        self.status.pools = self.pools.len();
        self.status.high = self.pools.iter().filter(|p| p.at[3] % 4. >= 2.).count();
        self.input = Some(input);
        Ok(input)
    }
}


impl State{
 fn pool_placed<'a>(&'a self,source:&'a Prepared)->impl Iterator<Item=&'a Placed>+'a{
  self.placed.iter().filter(move |p|{
   #[cfg(feature="rapier-physics")] if self.post_is_down(p.row){return false;}
   let Some(view)=self.view else{return false;};let k=source.metadata().kinds[p.row.kind as usize];
   (p.row.point[0]-view.point[0]).abs()<=view.radius+k.r&&(p.row.point[1]-view.point[1]).abs()<=view.radius+k.r
  })
 }
 pub(crate) fn pool_sources<'a>(&'a self,source:&'a Prepared)->Result<impl Iterator<Item=(Row,bool,&'a Pool)>+'a>{
  ensure!(self.pool_placed(source).count()==self.pools.len(),"Source placed/pool exact order and complete count");
  Ok(self.pool_placed(source).zip(&self.pools).map(|(p,pool)|(p.row,p.high,pool)))
 }
 pub(crate) fn light_fx_lamps<'a>(&'a self,source:&'a Prepared)->Result<impl Iterator<Item=sop_render::light_fx::Lamp>+'a>{
  ensure!(self.pool_placed(source).count()==self.pools.len(),"Source LightFx placed/pool exact order");
  Ok(self.pool_placed(source).zip(&self.pools).filter_map(move |(p,pool)|{let k=source.metadata().kinds[p.row.kind as usize];(k.head*p.scale>=3.).then_some(sop_render::light_fx::Lamp{at:[p.row.point[0],p.row.point[1],p.z],head:k.head*p.scale,colour:pool.colour[..3].try_into().unwrap(),row:p.row.id})}))
 }
 pub(crate) fn close_candidates<'a>(&'a self,source:&'a Prepared)->Result<impl Iterator<Item=sop_render::lamp_shadows::close::Candidate>+'a>{
  Ok(self.pool_sources(source)?.enumerate().filter_map(move |(ordinal,(row,high,pool))|{
   let k=source.metadata().kinds[row.kind as usize];
   if k.head<3.||k.raise!=0.||high{return None;}
   Some(sop_render::lamp_shadows::close::Candidate{row:row.id,ordinal:ordinal as u32,point:row.point,radius:k.r*1.25,intensity:k.i,pool:*pool})
  }))
 }
 pub(crate) fn shadow_origin(row:Row)->crate::native_lamp_shadows::LampOrigin{if row.id<crate::native_generated_lamps::FIRST{crate::native_lamp_shadows::LampOrigin::Survey(row.id)}else{crate::native_lamp_shadows::LampOrigin::Generated(row.point.map(f64::to_bits),row.kind)}}
 pub(crate) fn visit_shadow_posts(&self,mut visit:impl FnMut(u32,crate::native_lamp_shadows::LampOrigin,[f64;2],f64)){for p in &self.placed{if !matches!(p.row.kind,0|2|3){continue;}#[cfg(feature="rapier-physics")]if self.post_is_down(p.row){continue;}visit(p.row.id,Self::shadow_origin(p.row),p.row.point,p.z);}}

}

#[cfg(all(test,feature="rapier-physics"))]
#[path="native_street_lamps/posts_tests.rs"]
mod posts_tests;


#[cfg(test)]
mod city_view_tests {
    use super::*;
    #[test]
    fn nearby_arm_lamps_share_optics_without_recolouring_other_fittings() {
        let east = Row { id: 1001, point: [-4354.12, 2293.02], kind: 0 };
        let west = Row { id: 64577, point: [-4375.1, 2333.2], kind: 0 };
        assert_eq!(palette_key(east, false), "NEUTRAL");
        assert_eq!(palette_key(west, false), "WARM");
        assert_eq!(palette_key(east, true), "SODIUM");
        assert_eq!(palette_key(east, true), palette_key(west, true));
        for kind in 1..=9 {
            let other = Row { kind, ..east };
            assert_eq!(palette_key(other, true), palette_key(other, false));
        }
    }

    #[test]
    fn smoothed_centre_follows_actor_and_invalidates_on_scene_change() {
        let mut state = State::new().unwrap();
        let camera = sop_core::Camera {
            eye: [20., 3., -15.], target: [0.;3], up: [0.,1.,0.], fov: 60., near: 0.1,
        };
        let actor = Actor { point: [50.,80.], velocity: [10.,0.], height: 100., lead: 0.5 };
        let v = state.view(1, actor, 1., None, true, 60., 1.5, 0.05).unwrap();
        let sample = state.city_view(1, camera, 430.);
        assert_eq!(sample, ([51.,80.], v.radius - 10.));
        assert!(state.models_above(1).is_some());
        assert!(state.models_above(2).is_none());
        state.view(1, actor, 1.8, None, false, 60., 1.5, 1.).unwrap();
        assert_eq!(state.models_above(1).unwrap().height, 180.);
        state.view(1, actor, 1.81, None, false, 60., 1.5, 1.).unwrap();
        assert!(state.models_above(1).is_none());
        assert_eq!(state.city_view(2, camera, 430.), ([20.,15.], 430.));
        state.view(1, actor, 1., Some([70.,90.]), false, 60., 1.5, 0.).unwrap();
        assert_eq!(state.city_view(1, camera, 430.).0, [70.,90.]);
    }
}
/// The exact Source lamp actor used by ordinary walking/driving publication.
pub(crate) fn player_point(game:&sop_core::play::Game)->[f64;2]{if game.driving{[game.car.x,game.car.y]}else{[game.walker.x,game.walker.y]}}
