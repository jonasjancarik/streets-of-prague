//! Source probe.ts's opt-in car street reflection. This owner only admits the
//! existing renderer's complete candidate; no camera, world or gameplay owner.
use crate::{App, native_audio_preferences::Persistence};
use anyhow::{Context, Result, ensure};
use sop_app::{persistence::graphics::Effective, settings::Row};

impl App {
    pub(super) fn car_probe_edit_available(&self) -> bool {
        self.antialiasing_edit_available()
            && self.options.source_atmosphere
            && self
                .gpu
                .as_ref()
                .is_some_and(|g| g.renderer.car_probe_queue_ready().unwrap_or(false))
    }
    pub(super) fn graphics_car_probe(&mut self, on: bool) -> Option<Persistence> {
        let request = (|| -> Result<Effective> {
            ensure!(
                self.car_probe_edit_available(),
                "actual Source probe owners are busy or unavailable"
            );
            let next = self
                .audio_preferences
                .graphics()
                .with_probe(on)
                .effective()
                .map_err(anyhow::Error::msg)?;
            let old = *self.graphics_settings.inputs();
            let mut compared = next;
            compared.tier = old.tier;
            compared.probe = old.probe;
            ensure!(
                compared == old,
                "stored Custom requires other unprepared consumers; current car reflection kept"
            );
            if on {
                let stream = self
                    .streaming
                    .as_ref()
                    .context("Source probe Cache unavailable")?;
                let gpu = self.gpu.as_mut().context("Source probe GPU unavailable")?;
                ensure!(
                    gpu.renderer.car_probe_supported(),
                    "this Native graphics adapter cannot prepare the Source car reflection probe; previous choice kept"
                );
                if !gpu.renderer.car_probe_ready() {
                    // Same current Cache, before any candidate resource exists.
                    let credit = sop_render::car_probe::Reservation::reserve(&stream.cache)?;
                    self.runtime
                        .block_on(gpu.renderer.prepare_car_probe(credit))?;
                }
            }
            Ok(next)
        })();
        match request {
            Ok(inputs) => {
                let receipt = self.audio_preferences.set_probe(on);
                self.graphics_settings.read_inputs(Ok(inputs));
                self.graphics_settings.accepted();
                Some(receipt)
            }
            Err(error) => {
                self.graphics_settings.refuse(Row::CarProbe, &error);
                None
            }
        }
    }
}
