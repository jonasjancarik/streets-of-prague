// Connected ordinary cycle presentation. Core owns cars, mounted clocks,
// ejection and bags. This owner survives GPU recreation and never creates GPU
// resources on a frame. Main supplies actual view/quality/night and aggregates
// the funded detailed cohort with the walking civilian in one renderer update.
use crate::{
    native_people_view::source_look,
    native_traffic::CyclePose,
};
use anyhow::{Context, Result, ensure};
use sop_core::{
    Camera,
    city_identity::CityActorId,
    crowd::Look as SourceLook,
    driving::{
        Car,
        cycle::{self, bags::Bag},
    },
    two_wheel::Kind,
};
use sop_render::{Renderer, city_cycles::CycleInstance, ground_bags, simple_people};
use sop_world::models::{
    ActionSample, Model, ModelIdentity,
    avatar::{
        AvatarAction, AvatarController, AvatarDrawPacket, AvatarIdleDraw, AvatarLook,
        AvatarVisualInput, PreparedAvatar,
    },
    cycles::{Detail, Key, PreparedCycles, PreparedParts},
    figure_parts::PreparedFigureParts,
};
use std::{mem::size_of, sync::Arc};
const MAX_CYCLES: usize = 1024;
const MAX_MOUNTED: usize = MAX_CYCLES;
const SIMPLE_RIDERS:usize=64;
const DETAILED_RIDERS:usize=48;
// Source64 fallback riders plus the independently owned local civilian cohort.
// Logical car/claim storage remains the actual1024 primary-car envelope.
const MAX_COHORT: usize = crate::native_people_view::MAX_PEOPLE+SIMPLE_RIDERS;
const FIRST_SEED: u64 = 104729;
#[cfg(not(target_arch="wasm32"))]
#[path="native_cycle_view/natural.rs"]
mod natural;
#[cfg(not(target_arch="wasm32"))]
#[path="native_cycle_view/motion.rs"]
mod motion;
pub type RoleVisit<'a>=dyn FnMut(bool,&mut dyn FnMut(sop_core::presentation::avatar_claims::Offer))->Result<()>+'a;
/// Borrowed scripted-observer metrics from the same natural_status producer.
/// This view carries no owners, buffers, mutation or diagnostic allocation.
#[cfg(not(target_arch="wasm32"))]
#[derive(Clone, Copy)]
pub(crate) struct ScriptedNatural {
    pub bank_bound: usize,
    pub controllers: usize,
    pub actual_cpu_bytes: usize,
    pub header_credit: usize,
    pub controller_credit: usize,
    pub all_donors: bool,
    pub global_roles: bool,
    pub selected_people: usize,
    pub inspector_selected: bool,
    pub foreground_priority: usize,
}
pub type OutfitResolver = fn(&[[f64; 3]], AvatarLook) -> i8;

/// Cold source resources. Neither the embedded source factories nor the real
/// FigureKit sidecar require an extra runtime asset or JavaScript bridge.
pub struct CycleAssets {
    pub bodies: Arc<PreparedCycles>,
    pub parts: Arc<PreparedParts>,
    pub ridden_wheels: Option<Arc<sop_world::models::cycles::RiddenWheels>>,
    pub figures: PreparedFigureParts,
    owner: ModelIdentity,
}
impl CycleAssets {
    pub fn prepare(model: &Model, figures_glb: &[u8]) -> Result<Arc<Self>> {Self::prepare_with_ridden(model,figures_glb,false)}
    pub fn prepare_with_ridden(model:&Model,figures_glb:&[u8],ridden:bool)->Result<Arc<Self>>{
        let bodies=Arc::new(PreparedCycles::prepare()?);
        let ridden_wheels=ridden.then(||sop_world::models::cycles::RiddenWheels::prepare(&bodies).map(Arc::new)).transpose()?;
        Ok(Arc::new(Self {
            bodies,
            ridden_wheels,
            parts: Arc::new(PreparedParts::prepare()?),
            figures: PreparedFigureParts::prepare(model, figures_glb)?,
            owner: model.identity(),
        }))
    }
    pub fn owns(&self, m: &Model) -> bool {
        m.owns(&self.owner)
    }
    pub fn supports(&self,model:&Model,look:SourceLook)->bool{
        self.owns(model)&&self.figures.owns(model)&&look.hex.iter().all(|&v|v<=0xffffff)
            &&AvatarLook::from_hex(look.hex,look.sleeves).is_ok_and(|v|v.validate().is_ok())
    }
    pub fn retained_bytes(&self) -> usize {
        size_of::<Self>()
            + self.bodies.retained_bytes()
            + self.ridden_wheels.as_ref().map_or(0,|w|w.retained_bytes()+2*size_of::<usize>())
            + self.parts.retained_bytes()
            + self.figures.retained_bytes()
            - size_of::<PreparedFigureParts>()
    }
}
#[derive(Clone, Copy)]
pub struct Input {
    pub camera: Camera,
    pub street: bool,
    /// Same actual modern-player presentation proof as the carried picture.
    pub bag_life_size: bool,
    /// Actual selected source tier. High is car30/avatar36, supplied by Main.
    pub car_reach: f64,
    pub avatar_reach: f64,
    pub avatar_budget: u8,
    /// Actual native source lamp-on decision, not inferred from a shader colour.
    pub night: bool,
}
impl Input {
    fn validate(self) -> Result<()> {
        ensure!(usize::from(self.avatar_budget)<=DETAILED_RIDERS,"actual Source avatar budget");
        ensure!(
            !self.bag_life_size || self.street,
            "life-size bags require a street presentation"
        );
        ensure!(
            self.camera
                .eye
                .into_iter()
                .chain(self.camera.target)
                .chain(self.camera.up)
                .all(f64::is_finite)
                && [self.car_reach, self.avatar_reach]
                    .into_iter()
                    .all(|v| v.is_finite() && v > 0. && v <= 10000.),
            "invalid native cycle view/camera/tier"
        );
        ensure!(
            glam::DVec3::from_array(self.camera.eye)
                .distance_squared(glam::DVec3::from_array(self.camera.target))
                > 1e-12,
            "native cycle camera direction is zero"
        );
        Ok(())
    }
}
#[derive(Clone, Copy, Default)]
pub struct Ready {
    pub frames: bool,
    pub simple: bool,
    pub bags: bool,
    pub detailed: bool,
}
impl Ready {
    pub fn from_renderer(r: &Renderer) -> Self {
        Self {
            frames: r.city_cycles_ready(),
            simple: r.simple_people_ready(),
            bags: r.ground_bags_ready(),
            detailed: r.city_avatars_ready() && r.city_avatar_status().capacity >= 2,
        }
    }
    pub fn basic(self) -> bool {
        self.frames && self.simple && self.bags
    }
}
#[derive(Clone, Copy, Debug)]
pub struct Claim {
    pub id: CityActorId,
    pub ordinal: u64,
    pub seed: u64,
}
// Keep the existing public caller path while sharing the ordinary person DTO.
pub use crate::native_people_view::PersonPose;
pub type DriverLookup<'a> = dyn Fn(&PersonPose) -> Option<(usize, Option<sop_world::models::avatar::AvatarSeat>)> + 'a;

// Poses change on every picture, but most pictures keep exactly the same
// full IDs in Source encounter order. Reuse only their sorted membership.
fn refresh_people(
    poses: &mut Vec<PersonPose>,
    sorted: &mut Vec<u64>,
    people: impl IntoIterator<Item = PersonPose>,
    limit: usize,
    cycles: &[u64],
) -> Result<()> {
    let mut same = poses.len() == sorted.len();
    let mut count = 0;
    for p in people {
        if count == limit {
            sorted.clear();
            anyhow::bail!("native extra Crowd capacity");
        }
        if let Some(old) = poses.get_mut(count) {
            same &= old.id == p.id;
            *old = p;
        } else {
            same = false;
            poses.push(p);
        }
        count += 1;
    }
    poses.truncate(count);
    if !same || count != sorted.len() {
        sorted.clear();
        sorted.extend(poses.iter().map(|p| p.id.encoded()));
        sorted.sort_unstable();
        if sorted.windows(2).any(|p| p[0] == p[1]) {
            sorted.clear();
            anyhow::bail!("duplicate native extra Crowd ID");
        }
    }
    // Rider claims can change independently of the pedestrian roster.
    let mut cycles = cycles.iter().copied().peekable();
    for &id in sorted.iter() {
        while cycles.next_if(|v| *v < id).is_some() {}
        ensure!(cycles.peek() != Some(&id), "same full ID owns a cycle and civilian picture");
    }
    Ok(())
}
struct Pending {
    claim: Claim,
    look: SourceLook,
    committed: bool,
}
#[derive(Clone, Copy)]
struct Slot {
    id: CityActorId,
    close: bool,
    look: Option<(SourceLook, AvatarLook)>,
    #[cfg(not(target_arch="wasm32"))]
    fallback: Option<simple_people::Coverage>,
}
impl Slot {
    fn new(id: CityActorId) -> Self {
        Self {
            id, close: false, look: None,
            #[cfg(not(target_arch="wasm32"))]
            fallback: None,
        }
    }
}
#[derive(Clone, Copy)]
struct Selected {
    id: CityActorId,
    key: Key,
    close: bool,
    next_in_group: usize,
}

// CarPool remembers first-seen body groups across frames. Thread this
// frame's rows through those groups in encounter order, without sorting
// the pose arrays used for drawing, transfers and full-ID validation.
fn grouped<'a>(selected: &'a [Selected], heads: &'a [usize; 20], order: &'a [usize])
    -> impl Iterator<Item = usize> + 'a
{
    order.iter().flat_map(move |&key| {
        let mut row = heads[key];
        std::iter::from_fn(move || {
            if row == usize::MAX { return None; }
            let current = row;
            row = selected[current].next_in_group;
            Some(current)
        })
    })
}
#[derive(Clone, Copy, Default, Debug, serde::Serialize)]
pub struct Status {
    pub frames: usize,
    pub fitted: usize,
    pub simple_riders: usize,
    pub detailed_riders: usize,
    pub detailed_people: usize,
    #[cfg(not(target_arch="wasm32"))]
    pub middle_people:usize,
    pub bags: usize,
    pub extra_people: usize,
    pub source_claims: u64,
    pub first_rider: Option<CityActorId>,
    pub ejected_person: Option<CityActorId>,
    pub detailed_actor: Option<CityActorId>,
}
struct Mounted { id:CityActorId, seed:u64, kind:Kind, weights:sop_world::models::avatar::MountedWeights }
struct Detailed {
    prepared: Arc<PreparedAvatar>,
    controller: AvatarController,
    packet: AvatarDrawPacket,
    visible: bool,
    look: Option<SourceLook>,
    outfit: i8,
    resolver: OutfitResolver,
    rebound: Option<(CityActorId, u32, u32)>,
}
pub struct CycleView {
    cycle_limit:usize,
    _memory:Option<sop_core::network::GraphMemory>,
    pub assets: Arc<CycleAssets>,
    slots: Vec<Option<Slot>>,
    slot_indices:std::collections::HashMap<CityActorId,usize>,
    free_slots:Vec<usize>,
    people_slots: Vec<Option<Slot>>,
    crowd_ids: Vec<u64>,
    cohort_limit: usize,
    include_ambient: bool,
    pub shared_systems:[Option<usize>;2],
    poses: Vec<CyclePose>,
    people: Vec<PersonPose>,
    selected: Vec<Selected>,
    ids: Vec<u64>,
    group_order: [usize; 20],
    group_heads: [usize; 20],
    group_count: usize,
    pending: Vec<Pending>,
    claims_finished: bool,
    input: Option<Input>,
    // Source accepts exactly 1 or 1.35 for rig evaluation. Narrow only
    // when writing a render instance, never round-trip through f32.
    figure_size: f64,
    ready: Ready,
    next_ordinal: u64,
    first_rider: Option<CityActorId>,
    ejected_person: Option<CityActorId>,
    frames: Vec<CycleInstance>,
    simple: Vec<simple_people::Instance>,
    #[cfg(not(target_arch="wasm32"))]
    deferred: Option<usize>,
    #[cfg(not(target_arch="wasm32"))]
    shadow_only: usize,
    #[cfg(not(target_arch="wasm32"))]
    pub(crate) middle:simple_people::middle::Selection,
    #[cfg(not(target_arch="wasm32"))]
    motion: motion::Motion,
    bags: Vec<ground_bags::Instance>,
    worn: Vec<ground_bags::Worn>,
    detailed: Detailed,
    mounted:Vec<Option<Mounted>>,
    mounted_evaluator:sop_world::models::avatar::AvatarEvaluator,
    mounted_packets:Vec<(CityActorId,AvatarDrawPacket)>,
    gameplay_elapsed:Option<f64>,
    status: Status,
    random: sop_core::random::SessionRandom,
    /// One controlled-picture receipt, paid inside size_of::<Self>() of the
    /// existing coordinator invoice (population_bytes); no per-actor registry.
    player_picture: Option<PlayerPicture>,
    #[cfg(not(target_arch="wasm32"))]
    natural:Option<Box<natural::Cohort>>,
    #[cfg(not(target_arch="wasm32"))]
    original:Option<Arc<crate::native_avatar_donor_data::Original>>,
    parked_memory:Option<sop_world::streaming::TemporaryCpu>,
    // Browser picture rows/controllers belong to the same Cache as their
    // immutable models, rather than consuming the semantic City Graph. Last
    // field: all actual picture storage is destroyed before its loan refunds.
    #[cfg(any(target_arch="wasm32",test))]
    cache_memory:Option<sop_world::streaming::TemporaryCpu>,
}
/// The SELF cycle packet the bank actually committed: ID, exact frame and the
/// renderer that holds it. Cleared before every publication attempt.
struct PlayerPicture {
    id: CityActorId,
    frame: [[f32; 4]; 4],
    owner: sop_render::RendererOwner,
}
fn key_slot(key:Key)->usize{key.picture_slot()}
// CarPool.render: front lamps use bit16, normal tail32, braking tail64.
// A loose stopped picture has neither ignition nor braking lamps. CyclePose
// currently has no burnt/broken producer; those remain explicit material gaps.
fn lamp_flags(night: bool, loose: bool, braking: bool, speed: f64) -> u32 {
    let on = night && !(loose && speed < 0.5);
    u32::from(on) * 16
        + if braking && !loose {
            64
        } else {
            u32::from(on) * 32
        }
}
impl CycleView {
    pub(crate) fn reset_scene(&mut self,budget:Option<&sop_core::network::GraphBudget>)->Result<()>{
        let _overlap=budget.map(|b|b.reserve_memory(PreparedAvatar::CONTROLLER_BYTES)).transpose()?;
        let controller=self.detailed.prepared.civilian_controller(2,0)?;let packet=self.detailed.prepared.pose(&controller)?;
        self.detailed.controller=controller;self.detailed.packet=packet;
        #[cfg(not(target_arch="wasm32"))]
        if let Some(n)=&mut self.natural{n.reset(&self.detailed.prepared)?;}
        #[cfg(not(target_arch="wasm32"))]
        {self.middle.reset(); self.deferred=None; self.shadow_only=0; self.motion.clear();}
        self.mounted.iter_mut().for_each(|p|*p=None);self.mounted_packets.clear();self.gameplay_elapsed=None;
        self.slot_indices.clear();self.free_slots.clear();self.free_slots.extend((0..self.cycle_limit).rev());self.slots.fill(None);self.people_slots.fill(None);self.crowd_ids.clear();self.poses.clear();self.people.clear();self.selected.clear();self.ids.clear();self.pending.clear();self.frames.clear();self.simple.clear();self.bags.clear();self.worn.clear();self.group_count=0;self.claims_finished=true;self.input=None;self.next_ordinal=0;self.first_rider=None;self.ejected_person=None;self.detailed.visible=false;self.detailed.look=None;self.detailed.rebound=None;self.status=Default::default();self.random=Default::default();self.player_picture=None;Ok(())
    }
    /// Census-funded logical Moto CPU rows. This does not enlarge mounted
    /// people, packet banks, a model cache, GPU buffers or the physical union.
    pub fn prepare_parked<T>(&mut self,cache:&sop_world::streaming::Cache<T>,motos:usize)->Result<bool>{
        #[cfg(any(target_arch="wasm32",test))]
        ensure!(self.cache_memory.as_ref().is_none_or(|m|cache.owns_temporary_cpu(m)),"cycle picture growth same Cache");
        let required=MAX_CYCLES.checked_add(motos).context("parked Moto census overflow")?;
        if required<=self.cycle_limit{return Ok(true);}
        let buckets=required.checked_mul(8).map(|n|n.div_ceil(7)).and_then(usize::checked_next_power_of_two).context("parked Moto lookup size")?;
        let bytes=required*(size_of::<Option<Slot>>()+size_of::<Option<Mounted>>()+size_of::<usize>()+size_of::<CyclePose>()+size_of::<Selected>()+size_of::<u64>()+size_of::<CycleInstance>())+buckets*(size_of::<(CityActorId,usize)>()+1)+128;
        let Some(memory)=cache.reserve_temporary_cpu(bytes)else{return Ok(false);};
        // Keep the new credit even on allocator failure after partial growth;
        // accepted old values remain valid and no scene is published on error.
        let _old_memory=self.parked_memory.replace(memory);
        self.slots.try_reserve_exact(required-self.slots.len())?;self.slots.resize(required,None);
        self.mounted.try_reserve_exact(required-self.mounted.len())?;self.mounted.resize_with(required,||None);
        self.free_slots.try_reserve_exact(required-self.free_slots.len())?;
        self.free_slots.extend((self.cycle_limit..required).rev());
        self.poses.try_reserve_exact(required-self.poses.len())?;
        self.selected.try_reserve_exact(required-self.selected.len())?;
        self.ids.try_reserve_exact(required-self.ids.len())?;
        self.frames.try_reserve_exact(required-self.frames.len())?;
        self.slot_indices.try_reserve(required-self.slot_indices.len())?;
        ensure!(self.slot_indices.capacity()<=buckets,"parked Moto actual lookup invoice");
        ensure!([self.slots.capacity(),self.mounted.capacity(),self.free_slots.capacity(),self.poses.capacity(),self.selected.capacity(),self.ids.capacity(),self.frames.capacity()].into_iter().all(|n|n<=required),"parked Moto actual vector invoice");
        self.cycle_limit=required;Ok(true)
    }
    /// Actual funded combined people/rider cohort of this owner.
    pub fn parked_credit_bytes(&self)->usize{self.parked_memory.as_ref().map_or(0,|p|p.bytes())}
    pub fn people_capacity(&self)->usize { self.cohort_limit }
    pub const fn capacity_bytes()->usize { Self::population_bytes(MAX_COHORT) }
    #[cfg(not(target_arch="wasm32"))]
    pub(crate) const fn source_population_fixed_bytes(cohort:usize)->usize{Self::population_bytes(cohort)+natural::Cohort::header_bytes()}
    pub const fn population_bytes(cohort: usize)->usize {
        #[cfg(not(target_arch="wasm32"))]
        let middle=simple_people::middle::Selection::BYTES + motion::Motion::bytes(cohort - SIMPLE_RIDERS);
        #[cfg(target_arch="wasm32")]
        let middle=0;
        middle+size_of::<Self>() + MAX_CYCLES*size_of::<usize>() + 2048*(size_of::<(CityActorId,usize)>()+1)+32
            +MAX_CYCLES*(size_of::<Option<Slot>>()+size_of::<CyclePose>()+size_of::<Selected>()+size_of::<u64>()+size_of::<CycleInstance>())
            +(cohort-SIMPLE_RIDERS)*(size_of::<PersonPose>()+size_of::<Option<Slot>>()+8)+MAX_MOUNTED*size_of::<Pending>()
            +(cohort+2)*size_of::<simple_people::Instance>()+128*size_of::<ground_bags::Instance>()+DETAILED_RIDERS*size_of::<ground_bags::Worn>()
            +PreparedAvatar::CONTROLLER_BYTES-size_of::<AvatarController>()
            +MAX_CYCLES*size_of::<Option<Mounted>>()
            +DETAILED_RIDERS*size_of::<(CityActorId,AvatarDrawPacket)>()
            +PreparedAvatar::CONTROLLER_BYTES-size_of::<sop_world::models::avatar::AvatarEvaluator>()
    }
    pub fn new_bounded(assets:Arc<CycleAssets>,model:&Model,prepared:Arc<PreparedAvatar>,resolver:OutfitResolver,budget:&sop_core::network::GraphBudget)->Result<Self>{
        let memory=budget.reserve_memory(Self::capacity_bytes())?;
        let mut view=Self::new(assets,model,prepared,resolver)?;
        ensure!(view.retained_bytes()<=Self::capacity_bytes(),"actual cycle/cohort coordinator invoice");
        view._memory=Some(memory);Ok(view)
    }
    #[cfg(not(target_arch="wasm32"))]
    /// The street's fourteen people, for pictures drawn elsewhere.
    pub(crate) fn donor(&self, choice: usize) -> Option<&PreparedAvatar> { self.natural.as_ref()?.donor_source(choice) }
    #[cfg(not(target_arch="wasm32"))]
    pub fn new_source_bounded(assets:Arc<CycleAssets>,model:&Model,prepared:Arc<PreparedAvatar>,resolver:OutfitResolver,budget:&sop_core::network::GraphBudget)->Result<Self>{let mut view=Self::new_bounded(assets,model,prepared,resolver,budget)?;view.natural=Some(natural::Cohort::new(budget)?);Ok(view)}
    #[cfg(not(target_arch="wasm32"))]
    pub(crate) fn new_population(assets: Arc<CycleAssets>, model: &Model, prepared: Arc<PreparedAvatar>,
        resolver: OutfitResolver, crowd_capacity: usize, budget: &sop_core::network::GraphBudget) -> Result<Self> {
        let cohort = crowd_capacity.checked_add(SIMPLE_RIDERS).context("Source combined cohort overflow")?;
        ensure!(cohort + 2 <= simple_people::MAX_SOURCE_INSTANCES, "Source combined people capacity");
        let memory = budget.reserve_memory(Self::population_bytes(cohort))?;
        let mut view = Self::new_configured(assets, model, prepared, resolver, cohort, true)?;
        ensure!(view.retained_bytes() <= Self::population_bytes(cohort), "Source cycle/full Crowd invoice");
        view._memory = Some(memory);
        #[cfg(not(target_arch="wasm32"))]
        {view.natural=Some(natural::Cohort::new(budget)?);ensure!(view._memory.as_ref().unwrap().bytes()+view.natural.as_ref().unwrap().fixed_credit()==Self::source_population_fixed_bytes(cohort),"complete Source M013 fixed owner invoice");}
        Ok(view)
    }
    #[cfg(any(target_arch="wasm32",test))]
    pub(crate) fn new_population_cached<T>(assets:Arc<CycleAssets>,model:&Model,prepared:Arc<PreparedAvatar>,
        resolver:OutfitResolver,crowd_capacity:usize,cache:&sop_world::streaming::Cache<T>)->Result<Self>{
        let cohort=crowd_capacity.checked_add(SIMPLE_RIDERS).context("Source combined cohort overflow")?;
        ensure!(cohort.checked_add(2).is_some_and(|n|n<=simple_people::MAX_SOURCE_INSTANCES),"Source combined people capacity");
        let memory=cache.reserve_temporary_cpu(Self::population_bytes(cohort)).context("Source cycle/full Crowd picture Cache prepayment")?;
        let mut view=Self::new_configured(assets,model,prepared,resolver,cohort,true)?;
        ensure!(view.retained_bytes()<=memory.bytes(),"Source cycle/full Crowd picture invoice");
        view.cache_memory=Some(memory);Ok(view)
    }
    #[cfg(any(target_arch="wasm32",test))]
    pub(crate) fn cache_credit_bytes(&self)->usize{self.cache_memory.as_ref().map_or(0,|p|p.bytes())}
    /// Cold same-donor owner. Every eligible actual M013 occupant shares one
    /// evaluator and prepaid packets; other donors keep the genuine FigureKit
    /// fallback. Per-identity mounted weights never allocate a controller.
    pub fn new(
        assets: Arc<CycleAssets>,
        model: &Model,
        prepared: Arc<PreparedAvatar>,
        resolver: OutfitResolver,
    ) -> Result<Self> {
        Self::new_configured(assets, model, prepared, resolver, MAX_COHORT, false)
    }
    fn new_configured(assets: Arc<CycleAssets>, model: &Model, prepared: Arc<PreparedAvatar>,
        resolver: OutfitResolver, cohort: usize, include_ambient: bool) -> Result<Self> {
        ensure!(
            assets.owns(model) && prepared.source.choice.index() == 9,
            "native cycle FigureKit/M013 owner mismatch"
        );
        let controller = prepared.civilian_controller(2, 0)?;
        let packet = prepared.pose(&controller)?;
        let mut slot_indices=std::collections::HashMap::new();slot_indices.try_reserve(MAX_CYCLES)?;
        ensure!(slot_indices.capacity()<=2048,"cycle full-ID index invoice");
        let mut slots = Vec::with_capacity(MAX_CYCLES);
        slots.resize(MAX_CYCLES, None);
        Ok(Self {
            _memory:None,cycle_limit:MAX_CYCLES,parked_memory:None,
            assets,
            slots, slot_indices, free_slots:(0..MAX_CYCLES).rev().collect(), people_slots: vec![None; cohort-SIMPLE_RIDERS], crowd_ids: Vec::with_capacity(cohort-SIMPLE_RIDERS),
            cohort_limit: cohort, include_ambient,
            shared_systems:[None;2],
            poses: Vec::with_capacity(MAX_CYCLES),
            people: Vec::with_capacity(cohort-SIMPLE_RIDERS),
            selected: Vec::with_capacity(MAX_CYCLES),
            ids: Vec::with_capacity(MAX_CYCLES),
            group_order: [0; 20],
            group_heads: [usize::MAX; 20],
            group_count: 0,
            pending: Vec::with_capacity(MAX_MOUNTED),
            claims_finished: true,
            input: None,
            figure_size: 1.35,
            ready: Ready::default(),
            next_ordinal: 0,
            first_rider: None,
            ejected_person: None,
            frames: Vec::with_capacity(MAX_CYCLES),
            // Genuine NPC/ejected cohort plus one separately owned SELF slot.
            simple: Vec::with_capacity(cohort + 2),
            #[cfg(not(target_arch="wasm32"))]
            deferred: None,
            #[cfg(not(target_arch="wasm32"))]
            shadow_only: 0,
            #[cfg(not(target_arch="wasm32"))]
            middle:Default::default(),
            #[cfg(not(target_arch="wasm32"))]
            motion: motion::Motion::new(cohort - SIMPLE_RIDERS),
            bags: Vec::with_capacity(128),
            worn:Vec::with_capacity(DETAILED_RIDERS),
            mounted:(0..MAX_CYCLES).map(|_|None).collect(),
            mounted_evaluator:prepared.clips.evaluator(&prepared.source)?,
            mounted_packets:Vec::with_capacity(DETAILED_RIDERS),
            gameplay_elapsed:None,
            detailed: Detailed {
                prepared,
                controller,
                packet,
                visible: false,
                look: None,
                outfit: -1,
                resolver,
                rebound: None,
            },
            status: Status::default(),
            random: Default::default(),
            player_picture: None,
            #[cfg(not(target_arch="wasm32"))]
            natural:None,
            #[cfg(not(target_arch="wasm32"))]
            original:None,
            #[cfg(any(target_arch="wasm32",test))]
            cache_memory:None,
        })
    }
    #[cfg(not(target_arch = "wasm32"))]
    pub(crate) fn motion_example(&self) -> Option<(u64, [f64; 2], [f64; 2])> {
        use simple_people::Coverage;
        let (row, (p, _)) = self.people.iter().zip(&self.people_slots).enumerate()
            .filter(|(_, (p, slot))| !p.held && slot.as_ref().is_some_and(|s| {
                s.id == p.id && (s.close || s.fallback == Some(Coverage::Visible))
            }))
            .min_by_key(|(_, (p, _))| p.id.encoded())?;
        let [x, y, _] = p.transform.origin;
        let [u, v, _] = self.motion.walker(row, p).unwrap_or(p.transform).origin;
        Some((p.id.encoded(), [x, y], [u, v]))
    }

    /// Call immediately before planning this refresh, while both arrays still
    /// hold the previous accepted picture's unmodified physical endpoints.
    #[cfg(not(target_arch="wasm32"))]
    pub(crate) fn set_motion_sample(&mut self, sample: Option<(u32, u64, f64, u64)>) {
        self.motion.begin(sample, self.input, &self.people, &self.poses);
    }

    #[cfg(not(target_arch="wasm32"))]
    pub(crate) fn pedestrian_picture(&self, row: usize, id: CityActorId, revision: sop_core::crowd::PoseRevision)
        -> Option<sop_core::presentation::Transform> {
        let p = self.people.get(row).filter(|p| p.id == id && p.revision == revision)?;
        self.motion.walker(row, p)
    }

    #[cfg(not(target_arch="wasm32"))]
    pub(crate) fn cycle_picture(&self, id: CityActorId) -> Option<sop_core::presentation::Transform> {
        self.motion.cycle_picture(id, &self.poses)
    }

    /// Readonly SELF receipt (Source CarPool.matrixOf): the exact frame the
    /// last successful publication committed for this ID, only while that
    /// same renderer is current and its committed cycle ids still hold it.
    /// Native indicator consumer only; the browser host shares this file.
    #[cfg_attr(target_arch = "wasm32", allow(dead_code))]
    pub fn player_picture(&self, r: &Renderer, id: CityActorId) -> Option<[[f32; 4]; 4]> {
        let p = self.player_picture.as_ref()?;
        (p.id == id && p.owner.current(r) && r.cycle_light_picture(id).unwrap_or(false))
            .then_some(p.frame)
    }
    fn select(&mut self, p: CyclePose, input: Input) -> Result<Selected> {
        let index=if let Some(&i)=self.slot_indices.get(&p.id){i}else{
            let i=self.free_slots.pop().context("native cycle full-ID capacity")?;
            ensure!(self.slot_indices.len()<self.cycle_limit,"native cycle active memberships");
            self.slot_indices.insert(p.id,i);i
        };
        let entry = self.slots[index].get_or_insert(Slot::new(p.id));
        if entry.id != p.id {
            *entry = Slot::new(p.id);
        }
        let reach = input.car_reach * if entry.close { 1.15 } else { 1. };
        let distance = (p.x - input.camera.eye[0]).powi(2) + (p.y + input.camera.eye[2]).powi(2);
        ensure!(distance.is_finite(), "native cycle distance overflow");
        entry.close = p.paint[3]!=2.&&input.street && distance < reach * reach;
        Ok(Selected {
            id: p.id,
            key: Key {
                kind: p.kind,
                courier: p.courier,
                detail: if entry.close {
                    Detail::Fitted
                } else {
                    Detail::Overhead
                },
            },
            close: entry.close,
            next_in_group: usize::MAX,
        })
    }
    /// Source groups retain first-seen key order, then genuine car order within
    /// each body key. Stage claims here; commit through each actual mutable owner
    /// before refreshing its CyclePose. This never borrows a snapshot and car
    /// mutably at once, nor chooses a seed from an actor ID.
    pub fn plan_claims(
        &mut self,
        poses: impl IntoIterator<Item = CyclePose>,
        input: Input,
        ready: Ready,
    ) -> Result<()> {
        self.plan_claims_with_life_size(poses, input, ready, input.street)
    }
    /// Source Photo may request fitted geometry while retaining overhead figure scale.
    pub fn plan_claims_with_life_size(
        &mut self,
        poses: impl IntoIterator<Item = CyclePose>,
        input: Input,
        ready: Ready,
        life_size: bool,
    ) -> Result<()> {
        ensure!(self.claims_finished, "unfinished native cycle claims");
        input.validate()?;
        self.figure_size = if life_size { 1. } else { 1.35 };
        // Only a completed plan certifies the retained sorted full-ID set.
        // Consume that certificate even if this call fails halfway through.
        // Camera hysteresis, grouping and claims still run on every pose.
        let prior=self.input.take().is_some();
        self.poses.clear();
        for p in poses {
            ensure!(
                self.poses.len() < self.cycle_limit,
                "native cycle cohort capacity"
            );
            ensure!(
                [p.x, p.y, p.height, p.h].into_iter().all(f64::is_finite),
                "invalid native cycle source pose"
            );
            self.poses.push(p);
        }
        let same=prior && self.poses.len()==self.selected.len()
            && self.poses.iter().zip(&self.selected).all(|(p,s)|p.id==s.id);
        if !same {
            self.ids.clear();
            self.ids.extend(self.poses.iter().map(|p|p.id.encoded()));
            self.ids.sort_unstable();
            ensure!(self.ids.windows(2).all(|p|p[0]!=p[1]),"duplicate native cycle owner");
            self.slot_indices.retain(|id,index|{
                let keep=self.ids.binary_search(&id.encoded()).is_ok();
                if !keep{
                    self.slots[*index]=None;
                    self.mounted[*index]=None;
                    self.free_slots.push(*index);
                }
                keep
            });
        }
        ensure!(
            self.poses.iter().filter(|p| p.rider.is_some()).count() <= MAX_MOUNTED,
            "native mounted rider preview capacity"
        );
        self.selected.clear();
        self.group_heads.fill(usize::MAX);
        let mut tails = [usize::MAX; 20];
        for i in 0..self.poses.len() {
            let s = self.select(self.poses[i], input)?;
            let key = key_slot(s.key);
            if tails[key] == usize::MAX {
                self.group_heads[key] = i;
                if !self.group_order[..self.group_count].contains(&key) {
                    self.group_order[self.group_count] = key;
                    self.group_count += 1;
                }
            } else {
                self.selected[tails[key]].next_in_group = i;
            }
            tails[key] = i;
            self.selected.push(s);
        }
        self.pending.clear();
        if ready.basic() && ready.detailed && input.street {
            for i in grouped(&self.selected, &self.group_heads, &self.group_order[..self.group_count]) {
                let p = &self.poses[i];
                if !self.selected[i].close {
                    continue;
                }
                let Some(rider) = p.rider.filter(|r| r.seed.is_none()) else {
                    continue;
                };
                let ordinal = self
                    .next_ordinal
                    .checked_add(self.pending.len() as u64)
                    .context("native rider ordinal overflow")?;
                let seed = ordinal
                    .checked_add(1)
                    .and_then(|v| v.checked_mul(104729))
                    .filter(|v| *v <= 9007199254740991)
                    .context("native rider source seed overflow")?;
                ensure!(
                    self.pending.len() < MAX_MOUNTED,
                    "native cycle claim capacity"
                );
                self.pending.push(Pending {
                    claim: Claim {
                        id: p.id,
                        ordinal,
                        seed,
                    },
                    look: rider.look,
                    committed: false,
                });
            }
        }
        self.input = Some(input);
        self.ready = ready;
        self.claims_finished = false;
        Ok(())
    }
    pub fn claims(&self) -> impl Iterator<Item = Claim> + '_ {
        self.pending.iter().map(|p| p.claim)
    }
    /// Call in NativeTraffic/NativeMotion::visit_cycle_cars_mut. An unrelated car
    /// is a no-op; a requested car must still hold the very same actual rider.
    pub fn commit_claim(&mut self, id: CityActorId, car: &mut Car) -> Result<()> {
        let Some(p) = self.pending.iter_mut().find(|p| p.claim.id == id) else {
            return Ok(());
        };
        ensure!(
            !self.claims_finished && !p.committed,
            "duplicate/late native rider claim"
        );
        let rider = car
            .cycle_rider()
            .context("native claimed car lost its rider")?;
        ensure!(
            rider.look == p.look && rider.seed.is_none(),
            "native rider changed before actual claim"
        );
        ensure!(
            car.claim_cycle_rider_seed(p.claim.ordinal)
                .map_err(|e| anyhow::anyhow!("source rider claim: {e:?}"))?
                == Some(p.claim.seed),
            "native source rider seed mismatch"
        );
        p.committed = true;
        Ok(())
    }
    pub fn finish_claims(&mut self) -> Result<()> {
        ensure!(
            !self.claims_finished && self.pending.iter().all(|p| p.committed),
            "native rider claim owner missing"
        );
        for p in &self.pending {
            if p.claim.ordinal == 0 {
                ensure!(p.claim.seed == FIRST_SEED, "first source rider identity");
                self.first_rider = Some(p.claim.id);
            }
        }
        self.next_ordinal += self.pending.len() as u64;
        self.claims_finished = true;
        Ok(())
    }
    /// Call ONLY from the actual typed car-to-person ejection event. The car
    /// continues as a loose frame; this is a different actual person lease.
    pub fn transfer_ejected(&mut self, car: CityActorId, person: CityActorId) -> Result<()> {
        ensure!(car != person, "ejected person cannot alias cycle lease");
        if self.first_rider == Some(car) {
            ensure!(
                self.ejected_person.is_none_or(|old| old == person),
                "first rider already transferred to another person"
            );
            self.ejected_person = Some(person);
        }
        Ok(())
    }
    /// Supply fresh post-clock/post-claim poses in the SAME genuine owner order.
    /// Core Ride remains the sole cadence/footDown clock and crank phase owner.
    pub fn update(
        &mut self,
        model: &Model,
        poses: impl IntoIterator<Item = CyclePose>,
        bags: &[Bag],
        dt: f64,
    ) -> Result<()> {
        self.update_with_people(model, poses, std::iter::empty(), bags, dt)
    }
    pub fn update_with_people(
        &mut self,
        model: &Model,
        poses: impl IntoIterator<Item = CyclePose>,
        people: impl IntoIterator<Item = PersonPose>,
        bags: &[Bag],
        dt: f64,
    ) -> Result<()> {
        self.update_with_people_and_areas(model,poses,people,bags,dt,&mut|_,_,lamps|Ok(lamps))
    }
    /// Real Source CarPool area before upload, using the same full ID and
    /// f64 body centre; no pose, rider clock or ownership copy is retained.
    pub fn update_with_people_and_areas(
        &mut self,model:&Model,poses:impl IntoIterator<Item=CyclePose>,
        people:impl IntoIterator<Item=PersonPose>,bags:&[Bag],dt:f64,
        pack:&mut impl FnMut(CityActorId,[f64;2],u32)->Result<u32>,
    )->Result<()> {
        self.update_with_people_areas_and_umbrella(model,poses,people,bags,dt,pack,None)
    }
    #[allow(clippy::too_many_arguments,reason="Same people/controller/area picture with the genuine umbrella target")]
    pub fn update_with_people_areas_and_umbrella(&mut self,model:&Model,poses:impl IntoIterator<Item=CyclePose>,people:impl IntoIterator<Item=PersonPose>,bags:&[Bag],dt:f64,pack:&mut impl FnMut(CityActorId,[f64;2],u32)->Result<u32>,umbrella:Option<CityActorId>)->Result<()> {
        self.update_with_people_areas_and_hands(model,poses,people,bags,dt,pack,&mut|p|Ok(umbrella==Some(p.id)))
    }
    #[allow(clippy::too_many_arguments,reason="One same-epoch Source body/people/area picture and current roof eligibility")]
    pub fn update_with_people_areas_and_hands(&mut self,model:&Model,poses:impl IntoIterator<Item=CyclePose>,people:impl IntoIterator<Item=PersonPose>,bags:&[Bag],dt:f64,pack:&mut impl FnMut(CityActorId,[f64;2],u32)->Result<u32>,umbrella:&mut impl FnMut(&PersonPose)->Result<bool>)->Result<()>{
        self.update_global_people(model,Some(poses),people,bags,dt,pack,umbrella,&mut|_,_|Ok(()),&|_|None)
    }
    #[allow(clippy::too_many_arguments,reason="One same-epoch Source picture, current umbrella eligibility and readonly role offers")]
    pub fn update_global_people(&mut self,model:&Model,poses:Option<impl IntoIterator<Item=CyclePose>>,people:impl IntoIterator<Item=PersonPose>,bags:&[Bag],dt:f64,pack:&mut impl FnMut(CityActorId,[f64;2],u32)->Result<u32>,umbrella:&mut impl FnMut(&PersonPose)->Result<bool>,roles:&mut RoleVisit<'_>,driver:&DriverLookup<'_>)->Result<()>{
        #[cfg(target_arch="wasm32")]
        let _=&roles;
        ensure!(
            self.claims_finished && self.assets.owns(model),
            "native cycle frame/figure owner mismatch"
        );
        ensure!(dt.is_finite() && dt >= 0., "invalid native cycle visual dt");
        let input = self.input.context("plan actual cycle view before update")?;
        #[cfg(not(target_arch="wasm32"))]
        let mut exiting = false;
        let people = people.into_iter().filter_map(|mut p| {
            if let Some((choice,_seat))=driver(&p) {
                #[cfg(not(target_arch="wasm32"))]
                { exiting |= _seat.is_some(); }
                p.appearance.choice=choice;
            }
            (self.include_ambient || !p.is_ambient()).then_some(p)
        });
        refresh_people(&mut self.people, &mut self.crowd_ids, people, self.cohort_limit-SIMPLE_RIDERS, &self.ids)?;
        if let Some(poses) = poses {
            self.poses.clear();
            for p in poses {
                ensure!(
                    self.poses.len() < self.selected.len(),
                    "native cycle cohort grew after claim plan"
                );
                let s = self.selected[self.poses.len()];
                ensure!(
                    s.id == p.id && s.key.kind == p.kind && s.key.courier == p.courier,
                    "native cycle cohort changed after claim plan"
                );
                self.poses.push(p);
            }
        } else {
            // The exclusive redraw has not changed any rider since planning.
            ensure!(self.pending.is_empty(), "fresh poses required after native rider claims");
        }
        ensure!(
            self.poses.len() == self.selected.len() && bags.len() <= 128,
            "native cycle/bag frame capacity"
        );
        for pending in &self.pending {
            ensure!(
                self.poses.iter().any(|p| p.id == pending.claim.id
                    && p.rider.is_some_and(
                        |r| r.seed == Some(pending.claim.seed) && r.look == pending.look
                    )),
                "fresh native rider pose did not receive committed claim"
            );
        }
        ensure!(self.people.len()+SIMPLE_RIDERS<=self.cohort_limit || !self.include_ambient,"native Source simple cohort owner");
        self.frames.clear();
        self.simple.clear();
        #[cfg(not(target_arch="wasm32"))]
        self.middle.begin();
        self.bags.clear();
        self.worn.clear();
        let mut detailed = false;
        #[cfg(not(target_arch="wasm32"))]
        {let exit=self.ejected_instance().is_some();if let Some(n)=&mut self.natural{n.driver_exit=exit;n.prepare(&self.detailed.prepared,&self.people,&mut self.people_slots,driver,&self.poses,&self.selected,&self.group_heads,&self.group_order[..self.group_count],input,self.ready,roles)?;}}
        let mut detailed_ids=[None;DETAILED_RIDERS];let mut simple_ids=[None;SIMPLE_RIDERS];
        let mut detailed_count=0;let mut simple_count=0;
        let budget=usize::from(input.avatar_budget).saturating_sub(usize::from(self.ejected_person.is_some()));
        // CarPool.render visits body keys in first-seen order; budget selection
        // must use that same order even though body buffers retain their IDs.
        for i in grouped(&self.selected, &self.group_heads, &self.group_order[..self.group_count]) {
            let p = &self.poses[i];
            if p.rider.is_none(){continue;}
            let selected = &self.selected[i];
            let known=self.mounted_packets.iter().any(|(id,_)|*id==p.id);
            let distance=(p.x-input.camera.eye[0]).hypot(p.y+input.camera.eye[2]);
            let near=distance<=input.avatar_reach+if known{6.}else{0.}&&(known||distance>=0.3);
            let detailed=self.ready.detailed&&input.street&&selected.close&&near&&p.rider.is_some_and(|r|r.seed.is_some_and(|seed|seed%14==self.detailed.prepared.source.choice.index() as u64))&&detailed_count<budget;
            #[cfg(not(target_arch="wasm32"))]
            let detailed=self.natural.as_ref().map_or(detailed,|n|n.selected_mounted(p.id));
            if detailed{
                detailed_ids[detailed_count]=Some(p.id);detailed_count+=1;
            }else if simple_count<SIMPLE_RIDERS{simple_ids[simple_count]=Some(p.id);simple_count+=1;}
        }
        self.mounted_packets.clear();
        for n in 0..self.poses.len() {
            let p = self.poses[n];
            let selected = self.selected[n];
            if !self.ready.basic() {
                continue;
            }
            #[cfg(not(target_arch="wasm32"))]
            let sampled = self.motion.cycle(n, &p);
            #[cfg(not(target_arch="wasm32"))]
            let picture = sampled.as_ref().unwrap_or(&p);
            #[cfg(target_arch="wasm32")]
            let picture = &p;
            let frame = picture.transform.render_matrix_f64();
            let size = self.figure_size;
            let cranks = if selected.close && p.kind == Kind::Bike {
                Some(
                    cycle::pedal_matrices(
                        frame,
                        picture.ride.map_or(0.25, |r| r.crank_phase()),
                        size, if p.rider.is_some(){picture.ride.map_or(0.,|r|r.foot_down)}else{0.},
                    )
                    .map_err(|e| anyhow::anyhow!("actual source crank: {e:?}"))?,
                )
            } else {
                None
            };
            self.frames.push(CycleInstance {
                registration:sop_render::hatch::registration_number([p.x,p.y]),
                shared:p.share_system.and_then(|id|self.shared_systems.iter().position(|v|*v==Some(id)))
                    .map(|i|if i==0{sop_render::city_cycles::SharedBike::Slapeto}else{sop_render::city_cycles::SharedBike::Pedalek}),
                stand:p.stand.filter(|_|selected.close && p.rider.is_none()),
                wheels:picture.wheels,
                id: p.id,
                key: selected.key,
                frame: frame.as_mat4().to_cols_array_2d(),
                paint: p.paint,
                lamps: pack(p.id,[p.x,p.y],if p.paint[3]==2.{128}else{lamp_flags(
                    input.night,
                    p.loose,
                    p.braking,
                    sop_core::interaction::distance(p.vx, p.vy),
                )})?,
                figure_size: size as f32,
                cranks,
            });
            let Some(rider) = p.rider else {
                continue;
            };
            let current_ride = p
                .ride
                .context("native mounted rider lacks actual Core clock")?;
            let ride = picture.ride.unwrap_or(current_ride);
            ensure!(ride.kind == p.kind, "native rider/body kind mismatch");
            let slot_index=*self.slot_indices.get(&p.id).context("native mounted full-ID index")?;
            let slot = self.slots[slot_index]
                .as_mut()
                .context("native rider slot missing")?;
            let look = source_look(&mut slot.look, rider.look)?;
            let qualified=detailed_ids.contains(&Some(p.id));
            if qualified {
                let state=&mut self.mounted[slot_index];
                if state.as_ref().is_none_or(|m|m.id!=p.id||m.kind!=p.kind||Some(m.seed)!=rider.seed){
                    *state=Some(Mounted{id:p.id,seed:rider.seed.unwrap(),kind:p.kind,weights:Default::default()});
                }
                let state=state.as_mut().unwrap();state.weights.consume(current_ride.foot_down,dt)?;
                #[cfg(not(target_arch="wasm32"))]
                let prepared=self.natural.as_ref().and_then(|n|n.donor_source((state.seed%14)as usize)).unwrap_or(&self.detailed.prepared);
                #[cfg(target_arch="wasm32")]
                let prepared=&self.detailed.prepared;
                self.mounted_evaluator.rebind_source_scratch(&prepared.source,&prepared.clips)?;
                let outfit=(self.detailed.resolver)(&prepared.wardrobe.matching,look);
                let packet=prepared.mounted_packet(&mut self.mounted_evaluator,state.weights,AvatarAction{
                    name:ride.name(),time:ride.time,from:None,from_time:0.,from_weight:0.,looped:true,from_looped:false,blend:false,gait:0.,phase:0.,foot_down:ride.foot_down,
                },frame,size,outfit)?;
                if let Some(colour)=p.courier {
                    let root=frame*glam::DMat4::from_quat(sop_world::models::avatar::avatar_front())
                        *glam::DMat4::from_scale(glam::DVec3::splat(size));
                    self.worn.push(ground_bags::Worn::from_rig(colour,&prepared.source,&self.mounted_evaluator,root)?);
                    self.frames.last_mut().unwrap().key.courier=None;
                }
                self.mounted_packets.push((p.id,packet));
            } else {
                if !simple_ids.contains(&Some(p.id)) {continue;}
                ensure!(
                    self.simple.len() < self.cohort_limit,
                    "native simple rider preview capacity"
                );
                self.simple.push(simple_people::Instance {
                    id: p.id,
                    frame: frame.as_mat4().to_cols_array_2d(),
                    sample: model.action_sample(ActionSample {
                        clip: ride.name(),
                        time: ride.time,
                        from: None,
                        from_time: 0.,
                        weight: 0.,
                    })?,
                    look,
                    figure_size: size as f32,
                });
            }
        }
        // A door can move the figure independently of its walking root. Keep
        // the complete original stream while a seat placement is in flight.
        #[cfg(not(target_arch="wasm32"))]
        {
            self.deferred=(self.include_ambient && self.natural.is_some()
                && self.ready.basic() && !exiting).then_some(self.simple.len());
            self.shadow_only=0;
        }
        #[cfg(not(target_arch="wasm32"))]
        let mut pending_people=0;
        for n in 0..self.people.len() {
            let p = self.people[n];
            if !self.ready.basic() {
                continue;
            }
            let slot = self.people_slots[n].get_or_insert(Slot::new(p.id));
            if slot.id != p.id {
                *slot = Slot::new(p.id);
            }
            #[cfg(not(target_arch="wasm32"))]
            if self.deferred.is_some() && !slot.close {
                // Preserve the full middle-distance selection, including its
                // previous-frame cone and nearest-offer count. An accepted
                // member never needs a second FigureKit action sample.
                if input.street && input.avatar_budget >= 12
                    && self.middle.may_offer(p.transform.origin) && !umbrella(&p)? {
                    let look = source_look(&mut slot.look, p.appearance.look)?;
                    if self.middle.offer(p.transform.render_matrix(),p.appearance.choice,
                        p.appearance.person,p.animation,driver(&p).is_none().then_some(look)) {
                        if let Some(sample) = self.motion.walker(n, &p) {
                            self.middle.set_last_frame(sample.render_matrix());
                        }
                        continue;
                    }
                }
                slot.fallback=Some(simple_people::Coverage::Hidden);
                pending_people += 1;
                continue;
            }
            let departing = driver(&p);
            let seat = departing.and_then(|(_, seat)| seat);
            let look = source_look(&mut slot.look, p.appearance.look)?;
            #[cfg(not(target_arch="wasm32"))]
            let display = if seat.is_none() { self.motion.walker(n, &p) } else { None };
            #[cfg(not(target_arch="wasm32"))]
            if let Some(n)=&mut self.natural{
                // The final offer pass (including any controller-credit
                // retry) recorded this exact row before packet extraction.
                if slot.close {
                    let packet=n.packet(&self.detailed.prepared,self.detailed.resolver,p,input.camera,dt,self.figure_size,umbrella(&p)?,&mut self.random,departing,display)?;
                    ensure!(self.mounted_packets.len()<DETAILED_RIDERS,"same M013 natural/mounted packet bank");
                    self.mounted_packets.push((p.id,packet));
                }else{
                    let mut fallback=crate::native_people_view::source_person_at_door(model,p,look,self.figure_size as f32,seat)?;
                    if seat.is_none() && input.street && input.avatar_budget>=12
                        && !umbrella(&p)? && self.middle.offer(fallback.frame,p.appearance.choice,p.appearance.person,
                            p.animation,departing.is_none().then_some(look)) {
                        if let Some(sample) = display { self.middle.set_last_frame(sample.render_matrix()); }
                        continue;
                    }
                    if let Some(sample) = display { fallback.frame = sample.render_matrix(); }
                    ensure!(self.simple.len()<self.cohort_limit,"native same simple person fallback room");
                    self.simple.push(fallback);
                }
                continue;
            }
            let target = p.transform.render_matrix_f64();
            let distance = (target.w_axis.x - input.camera.eye[0])
                .hypot(target.w_axis.z - input.camera.eye[2]);
            let known =
                self.detailed.visible && self.detailed.rebound.is_some_and(|(id, _, _)| id == p.id);
            let near = distance <= input.avatar_reach + if known { 6. } else { 0. }
                && (known || distance >= 0.3);
            let qualified = self.ready.detailed
                && input.street
                && near
                && self.ejected_person == Some(p.id)
                && p.rider_seed == Some(FIRST_SEED)
                && p.appearance.choice == 9;
            let a = p.animation;
            if qualified {
                if let Some(old) = self.detailed.look {
                    ensure!(
                        old == p.appearance.look,
                        "ejected first rider changed source Look"
                    );
                } else {
                    self.detailed.outfit =
                        (self.detailed.resolver)(&self.detailed.prepared.wardrobe.matching, look);
                    self.detailed.look = Some(p.appearance.look);
                }
                let identity = (
                    p.id,
                    p.appearance.group.try_into()?,
                    p.appearance.person.try_into()?,
                );
                let prepared = &self.detailed.prepared;
                if self.detailed.rebound != Some(identity) {
                    self.detailed.controller.reclaim_civilian(
                        &prepared.source,
                        &prepared.clips,
                        identity.1,
                        identity.2,
                    )?;
                    self.detailed.rebound = Some(identity);
                }
                let forward = (glam::DVec3::from_array(input.camera.target)
                    - glam::DVec3::from_array(input.camera.eye))
                .normalize();
                self.detailed.controller.set_umbrella(umbrella(&p)?);
                self.detailed.controller.set_texting(if departing.is_none() { p.texting } else { None });
                self.detailed.controller.update_with_idle_choice(
                    &prepared.source,
                    &prepared.clips,
                    AvatarVisualInput {
                        target,
                        action: AvatarAction {
                            name: a.name.as_str(),
                            time: a.t,
                            from: a.from.map(|c| c.as_str()),
                            from_time: a.ft,
                            from_weight: a.w,
                            looped: a.name.looping(),
                            from_looped: a.from.is_some_and(|c| c.looping()),
                            blend: a.blend,
                            gait: a.gait,
                            phase: a.phase,
                            foot_down: 0.,
                        },
                        seat,
                        dt: if p.held { 0. } else { dt },
                        camera_forward: forward.to_array(),
                        idle_choice: 0.,
                    },
                    None,
                    &mut || {
                        AvatarIdleDraw::new(self.random.draw()).expect("presentation unit random")
                    },
                )?;
                self.detailed.packet = AvatarDrawPacket::new(
                    &prepared.source,
                    self.detailed.controller.evaluator(),
                    self.detailed.controller.state().root
                        * glam::DMat4::from_scale(glam::DVec3::splat(self.figure_size)),
                    prepared.wardrobe.wear(self.detailed.outfit)?,
                    &prepared.phone,
                    self.detailed.controller.state().phone_visible,
                )?;
                detailed = true;
            } else {
                ensure!(
                    self.simple.len() < self.cohort_limit,
                    "native simple/ejected reservation capacity"
                );
                self.simple
                    .push(crate::native_people_view::source_person_at_door(model, p, look, self.figure_size as f32,seat)?);
            }
        }
        #[cfg(not(target_arch="wasm32"))]
        if self.natural.is_some(){let len=self.mounted_packets.len();self.mounted_packets[..len].rotate_left(detailed_count);}
        if !detailed && self.detailed.visible {
            self.detailed
                .controller
                .release(&self.detailed.prepared.source)?;
        }
        self.detailed.visible = detailed;
        if self.ready.basic() {
            for b in bags {
                self.bags.push(ground_bags::Instance {
                    id: b.id,
                    colour: b.colour,
                    model: crate::native_bag_placement::source_unit_matrix_f32(
                        (glam::DMat4::from_translation(glam::dvec3(b.x, b.height, -b.y))
                            * glam::DMat4::from_rotation_y(b.heading))
                        .as_mat4()
                        .to_cols_array_2d(),
                        input.bag_life_size,
                    )?,
                });
            }
        }
        #[cfg(not(target_arch="wasm32"))]
        self.middle.finish(input.camera,dt,input.street,input.avatar_budget,input.avatar_reach);
        #[cfg(not(target_arch="wasm32"))]
        let natural_people=self.natural.as_ref().map_or(0,|n|n.people_selected());
        #[cfg(target_arch="wasm32")]
        let natural_people=0;
        #[cfg(target_arch="wasm32")]
        let pending_people=0;
        self.status = Status {
            frames: self.frames.len(),
            fitted: self
                .frames
                .iter()
                .filter(|f| f.key.detail == Detail::Fitted)
                .count(),
            simple_riders: self.simple.len()+pending_people,
            detailed_riders: usize::from(detailed)+self.mounted_packets.len()-natural_people,
            detailed_people:natural_people,
            #[cfg(not(target_arch="wasm32"))]
            middle_people:self.middle.visible(),
            bags: self.bags.len(),
            extra_people: self.people.len(),
            source_claims: self.next_ordinal,
            first_rider: self.first_rider,
            ejected_person: self.ejected_person,
            detailed_actor: self.instance().map(|p| p.id),
        };
        #[cfg(not(target_arch="wasm32"))]
        self.motion.published();
        Ok(())
    }
    /// Only actual consumed gameplay advances mounted presentation clocks.
    pub fn rebase_gameplay_elapsed(&mut self,elapsed:f64)->Result<()>{ensure!(elapsed.is_finite()&&elapsed>=0.,"actual reset rider gameplay origin");self.gameplay_elapsed=Some(elapsed);Ok(())}
    pub fn consume_gameplay_elapsed(&mut self,elapsed:f64)->Result<f64>{
        ensure!(elapsed.is_finite()&&elapsed>=0.,"actual rider gameplay clock");
        let dt=self.gameplay_elapsed.map_or(0.,|old|(elapsed-old).max(0.));self.gameplay_elapsed=Some(elapsed);Ok(dt)
    }
    #[cfg(target_arch="wasm32")]
    pub fn umbrella_candidate(&self,p:&crate::native_crowd::Pose)->bool{self.ejected_person==Some(p.id)&&p.rider_seed==Some(FIRST_SEED)&&p.appearance.choice==9}
    #[cfg(target_arch="wasm32")]
    pub fn umbrella_hand(&self,id:CityActorId)->Result<Option<[f64;3]>>{
        if !self.detailed.visible||self.detailed.rebound.is_none_or(|(current,_,_)|current!=id){return Ok(None);}
        let hand=self.detailed.prepared.source.rig.nodes.iter().position(|n|n.name=="Bip01_L_Hand").context("actual umbrella left hand absent")?;
        let root=glam::DMat4::from_cols_array_2d(&self.detailed.packet.uniform().body.model.map(|c|c.map(f64::from)));
        let at=(root*self.detailed.controller.evaluator().globals()[hand]).transform_point3(glam::DVec3::ZERO);
        ensure!(at.is_finite(),"actual current umbrella hand nonfinite");Ok(Some(at.to_array()))
    }
    pub fn instances(&self)->impl Iterator<Item=sop_render::city_avatars::Instance<'_>> {
        self.ejected_instance().into_iter().chain(self.mounted_packets.iter().map(|(id,packet)|sop_render::city_avatars::Instance{id:*id,packet}))
    }
    #[cfg(not(target_arch="wasm32"))]
    pub fn instances_with_inspector<'a>(&'a self,inspector:Option<sop_render::city_avatars::Instance<'a>>)->impl Iterator<Item=sop_render::city_avatars::Instance<'a>>{
        let people=self.natural.as_ref().map_or(0,|n|n.people_selected());
        let row=|(id,packet):&'a (CityActorId,AvatarDrawPacket)|sop_render::city_avatars::Instance{id:*id,packet};
        self.mounted_packets[..people].iter().map(row).chain(inspector).chain(self.ejected_instance()).chain(self.mounted_packets[people..].iter().map(row))
    }
    pub fn instance(&self)->Option<sop_render::city_avatars::Instance<'_>>{self.ejected_instance().or_else(||self.mounted_packets.first().map(|(id,packet)|sop_render::city_avatars::Instance{id:*id,packet}))}
    fn ejected_instance(&self) -> Option<sop_render::city_avatars::Instance<'_>> {
        self.detailed
            .visible
            .then(|| sop_render::city_avatars::Instance {
                id: self
                    .ejected_person
                    .or(self.first_rider)
                    .expect("visible genuine first rider"),
                packet: &self.detailed.packet,
            })
    }
    /// Re-evaluate the *accepted* roster for this picture, including captures,
    /// turns and held simulation steps. No mutable city owner is consulted.
    #[cfg(not(target_arch="wasm32"))]
    pub(crate) fn prepare_civilians(
        &mut self, model: &Model, visibility: Option<&simple_people::Visibility>,
    ) -> Result<()> {
        self.prepare_civilians_by(model, |at| {
            visibility.map_or(simple_people::Coverage::Visible, |view| view.classify(at))
        })
    }
    #[cfg(not(target_arch="wasm32"))]
    fn prepare_civilians_by(
        &mut self, model: &Model, mut classify: impl FnMut([f64; 3]) -> simple_people::Coverage,
    ) -> Result<()> {
        use simple_people::Coverage;
        let Some(start)=self.deferred else {return Ok(());};
        // A fresh simulation picture cleared the suffix. A repeated picture
        // (including a capture) can keep its sampled poses if the new camera
        // and shadow views still select exactly the same ordered rows.
        let (mut changed, mut count, mut shadows)=(false, 0, 0);
        for (row, (p, slot)) in self.people.iter().zip(&mut self.people_slots).enumerate() {
            let Some(slot)=slot.as_mut().filter(|s| s.fallback.is_some()) else {continue;};
            let mut coverage=classify(p.transform.origin);
            // Keep every original contributor. A sampled root crossing a
            // frustum edge can also add a picture or shadow contribution.
            if coverage != Coverage::Visible && let Some(sample) = self.motion.walker(row, p) {
                let sampled = classify(sample.origin);
                if sampled == Coverage::Visible || coverage == Coverage::Hidden { coverage = sampled; }
            }
            changed |= slot.fallback != Some(coverage);
            slot.fallback=Some(coverage);
            count += usize::from(coverage != Coverage::Hidden);
            shadows += usize::from(coverage == Coverage::ShadowOnly);
        }
        if !changed && self.simple.len()==start+count && self.shadow_only==shadows {return Ok(());}
        self.simple.truncate(start);
        self.shadow_only=shadows;
        for coverage in [Coverage::Visible, Coverage::ShadowOnly] {
            if coverage==Coverage::ShadowOnly && shadows==0 {break;}
            for (row, (p, slot)) in self.people.iter().zip(&mut self.people_slots).enumerate() {
                let Some(slot)=slot.as_mut().filter(|s| s.fallback==Some(coverage))
                    else {continue;};
                let look=source_look(&mut slot.look,p.appearance.look)?;
                let mut picture = *p;
                if let Some(sample) = self.motion.walker(row, p) { picture.transform = sample; }
                self.simple.push(crate::native_people_view::source_person(
                    model,picture,look,self.figure_size as f32)?);
            }
        }
        debug_assert!(self.simple.len()<=self.status.simple_riders);
        Ok(())
    }
    /// Writes only body/simple/bag banks. Main aggregates `instance()` with the
    /// walking CivilianView packet ONCE, never overwriting either cohort.
    pub fn render(&self, r: &mut Renderer, model: &Model) -> Result<()> {
        if r.city_cycles_ready() {
            r.update_city_cycles(&self.frames)?;
        } else {
            ensure!(self.frames.is_empty(), "cycle body GPU readiness lost");
        }
        if r.simple_people_ready() {
            #[cfg(target_arch="wasm32")]
            r.update_simple_people(model, &self.simple)?;
            #[cfg(not(target_arch="wasm32"))]
            r.update_visible_simple_people(model, &self.simple,
                self.simple.len()-self.shadow_only, self.status.simple_riders.max(self.simple.len()))?;
            #[cfg(not(target_arch="wasm32"))]
            r.update_street_crowd(&self.middle)?;
        } else {
            ensure!(self.simple.is_empty(), "simple rider GPU readiness lost");
        }
        if r.ground_bags_ready() {
            r.update_ground_bags(&self.bags)?;
            r.wear_rider_bags(&self.worn)?;
        } else {
            ensure!(self.bags.is_empty(), "courier bag GPU readiness lost");
        }
        Ok(())
    }
    /// Append the actual controlled lease once, with its source SELF fallback
    /// only when detailed SELF is hidden. Existing NPC/extra-Crowd packets keep
    /// their exact order and are restored even on a renderer Result error.
    pub fn render_with_player(
        &mut self,
        r: &mut Renderer,
        model: &Model,
        cycle: Option<CycleInstance>,
        simple: Option<simple_people::Instance>,
    ) -> Result<()> {
        self.render_with_player_and_inspector(r,model,cycle,simple,None)
    }
    pub fn render_with_player_and_inspector(&mut self,r:&mut Renderer,model:&Model,cycle:Option<CycleInstance>,simple:Option<simple_people::Instance>,inspector:Option<simple_people::Instance>)->Result<()>{
        // A failed or absent publication leaves no SELF receipt.
        self.player_picture=None;
        let result=self.render_player_and_inspector(r,model,cycle,simple,inspector);
        if result.is_ok()&&let Some(c)=cycle&&r.city_cycles_ready(){
            self.player_picture=Some(PlayerPicture{id:c.id,frame:c.frame,owner:r.owner_stamp()});
        }
        result
    }
    fn render_player_and_inspector(&mut self,r:&mut Renderer,model:&Model,cycle:Option<CycleInstance>,simple:Option<simple_people::Instance>,inspector:Option<simple_people::Instance>)->Result<()>{
        #[cfg(not(target_arch="wasm32"))]
        if self.deferred.is_some() {
            for id in cycle.map(|p|p.id).into_iter().chain(inspector.map(|p|p.id)) {
                ensure!(self.crowd_ids.binary_search(&id.encoded()).is_err(),
                    "SELF or inspector duplicates a retained civilian");
            }
        }
        if let Some(i)=inspector{ensure!(self.simple.len()+usize::from(simple.is_some())<self.cohort_limit+2&&self.simple.iter().all(|p|p.id!=i.id)&&simple.is_none_or(|p|p.id!=i.id),"actual inspector aggregate identity/capacity");}
        #[cfg(not(target_arch="wasm32"))]
        let (tail, extra)=(self.simple.len()-self.shadow_only,usize::from(simple.is_some())+usize::from(inspector.is_some()));
        self.push_player(cycle, simple)?;
        if let Some(i)=inspector{self.simple.push(i);}
        #[cfg(not(target_arch="wasm32"))]
        if extra != 0 && self.shadow_only != 0 {self.simple[tail..].rotate_right(extra);}
        #[cfg(not(target_arch="wasm32"))]
        {self.status.simple_riders += extra;}
        let result = self.render(r, model);
        #[cfg(not(target_arch="wasm32"))]
        {self.status.simple_riders -= extra;}
        #[cfg(not(target_arch="wasm32"))]
        if extra != 0 && self.shadow_only != 0 {self.simple[tail..].rotate_left(extra);}
        if inspector.is_some(){self.simple.pop();}
        self.pop_player(cycle.is_some(), simple.is_some());
        result
    }
    fn push_player(
        &mut self,
        cycle: Option<CycleInstance>,
        simple: Option<simple_people::Instance>,
    ) -> Result<()> {
        ensure!(
            simple.is_none_or(|s| cycle.is_some_and(|c| c.id == s.id)),
            "SELF simple/body lifetime mismatch"
        );
        if let Some(c) = cycle {
            ensure!(
                self.instance().is_none_or(|p| p.id != c.id),
                "SELF cycle still owns an NPC detailed rider packet"
            );
            ensure!(
                self.frames.len() < self.cycle_limit && self.frames.iter().all(|p| p.id != c.id),
                "SELF cycle duplicates or exceeds retained source body cohort"
            );
            ensure!(
                self.simple.iter().all(|p| p.id != c.id),
                "SELF cycle still has an NPC rider packet"
            );
        }
        if let Some(s) = simple {
            ensure!(
                self.simple.len() <= self.cohort_limit && self.simple.iter().all(|p| p.id != s.id),
                "SELF simple duplicates or exceeds retained source rider cohort"
            );
        }
        if let Some(c) = cycle {
            self.frames.push(c);
        }
        if let Some(s) = simple {
            self.simple.push(s);
        }
        Ok(())
    }
    fn pop_player(&mut self, cycle: bool, simple: bool) {
        if simple {
            self.simple.pop();
        }
        if cycle {
            self.frames.pop();
        }
    }
    #[cfg(not(target_arch="wasm32"))]
    pub fn natural_enabled(&self)->bool{self.natural.is_some()}
    #[cfg(not(target_arch="wasm32"))]
    pub fn avatar_selection(&self)->Option<sop_core::presentation::avatar_claims::Selection>{self.natural.as_ref().map(|n|n.selection())}
    #[cfg(not(target_arch="wasm32"))]
    pub fn set_natural_foreground(&mut self,on:bool){if let Some(n)=&mut self.natural{n.foreground=on;}}
    #[cfg(not(target_arch="wasm32"))]
    pub fn set_natural_inspector(&mut self,offer:Option<(CityActorId,[f64;3])>){if let Some(n)=&mut self.natural{n.inspector=offer;}}
    #[cfg(not(target_arch="wasm32"))]
    pub fn natural_inspector_selected(&self)->Option<bool>{self.natural.as_ref().map(|n|n.inspector_selected())}
    #[cfg(not(target_arch="wasm32"))]
    pub(crate) fn natural_budget_matches(&self,budget:&sop_core::network::GraphBudget)->bool{self.natural.as_ref().is_some_and(|n|n.same_budget(budget))}
    #[cfg(not(target_arch="wasm32"))]
    pub(crate) fn original_template(&self)->Option<&Arc<crate::native_avatar_donor_data::Original>>{self.original.as_ref()}
    #[cfg(not(target_arch="wasm32"))]
    pub(crate) fn retain_original_template(&mut self,original:Arc<crate::native_avatar_donor_data::Original>)->Result<()>{ensure!(original.prepared.source.owns(&self.detailed.prepared.source.identity()),"same actual M013 template borrower");self.original=Some(original);Ok(())}
    #[cfg(not(target_arch="wasm32"))]
    pub(crate) fn donor_models(&self)->Option<&Arc<crate::native_avatar_donor_data::Prepared>>{self.natural.as_ref().and_then(|n|n.donors())}
    #[cfg(not(target_arch="wasm32"))]
    pub(crate) fn set_donor_models(&mut self,donors:Arc<crate::native_avatar_donor_data::Prepared>)->Result<()>{if let Some(n)=&mut self.natural{n.set_donors(&self.detailed.prepared,donors)?;}Ok(())}
    #[cfg(not(target_arch="wasm32"))]
    pub fn natural_status(&self)->Option<serde_json::Value>{self.natural.as_ref().map(|n|n.status())}
    #[cfg(not(target_arch="wasm32"))]
    pub(crate) fn scripted_natural(&self)->Option<(ScriptedNatural,impl Iterator<Item=(sop_core::presentation::avatar_claims::Key,f64)>+Clone+'_)>{self.natural.as_ref().map(|n|n.scripted_natural())}
    #[cfg(not(target_arch="wasm32"))]
    pub fn natural_umbrella_hand(&self,id:CityActorId,revision:sop_core::crowd::PoseRevision)->Result<Option<[f64;3]>>{self.natural.as_ref().map(|n|n.hand(&self.detailed.prepared,id,revision)).transpose().map(Option::flatten)}
    pub fn status(&self) -> Status {
        self.status
    }
    /// Shared immutable assets/M013 pixel chains are charged once by their host
    /// owners. This is only this coordinator's bounded storage/controller.
    pub fn retained_bytes(&self) -> usize {
        #[cfg(not(target_arch="wasm32"))]
        let middle=self.middle.retained_bytes() + self.motion.retained_bytes();
        #[cfg(target_arch="wasm32")]
        let middle=0;
        middle+size_of::<Self>()
            + self.free_slots.capacity()*size_of::<usize>()
            + (self.slot_indices.capacity()*8).div_ceil(7).next_power_of_two()*(size_of::<(CityActorId,usize)>()+1)+32
            + self.slots.capacity() * size_of::<Option<Slot>>()
            + self.people_slots.capacity() * size_of::<Option<Slot>>()
            + self.crowd_ids.capacity() * 8
            + self.poses.capacity() * size_of::<CyclePose>()
            + self.people.capacity() * size_of::<PersonPose>()
            + self.selected.capacity() * size_of::<Selected>()
            + self.ids.capacity() * 8
            + self.pending.capacity() * size_of::<Pending>()
            + self.frames.capacity() * size_of::<CycleInstance>()
            + self.simple.capacity() * size_of::<simple_people::Instance>()
            + self.bags.capacity() * size_of::<ground_bags::Instance>()
            + self.worn.capacity() * size_of::<ground_bags::Worn>()
            +self.mounted.capacity()*size_of::<Option<Mounted>>()
            +self.mounted_packets.capacity()*size_of::<(CityActorId,AvatarDrawPacket)>()
            +self.mounted_evaluator.retained_bytes()-size_of::<sop_world::models::avatar::AvatarEvaluator>()
            + self.detailed.controller.retained_bytes()
            - size_of::<AvatarController>()
    }
}

pub(crate) fn simple_capacity_with_inspector()->usize{MAX_COHORT+2}

// Target-sized nominal Source room used by the actual cold Graph invoice.
#[cfg(target_arch="wasm32")]
const _: ()=assert!(CycleView::population_bytes(2480)==2_981_488);

#[cfg(test)]
mod cache_picture_tests{
    use super::*;
    #[test]
    #[ignore="requires actual FigureKit/M013; SOP_NATIVE_PUBLIC"]
    fn actual_cycle_picture_cache_current_candidate_refusal_and_last_drop(){
        use sop_world::streaming::{Budget,Cache};
        let root=std::path::PathBuf::from(std::env::var_os("SOP_NATIVE_PUBLIC").expect("actual public models"));
        let figures=std::fs::read(root.join("figures.glb")).unwrap();
        let mut model=Model::decode(&figures,true).unwrap();
        model.prepare_actions().unwrap();
        let assets=CycleAssets::prepare(&model,&figures).unwrap();
        let read=|p|std::fs::read(root.join("rocketbox").join(p)).unwrap();
        let prepared=Arc::new(PreparedAvatar::prepare(sop_world::models::avatar::AvatarChoice::new(9).unwrap(),
            &read("male-adult-07.glb"),&read("clips.bin"),&read("actions.bin"),
            sop_world::models::avatar::AvatarAppearance{look:None,outfit:-1}).unwrap());
        let people=2416;
        let quote=CycleView::population_bytes(people+SIMPLE_RIDERS);
        let make=|cache:&Cache<()>|CycleView::new_population_cached(assets.clone(),&model,prepared.clone(),sop_world::models::avatar::source_outfit,people,cache);
        let refused=Cache::new(Budget{cpu_bytes:quote-1,..Default::default()}).unwrap();
        assert!(make(&refused).is_err());assert_eq!(refused.counts().cpu_bytes,0);
        let cache=Cache::new(Budget{cpu_bytes:2*quote,..Default::default()}).unwrap();
        let mut current=Box::new(make(&cache).unwrap());
        assert!(current.retained_bytes()<=quote);assert_eq!(current.cache_credit_bytes(),quote);
        let candidate=Box::new(make(&cache).unwrap());
        assert_eq!(cache.counts().cpu_bytes,2*quote);
        assert!(make(&cache).is_err());assert_eq!(cache.counts().cpu_bytes,2*quote);
        drop(candidate);assert_eq!(cache.counts().cpu_bytes,quote);
        let foreign=Cache::<()>::new(Budget{cpu_bytes:quote,..Default::default()}).unwrap();
        assert!(current.prepare_parked(&foreign,0).is_err());
        assert_eq!((foreign.counts().cpu_bytes,cache.counts().cpu_bytes),(0,quote));
        assert_eq!(current.people_capacity(),people+SIMPLE_RIDERS);
        let escaped=current;
        drop((assets,prepared,model));
        assert_eq!(cache.counts().cpu_bytes,quote);
        drop(escaped);assert_eq!(cache.counts().cpu_bytes,0);
        eprintln!("actual full-cycle picture Native-test quote={quote}; current+candidate={}",2*quote);
    }
}
