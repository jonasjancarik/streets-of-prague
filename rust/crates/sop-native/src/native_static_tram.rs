//! Static mapped rail picture glue; no tram clock, vehicle, support or solver.
use crate::App;
use anyhow::{Context, Result};
impl App {
    pub(super) fn static_tram_packet(
        &self,
        packet: sop_render::source_scene::SourceFramePacket,
    ) -> Result<sop_render::source_scene::SourceFramePacket> {
        if !self
            .gpu
            .as_ref()
            .is_some_and(|g| g.renderer.static_tram_ready())
        {
            return Ok(packet);
        }
        packet.with_static_tram(
            sop_render::static_tram::Input::from_source(self.standing_tree_cut()?)?
                .with_source_view(
                    self.camera.context("deck actual camera unavailable")?,
                    sop_render::source_scene::SourceExtent::new(
                        self.gpu.as_ref().unwrap().config.width,
                        self.gpu.as_ref().unwrap().config.height,
                    )?,
                )?.with_source_street(self.render_detail()),
        )
    }
    pub(super) fn static_tram_status(&self) -> serde_json::Value {
        let layers=self.streaming.as_ref().map(|s|s.cache.residents().filter_map(|r|r.payload.as_ref().map(|p|{
            let bank=p.static_tram.as_ref().ok().and_then(|b|b.as_deref());
            serde_json::json!({"ticket":r.ticket,"source_digest":p.source_digest,"request":p.world.static_tram_request,"ready":bank.is_some(),"picture_ready":s.static_tram_picture_ready(r.ticket,p,self.gpu.as_ref().map(|g|&g.renderer)),"tile_cpu_bytes":r.cpu_bytes,"source_packet_cpu_bytes":p.cpu_budget_bytes,"r1_captured":p.physics.as_ref().is_ok_and(|p|p.is_some()),"source_ground":p.world.source_ground,"render_spacing":p.world.render_spacing.map(|s|serde_json::json!({"fine":s.fine,"flat":s.flat})),"render_ground_witness":p.world.render_ground_layers().is_some(),"error":p.static_tram.as_ref().err(),"stats":bank.map(|p|p.stats),"cpu_bytes":bank.map_or(0,|p|p.retained_bytes()),"borrowed_cpu_bytes":bank.map_or(0,|p|p.retained_bytes().saturating_sub(sop_world::static_tram::OUTPUT_BYTES)),"gpu_bytes":bank.map_or(0,|p|p.gpu_bytes()),"parts":bank.map(|p|p.parts.iter().map(|c|serde_json::json!({"kind":c.kind,"level":c.level,"order":c.order,"bounds":c.bounds,"vertices":c.vertices.len(),"indices":c.indices.len(),"charles_setts_indices":c.charles_setts,"held_vertices":c.hold.as_ref().map_or(0,Vec::len),"top_only":c.top_only})).collect::<Vec<_>>())})
        })).collect::<Vec<_>>());
        serde_json::json!({"requested":self.options.stream&&self.options.source_atmosphere,"ready":self.gpu.as_ref().is_some_and(|g|g.renderer.static_tram_ready()),"error":self.gpu.as_ref().and_then(|g|g.static_tram_error.as_deref()),"projection":self.streaming.as_ref().map(|s|s.static_tram_projection_status()),"renderer_cpu_bytes":self.gpu.as_ref().map_or(0,|g|g.renderer.static_tram_cpu_bytes()),"shared_grit_weather":true,"parts":self.gpu.as_ref().map_or(0,|g|g.renderer.static_tram_parts()),"shared_gpu_bytes":self.gpu.as_ref().map_or(0,|g|g.renderer.static_tram_bytes()),"mask_texture_bytes":self.gpu.as_ref().map_or(0,|g|g.renderer.static_tram_texture_bytes()),"layers":layers,"new_external_assets":0,"deck_finish_above_support":0.12,"moving_trams_changed":false,"support_ir_changed":false,"other_railway_classes_ready":false,"general_bridge_finishes_ready":self.gpu.as_ref().is_some_and(|g|g.renderer.static_tram_ready()),"general_bridge_scope":"declared road and pedestrian decks; railway/station finishes unavailable","source_held_min_pixels":1.6,"source_double_side":true,"scene_lamp_mirrors_ready":false,"relief_skyview_ready":false})
    }
}
