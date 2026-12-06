//! Source population scalars; process-start room and current rosters have one owner.
use crate::{App, native_audio_preferences::Persistence};
use anyhow::{Context, Result};
use sop_app::persistence::graphics::{
    AUTO_TIER, Effective, GraphicsPrefs, PopulationEdit, PopulationKind,
};
use sop_core::crowd::population::Settings;
#[derive(Clone, Copy)]
pub(super) struct State {
    pub crowd: Settings,
    pub traffic: f64,
    pub crowd_override: bool,
}
pub(super) const CPU_BYTES: usize =
    std::mem::size_of::<State>() + sop_app::settings::POPULATION_CPU_BYTES;
impl State {
    pub fn new(prefs: &GraphicsPrefs, factor: Option<f64>, room: Option<f64>) -> Result<Self> {
        // Match the existing accepted Native fallback when some other opaque
        // Custom consumer is unsupported; never rewrite those saved members.
        let inputs = prefs.effective().unwrap_or_else(|_| AUTO_TIER.settings());
        let saved = if let Some(explicit) = room.or(factor) {
            Some(explicit)
        } else {
            prefs.saved_crowd_at_start().map_err(anyhow::Error::msg)?
        };
        let crowd = Settings::new(factor.unwrap_or(inputs.crowd), saved)?;
        anyhow::ensure!(
            inputs.traffic.is_finite() && (0. ..=10.).contains(&inputs.traffic),
            "Source traffic density"
        );
        Ok(Self {
            crowd,
            traffic: inputs.traffic,
            crowd_override: factor.is_some(),
        })
    }
}
impl App {
    pub(super) fn population_edit_available(&self, kind: PopulationKind) -> bool {
        #[cfg(feature = "rapier-physics")]
        if self.r2_prefix.is_some() {
            return false;
        }
        self.shadow_edit_available()
            && !self.graphics_settings.population_busy()
            && !self.view_distance.pending()
            && !self.probe_request.pending()
            && self.city_continuation.is_none()
            && self.contact_prefix.is_none()
            && !self.scene_stop.pending_reset
            && !self.scene_stop.holds_picture()
            && self.source_crowd.cold.is_none()
            && !self.source_crowd.constructing()
            && self
                .city_traffic
                .as_ref()
                .is_some_and(|t| t.population_edit_ready())
            && self.city_crowd.as_ref().is_none_or(|c| {
                !c.source_population_enabled()
                    || c.preflight_source_factor(self.population_quality.crowd.factor())
                        .is_ok()
            })
            && match kind {
                PopulationKind::Crowd => {
                    !self.population_quality.crowd_override
                        && self.options.crowd
                        && self
                            .city_crowd
                            .as_ref()
                            .is_some_and(|c| c.source_population_enabled())
                }
                PopulationKind::Traffic => self.options.traffic,
            }
    }
    pub(super) fn graphics_population(&mut self, edit: PopulationEdit) -> Option<Persistence> {
        let row = match edit.kind {
            PopulationKind::Crowd => sop_app::settings::Row::CrowdDensity,
            PopulationKind::Traffic => sop_app::settings::Row::TrafficDensity,
        };
        let request = (|| -> Result<(Effective, Option<Settings>)> {
            anyhow::ensure!(
                self.population_edit_available(edit.kind),
                "actual Source population phase is held or unavailable"
            );
            let next = self
                .audio_preferences
                .graphics()
                .with_population(edit)
                .map_err(anyhow::Error::msg)?
                .effective()
                .map_err(anyhow::Error::msg)?;
            let old = *self.graphics_settings.inputs();
            let mut compared = next;
            compared.tier = old.tier;
            match edit.kind {
                PopulationKind::Crowd => compared.crowd = old.crowd,
                PopulationKind::Traffic => compared.traffic = old.traffic,
            }
            anyhow::ensure!(
                compared == old,
                "stored Custom requires other unprepared consumers; current population kept"
            );
            let crowd = if edit.kind == PopulationKind::Crowd {
                Some(
                    self.city_crowd
                        .as_ref()
                        .context("actual Source Crowd owner")?
                        .preflight_source_factor(next.crowd)?,
                )
            } else {
                None
            };
            Ok((next, crowd))
        })();
        match request {
            Ok((inputs, crowd)) => {
                // Exclusive quiescent paused boundary: no IDs, draws, roster or
                // physics changes. Genuine later Source life uses these scalars.
                if let Some(settings) = crowd {
                    self.city_crowd
                        .as_mut()
                        .expect("preflight Crowd")
                        .commit_source_factor(settings);
                    self.population_quality.crowd = settings;
                }
                self.population_quality.traffic = inputs.traffic;
                let receipt = self.audio_preferences.set_population(edit);
                self.graphics_settings.read_inputs(Ok(inputs));
                self.graphics_settings.accepted();
                Some(receipt)
            }
            Err(error) => {
                self.graphics_settings.refuse(row, &error);
                None
            }
        }
    }
}
