//! Narrow host wiring for optional render-only contact shade.
use crate::{App, Event, streaming::Streaming};
use sop_world::streaming::TemporaryCpu;
impl Streaming {
    pub fn start_foot_shade(
        &mut self,
        renderer: &sop_render::Renderer,
        runtime: &tokio::runtime::Runtime,
        proxy: &winit::event_loop::EventLoopProxy<Event>,
        other_jobs: usize,
        only: Option<sop_world::streaming::Ticket>,
    ) -> anyhow::Result<()> {
        if !renderer.foot_shade_ready() {
            return Ok(());
        }
        let busy = other_jobs + self.wires_pending();
        let work = match only {
            Some(ticket) => self.shades.work_for(&self.cache, busy, Some(ticket))?,
            None => self.shades.next_work(&self.cache, busy)?,
        };
        let Some(work) = work else {
            return Ok(());
        };
        let key = work.key();
        let proxy = proxy.clone();
        runtime.spawn(async move {
            let event = match tokio::task::spawn_blocking(move || work.run()).await {
                Ok(done) => Event::StreamFootShade(Box::new(done)),
                Err(e) => {
                    Event::StreamFootShadeFailed(key, format!("contact shade worker join: {e}"))
                }
            };
            let _ = proxy.send_event(event);
        });
        Ok(())
    }
    pub fn complete_foot_shade(
        &mut self,
        finished: crate::native_foot_shade::Finished<TemporaryCpu>,
    ) -> anyhow::Result<bool> {
        Ok(self.shades.complete(finished, &mut self.cache)?)
    }
    pub fn fail_foot_shade(&mut self, key: &crate::native_foot_shade::Key, error: String) -> bool {
        self.shades.worker_failed(key, error).is_ok()
    }
    /// Required pre-overwrite seam for future actual same-ticket ground upgrades.
    /// It must run while the old base/amount is still installed, after all
    /// candidate qualifications and before any payload/counter replacement.
    #[allow(
        dead_code,
        reason = "R1 source upgrade owner wires this pre-publication seam"
    )]
    pub fn before_foot_shade_source_replace(
        &mut self,
        old: &crate::native_foot_shade::OwnerStamp,
        mut renderer: Option<&mut sop_render::Renderer>,
    ) -> anyhow::Result<()> {
        self.shades.before_replace(old,&mut self.cache,renderer.as_deref_mut())?;
        let ticket=old.ticket();let p=self.cache.resident(ticket.tile).and_then(|r|r.payload.as_ref()).ok_or_else(||anyhow::anyhow!("old tram projection owner retired"))?;
        let stamp=crate::native_static_tram_jobs::OwnerStamp::new(ticket,p);
        let water_stamp=crate::native_water_jobs::OwnerStamp::new(ticket,p);
        self.tram_rails.before_replace(&stamp,&mut self.cache,renderer.as_deref_mut())?;self.tram_bed.before_replace(&stamp,&mut self.cache,renderer.as_deref_mut())?;self.water.before_replace(&water_stamp,&mut self.cache,renderer)?;Ok(())
    }
    pub fn foot_shade_status(&self) -> serde_json::Value {
        let mut status = self.shades.status();
        status["cache_global_cpu_inclusive"] = serde_json::json!(self.cache.counts().cpu_bytes);
        status["resident_accounting"]=serde_json::json!(self.cache.residents().filter_map(|r|r.payload.as_ref().filter(|p|p.facades.is_some()).map(|p|serde_json::json!({"ticket":r.ticket,"base_cpu_bytes":p.cpu_budget_bytes,"cache_cpu_inclusive":r.cpu_bytes}))).collect::<Vec<_>>());
        status
    }
}
impl App {
    pub(super) fn foot_shade_status(&self) -> serde_json::Value {
        serde_json::json!({"requested":(self.options.facade_cache.is_some()||self.options.stream)&&self.options.source_atmosphere,"ready":self.gpu.as_ref().is_some_and(|g|g.renderer.foot_shade_ready()),"gpu_error":self.gpu.as_ref().and_then(|g|g.foot_shade_error.as_deref()),"cpu":self.streaming.as_ref().map(Streaming::foot_shade_status),"gpu_bytes":self.gpu.as_ref().map_or(0,|g|g.renderer.retained_foot_shade_gpu_bytes()),"renderer_cpu_bytes":self.gpu.as_ref().map_or(0,|g|g.renderer.retained_foot_shade_cpu_bytes()),"gpu_tiles":self.gpu.as_ref().map_or(0,|g|g.renderer.foot_shade_tiles())})
    }
}
