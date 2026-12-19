//! Actual source weather/settings, accepted dt, complete terrain/deck/roof inputs.
use crate::{App, Ground, GroundView, native_weather};
use anyhow::{Context, Result, ensure};
/// Index the actual sample centres even when a corner falls outside
/// coverage. Keep empty slots for holes to preserve owner identity.
fn cover_tiles(origin: [f64;2], offset: [f64;2], tile: f64) -> Result<[[i32;2];2]> {
    let cell = |p: f64, axis: usize| -> Result<i32> {
        let v = ((p + offset[axis]) / tile).floor();
        ensure!(v > f64::from(i32::MIN) && v < f64::from(i32::MAX), "weather grid coordinate");
        Ok(v as i32)
    };
    let bounds = [
        [cell(origin[0]+1.,0)?-1, cell(-origin[1]-71.,1)?-1],
        [cell(origin[0]+71.,0)?+1, cell(-origin[1]-1.,1)?+1],
    ];
    let [a,b]=bounds;
    ensure!(sop_world::streaming::TileId(a[0],a[1]).cells_through(sop_world::streaming::TileId(b[0],b[1])).is_some_and(|n|n<=49),"precipitation source cohort bound");
    Ok(bounds)
}
#[cfg(test)]
#[test]
fn cover_includes_partial_edges_and_negative_neighbours() {
    assert_eq!(cover_tiles([-36.,-36.],[0.,0.],250.).unwrap(), [[-2,-2],[1,1]]);
    assert_eq!(cover_tiles([179.,-251.],[0.,0.],250.).unwrap(), [[-1,-1],[2,2]]);
    // Malostranské náměstí, R1203A third person. The south edge needs
    // both outer roof neighbours even when the actor ring drops them.
    let origin=sop_app::precipitation_cover::State::default().sample_origin([-4500.80046,25.48,-3184.47376]);
    assert_eq!(cover_tiles(origin,[17313.84,13069.33],250.).unwrap(),[[50,63],[52,66]]);
    assert!(cover_tiles(origin,[0.,0.],1.).is_err());
    assert!(cover_tiles([f64::NAN,0.],[0.,0.],250.).is_err());
}
impl crate::streaming::Streaming {
    pub(super) fn precipitation_tiles(&self, origin: [f64;2]) -> Result<impl Iterator<Item=sop_world::streaming::TileId> + '_> {
        let index = self.index();
        let [first,last] = cover_tiles(origin,index.origin,index.tile)?;
        Ok((first[0]..=last[0]).flat_map(move |i| (first[1]..=last[1])
            .map(move |j| sop_world::streaming::TileId(i,j)))
            .filter(|&id| self.coverage.contains_tile(id)))
    }
    /// Known complete Source 3x3 roof cohort, not partial rooftop_at's -Infinity.
    pub(crate) fn precipitation_roof(&self, x: f64, y: f64) -> Option<f64> {
        use sop_world::streaming::TileId;
        // Passage audio probes three metres either side of the listener.
        // An off-map probe is definitively open (tiles.ts rooftopAt).
        let Some(home) = self.coverage.at([x, y]) else {
            return (x.is_finite() && y.is_finite()).then_some(f64::NEG_INFINITY);
        };
        let mut top = f64::NEG_INFINITY;
        for i in home.0.saturating_sub(1)..=home.0.saturating_add(1) {
            for j in home.1.saturating_sub(1)..=home.1.saturating_add(1) {
                let id = TileId(i, j);
                // The centre of a clipped last row or column may be off-map.
                if !self.coverage.contains_tile(id) {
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
    fn precipitation_owners(&self,origin:[f64;2])->Result<[Option<std::sync::Weak<sop_world::bounded::World>>;49]>{
        let mut owners=std::array::from_fn(|_|None);
        let index = self.index();
        let [first, last] = cover_tiles(origin, index.origin, index.tile)?;
        let mut next=0;
        for i in first[0]..=last[0]{for j in first[1]..=last[1]{
            let id=sop_world::streaming::TileId(i,j);
            if self.coverage.contains_tile(id){owners[next]=self.cache.resident(id).and_then(|r|r.payload.as_ref()).map(|p|std::sync::Arc::downgrade(&p.world));}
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
    pub(super) fn precipitation_origin(&self) -> Option<[f64;2]> {
        let c = self.progress.weather.conditions();
        if self.options.source_atmosphere && self.render_life_size() && !self.metro_trip.active()
            && (c.rain > 0.01 || c.snow > 0.01) {
            Some(self.weather.borrow().sample_origin(self.camera?.eye))
        } else {
            None
        }
    }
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
            self.statistics.setting("Weather",match choice {
                native_weather::Choice::Automatic=>"auto",
                native_weather::Choice::Live=>"live",
                native_weather::Choice::Fixed(kind)=>sop_app::weather_settings::Choice::Fixed(kind).id(),
            });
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
    pub(super) fn weather_view(&self, camera: sop_core::Camera) -> ([f64;2], f64) {
        // Source camPos drives both banks and the wide box. The rendered
        // target can include shake or point at a TPV chest. Photo replaces
        // only camPos while Metro already owns its own smoothed zoom.
        let target = [camera.target[0], -camera.target[2]];
        if let Some(photo) = self.photo.picture() {
            ([photo.x, photo.y], self.overhead_zoom.height())
        } else if self.metro_trip.trip.is_some() {
            (target, camera.eye[1] - camera.target[1])
        } else {
            self.overhead_zoom.viewpoint(self.scene_epoch)
                .unwrap_or((target, if self.render_life_size() { 100. } else { camera.eye[1] - camera.target[1] }))
        }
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
            let owners=if let Some(stream)=&self.streaming{stream.precipitation_owners(state.sample_origin(camera.eye))?}else{std::array::from_fn(|_|None)};
            let changed = state.owners.iter().zip(&owners).any(|(a, b)| match (a, b) {
                (Some(a), Some(b)) => !std::sync::Weak::ptr_eq(a, b),
                (None, None) => false,
                _ => true,
            });
            let revision = u64::from(self.scene_epoch);
            if changed {
                state.owners = owners;
                state.refresh_owners(camera.eye,revision);
            }
            state.update_cover(camera.eye, revision, |x, y| {
                let stream = self.streaming.as_ref()?;
                // tiles.ts rainSurface outside the map has no roof, no levels
                // and terrainAt = 0. A missing resident inside still holds.
                if stream.coverage.at([x,y]).is_none() {
                    Some(0.)
                } else {
                    stream.precipitation_top(x, y)
                }
            })?;
        }
        gpu.renderer
            .precipitation_cover(&state.pixels, state.published)?;
        let (point, height) = self.weather_view(camera);
        let ground = self.camera_ground_height(camera)
            .filter(|_| world.terrain_height(point[0], point[1]).is_finite());
        let Some(ground) = ground else {
            gpu.renderer.clear_chimney_smoke();
            state.pending = true;
            return Ok(packet);
        };
        let radius = height
            * (camera.fov.to_radians() / 2.).tan()
            * 1f64.hypot(extent.aspect64())
            + 15.;
        let mist_origin = self.streaming.as_ref()
            .filter(|stream| stream.ready(point[0], point[1]))
            .map(|_| ([point[0], ground, -point[1]], radius));
        let view=sop_render::precipitation::View{camera,extent:[extent.width(),extent.height()],aspect:extent.aspect(),street,ground,radius,time:state.time,cover:state.cover};
        let packet=packet.with_native_roof_snow(conditions.snow)?;
        let sky=self.sky_state.as_ref().context("weather actual sky")?;
        if let Some(stream)=&self.streaming{let cold=sop_core::season::Season::at(self.progress.season_day).context("chimney actual season")?.cold;gpu.renderer.stage_chimney_smoke(stream.index(),self.scene_epoch,&view,detail.smoke(cold),conditions.storm,sky)?;}
        let volume=if self.mist_tune.mode==sop_render::local_mist::Mode::Volume&&conditions.mist>0.01&&gpu.renderer.local_mist_ready(){
            if let (Some(stream),Some((point,radius)))=(&self.streaming,mist_origin){stream.local_mist_packet(self.scene_epoch,[point[0],point[2]],(radius,self.mist_tune.banks()),state.time,&gpu.renderer)?}else{None}
        }else{if let Some(stream)=&self.streaming{stream.clear_local_mist();}None};
        packet.with_precipitation(sop_render::precipitation::Input::at_centre_with_sheets(view,conditions,sky,height,point,self.mist_tune.sheets())?.with_mist_origin(mist_origin)?.with_volume(&view,conditions.mist,sky,self.scene_epoch,volume,self.mist_tune.volume())?)
    }
    pub(super) fn poll_live_weather(&mut self) {
        // Source startscreen.ts offers one Prague report without changing
        // Clear or blocking play. Scripted clocks and direct launches skip it.
        if self.start.holds() && self.start.screen.phase()==sop_app::start::Phase::Choosing {
            if !self.start.weather_requested && !self.options.scripted && !self.options.launch.weather_linked()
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
        if let (Some(stream),Some(origin)) = (&self.streaming,self.precipitation_origin())
            && let Ok(tiles) = stream.precipitation_tiles(origin) {
            let missing: Vec<_> = tiles.filter(|&id| stream.cache.resident(id)
                .is_none_or(|r| r.payload.is_none())).collect();
            status["cover_source"]=serde_json::json!({"origin":origin,"missing":missing});
        }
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
        status["mist_mode"] = self.mist_tune.mode.to_string().into();
        status["local_mist"]=self.streaming.as_ref().map(|s|s.local_mist_status(self.scene_epoch)).into();
        status["local_mist_gpu"]=serde_json::to_value(self.gpu.as_ref().map(|g|g.renderer.local_mist_status())).unwrap();
        status["mist_source_view_ready"] = self.camera.is_some_and(|camera| {
            let (point, _) = self.weather_view(camera);
            self.streaming.as_ref().is_some_and(|stream| stream.ready(point[0], point[1]))
        }).into();
        status["mist_banks_implemented"] = true.into();
        status["local_mist_volumes_implemented"] = true.into();
        status["gpu_buffer_bytes"] = serde_json::json!(sop_render::precipitation::GPU_BUFFER_BYTES);
        status["gpu_texture_bytes"] =
            serde_json::json!(sop_render::precipitation::GPU_TEXTURE_BYTES);
        status
    }
}
