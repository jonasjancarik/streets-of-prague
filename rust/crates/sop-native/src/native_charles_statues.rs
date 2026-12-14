//! Charles Bridge fixtures: same-map tile witnesses and a lazy, atomic bronze swap.
use crate::{App, Event};
use anyhow::{Context, Result};
use sop_world::{
    MapIndex,
    models::charles_statues::{self, Bronze, Prepared, Templates},
    streaming::TemporaryCpu,
};
use std::sync::{Arc, Weak};
pub(crate) struct Completed {
    serial: u64,
    epoch: u32,
    map: Weak<MapIndex>,
    result: Result<(Arc<Bronze>, TemporaryCpu), String>,
}
#[derive(Default)]
pub(crate) struct State {
    map: Weak<MapIndex>,
    frame: Option<sop_world::models::charles_arches::Frame>,
    templates: Option<Templates>,
    template_credit: Option<TemporaryCpu>,
    source: Option<Arc<Prepared>>,
    source_credit: Option<TemporaryCpu>,
    bronze: Option<Arc<Bronze>>,
    bronze_credit: Option<TemporaryCpu>,
    pending: Option<u64>,
    serial: u64,
    close: bool,
    retry: f64,
    pub error: Option<String>,
}
const _: () = assert!(std::mem::size_of::<State>() <= 4096);
impl App {
    pub(super) fn prepare_charles_statues(&mut self) -> Result<()> {
        if !self.options.source_atmosphere || !self.options.stream {
            return Ok(());
        }
        let (Some(stream), Some(gpu), Some(camera)) =
            (&mut self.streaming, &mut self.gpu, self.camera)
        else {
            return Ok(());
        };
        let index = stream.index().clone();
        let now = self.launched.elapsed().as_secs_f64();
        if !self.charles_statues.map.ptr_eq(&Arc::downgrade(&index))
            || self
                .charles_statues
                .template_credit
                .as_ref()
                .is_some_and(|p| !stream.cache.owns_temporary_cpu(p))
        {
            gpu.renderer.retire_charles_statues();
            let serial = self
                .charles_statues
                .serial
                .checked_add(1)
                .context("statue serial exhausted")?;
            self.charles_statues = State {
                map: Arc::downgrade(&index),
                frame: sop_world::models::charles_arches::Frame::from_map(&index)?,
                serial,
                ..Default::default()
            };
        }
        let Some(frame) = self.charles_statues.frame else {
            return Ok(());
        };
        if gpu.renderer.native_setts_ready() && gpu.renderer.static_tram_ready() {
            gpu.bridge_programs.poll(&gpu.renderer, &stream.cache, &self.runtime)?;
        }
        if self.charles_statues.templates.is_none() {
            if !stream.cache.residents().any(|r| {
                r.payload.as_ref().is_some_and(|p| {
                    let b = p.world.bounds;
                    let a = frame.bounds;
                    b[0] < a[2] && b[1] < a[3] && b[2] > a[0] && b[3] > a[1]
                })
            }) {
                return Ok(());
            }
            let Some(mut credit) = stream
                .cache
                .reserve_temporary_cpu(charles_statues::PREPARATION_BYTES)
            else {
                return Ok(());
            };
            let Some(templates) = Templates::prepare(&index)? else {
                return Ok(());
            };
            credit.shrink_to(templates.retained_bytes())?;
            self.charles_statues.templates = Some(templates);
            self.charles_statues.template_credit = Some(credit);
        }
        let templates = self.charles_statues.templates.as_ref().unwrap();
        let mut worlds = Vec::new();
        worlds.try_reserve_exact(stream.cache.tile_limit())?;
        for resident in stream.cache.residents() {
            if let Some(tile) = resident.payload.as_ref()
                && templates.relevant(tile.world.bounds)
                && tile.world.charles_statue_grids_ready()
            {
                worlds.push((resident.ticket, tile.world.clone()));
            }
        }
        let changed = self.charles_statues.source.as_ref().is_none_or(|s| {
            s.witnesses.len() != worlds.len()
                || s.witnesses.iter().zip(&worlds).any(|(old, (ticket, w))| {
                    old.ticket != *ticket || !old.world.ptr_eq(&Arc::downgrade(w))
                })
                || s.bronze.is_some() != self.charles_statues.bronze.is_some()
        });
        if changed {
            let Some(mut credit) = stream
                .cache
                .reserve_temporary_cpu(charles_statues::PREPARATION_BYTES)
            else {
                return Ok(());
            };
            let source = Arc::new(Prepared::bind(
                templates,
                &index,
                &worlds,
                self.charles_statues.bronze.as_ref(),
            )?);
            credit.shrink_to(source.retained_bytes() + 2 * std::mem::size_of::<usize>())?;
            // Publish GPU then replace CPU/credit synchronously. The old CPU remains alive
            // and charged while its installed Ready is checked and the new upload completes.
            let Some(_upload) = stream
                .cache
                .reserve_temporary_cpu(sop_render::charles_statues::PREPARATION_CPU_BYTES)
            else {
                return Ok(());
            };
            if !source.groups.is_empty() {
                let ready = self
                    .runtime
                    .block_on(gpu.renderer.prepare_charles_statues_upload(&source, gpu.bridge_programs.demand(&gpu.renderer, &stream.cache)?,
                    sop_render::charles_programs::UploadCredit::reserve(&stream.cache, sop_render::charles_statues::GPU_ALLOWANCE_BYTES)))?;
                gpu.renderer.install_charles_statues(ready, &source)?;
            } else {
                gpu.renderer.retire_charles_statues();
            }
            self.charles_statues.error = None;
            self.charles_statues.source = Some(source);
            self.charles_statues.source_credit = Some(credit);
        } else if let Some(source) = self.charles_statues.source.as_ref()
            && !source.groups.is_empty()
            && !gpu.renderer.charles_statues_ready(source)
        {
            let Some(_upload) = stream
                .cache
                .reserve_temporary_cpu(sop_render::charles_statues::PREPARATION_CPU_BYTES)
            else {
                return Ok(());
            };
            let ready = self
                .runtime
                .block_on(gpu.renderer.prepare_charles_statues_upload(source, gpu.bridge_programs.demand(&gpu.renderer, &stream.cache)?,
                    sop_render::charles_programs::UploadCredit::reserve(&stream.cache, sop_render::charles_statues::GPU_ALLOWANCE_BYTES)))?;
            gpu.renderer.install_charles_statues(ready, source)?;
            self.charles_statues.error = None;
        }
        let root = self.charles_statues.source.as_ref().and_then(|s| s.nepomuk);
        let street = self
            .photo
            .picture()
            .map_or(self.game.view != sop_core::play::View::Overhead, |p| {
                p.detail()
            });
        self.charles_statues.close = root.is_some_and(|p| {
            let reach = if self.charles_statues.close { 90. } else { 75. };
            street
                && (p[0] - camera.eye[0]).powi(2) + (p[2] - camera.eye[2]).powi(2) < reach * reach
        });
        if self.charles_statues.close
            && self.charles_statues.bronze.is_none()
            && self.charles_statues.pending.is_none()
            && now >= self.charles_statues.retry
        {
            let Some(credit) = stream.cache.reserve_temporary_cpu(
                charles_statues::PREPARATION_BYTES
                    + 2 * charles_statues::BRONZE_MAX_BYTES
                    + index.retained_bytes()?
                    + 16,
            ) else {
                return Ok(());
            };
            self.charles_statues.serial = self
                .charles_statues
                .serial
                .checked_add(1)
                .context("Nepomuk serial exhausted")?;
            let serial = self.charles_statues.serial;
            self.charles_statues.pending = Some(serial);
            let epoch = self.scene_epoch;
            let map = Arc::downgrade(&index);
            let path = self.options.assets.clone();
            let proxy = self.proxy.clone();
            let handle = self.runtime.handle().clone();
            self.runtime.spawn_blocking(move || {
                let result = (|| -> Result<_> {
                    let mut credit = credit;
                    let assets = crate::assets::Assets::new(&path)?;
                    let bytes = handle.block_on(assets.read_bounded(
                        charles_statues::BRONZE_FILE,
                        charles_statues::BRONZE_MAX_BYTES,
                    ))?;
                    let bronze = Arc::new(Bronze::prepare(&bytes)?);
                    drop(bytes);
                    drop(assets);
                    drop(index);
                    credit.shrink_to(bronze.retained_bytes() + 16)?;
                    Ok((bronze, credit))
                })()
                .map_err(|e| format!("{e:#}"));
                let _ = proxy.send_event(Event::CharlesStatuesReady(Completed {
                    serial,
                    epoch,
                    map,
                    result,
                }));
            });
        }
        Ok(())
    }
    pub(super) fn complete_charles_statues(&mut self, done: Completed) {
        if self.charles_statues.pending != Some(done.serial) {
            return;
        }
        self.charles_statues.pending = None;
        let Some(stream) = &self.streaming else {
            return;
        };
        if done.epoch != self.scene_epoch || !done.map.ptr_eq(&Arc::downgrade(stream.index())) {
            return;
        }
        match done.result {
            Ok((b, c)) if stream.cache.owns_temporary_cpu(&c) => {
                self.charles_statues.bronze = Some(b);
                self.charles_statues.bronze_credit = Some(c);
                self.charles_statues.error = None;
            }
            Ok(_) => {}
            Err(e) => {
                self.charles_statues.error = Some(e);
                self.charles_statues.retry = self.launched.elapsed().as_secs_f64() + 60.;
            }
        }
    }
    pub(super) fn charles_statues_packet(
        &self,
        packet: sop_render::source_scene::SourceFramePacket,
    ) -> Result<sop_render::source_scene::SourceFramePacket> {
        let Some((source, stream, gpu)) = self
            .charles_statues
            .source
            .as_ref()
            .zip(self.streaming.as_ref())
            .zip(self.gpu.as_ref())
            .map(|((a, b), c)| (a, b, c))
        else {
            return Ok(packet);
        };
        if !source.owns(stream.index()) || !gpu.renderer.charles_statues_ready(source) {
            return Ok(packet);
        }
        let mask = source.groups.iter().enumerate().fold(0u64, |mask, (i, g)| {
            let w = &source.witnesses[g.witness];
            let current = stream.cache.resident(w.ticket.tile).is_some_and(|r| {
                r.ticket == w.ticket
                    && r.payload
                        .as_ref()
                        .is_some_and(|p| w.world.ptr_eq(&Arc::downgrade(&p.world)))
            });
            mask | if current { 1u64 << i } else { 0 }
        });
        Ok(
            packet
                .with_charles_statues(mask, self.charles_statues.close && source.bronze.is_some()),
        )
    }
    pub(super) fn charles_statues_status(&self) -> serde_json::Value {
        serde_json::json!({"templates":self.charles_statues.templates.is_some(),"statue_count":self.charles_statues.templates.as_ref().map(|t|t.statue_count()),"template_vertices":self.charles_statues.templates.as_ref().map(|t|t.template_vertices()),"loading":self.charles_statues.pending.is_some(),"bronze_ready":self.charles_statues.bronze.is_some(),"close":self.charles_statues.close,"error":self.charles_statues.error,"groups":self.charles_statues.source.as_ref().map(|s|s.groups.len()),"nepomuk":self.charles_statues.source.as_ref().and_then(|s|s.nepomuk),"cpu_bytes":self.charles_statues.template_credit.as_ref().map_or(0,|p|p.bytes())+self.charles_statues.source_credit.as_ref().map_or(0,|p|p.bytes())+self.charles_statues.bronze_credit.as_ref().map_or(0,|p|p.bytes()),"render":self.gpu.as_ref().and_then(|g|g.renderer.charles_statues_status())})
    }
}
