//! Actual map/graph/ground and camera inputs for the retained source head bank.
use crate::{App, native_signal_placement, streaming::GroundView};
use anyhow::{Result, ensure};
use sop_render::signal_heads::{Frame, Instance, MAX_HEADS};

impl App {
    /// Service rules read the gathered catalogue before a presentation
    /// exists and when navigation changes during a retained city step.
    pub(super) fn prepare_signal_queries(&mut self) -> Result<()> {
        let (Some(source), Some(stream), Some(mvp), Some(camera)) = (
            self.traffic_signals.source(), self.streaming.as_ref(), self.mvp.as_ref(), self.camera,
        ) else { return Ok(()); };
        let graph = &stream.navigation.drive;
        if self.signal_head_placement.is_none() {
            self.signal_head_placement = Some(native_signal_placement::State::new(
                source.clone(), stream.index(), graph,
            )?);
        }
        let placement = self.signal_head_placement.as_mut().unwrap();
        placement.sync_graph(graph, stream.navigation.revision())?;
        // Source lamps and signals share camPos and viewRadius()+10.
        let (eye, radius) = if let Some(view) = self.street_lamps.view {
            ([view.point[0], camera.eye[1], -view.point[1]], view.radius)
        } else {
            let Some(window) = self.window.as_ref() else { return Ok(()); };
            let size = window.inner_size();
            let aspect = size.width.max(1) as f32 / size.height.max(1) as f32;
            (camera.eye, self.overhead_zoom.offscreen_radius(camera.fov, f64::from(aspect))
                .map_err(|e| anyhow::anyhow!("signal view radius: {e:?}"))? + 10.)
        };
        placement.gather(
            graph, stream.index(), &GroundView::new(&mvp.world, Some(stream)),
            native_signal_placement::View {
                eye, radius, now_ms: self.launched.elapsed().as_secs_f64() * 1000.,
            },
        )
    }

    pub(super) fn update_signal_heads(&mut self) -> Result<()> {
        self.signal_head_instances.clear();
        if !self.gpu.as_ref().is_some_and(|g| g.renderer.signal_heads_ready()) {
            return Ok(());
        }
        let detail = self.render_models();
        let result = (|| -> Result<()> {
            self.prepare_signal_queries()?;
            let gpu = self.gpu.as_mut().unwrap();
            let (Some(placement), Some(stream), Some(mvp), Some(camera), Some(_)) = (
                self.signal_head_placement.as_mut(), self.streaming.as_ref(), self.mvp.as_ref(),
                self.camera, self.traffic_signals.source(),
            ) else {
                gpu.renderer.clear_signal_heads();
                return Ok(());
            };
            let time = self.progress.clock.t;
            placement.draw(&GroundView::new(&mvp.world, Some(stream)), time, |placed| {
                ensure!(self.signal_head_instances.len() < MAX_HEADS, "source signal packet exceeds renderer capacity");
                let delta = stream.signal_delta(u64::from(self.scene_epoch), &self.physics, placed.pole)?;
                let root = delta.map_or(placed.root, |d| {
                    (glam::DMat4::from_cols_array_2d(&d) * glam::DMat4::from_cols_array_2d(&placed.root)).to_cols_array_2d()
                });
                self.signal_head_instances.push(Instance {
                    root, down: delta.is_some(), phase: placed.phase, walk: placed.walk,
                    key: placed.key.render_key()?,
                });
                Ok(())
            })?;
            let aspect = gpu.config.width.max(1) as f32 / gpu.config.height.max(1) as f32;
            let frame = Frame::new(camera, aspect, detail, 1., time)?;
            gpu.renderer.update_signal_heads(&frame, self.signal_head_instances.iter().copied())?;
            Ok(())
        })();
        if result.is_err() {
            self.signal_head_instances.clear();
            if let Some(gpu) = &mut self.gpu { gpu.renderer.clear_signal_heads(); }
        }
        if self.options.scripted && let Err(error)=&result {
            self.scripted_product_fault.record_error("signal heads",error);
        }
        result
    }
}
