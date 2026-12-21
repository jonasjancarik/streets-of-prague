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
#[test]
fn overhead_draws_ahead_only_on_zoom_out_and_keeps_real_load_radius() {
    use sop_app::overhead_zoom::{State, Subject};
    let mut zoom = State::default();
    let actor = [3., 7.];
    let dt = 1. / 60.;
    let base = sop_core::camera::WALK_CAMERA_HEIGHT;
    let first = base + (4. * base - base) * (dt * 1.6);
    let radius = |height: f64| height * 19_f64.to_radians().tan() * 1.0_f64.hypot(1.5) + 15.;
    zoom.advance_scene(1, Subject::Foot, actor, [0.; 2], dt, |_,_| Some(1.)).unwrap();
    zoom.pad(4.).unwrap();
    zoom.advance_scene(1, Subject::Foot, actor, [0.; 2], dt, |_,_| Some(1.)).unwrap();
    assert_eq!(zoom.height(), first);
    assert_eq!(zoom.offscreen_radius(38., 1.5).unwrap(), radius(first));
    assert_eq!(zoom.draw_radius(38., 1.5).unwrap(), radius(4. * base));
    zoom.pad(0.25).unwrap();
    assert!(zoom.advance_scene(1, Subject::Foot, actor, [0.; 2], dt, |_,_| None).is_err());
    assert_eq!(zoom.draw_radius(38., 1.5).unwrap(), radius(4. * base));
    zoom.advance_scene(1, Subject::Foot, actor, [0.; 2], dt, |_,_| Some(1.)).unwrap();
    assert!(zoom.height() > base);
    assert_eq!(zoom.draw_radius(38., 1.5), zoom.offscreen_radius(38., 1.5));
    zoom.detach();
    assert_eq!(zoom.draw_radius(38., 1.5).unwrap(), radius(base));
}
impl App {
    pub(super) fn source_overhead_load(&self)->Result<Option<([f64;2],f64)>>{
        Ok(self.source_overhead_history()?.map(|top| (top.eye, top.load_radius)))
    }
    pub(super) fn source_overhead_history(&self)->Result<Option<sop_render::OverheadHistory>>{
        if !self.options.rapier_r2||!self.options.source_atmosphere||self.game.view!=sop_core::play::View::Overhead
            ||self.photo.free()||self.menu_loading||self.menu_candidate.is_some()||self.pending_restore.is_some()||self.cold_startup.is_some(){return Ok(None);}
        let (Some(camera),Some(gpu),Some(stream))=(self.camera,&self.gpu,&self.streaming)else{return Ok(None);};
        // A rotating overhead camera uses the same circular coverage as north-up.
        // Keep the accepted centre separate from the final lens shake.
        let Some((centre,_))=self.overhead_zoom.viewpoint(self.scene_epoch) else{return Ok(None);};
        if !sop_app::overhead_zoom::overhead_axis(camera.up)||(camera.eye[0]-camera.target[0]).abs()>1e-6
            ||(camera.eye[2]-camera.target[2]-0.001).abs()>1e-6
            ||(camera.eye[1]-camera.target[1]-self.overhead_zoom.height()).abs()>1e-6{return Ok(None);}
        if self.scene_stop.picture_held(self.scene_epoch,self.city_ids.as_ref(),Some(stream.index()))?{return Ok(None);}
        let aspect=f64::from(gpu.config.width.max(1))/f64::from(gpu.config.height.max(1));
        Ok(Some(sop_render::OverheadHistory {
            eye: centre,
            origin: stream.index().origin,
            tile: stream.index().tile,
            load_radius: self.overhead_zoom.offscreen_radius(camera.fov,aspect)? + 220.,
            draw_radius: self.overhead_zoom.draw_radius(camera.fov,aspect)? + 100.,
        }))
    }
    pub(crate) fn street_view_descriptor(&self, distance: f64) -> Result<Option<StreetView>> {
        self.street_view_at(distance, None)
    }
    fn street_view_at(&self, distance: f64, arrival: Option<sop_app::recovery::HospitalTarget>) -> Result<Option<StreetView>> {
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
        // Source takes direction and lens from the street camera, but centres
        // world.update on camPos, including while following a moving vehicle.
        let (centre, direction) = if let Some(target) = arrival {
            // The held camera can still be a kilometre away. Stream towards
            // the actual exit while the 300 m placement search runs. Drawing
            // and final admission still use the real settled camera.
            let aim = target.exit_heading() + self.game.orbit_yaw;
            (target.local, [aim.cos(), aim.sin()])
        } else {
            let centre = self.overhead_zoom.viewpoint(self.scene_epoch)
                .map_or([camera.eye[0], -camera.eye[2]], |(point, _)| point);
            (centre, [camera.target[0] - camera.eye[0], camera.eye[2] - camera.target[2]])
        };
        Ok(Some(StreetView::new(
            centre,
            direction,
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
        let arrival = self.recovery.pending.filter(|_| self.hospital.arrival.is_some());
        let current = self.street_view_at(self.graphics_settings.inputs().view, arrival);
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
