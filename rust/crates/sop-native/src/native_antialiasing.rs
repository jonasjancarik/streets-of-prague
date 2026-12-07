//! One paused, same-device Source sample transaction. The renderer retains all
//! immutable assets and accepted picture owners; only compatible pipelines and
//! actual attachments/depth readers are staged. Failure keeps preferences too.
use crate::{App, Gpu};
use anyhow::{Context, Result, ensure};
use sop_render::antialiasing::Choice;
use sop_world::streaming::{Cache, TemporaryCpu, TemporaryGpu};
pub(super) struct Credit {
    _cpu: TemporaryCpu,
    _gpu: TemporaryGpu,
}
impl Credit {
    fn bytes(&self) -> (usize, usize) {
        (self._cpu.bytes(), self._gpu.bytes())
    }
}
pub(super) const CPU_BYTES: usize = std::mem::size_of::<Option<Credit>>()
    + std::mem::size_of::<crate::native_render_targets::CacheHandoff>()
    + std::mem::size_of::<String>()
    + 4 * sop_app::settings::WIDTH
    + std::mem::size_of::<sop_app::settings::Item>();
impl Gpu {
    pub(super) fn replace_antialiasing<T>(
        &mut self,
        choice: Choice,
        cache: &Cache<T>,
        runtime: &tokio::runtime::Runtime,
    ) -> Result<()> {
        ensure!(
            self.aa_failed_credit.is_none() && self.target_failed_credit.is_none(),
            "previous graphics acknowledgement remains owned until GPU recovery"
        );
        ensure!(
            self.target_credit.as_ref().is_some_and(|p| p.owns(cache)),
            "current Source target is not funded by this Cache"
        );
        ensure!(self.auxiliary_credit.as_ref().is_some_and(|p|p.owns(cache)),"current post/river owners are not funded by this Cache");
        if self.renderer.antialiasing_samples() == Some(choice.physical_samples()) {
            return Ok(());
        }
        let extent = self.render_extent()?;
        let invoice = self.renderer.antialiasing_invoice(choice, extent)?;
        let cpu = cache
            .reserve_temporary_cpu(invoice.cpu_bytes + std::mem::size_of::<Credit>())
            .context("same-cache complete AA pipeline/depth candidate CPU credit")?;
        let mut gpu = cache
            .reserve_temporary_gpu(invoice.auxiliary_gpu_bytes + invoice.queue_bytes)
            .context("same-cache AA post/river/current-candidate Queue credit")?;
        let mut target = crate::native_render_targets::Credit::reserve(cache, invoice.target)?;
        // Keep both loans on any submitted-preparation error. Actual loss/drop
        // releases them with the GPU, never before an escaped acknowledgement.
        let candidate = match runtime.block_on(
            self.renderer
                .prepare_antialiasing(choice, extent, invoice, cache, &cpu, &gpu),
        ) {
            Ok(candidate) => candidate,
            Err(error) => {
                self.target_failed_credit = Some(target);
                self.aa_failed_credit = Some(Credit {
                    _cpu: cpu,
                    _gpu: gpu,
                });
                return Err(error);
            }
        };
        if let Err(error) = target.prepared(candidate.target()) {
            drop(candidate);
            self.target_failed_credit = Some(target);
            self.aa_failed_credit = Some(Credit {
                _cpu: cpu,
                _gpu: gpu,
            });
            return Err(error);
        }
        let retained=candidate.retained_auxiliary_gpu_bytes()?;
        let transfer=self.auxiliary_credit.as_mut().unwrap().transfer(&mut gpu,retained)?;
        let candidate = self.renderer.publish_antialiasing(candidate)?;
        let old = self.source_target.replace(candidate);
        drop(old);
        self.target_credit = Some(target);
        transfer.publish();
        // Old post/river attachments, target bindings, all submitted uploads
        // and old handle rows have dropped before temporary overlap refunds.
        drop(gpu);
        drop(cpu);
        Ok(())
    }
}
impl App {
    pub(super) fn antialiasing_edit_available(&self) -> bool {
        self.sharpness_edit_available()
            && self
                .streaming
                .as_ref()
                .is_some_and(|s| s.filtering_quiescent())
            && self
                .gpu
                .as_ref()
                .is_some_and(|g| g.aa_failed_credit.is_none())
    }
    pub(super) fn graphics_antialiasing(
        &mut self,
        samples: u32,
    ) -> Option<crate::native_audio_preferences::Persistence> {
        let request = (|| -> Result<sop_app::persistence::graphics::Effective> {
            ensure!(
                self.antialiasing_edit_available(),
                "actual Source AA owners are busy or unavailable"
            );
            let choice = Choice::from_source(samples)?;
            let next = self
                .audio_preferences
                .graphics()
                .with_samples(samples)
                .map_err(anyhow::Error::msg)?
                .effective()
                .map_err(anyhow::Error::msg)?;
            let old = *self.graphics_settings.inputs();
            let mut compared = next;
            compared.tier = old.tier;
            compared.samples = old.samples;
            ensure!(
                compared == old,
                "stored Custom requires other unprepared consumers; current antialiasing kept"
            );
            let stream = self
                .streaming
                .as_ref()
                .context("actual Source AA Cache unavailable")?;
            self.gpu
                .as_mut()
                .context("actual Source AA renderer unavailable")?
                .replace_antialiasing(choice, &stream.cache, &self.runtime)?;
            Ok(next)
        })();
        match request {
            Ok(inputs) => {
                let receipt = self.audio_preferences.set_samples(samples);
                self.graphics_settings.read_inputs(Ok(inputs));
                self.graphics_settings.accepted();
                Some(receipt)
            }
            Err(error) => {
                self.graphics_settings
                    .refuse(sop_app::settings::Row::Antialiasing, &error);
                None
            }
        }
    }
    pub(super) fn antialiasing_status(&self) -> serde_json::Value {
        let gpu = self.gpu.as_ref();
        serde_json::json!({"source_samples":self.graphics_settings.inputs().samples,
            "physical_samples":gpu.and_then(|g|g.renderer.antialiasing_samples()),"live_ready":self.antialiasing_edit_available(),
            "cold_recipe_cpu_bytes":sop_render::antialiasing::COLD_RECIPE_CPU_BYTES,
            "installed_heap_recipe_slots":gpu.map(|g|g.renderer.antialiasing_heap_recipe_slots()),
            "funded_heap_recipe_slots":sop_render::antialiasing::HEAP_PIPELINE_SLOTS,
            "unacknowledged_auxiliary_credit":gpu.and_then(|g|g.aa_failed_credit.as_ref()).map(Credit::bytes),
            "unacknowledged_candidate":gpu.is_some_and(|g|g.aa_failed_credit.is_some()),"browser_live_supported":false})
    }
}
