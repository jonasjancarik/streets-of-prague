//! Borrow-only adapters for the explicit fixed-Foot correctness scope.
use crate::{
    App,
    native_scripted_foot_guard::{Observation, Phase, Violation as V},
};
impl App {
    pub(super) fn observe_foot_guard(
        &mut self,
        guard: &mut Option<crate::native_scripted_foot_guard::Guard>,
        phase: Phase,
    ) -> bool {
        let Some(g) = guard.as_mut() else {
            return true;
        };
        let healthy = g.observe(phase, || self.scripted_foot_observation(phase));
        if !healthy {
            self.scripted_product_fault.record(
                "product Foot guard",
                g.field().unwrap_or("scope preflight refused"),
            );
        }
        healthy
    }
    pub(super) fn scripted_foot_observation(&self, phase: Phase) -> Observation<'_> {
        Observation {
            epoch: self.physics.epoch(),
            money: self.progress.wallet.balance,
            health: self.progress.health.value,
            collisions: self.game.collisions,
            body: self
                .mvp
                .as_ref()
                .and_then(|m| m.detailed_avatar.as_ref())
                .map(|p| p.source.choice.id()),
            foot: !self.game.driving
                && !self.game.paused
                && self.game.boarding.play.is_none()
                && self.game.walker.flight.is_none()
                && !self.photo.active()
                && !self.navigation_map.active()
                && !self.metro_trip.active()
                && !self.play_options().external_walker_motion,
            sequence: self.physics.scripted_sequence(),
            violation: self.scripted_foot_violation(phase),
        }
    }
    fn scripted_foot_violation(&self, phase: Phase) -> Option<V<'_>> {
        if let Some(e) = self.scripted_product_fault.get() {
            return Some(V::text("producer_first_fault", e));
        }
        if let Some(e) = self.failure.as_deref() {
            return Some(V::text("failure", e));
        }
        if self.presentation_error.is_some() {
            return Some(V::text(
                "presentation_error",
                "current source presentation fault",
            ));
        }
        if self.follow_error.is_some() {
            return Some(V::text("follow_error", "current follow support fault"));
        }
        if let Some(e) = self.physics.scripted_error() {
            return Some(V::text("physics.error", e));
        }
        if let Err((field, used, limit)) = self
            .physics
            .scripted_resource_check(self.player_vehicle.original_present())
        {
            return Some(V::limit(field, used, limit));
        }
        let Some(stream) = self.streaming.as_ref() else {
            return Some(V::text(
                "streaming",
                "actual streamed Native cache required",
            ));
        };
        if let Some((field, e)) = stream.scripted_error() {
            return Some(V::text(field, e));
        }
        if let Err((field, used, limit)) = stream.scripted_resource_check() {
            return Some(V::limit(field, used, limit));
        }
        for (field, error) in [
            ("police.error", self.police.scripted_error()),
            ("police.gpu_error", self.police.gpu_error.as_deref()),
            ("medical.error", self.medical.error.as_deref()),
            ("medical.gpu_error", self.medical.gpu_error.as_deref()),
            ("fire.error", self.fire.error.as_deref()),
            ("fire.gpu_error", self.fire.gpu_error.as_deref()),
            ("refuse.error", self.refuse.error.as_deref()),
            ("refuse.gpu_error", self.refuse.gpu_error.as_deref()),
            ("boat.error", self.boats.error.as_deref()),
            ("boat.gpu_error", self.boats.gpu_error.as_deref()),
            ("ferry.error", self.ferries.error.as_deref()),
            ("ferry.gpu_error", self.ferries.gpu_error.as_deref()),
            ("funicular.error", self.funicular.error.as_deref()),
            ("funicular.gpu_error", self.funicular.gpu_error.as_deref()),
            ("trams.error", self.tram_service.error.as_deref()),
            ("trams.gpu_error", self.tram_service.gpu_error.as_deref()),
            ("buses.error", self.bus_service.error.as_deref()),
            ("buses.gpu_error", self.bus_service.gpu_error.as_deref()),
            ("player_air.error", self.player_air.error.as_deref()),
            ("cycles.error", self.cycle_error.as_deref()),
        ] {
            if let Some(e) = error {
                return Some(V::text(field, e));
            }
        }
        for (field, fault) in [
            (
                "police.runtime.fault",
                self.police
                    .owner
                    .as_ref()
                    .is_some_and(|o| o.fault().is_some()),
            ),
            (
                "medical.runtime.fault",
                self.medical
                    .owner
                    .as_ref()
                    .is_some_and(|o| o.scripted_faulted()),
            ),
            (
                "fire.runtime.fault",
                self.fire
                    .owner
                    .as_ref()
                    .is_some_and(|o| o.scripted_faulted()),
            ),
        ] {
            if fault {
                return Some(V::text(field, "actual runtime fault"));
            }
        }
        if let Some(e) = self
            .tram_service
            .owner
            .as_ref()
            .and_then(|o| o.scripted_fault())
        {
            return Some(V::text("trams.runtime.fault", e));
        }
        if self
            .city_crowd
            .as_ref()
            .is_some_and(|o| o.fault().is_some())
        {
            return Some(V::text("crowd.state.fault", "actual Crowd fault"));
        }
        if self
            .city_traffic
            .as_ref()
            .is_some_and(|o| o.fault().is_some())
        {
            return Some(V::text("traffic.state.fault", "actual Traffic fault"));
        }
        if self
            .cycle_contacts
            .as_ref()
            .is_some_and(|o| o.fault().is_some())
        {
            return Some(V::text(
                "cycles.contacts.fault",
                "actual cycle contact fault",
            ));
        }
        if self
            .person_contacts
            .as_ref()
            .is_some_and(|o| o.fault().is_some())
        {
            return Some(V::text(
                "crowd.person_contacts.fault",
                "actual person contact fault",
            ));
        }
        if let Some((m, b)) = &self.city_motion
            && (m.fatal().is_some() || b.fault().is_some())
        {
            return Some(V::text("motion.fault", "actual motion/bridge fault"));
        }
        self.scripted_avatar_violation(matches!(phase, Phase::AfterRefresh | Phase::FinalStatus))
    }
    fn scripted_avatar_violation(&self, ownership_phase: bool) -> Option<V<'static>> {
        use sop_core::presentation::avatar_claims::Revision;
        #[cfg(feature = "rapier-physics")]
        let ownership =
            ownership_phase && !self.r2_prefix.is_some_and(|p| p.epoch == self.scene_epoch);
        #[cfg(not(feature = "rapier-physics"))]
        let ownership = ownership_phase;
        if let Some(v) = &self.cycle_visuals {
            let current = |key: sop_core::presentation::avatar_claims::Key| match key.kind {
                0 => self.city_crowd.as_ref().is_some_and(|c| {
                    c.poses().iter().find(|p| p.id == key.id).is_some_and(|p| {
                        p.appearance.choice == usize::from(key.donor)
                            && key.revision == Revision::Crowd(p.revision)
                    })
                }),
                2 => self.city_motion.as_ref().is_some_and(|(_, b)| {
                    b.traffic_cycle_poses()
                        .iter()
                        .chain(b.loose_cycle_poses())
                        .find(|p| p.id == key.id)
                        .is_some_and(|p| {
                            p.rider
                                .as_ref()
                                .is_some_and(|r| r.seed.unwrap_or(0) % 14 == u64::from(key.donor))
                        })
                }),
                3 => self
                    .police
                    .view
                    .as_ref()
                    .is_some_and(|v| v.scripted_roles().1.any(|actual| actual == key)),
                4 => self
                    .fire
                    .view
                    .as_ref()
                    .is_some_and(|v| v.scripted_roles().1.any(|actual| actual == key)),
                5 => self
                    .medical
                    .view
                    .as_ref()
                    .is_some_and(|v| v.scripted_roles().1.any(|actual| actual == key)),
                6 => self
                    .refuse
                    .view
                    .as_ref()
                    .is_some_and(|v| v.scripted_roles().1.any(|actual| actual == key)),
                _ => true,
            };
            if let Some((metadata, rows)) = v.scripted_natural()
                && let Some(e) = crate::native_scripted_avatar_guard::natural(
                    metadata,
                    rows,
                    usize::from(self.graphics_settings.inputs().street.avatars),
                    ownership,
                    current,
                )
            {
                return Some(e);
            }
        }
        macro_rules! roles {
            ($view:expr,$field:literal) => {
                if let Some(view) = $view {
                    let (c, f, s) = view.scripted_roles();
                    if let Some(e) = crate::native_scripted_avatar_guard::roles($field, c, f, s) {
                        return Some(e);
                    }
                }
            };
        }
        roles!(&self.police.view, "police.role_lod");
        roles!(&self.fire.view, "fire.role_lod");
        roles!(&self.medical.view, "medical.role_lod");
        roles!(&self.refuse.view, "refuse.role_lod");
        None
    }
}
