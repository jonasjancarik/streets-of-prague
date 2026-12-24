//! Bounded cold conversion of the sealed authoritative World receipt.
//! No World.mesh access, collider installation, source I/O or render LOD.
use super::Cooked;
use rapier3d_f64::parry::{
    partitioning::{BvhNodeIndex, BvhNodeWide},
    shape::{TriMesh, TriMeshFlags},
};
use rapier3d_f64::{math::Vector, prelude::ColliderBuilder};
use sop_world::physics_source::{Coverage, Kind, Prepared, Role};

/// Collider/Arc/vector bookkeeping and conservative allocation overhead per
/// immutable layer, in addition to Parry's actual owned shape capacities.
const STATIC_LAYER_OVERHEAD: usize = 4096;
/// Pinned Parry0.31.1 special1/2-leaf paths push into initially empty Vecs.
/// The pinned Rust Vec minimum capacity is4 for these element sizes. Include
/// the actual fixed TriMesh and node/parent/Option-index backing allocations,
/// separately from converted vertex/index arrays and existing Collider/Arc cost.
const MIN_STATIC_TOPOLOGY: usize = std::mem::size_of::<TriMesh>()
    + 4 * (std::mem::size_of::<BvhNodeWide>()
        + std::mem::size_of::<BvhNodeIndex>()
        + std::mem::size_of::<Option<BvhNodeIndex>>());
pub(super) fn unreported_leaf_storage(triangles: usize) -> Result<usize, CookError> {
    // Bvh::from_iter reserves dense0..triangle_count keys once in VecMap.
    // reserve_len on the empty Vec produces max(n,4) for Option<usize>-sized
    // entries; no flags/geometry mutation follows this immutable construction.
    // Parry's getter multiplies that capacity by Index, omitting Option's tag.
    triangles
        .max(4)
        .checked_mul(
            std::mem::size_of::<Option<BvhNodeIndex>>() - std::mem::size_of::<BvhNodeIndex>(),
        )
        .ok_or(CookError::Limit)
}
pub(super) fn layer_construction_bytes(vertices: usize, triangles: usize) -> Result<usize, CookError> {
    let variable = vertices
        .checked_mul(48)
        .and_then(|v| triangles.checked_mul(256).and_then(|t| v.checked_add(t)))
        .ok_or(CookError::Limit)?;
    let minimum = vertices
        .checked_mul(24)
        .and_then(|v| triangles.checked_mul(12).and_then(|t| v.checked_add(t)))
        .and_then(|v| v.checked_add(MIN_STATIC_TOPOLOGY))
        .ok_or(CookError::Limit)?;
    variable
        .max(minimum)
        .checked_add(STATIC_LAYER_OVERHEAD)
        .ok_or(CookError::Limit)
}
// A draped road and a kerb can both put the chassis across a shared
// triangle edge. Keep these layers isolated and use the mesh surface
// normal at that edge, never a spurious face opposing forward motion.
fn surface_normals(kind: Kind) -> bool {
    matches!(kind, Kind::Kerb | Kind::Road)
}
// Road and kerb meshes are isolated so Parry cannot weld vertices across Source layers.
// During construction the two-sided normal builder may hold a vertex remap,
// two edge tables (at most three keys per face, including bucket slack and
// growth), and the dense pseudo-normal arrays. The BVH is built afterwards.
// Keep scratch inside the existing sequential cold ceiling, never in the
// permanent Scene invoice. All arithmetic precedes allocation.
fn surface_construction_bytes(vertices: usize, triangles: usize) -> Result<usize, CookError> {
    vertices.checked_mul(192)
        .and_then(|v| triangles.checked_mul(896)?.checked_add(v))
        .and_then(|b| b.checked_add(STATIC_LAYER_OVERHEAD + MIN_STATIC_TOPOLOGY))
        .ok_or(CookError::Limit)
}
pub(super) fn retained_mesh_bytes(mesh:&TriMesh)->Result<usize,CookError>{
    if !mesh.flags().is_empty() && mesh.flags()!=TriMeshFlags::FIX_INTERNAL_EDGES_TWO_SIDED{return Err(CookError::Shape);}
    mesh.total_memory_size().checked_add(unreported_leaf_storage(mesh.indices().len())?).and_then(|n|n.checked_add(STATIC_LAYER_OVERHEAD)).ok_or(CookError::Limit)
}
const _: () = assert!(
    std::mem::size_of::<rapier3d_f64::prelude::Collider>()
        + 2 * std::mem::size_of::<usize>()
        + std::mem::size_of::<rapier3d_f64::geometry::ColliderHandle>()
        <= STATIC_LAYER_OVERHEAD
);
#[derive(Clone, Copy, Debug)]
pub struct CookLimits {
    pub layers: usize,
    pub vertices: usize,
    pub triangles: usize,
    pub source_bytes: usize,
    pub reservation_bytes: usize,
}
impl Default for CookLimits {
    fn default() -> Self {
        Self {
            layers: 64,
            vertices: 262_144,
            triangles: 262_144,
            source_bytes: 32 * 1024 * 1024,
            reservation_bytes: 64 * 1024 * 1024,
        }
    }
}
#[derive(Clone,Copy,Default)]
struct LayerPlan {
    source: usize,
    end: usize,
    ordinal: usize,
    vertices: usize,
    triangles: usize,
    construction: usize,
}
fn plan_layers(source: &Prepared, sequential: bool, plans: &mut [LayerPlan; 64]) -> Result<usize, CookError> {
    let mut planned=0usize;
    for (i,layer) in source.layers().iter().enumerate().filter(|(_,l)|l.role()==Role::Solid){
        // Source provenance layers need not be distinct rigid owners.
        // Native small groups retain every original vertex/index in order
        // at their identical exact origin: no welding or coordinate change.
        // The prepaid per-source cold envelope decides admission.
        // Parapet hooks and later mutable shelter glass remain separate.
        let previous = planned.checked_sub(1).map(|p| plans[p]);
        if sequential && let Some(previous) = previous {
            let first = &source.layers()[previous.source];
            let vertices = previous.vertices.checked_add(layer.positions().len()).ok_or(CookError::Limit)?;
            let triangles = previous.triangles.checked_add(layer.triangles().len()).ok_or(CookError::Limit)?;
            let construction = layer_construction_bytes(vertices, triangles)?;
            if !surface_normals(first.kind()) && !surface_normals(layer.kind())
                && first.provenance() != sop_world::physics_source::Provenance::MappedFence
                && layer.provenance() != sop_world::physics_source::Provenance::MappedFence
                && first.provenance() != sop_world::physics_source::Provenance::BridgeGroundParapet
                && layer.provenance() != sop_world::physics_source::Provenance::BridgeGroundParapet
                && first.origin().map(f64::to_bits) == layer.origin().map(f64::to_bits)
                && construction <= 8 * 1024 * 1024
            {
                let group = &mut plans[planned - 1];
                group.end = i + 1;
                group.vertices = vertices;
                group.triangles = triangles;
                group.construction = construction;
                continue;
            }
        }
        *plans.get_mut(planned).ok_or(CookError::Limit)?=LayerPlan{source:i,end:i+1,ordinal:planned,vertices:layer.positions().len(),triangles:layer.triangles().len(),construction:layer_construction_bytes(layer.positions().len(),layer.triangles().len())?};planned+=1;
    }
    if sequential {
        for plan in &mut plans[..planned] {
            if surface_normals(source.layers()[plan.source].kind()) {
                plan.construction = surface_construction_bytes(plan.vertices, plan.triangles)?;
            }
        }
    }
    if sequential {plans[..planned].sort_unstable_by_key(|p|(std::cmp::Reverse(p.construction),p.ordinal));}
    Ok(planned)
}

impl CookLimits {
    pub fn for_source(source: &Prepared) -> Self {
        Self::construction_limit(source, false)
    }

    /// A resident Windows worker holds its converted input separately.
    /// Use the same ordered construction bound and all live checks, without
    /// the generic staging floor or a second converted-input allocation.
    #[cfg(not(target_arch="wasm32"))]
    pub fn for_resident_worker(source: &Prepared) -> Self {
        Self::construction_limit(source, true)
    }

    fn construction_limit(source: &Prepared, separate_conversion: bool) -> Self {
        let limits = Self::item_limits(source);
        #[cfg(not(target_arch="wasm32"))]
        if source.capture_profile() == sop_world::ground_work::Profile::NativeFullCityCache49 {
            // Use the same ordered groups as construction. Scratch is transient,
            // but tunnel floors, roofs and earlier road normals remain live.
            // Both native workers must secure the loan before allocating it.
            let quote = || -> Option<usize> {
                let mut plans = [LayerPlan::default(); 64];
                let planned = plan_layers(source, true, &mut plans).ok()?;
                let mut retained = 0usize;
                let mut peak = 0usize;
                for plan in &plans[..planned] {
                    peak = peak.max(retained.checked_add(plan.construction)?);
                    let mut keep = layer_construction_bytes(plan.vertices, plan.triangles).ok()?;
                    if surface_normals(source.layers()[plan.source].kind()) {
                        let count = plan.triangles.checked_mul(3)?.checked_add(plan.vertices)?;
                        keep = keep.checked_add(count.checked_mul(std::mem::size_of::<Vector>())?)?;
                    }
                    retained = retained.checked_add(keep)?;
                }
                let shelter = super::shelters::invoice(source.world()).ok()?;
                let header = std::mem::size_of::<Cooked>() + limits.layers *
                    (std::mem::size_of::<rapier3d_f64::prelude::Collider>() +
                     std::mem::size_of::<LayerPlan>() + std::mem::size_of::<usize>());
                peak.max(retained).checked_add(header)?.checked_add(shelter.metadata)?
                    .checked_add(shelter.construction)?.checked_add(if separate_conversion {
                        0
                    } else {
                        Cooked::conversion_bytes(source).ok()?
                    })
            };
            let max = sop_world::tile_job::physics_budget::WORKER_BYTES;
            let floor = if separate_conversion { 0 } else { limits.reservation_bytes };
            return Self { reservation_bytes: quote().unwrap_or(max).clamp(floor, max), ..limits };
        }
        limits
    }
    fn item_limits(source:&Prepared)->Self {
        Self {triangles:sop_world::physics_source::Limits::tile_capture(source.capture_profile()).triangles,..Self::default()}
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CookError {
    Identity,
    Incomplete(Kind),
    Limit,
    Cancelled,
    Shape,
}
#[derive(Clone, Copy, Debug, Default, serde::Serialize)]
pub struct CookStats {
    /// Original conservative construction estimate, retained for diagnostics.
    pub construction_reservation_bytes: usize,
    /// Maximum simultaneous retained shapes plus current construction quote.
    pub construction_live_peak_bytes: usize,
    pub layers: usize,
    pub vertices: usize,
    pub triangles: usize,
    pub overlap_triangles: usize,
    pub degenerate_triangles: usize,
    pub source_owned_bytes: usize,
    pub converted_input_bytes: usize,
    pub shape_reservation_bytes: usize,
}
#[cfg(not(target_arch = "wasm32"))]
impl super::CachedCook {
    /// Background check for visual replacements of a paid native street.
    /// The digest alone does not cover neighbouring passages. Compare the
    /// complete ordered Source layers including f64 bits, maps and coverage.
    pub fn check_replacement(
        old: &std::sync::Arc<Prepared>,
        next: &std::sync::Arc<Prepared>,
    ) -> Option<super::UnchangedCook> {
        use sop_world::physics_source::Provenance;
        if old.capture_profile() != sop_world::ground_work::Profile::NativeFullCityCache49
            || old.capture_profile() != next.capture_profile()
            || old.world().shelters.is_some() != next.world().shelters.is_some()
            || [old, next].iter().any(|s| s.world().shelters.as_ref().is_some_and(|p| !p.panes().is_empty()))
        {
            // Breakable panes have separate geometry and runtime ownership.
            return None;
        }
        next.check_world(next.index(), next.world(), next.tile(), next.source_digest()).ok()?;
        super::shelters::invoice(next.world()).ok()?;
        if next.retained_bytes() > CookLimits::for_source(next).source_bytes || !old.same_geometry(next) {
            return None;
        }
        // The only non-layer input for a mapped fence is its section count
        // check. Recheck it against the new World just as a cold cook does.
        for layer in next.layers().iter().filter(|l| l.role() == Role::Solid && l.provenance() == Provenance::MappedFence) {
            let fences = next.world().fence_sections.get()?;
            if fences.sections().iter().map(|s| s.collision_faces()).sum::<usize>() != layer.triangles().len() {
                return None;
            }
        }
        Some(super::UnchangedCook {
            old: std::sync::Arc::downgrade(old),
            next: std::sync::Arc::downgrade(next),
        })
    }

    /// Consume the proof only for the old receipt and the newly published
    /// owner it checked. Normal ticket, install and contact checks still run.
    pub fn accept_replacement(&mut self, checked: super::UnchangedCook, next: &std::sync::Arc<Prepared>) -> bool {
        if !self.source.ptr_eq(&checked.old) || checked.next.as_ptr() != std::sync::Arc::as_ptr(next)
            || !self.panes.is_empty() || self.tile != next.tile() || self.digest != next.source_digest()
        {
            return false;
        }
        self.stats.source_owned_bytes = next.retained_bytes();
        self.source = checked.next;
        true
    }

    pub fn matches(&self, source: &std::sync::Arc<Prepared>) -> bool {
        std::ptr::eq(self.source.as_ptr(), std::sync::Arc::as_ptr(source))
    }

    /// The caller borrows the same resident source through synchronous
    /// installation. The Scene still verifies World, digest, ticket and epoch.
    pub fn restore(self, source: &std::sync::Arc<Prepared>) -> Option<Cooked> {
        self.matches(source).then(|| Cooked {
            world: source.world().clone(),
            panes: self.panes,
            digest: self.digest,
            tile: self.tile,
            colliders: self.colliders,
            shape_bytes: self.shape_bytes,
            stats: self.stats,
        })
    }
}

impl Cooked {
    #[cfg(not(target_arch = "wasm32"))]
    pub fn into_cached(self, source: &std::sync::Arc<Prepared>) -> Option<super::CachedCook> {
        source.check_world(&self.world.index, &self.world, self.tile, self.digest).ok()?;
        Some(super::CachedCook {
            source: std::sync::Arc::downgrade(source),
            panes: self.panes,
            digest: self.digest,
            tile: self.tile,
            colliders: self.colliders,
            shape_bytes: self.shape_bytes,
            stats: self.stats,
        })
    }

    #[cfg(not(target_arch = "wasm32"))]
    pub fn recipe_bytes(&self) -> Option<usize> {
        // Weak retains the allocation header after the source goes away.
        // Include both boxes' bookkeeping and the overlapping Cooked header.
        self.owned_bytes_without_world().ok()?
            .checked_add(size_of::<Prepared>() + size_of::<super::CookRecipe>() + 4 * size_of::<usize>())
    }

    /// Actual converted arrays, before their ownership is consumed by Parry.
    /// Sealed-source workers reserve this overlap beside the escaping tile pin.
    pub fn conversion_bytes(source: &Prepared) -> Result<usize, CookError> {
        let hard = CookLimits::item_limits(source);
        let (mut vertices, mut triangles) = (0usize, 0usize);
        for l in source.layers().iter().filter(|l| l.role() == Role::Solid) {
            vertices = vertices
                .checked_add(l.positions().len())
                .ok_or(CookError::Limit)?;
            triangles = triangles
                .checked_add(l.triangles().len())
                .ok_or(CookError::Limit)?;
        }
        let shelters=super::shelters::invoice(source.world())?;
        vertices=vertices.checked_add(shelters.vertices).ok_or(CookError::Limit)?;triangles=triangles.checked_add(shelters.triangles).ok_or(CookError::Limit)?;
        if vertices > hard.vertices || triangles > hard.triangles {
            return Err(CookError::Limit);
        }
        vertices
            .checked_mul(24)
            .and_then(|v| triangles.checked_mul(12).and_then(|t| v.checked_add(t)))
            .and_then(|b|b.checked_add(shelters.raw_positions)).and_then(|b|b.checked_add(shelters.metadata)).ok_or(CookError::Limit)
    }
    pub fn prepare(
        source: &Prepared,
        limits: CookLimits,
        cancelled: impl Fn() -> bool,
    ) -> Result<Self, CookError> {
        Self::prepare_inner(source, limits, None, cancelled)
    }
    /// Only the host's sealed worker uses this with its actual reserved scratch.
    /// Final shapes stay inside remaining Scene capacity; conversion is backed
    /// by the SAME cache's real temporary permit, not an expanded shape cap.
    pub fn prepare_with_conversion(
        source: &Prepared,
        limits: CookLimits,
        conversion_bytes: usize,
        cancelled: impl Fn() -> bool,
    ) -> Result<Self, CookError> {
        if conversion_bytes > 32 * 1024 * 1024 {
            return Err(CookError::Limit);
        }
        Self::prepare_inner(source, limits, Some(conversion_bytes), cancelled)
    }
    fn prepare_inner(
        source: &Prepared,
        limits: CookLimits,
        conversion: Option<usize>,
        cancelled: impl Fn() -> bool,
    ) -> Result<Self, CookError> {
        let hard = CookLimits::for_source(source);
        if limits.layers == 0
            || limits.layers > hard.layers
            || limits.vertices > hard.vertices
            || limits.triangles > hard.triangles
            || limits.source_bytes > hard.source_bytes
            || limits.reservation_bytes > hard.reservation_bytes
        {
            return Err(CookError::Limit);
        }
        if cancelled() {
            return Err(CookError::Cancelled);
        }
        source
            .check_world(
                source.index(),
                source.world(),
                source.tile(),
                source.source_digest(),
            )
            .map_err(|_| CookError::Identity)?;
        for kind in Kind::ALL {
            if source.coverage(kind) == Coverage::Missing {
                return Err(CookError::Incomplete(kind));
            }
        }
        let mut stats = CookStats {
            source_owned_bytes: source.retained_bytes(),
            ..Default::default()
        };
        if stats.source_owned_bytes > limits.source_bytes {
            return Err(CookError::Limit);
        }
        // Full preflight precedes any Rapier shape construction. The reservation
        // covers converted inputs and a conservative topology allowance. It is
        // not an enforced ceiling on opaque Parry/Rapier allocator scratch.
        for layer in source.layers() {
            if layer.role() == Role::RoadOverlayTerrain {
                stats.overlap_triangles = stats
                    .overlap_triangles
                    .checked_add(layer.triangles().len())
                    .ok_or(CookError::Limit)?;
                continue;
            }
            stats.layers = stats.layers.checked_add(1).ok_or(CookError::Limit)?;
            stats.vertices = stats
                .vertices
                .checked_add(layer.positions().len())
                .ok_or(CookError::Limit)?;
            stats.triangles = stats
                .triangles
                .checked_add(layer.triangles().len())
                .ok_or(CookError::Limit)?;
            stats.degenerate_triangles = stats
                .degenerate_triangles
                .checked_add(layer.degenerate_triangles())
                .ok_or(CookError::Limit)?;
            stats.construction_reservation_bytes = stats
                .construction_reservation_bytes
                .checked_add(layer_construction_bytes(
                    layer.positions().len(),
                    layer.triangles().len(),
                )?)
                .ok_or(CookError::Limit)?;
        }
        let shelters=super::shelters::invoice(source.world())?;
        stats.layers=stats.layers.checked_add(shelters.layers).ok_or(CookError::Limit)?;
        stats.vertices=stats.vertices.checked_add(shelters.vertices).ok_or(CookError::Limit)?;
        stats.triangles=stats.triangles.checked_add(shelters.triangles).ok_or(CookError::Limit)?;
        stats.construction_reservation_bytes=stats.construction_reservation_bytes.checked_add(shelters.construction).ok_or(CookError::Limit)?;
        if stats.layers > limits.layers
            || stats.vertices > limits.vertices
            || stats.triangles > limits.triangles
        {
            return Err(CookError::Limit);
        }
        stats.converted_input_bytes = stats
            .vertices
            .checked_mul(24)
            .and_then(|v| {
                stats
                    .triangles
                    .checked_mul(12)
                    .and_then(|t| v.checked_add(t))
            })
            .and_then(|b|b.checked_add(shelters.raw_positions)).and_then(|b|b.checked_add(shelters.metadata)).ok_or(CookError::Limit)?;
        #[cfg(not(target_arch="wasm32"))]
        let sequential=source.capture_profile()==sop_world::ground_work::Profile::NativeFullCityCache49;
        #[cfg(target_arch="wasm32")]
        let sequential=false;
        let conversion_overlap=if let Some(bytes)=conversion {
            if stats.converted_input_bytes>bytes{return Err(CookError::Limit);}
            0
        }else{stats.converted_input_bytes};
        // Native cold construction is private. Build largest scratch first,
        // then restore the exact original Source order before any publication.
        let mut plans = [LayerPlan::default(); 64];
        let planned = plan_layers(source, sequential, &mut plans)?;
        let fence_scratch=plans[..planned].iter().find(|p|source.layers()[p.source].provenance()==sop_world::physics_source::Provenance::MappedFence).map_or(0,|p|p.construction);
        let mut original_order=[0usize;64];
        // Pay the eagerly reserved complete collider Vec and final owner before
        // that allocation; shelter Cold/Record headers are in the same invoice.
        let headers=std::mem::size_of::<Self>().checked_add(stats.layers.checked_mul(std::mem::size_of::<rapier3d_f64::prelude::Collider>()).ok_or(CookError::Limit)?)
            .and_then(|b|b.checked_add(shelters.metadata)).and_then(|b|b.checked_add(std::mem::size_of_val(&plans)+std::mem::size_of_val(&original_order))).ok_or(CookError::Limit)?;
        if sequential && headers.checked_add(conversion_overlap).is_none_or(|b|b>limits.reservation_bytes){return Err(CookError::Limit);}
        if !sequential {
            stats.construction_live_peak_bytes=stats.construction_reservation_bytes.checked_add(conversion_overlap).ok_or(CookError::Limit)?;
            if stats.construction_live_peak_bytes>limits.reservation_bytes{return Err(CookError::Limit);}
        }
        let mut colliders = Vec::new();
        colliders
            .try_reserve_exact(stats.layers)
            .map_err(|_| CookError::Limit)?;
        if colliders.capacity()!=stats.layers{return Err(CookError::Limit);}
        for plan in &plans[..planned] {
            let layer=&source.layers()[plan.source];
            if cancelled() {
                return Err(CookError::Cancelled);
            }
            if sequential {
                let live=stats.shape_reservation_bytes
                    .checked_add(headers).and_then(|b|b.checked_add(plan.construction))
                    .and_then(|b|b.checked_add(shelters.construction))
                    .and_then(|b|b.checked_add(conversion_overlap)).ok_or(CookError::Limit)?;
                if live>limits.reservation_bytes{
                    #[cfg(test)]eprintln!("actual cook live refusal tile={:?} kind={:?} retained={} current={} shelter={} conversion={} peak={live} cap={}",source.tile(),layer.kind(),stats.shape_reservation_bytes,plan.construction,shelters.construction,conversion_overlap,limits.reservation_bytes);
                    return Err(CookError::Limit);
                }
                stats.construction_live_peak_bytes=stats.construction_live_peak_bytes.max(live);
            }
            let mut vertices = Vec::new();
            vertices
                .try_reserve_exact(plan.vertices)
                .map_err(|_| CookError::Limit)?;
            let mut triangles = Vec::new();
            triangles
                .try_reserve_exact(plan.triangles)
                .map_err(|_| CookError::Limit)?;
            for part in source.layers()[plan.source..plan.end].iter().filter(|l|l.role()==Role::Solid) {
                if cancelled() { return Err(CookError::Cancelled); }
                let base = u32::try_from(vertices.len()).map_err(|_| CookError::Limit)?;
                for &[e, n, h] in part.positions() {
                    vertices.push(Vector::new(e, h, -n));
                }
                for triangle in part.triangles() {
                    triangles.push([
                        triangle[0].checked_add(base).ok_or(CookError::Limit)?,
                        triangle[1].checked_add(base).ok_or(CookError::Limit)?,
                        triangle[2].checked_add(base).ok_or(CookError::Limit)?,
                    ]);
                }
            }
            // This proper rotation has determinant+1. Winding is unchanged.
            // Preserve degenerates for the actual shape builder; errors refuse
            // the candidate instead of silently rewriting source geometry.
            let [e, n, h] = layer.origin();
            let smooth = sequential && surface_normals(layer.kind());
            let flags = if smooth { TriMeshFlags::FIX_INTERNAL_EDGES_TWO_SIDED } else { TriMeshFlags::empty() };
            let mut collider = ColliderBuilder::trimesh_with_flags(vertices, triangles, flags)
                .map_err(|_| CookError::Shape)?
                .translation(Vector::new(e, h, -n))
                .friction(0.7)
                .restitution(0.25)
                .build();
            if layer.provenance()==sop_world::physics_source::Provenance::MappedFence {
                let state=source.world().fence_sections.get().ok_or(CookError::Identity)?;
                if state.sections().iter().map(|s|s.collision_faces()).sum::<usize>()!=plan.triangles {return Err(CookError::Identity);}
                collider.user_data=super::fences::TAG;
            }
            if layer.provenance()==sop_world::physics_source::Provenance::BridgeGroundParapet {
                collider.user_data=super::bridge_opening::parapet_tag(source.tile());
                collider.set_active_hooks(rapier3d_f64::prelude::ActiveHooks::MODIFY_SOLVER_CONTACTS);
            }
            // Static Source shapes are immutable after construction. Pinned
            // Parry reports every owned Vec capacity (including its BVH), not
            // allocator/RSS usage. The old48V+256T invoice remains the cold
            // quote covers ordinary groups. Roads and kerbs use the separate
            // scratch quote above. Only retained capacities survive publication.
            let mesh = collider.shape().as_trimesh().ok_or(CookError::Shape)?;
            if mesh.flags() != flags {
                return Err(CookError::Shape);
            }
            // FIX_INTERNAL_EDGES implies duplicate merging. The indexed native
            // capture already uses first occurrence order. Never admit a weld,
            // reindexing or lost triangle, even on a malformed candidate.
            if smooth && (mesh.indices() != layer.triangles()
                || mesh.vertices().len() != layer.positions().len()
                || mesh.vertices().iter().zip(layer.positions()).any(|(actual, &[e,n,h])|
                    actual.to_array().map(f64::to_bits) != [e,h,-n].map(f64::to_bits))) {
                return Err(CookError::Shape);
            }
            let retained = retained_mesh_bytes(mesh)?;
            if smooth && retained > plan.construction { return Err(CookError::Limit); }
            stats.shape_reservation_bytes = stats
                .shape_reservation_bytes
                .checked_add(retained)
                .ok_or(CookError::Limit)?;
            if stats.shape_reservation_bytes > stats.construction_reservation_bytes {
                return Err(CookError::Limit);
            }
            original_order[colliders.len()]=plan.ordinal;
            colliders.push(collider);
            if cancelled() {
                return Err(CookError::Cancelled);
            }
        }
        for at in 0..planned {
            while original_order[at]!=at {let to=original_order[at];colliders.swap(at,to);original_order.swap(at,to);}
        }
        if sequential {
            let live=stats.shape_reservation_bytes.checked_add(headers).and_then(|b|b.checked_add(shelters.construction))
                .and_then(|b|b.checked_add(conversion_overlap)).ok_or(CookError::Limit)?;
            if live>limits.reservation_bytes{return Err(CookError::Limit);}
            stats.construction_live_peak_bytes=stats.construction_live_peak_bytes.max(live);
        }
        let panes=super::shelters::cook(source.world(),&mut stats,&mut colliders,&cancelled)?;
        if sequential && stats.shape_reservation_bytes>limits.reservation_bytes{return Err(CookError::Limit);}
        Ok(Self {
            panes,
            world: source.world().clone(),
            digest: source.source_digest(),
            tile: source.tile(),
            colliders,
            // The old BVH and its bounded replacement coexist at a break.
            shape_bytes: stats.shape_reservation_bytes.checked_add(fence_scratch).ok_or(CookError::Limit)?,
            stats,
        })
    }
    /// Copy an uninstalled recipe, never a live Scene collider or actor.
    /// SharedShape keeps the immutable triangle data. In particular pane
    /// breakage is still read from the World at each genuine install.
    pub fn copy_prepared(&self) -> Option<Self> {
        let mut colliders = Vec::new();
        let mut panes = Vec::new();
        colliders.try_reserve_exact(self.colliders.len()).ok()?;
        panes.try_reserve_exact(self.panes.len()).ok()?;
        if colliders.capacity() > self.colliders.capacity() || panes.capacity() > self.panes.capacity() {
            return None;
        }
        colliders.extend_from_slice(&self.colliders);
        panes.extend_from_slice(&self.panes);
        Some(Self {
            panes, colliders, world: self.world.clone(), digest: self.digest,
            tile: self.tile, shape_bytes: self.shape_bytes, stats: self.stats,
        })
    }

    /// Keep the nominal staging floor and cover any larger, authenticated
    /// simultaneous peak until the Scene accepts the replacement.
    pub fn staging_floor(&self) -> Option<usize> {
        let bytes = self.stats.construction_live_peak_bytes
            .max(self.stats.shape_reservation_bytes)
            .max(CookLimits::default().reservation_bytes);
        self.stats.converted_input_bytes.checked_add(bytes)
    }
    pub fn stats(&self) -> CookStats {
        self.stats
    }
    /// Completed immutable worker output, excluding its borrowed World Arc.
    /// The page must retain/pay that SAME World separately. Mesh topology and
    /// keeper shapes use the existing qualified retained-shape invoice; actual
    /// Vec capacities and this header remain beside it until installation.
    pub fn owned_bytes_without_world(&self) -> Result<usize,CookError> {
        let colliders=self.colliders.capacity().checked_mul(std::mem::size_of::<rapier3d_f64::prelude::Collider>()).ok_or(CookError::Limit)?;
        let panes=self.panes.capacity().checked_mul(std::mem::size_of::<super::shelters::Cold>()).ok_or(CookError::Limit)?;
        self.shape_bytes.checked_add(std::mem::size_of::<Self>())
            .and_then(|n|n.checked_add(colliders)).and_then(|n|n.checked_add(panes))
            .ok_or(CookError::Limit)
    }
}

#[cfg(not(target_arch = "wasm32"))]
mod resident {
    use super::*;
    use super::super::{CookRecipe, Error, PreparedInstall, Scene, SceneMemoryProfile, fences, shelters};
    use sop_world::{streaming::{Cache, TemporaryCpu, Ticket}, tile_job::{PreparedTile, physics_budget::WORKER_BYTES}};
    use std::sync::Arc;

    // Cloning a Collider shares its Parry shape. Only the immutable mesh
    // buffers are already covered by the live chunk. Fences and panes can
    // change during play, so retain their entire independent invoice.
    fn shared(colliders: &[rapier3d_f64::prelude::Collider], panes: &[shelters::Cold]) -> Option<usize> {
        let mut bytes = 0usize;
        for (i, c) in colliders.iter().enumerate() {
            if c.user_data == fences::TAG || panes.iter().any(|p| p.collider_index == Some(i)) {
                continue;
            }
            // The BVH leaf tags are inside the same immutable allocation.
            // Keep the entire per-layer overhead with the private copy.
            let mesh = retained_mesh_bytes(c.shape().as_trimesh()?).ok()?;
            bytes = bytes.checked_add(mesh.checked_sub(STATIC_LAYER_OVERHEAD)?)?;
        }
        Some(bytes)
    }

    impl PreparedInstall<'_> {
        /// The copy is taken before Rapier assigns handles or applies broken
        /// panes. Never cache a fence mesh that has already replayed history.
        pub fn publish_preserving(self, cache: &Cache<PreparedTile>, source: &Arc<Prepared>, finished: Option<TemporaryCpu>) {
            // The exclusive pin is consumed by this publication. It can cover
            // the next worker's reserve, never the copy's actual allocation.
            let paid = finished.as_ref().filter(|p| cache.owns_temporary_cpu(p)).map_or(0, TemporaryCpu::bytes);
            let recipe = self.live_copy(cache, source, WORKER_BYTES.saturating_sub(paid));
            self.commit().recipe = recipe;
            drop(finished);
        }

        fn live_copy(&self, cache: &Cache<PreparedTile>, source: &Arc<Prepared>, reserve: usize) -> Option<Box<CookRecipe>> {
            if self.scene.memory_profile != SceneMemoryProfile::NativeFullCityCache49
                || self.scene.fence_history.changed(self.ticket.tile) { return None; }
            let bytes = self.cooked.recipe_bytes()?.checked_sub(shared(&self.cooked.colliders, &self.cooked.panes)?)?;
            // The optional copy cannot consume a paid follow-up worker's room.
            let loan = cache.reserve_background_cpu(bytes, reserve)?;
            if !self._resident_cache.is_some_and(|c| std::ptr::eq(c, cache))
                && !self._backing.as_ref().is_some_and(|b| b.same_cache_as(&loan)) { return None; }
            let cooked = self.cooked.copy_prepared()?.into_cached(source)?;
            Some(Box::new(CookRecipe { ticket: self.ticket, cooked, loan }))
        }
    }

    impl Scene {
        pub fn release_cook_copies(&mut self) {
            for chunk in &mut self.chunks { chunk.recipe = None; }
        }

        /// After removing the handles, transfer only the released portion of
        /// this Scene's supplement. The baseline stays wholly with the Scene.
        pub fn retire_preserving(&mut self, epoch: u64, ticket: Ticket, cache: &Cache<PreparedTile>)
            -> Result<Option<Box<CookRecipe>>, Error>
        {
            let copy = self.remove_source(epoch, ticket)?.and_then(|c| c.recipe).and_then(|mut r| {
                if !cache.owns_temporary_cpu(&r.loan) { return None; }
                let bytes = shared(&r.cooked.colliders, &r.cooked.panes)?;
                let returned = self.supplementary_shape_bytes().saturating_sub(self.required_shape_credit()).min(bytes);
                let extra = bytes - returned;
                if extra != 0 {
                    // This is now evictable. Charge the real balance, then
                    // let the streaming owner reclaim any idle recipes
                    // before lending credit to its next worker.
                    cache.reserve_temporary_cpu(extra)?.move_bytes_to(&mut r.loan, extra).ok()?;
                }
                if returned != 0 {
                    self.shape_credit.as_mut()?.move_bytes_to(&mut r.loan, returned).ok()?;
                }
                Some(r)
            });
            self.trim_shape_credit();
            Ok(copy)
        }
    }
}
