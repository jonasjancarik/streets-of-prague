use sop_world::streaming::{StreetView, TileId};

/// Source main.ts world.update and tiles.ts picks/near. Only ordinary
/// overhead has this descriptor. No change to overhead or secondary draws.
#[derive(Clone, Copy)]
pub struct OverheadHistory {
    pub eye: [f64; 2],
    pub origin: [f64; 2],
    pub tile: f64,
    pub load_radius: f64,
    pub draw_radius: f64,
}

impl OverheadHistory {
    pub(crate) fn keeps(self, id: TileId, previous: Option<bool>) -> bool {
        // tiles.ts picks() uses around instead of near when the requested
        // draw distance reaches the load circle. Already shown pages then
        // stay dressed through the normal half-tile retention band.
        let shown = previous == Some(true);
        let all = self.draw_radius >= self.load_radius;
        let radius = if all {
            self.load_radius + if shown { self.tile * 0.5 } else { 0. }
        } else {
            self.draw_radius + if shown { 40. } else { 0. }
        };
        for (axis, coord) in [id.0, id.1].into_iter().enumerate() {
            let at = self.eye[axis];
            let index = f64::from(coord);
            if index < ((at - radius + self.origin[axis]) / self.tile).floor()
                || index > ((at + radius + self.origin[axis]) / self.tile).floor() {
                return false;
            }
        }
        if all {
            let x = (f64::from(id.0) + 0.5) * self.tile - self.origin[0] - self.eye[0];
            let y = (f64::from(id.1) + 0.5) * self.tile - self.origin[1] - self.eye[1];
            return (x.hypot(y) - self.tile * 0.71).max(0.) <= radius;
        }
        let gap = |axis: usize, coord: i32| {
            let edge = f64::from(coord) * self.tile - self.origin[axis];
            (edge - self.eye[axis]).max(0.).max(self.eye[axis] - edge - self.tile)
        };
        gap(0, id.0).hypot(gap(1, id.1)) <= radius
    }
}

/// A secondary pass can finish uploading a page between two primary views.
/// Only a complete page selected by a primary view earns draw history.
/// Unrestricted views (including overhead) select every complete page.
pub(crate) fn membership(
    tile: TileId,
    ready: bool,
    previous: Option<bool>,
    view: Option<StreetView>,
) -> Option<bool> {
    if !ready {
        return view.map(|_| false);
    }
    Some(view.is_none_or(|v| v.drawn(tile, previous == Some(true))))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn overhead_uses_tile_edge_and_only_retains_drawn_tiles_in_extra_band() {
        let mut top = OverheadHistory {
            eye: [50., 50.], origin: [0., 0.], tile: 250., load_radius: 320., draw_radius: 200.,
        };
        let edge = TileId(1, 0);
        assert!(top.keeps(edge, None));
        assert!(!top.keeps(TileId(1, 1), Some(true)));
        top.eye[0] = 10.;
        assert!(!top.keeps(edge, None));
        assert!(!top.keeps(edge, Some(false)));
        assert!(top.keeps(edge, Some(true)));
        top.eye[0] -= 0.01;
        assert!(!top.keeps(edge, Some(true)));
    }

    #[test]
    fn fast_zoom_out_draws_to_load_ring_and_keeps_only_previously_shown_extra_pages() {
        let top = OverheadHistory {
            eye: [105., 125.], origin: [0., 0.], tile: 250.,
            load_radius: 300., draw_radius: 480.,
        };
        assert!(top.keeps(TileId(1, 0), None));
        // Centre distance less the diagonal pad alone would admit tile 2.
        assert!(!top.keeps(TileId(2, 0), None));
        assert!(top.keeps(TileId(2, 0), Some(true)));
        assert!(!top.keeps(TileId(3, 0), Some(true)));
    }

    fn street(direction: f64) -> Option<StreetView> {
        Some(StreetView::new(
            [125., 125.], [direction, 0.], 60., 1., 500, 250., [0., 0.],
        ).unwrap())
    }

    #[test]
    fn secondary_upload_does_not_create_primary_history() {
        let tile = TileId(2, 0);
        assert_eq!(membership(tile, true, None, street(-1.)), Some(false));
        let loading = membership(tile, false, None, street(1.));
        assert_eq!(membership(tile, true, loading, street(-1.)), Some(false));
        let overhead_loading = membership(tile, false, None, None);
        assert_eq!(membership(tile, true, overhead_loading, street(-1.)), Some(false));
    }

    #[test]
    fn street_and_overhead_history_survive_a_turn_until_circle_exit() {
        let tile = TileId(2, 0);
        for first in [street(1.), None] {
            let shown = membership(tile, true, Some(false), first);
            assert_eq!(shown, Some(true));
            let kept = membership(tile, true, shown, street(-1.));
            assert_eq!(kept, Some(true));
            let mut away = street(-1.).unwrap();
            away.eye[0] -= 250.;
            let gone = membership(tile, true, kept, Some(away));
            assert_eq!(gone, Some(false));
            assert_eq!(membership(tile, true, gone, street(-1.)), Some(false));
        }
    }
}
