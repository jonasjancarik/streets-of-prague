//! Source street furniture and its standing-to-rigid handoff.
use super::*;
use rapier3d_f64::{
    math::Vector,
    prelude::{Collider, ColliderBuilder, ColliderHandle},
};
use sop_world::{
    models::furniture_benches::PreparedBenches,
    native_benches::Bench,
    streaming::{Cache, TemporaryCpu},
    tile_job::PreparedTile,
};
use std::{mem::size_of, sync::Weak};
pub const MASS: f64 = 90.;
pub const TOUGH: f64 = 5.;
pub const GIVE: f64 = 0.15;
pub use sop_world::native_benches::LiveSource as Source;
/// Real construction credit from the SAME cache as the retained Scene. Shapes
/// retain normal gross-overlap admission; no tile replacement credit is spent.
pub struct Work<'a> {
    cache: &'a Cache<PreparedTile>,
    _scope: &'a TemporaryCpu,
    scratch: &'a TemporaryCpu,
}
impl<'a> Work<'a> {
    pub fn prepare(
        cache: &'a Cache<PreparedTile>,
        scope: &'a TemporaryCpu,
        scratch: &'a TemporaryCpu,
    ) -> Result<Self, Error> {
        if !cache.owns_temporary_cpu(scope)
            || !cache.owns_temporary_cpu(scratch)
            || std::ptr::eq(scope, scratch)
        {
            return Err(Error::ForeignSource);
        }
        Ok(Self {
            cache,
            _scope: scope,
            scratch,
        })
    }
}
#[derive(Clone)]
struct Record {
    ticket: Ticket,
    world: Weak<World>,
    catalogue: Weak<Catalogue>,
    digest: [u8; 32],
    model: sop_world::models::ModelIdentity,
    collider: Option<ColliderHandle>,
    bytes: usize,
}
#[derive(Clone, Copy, PartialEq, Eq)]
struct Excluded {
    tile: TileId,
    row: u32,
}
pub(super) struct Bank {
    records: Vec<Record>,
    excluded: Vec<Excluded>,
}
const _: () = assert!(super::NATIVE_R2_PROP_CAPACITY == sop_world::native_benches::MAX_RIGID_ROWS);
impl Bank {
    fn new(cap: usize, props: usize) -> Result<Self, Error> {
        let mut records = Vec::new();
        records.try_reserve_exact(cap).map_err(|_| Error::Limit)?;
        let mut excluded = Vec::new();
        excluded.try_reserve_exact(props).map_err(|_| Error::Limit)?;
        Ok(Self { records, excluded })
    }
    pub(super) fn bytes(&self) -> usize {
        self.records.iter().map(|r| r.bytes).sum()
    }
    pub(super) fn count(&self) -> usize {
        self.records.iter().filter(|r| r.collider.is_some()).count()
    }
    pub(super) fn handles(&self) -> impl Iterator<Item = ColliderHandle> + '_ {
        self.records.iter().filter_map(|r| r.collider)
    }
    pub(super) fn records_bytes(&self) -> usize {
        size_of::<Self>()
            + self.records.capacity() * size_of::<Record>()
            + self.excluded.capacity() * size_of::<Excluded>()
    }
    pub(super) fn check_replace(
        &self,
        old: Ticket,
        world: &Arc<World>,
        digest: [u8; 32],
    ) -> Result<(), Error> {
        for r in self.records.iter().filter(|r| r.ticket == old) {
            let c = r.catalogue.upgrade().ok_or(Error::ForeignSource)?;
            if r.digest != digest || !c.uses_map(&world.index) {
                return Err(Error::ForeignSource);
            }
        }
        Ok(())
    }
    pub(super) fn replace(&mut self, old: Ticket, next: Ticket, world: &Arc<World>) {
        for r in self.records.iter_mut().filter(|r| r.ticket == old) {
            r.ticket = next;
            r.world = Arc::downgrade(world);
        }
    }
    pub(super) fn retire(&mut self, ticket: Ticket, backend: &mut Backend) {
        for r in self.records.iter().filter(|r| r.ticket == ticket) {
            if let Some(h) = r.collider {
                backend.remove_static(h);
            }
        }
        self.records.retain(|r| r.ticket != ticket);
        self.excluded.retain(|e| e.tile != ticket.tile);
    }
    pub(super) fn validate(&self, map: &Arc<MapIndex>, chunks: &[Chunk]) -> Result<(), Error> {
        for r in &self.records {
            let c = r.catalogue.upgrade().ok_or(Error::ForeignSource)?;
            if !c.uses_map(map)
                || !chunks.iter().any(|w| {
                    w.ticket == r.ticket
                        && w.digest == r.digest
                        && r.world.ptr_eq(&Arc::downgrade(&w.world))
                })
            {
                return Err(Error::ForeignSource);
            }
        }
        Ok(())
    }
}
pub fn same(a: &Bench, b: &Bench) -> bool {
    a.row() == b.row()
        && a.ticket().tile == b.ticket().tile
        && a.source_digest() == b.source_digest()
        && Arc::ptr_eq(a.catalogue(), b.catalogue())
}
/// Use the actual solved attitude before each fixed step. A tipped bin
/// scrapes on its housing. Only the upright wheels have rolling resistance.
pub(super) fn castor_grip(backend:&mut Backend,props:&[Prop]){
    for p in props {
        if !p.detached || !p.furniture_family().is_some_and(|f| f.castors()) {continue;}
        let up=backend.world.bodies[p.body.body].rotation()*Vector::Y;
        let grip=if up.y>0.9 {0.45} else {0.7};
        if backend.world.colliders[p.body.collider].friction()!=grip {
            backend.world.colliders[p.body.collider].set_friction(grip);
        }
    }
}

pub(super) fn of(p: &Prop) -> Option<Arc<Bench>> {
    if let PropSource::Bench(w,_) = &p.source {
        w.upgrade()
    } else {
        None
    }
}
/// Authentic downward solver contact against an installed static Source shape.
/// Reads the same presolve rigid velocity; never moves or samples another clock.
pub(super) fn landing(
    backend: &Backend,
    prop: &Prop,
    motion: super::prop_impacts::Motion,
) -> Result<Option<super::prop_impacts::Solved>, Error> {
    if !(prop.is_bench() || matches!(prop.source,super::PropSource::Bin(_))) || !prop.detached {
        return Ok(None);
    }
    prop_landing(backend,prop,motion)
}
/// Same actual downward solver-point reader shared by admitted loose furniture.
pub(super) fn prop_landing(backend:&Backend,prop:&Prop,motion:super::prop_impacts::Motion)->Result<Option<super::prop_impacts::Solved>,Error>{
    let (v, w) = motion.components();
    let mut total = 0.;
    let mut point = Vector::ZERO;
    let mut impulse = Vector::ZERO;
    let mut normal = Vector::ZERO;
    let mut speed = 0f64;
    for hit in backend.early_contacts(prop.body.collider) {
        if hit.normal.y >= -0.25 || backend.world.colliders.get(hit.other)
            .is_none_or(|other| other.parent().is_some()) { continue; }
        point += hit.point * hit.impulse;
        total += hit.impulse;
        impulse -= hit.normal * hit.impulse;
        let closing = (v + w.cross(hit.lever)).dot(hit.normal).max(0.);
        if closing > speed { speed = closing; normal = hit.normal; }
    }
    for (pair, other) in backend.live_contacts(prop.body.collider) {
        let first = pair.collider1 == prop.body.collider;
        if other.parent().is_some() {
            continue;
        }
        for manifold in pair.solver_manifolds() {
            let n = manifold.data.normal * if first { 1. } else { -1. };
            if n.y >= -0.25 {
                continue;
            }
            let mut seen = super::backend::SolverPoints::default();
            for sc in &manifold.data.solver_contacts {
                let i = (sc.contact_id[0] & 0x7fff_ffff) as usize;
                if !seen.insert(i, manifold.points.len())
                    .map_err(|e| e.at("benches solver contact index"))?
                {
                    continue;
                }
                let p = &manifold.points[i];
                let lambda = p.data.impulse;
                if !lambda.is_finite() || lambda < 0. {
                    return Err(Error::BackendAt("benches solver impulse/finite state"));
                }
                if lambda == 0. {
                    continue;
                }
                let (local, r) = if first {
                    (p.local_p1, p.data.solver_dp1)
                } else {
                    (p.local_p2, p.data.solver_dp2)
                };
                let at = backend.world.colliders[prop.body.collider]
                    .position()
                    .transform_point(local);
                point += at * lambda;
                total += lambda;
                impulse -= n * lambda;
                let closing = (v + w.cross(r)).dot(n).max(0.);
                if closing > speed {
                    speed = closing;
                    normal = n;
                }
            }
        }
    }
    if total == 0. {
        return Ok(None);
    }
    let hit = super::prop_impacts::Solved {
        incoming: v,
        other_incoming: Vector::ZERO,
        point: point / total,
        normal,
        impulse,
        closing: speed,
    };
    if !hit.point.is_finite()
        || !hit.normal.is_finite()
        || !hit.impulse.is_finite()
        || !speed.is_finite()
    {
        return Err(Error::BackendAt("benches solver impulse/finite state"));
    }
    Ok(Some(hit))
}
struct New {
    index: usize,
    collider: Option<Collider>,
}
pub struct Prepared<'a> {
    scene: &'a mut Scene,
    bank: Bank,
    new: Vec<New>,
    shape_credit:Option<sop_world::streaming::TemporaryCpu>,
    wanted: Vec<Arc<Bench>>,
    retire: [bool; NATIVE_R2_PROP_CAPACITY],
    _work: Work<'a>,
}
impl Prepared<'_> {
    pub fn publish(mut self) {
        self.scene.retain_shape_credit(self.shape_credit.take());
        let s = &mut self.scene;
        let old = s.benches.take();
        for n in self.new {
            if let Some(c) = n.collider {
                let h = s.backend.insert_static(c);
                if s.r2.is_some() {
                    let a = s.backend.world.colliders[h].compute_aabb();
                    s.backend.world.broad_phase.set_aabb(
                        &s.backend.world.integration_parameters,
                        h,
                        a,
                    );
                }
                self.bank.records[n.index].collider = Some(h);
            }
        }
        if let Some(old) = old {
            for r in old.records {
                if let Some(h) = r.collider
                    && !self.bank.records.iter().any(|n| n.collider == Some(h))
                {
                    s.backend.remove_static(h);
                }
            }
        }
        for i in (0..s.props.len()).rev() {
            if self.retire[i] {
                let p = s.props.remove(i);
                s.backend.remove(p.body);
            }
        }
        for b in self.wanted {
            if let Some(p) = s
                .props
                .iter_mut()
                .find(|p| of(p).is_some_and(|o| same(&o, &b)))
            {
                p.source = PropSource::Bench(Arc::downgrade(&b), b.family());
                continue;
            }
            let body = s
                .backend
                .insert_prop(b.half(), b.centre(), b.rotation(), b.family().policy().0);
            s.props.push(Prop {
                row: Some(b.row()),
                home: b.ticket().tile,
                digest: b.source_digest(),
                body,
                detached: false,
                heard_step: None,
                spills: 0, spill_level: None,
                pending_fixing: None,
                pending_fixing_by: None,
                source: PropSource::Bench(Arc::downgrade(&b), b.family()),
            });
        }
        s.benches = Some(Box::new(self.bank));
        self.scene.trim_shape_credit();
    }
}
impl Scene {
    fn bench_cold_metadata_bytes(&self) -> usize {
        Self::bench_record_capacity_bytes(self.limits)
            + self.limits.chunks * size_of::<New>()
            + self.limits.props * (size_of::<Arc<Bench>>() + size_of::<Excluded>())
    }
    /// Read-only invoice from the SAME current Source rows/exclusions and
    /// pinned cooker recipe. Reused static banks require no mesh construction.
    /// Summing every new layer conservatively covers all retained old/new
    /// shapes plus the currently decoded recipe and Parry construction scratch.
    pub fn bench_preparation_bytes(&self,epoch:u64,sources:&[Source<'_>],wanted:&[Arc<Bench>],model:&PreparedBenches)->Result<usize,Error>{
        self.check_epoch(epoch)?;
        if sources.len()>self.limits.chunks||wanted.len()>self.bench_capacity(){return Err(Error::Limit);}
        let mut bytes=self.bench_cold_metadata_bytes();
        for (i,input) in sources.iter().enumerate(){
            if input.ticket.generation==0||sources[..i].iter().any(|s|s.ticket.tile==input.ticket.tile)||!input.receipt.owns(input.world,input.receipt.catalogue())||!self.chunks.iter().any(|c|c.ticket==input.ticket&&c.digest==input.receipt.source_digest()&&Arc::ptr_eq(&c.world,input.world)){return Err(Error::ForeignSource);}
            let selected=wanted.iter().filter(|b|b.ticket().tile==input.ticket.tile);
            let count=selected.clone().count();
            if count>self.limits.props||selected.clone().any(|b|!b.owns_map(&self.map)||!b.owns_model(model)||b.source_digest()!=input.receipt.source_digest()||!input.receipt.instances().iter().any(|r|r.row==b.row())){return Err(Error::ForeignSource);}
            let old=self.benches.as_ref().and_then(|bank|bank.records.iter().find(|r|r.ticket==input.ticket&&r.digest==input.receipt.source_digest()&&r.world.ptr_eq(&Arc::downgrade(input.world))&&model.owns(&r.model)));
            let unchanged=old.is_some()&&self.benches.as_ref().is_some_and(|bank|bank.excluded.iter().filter(|e|e.tile==input.ticket.tile).count()==count&&selected.clone().all(|b|bank.excluded.contains(&Excluded{tile:input.ticket.tile,row:b.row()})));
            if unchanged{continue;}
            let standing=input.receipt.instances().len().checked_sub(count).ok_or(Error::ForeignSource)?;
            // collision() reserves these exact real Source8V/12T boxes, row
            // spans and selected IDs. Its DTO remains alive during conversion.
            let recipe=size_of::<sop_world::native_benches::Collision>()
                +standing*(8*size_of::<[f64;3]>()+12*size_of::<[u32;3]>()+size_of::<(u32,std::ops::Range<u32>)>())
                +count*size_of::<u32>();
            let construction=if standing==0{0}else{super::cook::layer_construction_bytes(standing*8,standing*12).map_err(|_|Error::Limit)?};
            bytes=bytes.checked_add(recipe).and_then(|v|v.checked_add(construction)).ok_or(Error::Limit)?;
        }
        Ok(bytes)
    }
    pub fn bench_record_capacity_bytes(limits: Limits) -> usize {
        2 * (size_of::<Bank>() + limits.chunks * size_of::<Record>() + limits.props * size_of::<Excluded>())
            + limits.props * 16
            + limits.props * size_of::<Arc<Bench>>()
    }
    pub fn bench_plan_current(&self, sources: &[Source<'_>], wanted: &[Arc<Bench>]) -> bool {
        let Some(bank) = &self.benches else {
            return false;
        };
        bank.records.len() == sources.len()
            && wanted.len() == self.bench_count()
            && wanted.iter().all(|b| self.retains_bench(b))
            && sources.iter().all(|s| {
                bank.records.iter().any(|r| {
                    r.ticket == s.ticket
                        && r.digest == s.receipt.source_digest()
                        && r.world.ptr_eq(&Arc::downgrade(s.world))
                })
            })
            && bank.excluded.len()
                == wanted
                    .iter()
                    .filter(|b| sources.iter().any(|s| s.ticket.tile == b.ticket().tile))
                    .count()
            && wanted
                .iter()
                .filter(|b| sources.iter().any(|s| s.ticket.tile == b.ticket().tile))
                .all(|b| {
                    bank.excluded.contains(&Excluded {
                        tile: b.ticket().tile,
                        row: b.row(),
                    })
                })
    }
    pub fn bench_capacity(&self) -> usize {
        // A replacement plan can reuse its own slots, never an incumbent
        // bin, board, post or detached body from another family.
        self.limits.props - (self.props.len() - self.bench_count())
    }
    pub fn benches_current(&self) -> bool {
        self.chunks.iter().all(|c| {
            self.benches.as_ref().is_some_and(|b| {
                b.records
                    .iter()
                    .any(|r| r.ticket == c.ticket && r.digest == c.digest)
            })
        })
    }
    /// Same body filter and strict distance as bench_interested, including
    /// static, kinematic and sleeping bodies. Never truncate a large scene.
    pub fn bench_queries(&self) -> impl Fn([f64; 3]) -> bool + Copy + '_ {
        type Bounds = [(DVec3, f64); 384];
        type Sweep = super::furniture_sweep::Sweep<6>;
        const _: () = assert!(3 * (size_of::<Bounds>() + size_of::<Sweep>()) <= super::driver::CONTACT_MEMBERSHIP_SCRATCH_BYTES);
        let mut sweep = Sweep::new();
        let mut rows: Bounds = [(DVec3::ZERO, 0.); 384];
        let mut count = 0;
        for (h, b) in self.backend.world.bodies.iter() {
            if !b.is_enabled() || self.props.iter().any(|p| p.body.body == h) {
                continue;
            }
            count += 1;
            let Some(row) = rows.get_mut(count - 1) else { break };
            *row = (DVec3::from_array(b.translation().to_array()), 5. + b.linvel().length() * 2. * DT);
            // Widen only the index envelope for floating-point roundoff.
            let (at, radius) = *row;
            let pad = radius * 1.000001;
            sweep.add(count - 1, [at.x - pad, at.z - pad, at.x + pad, at.z + pad]);
        }
        move |point| {
            let Some(rows) = rows.get(..count) else {
                return self.bench_interested(point);
            };
            let c = DVec3::from_array(point);
            sweep.any(c.x, c.z, rows, |(at, radius)| (*at - c).length() < *radius)
        }
    }

    pub fn bench_interested(&self, centre: [f64; 3]) -> bool {
        let c = DVec3::from_array(centre);
        self.backend
            .world
            .bodies
            .iter()
            .filter(|(h, b)| b.is_enabled() && !self.props.iter().any(|p| p.body.body == *h))
            .any(|(_, b)| {
                let distance = (DVec3::from_array(b.translation().to_array()) - c).length();
                // Genuine body motion, one Source fixed-step safety margin and a
                // bounded early handoff around actual road/Walker/rail bodies.
                distance < 5. + b.linvel().length() * 2. * DT
            })
    }
    pub fn bench_count(&self) -> usize {
        self.props
            .iter()
            .filter(|p| matches!(p.source, PropSource::Bench(..)))
            .count()
    }
    pub fn retains_bench(&self, b: &Bench) -> bool {
        self.props.iter().filter_map(of).any(|o| same(&o, b))
    }
    pub fn bench_detached(&self, b: &Bench) -> Option<bool> {
        self.props
            .iter()
            .find(|p| of(p).is_some_and(|o| same(&o, b)))
            .map(|p| p.detached)
    }
    pub fn bench_pose(&self, epoch: u64, b: &Bench) -> Result<Option<[[f64; 4]; 4]>, Error> {
        self.check_epoch(epoch)?;
        let Some(p) = self
            .props
            .iter()
            .find(|p| of(p).is_some_and(|o| same(&o, b)))
        else {
            return Ok(None);
        };
        let (c, q) = self.backend.pose(p.body);
        Ok(Some(
            (DMat4::from_rotation_translation(DQuat::from_array(q), DVec3::from_array(c))
                * DMat4::from_translation(-DVec3::from_array(b.middle())))
            .to_cols_array_2d(),
        ))
    }
    pub fn prepare_benches<'a>(
        &'a mut self,
        epoch: u64,
        sources: &[Source<'_>],
        wanted: &[Arc<Bench>],
        model: &PreparedBenches,
        work: Work<'a>,
    ) -> Result<Prepared<'a>, Error> {
        self.check_epoch(epoch)?;
        self.validate_step_sources()?;
        self.check_shape_scope(work.cache,work._scope)?;
        if !self.actor_bank_ready()
            || sources.len() > self.limits.chunks
            || wanted.len() > self.bench_capacity()
            || wanted.len()
                + self
                    .props
                    .iter()
                    .filter(|p| !matches!(p.source, PropSource::Bench(..)))
                    .count()
                > self.limits.props

        {
            return Err(Error::Limit);
        }
        for (i, b) in wanted.iter().enumerate() {
            if !b.owns_map(&self.map)
                || !b.owns_model(model)
                || wanted[..i].iter().any(|o| same(o, b))
            {
                return Err(Error::ForeignSource);
            }
            if !self.retains_bench(b)
                && !sources.iter().any(|s| {
                    s.ticket == b.ticket() && b.owns_world(s.world) && b.owns_receipt(s.receipt)
                })
            {
                return Err(Error::ForeignSource);
            }
        }
        let mut retire = [false; NATIVE_R2_PROP_CAPACITY];
        for (i, p) in self.props.iter().enumerate() {
            if let Some(b) = of(p)
                && !wanted.iter().any(|w| same(w, &b))
            {
                if p.detached {
                    return Err(Error::Pinned(p.home));
                }
                if self.chunks.iter().any(|c| c.ticket.tile == b.ticket().tile)
                    && !sources.iter().any(|s| {
                        s.ticket.tile == b.ticket().tile
                            && s.receipt.instances().iter().any(|r| r.row == b.row())
                    })
                {
                    return Err(Error::ForeignSource);
                }
                retire[i] = true;
            }
        }
        let cold_meta = self.bench_cold_metadata_bytes();
        if self.bench_preparation_bytes(epoch,sources,wanted,model)? > work.scratch.bytes(){return Err(Error::Limit);}
        if cold_meta > work.scratch.bytes() {
            return Err(Error::Limit);
        }
        let mut bank = Bank::new(self.limits.chunks, self.limits.props)?;
        let mut new = Vec::new();
        new.try_reserve_exact(sources.len())
            .map_err(|_| Error::Limit)?;
        let mut construction = cold_meta;
        let mut new_bytes = 0;
        let mut new_count = 0;
        for (i, input) in sources.iter().enumerate() {
            if input.ticket.generation == 0
                || sources[..i]
                    .iter()
                    .any(|s| s.ticket.tile == input.ticket.tile)
                || !input.receipt.owns(input.world, input.receipt.catalogue())
                || !self.chunks.iter().any(|c| {
                    c.ticket == input.ticket
                        && c.digest == input.receipt.source_digest()
                        && Arc::ptr_eq(&c.world, input.world)
                        && self.expected.contains(&c.ticket)
                })
            {
                return Err(Error::ForeignSource);
            }
            let selected: Vec<_> = wanted
                .iter()
                .filter(|b| b.ticket().tile == input.ticket.tile)
                .cloned()
                .collect();
            let mut exclude: Vec<_> = selected
                .iter()
                .map(|b| Excluded {
                    tile: input.ticket.tile,
                    row: b.row(),
                })
                .collect();
            exclude.sort_unstable_by_key(|e| e.row);
            bank.excluded.extend_from_slice(&exclude);
            let old = self.benches.as_ref().and_then(|b| {
                b.records.iter().find(|r| {
                    r.ticket == input.ticket
                        && r.digest == input.receipt.source_digest()
                        && r.world.ptr_eq(&Arc::downgrade(input.world))
                        && model.owns(&r.model)
                })
            });
            let unchanged = old.is_some()
                && self
                    .benches
                    .as_ref()
                    .unwrap()
                    .excluded
                    .iter()
                    .filter(|e| e.tile == input.ticket.tile)
                    .copied()
                    .eq(exclude.iter().copied());
            if unchanged {
                bank.records.push(old.unwrap().clone());
                continue;
            }
            let recipe = input
                .receipt
                .collision(input.world, input.ticket, model, &selected)
                .map_err(|_| Error::ForeignSource)?;
            let vertices = recipe.positions().len();
            let triangles = recipe.triangles().len();
            let bound = if triangles == 0 {
                0
            } else {
                super::cook::layer_construction_bytes(vertices, triangles)
                    .map_err(|_| Error::Limit)?
            };
            construction = construction
                .checked_add(bound + recipe.retained_bytes())
                .ok_or(Error::Limit)?;
            if construction > work.scratch.bytes() || !work.cache.owns_temporary_cpu(work.scratch) {
                return Err(Error::Limit);
            }
            let (collider, bytes) = if triangles == 0 {
                (None, 0)
            } else {
                let c = ColliderBuilder::trimesh(
                    recipe
                        .positions()
                        .iter()
                        .map(|p| Vector::from_array(*p))
                        .collect(),
                    recipe.triangles().to_vec(),
                )
                .map_err(|_| Error::Backend)?
                .friction(0.7)
                .restitution(0.25)
                .build();
                let mesh = c.shape().as_trimesh().ok_or(Error::Backend)?;
                let bytes = super::cook::retained_mesh_bytes(mesh).map_err(|_| Error::Limit)?;
                if bytes > bound {
                    return Err(Error::Limit);
                }
                (Some(c), bytes)
            };
            new_bytes += bytes;
            new_count += usize::from(collider.is_some());
            bank.records.push(Record {
                ticket: input.ticket,
                world: Arc::downgrade(input.world),
                catalogue: Arc::downgrade(input.receipt.catalogue()),
                digest: input.receipt.source_digest(),
                model: model.identity(),
                collider: None,
                bytes,
            });
            new.push(New {
                index: bank.records.len() - 1,
                collider,
            });
        }
        if let Some(old) = &self.benches {
            for r in &old.records {
                if self.chunks.iter().any(|c| c.ticket == r.ticket)
                    && !bank.records.iter().any(|n| n.ticket == r.ticket)
                {
                    return Err(Error::Support(r.ticket.tile));
                }
            }
        }
        let count = self.static_colliders();
        let target=self.status().shape_reservation_bytes.checked_add(new_bytes).ok_or(Error::Limit)?;
        let shape_credit=self.pending_shape_credit(work.cache,work._scope,target)?;
        if count + new_count > self.limits.colliders
            || self
                .status()
                .shape_reservation_bytes
                .checked_add(new_bytes)
                .is_none_or(|b| b > self.limits.shape_bytes+shape_credit.as_ref().map_or(0,|p|p.bytes()))
            || self
                .status()
                .owned_bytes
                .checked_add(Self::bench_record_capacity_bytes(self.limits))
                .is_none_or(|b| b > self.record_limit())
        {
            return Err(Error::Limit);
        }
        Ok(Prepared {
            scene: self,
            bank,
            new,
            shape_credit,
            wanted: wanted.to_vec(),
            retire,
            _work: work,
        })
    }
    pub fn bench_status(&self) -> serde_json::Value {
        serde_json::json!({"kind":0,"mass":MASS,"tough":TOUGH,"give":GIVE,"standing_foot_kick":false,"records":Self::bench_record_capacity_bytes(self.limits),"static":self.benches.as_ref().map(|b|serde_json::json!({"tiles":b.records.len(),"colliders":b.count(),"bytes":b.bytes(),"excluded":b.excluded.len()})),"active":self.props.iter().filter_map(|p|{let b=of(p)?;let(c,q)=self.backend.pose(p.body);Some(serde_json::json!({"family":b.family(),"mass":p.mass(),"spills":p.spills,"row":b.row(),"tile":b.ticket().tile,"digest":b.source_digest(),"centre":c,"rotation":q,"detached":p.detached,"body_handle":p.body.body.into_raw_parts()}))}).collect::<Vec<_>>()})
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    mod dense;
    mod placement;
    use sop_world::{
        AssetSource,
        streaming::{Budget, Demand, TileId},
        tile_job::TileBytes,
        tile_sources::TileSources,
    };
    use std::{
        future::Future,
        path::PathBuf,
        task::{Context, Poll, Waker},
    };
    struct Files(PathBuf);
    impl AssetSource for Files {
        async fn read(&self, p: &str) -> anyhow::Result<Vec<u8>> {
            Ok(std::fs::read(self.0.join(p))?)
        }
        async fn read_optional(&self, p: &str) -> anyhow::Result<Option<Vec<u8>>> {
            match self.read(p).await {
                Ok(v) => Ok(Some(v)),
                Err(e)
                    if e.downcast_ref::<std::io::Error>()
                        .is_some_and(|e| e.kind() == std::io::ErrorKind::NotFound) =>
                {
                    Ok(None)
                }
                Err(e) => Err(e),
            }
        }
    }
    fn ready<T>(f: impl Future<Output = T>) -> T {
        let mut f = std::pin::pin!(f);
        match f.as_mut().poll(&mut Context::from_waker(Waker::noop())) {
            Poll::Ready(v) => v,
            _ => panic!("local file future"),
        }
    }
    #[test]
    fn actual_bench_standing_handoff_car_timber_and_shared_ownership() {
        let files = Files(std::env::var_os("SOP_TEST_UJEZD_DATA")
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from(env!("CARGO_MANIFEST_DIR"))
                .join("../../../public/data/ujezd_now")));
        let index = Arc::new(MapIndex::decode(&ready(files.read("index.json")).unwrap()).unwrap());
        let catalogue = Arc::new(
            Catalogue::decode(
                index.clone(),
                &ready(files.read("street-furniture.json")).unwrap(),
                &ready(files.read("lamps.bin.gz")).unwrap(),
            )
            .unwrap(),
        );
        let context = Arc::new(ready(TileSources::fetch(&files)).unwrap());
        let model = PreparedBenches::prepare().unwrap();
        let home = TileId(2, 1);
        let tile = ready(TileBytes::fetch(&files, &index, home))
            .unwrap()
            .build_r1(
                index.clone(),
                Some(context.clone()),
                Some(catalogue.clone()),
                || false,
            )
            .unwrap();
        let receipt = tile.benches.as_ref().unwrap().as_ref().unwrap().clone();
        assert_eq!(
            receipt
                .instances()
                .iter()
                .map(|r| r.row)
                .collect::<Vec<_>>(),
            [690,708,821,822,829,830,833,848,859,898,899,901,902,903,904,907,908]
        );
        let mut cache = Cache::new(Budget {
            cpu_bytes: 768 * 1024 * 1024,
            ..Default::default()
        })
        .unwrap();
        // This fixture reaches the real R2 Hatch/bench solve. Its shared owner
        // must fund the complete R2 mode before that owner is constructed.
        let scope = cache.reserve_temporary_cpu(super::super::R2_SHAPE_BYTES + super::super::R2_OWNER_RECORD_BYTES).unwrap();
        let _inputs = cache
            .reserve_temporary_cpu(
                catalogue.retained_bytes()
                    + context.retained_bytes()
                    + model.retained_bytes()
                    + index.retained_bytes().unwrap(),
            )
            .unwrap();
        cache
            .reconcile([Demand { cpu_required: false, gpu_requested: true,
                tile: home,
                priority: 0,
                required: true,
            }])
            .unwrap();
        let ticket = cache.requests()[0];
        let source = tile.physics.as_ref().unwrap().as_ref().unwrap();
        let cooked = Cooked::prepare(source, CookLimits::default(), || false).unwrap();
        let bytes = tile.cpu_budget_bytes;
        assert!(cache.finish(ticket, Ok((tile, bytes))));
        let world = &cache
            .resident(home)
            .unwrap()
            .payload
            .as_ref()
            .unwrap()
            .world;
        let before = Arc::strong_count(world);
        let bench = Bench::from_receipt(&receipt, world, ticket, 899, &model).unwrap();
        assert_eq!(
            Arc::strong_count(world),
            before,
            "actor provenance never pins birth World"
        );
        let assets = Arc::new(
            bins::Assets::prepare(Arc::new(
                sop_world::models::furniture_bins::PreparedBins::prepare().unwrap(),
            ))
            .unwrap(),
        );
        let mut scene = Scene::new(
            1,
            index.clone(),
            assets.clone(),
            Limits {
                shape_bytes: super::super::R2_SHAPE_BYTES,
                ..Default::default()
            },
        )
        .unwrap();
        scene.configure_r2_budget().unwrap();
        scene.expect(1, ticket).unwrap();
        scene.prepare_install(1, ticket, cooked).unwrap().publish();
        let sources = [Source {
            ticket,
            receipt: &receipt,
            world,
        }];
        let cold_bytes=scene.bench_preparation_bytes(1,&sources,&[],&model).unwrap();
        let scratch=cache.reserve_temporary_cpu(cold_bytes).unwrap();
        eprintln!("actual Home2_1 full standing bench cold construction invoice={cold_bytes}");
        let base = scene.status().shape_reservation_bytes;
        scene
            .prepare_benches(
                1,
                &sources,
                &[],
                &model,
                Work::prepare(&cache, &scope, &scratch).unwrap(),
            )
            .unwrap()
            .publish();
        assert!(scene.benches_current());
        assert_eq!(scene.bench_count(), 0);
        assert_eq!(scene.benches.as_ref().unwrap().count(), 1);
        assert_eq!(
            receipt
                .collision(world, ticket, &model, &[])
                .unwrap()
                .rows()
                .len(),
            17
        );
        assert!(scene.status().shape_reservation_bytes > base);
        // A purely standing bank has no birth/source pin of its own. Genuine
        // source retirement removes its collider/record, then a later demand
        // can reinstall from the still-current resident without an orphan mesh.
        scene.retire(1,ticket).unwrap();assert_eq!(scene.benches.as_ref().unwrap().count(),0);assert!(scene.benches.as_ref().unwrap().records.is_empty());
        let physics=cache.resident(home).unwrap().payload.as_ref().unwrap().physics.as_ref().unwrap().as_ref().unwrap();
        let _converted=cache.reserve_temporary_cpu(Cooked::conversion_bytes(physics).unwrap()).unwrap();
        let cooked=Cooked::prepare(physics,CookLimits::default(),||false).unwrap();scene.expect(1,ticket).unwrap();scene.prepare_install(1,ticket,cooked).unwrap().publish();
        let foreign = Cache::<PreparedTile>::new(Budget::default()).unwrap();
        let wrong = foreign.reserve_temporary_cpu(64 * 1024 * 1024).unwrap();
        assert!(matches!(
            Work::prepare(&cache, &scope, &wrong),
            Err(Error::ForeignSource)
        ));
        // Two surveyed non-bench families share the same bank, each with
        // its own physical box, material policy and exact standing exclusion.
        {
            let pair = [690,821].map(|row| Bench::from_receipt(&receipt,world,ticket,row,&model).unwrap());
            let bytes=scene.bench_preparation_bytes(1,&sources,&pair,&model).unwrap();
            let work=cache.reserve_temporary_cpu(bytes).unwrap();
            scene.prepare_benches(1,&sources,&pair,&model,Work::prepare(&cache,&scope,&work).unwrap()).unwrap().publish();
            assert_eq!(scene.bench_count(),2);
            for (p,rule) in scene.props.iter().zip([(140.,7.,0.35),(25.,7.,0.25)]) {
                assert_eq!((p.mass(),p.tough(),p.give()),rule);
                assert!(!p.detached);
            }
            let rows=receipt.collision(world,ticket,&model,&pair).unwrap();
            assert_eq!(rows.excluded(),[690,821]);
            assert_eq!(rows.rows().len(),15);
            scene.prepare_benches(1,&sources,&[],&model,Work::prepare(&cache,&scope,&scratch).unwrap()).unwrap().publish();
            assert_eq!(scene.bench_count(),0);
        }
        // Exercise the real swept foot input on surveyed metal container 833.
        // Start the subsequent driving fixture from its original clean scene.
        {
            let b=Bench::from_receipt(&receipt,world,ticket,833,&model).unwrap();
            let [x,y,z,angle]=b.spot();
            let (s,c)=angle.sin_cos();
            let pieces=[b];
            let work=cache.reserve_temporary_cpu(scene.bench_preparation_bytes(1,&sources,&pieces,&model).unwrap()).unwrap();
            scene.prepare_benches(1,&sources,&pieces,&model,Work::prepare(&cache,&scope,&work).unwrap()).unwrap().publish();
            let mut w=sop_core::player::Walker{x:x-1.3*c,y:y-1.3*s,vx:2.99*c,vy:2.99*s,..Default::default()};
            scene.kick_bins(1,&w,(Some(z), 2),&mut||panic!("slow"),|_,_|panic!("slow")).unwrap();
            w.vx=4.5*c; w.vy=4.5*s;
            scene.kick_bins(1,&w,(Some(z+2.), 2),&mut||panic!("deck"),|_,_|panic!("deck")).unwrap();
            let mut draws=0;
            let mut hits=0;
            for _ in 0..2 {
                scene.kick_bins(1,&w,(Some(z), 2),&mut||{draws+=1;0.75},|k,_|{
                    assert_eq!((k.row,k.container,k.spill),(833,true,6));
                    assert!((k.speed-4.5*(70_f64/300.).sqrt()).abs()<1e-8);
                    assert!(k.velocity[0]*c+k.velocity[1]*s>2.);
                    hits+=1;
                }).unwrap();
            }
            assert_eq!((draws,hits),(1,1));
            assert_eq!(scene.bin_spill_motion(833).unwrap().2, Some(2));
            scene.note_spill_level(833, -1);
            assert_eq!(scene.bin_spill_motion(833).unwrap().2, Some(2));
            castor_grip(&mut scene.backend,&scene.props);
            let handle=scene.props[0].body;
            assert_eq!(scene.backend.world.colliders[handle.collider].friction(),0.45);
            assert!(scene.backend.world.bodies[handle.body].is_dynamic());
            drop(scene);
            scene=Scene::new(1,index.clone(),assets,Limits{shape_bytes:super::super::R2_SHAPE_BYTES,..Default::default()}).unwrap();
            scene.configure_r2_budget().unwrap();
            scene.expect(1,ticket).unwrap();
            scene.prepare_install(1,ticket,Cooked::prepare(physics,CookLimits::default(),||false).unwrap()).unwrap().publish();
        }
        let props = [bench.clone()];
        scene
            .prepare_benches(
                1,
                &sources,
                &props,
                &model,
                Work::prepare(&cache, &scope, &scratch).unwrap(),
            )
            .unwrap()
            .publish();
        assert_eq!(scene.bench_count(), 1);
        assert_eq!(
            scene.with_render_poses(|p| p.len()).unwrap(),
            0,
            "bench never becomes a Bin packet"
        );
        let body = scene.props[0].body.body;
        let box_rows = receipt.collision(world, ticket, &model, &props).unwrap();
        assert_eq!(box_rows.excluded(), [899]);
        assert_eq!(box_rows.rows().iter().map(|r|r.0).collect::<Vec<_>>(),[690,708,821,822,829,830,833,848,859,898,901,902,903,904,907,908]);
        scene
            .prepare_benches(
                1,
                &sources,
                &props,
                &model,
                Work::prepare(&cache, &scope, &scratch).unwrap(),
            )
            .unwrap()
            .publish();
        assert_eq!(scene.props[0].body.body, body);
        let c = bench.centre();
        let walker = sop_core::player::Walker {
            x: c[0],
            y: -c[2],
            vx: 6.,
            ..Default::default()
        };
        scene.kick_boards(1, &walker, 0, true, &mut ||panic!("bench")).unwrap();
        assert!(
            !scene.props[0].detached,
            "Source kind0 has no standing foot kick"
        );
        // A genuine Source-ground R2 Hatch approaches the actual bench. Contact
        // and detachment come solely from its real solver pair and Source rule.
        let mut car = sop_core::driving::Car::new(77.3889562505586,-163.21171982361324,1.6079293791713634);
        car.vx = -0.0011400164631048266;car.vy=0.000112461248389538;
        let approach=[car.x,car.y];let target=[78.8,-156.6];let mut after_hit=0;
        let mut support = sop_core::support::Support::default();
        let input = actors::Inputs::default();
        let mut fixing = None;
        for _ in 0..600 {
            support.track(&**world, car.x, car.y);
            let m = sop_core::presentation::car_transform(&car, &support, &**world)
                .unwrap()
                .render_matrix_f64()
                .to_cols_array_2d();
            let controls=Some(if fixing.is_some(){sop_core::driving::Controls{handbrake:true,..Default::default()}}else{
                        let dx=target[0]-approach[0];let dy=target[1]-approach[1];let t=(((car.x-approach[0])*dx+(car.y-approach[1])*dy)/(dx*dx+dy*dy)).clamp(0.,1.);
                        let mut at=[approach[0]+dx*t,approach[1]+dy*t];let d=(target[0]-at[0]).hypot(target[1]-at[1]);if d>=6.{at=[at[0]+(target[0]-at[0])*6./d,at[1]+(target[1]-at[1])*6./d];}else{at=target;}
                        let v=car.vx.hypot(car.vy);let distance=(at[0]-car.x).hypot(at[1]-car.y);let error=((at[1]-car.y).atan2(at[0]-car.x)-car.h).sin().atan2(((at[1]-car.y).atan2(at[0]-car.x)-car.h).cos());let curve=2.*error.sin()/distance.max(3.);let range=(2.42_f64/5.28).atan().min(0.065+(2.42*12./(v*v+1.)).atan());
                        sop_core::driving::Controls{throttle:(((if error.abs()>0.3{3.}else{8.})-v)*0.8).clamp(-1.,1.),steer:(((2.42*curve).atan()+0.0027*v*v*curve)/range).clamp(-1.,1.),..Default::default()}
                    });
            scene.prepare_r2(1, &car, m, &input).unwrap();
            scene
                .run_r2(
                    1,
                    &mut car,
                    controls,
                    &input,
                    Default::default(),
                )
                .unwrap();
            let batch = scene.take_r2_prop_impacts(1).unwrap();
            for r in batch.records() {
                if r.rule.detachment() {
                    assert!(r.rule.is_bench());
                    fixing = Some(*r);
                }
            }
            scene.acknowledge_r2(1).unwrap();
            if fixing.is_some(){after_hit+=1;if after_hit>=90{break;}}
        }
        let fixing = fixing.expect("actual R2 Hatch never contacted genuine bench899");
        assert!(fixing.fixing_speed.unwrap() > TOUGH);
        assert!(scene.props[0].detached);
        assert_eq!(scene.props[0].body.body, body);
        assert_eq!(fixing.notice.unwrap().mass, car.mass());
        assert!((fixing.damage - fixing.fixing_speed.unwrap() * GIVE * 0.5 * 0.85).abs() < 1e-10);
        assert_eq!(scene.bench_detached(&bench), Some(true));
        assert!(scene.bench_pose(1, &bench).unwrap().is_some());
        let refusal=scene.prepare_benches(1,&sources,&[],&model,Work::prepare(&cache,&scope,&scratch).unwrap()).err();
        assert!(matches!(refusal,Some(Error::Pinned(t))if t==home), "same real detached bench must pin home: {refusal:?}");
        // Explicit downward-velocity fixture on the SAME genuine bench and
        // captured Source ground, separate from the ordinary car-hit claim.
        let chassis = scene.r2_body().unwrap();
        scene.backend.world.bodies[chassis.body].set_enabled(false);
        scene.backend.world.bodies[body]
            .set_translation(Vector::from_array([c[0], c[1] + 2., c[2]]), true);
        scene.backend.world.bodies[body].set_linvel(Vector::new(0., -7., 0.), true);
        scene.backend.world.bodies[body].set_angvel(Vector::ZERO, true);
        scene.props[0].heard_step = None;
        let mut effects = super::super::prop_impacts::Effects::default();
        let mut floor = None;
        for n in 1..90 {
            let motion =
                super::super::prop_impacts::Motion::sample(&scene.backend, scene.props[0].body)
                    .unwrap();
            scene.backend.step();
            effects.begin();
            if let Some(hit) = landing(&scene.backend, &scene.props[0], motion).unwrap() {
                effects
                    .furniture_landing(&scene.backend, &mut scene.props[0], hit, 1000 + n)
                    .unwrap();
            }
            effects.finish();
            let batch = effects.take(1, 1000 + n).unwrap();
            for r in batch.records() {
                assert!(r.rule.landing());
                let c=scene.backend.world.bodies[scene.props[0].body.body].translation();
                assert_eq!(r.effect_at,[c.x,-c.z]);
                assert_eq!(r.notice.unwrap().mass, MASS);
                floor = Some(*r);
            }
            if floor.is_some() {
                break;
            }
        }
        let floor = floor.expect("real static Source-ground solver landing missing");
        assert!(
            floor.closing_speed > 2.5
                && floor.notice.unwrap().by_prop
                && floor.damage == 0.
                && floor.dent_force == 0.
        );
        eprintln!(
            "bench explicit downward-velocity Source-ground landing speed={} mass={}",
            floor.closing_speed,
            floor.notice.unwrap().mass
        );
        let i = receipt.instances().iter().find(|r| r.row == 899).unwrap();
        assert_eq!(
            receipt.standing_cell(0, i.spot[0], i.spot[1], 0, |r| r == 899),
            0
        );
        assert_eq!(
            receipt.standing_cell(255, i.spot[0], i.spot[1], 0, |_| true),
            255
        );
        let dense = ready(TileBytes::fetch(&files, &index, TileId(1, 2)))
            .unwrap()
            .build_r1(index.clone(), Some(context), Some(catalogue), || false)
            .unwrap();
        let all = dense.benches.as_ref().unwrap().as_ref().unwrap();
        let complete = all.instances().len();
        assert_eq!(all.instances().iter().filter(|i|i.family == sop_world::models::furniture_solids::Family::Bench).count(),42);
        let recipe = all
            .collision(
                &dense.world,
                Ticket {
                    tile: TileId(1, 2),
                    generation: 1,
                },
                &model,
                &[],
            )
            .unwrap();
        assert_eq!(recipe.rows().len(), complete);
        assert_eq!(recipe.positions().len(), complete * 8);
        assert_eq!(recipe.triangles().len(), complete * 12);
        // Coupled source-ticket lifecycle: the already detached body sleeps on
        // REAL neighboring Source support while its birth World is destroyed.
        // This is an explicit ownership setup, not an ordinary driving claim.
        let birth=Arc::downgrade(world);
        let neighbor=TileId(2,2);
        let p=ready(TileBytes::fetch(&files,&index,neighbor)).unwrap().build_r1(index.clone(),dense.source_context.clone(),Some(bench.catalogue().clone()),||false).unwrap();
        cache.reconcile([Demand{ cpu_required: false, gpu_requested: true,tile:home,priority:0,required:true},Demand{ cpu_required: false, gpu_requested: true,tile:neighbor,priority:0,required:true}]).unwrap();let next=cache.requests()[0];
        let cooked=Cooked::prepare(p.physics.as_ref().unwrap().as_ref().unwrap(),CookLimits::default(),||false).unwrap();let bytes=p.cpu_budget_bytes;assert!(cache.finish(next,Ok((p,bytes))));scene.expect(1,next).unwrap();scene.prepare_install(1,next,cooked).unwrap().publish();
        let n=cache.resident(neighbor).unwrap().payload.as_ref().unwrap();let ground=n.world.ground(80.,10.);assert!(ground.is_finite());
        scene.backend.world.bodies[body].set_translation(Vector::new(80.,ground+0.6,-10.),true);scene.backend.world.bodies[body].set_linvel(Vector::ZERO,true);scene.backend.world.bodies[body].set_angvel(Vector::ZERO,true);scene.backend.world.bodies[body].sleep();scene.prepare_pins(None,None).unwrap();
        assert!(scene.pins.requires(neighbor)&&!scene.pins.requires(home));assert_eq!(scene.retire(1,next),Err(Error::Pinned(neighbor)),"sleeping body's CURRENT support is mandatory");
        scene.retire(1,ticket).unwrap();cache.reconcile([Demand{ cpu_required: false, gpu_requested: true,tile:neighbor,priority:0,required:true}]).unwrap();assert!(birth.upgrade().is_none(),"independent detached actor must not retain its birth World");
        let n=cache.resident(neighbor).unwrap().payload.as_ref().unwrap();let nr=n.benches.as_ref().unwrap().as_ref().unwrap();
        let neighbor_sources=[Source{ticket:next,receipt:nr,world:&n.world}];
        let neighbor_bytes=scene.bench_preparation_bytes(1,&neighbor_sources,&props,&model).unwrap();let scratch=cache.reserve_temporary_cpu(neighbor_bytes).unwrap();
        eprintln!("actual Home2_2 complete standing bench cold construction invoice={neighbor_bytes}");
        scene.prepare_benches(1,&neighbor_sources,&props,&model,Work::prepare(&cache,&scope,&scratch).unwrap()).unwrap().publish();
        assert_eq!(scene.props[0].body.body,body);assert!(scene.props[0].detached);
        let p=ready(TileBytes::fetch(&files,&index,home)).unwrap().build_r1(index.clone(),dense.source_context.clone(),Some(bench.catalogue().clone()),||false).unwrap();assert_eq!(p.source_digest,bench.source_digest());
        cache.reconcile([Demand{ cpu_required: false, gpu_requested: true,tile:home,priority:0,required:true},Demand{ cpu_required: false, gpu_requested: true,tile:neighbor,priority:0,required:true}]).unwrap();let returned=cache.requests()[0];assert_ne!(returned,ticket);
        let cooked=Cooked::prepare(p.physics.as_ref().unwrap().as_ref().unwrap(),CookLimits::default(),||false).unwrap();let bytes=p.cpu_budget_bytes;assert!(cache.finish(returned,Ok((p,bytes))));scene.expect(1,returned).unwrap();scene.prepare_install(1,returned,cooked).unwrap().publish();
        let n=cache.resident(neighbor).unwrap().payload.as_ref().unwrap();let h=cache.resident(home).unwrap().payload.as_ref().unwrap();let hr=h.benches.as_ref().unwrap().as_ref().unwrap();let nr=n.benches.as_ref().unwrap().as_ref().unwrap();
        assert!(!bench.owns_world(&h.world)&&!bench.owns_receipt(hr));
        assert_ne!(returned, ticket, "real reloaded Source has a new full ticket");
        assert!(!scene.benches_current(), "new Source cannot reuse retired bench generation");
        let returning_recipe=hr.collision(&h.world,returned,&model,&props).unwrap();assert_eq!(returning_recipe.excluded(),[899]);assert_eq!(returning_recipe.rows().iter().map(|r|r.0).collect::<Vec<_>>(),[690,708,821,822,829,830,833,848,859,898,901,902,903,904,907,908]);
        scene.prepare_benches(1,&[Source{ticket:next,receipt:nr,world:&n.world},Source{ticket:returned,receipt:hr,world:&h.world}],&props,&model,Work::prepare(&cache,&scope,&scratch).unwrap()).unwrap().publish();
        assert!(scene.benches_current(), "matching real Source bench publication unblocks readiness");
        assert_eq!(scene.bench_count(),1);assert_eq!(scene.props[0].body.body,body);assert!(scene.props[0].detached);assert_eq!(scene.benches.as_ref().unwrap().excluded.iter().filter(|e|e.tile==home&&e.row==899).count(),1);
        let position=scene.backend.pose(scene.props[0].body).0;assert_eq!(position,[80.,ground+0.6,-10.]);let rigid=bench.pose(scene.bench_pose(1,&bench).unwrap().unwrap(),true).unwrap();assert!(rigid.detached());assert_eq!(rigid.source().row(),899);
        let old=hr.instances().iter().find(|r|r.row==899).unwrap();assert_eq!(hr.standing_cell(0,old.spot[0],old.spot[1],0,|row|row==bench.row()&&scene.bench_detached(&bench)==Some(true)),0,"returning birth standing cells must stay withdrawn");
        eprintln!("bench coupled birth retirement/return: old={ticket:?} new={returned:?} body={body:?} sleeping={} remainingRows=16 birthWorldDropped=true",scene.backend.world.bodies[body].is_sleeping());
        let joint = index.cols as usize * index.rows as usize
            + 64 * 1024
            + 128 * 1024
            + Scene::r2_record_capacity_bytes(Limits::default())
            + Scene::step_record_capacity_bytes()
            + Scene::board_record_capacity_bytes()
            + Scene::bench_record_capacity_bytes(Limits::default());
        assert!(joint <= R2_OWNER_RECORD_BYTES);
        eprintln!(
            "bench actual row899 damage={} speed={} notice={:?}; Prop={} Bank={} Invoice={} HomeJoint={} Shapes={} descriptor={} dense42Recipe={}",
            fixing.damage,
            fixing.fixing_speed.unwrap(),
            fixing.notice.map(|n| (n.speed, n.mass)),
            size_of::<Prop>(),
            scene.benches.as_ref().unwrap().records_bytes(),
            Scene::bench_record_capacity_bytes(Limits::default()),
            joint,
            scene.status().shape_reservation_bytes,
            bench.retained_bytes(),
            recipe.retained_bytes()
        );
    }
}
