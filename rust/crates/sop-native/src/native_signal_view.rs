//! Actual map/graph/ground and camera inputs for the retained source head bank.
use crate::{App, native_signal_placement, streaming::GroundView};
use anyhow::{Result, ensure};
use sop_render::signal_heads::{Frame, Instance, MAX_HEADS};

impl App {
    /// Navigation can publish within a retained fixed frame, before the next
    /// presentation refresh. Policy must see that same gathered Source bank.
    pub(super) fn prepare_signal_queries(&mut self)->Result<()> {
        if let (Some(placement),Some(stream))=(&mut self.signal_head_placement,&self.streaming){
            placement.sync_graph(&stream.navigation.drive,stream.navigation.revision())?;
        }
        if self.signal_head_placement.as_ref().is_none_or(|p|!p.gathering_ready()){
            self.update_signal_heads()?;
        }
        Ok(())
    }
    pub(super) fn update_signal_heads(&mut self) -> Result<()> {
        let detail=self.render_models();
        self.signal_head_instances.clear();
        let (Some(camera), Some(gpu)) = (self.camera, self.gpu.as_mut()) else {
            return Ok(());
        };
        if !gpu.renderer.signal_heads_ready() {
            return Ok(());
        }
        let (Some(source), Some(stream), Some(mvp)) = (
            self.traffic_signals.source(),
            self.streaming.as_ref(),
            self.mvp.as_ref(),
        ) else {
            gpu.renderer.clear_signal_heads();
            return Ok(());
        };
        let result = (|| -> Result<()> {
            let graph = &stream.navigation.drive;
            if self.signal_head_placement.is_none() {
                self.signal_head_placement = Some(native_signal_placement::State::new(
                    source.clone(),
                    stream.index(),
                    graph,
                )?);
            }
            let placement = self.signal_head_placement.as_mut().unwrap();
            placement.sync_graph(graph, stream.navigation.revision())?;
            let aspect = gpu.config.width.max(1) as f32 / gpu.config.height.max(1) as f32;
            // Source lamps and signals share camPos and viewRadius()+10.
            let (eye,radius) = if let Some(view)=self.street_lamps.view {
                ([view.point[0],camera.eye[1],-view.point[1]],view.radius)
            } else {
                (camera.eye,self.overhead_zoom.offscreen_radius(camera.fov,f64::from(aspect))
                    .map_err(|e|anyhow::anyhow!("signal view radius: {e:?}"))?+10.)
            };
            let world = GroundView::new(&mvp.world, Some(stream));
            let mut key_error = None;
            placement.update(
                graph,
                stream.index(),
                &world,
                native_signal_placement::View {
                    eye,
                    radius,
                    now_ms: self.launched.elapsed().as_secs_f64() * 1000.,
                    clock_t: self.progress.clock.t,
                },
                &mut |placed| match placed.key.render_key() {
                    Ok(key) if self.signal_head_instances.len() < MAX_HEADS => {
                        let delta=match stream.signal_delta(u64::from(self.scene_epoch),&self.physics,placed.pole) {
                            Ok(d)=>d,
                            Err(e)=>{key_error=Some(e); return;}
                        };
                        let root=delta.map_or(placed.root,|d| {
                            (glam::DMat4::from_cols_array_2d(&d)*glam::DMat4::from_cols_array_2d(&placed.root)).to_cols_array_2d()
                        });
                        self.signal_head_instances.push(Instance {
                            root,
                            down: delta.is_some(),
                            phase: placed.phase,
                            walk: placed.walk,
                            key,
                        })
                    }
                    Ok(_) => {
                        key_error = Some(anyhow::anyhow!(
                            "source signal packet exceeds renderer capacity"
                        ))
                    }
                    Err(error) => key_error = Some(error),
                },
            )?;
            if let Some(error) = key_error {
                return Err(error);
            }
            ensure!(
                self.signal_head_instances.len() <= MAX_HEADS,
                "signal packet cap"
            );
            let frame = Frame::new(
                camera,
                aspect,
                detail,
                1.,
                self.progress.clock.t,
            )?;
            gpu.renderer
                .update_signal_heads(&frame, self.signal_head_instances.iter().copied())?;
            Ok(())
        })();
        if result.is_err() {
            self.signal_head_instances.clear();
            gpu.renderer.clear_signal_heads();
        }
        if self.options.scripted && let Err(error)=&result {
            self.scripted_product_fault.record_error("signal heads",error);
        }
        result
    }
}
