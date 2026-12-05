//! Source land packet/status glue; no clock, storage, input or gameplay mutation.
use crate::App;
use anyhow::Result;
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
        // The SAME actual Metro receipt as the ride and standing tree consumers.
        let cut = self.metro_trip.frame()?.map(|f| {
            [
                f.picture.x as f32,
                (f.ground - sop_core::metro_trip::DEPTH) as f32,
                -f.picture.y as f32,
                sop_core::metro_trip::HOLE as f32,
            ]
        });
        packet.with_land_use(sop_render::land_use::Input::from_source(
            self.progress.season_day,
            cut,
        )?)
    }
    pub(super) fn land_use_status(&self) -> serde_json::Value {
        let layers=self.streaming.as_ref().map(|s|s.cache.residents().filter_map(|r|r.payload.as_ref().map(|p|{
   let bank=p.land_use.as_ref().ok().and_then(Option::as_ref);
   serde_json::json!({"ticket":r.ticket,"source_digest":p.source_digest,"requested":p.world.land_use_request==sop_world::land_use::Request::Requested,"ready":bank.is_some(),"stats":bank.map(|p|p.stats),"error":p.land_use.as_ref().err(),"cpu_bytes":bank.map_or(0,|p|p.heap_bytes()),"gpu_bytes":bank.map_or(0,|p|p.gpu_bytes())})
  })).collect::<Vec<_>>());
        serde_json::json!({"requested":self.options.stream&&self.options.source_atmosphere,"ready":self.gpu.as_ref().is_some_and(|g|g.renderer.land_use_ready()),"error":self.gpu.as_ref().and_then(|g|g.land_use_error.as_deref()),"gpu_bytes":self.gpu.as_ref().map_or(0,|g|g.renderer.land_use_bytes()),"parts":self.gpu.as_ref().map_or(0,|g|g.renderer.land_use_parts()),"layers":layers,"season_day":self.progress.season_day,"weather":self.progress.weather.conditions(),"source_ordered":true,"normal_colour_constant":true,"new_textures":0,"sports_material_cpu_reserved":sop_render::land_use::SPORTS_COORDINATOR_CPU_BYTES,"sports_material_gpu_bytes":sop_render::land_use::SPORTS_GPU_BYTES,"sports_material_gpu_reserved":sop_render::land_use::SPORTS_GPU_ALLOWANCE_BYTES,"support_ir_changed":false,"relief_skyview_ready":false,"scene_lamp_mirrors_ready":false,"plot_patios_ready":false,"wood_edges_ready":false,"blades_hedges_ready":false})
    }
}
