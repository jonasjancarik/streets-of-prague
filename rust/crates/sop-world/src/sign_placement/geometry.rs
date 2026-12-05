//! CPU sign packets only. The authoritative factory accepts frozen committed
//! inputs; recorded/manual packets are a distinct type and cannot become one.
use super::{
    Budget, Catalogue, Environment, Error, Limits, PreparedWorker, WorkerInput,
    parking::{CatalogueSnapshot, Committed, InputSnapshot},
};
use std::{
    mem::size_of,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
};
pub mod atlas;
mod build;
mod math;
pub mod mount;
mod parts;
/// Cooperative job flag. Once true it remains true for this preparation; a new
/// attempt uses a fresh flag/budget. Polling must not mutate source providers.
pub trait Control {
    fn cancelled(&self) -> bool;
}
pub struct NeverCancel;
impl Control for NeverCancel {
    fn cancelled(&self) -> bool {
        false
    }
}
impl Control for AtomicBool {
    fn cancelled(&self) -> bool {
        self.load(Ordering::Relaxed)
    }
}
#[derive(Clone, Copy)]
pub struct GeometryLimits {
    pub shared: Limits,
    pub vertices: usize,
    pub parts: usize,
    pub mounts: usize,
    pub primitives: usize,
}
impl Default for GeometryLimits {
    fn default() -> Self {
        Self {
            shared: Limits::default(),
            vertices: 1_000_000,
            parts: 65536,
            mounts: 65536,
            primitives: 4_000_000,
        }
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GeometryError {
    Data(Error),
    Cancelled,
}
#[derive(Clone, Copy, Debug)]
pub struct Sphere {
    pub center: [f64; 3],
    pub radius: f64,
}
pub struct MeshArrays {
    position: Vec<[f32; 3]>,
    normal: Vec<[f32; 3]>,
    uv: Vec<[f32; 2]>,
    color: Vec<[f32; 3]>,
    posts: Vec<[f32; 4]>,
    post_parts: Vec<f32>,
    ranges: Vec<[f32; 2]>,
    mounts: Vec<[f32; 6]>,
    sphere: Sphere,
}
impl MeshArrays {
    pub fn position(&self) -> &[[f32; 3]] {
        &self.position
    }
    pub fn normal(&self) -> &[[f32; 3]] {
        &self.normal
    }
    pub fn uv(&self) -> &[[f32; 2]] {
        &self.uv
    }
    pub fn color(&self) -> &[[f32; 3]] {
        &self.color
    }
    pub fn posts(&self) -> &[[f32; 4]] {
        &self.posts
    }
    pub fn post_parts(&self) -> &[f32] {
        &self.post_parts
    }
    pub fn ranges(&self) -> &[[f32; 2]] {
        &self.ranges
    }
    pub fn mounts(&self) -> &[[f32; 6]] {
        &self.mounts
    }
    pub fn sphere(&self) -> Sphere {
        self.sphere
    }
    pub fn range(&self, part: usize) -> Option<[usize; 2]> {
        self.ranges
            .get(part)
            .map(|r| [r[0] as usize, r[1] as usize])
    }
}
enum Recipe {
    Bound(CatalogueSnapshot),
    Recorded(Catalogue),
}
pub struct TrafficAtlasRecipe {
    source: Recipe,
}
impl TrafficAtlasRecipe {
    fn catalogue(&self) -> &Catalogue {
        match &self.source {
            Recipe::Bound(c) => c.catalogue(),
            Recipe::Recorded(c) => c,
        }
    }
    pub fn names(&self) -> &[String] {
        self.catalogue().names()
    }
    pub fn cols(&self) -> usize {
        self.catalogue().cols()
    }
    /// Compatibility only; this does not assert pixels, fonts, material or GPU readiness.
    pub fn compatible_prefix(&self, required: &Self) -> bool {
        match (&self.source, &required.source) {
            (Recipe::Bound(a), Recipe::Bound(b)) => {
                a.shares_owner(b)
                    && a.catalogue().cols() == b.catalogue().cols()
                    && a.catalogue().names().len() >= b.catalogue().names().len()
            }
            _ => false,
        }
    }
}
#[derive(Clone)]
pub struct DirectionAtlasKey(Arc<()>);
impl DirectionAtlasKey {
    pub fn same_recipe(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.0, &other.0)
    }
}
pub struct PacketData {
    worker: PreparedWorker,
    traffic: Option<MeshArrays>,
    directions: Option<MeshArrays>,
    traffic_atlas: Option<TrafficAtlasRecipe>,
    direction_key: DirectionAtlasKey,
    work: u64,
    charged_bytes: usize,
}
impl PacketData {
    pub fn worker(&self) -> &PreparedWorker {
        &self.worker
    }
    pub fn traffic(&self) -> Option<&MeshArrays> {
        self.traffic.as_ref()
    }
    pub fn directions(&self) -> Option<&MeshArrays> {
        self.directions.as_ref()
    }
    pub fn traffic_atlas(&self) -> Option<&TrafficAtlasRecipe> {
        self.traffic_atlas.as_ref()
    }
    pub fn direction_atlas_key(&self) -> DirectionAtlasKey {
        self.direction_key.clone()
    }
    pub fn work(&self) -> u64 {
        self.work
    }
    pub fn charged_bytes(&self) -> usize {
        self.charged_bytes
    }
    pub fn validate_native_data(&self) -> Result<(), Error> {
        self.worker.validate_native_data()?;
        for m in [&self.traffic, &self.directions].into_iter().flatten() {
            if !m
                .position
                .iter()
                .flatten()
                .chain(m.normal.iter().flatten())
                .chain(m.uv.iter().flatten())
                .chain(m.color.iter().flatten())
                .all(|n| n.is_finite())
                || !m.sphere.center.into_iter().all(f64::is_finite)
                || !m.sphere.radius.is_finite()
            {
                return Err(Error::Invalid);
            }
        }
        Ok(())
    }
}
pub struct Packet {
    data: PacketData,
    catalogue: CatalogueSnapshot,
    inputs: InputSnapshot,
}
impl Packet {
    pub fn belongs_to(&self, source: &Committed) -> bool {
        self.catalogue.same_version(source.catalogue()) && self.inputs.same_version(source.inputs())
    }
    pub fn data(&self) -> &PacketData {
        &self.data
    }
    pub fn catalogue(&self) -> &CatalogueSnapshot {
        &self.catalogue
    }
    pub fn inputs(&self) -> &InputSnapshot {
        &self.inputs
    }
}
/// Consuming handoff from the genuine committed factory only. Manual recorded
/// packets have no conversion. Global source/graph snapshots drop here after
/// the host has made its authenticated immutable receipt and UV mapping.
pub(crate) struct LiveParts {
    pub worker: PreparedWorker,
    pub traffic: Option<MeshArrays>,
    pub directions: Option<MeshArrays>,
}
impl LiveParts {
    pub fn retained_bytes(&self)->usize {
        std::mem::size_of::<Self>()-std::mem::size_of::<PreparedWorker>()+self.worker.retained_bytes()
            +[self.traffic.as_ref(),self.directions.as_ref()].into_iter().flatten().map(MeshArrays::retained_bytes).sum::<usize>()
    }
    pub fn remap_traffic_uv(&mut self,art:&crate::models::road_signs::Map,mapping:&[u32])->anyhow::Result<()> {
        if let Some(mesh)=&mut self.traffic {for uv in &mut mesh.uv {*uv=art.remap_uv(*uv,mapping)?;}}
        Ok(())
    }
}
impl MeshArrays {
    pub fn retained_bytes(&self)->usize {
        std::mem::size_of::<Self>()+self.position.capacity()*12+self.normal.capacity()*12+self.uv.capacity()*8+self.color.capacity()*12+self.posts.capacity()*16+self.post_parts.capacity()*4+self.ranges.capacity()*8+self.mounts.capacity()*24
    }
}
impl Packet {
    pub(crate) fn into_live_parts(self)->LiveParts {
        let PacketData{worker,traffic,directions,..}=self.data;
        LiveParts{worker,traffic,directions}
    }
}
pub struct RecordedPacket {
    data: PacketData,
}
impl RecordedPacket {
    pub fn data(&self) -> &PacketData {
        &self.data
    }
}
fn check_limits(l: GeometryLimits) -> Result<(), Error> {
    let m = GeometryLimits::default();
    if l.vertices > m.vertices
        || l.parts > m.parts
        || l.mounts > m.mounts
        || l.primitives > m.primitives
    {
        return Err(Error::Limit);
    }
    Ok(())
}
fn recorded_catalogue(c: &Catalogue, b: &mut Budget) -> Result<Catalogue, Error> {
    let mut names = b.reserve(c.names().len())?;
    for name in c.names() {
        b.take(name.len() + 1)?;
        b.bytes(name.len())?;
        let mut s = String::new();
        s.try_reserve_exact(name.len())
            .map_err(|_| Error::Allocation)?;
        s.push_str(name);
        names.push(s);
    }
    Ok(Catalogue {
        names,
        cols: c.cols(),
        limits: b.limits,
    })
}
fn run(
    input: WorkerInput<'_>,
    recipe: Option<TrafficAtlasRecipe>,
    e: &mut impl Environment,
    l: GeometryLimits,
    b: &mut Budget,
) -> Result<PacketData, Error> {
    b.take(0)?;
    let worker = super::worker::prepare_in(input, e, b)?;
    finish(worker, recipe, l, b)
}
fn finish(
    worker: PreparedWorker,
    recipe: Option<TrafficAtlasRecipe>,
    l: GeometryLimits,
    b: &mut Budget,
) -> Result<PacketData, Error> {
    let (traffic, directions) = build::prepare(
        &worker,
        recipe.as_ref().map(TrafficAtlasRecipe::catalogue),
        l,
        b,
    )?;
    for g in &worker.groups {
        b.take(1)?;
        let m = match g.mesh {
            0 => traffic.as_ref(),
            1 => directions.as_ref(),
            _ => return Err(Error::Invalid),
        }
        .ok_or(Error::Invalid)?;
        if g.part < 0 || m.range(g.part as usize).is_none() {
            return Err(Error::Invalid);
        }
    }
    b.bytes(2 * size_of::<usize>())?;
    let direction_key = DirectionAtlasKey(Arc::new(()));
    let traffic_atlas = if traffic.is_some() { recipe } else { None };
    b.take(0)?;
    Ok(PacketData {
        worker,
        traffic,
        directions,
        traffic_atlas,
        direction_key,
        work: b.work,
        charged_bytes: b.bytes,
    })
}
fn error(e: Error, b: &Budget) -> GeometryError {
    if b.cancelled {
        GeometryError::Cancelled
    } else {
        GeometryError::Data(e)
    }
}
/// Native-bound CPU preparation. No pixel/material/GPU readiness is inferred.
pub fn prepare_packet(
    source: &Committed,
    e: &mut impl Environment,
    l: GeometryLimits,
    control: &impl Control,
) -> Result<Packet, GeometryError> {
    check_limits(l).map_err(GeometryError::Data)?;
    if control.cancelled() {
        return Err(GeometryError::Cancelled);
    }
    let mut b = Budget::controlled(l.shared, control).map_err(|e| {
        if control.cancelled() {
            GeometryError::Cancelled
        } else {
            GeometryError::Data(e)
        }
    })?;
    let result = (|| {
        b.bytes(source.retained_bytes_bound() + size_of::<Packet>())?;
        let recipe = source.output().points().map(|_| TrafficAtlasRecipe {
            source: Recipe::Bound(source.catalogue().clone()),
        });
        let input = WorkerInput {
            catalogue: source
                .output()
                .points()
                .map(|_| source.catalogue().catalogue()),
            points: source.output().points().unwrap_or(&[]),
            directions: source.output().directions().unwrap_or(&[]),
        };
        let data = run(input, recipe, e, l, &mut b)?;
        Ok(Packet {
            data,
            catalogue: source.catalogue().clone(),
            inputs: source.inputs().clone(),
        })
    })();
    result.map_err(|e| error(e, &b))
}
/// Unbound source/recorded CPU work only. This type cannot become Packet.
pub fn prepare_recorded(
    input: WorkerInput<'_>,
    e: &mut impl Environment,
    l: GeometryLimits,
    control: &impl Control,
) -> Result<RecordedPacket, GeometryError> {
    check_limits(l).map_err(GeometryError::Data)?;
    if control.cancelled() {
        return Err(GeometryError::Cancelled);
    }
    let mut b = Budget::controlled(l.shared, control).map_err(|e| {
        if control.cancelled() {
            GeometryError::Cancelled
        } else {
            GeometryError::Data(e)
        }
    })?;
    let result = (|| {
        b.bytes(size_of::<RecordedPacket>())?;
        let recipe = if let Some(c) = input.catalogue {
            Some(TrafficAtlasRecipe {
                source: Recipe::Recorded(recorded_catalogue(c, &mut b)?),
            })
        } else {
            None
        };
        run(input, recipe, e, l, &mut b).map(|data| RecordedPacket { data })
    })();
    result.map_err(|e| error(e, &b))
}
/// Explicit recorded source branch, never a missing-ground native fallback.
pub fn prepare_recorded_absent(
    l: GeometryLimits,
    control: &impl Control,
) -> Result<RecordedPacket, GeometryError> {
    check_limits(l).map_err(GeometryError::Data)?;
    if control.cancelled() {
        return Err(GeometryError::Cancelled);
    }
    let mut b = Budget::controlled(l.shared, control).map_err(|e| {
        if control.cancelled() {
            GeometryError::Cancelled
        } else {
            GeometryError::Data(e)
        }
    })?;
    let result = (|| {
        b.bytes(size_of::<RecordedPacket>())?;
        let worker = super::worker::absent_in(&mut b)?;
        finish(worker, None, l, &mut b).map(|data| RecordedPacket { data })
    })();
    result.map_err(|e| error(e, &b))
}
