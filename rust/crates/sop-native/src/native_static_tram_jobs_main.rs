//! One bounded projection worker at a time, using existing resident ground owners.
use crate::{Event, streaming::Streaming};
use sop_world::{static_tram::Kind, streaming::TemporaryCpu};
impl Streaming {
    pub fn static_tram_picture_ready(
        &self,
        ticket: sop_world::streaming::Ticket,
        p: &sop_world::tile_job::PreparedTile,
        renderer: Option<&sop_render::Renderer>,
    ) -> bool {
        let Some(bank) = p.static_tram.as_ref().ok().and_then(|b| b.as_deref()) else {
            return false;
        };
        renderer.is_some_and(|r| r.static_tram_ready() && r.static_tram_page_ready(ticket))
            && [Kind::Rail, Kind::Trambed].into_iter().all(|kind| {
                !bank
                    .parts
                    .iter()
                    .any(|b| b.level == 0 && b.kind == kind && !b.indices.is_empty())
                    || match kind {
                        Kind::Rail => self.tram_rails.uploaded_for(ticket),
                        Kind::Trambed => self.tram_bed.uploaded_for(ticket),
                        _ => false,
                    }
            })
    }
    pub fn start_static_tram_jobs(
        &mut self,
        renderer: &sop_render::Renderer,
        runtime: &tokio::runtime::Runtime,
        proxy: &winit::event_loop::EventLoopProxy<Event>,
        other_jobs: usize,
        way: [[f64; 2]; 2],
        reach: f64,
    ) -> anyhow::Result<()> {
        if !renderer.static_tram_ready()
            || self.tram_rails.pending_jobs() + self.tram_bed.pending_jobs() != 0
        {
            return Ok(());
        }
        let other = other_jobs + self.wires_pending() + self.shades.pending_jobs()+self.water.pending_jobs();
        if other != 0 || self.cache.counts().pending_jobs >= self.cache.job_limit() {
            return Ok(());
        }
        // Rails and their bed share one turn, so compare them with each other.
        let rails = self.tram_rails.next_on_way(&self.cache, way, reach);
        let bed = self.tram_bed.next_on_way(&self.cache, way, reach);
        let (bank, ticket) = match (rails, bed) {
            (Some((r, _)), Some((b, ticket))) if (b.0, b.1) < (r.0, r.1) => (&mut self.tram_bed, ticket),
            (Some((_, ticket)), _) => (&mut self.tram_rails, ticket),
            (None, Some((_, ticket))) => (&mut self.tram_bed, ticket),
            (None, None) => return Ok(()),
        };
        let mut work = bank.next_work_for(&self.cache, other, Some(ticket))?;
        // Memory may refuse these tracks and still have room for lighter ones.
        if work.is_none() && self.cache.counts().pending_jobs == 0 {
            for bank in [&mut self.tram_rails, &mut self.tram_bed] {
                if work.is_none() { work = bank.next_work_for(&self.cache, other, None)?; }
            }
        }
        let Some(work) = work else { return Ok(()) };
        let key = work.key();
        let proxy = proxy.clone();
        runtime.spawn(async move {
            let event = match tokio::task::spawn_blocking(move || work.run()).await {
                Ok(done) => Event::StreamStaticTram(Box::new(done)),
                Err(e) => {
                    Event::StreamStaticTramFailed(key, format!("tram projection worker join: {e}"))
                }
            };
            let _ = proxy.send_event(event);
        });
        Ok(())
    }
    pub fn complete_static_tram(
        &mut self,
        done: crate::native_static_tram_jobs::Finished<TemporaryCpu>,
    ) -> anyhow::Result<bool> {
        let ticket = done.ticket();
        Ok(match done.kind() {
            Kind::Rail => self.tram_rails.complete(
                done,
                &mut self.cache,
                self.tram_bed.charged_for(ticket),
            )?,
            Kind::Trambed => self.tram_bed.complete(
                done,
                &mut self.cache,
                self.tram_rails.charged_for(ticket),
            )?,
            _ => anyhow::bail!("tram projection kind"),
        })
    }
    pub fn fail_static_tram(
        &mut self,
        key: &crate::native_static_tram_jobs::Key,
        error: String,
    ) -> bool {
        match key.kind() {
            Kind::Rail => self.tram_rails.worker_failed(key, error, &self.cache).is_ok(),
            Kind::Trambed => self.tram_bed.worker_failed(key, error, &self.cache).is_ok(),
            _ => false,
        }
    }
    pub fn static_tram_projection_status(&self) -> serde_json::Value {
        serde_json::json!({"tile_budgets":self.tram_rails.tile_budgets(&self.tram_bed),"rails":self.tram_rails.status(),"trambed":self.tram_bed.status(),"ground_support_ir_changed":false,"source_aux_separate_from_R1_packet":true,"cache_limit_unchanged":true,"coordinators_reserved_bytes":crate::native_static_tram_jobs::COORDINATORS_CPU_BYTES})
    }
}
