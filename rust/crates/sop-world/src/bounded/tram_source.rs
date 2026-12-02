//! Borrowed existing support inputs for cold Source tram presentation.
use super::World;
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
