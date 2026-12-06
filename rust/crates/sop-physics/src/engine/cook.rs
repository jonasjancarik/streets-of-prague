//! Bounded cold conversion of the sealed authoritative World receipt.
//! No World.mesh access, collider installation, source I/O or render LOD.
use super::Cooked;
use rapier3d_f64::parry::{
    partitioning::{BvhNodeIndex, BvhNodeWide},
    shape::TriMesh,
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
pub(super) fn retained_mesh_bytes(mesh:&TriMesh)->Result<usize,CookError>{
    if !mesh.flags().is_empty(){return Err(CookError::Shape);}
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
    pub layers: usize,
    pub vertices: usize,
    pub triangles: usize,
    pub overlap_triangles: usize,
    pub degenerate_triangles: usize,
    pub source_owned_bytes: usize,
    pub converted_input_bytes: usize,
    pub shape_reservation_bytes: usize,
}
impl Cooked {
    /// Actual converted arrays, before their ownership is consumed by Parry.
    /// Sealed-source workers reserve this overlap beside the escaping tile pin.
    pub fn conversion_bytes(source: &Prepared) -> Result<usize, CookError> {
        let hard = CookLimits::default();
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
        let hard = CookLimits::default();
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
        if conversion.map_or_else(
            || {
                stats
                    .construction_reservation_bytes
                    .checked_add(stats.converted_input_bytes)
                    .is_none_or(|n| n > limits.reservation_bytes)
            },
            |bytes| {
                stats.construction_reservation_bytes > limits.reservation_bytes
                    || stats.converted_input_bytes > bytes
            },
        ) {
            return Err(CookError::Limit);
        }
        let mut colliders = Vec::new();
        colliders
            .try_reserve_exact(stats.layers)
            .map_err(|_| CookError::Limit)?;
        for layer in source.layers().iter().filter(|l| l.role() == Role::Solid) {
            if cancelled() {
                return Err(CookError::Cancelled);
            }
            let mut vertices = Vec::new();
            vertices
                .try_reserve_exact(layer.positions().len())
                .map_err(|_| CookError::Limit)?;
            for &[e, n, h] in layer.positions() {
                vertices.push(Vector::new(e, h, -n));
            }
            let mut triangles = Vec::new();
            triangles
                .try_reserve_exact(layer.triangles().len())
                .map_err(|_| CookError::Limit)?;
            triangles.extend_from_slice(layer.triangles());
            // This proper rotation has determinant+1. Winding is unchanged.
            // Preserve degenerates for the actual shape builder; errors refuse
            // the candidate instead of silently rewriting source geometry.
            let [e, n, h] = layer.origin();
            let collider = ColliderBuilder::trimesh(vertices, triangles)
                .map_err(|_| CookError::Shape)?
                .translation(Vector::new(e, h, -n))
                .friction(0.7)
                .restitution(0.25)
                .build();
            // Static Source shapes are immutable after construction. Pinned
            // Parry reports every owned Vec capacity (including its BVH), not
            // allocator/RSS usage. The old48V+256T invoice remains the cold
            // construction bound above; it must not be charged indefinitely.
            let mesh = collider.shape().as_trimesh().ok_or(CookError::Shape)?;
            if !mesh.flags().is_empty() {
                return Err(CookError::Shape);
            }
            let retained = retained_mesh_bytes(mesh)?;
            stats.shape_reservation_bytes = stats
                .shape_reservation_bytes
                .checked_add(retained)
                .ok_or(CookError::Limit)?;
            if stats.shape_reservation_bytes > stats.construction_reservation_bytes {
                return Err(CookError::Limit);
            }
            colliders.push(collider);
            if cancelled() {
                return Err(CookError::Cancelled);
            }
        }
        let panes=super::shelters::cook(source.world(),&mut stats,&mut colliders,&cancelled)?;
        Ok(Self {
            panes,
            world: source.world().clone(),
            digest: source.source_digest(),
            tile: source.tile(),
            colliders,
            shape_bytes: stats.shape_reservation_bytes,
            stats,
        })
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
