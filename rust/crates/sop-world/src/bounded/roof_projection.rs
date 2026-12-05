//! A consuming projection of a genuinely complete Source roof owner.
//! No World, model, Scene, render-page or raw asset survives this projection.
use super::World;
use crate::{
    MapIndex, landmark_roofs::LandmarkRoofs, roof_surface::RoofSurface, streaming::TileId,
};
use anyhow::{Context, Result, ensure};
use std::{
    mem::size_of,
    sync::{Arc, Weak},
};
pub struct RoofProjection {
    map: Weak<MapIndex>,
    tile: TileId,
    metadata: [u8; 32],
    ipr: Option<[u8; 32]>,
    roofs: RoofSurface,
    landmarks: Vec<LandmarkRoofs>,
    shelters: Option<crate::stop_shelters::RoofProjection>,
}
impl World {
    /// `available` is the actual prepaid worker tail beyond its complete packet.
    /// The caller must drop every other PreparedTile owner before shrinking that
    /// worker loan to this projection's actual retained bytes.
    pub fn into_roof_projection(mut self, available: usize) -> Result<RoofProjection> {
        ensure!(
            self.tiles.len() == 1 && self.source_roof_readiness().is_ready(),
            "Source roof projection requires authentic complete roof owner"
        );
        let tile = TileId(self.tiles[0].metadata.i, self.tiles[0].metadata.j);
        let copy = self
            .landmarks
            .replacements
            .iter()
            .try_fold(
                size_of::<RoofProjection>()
                    + 2 * self.landmarks.replacements.len() * size_of::<LandmarkRoofs>(),
                |n, p| {
                    n.checked_add(p.model.roofs.projection_copy_bound()?)
                        .context("roof projection landmark overlap")
                },
            )?
            .checked_add(
                self.shelters
                    .as_ref()
                    .map_or(0, |s| s.roof_projection_bound()),
            )
            .context("roof projection overlap")?;
        ensure!(
            copy <= available,
            "Source roof projection overlap {copy} exceeds prepaid tail {available}"
        );
        let mut landmarks = Vec::new();
        landmarks.try_reserve_exact(self.landmarks.replacements.len())?;
        for p in &self.landmarks.replacements {
            landmarks.push(
                p.model
                    .roofs
                    .projection_copy(p.model.roofs.projection_copy_bound()?)?,
            );
        }
        let shelters = self
            .shelters
            .as_ref()
            .map(|s| s.roof_projection())
            .transpose()?;
        let out = RoofProjection {
            map: Arc::downgrade(&self.index),
            tile,
            metadata: self.source_metadata_digest,
            ipr: self.source_ipr_digest,
            roofs: std::mem::take(&mut self.roofs),
            landmarks,
            shelters,
        };
        drop(self);
        Ok(out)
    }
}
impl RoofProjection {
    pub fn owns(&self, index: &Arc<MapIndex>, tile: TileId) -> bool {
        self.tile == tile && self.map.strong_count() > 0 && self.map.ptr_eq(&Arc::downgrade(index))
    }
    pub fn tile(&self) -> TileId {
        self.tile
    }
    pub fn source_metadata_digest(&self) -> [u8; 32] {
        self.metadata
    }
    pub fn source_ipr_digest(&self) -> Option<[u8; 32]> {
        self.ipr
    }
    pub fn at(&self, x: f64, y: f64) -> f64 {
        self.roofs
            .at(x, y)
            .max(
                self.shelters
                    .as_ref()
                    .map_or(f64::NEG_INFINITY, |s| s.at(x, y)),
            )
            .max(
                self.landmarks
                    .iter()
                    .map(|r| r.at(x, y))
                    .fold(f64::NEG_INFINITY, f64::max),
            )
    }
    pub fn retained_bytes(&self) -> Result<usize> {
        size_of::<Self>()
            .checked_add(self.roofs.retained_bytes())
            .and_then(|n| n.checked_add(self.landmarks.capacity() * size_of::<LandmarkRoofs>()))
            .and_then(|n| {
                n.checked_add(
                    self.landmarks
                        .iter()
                        .map(|r| r.retained_bytes() - size_of::<LandmarkRoofs>())
                        .sum(),
                )
            })
            .and_then(|n| {
                n.checked_add(self.shelters.as_ref().map_or(0, |s| {
                    s.retained_bytes() - size_of::<crate::stop_shelters::RoofProjection>()
                }))
            })
            .context("roof projection retained overflow")
    }
}
