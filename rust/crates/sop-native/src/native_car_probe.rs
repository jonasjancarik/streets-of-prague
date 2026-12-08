//! Existing Source probe kit + complete authenticated six-direction render interest.
use crate::{App, native_audio_preferences::Persistence};
use anyhow::{Context, Result, ensure};
use sop_app::{
    persistence::graphics::Effective,
    settings::{Page, Row},
};
#[derive(Clone, Copy)]
struct Request {
    inputs: Effective,
    epoch: u32,
}
#[derive(Default)]
pub(crate) struct State {
    request: Option<Request>,
}
pub(crate) const CPU_BYTES: usize = std::mem::size_of::<State>()
    + std::mem::size_of::<Option<Request>>()
    + 2 * std::mem::size_of::<bool>();
impl State {
    pub(crate) fn pending(&self) -> bool {
        self.request.is_some()
    }
}
impl App {
    /// Called after late native family preparation, before any complete frame.
    pub(super) fn join_probe_families(&mut self)->Result<bool>{
        let (Some(stream),Some(gpu))=(&self.streaming,&mut self.gpu)else{return Ok(true);};
        self.runtime.block_on(gpu.renderer.join_car_probe_families(&stream.cache))
    }
    pub(super) fn preflight_probe_extent(&self,requested:bool)->Result<()>{
        if !requested{return Ok(());}
        let point=self.street_lamps.view.context("actual Source probe anchor unavailable")?.point;
        let stream=self.streaming.as_ref().context("actual Source probe Cache unavailable")?;
        let gpu=self.gpu.as_ref().context("actual Source probe device unavailable")?;
        stream.validate_probe_extent(point,gpu.renderer.car_probe_capture_anchor())
    }
    pub(super) fn car_probe_edit_available(&self) -> bool {
        self.probe_request.pending()
            || self.presentation_frame_ready&&self.antialiasing_edit_available()
                && self.options.source_atmosphere
                && self
                    .gpu
                    .as_ref()
                    .is_some_and(|g| g.renderer.car_probe_queue_ready().unwrap_or(false))
    }
    pub(super) fn prepare_probe_kit(&mut self) -> Result<bool> {
        if !self.prepare_probe_kit_owner()? {return Ok(false);}
        self.gpu.as_ref().unwrap().renderer.car_probe_queue_ready()
    }
    /// A paid quality intent can retain an existing in-flight probe. Actual
    /// binding/publication still waits through prepare_probe_kit/Slot::take_if.
    pub(super) fn prepare_probe_kit_owner(&mut self) -> Result<bool> {
        if self.initializing || self.suspended || self.gpu.is_none() {
            return Ok(false);
        }
        let stream = self
            .streaming
            .as_ref()
            .context("Source probe Cache unavailable")?;
        let gpu = self.gpu.as_mut().context("Source probe GPU unavailable")?;
        ensure!(
            gpu.renderer.car_probe_supported(),
            "actual adapter cannot prepare Source CubeArray probe"
        );
        if !self.runtime.block_on(gpu.renderer.join_car_probe_families(&stream.cache))?{return Ok(false);}
        if !gpu.renderer.car_probe_ready() {
            let credit = sop_render::car_probe::Reservation::reserve(&stream.cache)?;
            self.runtime
                .block_on(gpu.renderer.prepare_car_probe(credit))?;
        }
        Ok(gpu.renderer.car_probe_ready())
    }
    pub(super) fn graphics_car_probe(&mut self, on: bool) -> Option<Persistence> {
        if !on && self.probe_request.pending() && !self.graphics_settings.inputs().probe {
            self.probe_request.request = None;
            self.sync_car_probe_interest();
            self.graphics_settings.preparing();
            return None;
        }
        let request = (|| -> Result<Effective> {
            ensure!(
                !on || self.car_probe_edit_available(),
                "actual Source probe owners are busy or unavailable"
            );
            let next = self
                .audio_preferences
                .graphics()
                .with_probe(on)
                .effective()
                .map_err(anyhow::Error::msg)?;
            self.preflight_probe_extent(next.probe)?;
            let old = *self.graphics_settings.inputs();
            let mut compared = next;
            compared.tier = old.tier;
            compared.probe = old.probe;
            ensure!(
                compared == old,
                "stored Custom requires other unprepared consumers; current probe kept"
            );
            Ok(next)
        })();
        match request {
            Ok(inputs) if !on => {
                self.probe_request.request = None;
                let receipt = self.audio_preferences.set_probe(false);
                self.graphics_settings.read_inputs(Ok(inputs));
                self.graphics_settings.accepted();
                self.sync_car_probe_interest();
                Some(receipt)
            }
            Ok(inputs) => {
                self.probe_request.request = Some(Request {
                    inputs,
                    epoch: self.scene_epoch,
                });
                self.graphics_settings.preparing();
                self.sync_car_probe_interest();
                self.poll_car_probe();
                None
            }
            Err(error) => {
                self.graphics_settings.refuse(Row::CarProbe, &error);
                None
            }
        }
    }
    pub(super) fn sync_car_probe_interest(&mut self) {
        if self.probe_request.request.is_some_and(|r| {
            r.epoch != self.scene_epoch
                || !self.settings_panel.is_open()
                || self.settings_panel.page() != Page::Shadows
        }) {
            self.probe_request.request = None;
        }
        let on = self.graphics_settings.inputs().probe || self.probe_request.pending() || self.manual_quality_target().or(self.auto_quality_target()).is_some_and(|q|q.probe);
        let point = if on&&self.presentation_frame_ready {
            self.street_lamps.view.map(|v| v.point)
        } else if on {
            self.manual_quality_probe_point()
        } else {
            None
        };
        let working = if on {
            self.gpu
                .as_ref()
                .and_then(|g| g.renderer.car_probe_capture_anchor())
        } else {
            None
        };
        if let Some(stream) = &mut self.streaming
            && let Err(error) = stream.configure_probe_interest(self.scene_epoch, point, working)
        {
            self.graphics_settings.refuse(Row::CarProbe, &error);
            self.probe_request.request = None;
        }
    }
    pub(super) fn car_probe_content_ready(&self) -> bool {
        let (Some(point), Some(stream), Some(gpu)) = (
            self.street_lamps.view.map(|v| v.point),
            self.streaming.as_ref(),
            self.gpu.as_ref(),
        ) else {
            return false;
        };
        gpu.renderer.car_probe_ready()
            && stream
                .probe_interest_ready(
                    self.scene_epoch,
                    point,
                    gpu.renderer.car_probe_capture_anchor(),
                    &gpu.renderer,
                )
                .unwrap_or(false)
    }
    pub(super) fn poll_car_probe(&mut self) {
        let Some(request) = self.probe_request.request else {
            return;
        };
        if request.epoch != self.scene_epoch
            || !self.settings_panel.is_open()
            || self.settings_panel.page() != Page::Shadows
        {
            self.probe_request.request = None;
            self.sync_car_probe_interest();
            return;
        }
        if self.pending_restore.is_some()
            || self.cold_startup.is_some()
            || self.menu_loading
            || self.menu_candidate.is_some()
        {
            return;
        }
        let ready = (|| -> Result<bool> {
            if !self.prepare_probe_kit()? {
                return Ok(false);
            }
            let Some(point) = self.street_lamps.view.map(|v| v.point) else {
                return Ok(false);
            };
            let gpu = self.gpu.as_ref().context("probe GPU lost")?;
            let stream = self.streaming.as_ref().context("probe Source owner lost")?;
            if let Some(error) = stream.view_distance_failure(&gpu.renderer) {
                anyhow::bail!("{error}");
            }
            stream.probe_interest_ready(
                self.scene_epoch,
                point,
                gpu.renderer.car_probe_capture_anchor(),
                &gpu.renderer,
            )
        })();
        match ready {
            Ok(false) => {}
            Ok(true) => {
                self.probe_request.request = None;
                self.settings_receipt = Some(self.audio_preferences.set_probe(true));
                self.graphics_settings.read_inputs(Ok(request.inputs));
                self.graphics_settings.accepted();
                self.sync_car_probe_interest();
            }
            Err(error) => {
                self.probe_request.request = None;
                self.graphics_settings.refuse(Row::CarProbe, &error);
                self.sync_car_probe_interest();
            }
        }
    }
}
