//! Actual extra Crowd pictures, independent of cycle bodies, bags or rider claims.
//! Main selects exactly one simple stream: this owner OR the cycle coordinator.
use anyhow::{Result, ensure};
use sop_core::{city_identity::CityActorId, crowd::Look as SourceLook};
use sop_render::{Renderer, simple_people};
use sop_world::models::{
    ActionSample, Model, avatar::AvatarLook, figure_parts::PreparedFigureParts,
};
use std::{mem::size_of, sync::Arc};

/// Base eight-person Crowd/ejection envelope plus tagged tram and Fire driver people, including a
/// non-default ambient refill. These are instances of the shared FigureKit;
/// admission belongs to NativeCrowd. Immutable models and the existing shared
/// GPU instance envelope are reused.
#[allow(dead_code, reason = "Each owner consumes its subset of the same pure capacity constants")]
mod civilian_capacity { include!("native_civilian_capacity.rs"); }
pub const MAX_PEOPLE: usize = civilian_capacity::MAX_CIVILIANS;
/// Same shared stream also retains every already-admitted mounted person.
pub const MAX_PRESENTED_PEOPLE: usize = MAX_PEOPLE + 7;

/// Only the real FigureKit part sidecar. The existing model/VAT stays with Mvp;
/// preparing this owner does not prepare cycles, bags, M013 or another atlas.
pub struct Assets {
    pub figures: PreparedFigureParts,
}
impl Assets {
    pub fn prepare(model: &Model, figures_glb: &[u8]) -> Result<Arc<Self>> {
        Ok(Arc::new(Self {
            figures: PreparedFigureParts::prepare(model, figures_glb)?,
        }))
    }
    pub fn owns(&self, model: &Model) -> bool {
        self.figures.owns(model)
    }
    /// Admission proof using this actual FigureKit owner and the live packet
    /// conversion. Invalid hex short-circuits without creating an allocated
    /// error; valid source Looks need no RNG or heap either.
    pub fn supports(&self, model: &Model, look: SourceLook) -> bool {
        self.owns(model)
            && look.hex.iter().all(|&v| v <= 0xffffff)
            && AvatarLook::from_hex(look.hex, look.sleeves)
                .is_ok_and(|converted| converted.validate().is_ok())
    }
    pub fn retained_bytes(&self) -> usize {
        size_of::<Self>() - size_of::<PreparedFigureParts>() + self.figures.retained_bytes()
    }
}

/// Same actual post-support, post-animation snapshot used by CycleView. A held
/// person already has a held action/root; presentation never advances its clock.
#[derive(Clone, Copy)]
pub struct PersonPose {
    pub id: CityActorId,
    pub revision: sop_core::crowd::PoseRevision,
    pub appearance: sop_core::crowd::Appearance,
    pub rider_seed: Option<u64>,
    pub animation: sop_core::player::AnimationState,
    pub texting: Option<bool>,
    pub transform: sop_core::presentation::Transform,
    pub held: bool,
}
impl PersonPose {
    pub fn is_ambient(self) -> bool {
        self.appearance.group == 1 && self.appearance.person == 0
    }
}

/// Source Look conversion is cached by the genuine lease/Look, not a random draw
/// or figure draw slot. CycleView uses the same helper for its fallback cohort.
pub(crate) fn source_look(
    cache: &mut Option<(SourceLook, AvatarLook)>,
    source: SourceLook,
) -> Result<AvatarLook> {
    if let Some((_, look)) = cache.filter(|(old, _)| *old == source) {
        return Ok(look);
    }
    let look = AvatarLook::from_hex(source.hex, source.sleeves)?;
    *cache = Some((source, look));
    Ok(look)
}

pub(crate) fn source_person(
    model: &Model,
    p: PersonPose,
    look: AvatarLook,
    figure_size: f32,
) -> Result<simple_people::Instance> {
    source_person_at_door(model,p,look,figure_size,None)
}

pub(crate) fn source_person_at_door(
    model: &Model,
    p: PersonPose,
    look: AvatarLook,
    figure_size: f32,
    seat: Option<sop_world::models::avatar::AvatarSeat>,
) -> Result<simple_people::Instance> {
    let target = p.transform.render_matrix_f64();
    let frame = target.as_mat4().to_cols_array_2d();
    ensure!(
        target.to_cols_array().into_iter().all(f64::is_finite)
            && frame.iter().flatten().all(|v| v.is_finite()),
        "nonfinite actual Crowd transform"
    );
    for a in 0..3 {
        for b in a..3 {
            ensure!(
                (target.col(a).truncate().dot(target.col(b).truncate())
                    - if a == b { 1. } else { 0. })
                .abs()
                    < 0.001,
                "actual Crowd picture requires original rigid transform"
            );
        }
    }
    ensure!(
        figure_size == 1. || figure_size == 1.35,
        "unsupported native source figure size"
    );
    look.validate()?;
    let mut a = p.animation;
    let (frame, figure_size) = if let Some(exit) = seat.filter(|_| figure_size < 1.35) {
        let placed = exit.place_figure(target)?;
        let (scale, rotation, position) = placed.to_scale_rotation_translation();
        ensure!(scale.is_finite() && scale.min_element()>0. && scale.max_element()-scale.min_element()<1e-5,
            "nonuniform driver seat scale");
        // Preserve the rigid VAT input contract. Source caps the baked mesh at
        // min(uSize, SCALE * seat scale) in its vertex shader.
        let size = figure_size.min((sop_world::models::cycles::SOURCE_SCALE * scale.x) as f32);
        a.from = Some(a.name);
        a.ft = a.t;
        a.name = sop_core::player::Clip::Getin;
        a.t = a.name.duration() * exit.seated_phase();
        a.w = exit.standing_weight();
        (glam::DMat4::from_rotation_translation(rotation, position).as_mat4().to_cols_array_2d(), size)
    } else { (frame, figure_size) };
    Ok(simple_people::Instance {
        id: p.id,
        frame,
        sample: model.action_sample(ActionSample {
            clip: a.name.as_str(),
            time: a.t,
            from: a.from.map(|c| c.as_str()),
            from_time: a.ft,
            weight: a.w,
        })?,
        look,
        figure_size,
    })
}

#[derive(Clone, Copy)]
pub struct Input {
    pub street: bool,
}
#[derive(Clone, Copy, Default, Debug, serde::Serialize)]
pub struct Status {
    pub people: usize,
    /// Published instance count, not evidence that every actor covers pixels.
    pub visible: usize,
    pub ready: bool,
    pub street: bool,
    pub capacity: usize,
}
#[derive(Clone, Copy)]
struct Cached {
    id: CityActorId,
    look: Option<(SourceLook, AvatarLook)>,
}
pub struct PeopleView {
    _memory:Option<sop_core::network::GraphMemory>,
    pub assets: Arc<Assets>,
    cache: Vec<Option<Cached>>,
    next_cache: Vec<Option<Cached>>,
    ids: Vec<u64>,
    limit: usize,
    include_ambient: bool,
    people: Vec<PersonPose>,
    instances: Vec<simple_people::Instance>,
    scratch: Vec<simple_people::Instance>,
    status: Status,
}
impl PeopleView {
    pub const fn capacity_bytes()->usize { Self::population_bytes(MAX_PEOPLE) }
    pub const fn population_bytes(capacity: usize)->usize {
        size_of::<Self>() + capacity * (2 * size_of::<Option<Cached>>() + 8
            + size_of::<PersonPose>() + 2 * size_of::<simple_people::Instance>())
    }
    pub fn new_bounded(assets:Arc<Assets>,model:&Model,budget:&sop_core::network::GraphBudget)->Result<Self>{
        let memory=budget.reserve_memory(Self::capacity_bytes())?;
        let mut view=Self::new(assets,model)?;
        ensure!(view.retained_bytes()<=Self::capacity_bytes(),"actual Crowd coordinator invoice");
        view._memory=Some(memory);Ok(view)
    }
    pub(crate) fn new_population(assets: Arc<Assets>, model: &Model, capacity: usize,
        budget: &sop_core::network::GraphBudget) -> Result<Self> {
        ensure!(capacity > 0 && capacity <= sop_core::crowd::population::PEOPLE
            * sop_core::crowd::population::MAX_FACTOR + sop_core::crowd::population::EXTRA_PICTURES,
            "Source Crowd picture room");
        let memory = budget.reserve_memory(Self::population_bytes(capacity))?;
        let mut view = Self::new_configured(assets, model, capacity, true)?;
        ensure!(view.retained_bytes() <= Self::population_bytes(capacity), "Source Crowd full view invoice");
        view._memory = Some(memory); Ok(view)
    }
    pub fn new(assets: Arc<Assets>, model: &Model) -> Result<Self> {
        Self::new_configured(assets, model, MAX_PEOPLE, false)
    }
    fn new_configured(assets: Arc<Assets>, model: &Model, capacity: usize, include_ambient: bool) -> Result<Self> {
        ensure!(assets.owns(model), "extra Crowd source model owner mismatch");
        Ok(Self {
            _memory:None, assets, limit:capacity, include_ambient,
            cache: vec![None; capacity], next_cache: vec![None; capacity], ids: Vec::with_capacity(capacity),
            people: Vec::with_capacity(capacity), instances: Vec::with_capacity(capacity), scratch: Vec::with_capacity(capacity),
            status: Status { capacity, ..Default::default() },
        })
    }
    /// Validate every actual input before replacing published instances/cache.
    /// `simple_ready` is ONLY Renderer::simple_people_ready(); other GPU banks
    /// cannot hold these people. No dt, RNG, camera clock or contacts required.
    pub fn update(
        &mut self,
        model: &Model,
        poses: impl IntoIterator<Item = PersonPose>,
        input: Input,
        simple_ready: bool,
    ) -> Result<Status> {
        self.update_with_life_size(model, poses, input, simple_ready, input.street)
    }
    /// Photo detail is independent of Source figure scale. Legacy update keeps both coupled.
    pub fn update_with_life_size(
        &mut self,
        model: &Model,
        poses: impl IntoIterator<Item = PersonPose>,
        input: Input,
        simple_ready: bool,
        life_size: bool,
    ) -> Result<Status> {
        ensure!(
            self.assets.owns(model),
            "extra Crowd source model owner mismatch"
        );
        self.people.clear();
        let mut ambient = None;
        let mut count = 0;
        self.ids.clear();
        for p in poses {
            count += 1;
            ensure!(count <= self.limit, "extra Crowd input capacity");
            self.ids.push(p.id.encoded());
            if !self.include_ambient && p.is_ambient() {
                ensure!(ambient.is_none(), "duplicate ambient Crowd figure");
                ambient = Some(p.id);
                continue;
            }
            ensure!(self.people.len() < self.limit, "extra Crowd capacity");
            self.people.push(p);
        }
        self.ids.sort_unstable();
        ensure!(self.ids.windows(2).all(|p| p[0] != p[1]), "duplicate extra Crowd ID");
        self.next_cache.copy_from_slice(&self.cache);
        let cache = &mut self.next_cache;
        self.scratch.clear();
        for (index, &p) in self.people.iter().enumerate() {
            if cache[index].is_some_and(|entry| entry.id != p.id) { cache[index] = None; }
            let entry = cache[index].get_or_insert(Cached { id: p.id, look: None });
            let look = source_look(&mut entry.look, p.appearance.look)?;
            self.scratch.push(source_person(
                model,
                p,
                look,
                if life_size { 1. } else { 1.35 },
            )?);
        }
        if !simple_ready {
            self.scratch.clear();
        }
        std::mem::swap(&mut self.instances, &mut self.scratch);
        std::mem::swap(&mut self.cache, &mut self.next_cache);
        self.status = Status {
            people: self.people.len(),
            visible: self.instances.len(),
            ready: simple_ready,
            street: input.street,
            capacity: self.limit,
        };
        Ok(self.status)
    }
    /// Main invokes only one aggregate simple-stream writer per frame.
    pub fn render(&self, renderer: &mut Renderer, model: &Model) -> Result<()> {
        ensure!(
            self.assets.owns(model),
            "extra Crowd source model owner mismatch"
        );
        if renderer.simple_people_ready() {
            renderer.update_simple_people(model, &self.instances)?;
        } else {
            ensure!(
                self.instances.is_empty(),
                "extra Crowd simple GPU readiness lost"
            );
        }
        Ok(())
    }
    pub fn instances(&self) -> &[simple_people::Instance] {
        &self.instances
    }
    pub fn status(&self) -> Status {
        self.status
    }
    pub fn reset(&mut self) {
        self.cache.fill(None);
        self.next_cache.fill(None);
        self.ids.clear();
        self.people.clear();
        self.instances.clear();
        self.scratch.clear();
        self.status = Status {
            capacity: self.limit,
            ..Default::default()
        };
    }
    /// CPU coordinator only; shared Assets/Model/VAT and renderer counted once
    /// by their actual owners. Both publication buffers are charged here.
    pub fn retained_bytes(&self) -> usize {
        size_of::<Self>()
            + (self.cache.capacity() + self.next_cache.capacity()) * size_of::<Option<Cached>>()
            + self.ids.capacity() * 8
            + self.people.capacity() * size_of::<PersonPose>()
            + (self.instances.capacity() + self.scratch.capacity())
                * size_of::<simple_people::Instance>()
    }
}
