//! Native App/async transport for the shared Source car-area owner.
use anyhow::{Context,Result};
use sop_core::play::Ground;
pub use crate::native_car_environment::CarAreas;
use crate::native_car_environment::{decode,DISTRICT_BYTES,ORIGINAL_HATCH};
impl CarAreas {
    /// Asks once for the area's districts.json (off the frame thread).
    pub fn load(&mut self, runtime: &tokio::runtime::Runtime, data: &str, cache:Option<&sop_world::streaming::Cache<sop_world::tile_job::PreparedTile>>)->Result<bool> {
        self.poll_loaded();
        if let Some(cache)=cache&&!self.prepare_source(cache,data.len())?{return Ok(false);}
        let Some(send)=self.begin_load() else { return Ok(true); };
        let data = data.to_owned();
        runtime.spawn(async move {
            let result = async {
                let assets = crate::assets::Assets::new(&data)?;
                match assets.read_bounded("districts.json", DISTRICT_BYTES).await {
                    Ok(raw) => decode(&raw).map(Some),
                    Err(error)
                        if error.chain().any(|cause| {
                            cause
                                .downcast_ref::<std::io::Error>()
                                .is_some_and(|e| e.kind() == std::io::ErrorKind::NotFound)
                                || cause.downcast_ref::<reqwest::Error>().is_some_and(|e| {
                                    e.status() == Some(reqwest::StatusCode::NOT_FOUND)
                                })
                        }) =>
                    {
                        Ok(None)
                    }
                    Err(error) => Err(error),
                }
            }
            .await;
            drop(data);
            let _ = send.send(result);
            drop(send);
        });
        Ok(true)
    }
}

/// Packs the kind of area into the foreground bodies' lamp flags: the
/// Original Hatch and the driven city four-wheel (Source: both are CarPool
/// cars).
pub fn pack_bodies(
    areas: &mut CarAreas,
    bodies: &mut crate::presentation::BodyFrame,
    ground: &impl Ground,
) -> Result<()> {
    let (at, lamps) = bodies.hatch.area_input();
    let packed = areas.pack(ORIGINAL_HATCH, at, lamps, ground)?;
    bodies.hatch = bodies.hatch.with_packed_lamps(packed)?;
    if let Some(b) = &mut bodies.city_four_wheel {
        b.lamps = areas
            .pack(b.id.encoded(), b.position, b.lamps, ground)
            .context("driven city body area")?;
    }
    Ok(())
}

impl crate::App {
    pub(crate) fn prepare_car_areas(&mut self)->Result<bool>{
        if self.mvp.is_none(){return Ok(false);}
        self.car_areas.load(&self.runtime,&self.options.data,self.streaming.as_ref().map(|s|&s.cache))
    }
    /// What the car materials hear this picture (live and photo alike). It
    /// never fails the picture: an error is kept for status.
    pub(crate) fn refresh_car_environment(&mut self) {
        let street_view = self.render_models();
        let weather = self.progress.weather.conditions();
        let Some(gpu) = self.gpu.as_mut() else {
            return;
        };
        let stage_result = gpu
            .renderer
            .stage_car_environment(sop_render::car_environment::EnvironmentFrame {
                // graphics.ts wantStrips(look), from the same accepted input.
                strips_wanted: self.graphics_settings.inputs().look,
                // main.ts passes fromStreet to CarPool, including Custom models from above.
                street_view,
                wet: weather.wet.clamp(0., 1.) as f32,
                snow: weather.cover.clamp(0., 1.) as f32,
            });
        self.car_areas.record_stage(stage_result);
    }
    pub(crate) fn car_environment_status(&self) -> serde_json::Value {
        serde_json::json!({
            "renderer": self.gpu.as_ref().and_then(|g| g.renderer.car_environment_status()),
            "areas": self.car_areas.status(),
        })
    }
}
