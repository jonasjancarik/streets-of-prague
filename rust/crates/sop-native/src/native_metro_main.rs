//! Narrow Main composition: no trip/input/clock or save mutations.
use crate::{App, Event, native_metro, streaming::GroundView};
use anyhow::{Context, Result};
use sop_world::MapIndex;
use std::sync::Arc;

pub async fn prepare(
    data: &crate::profiling::TrackedAssets,
    index: Arc<MapIndex>,
) -> Result<Arc<native_metro::Prepared>> {
    let started = std::time::Instant::now();
    let bytes = data.inner.read_bounded("metro.json", 1024 * 1024).await;
    data.trace.span(
        "data:metro.json",
        started,
        bytes.as_ref().ok().map(Vec::len),
    );
    let bytes = bytes.context("map metro entrance catalogue unavailable")?;
    let started = std::time::Instant::now();
    let trains = data.inner.read_bounded("trains.json", sop_world::timetables::TRAIN_BYTES).await;
    data.trace.span("data:trains.json", started, trains.as_ref().ok().map(Vec::len));
    let trains = match trains {
        Ok(bytes) => Some(bytes.into_boxed_slice()),
        Err(e) if crate::assets::missing(&e, false) => None,
        Err(e) => return Err(e.context("map railway timetable unavailable")),
    };
    tokio::task::spawn_blocking(move || match trains {
        Some(rail) => native_metro::Prepared::decode_with_rail(index, &bytes, Some(rail)),
        None => native_metro::Prepared::decode(index, &bytes),
    }.map(Arc::new))
        .await?
}
impl App {
    pub(super) fn update_metro_markers(&mut self) -> Result<()> {
        let detail=self.render_models();
        let walker = (!self.game.driving && !self.game.boarding.active()
            && !self.play_options().external_walker_motion && !self.photo.active())
            .then_some(self.game.walker_support.height).flatten().map(|z| {
                let w=&self.game.walker;
                [w.x,w.y,z+w.z]
            });
        let few_reach=self.graphics_settings.inputs().street.few_reach;
        let (Some(camera), Some(gpu), Some(mvp), Some(metro)) = (
            self.camera,
            self.gpu.as_mut(),
            self.mvp.as_ref(),
            self.metro.as_mut(),
        ) else {
            return Ok(());
        };
        let aspect = gpu.config.width.max(1) as f32 / gpu.config.height.max(1) as f32;
        let (point,radius) = if let Some(view)=self.street_lamps.view {
            (view.point,view.radius-10.)
        } else {
            ([camera.eye[0],-camera.eye[2]],self.overhead_zoom.offscreen_radius(camera.fov,f64::from(aspect))
                .map_err(|e|anyhow::anyhow!("metro view radius: {e:?}"))?)
        };
        let world = GroundView::new(&mvp.world, self.streaming.as_ref());
        let street = detail;
        let dark = if let Some(lighting) = self.lighting_state {
            lighting.dark
        } else {
            crate::lighting::sample(
                &self.progress,
                self.game.view,
                self.launched.elapsed().as_secs_f64(),
            )?
            .0
            .dark
        };
        let result = metro
            .refresh(&world, point, radius, street,few_reach)
            .and_then(|()| {
                if let Some(at)=walker { metro.clear_walker_silhouette(at, street); }
                metro.draw(&mut gpu.renderer, camera, aspect, street, dark)
            });
        if result.is_err() {
            gpu.renderer.clear_metro_markers();
        }
        if let Some(request) = metro.decode_request()? {
            let proxy = self.proxy.clone();
            self.runtime.spawn_blocking(move || {
                let _ = proxy.send_event(Event::MetroPrint(request.run()));
            });
        }
        result
    }
    pub(super) fn metro_status(&self) -> serde_json::Value {
        serde_json::json!({"requested":self.streaming.is_some(),"source_error":self.metro_error,
            "cpu":self.metro.as_ref().map(|m|m.status()),
            "source_hash":self.metro.as_ref().map(|m|m.prepared().catalogue.source_hash()),
            "print_hash":self.metro.as_ref().map(|m|m.prepared().catalogue.print_hash()),
            "gpu_ready":self.gpu.as_ref().is_some_and(|g|g.renderer.metro_markers_ready()),
            "gpu_error":self.gpu.as_ref().and_then(|g|g.metro_error.as_deref()),
            "gpu_bytes":self.gpu.as_ref().map_or(0,|g|g.renderer.retained_metro_marker_buffer_bytes()+g.renderer.retained_metro_marker_texture_bytes()),
            "render":self.gpu.as_ref().and_then(|g|g.renderer.metro_marker_status()),
            "placements":self.metro.as_ref().map(|m|m.placements().rows()),
            "instances":self.metro.as_ref().map(|m|m.instances().iter().map(|i|serde_json::json!({"key":i.key,"station":i.station,"root":i.root,"angle":i.angle,"detail":i.detail})).collect::<Vec<_>>())})
    }
}
