use sop_world::streaming::{StreetView, TileId};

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
