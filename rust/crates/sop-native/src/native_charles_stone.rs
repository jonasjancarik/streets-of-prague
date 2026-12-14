//! Source bridgeStoneMap bounded read and same-cache retained CPU/GPU lifetime.
use crate::{App, Event};
use anyhow::{Context, Result};
use sop_world::{
    bridge_stone::{self, Skin},
    streaming::TemporaryCpu,
};
use std::sync::Arc;
pub(crate) struct Completed {
    serial: u64,
    epoch: u32,
    result: Result<(Arc<Skin>, TemporaryCpu), String>,
}
#[derive(Default)]
pub(crate) struct State {
    source: Option<Arc<Skin>>,
    credit: Option<TemporaryCpu>,
    serial: u64,
    pending: Option<u64>,
    retry: f64,
    pub error: Option<String>,
}
const _: () = assert!(std::mem::size_of::<State>() < 4096);
impl App {
    pub(super) fn prepare_charles_stone(&mut self) -> Result<()> {
        if !self.options.source_atmosphere || !self.options.stream {
            return Ok(());
        }
        let (Some(stream), Some(gpu)) = (&mut self.streaming, &mut self.gpu) else {
            return Ok(());
        };
        let now = self.launched.elapsed().as_secs_f64();
        if self
            .charles_stone
            .credit
            .as_ref()
            .is_some_and(|p| !stream.cache.owns_temporary_cpu(p))
        {
            gpu.renderer.retire_charles_stone();
            self.charles_stone.source = None;
            self.charles_stone.credit = None;
            self.charles_stone.pending = None;
            self.charles_stone.serial = self
                .charles_stone
                .serial
                .checked_add(1)
                .context("stone serial exhausted")?;
            self.charles_stone.retry = 0.;
            self.charles_stone.error = None;
        }
        if self.charles_stone.source.is_none() {
            if self.charles_stone.pending.is_some() || now < self.charles_stone.retry {
                return Ok(());
            }
            let wanted = stream
                .cache
                .residents()
                .filter_map(|r| r.payload.as_ref())
                .any(|p| {
                    p.chunks
                        .iter()
                        .any(|c| c.material == sop_world::MaterialFamily::CharlesStone)
                });
            if !wanted {
                return Ok(());
            }
            let Some(credit) = stream
                .cache
                .reserve_temporary_cpu(2 * bridge_stone::SKIN_MAX_BYTES + 65536)
            else {
                return Ok(());
            };
            self.charles_stone.serial = self
                .charles_stone
                .serial
                .checked_add(1)
                .context("stone serial exhausted")?;
            let serial = self.charles_stone.serial;
            self.charles_stone.pending = Some(serial);
            let epoch = self.scene_epoch;
            let path = self.options.assets.clone();
            let proxy = self.proxy.clone();
            let handle = self.runtime.handle().clone();
            self.runtime.spawn_blocking(move || {
                let result = (|| -> Result<_> {
                    let mut credit = credit;
                    let assets = crate::assets::Assets::new(&path)?;
                    let bytes = handle.block_on(
                        assets.read_bounded(bridge_stone::SKIN_FILE, bridge_stone::SKIN_MAX_BYTES),
                    )?;
                    let source = Arc::new(Skin::prepare(bytes)?);
                    drop(assets);
                    credit.shrink_to(source.retained_bytes() + 16)?;
                    Ok((source, credit))
                })()
                .map_err(|e| format!("{e:#}"));
                let _ = proxy.send_event(Event::CharlesStoneReady(Completed {
                    serial,
                    epoch,
                    result,
                }));
            });
            return Ok(());
        }
        let source = self.charles_stone.source.as_ref().unwrap();
        if gpu.renderer.charles_stone_ready(source) {
            return Ok(());
        }
        if now < self.charles_stone.retry
            || (!gpu.renderer.native_asphalt_ready()
                || !gpu.renderer.native_setts_ready()
                || !gpu.renderer.static_tram_ready())
        {
            return Ok(());
        }
        let Some(_upload) = stream
            .cache
            .reserve_temporary_cpu(sop_render::charles_stone::PREPARATION_BYTES)
        else {
            return Ok(());
        };
        match self.runtime.block_on(async {
            let ready = gpu.renderer.prepare_charles_stone_upload(source, gpu.bridge_programs.demand(&gpu.renderer, &stream.cache)?,
                    sop_render::charles_programs::UploadCredit::reserve(&stream.cache, sop_render::charles_stone::GPU_ALLOWANCE_BYTES)).await?;
            gpu.renderer.install_charles_stone(ready, source)
        }) {
            Ok(()) => {
                self.charles_stone.error = None;
                self.charles_stone.retry = 0.;
            }
            Err(e) => {
                self.charles_stone.error = Some(format!("{e:#}"));
                self.charles_stone.retry = now + 60.;
            }
        }
        Ok(())
    }
    pub(super) fn complete_charles_stone(&mut self, done: Completed) {
        if self.charles_stone.pending != Some(done.serial) {
            return;
        }
        self.charles_stone.pending = None;
        let Some(stream) = &self.streaming else {
            return;
        };
        if done.epoch != self.scene_epoch {
            return;
        }
        match done.result {
            Ok((s, p)) if stream.cache.owns_temporary_cpu(&p) => {
                self.charles_stone.source = Some(s);
                self.charles_stone.credit = Some(p);
                self.charles_stone.error = None;
            }
            Ok(_) => {}
            Err(e) => {
                self.charles_stone.error = Some(e);
                self.charles_stone.retry = self.launched.elapsed().as_secs_f64() + 60.;
            }
        }
    }
    pub(super) fn charles_stone_packet(
        &self,
        packet: sop_render::source_scene::SourceFramePacket,
    ) -> Result<sop_render::source_scene::SourceFramePacket> {
        if self
            .charles_stone
            .source
            .as_ref()
            .zip(self.gpu.as_ref())
            .is_some_and(|(s, g)| g.renderer.charles_stone_ready(s))
        {
            packet.with_charles_stone(self.render_detail())
        } else {
            Ok(packet)
        }
    }
    pub(super) fn charles_stone_status(&self) -> serde_json::Value {
        serde_json::json!({"source_ready":self.charles_stone.source.is_some(),"loading":self.charles_stone.pending.is_some(),"error":self.charles_stone.error,"source_sha256":bridge_stone::SKIN_SHA,"cpu_bytes":self.charles_stone.credit.as_ref().map(|p|p.bytes()),"render":self.gpu.as_ref().and_then(|g|g.renderer.charles_stone_status())})
    }
}
