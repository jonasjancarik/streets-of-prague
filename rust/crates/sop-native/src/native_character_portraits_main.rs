//! App wiring for the Source picker's pictures (native_character_portraits,
//! sop_render::portraits). While the start screen holds: the renderer's
//! picture resources are prepared once, the heads (then the one in view) are
//! read from the Source public assets and decoded on workers funded from the
//! streaming cache's temporary CPU, uploaded on the render thread, and drawn
//! under the text panel. When the screen closes everything is released: jobs
//! in flight are cancelled by generation, held pictures and credit drop and
//! the renderer frees the atlas. No game state, input or clock is touched.
//!
//! Invoice (exact): GPU sop_render::portraits::GPU_BYTES = 6,362,496 B while
//! prepared, one set only (the large slot is rewritten in place; a replaced
//! renderer drops its set with it before this host prepares the next). CPU:
//! HEADS_CREDIT / LARGE_CREDIT per funded job from the streaming cache, held
//! by the worker and then by the decoded pictures until upload; a cancelled
//! job keeps its credit until its late result drops (status `invoice`).
//! Transient queue staging is at most MAX_FRAME_UPLOAD_BYTES per frame.
use crate::*;
use native_character_portraits::{Decoded, Request};
use sop_render::portraits::{self as pictures, Kind};

/// The CPU credit a job holds until its pictures are on the renderer.
pub(super) type Credit = Option<sop_world::streaming::TemporaryCpu>;

impl App {
    /// Per frame while the start screen holds (after the character step).
    pub(super) fn portraits_frame(&mut self) {
        if !self.character_supported() {
            return;
        }
        let Some(gpu) = self.gpu.as_mut() else {
            return;
        };
        // A replaced renderer took its pictures with it: start again.
        if self.start.portraits.prepared() && gpu.renderer.portraits_status().is_none() {
            self.start.portraits.release();
        }
        // Source builds the dialog (and loads its heads) when it first opens:
        // a start screen whose picker never opens allocates nothing.
        if self.start.portraits.wants_preparation() && self.start.screen.picker().is_some() {
            let result = gpu.renderer.prepare_portraits();
            if let Err(error) = &result {
                tracing::warn!(%error, "picker portraits unavailable; the picker stays text-only");
            }
            self.start
                .portraits
                .set_prepared(result.map_err(|e| format!("{e:#}")));
        }
        // At most the heads batch and one large decode per frame.
        for _ in 0..2 {
            let Some(request) = self.start.portraits.request(self.start.screen.picker()) else {
                break;
            };
            if !self.portraits_start(request) {
                break;
            }
        }
    }
    /// Fund and start one job; false if its credit was refused this frame.
    fn portraits_start(&mut self, request: Request) -> bool {
        let credit: Credit = match &self.streaming {
            Some(stream) => match stream.cache.reserve_temporary_cpu(request.job.credit()) {
                Some(credit) => Some(credit),
                None => {
                    self.start.portraits.defer(request);
                    return false;
                }
            },
            None => None,
        };
        // Funded: counted until its result (any generation) comes back.
        self.start.portraits.started(request);
        let assets = match assets::Assets::new(&self.options.assets) {
            Ok(assets) => assets,
            Err(error) => {
                let error = format!("portrait assets: {error:#}");
                self.start.portraits.decoded(Decoded {
                    generation: request.generation,
                    job: request.job,
                    images: request
                        .job
                        .paths()
                        .into_iter()
                        .map(|(n, ..)| (n, Err(error.clone())))
                        .collect(),
                    credit,
                });
                return true;
            }
        };
        let proxy = self.proxy.clone();
        self.runtime.spawn(async move {
            let mut images = Vec::new();
            for (n, path, kind) in request.job.paths() {
                let image = match assets.read_bounded(&path, kind.encoded_limit()).await {
                    Ok(bytes) => {
                        tokio::task::spawn_blocking(move || pictures::decode(kind, &bytes))
                            .await
                            .map_err(anyhow::Error::from)
                            .and_then(|decoded| decoded)
                    }
                    Err(error) => Err(error),
                };
                images.push((n, image.map_err(|e| format!("{path}: {e:#}"))));
            }
            let _ = proxy.send_event(Event::PortraitsDecoded(Box::new(Decoded {
                generation: request.generation,
                job: request.job,
                images,
                credit,
            })));
        });
        true
    }
    pub(super) fn portraits_decoded(&mut self, decoded: Decoded<Credit>) {
        self.start.portraits.decoded(decoded);
        if let Some(window) = &self.window {
            window.request_redraw();
        }
    }
    /// The start screen closed: cancel, drop and free everything.
    pub(super) fn portraits_release(&mut self) {
        self.start.portraits.release();
        self.start.portrait_quads = Vec::new();
        if let Some(gpu) = &mut self.gpu {
            gpu.renderer.release_portraits();
        }
    }
    pub(super) fn portraits_status(&self) -> serde_json::Value {
        let mut status = self.start.portraits.status(self.start.screen.picker());
        status["renderer"] = self
            .gpu
            .as_ref()
            .and_then(|gpu| gpu.renderer.portraits_status())
            .map(|s| serde_json::to_value(s).unwrap_or_default())
            .unwrap_or_default();
        status["quads"] = self.start.portrait_quads.len().into();
        // The pass that presents this window's frames, hence the one whose
        // renderer.drawn_* counter must advance while the picker shows.
        status["output"] = self
            .gpu
            .as_ref()
            .map(|gpu| {
                if gpu.source_target.is_some() {
                    "source"
                } else {
                    "hud"
                }
            })
            .into();
        status
    }
}

/// Render-frame step for the open start screen, after its text panel: upload
/// what has decoded and publish this frame's poster (empty when the picker is
/// closed). Borrows only the start-screen flow and the renderer.
pub(super) fn present(
    flow: &mut native_start_screen::Flow,
    renderer: &mut sop_render::Renderer,
    width: u32,
    height: u32,
) {
    if renderer.portraits_status().is_none() {
        flow.portraits.pointer_presented(false);
        return;
    }
    let picker = flow.screen.picker();
    flow.portraits
        .upload(picker.and_then(|p| p.shown()), |n, image| {
            match image.kind {
                Kind::Head => renderer.upload_portrait_head(n, image),
                Kind::Large => renderer.upload_portrait_large(n, image),
            }
        });
    let text = renderer
        .hud_status()
        .map_or((0, 0), |s| (s.columns, s.rows));
    match picker {
        Some(picker) => {
            flow.portraits
                .layout(picker, text, width, height, &mut flow.portrait_quads)
        }
        None => flow.portrait_quads.clear(),
    }
    let result=renderer.portrait_quads(&flow.portrait_quads,width,height);
    flow.portraits.pointer_presented(result.is_ok()&&picker.is_some());
    if let Err(error)=result {flow.portraits.note(format!("{error:#}"));}
}
