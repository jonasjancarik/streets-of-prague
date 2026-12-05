//! The ground family's controls from the host's cached graphics choice: one
//! field-for-field adapter over `persistence::graphics::Effective` (Source
//! LEVELS or Custom, as the graphics owner admitted it). No preset table here:
//! every tier's values come from that owner's own `Tier::settings()`.
use crate::persistence::graphics::Effective;
use sop_world::ground_quality::Controls;

/// Native: `ground_controls::from_effective(graphics_settings.inputs())`, read
/// at admission/change, never per frame. A refused value keeps the caller's
/// previous Controls; Source relief/sky view read none of these fields.
pub fn from_effective(e: &Effective) -> anyhow::Result<Controls> {
    Controls {
        look: e.look,
        close_relief: e.close_relief,
        street_detail: e.street_detail,
        ground_fine: e.ground_fine,
        ground_flat: e.ground_flat,
    }
    .validate()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::persistence::graphics::{AUTO_TIER, Tier};
    #[test]
    fn every_source_tier_maps_its_own_cached_values() {
        for tier in [Tier::Lowest, Tier::Low, Tier::Medium, Tier::High, Tier::Ultra] {
            let e = tier.settings();
            let c = from_effective(&e).unwrap();
            assert_eq!(
                (c.look, c.close_relief, c.street_detail, c.ground_fine, c.ground_flat),
                (e.look, e.close_relief, e.street_detail, e.ground_fine, e.ground_flat),
                "{tier:?}"
            );
            assert!(c.ground_relief(), "Source bakes relief/sky view at every tier");
        }
        // Low and High differ where Source differs, from the one owner's table.
        let (low, high) = (from_effective(&Tier::Low.settings()).unwrap(), from_effective(&Tier::High.settings()).unwrap());
        assert!(high.close_relief && !low.close_relief && high.ground_fine < low.ground_fine);
        assert_eq!(from_effective(&AUTO_TIER.settings()).unwrap(), high);
    }
    #[test]
    fn unbounded_custom_spacing_is_refused_not_clamped() {
        let mut e = Tier::High.settings();
        e.ground_fine = f64::INFINITY;
        assert!(from_effective(&e).is_err());
        e.ground_fine = 2.;
        e.ground_flat = -1.;
        assert!(from_effective(&e).is_err());
    }
}
