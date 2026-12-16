//! Optional water picture preparation and actual accepted-frame observations.
use crate::{App, Event, streaming::Streaming};
use anyhow::{Context, Result};
use sop_render::mapped_water::assets::Prepared;
use std::sync::Arc;
pub async fn prepare(
    renderer: &mut sop_render::Renderer,
    source: &mut Option<Arc<Prepared>>,
    location: &str,
    samples: u32,
    pending: Option<Result<Arc<Prepared>>>,
) -> Result<()> {
    if source.is_none() {
        *source = Some(match pending {
            Some(result) => result?,
            None => crate::native_materials::water(&crate::assets::Assets::new(location)?, None).await?,
        });
    }
    renderer
        .prepare_mapped_water(
            source.as_ref().context("water canonical atlas missing")?,
            samples,
        )
        .await
}
impl Streaming {
    pub fn start_water_job(
        &mut self,
        renderer: &sop_render::Renderer,
        runtime: &tokio::runtime::Runtime,
        proxy: &winit::event_loop::EventLoopProxy<Event>,
        other: usize,
        only: Option<sop_world::streaming::Ticket>,
    ) -> Result<()> {
        if !renderer.mapped_water_ready() {
            return Ok(());
        }
        let other = other
            + self.wires_pending()
            + self.shades.pending_jobs()
            + self.tram_rails.pending_jobs()
            + self.tram_bed.pending_jobs();
        let Some(work) = self.water.next_work(&self.cache, other, only)? else {
            return Ok(());
        };
        let key = work.key();
        let proxy = proxy.clone();
        runtime.spawn(async move {
            let event = match tokio::task::spawn_blocking(move || work.run()).await {
                Ok(done) => Event::StreamWater(Box::new(done)),
                Err(e) => Event::StreamWaterFailed(key, format!("water worker join: {e}")),
            };
            let _ = proxy.send_event(event);
        });
        Ok(())
    }
    pub fn complete_water(
        &mut self,
        done: crate::native_water_jobs::Finished<sop_world::streaming::TemporaryCpu>,
    ) -> Result<bool> {
        self.water.complete(done, &mut self.cache)
    }
    pub fn fail_water(&mut self, key: &crate::native_water_jobs::Key, error: String) -> Result<()> {
        self.water.worker_failed(key, error)
    }
}
impl App {
    pub(super) fn water_packet(
        &self,
        packet: sop_render::source_scene::SourceFramePacket,
    ) -> Result<sop_render::source_scene::SourceFramePacket> {
        if !self
            .gpu
            .as_ref()
            .is_some_and(|g| g.renderer.mapped_water_ready())
        {
            return Ok(packet);
        }
        let camera = self.camera.context("water actual camera missing")?;
        let index = &self
            .mvp
            .as_ref()
            .context("water actual map missing")?
            .world
            .index;
        let season = sop_core::season::Season::at(self.progress.season_day)
            .context("water actual Source season unavailable")?;
        let bare = (1. - season.leaf).max(self.progress.weather.conditions().cover);
        let input = self.water_banks.borrow_mut().frame(
            index,
            camera.eye,
            self.picture_detail().river(self.graphics_settings.inputs().tier,self.audio_preferences.graphics().water_effective()),
            bare,
            self.standing_tree_cut()?,
        )?;
        packet.with_mapped_water(input.with_water(self.audio_preferences.graphics().water_effective()))
    }
    pub(super) fn water_status(&self) -> serde_json::Value {
        serde_json::json!({"requested":self.options.stream&&self.options.source_atmosphere,"ready":self.gpu.as_ref().is_some_and(|g|g.renderer.mapped_water_ready()),"error":self.gpu.as_ref().and_then(|g|g.water_error.as_deref()),"cpu":self.streaming.as_ref().map(|s|s.water.status()),"atlas_cpu_bytes":self.water_source.as_ref().map_or(0,|p|p.retained_bytes()),"atlas_gpu_bytes":self.gpu.as_ref().map_or(0,|g|g.renderer.mapped_water_texture_bytes()),"buffer_gpu_bytes":self.gpu.as_ref().map_or(0,|g|g.renderer.mapped_water_buffer_bytes()),"renderer_cpu_bytes":self.gpu.as_ref().map_or(0,|g|g.renderer.mapped_water_cpu_bytes()),"bank_frame":self.water_banks.borrow().last_control,"station_cpu_bytes":self.water_banks.borrow().retained_bytes(),"atlas_sha256":sop_render::mapped_water::assets::SHA256_HEX,"weir_view_depth_ready":self.gpu.as_ref().is_some_and(|g|g.renderer.mapped_water_weir_ready()),"river_sink_gpu_bytes":self.gpu.as_ref().map(|g|g.renderer.river_sink_gpu_bytes()),"scene_model_mirror_ready":self.gpu.as_ref().is_some_and(|g|g.renderer.source_river_mirror_ready()),"scene_lamp_reflection_ready":self.gpu.as_ref().is_some_and(|g|g.renderer.mapped_water_ready()&&g.renderer.street_lamps_ready()),"bank_wet_mirror_ready":self.gpu.as_ref().is_some_and(|g|g.renderer.mapped_water_ready()&&g.renderer.ground_mirror_ready()&&g.renderer.source_mirror_ready()),"support_ir_changed":false,"water_preference":self.audio_preferences.graphics().water(),"effects_wanted":self.audio_preferences.graphics().water_effective(),"effects_queued":self.gpu.as_ref().and_then(|g|g.renderer.mapped_water_effects_queued()),"frame_bytes":sop_render::mapped_water::FRAME_BYTES,"quality_gpu_allowance_bytes":sop_render::mapped_water::QUALITY_GPU_ALLOWANCE_BYTES})
    }
}
