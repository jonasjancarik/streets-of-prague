//! Same-Cache target lifetime. Current resources remain funded through candidate
//! allocation and acknowledgement; failed publication never changes preferences.
use crate::Gpu;
use anyhow::{Context, Result, ensure};
use sop_render::source_scene::{ReadySourceTarget, SourceExtent, TargetQuote};
use sop_world::streaming::{Cache, TemporaryCpu, TemporaryGpu};
// The seventh graphics row fits the existing32-row HUD bank. Pay its extra
// String header plus bounded current/growth character storage (CS/EN labels).
pub(super) const CPU_BYTES: usize = std::mem::size_of::<String>()
    + 3 * sop_app::settings::WIDTH
    + 2 * std::mem::size_of::<wgpu::RenderPipeline>()
    + std::mem::size_of::<sop_render::render_resolution::Resolution>()
    + std::mem::size_of::<f64>()
    + 2 * (std::mem::size_of::<Option<Credit>>() - std::mem::size_of::<Credit>());
pub(super) struct Credit {
    gpu: TemporaryGpu,
    candidate: Option<TemporaryGpu>,
    cpu: TemporaryCpu,
}
impl Credit {
    pub(super) fn reserve<T>(cache: &Cache<T>, q: TargetQuote) -> Result<Self> {
        let cpu = cache
            .reserve_temporary_cpu(
                q.cpu_retained
                    .checked_add(q.cpu_cold)
                    .and_then(|b| b.checked_add(std::mem::size_of::<Self>()))
                    .context("target CPU quote overflow")?,
            )
            .context("same-cache Source target current/candidate CPU credit")?;
        let gpu = cache
            .reserve_temporary_gpu(0)
            .context("same-cache Source target retained owner")?;
        let candidate = Some(
            cache
                .reserve_temporary_gpu(usize::try_from(q.gpu)?)
                .context("same-cache Source target current/candidate GPU credit")?,
        );
        Ok(Self {
            gpu,
            candidate,
            cpu,
        })
    }
    pub(super) fn prepared(&mut self, target: &ReadySourceTarget) -> Result<()> {
        let q = TargetQuote::new(
            target.extent(),
            target.sample_count(),
            target.post_ready(),
            target.post_ambient_ready(),
            target.mirror_ready(),
        )?;
        ensure!(
            target.resource_bytes() == q.gpu,
            "actual target-owned GPU quote mismatch"
        );
        self.gpu
            .prepare_transfer(
                self.candidate
                    .as_mut()
                    .context("target candidate credit already consumed")?,
                usize::try_from(q.gpu)?,
            )?
            .publish();
        self.candidate = None;
        self.cpu
            .shrink_to(q.cpu_retained + std::mem::size_of::<Self>())?;
        Ok(())
    }
    pub(super) fn bytes(&self) -> (usize, usize) {
        (
            self.cpu.bytes(),
            self.gpu.bytes() + self.candidate.as_ref().map_or(0, |p| p.bytes()),
        )
    }
}
impl Gpu {
    pub(super) fn render_extent(&self) -> Result<SourceExtent> {
        self.source_target
            .as_ref()
            .map(ReadySourceTarget::extent)
            .map_or_else(
                || SourceExtent::new(self.config.width, self.config.height),
                Ok,
            )
    }
    pub(super) fn replace_source_target<T>(
        &mut self,
        extent: SourceExtent,
        cache: Option<&Cache<T>>,
        runtime: &tokio::runtime::Runtime,
    ) -> Result<()> {
        ensure!(
            self.target_failed_credit.is_none(),
            "previous Source target acknowledgement still owned until GPU recovery"
        );
        let quote = self.renderer.source_target_quote(extent)?;
        let mut credit = cache.map(|c| Credit::reserve(c, quote)).transpose()?;
        let target = runtime.block_on(
            self.renderer.prepare_source_target(
                self.renderer
                    .source_scene()
                    .context("Source target scene")?,
                extent,
            ),
        )?;
        if let Err(error) = runtime.block_on(self.renderer.wait_source_preparation()) {
            self.target_failed_credit = credit;
            return Err(error.context("Source target publication acknowledgement; current kept"));
        }
        if let Some(c) = &mut credit {
            c.prepared(&target)?;
        }
        // Infallible publication after complete preparation. Drop resources BEFORE
        // their old ledger permits; no await/fallible operation inside this commit.
        let old = self.source_target.replace(target);
        drop(old);
        self.target_credit = credit;
        Ok(())
    }
}
