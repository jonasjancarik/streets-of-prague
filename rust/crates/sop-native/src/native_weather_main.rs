//! Actual source weather/settings, accepted dt, complete terrain/deck/roof inputs.
use crate::{App, Ground, GroundView, native_weather};
use anyhow::{Context, Result, ensure};
/// Source main.ts computes height before applying the free-camera transform.
/// Fog and the wide weather box share it even while the lens moves separately.
pub(super) fn zoom_height(camera: sop_core::Camera, photo_zoom: Option<f64>) -> f64 {
    photo_zoom.unwrap_or(camera.eye[1] - camera.target[1])
}

impl crate::streaming::Streaming {
    /// Known complete Source 3x3 roof cohort, not partial rooftop_at's -Infinity.
    pub(crate) fn precipitation_roof(&self, x: f64, y: f64) -> Option<f64> {
        use sop_world::streaming::TileId;
        let home = self.coverage.at([x, y])?;
        let mut top = f64::NEG_INFINITY;
        for i in home.0.saturating_sub(1)..=home.0.saturating_add(1) {
            for j in home.1.saturating_sub(1)..=home.1.saturating_add(1) {
                let id = TileId(i, j);
                let index = self.index();
                let centre = [
                    (f64::from(i) + 0.5) * index.tile - index.origin[0],
                    (f64::from(j) + 0.5) * index.tile - index.origin[1],
                ];
                if self.coverage.at(centre) != Some(id) {
                    continue;
                }
                let tile = self.cache.resident(id)?.payload.as_ref()?;
                let h = tile.world.rooftop_owned(x, y);
                if h.is_nan() {
                    return None;
                }
                top = top.max(h);
            }
        }
        Some(top)
    }
    /// Only actual dependencies of the36x36 samples and their Source3x3 roof
    /// cohort. Stable tile order prevents unrelated cache insertion/rehashing
    /// from invalidating the current local exposure texture.
    fn precipitation_owners(&self,eye:[f64;3])->Result<[Option<std::sync::Weak<sop_world::bounded::World>>;49]>{
        let mut owners=std::array::from_fn(|_|None);
        let origin=[(eye[0]/8.).floor()*8.-36.,(eye[2]/8.).floor()*8.-36.];
        let Some(lo)=self.coverage.at([origin[0]+1.,-origin[1]-71.])else{return Ok(owners);};
        let Some(hi)=self.coverage.at([origin[0]+71.,-origin[1]-1.])else{return Ok(owners);};
        let limits=self.index().grid_limits();
        let first=[lo.0.saturating_sub(1).max(limits[0][0]),lo.1.saturating_sub(1).max(limits[0][1])];
        let last=[hi.0.saturating_add(1).min(limits[1][0]),hi.1.saturating_add(1).min(limits[1][1])];
        ensure!(sop_world::streaming::TileId(first[0],first[1]).cells_through(sop_world::streaming::TileId(last[0],last[1])).is_some_and(|n|n<=owners.len()as u64),"precipitation source cohort bound");
        let mut next=0;
        for i in first[0]..=last[0]{for j in first[1]..=last[1]{
            let id=sop_world::streaming::TileId(i,j);let index=self.index();
            let centre=[(f64::from(i)+0.5)*index.tile-index.origin[0],(f64::from(j)+0.5)*index.tile-index.origin[1]];
            if self.coverage.at(centre)==Some(id){owners[next]=self.cache.resident(id).and_then(|r|r.payload.as_ref()).map(|p|std::sync::Arc::downgrade(&p.world));}
            next+=1;
        }}Ok(owners)
    }
    pub(crate) fn precipitation_top(&self, x: f64, y: f64) -> Option<f64> {
        if !self.ready(x, y) {
            return None;
        }
        let mut top = self.terrain_height(x, y);
        if !top.is_finite() {
            return None;
        }
        let mut valid = true;
        self.each_level(x, y, &mut |level, h| {
            if level > 0 {
                if !h.is_finite() {
                    valid = false;
                } else {
                    top = top.max(h);
                }
            }
        });
        if !valid {
            return None;
        }
        top = top.max(self.precipitation_roof(x, y)?);
        top.is_finite().then_some(top)
    }
}
impl App {
    pub(super) fn require_weather_picture(&self) -> Result<()> {
        ensure!(
            self.options.stream
                && self.options.source_atmosphere
                && self
                    .gpu
                    .as_ref()
                    .is_some_and(|g| g.renderer.precipitation_ready()),
            "weather picture requires actual prepared streamed Source atmosphere"
        );
        Ok(())
    }
    pub(super) fn weather_action(&mut self, action: native_weather::Action) -> Result<()> {
        self.pointer.invalidate();
        ensure!(
            self.weather.borrow().open && self.pause_menu.is_open() && self.game.paused,
            "weather selector is not open"
        );
        self.require_weather_picture()?;
        let choice = self.weather.borrow_mut().input(action);
        if let Some(choice) = choice {
            match choice {
                native_weather::Choice::Fixed(kind) => self.progress.weather.set(kind, false),
                native_weather::Choice::Automatic => {
                    self.progress.weather.fixed = false;
                    self.progress.weather.live = false;
                }
                native_weather::Choice::Live => self.progress.weather.request_live(),
            }
        }
        self.poll_live_weather();
        self.sync_audio_state();
        Ok(())
    }
    // Source Photo pauses gameplay, but weather effects use the real frame.
    pub(super) fn photo_weather(&mut self, elapsed: f64) -> Result<()> {
        let real = if self.photo.original_paused().unwrap_or(true) { 0. } else { elapsed.min(0.05) };
        self.weather.borrow_mut().advance(real)?;
        self.update_weather_conditions(0., real)
    }
    pub(super) fn update_weather_conditions(&mut self, dt: f64, real: f64) -> Result<()> {
        self.weather.borrow_mut().update_conditions(
            &mut self.progress.weather,
            self.progress.clock.t,
            dt,
            real,
            sop_core::season::Season::at(self.progress.season_day)
                .context("weather actual season")?,
        )?;
        Ok(())
    }
    pub(super) fn weather_packet(
        &self,
        packet: sop_render::source_scene::SourceFramePacket,
        extent: sop_render::source_scene::SourceExtent,
    ) -> Result<sop_render::source_scene::SourceFramePacket> {
        if !self.options.source_atmosphere || !self.options.stream {
            return Ok(packet);
        }
        let gpu = self.gpu.as_ref().context("weather actual GPU")?;
        ensure!(
            gpu.renderer.precipitation_ready(),
            "weather GPU bank is not ready"
        );
        let camera = self.camera.context("weather actual camera")?;
        let mvp = self.mvp.as_ref().context("weather actual world")?;
        let world = GroundView::new(&mvp.world, self.streaming.as_ref());
        let detail = crate::native_weather_detail::Detail::new(
            self.progress.weather.conditions(), self.graphics_settings.inputs().look,
        );
        let conditions = detail.precipitation;
        let street = self.render_life_size() && !self.metro_trip.active();
        let mut state = self.weather.borrow_mut();
        if street && (conditions.rain > 0.01 || conditions.snow > 0.01) {
            let owners=if let Some(stream)=&self.streaming{stream.precipitation_owners(camera.eye)?}else{std::array::from_fn(|_|None)};
            let changed = state.owners.iter().zip(&owners).any(|(a, b)| match (a, b) {
                (Some(a), Some(b)) => !std::sync::Weak::ptr_eq(a, b),
                (None, None) => false,
                _ => true,
            });
            if changed {
                state.owners = owners;
                state.reset_cover();
            }
            // reset_cover uses an unavailable revision; publication serial is monotonic.
            let revision = self.scene_epoch as u64;
            state.update_cover(camera.eye, revision, |x, y| {
                self.streaming.as_ref()?.precipitation_top(x, y)
            })?;
        }
        gpu.renderer
            .precipitation_cover(&state.pixels, state.published)?;
        let ground = self.camera_ground_height(camera).filter(|_| world
            .terrain_height(camera.target[0], -camera.target[2])
            .is_finite());
        let Some(ground) = ground else {
            gpu.renderer.clear_chimney_smoke();
            state.pending = true;
            return Ok(packet);
        };
        // Street replaces both box axes. Photo retains the actor zoom.
        let height = if street {
            100.
        } else {
            zoom_height(camera, self.photo.active().then(|| self.overhead_zoom.height()))
        };
        let radius = height
            * (camera.fov.to_radians() / 2.).tan()
            * 1f64.hypot(extent.aspect64())
            + 15.;
        // Same smoothed Source camPos/height as lights and directional shadows,
        // never the TPV camera target at the avatar chest. Lamp radius adds10m.
        let mist_origin = self.street_lamps.view.and_then(|view| {
            let stream = self.streaming.as_ref()?;
            if !stream.ready(view.point[0], view.point[1]) {
                return None;
            }
            Some((
                [view.point[0], ground, -view.point[1]],
                view.radius - 10.,
            ))
        });
        let view=sop_render::precipitation::View{camera,extent:[extent.width(),extent.height()],aspect:extent.aspect(),street,ground,radius,time:state.time,cover:state.cover};
        let packet=packet.with_native_roof_snow(conditions.snow)?;
        let sky=self.sky_state.as_ref().context("weather actual sky")?;
        if let Some(stream)=&self.streaming{let cold=sop_core::season::Season::at(self.progress.season_day).context("chimney actual season")?.cold;gpu.renderer.stage_chimney_smoke(stream.index(),self.scene_epoch,&view,detail.smoke(cold),conditions.storm,sky)?;}
        let volume=if self.options.mist_mode==sop_render::local_mist::Mode::Volume&&conditions.mist>0.01&&gpu.renderer.local_mist_ready(){
            if let (Some(stream),Some((point,radius)))=(&self.streaming,mist_origin){stream.local_mist_packet(self.scene_epoch,[point[0],point[2]],radius,state.time,&gpu.renderer)?}else{None}
        }else{if let Some(stream)=&self.streaming{stream.clear_local_mist();}None};
        packet.with_precipitation(sop_render::precipitation::Input::at_height(view,conditions,sky,height)?.with_mist_origin(mist_origin)?.with_local_mist(&view,conditions.mist,sky,self.scene_epoch,volume)?)
    }
    pub(super) fn poll_live_weather(&mut self) {
        // Source startscreen.ts offers one Prague report without changing
        // Clear or blocking play. Scripted clocks and direct launches skip it.
        if self.start.holds() && self.start.screen.phase()==sop_app::start::Phase::Choosing {
            if !self.start.weather_requested && !self.options.scripted
                && self.options.test_initial_time_ms.is_none() && !self.exit_requested
                && self.options.stream && self.options.source_atmosphere
                && let Some(stream)=&self.streaming {
                self.live_weather.request(self.scene_epoch,true,!self.visibility.hidden(),
                    stream.navigation.drive.budget(),&self.runtime,self.proxy.clone());
                self.start.weather_requested=self.live_weather.attempted();
            }
            return;
        }
        // Keep the ten-minute refresh deadline through the held new game.
        if self.progress.weather.live && (self.start.holds() || self.cold_startup.is_some()){return;}
        let enabled = self.progress.weather.live
            && !self.progress.weather.fixed
            && !self.menu_loading
            && self.pending_restore.is_none()
            && self.cold_startup.is_none();
        if let Some(stream) = &self.streaming {
            self.live_weather.request(
                self.scene_epoch,
                enabled,
                !self.visibility.hidden(),
                stream.navigation.drive.budget(),
                &self.runtime,
                self.proxy.clone(),
            );
        } else {
            self.live_weather.cancel();
        }
    }
    pub(super) fn weather_status(&self) -> serde_json::Value {
        let mut status = self
            .weather
            .borrow()
            .status(self.progress.weather.conditions());
        status["terraces"]=serde_json::json!({"places":self.terraces.places(),"tables":self.terraces.tables().len(),"detailed":self.terraces.tables().iter().filter(|t|t.close).count()});
        status["birds"]=serde_json::json!({"flocks_groups_total":self.birds.counts(),"seed":self.birds.seed(),"outline_perched_flying":self.gpu.as_ref().and_then(|g|g.renderer.bird_counts())});
        status["chimney_smoke"]=serde_json::json!(self.gpu.as_ref().map(|g|g.renderer.chimney_smoke_status()));
        status["spray"]=self.streaming.as_ref().and_then(|s|s.spray.as_ref().map(|p|p.status(self.scene_epoch,s.index()))).unwrap_or(serde_json::Value::Null);
        status["spray_gpu"]=serde_json::json!(self.gpu.as_ref().and_then(|g|g.renderer.spray_status()));
        status["kind"] = serde_json::json!(self.progress.weather.kind());
        status["live"] = self.progress.weather.live.into();
        status["live_http"] = self.live_weather.status();
        status["fixed"] = serde_json::json!(self.progress.weather.fixed);
        status["ready"] = serde_json::json!(
            self.gpu
                .as_ref()
                .is_some_and(|g| g.renderer.precipitation_ready())
        );
        status["umbrellas"] = self.streaming.as_ref().and_then(|s| {
            let bank = s.umbrellas.as_ref()?;
            let mut picture = bank.status(self.scene_epoch, s.index(), self.camera.map(|c| c.eye));
            let full = self.crowd_visuals.as_ref().and_then(|v| v.donors.as_ref()).is_some_and(|models| {
                self.cycle_visuals.as_ref().and_then(|v| v.donor_models())
                    .is_some_and(|active| std::sync::Arc::ptr_eq(active, models))
                    && self.gpu.as_ref().is_some_and(|g| models.sources.iter()
                        .all(|p| g.renderer.source_civilian_donor_ready_for(&p.source)))
            });
            picture["full_near_avatar_roster"] = full.into();
            Some(picture)
        }).into();
        status["umbrella_gpu"]=serde_json::to_value(self.gpu.as_ref().and_then(|g|g.renderer.umbrella_status())).unwrap();
        status["particle_lamplight"] = true.into();
        status["particle_lamplight_cpu_bytes"]=sop_render::precipitation::LAMP_CPU_BYTES.into();
        status["weather_detail"] = self.graphics_settings.inputs().look.into();
        status["mist_mode"] = self.options.mist_mode.to_string().into();
        status["local_mist"]=self.streaming.as_ref().map(|s|s.local_mist_status(self.scene_epoch)).into();
        status["local_mist_gpu"]=serde_json::to_value(self.gpu.as_ref().map(|g|g.renderer.local_mist_status())).unwrap();
        status["mist_source_view_ready"] = self
            .street_lamps
            .view
            .is_some_and(|view| {
                self.streaming
                    .as_ref()
                    .is_some_and(|stream| stream.ready(view.point[0], view.point[1]))
            })
            .into();
        status["mist_banks_implemented"] = true.into();
        status["local_mist_volumes_implemented"] = true.into();
        status["gpu_buffer_bytes"] = serde_json::json!(sop_render::precipitation::GPU_BUFFER_BYTES);
        status["gpu_texture_bytes"] =
            serde_json::json!(sop_render::precipitation::GPU_TEXTURE_BYTES);
        status
    }
}
