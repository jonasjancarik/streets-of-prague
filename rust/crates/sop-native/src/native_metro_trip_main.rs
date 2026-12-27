//! Narrow application composition for the Source paid Metro consumer. No Travel
//! replacement, new movement/boarding, or mission/wallet authority lives here.
use crate::{
    App, Event, GroundView, native_metro_arrival,
    native_metro_trip::{Key, Phase},
    native_motion,
};
use anyhow::{Context, Result, ensure};
use sop_core::play::Ground;
use winit::keyboard::KeyCode;
impl App {
    pub(super) fn maybe_prepare_metro_trip(&mut self) {
        let (Some(mvp), Some(stream), Some(metro)) = (&self.mvp, &self.streaming, &self.metro)
        else {
            return;
        };
        if !self.options.traffic || !self.options.crowd || !self.options.source_atmosphere {
            return;
        }
        let field = self.source_crowd.field.clone();
        if self.options.stream && !self.options.foundation && field.is_none() { return; }
        let prepared = if let Some(field) = field {
            self.metro_trip.request_with_footfall(self.scene_epoch, metro.prepared().catalogue.clone(),
                &stream.navigation.walk, Some(field))
        } else { self.metro_trip.request(self.scene_epoch, metro.prepared().catalogue.clone(), &stream.navigation.walk) };
        let request = match prepared {
            Ok(r) => r,
            Err(e) => {
                tracing::warn!(%e,"Metro preparation refused");
                return;
            }
        };
        let Some((key, work)) = request else {
            return;
        };
        let _ = mvp;
        let path = self.options.data.clone();
        let proxy = self.proxy.clone();
        self.runtime.spawn(async move {
            let result = async {
                let assets = crate::assets::Assets::new(&path)?;
                let (work, m, p, r) = work.fetch(&assets).await?;
                tokio::task::spawn_blocking(move || work.run(m, p, r))
                    .await
                    .context("Metro worker join")
            }
            .await;
            let _ = proxy.send_event(Event::MetroTripReady(key, result));
        });
    }
    pub(super) fn prepare_metro_trip_gpu(&mut self) {
        let Some(p) = self.metro_trip.prepared.as_ref() else {
            return;
        };
        let Some(gpu) = &mut self.gpu else {
            return;
        };
        if gpu.renderer.metro_ride_admission(&p.geometry).is_ok() {
            return;
        }
        if self
            .metro_trip
            .gpu_owner
            .as_ref()
            .is_some_and(|o| o.current(&gpu.renderer))
            && self.metro_trip.gpu_error.is_some()
        {
            return;
        }
        self.metro_trip.gpu_owner = Some(gpu.renderer.owner_stamp());
        let result = self
            .runtime
            .block_on(gpu.renderer.prepare_metro_ride(&p.geometry))
            .and_then(|b| gpu.renderer.install_metro_ride(b, &p.geometry));
        self.metro_trip.gpu_error = result.err().map(|e| format!("{e:#}"));
    }
    pub(super) fn metro_trip_ready(&self) -> bool {
        self.metro_trip_readiness().is_ok()
    }
    /// The diagnostic is derived from the exact entry proof, never a second gate.
    fn metro_trip_readiness(&self) -> std::result::Result<(), &'static str> {
        // Never abandon a retained solve or a pending ownership transfer.
        if !self.metro_trip.active() && (self.profile_frame_pending()
            || self.cycle_take.active() || self.taxi.interaction_held()) {
            return Err("surface_continuation");
        }
        let (
            Some(p),
            Some(metro),
            Some(stream),
            Some(mvp),
            Some(gpu),
            Some(crowd),
            Some(traffic),
            Some((_motion, bridge)),
        ) = (
            self.metro_trip.prepared.as_ref(),
            self.metro.as_ref(),
            self.streaming.as_ref(),
            self.mvp.as_ref(),
            self.gpu.as_ref(),
            self.city_crowd.as_ref(),
            self.city_traffic.as_ref(),
            self.city_motion.as_ref(),
        )
        else {
            return Err("owners_unavailable");
        };
        if !p.owns(
            &mvp.world.index,
            &stream.navigation.walk,
            &metro.prepared().catalogue,
        ) {
            return Err("prepared_owner");
        }
        if gpu.renderer.metro_ride_admission(&p.geometry).is_err() {
            return Err("renderer_admission");
        }
        match crowd.preflight_arrival(&stream.navigation.walk) {
            Ok(true) => {}
            Ok(false) => return Err("crowd_pending"),
            Err(_) => return Err("crowd_fault"),
        }
        match traffic.preflight_arrival_release() {
            Ok(true) => {}
            Ok(false) => return Err("traffic_population_pending"),
            Err(_) => return Err("traffic_fault"),
        }
        if self.player_vehicle.original_present() && bridge
            .retained_transform(native_motion::Key::Foreground)
            .is_none()
        {
            return Err("original_body_pose");
        }
        Ok(())
    }
    pub(super) fn nearby_metro_station(&self) -> Option<usize> {
        if self.metro_trip.active()
            || self.tram_service.active()
            || self.game.driving
            || self.game.boarding.active()
            || !crate::native_interaction::street_level(&self.game)
        {
            return None;
        }
        let metro = self.metro.as_ref()?;
        let mut station = None;
        let mut gap = 5.;
        for (i, p) in metro.placements().rows().iter().enumerate() {
            if p.gone {
                continue;
            }
            let dx = p.point[0] - self.game.walker.x;
            let dy = p.point[1] - self.game.walker.y;
            if dx.abs() >= gap || dy.abs() >= gap { continue; }
            let d = dx.hypot(dy);
            if d < gap {
                gap = d;
                station = Some(metro.prepared().catalogue.entrances()[i].station);
            }
        }
        station
    }

    pub(super) fn try_metro_entry(&mut self) -> Result<bool> {
        let Some(station) = self.nearby_metro_station() else {
            return Ok(false);
        };
        if !self.metro_trip_ready() {
            self.metro_trip.hold = Some("The metro is preparing");
            return Ok(true);
        }
        let name = self.metro_trip.prepared.as_ref().map(|p| p.network.stations()[station].name.clone());
        if let Some(name) = name && self.try_metro_walk(&name)? { return Ok(true); }
        self.open_metro_trip(station)
    }
    pub(super) fn open_metro_trip(&mut self, station: usize) -> Result<bool> {
        let p = self.metro_trip.prepared.as_ref().unwrap();
        let gpu = self.gpu.as_ref().unwrap();
        let ready = gpu.renderer.metro_ride_admission(&p.geometry)?;
        let mvp = self.mvp.as_ref().unwrap();
        let world = GroundView::new(&mvp.world, self.streaming.as_ref());
        ensure!(
            world.ready(self.game.walker.x, self.game.walker.y),
            "Metro entrance support is preparing"
        );
        let h = self
            .game
            .walker_support
            .view(&world)
            .height(self.game.walker.x, self.game.walker.y);
        self.metro_trip.open(
            self.scene_epoch,
            station,
            [self.game.walker.x, self.game.walker.y],
            h,
            self.overhead_zoom.factor(),
            &mut self.progress,
            &ready,
        )?;
        self.statistics.did(crate::native_statistics::Event::MetroEntrance);
        self.pistol.clear();self.keys.clear();
        self.keyboard_keys.clear();
        self.pad.suspend();self.street_touch.cancel();
        self.input = Default::default();
        Ok(true)
    }
    pub(super) fn metro_action(&mut self, key: Key, repeat: bool) -> Result<bool> {
        if !self.metro_trip.active() {
            return Ok(false);
        }
        ensure!(
            !self.menu_loading
                && self.pending_restore.is_none()
                && !self.pause_menu.is_open()
                && !self.audio_settings.is_open()
                && !self.first_person_settings.is_open(),
            "Metro input is held by a menu"
        );
        if self.metro_trip.needs_inspector(key)&&!self.inspector_no_ticket()?{self.metro_trip.inspector_preparing();return Ok(true);}
        let mvp = self
            .mvp
            .as_ref()
            .context("Metro actual world unavailable")?;
        let world = GroundView::new(&mvp.world, self.streaming.as_ref());
        let prepared = self
            .metro_trip
            .prepared
            .as_ref()
            .context("Metro prepared owner absent")?;
        let ready = self
            .gpu
            .as_ref()
            .and_then(|g| g.renderer.metro_ride_admission(&prepared.geometry).ok());
        self.metro_trip.key(
            key,
            repeat,
            &mut self.progress,
            &world,
            ready.as_ref(),
            &mut || self.transit_random.wait(),
        )?;
        if self.metro_trip.phase() == Some(Phase::Arriving) {
            self.tick_metro_trip(0.)?;
        }
        if !self.metro_trip.active()&&let Some(i)=&mut self.police.inspector{i.cancel_trip();}
        self.input = Default::default();
        self.refresh(0.);
        Ok(true)
    }
    pub(super) fn metro_key(&mut self, code: KeyCode, repeat: bool) -> Result<bool> {
        if !self.metro_trip.active() {
            return Ok(false);
        }
        let key = match code {
            KeyCode::KeyW | KeyCode::ArrowUp => Some(Key::Up),
            KeyCode::KeyS | KeyCode::ArrowDown => Some(Key::Down),
            KeyCode::KeyA | KeyCode::ArrowLeft => Some(Key::Left),
            KeyCode::KeyD | KeyCode::ArrowRight => Some(Key::Right),
            KeyCode::KeyE | KeyCode::Enter | KeyCode::Space => Some(Key::Confirm),
            KeyCode::Escape | KeyCode::Backspace => Some(Key::Back),
            KeyCode::Digit1 => Some(Key::Ticket1),
            KeyCode::Digit2 => Some(Key::Ticket2),
            KeyCode::Digit3 => Some(Key::Ticket3),
            KeyCode::Digit4 => Some(Key::Ticket4),
            KeyCode::Digit5 => Some(Key::Without),
            _ => None,
        };
        if let Some(key) = key {
            self.metro_action(key, repeat)?;
        }
        Ok(true)
    }
    pub(super) fn tick_metro_trip(&mut self, dt: f64) -> Result<bool> {
        if !self.metro_trip.active() {
            return Ok(false);
        }
        if let Some(fault) = &self.metro_trip.fault {
            anyhow::bail!("Metro: {fault}");
        }
        self.leave_metro_for_trip();
        let dt = if self.game.paused || self.suspended || self.occluded {
            0.
        } else {
            dt
        };
        ensure!(dt.is_finite() && (0. ..=0.05).contains(&dt),"Metro real dt");
        if dt > 0. {
            self.begin_passenger_frame(dt)?;
            // main.ts suppresses simulate() underground, but still decays
            // street fast-wait, updates an ordered taxi and samples weather
            // against the clock BEFORE the train advances it. Metro owns
            // input, so no brake/fast request carries over from the street.
            let (scale, _) = crate::native_transit_input::wait_frame(
                self.tram_service.wait_scale, dt, None, self.taxi.coming(), false, 0.,
            );
            self.tram_service.wait_scale = scale;
            self.tram_service.waiting_for_tram = false;
            self.taxi_frame(dt, false, &mut crate::streaming::PassengerAhead::default())?;
            self.update_weather_conditions(dt * scale, dt)?;
            self.weather.borrow_mut().advance(dt)?;
        }
        let mvp = self.mvp.as_ref().context("Metro actual world absent")?;
        let stream = self
            .streaming
            .as_ref()
            .context("Metro graph owner absent")?;
        let world = GroundView::new(&mvp.world, self.streaming.as_ref());
        let by_train = self.metro_trip.trip.as_ref().is_some_and(|t|t.by_train());
        let result = (|| -> Result<bool> {
            if let Some(station) = self.metro_trip.tick_after_wallet(&mut self.progress, &world, dt)? {
                self.ticket_notice.metro_station(station);
            }
            self.ticket_notice.advance(dt);
            if self.metro_trip.phase() != Some(Phase::Arriving) {
                return Ok(false);
            }
            if let Some(i)=&mut self.police.inspector{i.reset_for_teleport();}
            native_metro_arrival::step_with_services(
                &mut self.metro_trip,
                &mut self.game,
                &stream.navigation,
                &stream.coverage,
                &world,
                Some(stream),
                self.city_crowd
                    .as_mut()
                    .context("Metro Crowd owner absent")?,
                self.city_traffic
                    .as_mut()
                    .context("Metro traffic owner absent")?,
                &mut || self.random.draw(),
                &mut |traffic,game| {
                    let (motion,_) = self.city_motion.as_mut().context("Metro arrival motion")?;
                    let mut base = self.player_vehicle.bodies(game);
                    crate::native_loose_life::release_arrival(traffic, &mut self.fire, self.police.owner.as_mut(),
                        &mut self.medical, &mut self.refuse, self.missions.as_ref(), motion, &mut base)
                },
            )
        })();
        match result {
            Ok(arrived) => {
                if arrived {
                    if self.overhead_zoom.viewpoint(self.scene_epoch).is_some() {
                        let w=&self.game.walker;
                        let z=self.game.walker_support.view(&world).height(w.x,w.y);
                        self.overhead_zoom.cut_centre(self.scene_epoch,[w.x,w.y],Some(z))?;
                    }
                    self.street.clear();
                    if !by_train && let Some(police)=&mut self.police.owner{police.wanted.metro_arrival();}
                    self.statistics.did(if by_train {crate::native_statistics::Event::TrainArrival} else {crate::native_statistics::Event::MetroArrival});
                    self.ticket_notice.metro_station(self.metro_trip.destination_name()?);
                    let dodging=self.metro_trip.take_dodging_arrival().context("Metro actual completion receipt absent")?;
                    if let Some(i)=&mut self.police.inspector{i.arrived(dodging,dodging.then(||self.transit_random.check()),[self.game.walker.x,self.game.walker.y])?;}else{ensure!(!dodging,"actual inspector owner absent");}
                    self.native_follow
                        .reset()
                        .map_err(|e| anyhow::anyhow!("Metro follow reset: {e:?}"))?;
                    self.eye_camera = Default::default();
                    self.camera = None;
                    if let Some((motion, bridge)) = &mut self.city_motion {
                        let mut bodies = self.player_vehicle.bodies(&mut self.game);
                        let traffic = self.city_traffic.as_mut().unwrap();
                        if let Some(contacts) = &mut self.cycle_contacts {
                            bridge
                                .refresh_poses_owned_with_cycles(
                                    motion,
                                    traffic,
                                    &mut bodies,
                                    &world,
                                    contacts,
                                )
                                .map_err(|e| {
                                    anyhow::anyhow!("Metro retained body extraction: {e:?}")
                                })?;
                        } else {
                            bridge
                                .refresh_poses_owned(motion, traffic, &mut bodies, &world)
                                .map_err(|e| anyhow::anyhow!("Metro body extraction: {e:?}"))?;
                        }
                    }
                    let camera = self.game.camera(&world, 0.);
                    if let Some((view, crowd)) =
                        self.crowd_visuals.as_mut().zip(self.city_crowd.as_ref())
                    {
                        view.update(crowd, camera, 0.)?;
                    }
                }
                Ok(true)
            }
            Err(e) => {
                self.metro_trip.fault = Some(format!("{e:#}"));
                Err(e)
            }
        }
    }
    pub(super) fn metro_save_footer(&self) -> Option<&'static str> {
        let lang=self.pause_menu.status().language;
        let cs=lang==sop_app::persistence::preferences::Lang::Cs;
        let pad=self.pad.using_pad();
        if self.exit_after_source==Some(self.scene_epoch) {
            Some(match (cs,pad) {
                (true,true)=>"Dokončuji uložení - B zrušit odchod",
                (false,true)=>"Finishing save - B cancel exit",
                _=>crate::native_game_hud::Save::FinishingExit.label(cs),
            })
        } else if self.manual_after_source==Some(self.scene_epoch) {
            Some(crate::native_game_hud::Save::Queued.label(cs))
        } else {
            use crate::native_game_hud::Save;
            match Save::from_message(&self.saves.message) {
                status @ (Save::StorageFull|Save::Failed|Save::Saving|Save::Disabled)=>Some(status.label(cs)),
                _=>None,
            }
        }
    }
    pub(super) fn refresh_metro_picture(&mut self, advance_camera: bool, dt: f64) -> Result<()> {
        if advance_camera
            && self.metro_trip.trip.is_some()
            && let Some(mut c) = self.metro_trip.camera(
                dt,
                &mut self.overhead_zoom,
                self.game.view != sop_core::play::View::Overhead,
            )?
        {
            c.up=self.compass.advance(false,None,dt)?;
            Self::camera_shake_step(dt,&mut self.camera_shake,&mut self.camera_jitter,
                &mut self.camera_random,Some(&mut c));
            self.camera = Some(c);
        }
        if advance_camera && let Some(camera) = self.camera {
            let sky = crate::lighting::sky_with_policy_view(
                &self.progress,
                self.render_life_size(),
                self.render_life_size(),
                self.launched.elapsed().as_secs_f64(),
                camera.eye[1] - camera.target[1],
                (self.graphics_settings.inputs().look, self.picture_tune.grade(),self.mist_tune.haze()), self.graphics_settings.inputs().view,
            )?;
            self.lighting_state = Some(sky.lighting);
            self.sky_state = Some(sky);
        }
        let Some(p) = self.metro_trip.prepared.as_ref() else {
            return Ok(());
        };
        let Some(gpu) = &mut self.gpu else {
            return Ok(());
        };
        if gpu.renderer.metro_ride_admission(&p.geometry).is_ok() {
            gpu.renderer
                .update_metro_ride(&p.geometry, self.metro_trip.frame()?)?;
        }
        Ok(())
    }
    pub(super) fn metro_trip_status(&self) -> serde_json::Value {
        let mut status = self.metro_trip.status();
        status["interior"] = self.metro_walk_status();
        status["transit_random"] = self.transit_random.status();
        status["fares"] = self.metro_trip.fare_status(&self.progress.wallet);
        status["requested"] = self.streaming.is_some().into();
        let readiness = self.metro_trip_readiness();
        status["ready"] = readiness.is_ok().into();
        status["readiness"] = readiness.err().into();
        status["render"] = self
            .gpu
            .as_ref()
            .and_then(|g| g.renderer.metro_ride_status())
            .map_or(serde_json::Value::Null, |s| {
                serde_json::to_value(s).unwrap()
            });
        status
    }
}
