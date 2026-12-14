//! Source BridgeArches lazy loading; CPU/cache and GPU owners survive recovery.
use crate::{App, Event};
use anyhow::{Context, Result};
use sop_world::{
    MapIndex,
    models::charles_arches::{self, Frame, Prepared},
    streaming::TemporaryCpu,
};
use std::sync::{Arc, Weak};
pub(crate) struct Completed {
    serial: u64,
    epoch: u32,
    map: Weak<MapIndex>,
    result: Result<(Arc<Prepared>, TemporaryCpu), String>,
}
#[derive(Default)]
pub(crate) struct State {
    source: Option<Arc<Prepared>>,
    credit: Option<TemporaryCpu>,
    pending: Option<u64>,
    serial: u64,
    frame: Option<(Weak<MapIndex>, Option<Frame>)>,
    attempt: Option<sop_render::RendererOwner>,
    pub error: Option<String>,
    retry: f64,
}
impl App {
    pub(super) fn prepare_charles_arches(&mut self) -> Result<()> {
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
        if self
            .charles_arches
            .source
            .as_ref()
            .is_some_and(|s| !s.owns(&index))
            || self
                .charles_arches
                .credit
                .as_ref()
                .is_some_and(|p| !stream.cache.owns_temporary_cpu(p))
        {
            gpu.renderer.retire_charles_arches();
            self.charles_arches.source = None;
            self.charles_arches.credit = None;
            self.charles_arches.attempt = None;
        }
        if self
            .charles_arches
            .frame
            .as_ref()
            .is_none_or(|(map, _)| !map.ptr_eq(&Arc::downgrade(&index)))
        {
            // A genuinely new map gets a new lazy loader, not the retired
            // map's retry timer or pending publication. Its old worker still
            // owns its real escaping credit until that result is discarded.
            gpu.renderer.retire_charles_arches();
            self.charles_arches.source=None;self.charles_arches.credit=None;
            self.charles_arches.pending=None;self.charles_arches.attempt=None;
            self.charles_arches.error=None;self.charles_arches.retry=0.;
            self.charles_arches.frame = Some((Arc::downgrade(&index), Frame::from_map(&index)?));
        }
        let Some(frame) = self.charles_arches.frame.as_ref().and_then(|(_, f)| *f) else {
            return Ok(());
        };
        let wanted = frame.wanted(
            self.photo
                .picture()
                .map_or(self.game.view != sop_core::play::View::Overhead, |p| {
                    p.detail()
                }),
            camera.eye,
        );
        if !wanted {
            return Ok(());
        }
        if self.charles_arches.source.is_none() {
            if self.charles_arches.pending.is_some() || now < self.charles_arches.retry {
                return Ok(());
            }
            let Some(permit) = stream.cache.reserve_temporary_cpu(
                charles_arches::PREPARATION_BYTES
                    + 2 * charles_arches::MAX_ENCODED
                    + index.retained_bytes()?
                    + 2 * std::mem::size_of::<usize>(),
            ) else {
                return Ok(());
            };
            self.charles_arches.serial = self
                .charles_arches
                .serial
                .checked_add(1)
                .context("Charles asset serial exhausted")?;
            let serial = self.charles_arches.serial;
            self.charles_arches.pending = Some(serial);
            let epoch = self.scene_epoch;
            let map = Arc::downgrade(&index);
            let path = self.options.assets.clone();
            let proxy = self.proxy.clone();
            let handle = self.runtime.handle().clone();
            self.runtime.spawn_blocking(move || {
                let result = (|| -> Result<_> {
                    let mut permit = permit;
                    let assets = crate::assets::Assets::new(&path)?;
                    let bytes = handle.block_on(
                        assets.read_bounded(charles_arches::FILE, charles_arches::MAX_ENCODED),
                    )?;
                    let prepared = Arc::new(Prepared::prepare(&index, &bytes)?);
                    drop(bytes);
                    drop(assets);
                    drop(index);
                    permit
                        .shrink_to(prepared.retained_bytes() + 2 * std::mem::size_of::<usize>())?;
                    Ok((prepared, permit))
                })()
                .map_err(|e| format!("{e:#}"));
                let _ = proxy.send_event(Event::CharlesArchesReady(Completed {
                    serial,
                    epoch,
                    map,
                    result,
                }));
            });
            return Ok(());
        }
        let source = self.charles_arches.source.as_ref().unwrap();
        if gpu.renderer.charles_arches_ready(source) {
            self.charles_arches.error = None;
            return Ok(());
        }
        let same_attempt = self
            .charles_arches
            .attempt
            .as_ref()
            .is_some_and(|a| a.current(&gpu.renderer));
        if same_attempt && now < self.charles_arches.retry {
            return Ok(());
        }
        let Some(_preparation) = stream
            .cache
            .reserve_temporary_cpu(sop_render::charles_arches::PREPARATION_CPU_BYTES)
        else {
            return Ok(());
        };
        self.charles_arches.attempt = Some(gpu.renderer.owner_stamp());
        let result = self.runtime.block_on(async {
            let prepared = gpu.renderer.prepare_charles_arches_upload(source,
                sop_render::charles_programs::UploadCredit::reserve(
                    &stream.cache, sop_render::charles_arches::GPU_ALLOWANCE_BYTES),
            ).await?;
            gpu.renderer.install_charles_arches(prepared, source)
        });
        if let Err(e) = result {
            self.charles_arches.error = Some(format!("{e:#}"));
            self.charles_arches.retry = now + 60.;
        } else {
            self.charles_arches.error = None;
            self.charles_arches.retry = 0.;
        }
        Ok(())
    }
    pub(super) fn complete_charles_arches(&mut self, completed: Completed) {
        if self.charles_arches.pending != Some(completed.serial) {
            return;
        }
        self.charles_arches.pending = None;
        let Some(stream) = &self.streaming else {
            return;
        };
        if completed.epoch != self.scene_epoch
            || completed
                .map
                .upgrade()
                .is_none_or(|m| !Arc::ptr_eq(&m, stream.index()))
        {
            return;
        }
        match completed.result {
            Ok((source, permit))
                if source.owns(stream.index()) && stream.cache.owns_temporary_cpu(&permit) =>
            {
                self.charles_arches.source = Some(source);
                self.charles_arches.credit = Some(permit);
                self.charles_arches.error = None;
            }
            Ok(_) => {}
            Err(e) => {
                self.charles_arches.error = Some(e);
                self.charles_arches.retry = self.launched.elapsed().as_secs_f64() + 60.;
            }
        }
    }
    pub(super) fn charles_arches_packet(
        &self,
        packet: sop_render::source_scene::SourceFramePacket,
    ) -> Result<sop_render::source_scene::SourceFramePacket> {
        let visible = self
            .charles_arches
            .source
            .as_ref()
            .zip(self.streaming.as_ref())
            .zip(self.gpu.as_ref())
            .zip(self.camera)
            .is_some_and(|(((s, stream), gpu), camera)| {
                s.owns(stream.index())
                    && gpu.renderer.charles_arches_ready(s)
                    && s.frame.wanted(self.render_detail(), camera.eye)
            });
        Ok(packet.with_charles_arches(visible))
    }
    pub(super) fn charles_arches_status(&self) -> serde_json::Value {
        serde_json::json!({"source_ready":self.charles_arches.source.is_some(),"current_owner":self.charles_arches.source.as_ref().zip(self.streaming.as_ref()).is_some_and(|(source,stream)|source.owns(stream.index())),"loading":self.charles_arches.pending.is_some(),"error":self.charles_arches.error,"source_sha256":charles_arches::SOURCE_SHA256,"cpu_bytes":self.charles_arches.credit.as_ref().map(|p|p.bytes()),"frame":self.charles_arches.source.as_ref().map(|s|s.frame),"render":self.gpu.as_ref().and_then(|g|g.renderer.charles_arches_status())})
    }
}
