//! Borrowed gameplay view of current, completely published Source tile pages.
//! No geometry or movement state is copied into this adapter.
use crate::{
    MapIndex,
    bounded::World,
    streaming::{Cache, Coverage, TileId},
    tile_job::PreparedTile,
};
use sop_core::play::Ground;
use std::sync::Arc;

pub struct CacheGround<'a> {
    pub cache: &'a Cache<PreparedTile>,
    pub index: &'a Arc<MapIndex>,
    /// The host authenticates this against index once when creating its scope.
    pub coverage: &'a Coverage,
}
impl CacheGround<'_> {
    fn world(&self, x: f64, y: f64) -> Option<&World> {
        let id = self.coverage.at([x, y])?;
        if !self.cache.playable(id) {
            return None;
        }
        let resident = self.cache.resident(id)?;
        let world = &resident.payload.as_ref()?.world;
        (Arc::ptr_eq(&world.index, self.index)
            && world
                .tiles
                .iter()
                .any(|t| t.metadata.i == id.0 && t.metadata.j == id.1))
        .then_some(world)
    }
}
impl CacheGround<'_> {
    /// Include private source support only when supplied by the owning view.
    pub fn tram_track_with<'a>(
        &'a self, x: f64, y: f64, level: i32,
        mut donor: impl FnMut(f64, f64) -> Option<&'a World>,
    ) -> Option<sop_core::play::TramTrack> {
        World::walking_track(x, y, level, |u, v| self.world(u, v).or_else(|| donor(u, v)))
    }
}
impl Ground for CacheGround<'_> {
    fn tram_track(&self, x: f64, y: f64, level: i32) -> Option<sop_core::play::TramTrack> {
        self.tram_track_with(x, y, level, |_, _| None)
    }
    fn outside_coverage(&self, x: f64, y: f64) -> bool {
        x.is_finite() && y.is_finite() && self.coverage.at([x,y]).is_none()
    }
    fn unloaded_tile(&self, x: f64, y: f64) -> bool {
        self.coverage.at([x, y]).is_some_and(|id| self.coverage.contains_tile(id) && self.cache.resident(id).is_none())
    }
    fn ready_region(&self, b: [[f64; 2]; 2]) -> bool {
        if !b.iter().flatten().all(|v| v.is_finite()) || (0..2).any(|a| b[0][a] > b[1][a]) {
            return false;
        }
        let (Some(lo), Some(hi)) = (self.coverage.at(b[0]), self.coverage.at(b[1])) else {
            return false;
        };
        if hi.0 < lo.0
            || hi.1 < lo.1
            || ((i64::from(hi.0) - i64::from(lo.0)) as u64 + 1) * ((i64::from(hi.1) - i64::from(lo.1)) as u64 + 1) > 16
        {
            return false;
        }
        (lo.0..=hi.0).all(|i| {
            (lo.1..=hi.1).all(|j| {
                let id = TileId(i, j);
                self.cache.playable(id)
                    && self
                        .cache
                        .resident(id)
                        .and_then(|r| r.payload.as_ref())
                        .is_some_and(|p| {
                            Arc::ptr_eq(&p.world.index, self.index)
                                && p.world
                                    .tiles
                                    .iter()
                                    .any(|t| t.metadata.i == i && t.metadata.j == j)
                        })
            })
        })
    }
    fn ready(&self, x: f64, y: f64) -> bool {
        self.world(x, y).is_some()
    }
    fn height(&self, x: f64, y: f64) -> f64 {
        self.world(x, y).map_or(f64::NAN, |w| w.height(x, y))
    }
    fn solid(&self, x: f64, y: f64) -> bool {
        self.world(x, y).is_none_or(|w| w.solid(x, y))
    }
    fn road_at(&self, x: f64, y: f64) -> Option<bool> {
        self.world(x, y)?.road_at(x, y)
    }
    fn terrain_height(&self, x: f64, y: f64) -> f64 {
        self.world(x, y)
            .map_or(f64::NAN, |w| w.terrain_height(x, y))
    }
    fn water_at(&self, x: f64, y: f64) -> Option<bool> {
        self.world(x, y)?.water_at(x, y)
    }
    fn water_height(&self, x: f64, y: f64) -> f64 {
        self.world(x, y).map_or(f64::NAN, |w| w.water_height(x, y))
    }
    fn rooftop_at(&self, x: f64, y: f64) -> f64 {
        self.world(x, y)
            .map_or(f64::NEG_INFINITY, |w| w.rooftop_at(x, y))
    }
    fn level_height(&self, x: f64, y: f64, l: i32) -> f64 {
        self.world(x, y)
            .map_or(f64::NAN, |w| w.level_height(x, y, l))
    }
    fn raw_level_height(&self, x: f64, y: f64, l: i32) -> f64 {
        self.world(x, y)
            .map_or(f64::NAN, |w| w.raw_level_height(x, y, l))
    }
    fn each_level(&self, x: f64, y: f64, v: &mut dyn FnMut(i32, f64)) {
        if let Some(w) = self.world(x, y) {
            w.each_level(x, y, v);
        }
    }
    fn has_levels(&self, x: f64, y: f64) -> bool {
        self.world(x, y).is_some_and(|w| w.has_levels(x, y))
    }
    fn placement_cell(&self, x: f64, y: f64) -> Option<u8> {
        match self.world(x,y) {
            Some(w) => w.placement_cell(x,y),
            None => self.outside_coverage(x,y).then_some(255),
        }
    }
    fn base_cell(&self, x: f64, y: f64) -> u8 {
        self.world(x, y).map_or(255, |w| w.base_cell(x, y))
    }
    fn cell_at(&self, x: f64, y: f64, l: i32, z: f64) -> u8 {
        self.world(x, y).map_or(255, |w| w.cell_at(x, y, l, z))
    }
    fn revision(&self, x: f64, y: f64) -> u64 {
        self.world(x, y)
            .and_then(|_| self.coverage.at([x, y]))
            .and_then(|id| self.cache.resident(id))
            .map_or(0, |r| r.ticket.generation)
    }
}
