//! Source land packet/status glue; no clock, storage, input or gameplay mutation.
use crate::App;
use anyhow::Result;
pub(super) fn parse_straw(raw: &str) -> Result<f64, std::convert::Infallible> {
    let n = sop_core::money::number_from_string(raw);
    Ok(if raw.is_empty() || !n.is_finite() { 1. } else { n.clamp(0., 1.) })
}

impl App {
    pub(super) fn land_use_packet(
        &self,
        packet: sop_render::source_scene::SourceFramePacket,
    ) -> Result<sop_render::source_scene::SourceFramePacket> {
        if !self.options.stream
            || !self.options.source_atmosphere
            || !self
                .gpu
                .as_ref()
                .is_some_and(|g| g.renderer.land_use_ready())
        {
            return Ok(packet);
        }
        let cut=self.source_cutaway_picture().cut_option();
        packet.with_land_use(sop_render::land_use::Input::with_straw(
            self.progress.season_day,
            cut,
            self.options.straw,
        )?)
    }
    pub(super) fn land_use_status(&self) -> serde_json::Value {
        let layers=self.streaming.as_ref().map(|s|s.cache.residents().filter_map(|r|r.payload.as_ref().map(|p|{
   let bank=p.land_use.as_ref().ok().and_then(Option::as_ref);
   serde_json::json!({"ticket":r.ticket,"source_digest":p.source_digest,"requested":p.world.land_use_request==sop_world::land_use::Request::Requested,"ready":bank.is_some(),"stats":bank.map(|p|p.stats),"error":p.land_use.as_ref().err(),"cpu_bytes":bank.map_or(0,|p|p.heap_bytes()),"gpu_bytes":bank.map_or(0,|p|p.gpu_bytes())})
  })).collect::<Vec<_>>());
        serde_json::json!({"requested":self.options.stream&&self.options.source_atmosphere,"ready":self.gpu.as_ref().is_some_and(|g|g.renderer.land_use_ready()),"error":self.gpu.as_ref().and_then(|g|g.land_use_error.as_deref()),"gpu_bytes":self.gpu.as_ref().map_or(0,|g|g.renderer.land_use_bytes()),"parts":self.gpu.as_ref().map_or(0,|g|g.renderer.land_use_parts()),"layers":layers,"season_day":self.progress.season_day,"straw":self.options.straw,"weather":self.progress.weather.conditions(),"source_ordered":true,"normal_colour_constant":true,"new_textures":2,"wall_texture_gpu_reserved":sop_render::land_use::WALL_GPU_BYTES,"sports_material_cpu_reserved":sop_render::land_use::SPORTS_COORDINATOR_CPU_BYTES,"sports_material_gpu_bytes":sop_render::land_use::SPORTS_GPU_BYTES,"sports_material_gpu_reserved":sop_render::land_use::SPORTS_GPU_ALLOWANCE_BYTES,"support_ir_changed":false,"relief_skyview_ready":false,"scene_lamp_mirrors_ready":false,"plot_patios_ready":false,"wood_edges_ready":false,"blades_hedges_ready":false})
    }
}
