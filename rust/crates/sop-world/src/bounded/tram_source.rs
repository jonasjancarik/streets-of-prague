//! Borrowed existing support inputs for cold Source tram presentation.
use super::World;
impl World {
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
