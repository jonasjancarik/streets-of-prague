//! Ordinary F/X/Q and the actual Source driver exit/crime transaction.
use super::*;
#[derive(Clone,Copy)]
pub(crate) struct Target{pub epoch:u32,pub id:sop_core::trams::TramId,pub region:Option<[[f64;2];2]>}
pub(crate) struct Takeover {
    epoch: u32,
    id: sop_core::trams::TramId,
    drive: sop_core::trams::manual::Drive,
    start: f64,
    driver: native_crowd::Driver,
    exit: native_crowd::DriverExit,
    speed: f64,
    crime: [f64; 2],
    cursor:Option<sop_core::crowd::SpawnAtCursor>,
    region:Option<[[f64;2];2]>,
    _memory:sop_core::network::GraphMemory,
}
impl Takeover {
    pub(crate) fn support_region(&self)->Option<[[f64;2];2]>{self.region}
    pub(crate) fn pending(&self) -> Option<&sop_core::crowd::Person> {
        self.driver.pending()
    }
}
impl App {
    pub(super) fn cancel_tram_takeover(&mut self) {
        self.tram_service.takeover_requested = None;
        if let Some(t) = self.tram_service.takeover.take()
            && let Some(c) = &mut self.city_crowd
        {
            c.cancel_bus_driver_reservation(t.driver);
        }
    }
    pub(super) fn tram_takeover(&mut self) -> Result<bool> {
        if !self.tram_service.active()
            || self
                .tram_service
                .owner
                .as_ref()
                .is_some_and(|o| o.driving())
            || self
                .police
                .inspector
                .as_ref()
                .is_some_and(|i| i.core.phase == sop_core::inspector::Phase::Decide)
        {
            self.tram_service.takeover_requested=None;return Ok(false);
        }
        if self.tram_service.takeover.is_some() {
            return Ok(true);
        }
        let id=self.tram_service.owner.as_ref().unwrap().ride.vehicle.unwrap();
        let target=Target{epoch:self.scene_epoch,id,region:None};
        if self.tram_service.takeover_requested.is_some_and(|t|t.epoch!=target.epoch||t.id!=target.id){self.tram_service.takeover_requested=None;return Ok(false);}
        if self.tram_service.frame_pending() {
            self.tram_service.takeover_requested = Some(target);
            return Ok(true);
        }
        if self.city_crowd.as_ref().is_none_or(|c|c.tram_available()==0||c.pending().is_some()){
            self.tram_service.takeover_requested=Some(target);self.tram_service.hold=Some("tram_circulation_capacity");return Ok(true);
        }
        let owner = self.tram_service.owner.as_ref().unwrap();
        let actor = owner.ride.actual(&owner.service)?;
        let id = actor.id;
        let cab = actor.parts[0];
        let mid = actor.parts[1];
        let speed = actor.speed;
        let stream = self
            .streaming
            .as_ref()
            .context("tram takeover navigation")?;
        let world = GroundView::new(
            &self.mvp.as_ref().context("tram takeover World")?.world,
            Some(stream),
        );
        let mut side = [cab.angle.sin(), -cab.angle.cos()];
        let point = |side: [f64; 2]| [cab.x + side[0] * 1.8, cab.y + side[1] * 1.8];
        let first = point(side);
        let bounds=|p:[f64;2]|[[p[0]-0.3,p[1]-0.3],[p[0]+0.3,p[1]+0.3]];
        if !world.ready_region(bounds(first)){self.tram_service.takeover_requested=Some(Target{region:Some(bounds(first)),..target});return Ok(true);}
        if sop_core::play::foot_blocked(&world, first[0], first[1]) {
            side = [-side[0], -side[1]];
        }
        let point = point(side);
        if !world.ready_region(bounds(point)){self.tram_service.takeover_requested=Some(Target{region:Some(bounds(point)),..target});return Ok(true);}
        let exit = native_crowd::DriverExit {
            point,
            side,
            forward: [cab.angle.cos(), cab.angle.sin()],
            shared: false,
            pulled: false,
        };
        let (drive, start) = self
            .tram_service
            .owner
            .as_mut()
            .unwrap()
            .prepare_takeover(stream.navigation.drive.budget())?;
        let memory=stream.navigation.drive.budget().reserve_memory(std::mem::size_of::<Takeover>()+std::mem::size_of::<Target>())?;
        let driver = self
            .city_crowd
            .as_mut()
            .context("tram takeover Crowd")?
            .reserve_tram_driver(&stream.navigation.walk)?;
        self.tram_service.takeover_requested=None;
        self.tram_service.takeover = Some(Takeover {
            epoch: self.scene_epoch,
            id,
            drive,
            start,
            driver,
            exit,
            speed,
            crime: [mid.x, mid.y],cursor:None,region:None,_memory:memory,
        });
        self.finish_tram_takeover()?;
        Ok(true)
    }
    pub(super) fn finish_tram_takeover(&mut self) -> Result<bool> {
        let Some(t) = self.tram_service.takeover.as_mut() else {
            return Ok(true);
        };
        anyhow::ensure!(
            t.epoch == self.scene_epoch
                && self
                    .tram_service
                    .owner
                    .as_ref()
                    .is_some_and(|o| o.ride.vehicle == Some(t.id) && !o.driving()),
            "tram takeover scope changed"
        );
        let stream = self.streaming.as_ref().context("tram driver navigation")?;
        let world = GroundView::new(
            &self.mvp.as_ref().context("tram driver World")?.world,
            Some(stream),
        );
        let season = sop_core::season::Season::at(self.progress.season_day)
            .context("actual tram driver season")?;
        let wardrobe = sop_core::crowd::Wardrobe {
            cold: season.cold,
            warm: season.shares()[1],
        };
        let figure_ready = self
            .gpu
            .as_ref()
            .is_some_and(|g| g.renderer.simple_people_ready());
        let model = self.mvp.as_ref().map(|m| &m.avatar);
        let people = &self.people_visuals;
        let cycles = &self.cycle_visuals;
        let ready = self
            .city_crowd
            .as_mut()
            .context("tram driver Crowd")?
            .prepare_tram_driver(
                &mut t.driver,&mut t.cursor,&mut t.region,
                t.exit,
                &stream.navigation.walk,
                &world,
                wardrobe,
                &mut || self.random.draw(),
                &mut |p| {
                    figure_ready
                        && model.is_some_and(|m| {
                            people
                                .as_ref()
                                .is_some_and(|v| v.assets.supports(m, p.appearance.look))
                                || cycles
                                    .as_ref()
                                    .is_some_and(|v| v.assets.supports(m, p.appearance.look))
                        })
                },
            )?;
        if !ready {
            return Ok(false);
        }
        let mut t = self.tram_service.takeover.take().unwrap();
        self.tram_service
            .owner
            .as_mut()
            .unwrap()
            .commit_takeover(t.drive, t.start)?;
        let driver = self.city_crowd.as_mut().unwrap().publish_tram_driver(
            &mut t.driver,
            t.speed,
            &world,
            &mut || self.random.draw(),
        )?;
        self.tram_service.owner.as_mut().unwrap().last_driver=Some(driver);
        self.tram_service.permit = None;
        self.tram_service.ride_at = None;
        if let Some(i) = &mut self.police.inspector {
            i.cancel_trip();
        }
        let camera=self.camera.context("tram theft camera")?;
        let aspect=self.window.as_ref().map_or(1.,|w|{let s=w.inner_size();s.width.max(1)as f64/s.height.max(1)as f64});
        let (centre,radius)=self.street_lamps.city_view(self.scene_epoch,camera,self.overhead_zoom.offscreen_radius(camera.fov,aspect)?);
        let env = native_police_main::Environment {
            world: &world,
            stream,
            signals: self.signal_head_placement.as_ref(),
            clock: self.progress.clock.t,
            centre,
            radius,
            nearby: self.police.nearby.as_ref(),
        tracks:self.police.tracks.as_ref(),
        };
        self.police
            .owner
            .as_mut()
            .context("tram theft Police")?
            .crime(
                sop_core::police::Crime::StealTram,
                t.crime,
                None,
                &env,
                self.city_traffic.as_mut().unwrap(),
                &mut self.city_motion.as_mut().unwrap().0,
                self.city_crowd.as_ref().unwrap(),
                &stream.navigation,
                &stream.coverage,
                self.visibility_loss,
                &mut || self.random.draw(),
            )?;
        self.ticket_notice.tram_taken(self.pause_menu.status().language);
        tracing::info!(?driver,tram=?t.id,"actual Source tram taken over");
        self.native_follow
            .reset()
            .map_err(|e| anyhow::anyhow!("tram driver camera: {e:?}"))?;
        Ok(true)
    }
    pub(super) fn tram_panel_action(&mut self, button:sop_render::tram_service::cab::Button) -> Result<()> {
        use sop_render::tram_service::cab::Button::*;
        if self.profile_frame_pending() {return Ok(());}
        let Some(owner)=self.tram_service.owner.as_mut() else {return Ok(())};
        let Some(v)=owner.ride.vehicle.and_then(|id|owner.service.actor_mut(id)) else {return Ok(())};
        let Some(d)=v.manual.as_mut() else {return Ok(())};
        let Some(c)=d.t15.as_mut() else {return Ok(())};
        c.feedback(button as u8+1);
        // Door commands are directional. A second click on Open must
        // never start the warning while a passenger is still entering.
        let key=match button {
            Dim => {c.brightness=(c.brightness-1).max(-3);None}
            Bright => {c.brightness=(c.brightness+1).min(3);None}
            Bell => Some(KeyCode::KeyQ),
            Emergency => {c.emergency_latched=true;None}
            Reset if v.speed==0. => {c.emergency_latched=false;None}
            Open if !d.doors && !d.locked && !owner.passengers.open_pending()=>Some(KeyCode::KeyX),
            Close if d.doors => Some(KeyCode::KeyX),
            Cancel if owner.passengers.open_pending()=>Some(KeyCode::KeyX),
            Cancel | Open if d.doors => {
                if let Some(run)=&mut d.duty {run.warning=0.;}
                None
            }
            _=>None,
        };
        if let Some(key)=key {self.tram_driver_key(key)?;}
        Ok(())
    }
    pub(super) fn tram_driver_key(&mut self, key: KeyCode) -> Result<bool> {
        if matches!(key, KeyCode::KeyX | KeyCode::KeyQ) && self.profile_frame_pending() {
            let id = self.tram_service.owner.as_ref().and_then(|o| o.ride.vehicle)
                .context("missing manual tram identity")?;
            return self.retain_tram_button(id, key);
        }
        match key {
            KeyCode::KeyE => {
                self.tram_interact()?;
            }
            KeyCode::KeyX => {
                self.statistics.did(crate::native_statistics::Event::Doors);
                let owner = self.tram_service.owner.as_mut().unwrap();
                let crowd = self.city_crowd.as_mut().context("tram doors Crowd")?;
                if owner.passengers.vehicle.is_some()||owner.passengers.open_pending() {
                    if let Some(run) = owner.ride.vehicle.and_then(|id| owner.service.actor_mut(id))
                        .and_then(|v| v.manual.as_mut()).and_then(|d| d.duty.as_mut())
                        && owner.passengers.vehicle.is_some()
                    {
                        if run.warning == 0. { run.warning = 3.; }
                    } else {
                        owner.passengers.close(&mut owner.service, crowd)?;
                    }
                } else {
                    owner.passengers.open(
                        &mut owner.service,
                        owner.ride.vehicle.unwrap(),
                        crowd,
                        &mut || self.random.draw(),
                    )?;
                }
            }
            KeyCode::KeyQ => {
                let owner = self.tram_service.owner.as_mut().unwrap();
                let v = owner
                    .service
                    .actor_mut(owner.ride.vehicle.unwrap())
                    .unwrap();
                v.ring = Some(
                    v.ring
                        .unwrap_or(0)
                        .checked_add(1)
                        .context("tram bell identity")?,
                );
                self.horn_gameplay.bell(u64::from(self.scene_epoch));
            }
            KeyCode::KeyW
            | KeyCode::KeyS
            | KeyCode::KeyA
            | KeyCode::KeyD
            | KeyCode::ArrowUp
            | KeyCode::ArrowDown
            | KeyCode::ArrowLeft
            | KeyCode::ArrowRight
            | KeyCode::Space => {}
            _ => return Ok(false),
        }
        Ok(true)
    }
}
