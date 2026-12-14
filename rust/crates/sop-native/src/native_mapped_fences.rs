//! Source fence pictures and resident section updates.
use crate::{App, assets::Assets};
use anyhow::Result;
use sop_render::mapped_fences::assets::{FILES, Prepared};
use std::sync::Arc;
pub async fn prepare(
    renderer: &mut sop_render::Renderer,
    source: &mut Option<Arc<Prepared>>,
    location: &str,
    samples: u32,
) -> Result<()> {
    if source.is_none() {
        let assets = Assets::new(location)?;
        let mut files = Vec::new();
        for (name, bytes, _, _) in FILES {
            files.push(assets.read_bounded(name, bytes).await?);
        }
        *source = Some(
            tokio::task::spawn_blocking(move || {
                Prepared::decode([&files[0], &files[1], &files[2]]).map(Arc::new)
            })
            .await??,
        );
    }
    renderer
        .prepare_mapped_fences(source.as_ref().unwrap(), samples)
        .await
}
impl App {
    fn fallen_sections(&self)->usize{
        #[cfg(feature="rapier-physics")]
        {self.physics.fallen_sections()}
        #[cfg(not(feature="rapier-physics"))]
        {0}
    }
    pub(super) fn refresh_fallen_fences(&mut self)->Result<()> {
        if self.fallen_sections()==0{return Ok(());}
        if let (Some(stream),Some(gpu))=(&self.streaming,&mut self.gpu){
            for r in stream.cache.residents(){
                if let Some(bank)=r.payload.as_ref().and_then(|p|p.mapped_fences.as_ref().ok()).and_then(|p|p.as_deref())
                {
                    #[cfg(feature="rapier-physics")]
                    self.physics.refresh_fence_page(bank)?;
                    gpu.renderer.sync_fallen_fences(r.ticket,bank)?;
                }
            }
        }
        Ok(())
    }
    pub(super) fn mapped_fence_packet(
        &self,
        packet: sop_render::source_scene::SourceFramePacket,
    ) -> Result<sop_render::source_scene::SourceFramePacket> {
        if !self
            .gpu
            .as_ref()
            .is_some_and(|g| g.renderer.mapped_fences_ready())
        {
            return Ok(packet);
        }
        let input = sop_render::mapped_fences::Input::from_source(
            self.progress.season_day,
            self.progress.weather.conditions(),
            self.weather.borrow().time,
            self.render_models(), // Source furnitureCamera(fromStreet), including tilted Photo.
            self.render_models()&&self.graphics_settings.ground().street_detail,
        )?;
        Ok(packet.with_mapped_fences(input))
    }
    pub(super) fn mapped_fence_status(&self) -> serde_json::Value {
        #[derive(Clone, Copy, serde::Serialize)]
        struct Sample {
            tile: [i32; 2],
            ordinal: usize,
            kind: u32,
            endpoints: [f32; 4],
            ground: f32,
            height: f32,
            distance: f64,
        }
        let mut nearest: [Option<Sample>; 8] = [None; 8];
        if let Some(stream) = &self.streaming {
            for r in stream.cache.residents() {
                if let Some(bank) = r
                    .payload
                    .as_ref()
                    .and_then(|p| p.mapped_fences.as_ref().ok())
                    .and_then(|p|p.as_deref())
                {
                    for (ordinal, s) in bank.sections().iter().enumerate() {
                        let distance = (f64::from(s.endpoints[0] + s.endpoints[2]) / 2.
                            - self.game.walker.x)
                            .hypot(
                                f64::from(s.endpoints[1] + s.endpoints[3]) / 2.
                                    - self.game.walker.y,
                            );
                        let sample = Sample {
                            tile: [r.ticket.tile.0, r.ticket.tile.1],
                            ordinal,
                            kind: s.kind,
                            endpoints: s.endpoints,
                            ground: s.ground,
                            height: s.height,
                            distance,
                        };
                        if let Some(at) = nearest
                            .iter()
                            .position(|v| v.is_none_or(|v| distance < v.distance))
                        {
                            for j in (at + 1..8).rev() {
                                nearest[j] = nearest[j - 1];
                            }
                            nearest[at] = Some(sample);
                        }
                    }
                }
            }
        }
        let layers=self.streaming.as_ref().map(|s|s.cache.residents().filter_map(|r|r.payload.as_ref().map(|p|{let bank=p.mapped_fences.as_ref().ok().and_then(|p|p.as_deref());serde_json::json!({"ticket":r.ticket,"source_digest":p.source_digest,"request":p.world.mapped_fences_request,"ready":bank.is_some(),"down":bank.map_or(0,|p|p.standing.count()),"error":p.mapped_fences.as_ref().err(),"stats":bank.map(|p|p.stats),"cpu_bytes":bank.map_or(0,|p|p.retained_bytes()),"page_cpu_reservation":bank.map_or(0,|p|p.page_cpu_bytes()),"gpu_bytes":bank.map_or(0,|p|p.gpu_bytes())})})).collect::<Vec<_>>());
        serde_json::json!({"requested":self.options.stream&&self.options.source_atmosphere,"ready":self.gpu.as_ref().is_some_and(|g|g.renderer.mapped_fences_ready()),"error":self.gpu.as_ref().and_then(|g|g.mapped_fences_error.as_deref()),"cpu_bytes":self.mapped_fences_source.as_ref().map_or(0,|s|s.retained_bytes()),"texture_bytes":self.gpu.as_ref().map_or(0,|g|g.renderer.mapped_fence_texture_bytes()),"parts":self.gpu.as_ref().map_or(0,|g|g.renderer.mapped_fence_parts()),"street":self.render_models(),"detail":self.render_models()&&self.graphics_settings.ground().street_detail,"life_size":self.render_life_size(),"layers":layers,"nearest":nearest,"source_breakable_registry":self.options.rapier_r2&&self.options.source_atmosphere,"down":self.fallen_sections(),"rapier_barriers":"sectioned_source_IR"})
    }
}
