//! Same-Cache target lifetime. Current resources remain funded through candidate
//! allocation and acknowledgement; failed publication never changes preferences.
use crate::Gpu;
use anyhow::{Context, Result, ensure};
use sop_render::source_scene::{ReadySourceTarget, SourceExtent};
use sop_world::streaming::Cache;
// The seventh graphics row fits the existing32-row HUD bank. Pay its extra
// String header plus bounded current/growth character storage (CS/EN labels).
pub(super) const CPU_BYTES: usize = crate::native_auto_metrics::HEADER_BYTES + std::mem::size_of::<String>()
    + 3 * sop_app::settings::WIDTH
    + 2 * std::mem::size_of::<wgpu::RenderPipeline>()
    + std::mem::size_of::<sop_render::render_resolution::Resolution>()
    + std::mem::size_of::<f64>()
    + 2 * (std::mem::size_of::<Option<Credit>>() - std::mem::size_of::<Credit>());
pub(super) use sop_render::render_resolution::TargetCredit as Credit;
/// Same publication boundary as the existing material-kit handoffs. The old
/// target stays alive and paid until the incoming Cache has its own receipt.
pub(super) struct CacheHandoff{target:Option<Credit>,auxiliary:Option<crate::native_graphics_settings::AuxiliaryCredit>,metrics:Option<sop_world::streaming::TemporaryCpu>}
impl CacheHandoff{
    pub(super) fn prepare<T>(cache:&Cache<T>,gpu:Option<&Gpu>)->Result<Self>{
        let Some(gpu)=gpu else{return Ok(Self{target:None,auxiliary:None,metrics:None})};
        ensure!(gpu.target_failed_credit.is_none()&&gpu.aa_failed_credit.is_none(),"pending graphics acknowledgement requires recovery before Cache publication");
        let credit=gpu.source_target.as_ref().filter(|_|!gpu.target_credit.as_ref().is_some_and(|p|p.owns(cache))).map(|target|Credit::reused(cache,target)).transpose()?;
        let auxiliary=if !gpu.auxiliary_credit.as_ref().is_some_and(|c|c.owns(cache)){
            Some(crate::native_graphics_settings::AuxiliaryCredit::reserve(cache,gpu.renderer.retained_manual_auxiliary_gpu_bytes()?,0)?)
        }else{None};
        let metrics=gpu.auto_metrics.as_ref().map(|m|m.handoff(cache)).transpose()?.flatten();
        Ok(Self{target:credit,auxiliary,metrics})
    }
    pub(super) fn publish(self,gpu:Option<&mut Gpu>){
        if let Some(gpu)=gpu{
            if let Some(credit)=self.target{gpu.target_credit=Some(credit);}
            if let Some(credit)=self.auxiliary{gpu.auxiliary_credit=Some(credit);}
            if let Some(credit)=self.metrics{gpu.auto_metrics.as_ref().expect("same retained timing owner").rebind(credit);}
        }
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
