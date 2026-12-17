//! Authenticated Source traction poles. A detached descriptor owns only its
//! exact authored draw vertices and weak provenance, never its birth World.
use crate::{
    MapIndex, asset_hash::sha256, bounded::World, native_wires::Receipt, streaming::Ticket,
    tram_wires,
};
use anyhow::{Context as _, Result, ensure};
use std::{
    mem::size_of,
    ops::Range,
    sync::{Arc, Weak},
};

/// Same native prop pool, not another body arena. Admission can hold/refuse;
/// standing Source geometry is never clipped to this local actor envelope.
pub const ACTORS: usize = 32;
pub const VERTICES: usize = tram_wires::POLE_VERTICES;
pub const MASS: f64 = tram_wires::POLE_MASS;
pub const TOUGH: f64 = tram_wires::TOUGH;
pub const GIVE: f64 = tram_wires::GIVE;

#[derive(Clone, Copy)]
pub struct LiveSource<'a> {
    pub ticket: Ticket,
    pub world: &'a Arc<World>,
    pub receipt: &'a Arc<Receipt>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize)]
pub struct Key {
    pub ticket: Ticket,
    pub ordinal: u32,
    pub source_digest: [u8; 32],
    pub geometry_digest: [u8; 32],
}
pub struct Pole {
    key: Key,
    map: Weak<MapIndex>,
    world: Weak<World>,
    receipt: Weak<Receipt>,
    metadata_hash: [u8; 32],
    /// Source [east,north,height]; rendering/Rapier use [east,height,-north].
    point: [f64; 3],
    vertices: Range<u32>,
    span: Range<u32>,
    /// Exact Source world-rest floats/normal/wear_h. No render mesh is cooked.
    bounds: [[f32; 3]; 2],
    authored: Box<[[f32; 7]; VERTICES]>,
}
fn same_point(a: [f64; 3], b: [f64; 3]) -> bool {
    a.map(f64::to_bits) == b.map(f64::to_bits)
}
impl Pole {
    pub fn prepare(
        ticket: Ticket,
        world: &Arc<World>,
        receipt: &Arc<Receipt>,
        ordinal: u32,
    ) -> Result<Arc<Self>> {
        ensure!(
            ticket.generation > 0
                && ticket.tile == receipt.tile
                && receipt.owns_world(world)
                && receipt.source_digest != [0; 32],
            "traction pole current Source owner"
        );
        let row = receipt
            .geometry
            .standing
            .get(ordinal as usize)
            .context("traction pole actual Source ordinal absent")?;
        let point = [row.x, row.y, row.z];
        let count=row.vertices.end.checked_sub(row.vertices.start).context("traction vertex order")? as usize;
        let ordinary=count==VERTICES && row.span.end.checked_sub(row.span.start)==Some((tram_wires::SPAN_SEGMENTS*6) as u32);
        let braced=row.span==(0..0) && (VERTICES+3*tram_wires::BRACE_VERTICES
            ..=VERTICES+12*tram_wires::BRACE_VERTICES).contains(&count)
            && (count-VERTICES).is_multiple_of(tram_wires::BRACE_VERTICES);
        ensure!(
            point.into_iter().all(f64::is_finite)
                && (ordinary || braced)
                && row.vertices.end as usize <= receipt.geometry.poles.len()
                && row.span.end as usize <= receipt.geometry.wires.len()
                && row.x >= world.bounds[0]
                && row.x < world.bounds[2]
                && row.y >= world.bounds[1]
                && row.y < world.bounds[3],
            "traction pole Source half-open ownership/ranges"
        );
        let vertices =
            &receipt.geometry.poles[row.vertices.start as usize..row.vertices.end as usize];
        ensure!(
            vertices.iter().flatten().all(|v| v.is_finite()),
            "traction pole finite authored vertices"
        );
        // The complete range disappears. Only the original pole falls.
        let authored: [[f32; 7]; VERTICES] = vertices[..VERTICES]
            .try_into()
            .map_err(|_| anyhow::anyhow!("traction pole authored count"))?;
        let mut bounds = [[f32::INFINITY; 3], [f32::NEG_INFINITY; 3]];
        for v in &authored {
            for k in 0..3 {
                bounds[0][k] = bounds[0][k].min(v[k]);
                bounds[1][k] = bounds[1][k].max(v[k]);
            }
        }
        let geometry_digest = sha256(bytemuck::cast_slice(vertices));
        Ok(Arc::new(Self {
            key: Key {
                ticket,
                ordinal,
                source_digest: receipt.source_digest,
                geometry_digest,
            },
            map: Arc::downgrade(&world.index),
            world: Arc::downgrade(world),
            receipt: Arc::downgrade(receipt),
            metadata_hash: receipt.json_sha256,
            bounds,
            point,
            vertices: row.vertices.clone(),
            span: row.span.clone(),
            authored: Box::new(authored),
        }))
    }
    pub fn key(&self) -> Key {
        self.key
    }
    pub fn point(&self) -> [f64; 3] {
        self.point
    }
    pub fn vertices(&self) -> Range<u32> {
        self.vertices.clone()
    }
    pub fn span(&self) -> Range<u32> {
        self.span.clone()
    }
    pub fn bounds(&self) -> [[f32; 3]; 2] {
        self.bounds
    }
    pub fn authored(&self) -> &[[f32; 7]; VERTICES] {
        &self.authored
    }
    pub fn ground_origin(&self) -> [f64; 3] {
        let [x, y, z] = self.point;
        [x, z, -y]
    }
    /// Source wires.ts launch: its rigid box is authored separately from the
    /// detailed tapered display cylinder/sphere. The cap is not extra physics.
    pub fn half(&self) -> [f64; 3] {
        [
            tram_wires::POLE_R,
            tram_wires::POLE_H / 2.,
            tram_wires::POLE_R,
        ]
    }
    pub fn centre(&self) -> [f64; 3] {
        let [x, y, z] = self.point;
        [x, z + tram_wires::POLE_H / 2., -y]
    }
    pub fn owns_map(&self, map: &Arc<MapIndex>) -> bool {
        self.map.strong_count() > 0 && self.map.ptr_eq(&Arc::downgrade(map))
    }
    pub fn owns_world(&self, world: &Arc<World>) -> bool {
        self.owns_map(&world.index)
            && self.world.strong_count() > 0
            && self.world.ptr_eq(&Arc::downgrade(world))
    }
    pub fn owns_receipt(&self, receipt: &Arc<Receipt>) -> bool {
        self.receipt.strong_count() > 0 && self.receipt.ptr_eq(&Arc::downgrade(receipt))
    }
    /// Generation is current publication provenance, not another physical pole.
    /// A source/geometry/ground change cannot retarget an existing authority.
    /// Full immutable recipe check for a returned static wire publication.
    /// A birth ticket may retire; a different recipe cannot inherit its mask.
    pub fn matches_receipt(
        &self,
        ticket: Ticket,
        world: &Arc<World>,
        receipt: &Arc<Receipt>,
    ) -> bool {
        if ticket.generation == 0
            || ticket.tile != self.key.ticket.tile
            || !self.owns_map(&world.index)
            || !receipt.owns_world(world)
            || self.key.source_digest != receipt.source_digest
            || self.metadata_hash != receipt.json_sha256
        {
            return false;
        }
        let Some(row) = receipt.geometry.standing.get(self.key.ordinal as usize) else {
            return false;
        };
        if !same_point(self.point, [row.x, row.y, row.z])
            || self.vertices != row.vertices
            || self.span != row.span
        {
            return false;
        }
        receipt
            .geometry
            .poles
            .get(row.vertices.start as usize..row.vertices.end as usize)
            .is_some_and(|v| {
                sha256(bytemuck::cast_slice(v)) == self.key.geometry_digest
            })
    }
    pub fn same_source(&self, other: &Self) -> bool {
        self.map.ptr_eq(&other.map)
            && self.key.ticket.tile == other.key.ticket.tile
            && self.key.ordinal == other.key.ordinal
            && self.key.source_digest == other.key.source_digest
            && self.key.geometry_digest == other.key.geometry_digest
            && self.metadata_hash == other.metadata_hash
            && same_point(self.point, other.point)
            && self.vertices == other.vertices
            && self.span == other.span
    }
    pub fn retained_bytes(&self) -> usize {
        // Weak owners do not keep their buffers alive. Their inline Arc payload
        // allocations/control blocks can survive the last strong owner and are
        // conservatively charged here, as in the other independent prop actors.
        size_of::<Self>()
            + size_of::<[[f32; 7]; VERTICES]>()
            + 2 * size_of::<usize>()
            + size_of::<MapIndex>()
            + 2 * size_of::<usize>()
            + size_of::<World>()
            + 2 * size_of::<usize>()
            + size_of::<Receipt>()
            + 2 * size_of::<usize>()
    }
    /// Transform actual retained world-rest vertices by the sole body's delta.
    pub fn pose(&self, centre: [f64; 3], rotation: [f64; 4]) -> Result<[[f64; 4]; 4]> {
        let q = glam::DQuat::from_array(rotation);
        ensure!(
            centre.into_iter().all(f64::is_finite)
                && q.is_finite()
                && (q.length_squared() - 1.).abs() <= 1e-8,
            "traction pole actual rigid pose"
        );
        Ok(
            (glam::DMat4::from_rotation_translation(q, glam::DVec3::from_array(centre))
                * glam::DMat4::from_translation(-glam::DVec3::from_array(self.centre())))
            .to_cols_array_2d(),
        )
    }
}
