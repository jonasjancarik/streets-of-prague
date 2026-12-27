//! Renderer/device/scene ownership around the retained standing-wire bank.
crate::antialiasing::visit::fields!(ReadyNativeWires; bank; owner,samples=>{if let Some(value)=&mut owner.scene{value.samples=samples;}});
use crate::{Renderer, diagnostics::DrawStats, source_scene::SourceProfile, tram_wires};
use anyhow::{Context, Result, ensure};
use sop_world::streaming::Ticket;
use std::sync::Arc;
mod highlights;

struct Scene {
    token: Arc<()>,
    profile: SourceProfile,
    samples: u32,
}
pub struct ReadyNativeWires {
    renderer: Arc<()>,
    generation: u64,
    scene: Option<Scene>,
    bank: tram_wires::ReadyTramWires,
}
#[derive(Clone, Copy, Debug, Default, serde::Serialize)]
pub struct WireStatus {
    pub ready: bool,
    pub tiles: usize,
    pub buffer_bytes: u64,
    pub festive: bool,
    pub garland_segments: usize,
    pub glint_beams: usize,
}
impl ReadyNativeWires {
    fn check(&self, renderer: &Renderer) -> Result<()> {
        renderer.device_loss.check_owner(&renderer.lighting_owner)?;
        ensure!(
            Arc::ptr_eq(&self.renderer, &renderer.hatch_owner)
                && self.generation == renderer.source_generation,
            "tram-wire renderer/generation mismatch"
        );
        match (&self.scene, &renderer.source_scene) {
            (Some(expected), Some(actual)) => {
                renderer.check_source_owner(actual)?;
                ensure!(
                    Arc::ptr_eq(&expected.token, actual.city_token())
                        && expected.profile == actual.profile()
                        && expected.samples == actual.sample_count(),
                    "tram-wire scene/profile mismatch"
                );
            }
            (None, None) => {}
            _ => anyhow::bail!("tram-wire scene replaced; cold preparation required"),
        }
        ensure!(
            self.bank
                .matches(self.scene.as_ref().map(|s| (s.profile, s.samples))),
            "tram-wire target mismatch"
        );
        Ok(())
    }
    pub(crate) fn draw<'a>(
        &'a self,
        pass: &mut wgpu::RenderPass<'a>,
        source: bool,
        projection: [[f32; 4]; 4],
        stats: &mut DrawStats,
    ) {
        let mut counts = tram_wires::DrawCounts::default();
        self.bank.draw(pass, source, projection, &mut counts);
        stats.tram_wire_draws += counts.draws;
        stats.tram_wire_pole_actors += counts.pole_actors;
        stats.tram_wire_tiles += counts.tiles;
        stats.tram_wire_culled += counts.culled;
        stats.tram_wire_triangles += counts.triangles;
        stats.world_draws += counts.draws;
        stats.triangles += counts.triangles;
    }
    pub(crate) fn draw_sun_shadow<'a>(
        &'a self,
        pass: &mut wgpu::RenderPass<'a>,
        source: bool,
        projection: [[f32; 4]; 4],
        stats: &mut DrawStats,
    ) {
        let mut counts = tram_wires::DrawCounts::default();
        self.bank.draw_sun_shadow(pass, source, projection, &mut counts);
        stats.tram_wire_draws += counts.draws;
        stats.tram_wire_pole_actors += counts.pole_actors;
        stats.tram_wire_tiles += counts.tiles;
        stats.tram_wire_culled += counts.culled;
        stats.tram_wire_triangles += counts.triangles;
        stats.world_draws += counts.draws;
        stats.triangles += counts.triangles;
    }
    pub(crate) fn clear(&mut self) {
        self.bank.clear();
    }
    pub(crate) fn retire(&mut self, ticket: Ticket) {
        self.bank.retire(ticket);
    }
}
pub struct PolePublication<'a>{ready:&'a mut ReadyNativeWires,token:usize}
impl PolePublication<'_>{pub fn publish(self){self.ready.bank.publish_poles(self.token);}}
impl Renderer {
    pub fn wire_tile_current(&self,ticket:Ticket)->bool{self.native_wires.as_ref().is_some_and(|w|w.check(self).is_ok()&&w.bank.bank().contains(ticket))}
    pub fn prepare_wire_pole_frame(&mut self,views:&[tram_wires::PoleView<'_>])->Result<PolePublication<'_>>{
        self.check_native_wires_source()?;
        let ready=self.native_wires.as_mut().context("traction-pole GPU bank preparing")?;
        let token=ready.bank.prepare_poles(views)?;Ok(PolePublication{ready,token})
    }

    pub async fn prepare_native_wires(&self) -> Result<ReadyNativeWires> {
        self.device_loss
            .poll_and_check(&self.device, &self.lighting_owner)?;
        let scene = self.source_scene.as_ref().map(|s| Scene {
            token: s.city_token().clone(),
            profile: s.profile(),
            samples: s.sample_count(),
        });
        if let Some(source) = &self.source_scene {
            self.check_source_owner(source)?;
        }
        let shared = if let Some(scene) = &scene {
            Some(
                if scene.profile == SourceProfile::BaseLightingAtmosphereNoPost {
                    &self
                        .shared_atmosphere
                        .as_ref()
                        .context("tram-wire atmosphere absent")?
                        .layout
                } else {
                    self.shared_lighting
                        .as_ref()
                        .context("tram-wire lighting absent")?
                        .layout()
                },
            )
        } else {
            None
        };
        let wire = crate::hatch::HatchAppearance::from_hex("#202223", 0)?.linear;
        let pole = crate::hatch::HatchAppearance::from_hex("#959a99", 0)?.linear;
        let bank = tram_wires::ReadyTramWires::new(tram_wires::Inputs {
            device: &self.device,
            camera_layout: &self.camera_layout,
            surface_format: self.format,
            source: scene
                .as_ref()
                .zip(shared)
                .map(|(s, layout)| tram_wires::SourceTarget {
                    profile: s.profile,
                    samples: s.samples,
                    shared_layout: layout,
                    quality:self.shadow_quality(),
                }),
            colours: tram_wires::Colours { wire, pole },
        })
        .await?;
        Ok(ReadyNativeWires {
            renderer: self.hatch_owner.clone(),
            generation: self.source_generation,
            scene,
            bank,
        })
    }
    pub fn install_native_wires(&mut self, ready: ReadyNativeWires) -> Result<()> {
        ready.check(self)?;
        ensure!(
            self.native_wires
                .as_ref()
                .is_none_or(|old| old.bank.bank().is_empty()),
            "retire resident wire tickets before replacing their bank"
        );
        self.native_wires = Some(ready);
        Ok(())
    }
    pub fn native_wires_ready(&self) -> bool {
        self.native_wires
            .as_ref()
            .is_some_and(|ready| ready.check(self).is_ok())
    }
    pub fn can_install_wire_tile(
        &self,
        ticket: Ticket,
        geometry: tram_wires::Geometry<'_>,
    ) -> Result<()> {
        self.check_native_wires_source()?;
        self.native_wires
            .as_ref()
            .context("tram-wire bank preparing")?
            .bank
            .bank()
            .validate_install(ticket, geometry)?;
        Ok(())
    }
    pub fn install_wire_tile(
        &mut self,
        ticket: Ticket,
        geometry: tram_wires::Geometry<'_>,
    ) -> Result<()> {
        self.check_native_wires_source()?;
        let bytes = geometry.wires.len() as u64 * tram_wires::WIRE_STRIDE
            + geometry.poles.len() as u64 * tram_wires::POLE_STRIDE
            + geometry.garlands.len() as u64 * tram_wires::GARLAND_STRIDE;
        let calls = u64::from(!geometry.wires.is_empty()) + u64::from(!geometry.poles.is_empty()) + u64::from(!geometry.garlands.is_empty());
        self.native_wires
            .as_mut()
            .context("tram-wire bank preparing")?
            .bank
            .install(ticket, geometry)?;
        if self.profiling {
            let mut uploads = self.uploads.lock().unwrap();
            uploads.0 += bytes;
            uploads.1 += calls;
        }
        Ok(())
    }
    pub fn show_christmas_lights(&mut self, festive:bool, windows:f32)->Result<()> {
        ensure!(windows.is_finite(),"seasonal window light");
        if let Some(wires)=&mut self.native_wires
            && wires.bank.set_festive(&self.queue,festive,windows) && self.profiling {
            let mut uploads=self.uploads.lock().unwrap();
            uploads.0+=4;
            uploads.1+=1;
        }
        Ok(())
    }
    /// Use the same accepted car and tram beams as the projected road light.
    pub fn wire_headlights(
        &mut self, eye: Option<[f64; 3]>, dark: f64,
        cars: &[crate::street_lamps::Pool], trams: &[crate::street_lamps::Pool],
    ) {
        let Some(wires) = &mut self.native_wires else { return };
        let bytes = wires.bank.set_beams(&self.queue, || {
            if dark <= 0.005 || (cars.is_empty() && trams.is_empty()) { return None; }
            Some(highlights::nearest(eye?, dark as f32, cars, trams))
        });
        if bytes != 0 { self.record_upload(bytes, 1); }
    }
    pub fn set_wire_wear(&mut self, wear: f32) -> Result<()> {
        self.check_native_wires_source()?;
        if let Some(wires) = &mut self.native_wires {
            wires.bank.set_wear(&self.queue, wear)?;
        }
        Ok(())
    }
    pub fn native_wire_status(&self) -> Option<WireStatus> {
        self.native_wires.as_ref().map(|wires| WireStatus {
            ready: wires.check(self).is_ok(),
            tiles: wires.bank.bank().len(),
            buffer_bytes: wires.bank.buffer_bytes(),
            festive: wires.bank.festive(),
            garland_segments: wires.bank.segment_count(),
            glint_beams: wires.bank.glint_beams(),
        })
    }
    pub fn retained_native_wire_buffer_bytes(&self) -> u64 {
        self.native_wires
            .as_ref()
            .map_or(0, |wires| wires.bank.buffer_bytes())
    }
    pub(crate) fn flush_native_wire_poles(&self)->Result<()>{
        if let Some(ready)=&self.native_wires{let(bytes,calls)=ready.bank.flush_poles(&self.queue)?;if self.profiling{let mut uploads=self.uploads.lock().unwrap();uploads.0+=bytes;uploads.1+=calls;}}Ok(())
    }
    pub(crate) fn check_native_wires_source(&self) -> Result<()> {
        if let Some(wires) = &self.native_wires {
            wires.check(self)?;
        }
        Ok(())
    }
}
