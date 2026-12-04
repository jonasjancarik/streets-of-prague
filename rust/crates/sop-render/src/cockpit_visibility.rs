//! Native cockpit visibility, independent of desired SELF visibility and clocks.
use crate::Renderer;
use anyhow::{Context, Result, ensure};
use sop_core::city_identity::CityActorId;
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize)]
pub struct CockpitVisibility {
    pub original_hatch: bool,
    pub city: Option<CityActorId>,
    pub bus: Option<u64>,
    pub heavy: Option<u64>,
    pub self_hidden: bool,
}
impl CockpitVisibility {
    fn new(original_hatch: bool, city: Option<CityActorId>) -> Self {
        Self {
            original_hatch,
            city,
            bus: None,
            heavy: None,
            self_hidden: original_hatch || city.is_some(),
        }
    }
}
impl Renderer {
    /// Host supplies actual fully-seated original-body/camera association.
    /// This flag cannot select a city body or manufacture missing cabin assets.
    pub fn set_original_hatch_cockpit(&mut self, active: bool) -> Result<()> {
        if active {
            ensure!(
                self.hatch.is_some(),
                "original cockpit requires actual formed Hatch resources"
            );
            ensure!(
                self.cockpit_visibility().city.is_none()&&self.cockpit_visibility().bus.is_none()&&self.cockpit_visibility().heavy.is_none(),
                "simultaneous original/city cockpit selection"
            );
        }
        self.original_hatch_cockpit = active;
        Ok(())
    }
    /// Stack-only diagnostics; shared city-avatar bank is deliberately unrelated.
    pub fn cockpit_visibility(&self) -> CockpitVisibility {
        let mut visibility=CockpitVisibility::new(
            self.original_hatch_cockpit,
            self.hatch.as_ref().and_then(|h|h.secondary.as_ref()).filter(|i|i.ready&&i.cockpit).and_then(|i|i.id).or_else(||self.near_city_cars.as_ref().and_then(|n| n.cockpit_id())),
        );
        visibility.bus=self.bus_service.as_ref().and_then(|b|b.cockpit_id());
        visibility.heavy=self.heavy_road.as_ref().and_then(|b|b.cockpit_id());
        visibility.self_hidden|=visibility.bus.is_some()||visibility.heavy.is_some();
        visibility
    }
    pub(crate) fn cockpit_self_hidden(&self) -> bool {
        self.cockpit_visibility().self_hidden
    }
    pub(crate) fn check_cockpit_visibility(&self, source: bool) -> Result<()> {
        ensure!(
            !(self.hatch.as_ref().and_then(|h|h.secondary.as_ref()).is_some_and(|i|i.ready&&i.cockpit)
                && self.near_city_cars.as_ref().and_then(|n|n.cockpit_id()).is_some()),
            "simultaneous Source Hatch/near city cockpit owners"
        );
        let s = self.cockpit_visibility();
        ensure!(
            usize::from(s.original_hatch)+usize::from(s.city.is_some())+usize::from(s.bus.is_some())+usize::from(s.heavy.is_some())<=1,
            "simultaneous cockpit bodies"
        );
        if let Some(id)=s.bus{
            ensure!(source,"Bus cockpit requires actual Source family");
            let bus=self.bus_service.as_ref().context("Bus cockpit family removed")?;
            ensure!(bus.cockpit_id()==Some(id),"Bus cockpit publication/body proof missing");
        }
        if let Some(id)=s.heavy{ensure!(source,"heavy cockpit requires actual Source family");let heavy=self.heavy_road.as_ref().context("heavy cockpit family removed")?;ensure!(heavy.cockpit_id()==Some(id),"heavy cockpit publication/body proof missing");}
        if s.original_hatch {
            ensure!(self.hatch.is_some(), "original cockpit cabin removed");
        }
        if let Some(id)=s.city&&self.source_hatch_id()==Some(id){return Ok(());}
        if let Some(id) = s.city {
            ensure!(
                source,
                "city cockpit cannot render through preformed Phong fallback"
            );
            let near = self
                .near_city_cars
                .as_ref()
                .context("city cockpit near source removed")?;
            ensure!(
                near.cockpit_proven(id),
                "city cockpit publication/body proof missing"
            );
            if near.cockpit_near_body(){return Ok(());}
            let formed = self
                .formed_sedan
                .as_ref()
                .context("city cockpit formed family removed")?;
            formed.check(self)?;
            ensure!(
                formed.ready.cockpit_id() == Some(id) && formed.ready.instance_count() > 0,
                "city cockpit/formed mask mismatch"
            );
        }
        Ok(())
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn self_mask_is_independent_and_original_clear_never_forces_visibility() {
        assert_eq!(
            CockpitVisibility::new(false, None),
            CockpitVisibility::default()
        );
        assert!(CockpitVisibility::new(true, None).self_hidden);
        let ids = sop_core::city_identity::CityIds::new(
            &sop_core::network::GraphBudget::new(sop_core::network::GraphLimits::default()),
            1,
        )
        .unwrap();
        let lease = ids.allocate().unwrap();
        assert_eq!(
            CockpitVisibility::new(false, Some(lease.id())).city,
            Some(lease.id())
        );
        assert!(CockpitVisibility::new(false, Some(lease.id())).self_hidden);
    }
}
