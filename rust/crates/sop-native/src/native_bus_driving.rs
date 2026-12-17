//! Source F / GetIn over actual scheduled Bus/Minibus ownership.
use super::*;
impl App {
    pub(crate) fn bus_takeover(&mut self) -> Result<bool> {
        if !self.bus_active() {
            return Ok(false);
        }
        if self
            .police
            .inspector
            .as_ref()
            .is_some_and(|i| i.core.phase == sop_core::inspector::Phase::Decide)
        {
            return Ok(true);
        }
        let id=self.bus_service.owner.as_ref().and_then(|o|o.ride.vehicle).context("takeover passenger identity")?;
        if self.defer_surface_action(native_surface_exit::Action::Bus(id,native_surface_exit::BusExit::Takeover)){return Ok(true);}
        self.take_scheduled_bus(None)
    }
    pub(crate) fn street_bus_entry(&mut self, id:sop_core::city_identity::CityActorId) -> Result<bool> {
        self.take_scheduled_bus(Some(id))
    }
    fn take_scheduled_bus(&mut self, street:Option<sop_core::city_identity::CityActorId>) -> Result<bool> {
        ensure!(self.options.rapier_r2 && self.player_vehicle.city_id().is_none()
            && self.service_driver().is_none() && !self.traffic_take.active(), "bus driver owner unavailable");
        let owner = self.bus_service.owner.as_ref().context("scheduled bus service absent")?;
        ensure!(self.gpu.as_ref().is_some_and(|g| owner.pictures_ready(&g.renderer) &&
            g.renderer.simple_people_ready() && g.renderer.detailed_avatar_active()),
            "actual bus body and occupant pictures preparing");
        let traffic=self.city_traffic.as_ref().context("actual bus Traffic")?.core_traffic();
        let crashed=street.filter(|&id| self.city_motion.as_ref().and_then(|(m,_)|m.vehicle(id))
            .is_some_and(|v|v.crashed_driver() && sop_core::traffic::CityVehicle::supported_bus_body(&v.car)));
        let permit=if crashed.is_some(){None}else if let Some(id)=street {
            let world=GroundView::new(&self.mvp.as_ref().context("bus world")?.world,self.streaming.as_ref());
            Some(owner.ride.street_driver_permit(traffic,id,&self.game,&world)?)
        } else {
            Some(owner.ride.takeover_permit(traffic)?)
        };
        let id=crashed.unwrap_or_else(||permit.as_ref().unwrap().id());
        let reservation = if crashed.is_some(){None}else{Some(self
            .city_motion
            .as_ref()
            .context("actual bus return owner preparing")?
            .0
            .reserve_city_control_slot(id)
            .map_err(|e| anyhow::anyhow!("bus return: {e:?}"))?)};
        // F deliberately leaves even between stops, exactly before ordinary
        // enterOrExit restricted to this same car. No alternative is selected.
        if street.is_none() && !self.bus_alight(native_surface_exit::BusExit::Takeover)? { return Ok(true); }
        let world = GroundView::new(
            &self.mvp.as_ref().context("actual bus World")?.world,
            self.streaming.as_ref(),
        );
        let v=self.city_motion.as_ref().and_then(|(m,_)|m.vehicle(id)).or_else(||self.city_traffic.as_ref()?.vehicle(id)).context("actual bus after Source leave")?;
        if street.is_none() && !self.game.quick_entry_available(&v.car, &v.support, &world)
        {
            return Ok(true);
        }
        #[cfg(feature="rapier-physics")]
        ensure!(self.r2_prefix.is_none() && self.physics.r2_ridden_ids().any(|key|key==id)
            && v.car.physical.is_none() && v.car.external_motion.is_some_and(|m|
                m.owner==u64::from(self.scene_epoch) && m.wheel_count==4 && m.valid_wheels()
                && self.physics.r2_next_sequence().is_ok_and(|s|m.sequence.checked_add(1)==Some(s))),
            "scheduled bus physical readback preparing");
        if self.player_vehicle.original_present() && self.player_vehicle.retained_transform(native_motion::Key::Foreground).is_none(){
            self.player_vehicle.prepare_original(&mut self.game,&world).map_err(|e|anyhow::anyhow!("bus original: {e:?}"))?;
        }
        self.player_vehicle.preflight_bus_entry(&self.game,v,&world,street.is_none())
            .map_err(|e|anyhow::anyhow!("scheduled bus cabin: {e:?}"))?;
        let graph = &self
            .streaming
            .as_ref()
            .context("actual bus walk graph")?
            .navigation
            .walk;
        let driver = self
            .city_crowd
            .as_mut()
            .context("actual driver shared Crowd preparing")?
            .reserve_bus_driver(graph,self.city_traffic.as_ref().unwrap().mounted_riders()+self.city_motion.as_ref().unwrap().0.mounted_riders(),self.options.stop_waiting)?;
        let (transfer,authority)=if let Some(permit)=permit{
        let (vehicle, authority) = match self
            .city_traffic
            .as_mut()
            .unwrap()
            .take_passenger_bus(permit)
        {
            Ok(v) => v,
            Err(e) => {
                self.city_crowd
                    .as_mut()
                    .unwrap()
                    .cancel_bus_driver_reservation(driver);
                return Err(e.into());
            }
        };
        (reservation.unwrap().attach(vehicle),authority)
        }else{
            let mut transfer=match self.city_motion.as_mut().unwrap().0.take_for_control(id){
                Ok(t)=>t,
                Err(e)=>{self.city_crowd.as_mut().unwrap().cancel_bus_driver_reservation(driver);anyhow::bail!("crashed bus transfer: {e:?}");}
            };
            let authority=transfer.vehicle_mut().take_crashed_bus_driver().expect("preflighted crashed bus driver");
            (transfer,authority)
        };
        let motion = &mut self.city_motion.as_mut().unwrap().0;
        self.bus_service.driver = Some((authority, driver));
        let entry = if street.is_some() {
            self.player_vehicle.enter_street_bus(&mut self.game,transfer,motion,&world)
        } else {self.player_vehicle.enter_scheduled_bus(
            &mut self.game,
            transfer,
            motion,
            &world,
            sop_core::crowd::Look::SOURCE_SELF,
        )};
        if let Err(r)=entry {
            let error = self.player_vehicle.retain_bus_refusal(r);
            anyhow::bail!("preflighted bus takeover changed, actual owner retained: {error:?}");
        }
        self.controlled_appearance = Some(crate::presentation::ControlledAppearance::from_owner(
            &self.game,
            &self.player_vehicle,
        )?);
        self.foreground_bodies = None;
        self.bus_service.takeovers += 1;
        Ok(true)
    }
    pub(crate) fn service_driver(&self) -> Option<&native_crowd::Driver> {
        self.bus_service.driver.as_ref().map(|(_,d)|d)
            .or_else(||self.refuse.driver.as_ref().map(|(_,d)|d))
    }
    pub(crate) fn prepare_bus_eviction(&mut self, dt: f64, cancel: bool) -> Result<bool> {
        if self.traffic_take.active(){return self.prepare_ordinary_eviction(dt,cancel); }
        let Some(driver) = native_refuse_main::driver(&mut self.bus_service,&mut self.refuse) else {
            return Ok(true);
        };
        if cancel {driver.request_cancel();}
        let pulled = if cancel {
            Some(false)
        } else {
            self.game
                .boarding
                .eviction_due(&self.game.car, &self.game.walker, dt)
        };
        let Some(pulled) = pulled else {
            return Ok(true);
        };
        let door = self.game.boarding.play.map(|p| p.door());
        ensure!(door.is_some() || self.game.boarding.direct_driver(),"actual bus driver entry phase absent");
        let world = GroundView::new(
            &self.mvp.as_ref().context("actual driver World")?.world,
            self.streaming.as_ref(),
        );
        let exit = match native_crowd::DriverExit::source_ready(
            &self.game.car, door, pulled, &world, &self.game.walker, &self.game.walker_support,
        )? {
            native_crowd::DriverPlacement::Ready(exit) => exit,
            native_crowd::DriverPlacement::Support(point) => {driver.wait_for_exit(point); return Ok(false);},
        };
        let graph = &self
            .streaming
            .as_ref()
            .context("actual driver walk graph")?
            .navigation
            .walk;
        let season = sop_core::season::Season::at(self.progress.season_day)
            .context("actual driver season")?;
        let wardrobe = sop_core::crowd::Wardrobe {
            cold: season.cold,
            warm: season.shares()[1],
        };
        let crowd = self
            .city_crowd
            .as_mut()
            .context("actual driver shared Crowd")?;
        // A Source spawnAt driver uses the SAME FigureKit stream as other
        // shared civilians. M013's ambient-only admission cannot accept this
        // retained constructor. Require its actual CPU and GPU owners.
        let figure_ready=self.gpu.as_ref().is_some_and(|g|g.renderer.simple_people_ready());
        let model=self.mvp.as_ref().map(|m|&m.avatar);
        let people=&self.people_visuals;
        let cycles=&self.cycle_visuals;
        crowd
            .prepare_bus_driver(
                driver,
                exit,
                graph,
                &world,
                wardrobe,
                &mut || self.random.draw(),
                &mut |p| figure_ready&&model.is_some_and(|model|
                    people.as_ref().is_some_and(|v|v.assets.supports(model,p.appearance.look))
                    ||cycles.as_ref().is_some_and(|v|v.assets.supports(model,p.appearance.look))),
            )
            .map_err(Into::into)
    }
    /// Source evict(false) before takeSeat when neither door is reachable.
    /// Run before R2 snapshot admission, with the original physical vehicle.
    pub(crate) fn finish_direct_driver(&mut self) -> Result<()> {
        let world = GroundView::new(&self.mvp.as_ref().context("driver World")?.world,self.streaming.as_ref());
        let crowd = self.city_crowd.as_mut().context("direct driver Crowd")?;
        if self.traffic_take.active() {
            let driver = self.traffic_take.driver().context("ordinary driver")?;
            self.traffic_take.last_driver = Some(crowd.publish_ordinary_driver(driver,&world,&mut||self.random.draw())?.0);
        } else {
            let driver = native_refuse_main::driver(&mut self.bus_service,&mut self.refuse).context("service driver")?;
            let (id,_) = crowd.publish_bus_driver(driver,&world,&mut||self.random.draw())?;
            if self.refuse.driver.is_some() {self.refuse.last_driver=Some(id);}
            else {self.bus_service.last_driver=Some(id);}
        }
        self.finish_bus_eviction()?;
        ensure!(self.game.seat_after_driver_release(),"direct driver handoff changed");
        self.player_vehicle.reconcile_boarding(&mut self.game,
            &mut self.city_motion.as_mut().context("direct driver motion")?.0)
            .map_err(|e|anyhow::anyhow!("direct seat: {e:?}"))?;
        Ok(())
    }
    pub(crate) fn finish_bus_eviction(&mut self) -> Result<()> {
        if self.traffic_take.active(){self.finish_ordinary_eviction()?;}
        else if let Some((authority,_))=self.bus_service.driver.take(){
            self.player_vehicle.bus_driver_released(authority).map_err(|e|anyhow::anyhow!("bus driver owner: {e:?}"))?;
        }else if let Some((authority,_))=self.refuse.driver.take(){
            self.player_vehicle.refuse_driver_released(authority).map_err(|e|anyhow::anyhow!("Refuse driver owner: {e:?}"))?;
        }else{anyhow::bail!("actual Source cab eviction authority absent");}
        self.commit_carjack_crime()
    }
    pub(crate) fn commit_carjack_crime(&mut self)->Result<()>{
        let stream = self
            .streaming
            .as_ref()
            .context("actual carjack navigation")?;
        let world = GroundView::new(
            &self.mvp.as_ref().context("actual carjack World")?.world,
            Some(stream),
        );
        let camera=self.camera.context("actual carjack camera")?;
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
        let police = self
            .police
            .owner
            .as_mut()
            .context("actual carjack Police")?;
        police.crime(
            sop_core::police::Crime::Carjack,
            [self.game.car.x, self.game.car.y],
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
        Ok(())
    }
    pub(crate) fn bus_cancel_entry(&mut self) -> Result<()> {
        if self.traffic_take.active(){self.traffic_take.request_cancel();if !self.prepare_bus_eviction(0.,true)?{return Ok(());}}
        else if !self.prepare_bus_eviction(0., true)? { return Ok(()); }
        let world = GroundView::new(&self.mvp.as_ref().unwrap().world, self.streaming.as_ref());
        let mut published = None;
        self.game.cancel_boarding_with_driver(|_| {
            let ordinary=self.traffic_take.active();
            let d=if ordinary{self.traffic_take.driver().expect("actual ordinary driver")}else{native_refuse_main::driver(&mut self.bus_service,&mut self.refuse).expect("actual Source cab driver")};
            let crowd=self.city_crowd.as_mut().unwrap();
            let result=if ordinary{crowd.publish_ordinary_driver(d,&world,&mut||self.random.draw())}else{crowd.publish_bus_driver(d,&world,&mut||self.random.draw())};
            match result {
                Ok((id, shared)) => {
                    published = Some(Ok(id));
                    shared
                }
                Err(e) => {
                    published = Some(Err(e));
                    false
                }
            }
        });
        if let Some(id) = published {
            let id=id?;if self.traffic_take.active(){self.traffic_take.last_driver=Some(id);}else if self.refuse.driver.is_some(){self.refuse.last_driver=Some(id);}else{self.bus_service.last_driver=Some(id);}
            self.finish_bus_eviction()?;
        }
        self.player_vehicle
            .reconcile_boarding(&mut self.game, &mut self.city_motion.as_mut().unwrap().0)
            .map_err(|e| anyhow::anyhow!("bus cancellation: {e:?}"))?;
        self.controlled_appearance = None;
        self.foreground_bodies = None;
        Ok(())
    }
}
