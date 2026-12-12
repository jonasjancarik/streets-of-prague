//! One accepted Source street distance; candidate pages use the existing Cache.
use crate::{App, native_audio_preferences::Persistence};
use anyhow::{Context, Result, ensure};
use sop_app::{
    persistence::graphics::{Effective, VIEW_DISTANCE_CHIPS, view_distance_chip},
    settings::{Page, Row},
};
use sop_world::streaming::StreetView;
#[derive(Clone, Copy)]
struct Request {
    inputs: Effective,
    chip: u8,
    epoch: u32,
}
#[derive(Default)]
pub(crate) struct State {
    request: Option<Request>,
}
pub(crate) const CPU_BYTES: usize = std::mem::size_of::<State>()
    + 2 * std::mem::size_of::<Option<StreetView>>()
    + std::mem::size_of::<Option<Request>>()
    + 2 * (std::mem::size_of::<Option<u8>>() + std::mem::size_of::<bool>());
impl State {
    pub(crate) fn pending(&self) -> bool {
        self.request.is_some()
    }
}
impl App {
    pub(super) fn source_overhead_load(&self)->Result<Option<f64>>{
        Ok(self.source_overhead_history()?.map(|top| top.view_radius + 220.))
    }
    pub(super) fn source_overhead_history(&self)->Result<Option<sop_render::OverheadHistory>>{
        if !self.options.rapier_r2||!self.options.source_atmosphere||self.game.view!=sop_core::play::View::Overhead
            ||self.photo.active()||self.menu_loading||self.menu_candidate.is_some()||self.pending_restore.is_some()||self.cold_startup.is_some(){return Ok(None);}
        let (Some(camera),Some(gpu),Some(stream))=(self.camera,&self.gpu,&self.streaming)else{return Ok(None);};
        // This transaction qualifies the ordinary accepted overhead frame.
        // Passenger/aircraft/blended cameras retain their existing images.
        if camera.up!=[0.,0.,-1.]||(camera.eye[0]-camera.target[0]).abs()>1e-6
            ||(camera.eye[2]-camera.target[2]-0.001).abs()>1e-6
            ||(camera.eye[1]-camera.target[1]-self.overhead_zoom.height()).abs()>1e-6{return Ok(None);}
        if self.scene_stop.picture_held(self.scene_epoch,self.city_ids.as_ref(),Some(stream.index()))?{return Ok(None);}
        let aspect=f64::from(gpu.config.width.max(1))/f64::from(gpu.config.height.max(1));
        Ok(Some(sop_render::OverheadHistory {
            eye: [camera.eye[0], -camera.eye[2]],
            origin: stream.index().origin,
            tile: stream.index().tile,
            view_radius: self.overhead_zoom.offscreen_radius(camera.fov,aspect)?,
        }))
    }
    pub(crate) fn street_view_descriptor(&self, distance: f64) -> Result<Option<StreetView>> {
        if !self.options.stream
            || !self.options.source_atmosphere
            || self.game.view == sop_core::play::View::Overhead
            || self.photo.active()
        {
            return Ok(None);
        }
        let (Some(stream), Some(gpu), Some(camera)) = (&self.streaming, &self.gpu, self.camera)
        else {
            return Ok(None);
        };
        let chip = view_distance_chip(distance)
            .context("unsupported Source street distance kept opaque")?;
        let index = stream.index();
        Ok(Some(StreetView::new(
            [camera.eye[0], -camera.eye[2]],
            [
                camera.target[0] - camera.eye[0],
                camera.eye[2] - camera.target[2],
            ],
            camera.fov,
            f64::from(gpu.config.width.max(1)) / f64::from(gpu.config.height.max(1)),
            VIEW_DISTANCE_CHIPS[usize::from(chip)],
            index.tile,
            index.origin,
        )?))
    }
    pub(super) fn street_distance_available(&self) -> bool {
        self.options.stream
            && self.options.source_atmosphere
            && self.game.paused
            && !self.initializing
            && !self.suspended
            && !self.menu_loading
            && self.menu_candidate.is_none()
            && self.pending_restore.is_none()
            && self.cold_startup.is_none()
            && self.settings_view_available()
            && self
                .street_view_descriptor(self.graphics_settings.inputs().view)
                .ok()
                .flatten()
                .is_some()
    }
    pub(super) fn graphics_street_distance(&mut self, chip: u8) -> Option<Persistence> {
        let request = (|| -> Result<Request> {
            ensure!(
                self.street_distance_available(),
                "ready Source street camera/stream unavailable"
            );
            let inputs = self
                .audio_preferences
                .graphics()
                .with_view_distance(chip)
                .map_err(anyhow::Error::msg)?
                .effective()
                .map_err(anyhow::Error::msg)?;
            let old = *self.graphics_settings.inputs();
            let mut compared = inputs;
            compared.tier = old.tier;
            compared.view = old.view;
            ensure!(
                compared == old,
                "stored Custom requires other unprepared consumers; accepted view kept"
            );
            Ok(Request {
                inputs,
                chip,
                epoch: self.scene_epoch,
            })
        })();
        match request {
            Ok(request) => {
                self.view_distance.request = Some(request);
                self.graphics_settings.preparing();
                self.sync_view_distance();
            }
            Err(error) => self.graphics_settings.refuse(Row::StreetDistance, &error),
        }
        None // Source write occurs only at actual complete cone publication.
    }
    pub(super) fn sync_view_distance(&mut self) {
        if self.view_distance.request.is_some_and(|r| {
            r.epoch != self.scene_epoch
                || !self.settings_panel.is_open()
                || self.settings_panel.page() != Page::Materials
        }) {
            self.view_distance.request = None;
        }
        let current = self.street_view_descriptor(self.graphics_settings.inputs().view);
        let candidate = self.manual_quality_target().or(self.auto_quality_target()).or(self.view_distance.request.map(|r|r.inputs))
            .map(|r| self.street_view_descriptor(r.view))
            .transpose();
        match (current, candidate) {
            (Ok(current), Ok(candidate)) => {
                let candidate = candidate.flatten();
                if self.view_distance.pending() && candidate.is_none() {
                    self.view_distance.request = None;
                }
                if let Some(stream) = &mut self.streaming {
                    stream.set_view_distance(current, candidate);
                }
            }
            (Err(error), _) | (_, Err(error)) => {
                self.graphics_settings.refuse(Row::StreetDistance, &error);
                self.view_distance.request = None;
            }
        }
    }
    pub(super) fn poll_view_distance(&mut self) {
        let Some(request) = self.view_distance.request else {
            return;
        };
        if request.epoch != self.scene_epoch
            || !self.settings_panel.is_open()
            || self.settings_panel.page() != Page::Materials
        {
            self.view_distance.request = None;
            self.sync_view_distance();
            return;
        }
        let ready = (|| -> Result<bool> {
            let expected = self
                .street_view_descriptor(request.inputs.view)?
                .context("actual street camera no longer available")?;
            let stream = self
                .streaming
                .as_ref()
                .context("same Source view stream missing")?;
            if let Some(error) = stream
                .view_distance_failure(&self.gpu.as_ref().context("view GPU not ready")?.renderer)
            {
                anyhow::bail!("{error}");
            }
            if stream.view_distance.candidate != Some(expected) {
                return Ok(false);
            }
            stream.view_distance_ready(&self.gpu.as_ref().context("view GPU not ready")?.renderer)
        })();
        match ready {
            Ok(false) => {}
            Ok(true) => {
                self.settings_receipt =
                    Some(self.audio_preferences.set_view_distance(request.chip));
                self.graphics_settings.read_inputs(Ok(request.inputs));
                self.graphics_settings.accepted();
                self.view_distance.request = None;
                self.sync_view_distance();
            }
            Err(error) => {
                self.graphics_settings.refuse(Row::StreetDistance, &error);
                self.view_distance.request = None;
                self.sync_view_distance();
            }
        }
    }
    pub(super) fn street_distance_status(&self) -> serde_json::Value {
        serde_json::json!({"accepted":self.graphics_settings.inputs().view,"requested":self.view_distance.request.map(|r|r.inputs.view),"pending":self.view_distance.pending(),"epoch":self.scene_epoch,
            "ready":self.streaming.as_ref().zip(self.gpu.as_ref()).is_some_and(|(s,g)|s.view_distance_ready(&g.renderer).unwrap_or(false)),
            "draw_ready":self.streaming.as_ref().zip(self.gpu.as_ref()).is_some_and(|(s,g)|s.view_distance_draw_ready(&g.renderer).unwrap_or(false)),"renderer_pages":self.gpu.as_ref().map(|g|g.renderer.source_view_page_counts()),
            "complete_required_packet_gpu_bytes":self.streaming.as_ref().zip(self.gpu.as_ref()).and_then(|(s,g)|s.view_distance_quote(&g.renderer)),"page_gpu_available":self.streaming.as_ref().map(|s|s.cache.gpu_limit()),"page_gpu_capacity":self.streaming.as_ref().map(|s|s.cache.gpu_capacity()),"stream":self.streaming.as_ref().map(|s|s.view_distance_status()),"browser_supported":false,"whole_presets_ready":false})
    }
}
