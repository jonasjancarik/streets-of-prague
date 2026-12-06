//! Parent lifetime and draw routing only; no IO, clocks or per-actor resources.
#[cfg(not(target_arch="wasm32"))]
crate::antialiasing::visit::fields!(Installed; ready);
use crate::{CameraUniform, Renderer, diagnostics::DrawStats, formed_sedan::ReadyFormedSedan};
use anyhow::{Context, Result, ensure};
use sop_world::models::formed_sedan::PreparedFormedSedan;
use std::sync::Arc;
pub(super) struct Installed {
    pub ready: ReadyFormedSedan,
    source: Arc<PreparedFormedSedan>,
    near: Arc<()>,
}
impl Installed {
    pub(crate) fn headlamp(&self) -> anyhow::Result<sop_world::models::headlights::Mount> {
        sop_world::models::headlights::Mount::fitted(self.source.provenance.headlamp)
    }
    pub fn check(&self, r: &Renderer) -> Result<()> {
        self.ready.check(r, &self.source)?;
        let near = r
            .near_city_cars
            .as_ref()
            .context("formed near source removed")?;
        near.check(r)?;
        ensure!(
            Arc::ptr_eq(&self.near, near.token()),
            "formed near source replaced"
        );
        Ok(())
    }
}
impl Renderer {
    pub fn install_formed_sedan(
        &mut self,
        source: Arc<PreparedFormedSedan>,
        ready: ReadyFormedSedan,
    ) -> Result<()> {
        ensure!(
            self.formed_sedan.is_none(),
            "clear formed family before explicit replacement"
        );
        ready.check(self, &source)?;
        let near = self
            .near_city_cars
            .as_ref()
            .context("formed requires actual near source bank")?;
        near.check(self)?;
        let token = near.token().clone();
        self.near_city_cars.as_mut().unwrap().enable_formed()?;
        self.formed_sedan = Some(Installed {
            ready,
            source,
            near: token,
        });
        Ok(())
    }
    pub fn clear_formed_sedan(&mut self) {
        self.formed_sedan = None;
        if let Some(near) = &mut self.near_city_cars {
            near.clear_formed();
        }
    }
    pub fn formed_sedan_ready(&self) -> bool {
        self.formed_sedan
            .as_ref()
            .is_some_and(|s| s.check(self).is_ok())
    }
    pub fn formed_sedan_instance_count(&self) -> u32 {
        self.formed_sedan
            .as_ref()
            .map_or(0, |s| s.ready.instance_count())
    }
    pub fn retained_formed_sedan_bytes(&self) -> u64 {
        self.formed_sedan
            .as_ref()
            .map_or(0, |s| s.ready.retained_gpu_bytes())
    }
    pub fn retained_formed_sedan_buffer_bytes(&self) -> u64 {
        self.formed_sedan
            .as_ref()
            .map_or(0, |s| s.ready.buffer_bytes())
    }
    pub fn retained_formed_sedan_pose_texture_bytes(&self)->u64{self.formed_sedan.as_ref().map_or(0,|s|s.ready.pose_texture_bytes())}
    pub fn retained_formed_sedan_texture_bytes(&self) -> u64 {
        self.formed_sedan
            .as_ref()
            .map_or(0, |s| s.ready.texture_bytes())
    }
    pub fn retained_formed_sedan_cpu_bytes(&self) -> usize {
        self.formed_sedan.as_ref().map_or(0, |s| {
            std::mem::size_of::<Installed>() - std::mem::size_of::<ReadyFormedSedan>()
                + s.ready.retained_cpu_bytes()
        })
    }
    /// Shared immutable source owner: report separately, never add a second copy.
    pub fn formed_sedan_source_cpu_bytes(&self) -> usize {
        self.formed_sedan
            .as_ref()
            .map_or(0, |s| s.source.retained_bytes())
    }
    pub fn formed_sedan_owns(&self, s: &PreparedFormedSedan) -> bool {
        self.formed_sedan
            .as_ref()
            .is_some_and(|p| p.ready.owns(s) && p.check(self).is_ok())
    }
    pub(crate) fn clear_formed_sedan_draws(&mut self) {
        if let Some(s) = &mut self.formed_sedan {
            s.ready.clear();
        }
        if let Some(near) = &mut self.near_city_cars {
            near.clear_formed();
        }
    }
    pub(crate) fn check_formed_sedan_source(&self, camera: &CameraUniform) -> Result<()> {
        if let Some(s) = &self.formed_sedan {
            s.check(self)?;
            if s.ready.instance_count() > 0 {
                s.ready.check_camera(camera)?;
            }
        }
        Ok(())
    }
    pub(crate) fn draw_formed_sedan<'a>(
        &'a self,
        pass: &mut wgpu::RenderPass<'a>,
        stats: &mut DrawStats,
        glass: bool,
    ) -> bool {
        let Some(s) = &self.formed_sedan else {
            return false;
        };
        let count = s.ready.instance_count();
        if count == 0 {
            return false;
        }
        s.ready.draw(pass, glass);
        stats.actor_draws += 1;
        stats.near_city_car_draws += 1;
        stats.formed_sedan_draws += 1;
        if !glass {
            stats.formed_sedan_instances += u64::from(count);
        }
        stats.triangles +=
            u64::from(if glass { 13104u32 } else { 355320u32 }) / 3 * u64::from(count);
        true
    }
}
