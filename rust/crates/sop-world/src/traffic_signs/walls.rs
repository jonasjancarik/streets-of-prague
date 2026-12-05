//! Source mount inputs, explicitly only original IPR and OSM-roof arrays.
//! Missing OSM extrusion is not an empty/absent wall certificate.
use crate::{
    MapIndex, Mesh,
    asset_hash::sha256,
    bounded::World,
    sign_placement::geometry::mount::{Slots, WallArrays},
};
use anyhow::{Context, Result, ensure};
use std::{
    mem::size_of,
    sync::{Arc, Weak},
};
#[derive(Clone, Copy, Debug, serde::Serialize)]
#[serde(rename_all = "snake_case")]
pub enum RoofEvidence {
    SourceAbsent,
    SourceEmpty,
    UnavailableOsm(usize),
}
pub struct Input {
    map: Weak<MapIndex>,
    tile: crate::streaming::TileId,
    bounds: [f64; 4],
    metadata: [u8; 32],
    ipr_digest: Option<[u8; 32]>,
    slots: Slots,
    pub roof: RoofEvidence,
    bytes: usize,
}
impl Input {
    /// Called at the genuine pristine IPR append, before any material replacement,
    /// earth/barrier/shed append or publication. It is a visual Source ray input,
    /// never collider recovery from the displayed mesh.
    pub fn prepare(
        world: &World,
        raw_ipr: Option<&[u8]>,
        available: usize,
        cancel: &dyn Fn() -> bool,
    ) -> Result<Self> {
        let index = &world.index;
        let tile = &world.tiles[0].metadata;
        let metadata = world.source_metadata_digest();
        ensure!(
            world.source_ground && world.tiles.len() == 1 && metadata != [0; 32] && !cancel(),
            "sign actual current Source world/cancel"
        );
        let owned;
        let ipr = if let Some(raw) = raw_ipr {
            ensure!(
                world.source_ipr_digest() == Some(sha256(raw)),
                "sign original IPR byte identity differs from World capture"
            );
            let counts = tile
                .ipr
                .as_ref()
                .context("sign actual IPR metadata absent")?;
            let n = counts.triangles as usize * 3;
            ensure!(
                n <= 2_000_000 && n * 68 + size_of::<Self>() + 256 <= available,
                "sign original IPR and wall copy before allocation"
            );
            owned = Mesh::ipr(raw, [tile.r#box[0], tile.r#box[1]], counts)?;
            Some((raw, &owned))
        } else {
            ensure!(
                world.source_ipr_digest().is_none(),
                "required original IPR input missing"
            );
            None
        };
        let extrude = tile
            .buildings
            .iter()
            .filter(|b| b.own && (tile.ipr.is_none() || b.no_ipr))
            .count();
        let roof = if extrude > 0 {
            RoofEvidence::UnavailableOsm(extrude)
        } else if tile.ipr.is_some() {
            RoofEvidence::SourceAbsent
        } else {
            RoofEvidence::SourceEmpty
        };
        let (positions, digest) = match (ipr, tile.ipr.as_ref()) {
            (Some((raw, mesh)), Some(counts)) => {
                let n = mesh.vertices.len();
                ensure!(
                    n == counts.triangles as usize * 3 && n <= 2_000_000,
                    "sign original IPR source count"
                );
                let bound = size_of::<Self>() + n * 24 + 128;
                ensure!(
                    bound <= available,
                    "sign actual wall arrays before allocation"
                );
                let mut position = Vec::new();
                let mut normal = Vec::new();
                position.try_reserve_exact(n * 3)?;
                normal.try_reserve_exact(n * 3)?;
                for v in &mesh.vertices {
                    ensure!(
                        !cancel()
                            && v.position
                                .iter()
                                .chain(v.normal.iter())
                                .all(|v| v.is_finite()),
                        "sign actual finite IPR wall/cancel"
                    );
                    position.extend(v.position);
                    normal.extend(v.normal);
                }
                (Some(WallArrays { position, normal }), Some(sha256(raw)))
            }
            (None, None) => (None, None),
            _ => anyhow::bail!("required actual IPR wall arrays unavailable"),
        };
        let slots = Slots {
            ipr: positions,
            roof: matches!(roof, RoofEvidence::SourceEmpty).then(|| WallArrays {
                position: Vec::new(),
                normal: Vec::new(),
            }),
        };
        let bytes = size_of::<Self>()
            + [slots.ipr.as_ref(), slots.roof.as_ref()]
                .into_iter()
                .flatten()
                .map(|a| (a.position.capacity() + a.normal.capacity()) * 4)
                .sum::<usize>();
        ensure!(bytes <= available, "sign complete wall owner");
        Ok(Self {
            map: Arc::downgrade(index),
            tile: crate::streaming::TileId(tile.i, tile.j),
            bounds: tile.r#box,
            metadata,
            ipr_digest: digest,
            slots,
            roof,
            bytes,
        })
    }
    pub fn belongs(&self, world: &Arc<World>, metadata: [u8; 32]) -> bool {
        self.map.strong_count() > 0
            && self.map.ptr_eq(&Arc::downgrade(&world.index))
            && self.tile
                == crate::streaming::TileId(world.tiles[0].metadata.i, world.tiles[0].metadata.j)
            && self.bounds == world.bounds
            && self.metadata == metadata
            && self.ipr_digest == world.source_ipr_digest()
            && self.metadata == world.source_metadata_digest()
    }
    pub fn retained_bytes(&self) -> usize {
        self.bytes
    }
    pub(crate) fn slots(&self) -> [Option<&WallArrays>; 2] {
        [self.slots.ipr.as_ref(), self.slots.roof.as_ref()]
    }
    pub(crate) fn ready_for_mounts(&self, mounts: usize) -> Result<()> {
        if mounts > 0 {
            ensure!(
                !matches!(self.roof, RoofEvidence::UnavailableOsm(_)),
                "required actual OSM/no-IPR roof wall array is unavailable"
            );
        }
        Ok(())
    }
    pub fn original_ipr_digest(&self) -> Result<[u8; 32]> {
        self.ipr_digest.context("sign Source IPR object absent")
    }
}
