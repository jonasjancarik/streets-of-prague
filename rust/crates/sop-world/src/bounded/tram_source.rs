//! Borrowed existing support inputs for cold Source tram presentation.
use super::World;
use crate::{TileMetadata, static_tram::WALKING_RADIUS};
use sop_core::play::TramTrack;

impl TileMetadata {
    pub(super) fn rail_level(&self, x: f64, y: f64) -> Option<i32> {
        let rails = self.deck_rails.as_deref()?;
        let (mut level, mut best) = (0, 2.);
        for rail in rails {
            let distance = rail.distance(x, y);
            if distance < best {
                level = rail.level;
                best = distance;
            }
        }
        Some(level)
    }
}

impl World {
    pub(super) fn rail_tile(&self, x: f64, y: f64) -> Option<&TileMetadata> {
        self.tiles.iter().map(|t| &t.metadata).find(|m| {
            let [a, b, c, d] = m.r#box;
            x >= a && x < c && y >= b && y < d
        })
    }

    /// The map only includes clipped neighbours on tiles that own a
    /// tram line. A kerb or a bridge footway across a tile edge can be
    /// inside the clearance band even when its own tile has no rails.
    /// Use the same published support pages as the caller, including at
    /// corners. Keep the actual query point and floor for every lookup.
    pub fn walking_track<'a>(
        x: f64,
        y: f64,
        level: i32,
        mut world: impl FnMut(f64, f64) -> Option<&'a World>,
    ) -> Option<TramTrack> {
        let home = world(x, y)?;
        let tile = home.rail_tile(x, y)?;
        let axis = |page: &World, m: &TileMetadata| {
            if page.lane_cells.as_ref().is_some_and(|cells| !cells.near(x, y)) {
                return None;
            }
            let track = m.tram_axis(x, y, level)?;
            (m.rail_level(x, y).unwrap_or(0) == level).then_some(track)
        };
        if let Some(track) = axis(home, tile) {
            return Some(track);
        }

        // Probe just inside the adjoining page, within the 2 m margin
        // used when preparing a pedestrian position.
        let across = |s: f64, lo: f64, hi: f64| {
            if s - lo <= WALKING_RADIUS {
                Some(lo - 0.05)
            } else if hi - s <= WALKING_RADIUS {
                Some(hi + 0.05)
            } else {
                None
            }
        };
        let [a, b, c, d] = tile.r#box;
        let (u, v) = (across(x, a, c), across(y, b, d));
        let mut check = |x, y| {
            let page = world(x, y)?;
            axis(page, page.rail_tile(x, y)?)
        };
        u.and_then(|i| check(i, y))
            .or_else(|| v.and_then(|j| check(x, j)))
            .or_else(|| check(u?, v?))
    }
}

impl World {
    pub(crate) fn water_has_labels(&self)->bool { self.tiles[0].grid.labels.as_ref().is_some_and(|p|p.iter().any(|&v|v>0)) }
    /// Actual Source tileWorker recipe: only TIN uses quality fine2.
    pub(crate) fn water_refinement(&self) -> f64 { if self.tin.is_some() {2.} else {8.} }
    /// Source builtGround's T is its genuine groundAt input, before kerb depth
    /// or presentation lift. Its bridge H wrapper uses T only for NaN samples.
    pub(crate) fn deck_terrain(&self, x: f64, y: f64) -> f64 {
        self.capture_base_on(x, y, None)
    }
    pub(crate) fn tram_level_lines(
        &self,
        limit: usize,
    ) -> anyhow::Result<(Vec<crate::roads::LevelLine>, usize)> {
        crate::roads::level_lines_bounded(&self.tiles[0].metadata, &self.levels, limit)
    }
    pub(crate) fn tram_ground(&self, x: f64, y: f64, side: Option<u8>) -> f64 {
        crate::steps::edge_height(
            |x, y, side| self.capture_base_on(x, y, side),
            self.bounds,
            2.,
            x,
            y,
            side,
        )
    }
    pub(crate) fn tram_depth(&self, x: f64, y: f64, street: bool) -> f64 {
        self.kerbs.as_ref().map_or(0., |k| {
            if street {
                k.street_depth(x, y)
                    .map(|d| d * crate::kerb_height::KERB_HEIGHT)
            } else {
                k.drop_at(x, y)
            }
            .unwrap_or(f64::NAN)
        })
    }
}
