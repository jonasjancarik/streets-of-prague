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
    pub(super) fn tram_tip_right(&mut self) -> Result<bool> {
        if self.profile_frame_pending() { return Ok(false); }
        let Some(owner)=self.tram_service.owner.as_mut() else {return Ok(false)};
        let Some(v)=owner.ride.vehicle.and_then(|id|owner.service.actor_mut(id)) else {return Ok(false)};
        let Some(d)=v.manual.as_mut() else {return Ok(false)};
        let Some(c)=d.t15.as_mut() else {return Ok(false)};
        let open=d.doors || owner.passengers.open_pending();
        let closing=c.tip_right(v.speed,open,d.locked);
        if let Some(sound)=&self.sound {
            sound.tram_key(crate::audio::TramKey::Cap);
        }
        if closing {
            // Operate the same circuit without animating a second hand
            // pressing the red button on the other side of the cab.
            self.tram_driver_key(KeyCode::KeyX)?;
        }
        Ok(closing)
    }
    pub(super) fn tram_panel_action(&mut self, button:sop_render::tram_service::cab::Button) -> Result<()> {
        use sop_render::tram_service::cab::Button::*;
        if self.profile_frame_pending() {return Ok(());}
        let Some(owner)=self.tram_service.owner.as_mut() else {return Ok(())};
        let Some(v)=owner.ride.vehicle.and_then(|id|owner.service.actor_mut(id)) else {return Ok(())};
        let Some(d)=v.manual.as_mut() else {return Ok(())};
        let Some(c)=d.t15.as_mut() else {return Ok(())};
        use sop_core::trams::t15::{Channel,DisplayKey,Exterior,Page,Supply};
        c.feedback(button as u8+1);
        let p=&mut c.panel;
        let kmh=v.speed*3.6;
        if button==RailRelease {p.demand_s=0.;}
        if matches!(button,BatteryOn|BatteryOff) {
            // A release between two fixed ticks still separates two presses.
            p.startup.key=sop_core::trams::t15::BatteryKey::Released;
            p.startup.held_s=0.;
        }
        if (p.supply==Supply::Disconnected || p.starting()) &&
           !matches!(button,BatteryOn|BatteryOff|Emergency|CabDoorClose|Close|Armrest|SeatRaise|SeatLower)
           && !(button==CabDoorToggle && p.cab_open) {return Ok(());}
        if !p.apex_powered() && matches!(button,
            Announce|RailAnnounce|ApexAnnounce|ApexDispatch|ApexMenu|ApexStop|ApexDestination|
            Distress|ApexTraffic|ApexVehicle|ApexOperations) {
            return Ok(());
        }
        if let Some(sound)=&self.sound {
            use crate::audio::TramKey;
            sound.tram_key(match button {
                BellPedal | SandPedal => TramKey::Pedal,
                Volume => TramKey::Preview,
                Emergency | Rescue | BatteryOn | BatteryOff | Intercom | Armrest | SeatRaise | SeatLower => TramKey::Latch,
                Open | First | Close | Release | RailRelease | RailAnnounce | CabDoorToggle | TurnLeft | TurnRight | Sander | Bell | Grip | Flash => TramKey::Cap,
                _ => TramKey::Membrane,
            });
        }
        if button==Close {p.cab_open=false;}
        if button==Reset && p.alarm.ringing_s>0. {
            p.alarm.ringing_s=0.;
            return Ok(());
        }
        if matches!(button,Reset|Help|Volume) {p.gauges();}
        match button {
            BatteryOn => {} // Protected contact sampled on every physics step.
            BatteryOff => p.power(Supply::Disconnected,v.speed),
            SystemOff => p.power(Supply::Off,v.speed),
            Standby => p.power(Supply::Standby,v.speed),
            Traction => p.power(Supply::Traction,v.speed),
            HeatGlass|HeatMirrors|HeatFoot => p.heat(button as usize-HeatGlass as usize),
            Intercom=>if matches!(p.supply,Supply::Traction|Supply::Standby) {p.intercom.toggle();},
            ClimatePower=>p.equipment.toggle(),
            ClimateMode=>p.equipment.next_mode(),
            ClimateFan=>if p.equipment.enabled {p.equipment.fan=(p.equipment.fan+1)%4;},
            ClimateVents=>if p.equipment.enabled {p.equipment.vents=(p.equipment.vents+1)%4;},
            ClimateFresh=>if p.equipment.enabled {p.equipment.recirculate=!p.equipment.recirculate;},
            ClimateDown | ClimateUp=>p.equipment.offset(if button==ClimateDown {-1}else{1}),
            SalonLamps=>p.equipment.backup_lamps=!p.equipment.backup_lamps,
            SalonAuto=>p.equipment.salon_auto=!p.equipment.salon_auto,
            CollectorUp | CollectorDown=>p.equipment.request_collector(button==CollectorUp,v.speed,p.supply),
            OisReset=>if v.speed==0. && p.supply!=Supply::Off {
                p.equipment.reboot=2.5;
                p.announcement=0.;
                p.terminal=0;
                p.end_radio();
            },
            Armrest => p.chair.toggle_arm(v.speed),
            SeatRaise | SeatLower => p.chair.raise(button==SeatRaise,v.speed),
            FootUp => p.footrest=(p.footrest+1).min(4),
            FootDown => p.footrest=p.footrest.saturating_sub(1),
            CabDoorOpen | CabDoorClose | CabDoorToggle => {
                let open=button==CabDoorOpen || (button==CabDoorToggle && !p.cab_open);
                c.request_cab(open,v.speed);
            }
            Volume => {p.volume=(p.volume+1)%4;p.volume_left=2.;}
            Help => p.help=!p.help,
            PointCoast | PointThrow => {
                if !p.point_pulse(button==PointThrow) {return Ok(());}
                // Scheduled runs keep their booked path. Free driving uses
                // the same real graph and next switch as A/D.
                if d.duty.is_none(){
                    let turn=if button==PointCoast{0}else{
                        d.options.iter().find(|o|o.turn!=d.preference).map_or(0,|o|o.turn)
                    };
                    d.choose(turn);
                }
            }
            Single => p.sweep.single(),
            Dim | Bright => {
                p.lamp_level=(p.lamp_level+if button==Bright {1}else{-1}).clamp(-3,3);
            }
            Day => p.night=!p.night,
            Brightness => {
                p.automatic=false;
                c.brightness=if c.brightness==3 {-3}else{c.brightness+1};
            }
            AutoBrightness => p.automatic=!p.automatic,
            Test => p.lamp_test=2.,
            Left | Right => p.right=button==Right,
            West | East | Up | Down => {
                if let Some((axis,delta))=button.mirror_step() {p.adjust(axis,delta);}
            }
            // The drive page owns keys 5 and 8, even in the read-only
            // traction view. Never set an invisible speed or camera here.
            Forty if p.page==Page::Drive => p.toggle_pair(v.speed),
            Minus if p.page==Page::Drive => p.confirm_hp(v.speed),
            Ten | Fifteen | Twenty | Thirty | Forty | Fifty => {
                p.select_speed([10,15,20,30,40,50][button as usize-Ten as usize]);
            }
            // Soft keys 7 and 8 change their legends and jobs at walking speed.
            Plus | Minus if p.page==Page::Camera => p.adjust_monitors(button==Plus,v.speed),
            Plus | Minus if kmh>5. => p.trim_speed(kmh,if button==Plus {1}else{-1}),
            Plus => p.next_auto(),
            Minus => p.next_display(v.speed),
            Functions => p.display(DisplayKey::Functions,v.speed),
            CameraLeft | CameraRight => {
                p.next_pair(usize::from(button==CameraRight),kmh,d.doors||d.locked);
            }
            PageUp => p.display(DisplayKey::Up,v.speed),
            PageDown => p.display(DisplayKey::Down,v.speed),
            Trip => p.display(DisplayKey::Trip,v.speed),
            Enter => p.display(DisplayKey::Enter,v.speed),
            Reset => {p.limit=0;p.help=false;p.volume_left=0.;}
            Hazard => p.hazards=!p.hazards,
            Fog => {
                if p.exterior!=Exterior::Off {p.fog=!p.fog;}
            }
            Grip => {} // Continuous travel is owned by pointer capture.
            Flash => p.flash_lights(),
            LightsOff => {p.exterior=Exterior::Off;p.high_beam=false;p.flash=0.;p.fog=false;}
            Position => {p.exterior=Exterior::Position;p.high_beam=false;p.flash=0.;}
            Dipped => {p.exterior=Exterior::Dipped;p.high_beam=false;p.flash=0.;}
            Beam => {p.exterior=Exterior::Dipped;p.high_beam=!p.high_beam;p.flash=0.;}
            ShadeUp => p.shade_target=p.shade_target.saturating_sub(1),
            ShadeDown => p.shade_target=(p.shade_target+1).min(4),
            WiperOff | Intermittent | Slow | Fast => p.sweep.select(button as u8-WiperOff as u8),
            Wash => p.sweep.wash(),
            CabOff | CabHalf | CabFull | CabReading => p.cabin=button as u8-CabOff as u8,
            TurnLeft | TurnRight => {
                let side=if button==TurnLeft {-1}else{1};
                p.turn=if p.turn==side {0}else{side};
            }
            Announce | RailAnnounce | ApexAnnounce => {if d.duty.is_some(){p.announcement=4.;}}
            Distress => p.request_channel(Channel::Priority),
            ApexTraffic => {
                let idle = p.radio.channel == Channel::Idle;
                p.request_channel(Channel::Traffic);
                if idle && p.radio.channel == Channel::Traffic {
                    self.tram_service.obstruction.call(v.id);
                }
            }
            ApexVehicle => p.request_channel(Channel::Vehicle),
            ApexOperations => p.request_channel(Channel::Operations),
            ApexDispatch => p.dispatch_menu(),
            ApexMenu | ApexStop | ApexDestination => {
                let page=if button==ApexDestination {3} else {1};
                p.terminal=if p.terminal==page {0} else {page};
            }
            RailOne | RailTwo => p.rail_button(if button==RailOne {1}else{2}),
            Sander | SandPedal => {if p.supply==Supply::Traction {p.sand.press();}}
            Bell | BellPedal => {self.tram_driver_key(KeyCode::KeyQ)?;}
            // The second action represents twisting the head to release.
            // Neither C nor releasing the keyboard brake unlatches either.
            Emergency => c.emergency_latched=!c.emergency_latched || v.speed>0.,
            Rescue => {
                if c.rescue(v.speed) {self.tram_driver_key(KeyCode::KeyQ)?;}
            }
            Automatic => {
                if let Some(run)=&mut d.duty {run.automatic=!run.automatic;}
            }
            // Door commands are directional. A second click on Open must
            // never start the warning while a passenger is still entering.
            Release => return self.tram_door_command(button),
            Open | First if !d.doors && !d.locked && !owner.passengers.open_pending() && v.speed==0. => {
                return self.tram_door_command(button);
            }
            Close if d.duty.as_ref().is_some_and(|r|r.held!=0) => {
                d.duty.as_mut().unwrap().request_close();
            }
            Open if d.duty.as_ref().is_some_and(|r|r.closing>0.) => {
                return self.tram_door_command(button);
            }
            Close if d.doors || owner.passengers.open_pending() => {self.tram_driver_key(KeyCode::KeyX)?;}
            Open if d.doors => {
                if let Some(run)=&mut d.duty {
                    run.released=0;
                    run.demand=false;
                    run.begin_exchange();
                }
            }
            Open | First | RailRelease | Close => {}
        }
        Ok(())
    }
    fn tram_door_command(&mut self, button:sop_render::tram_service::cab::Button) -> Result<()> {
        self.statistics.did(crate::native_statistics::Event::Doors);
        let owner = self.tram_service.owner.as_mut().unwrap();
        let crowd = self.city_crowd.as_mut().context("tram doors Crowd")?;
        let id = owner.ride.vehicle.unwrap();
        if button == sop_render::tram_service::cab::Button::Release {
            owner.open_doors(button,crowd,&mut || self.random.draw())?;
            return Ok(());
        }
        if owner.passengers.cancel_unused(&mut owner.service,crowd)? {return Ok(());}
        let Some(d)=owner.service.actor_mut(id).and_then(|v|v.manual.as_mut()) else {return Ok(());};
        let run=d.duty.as_mut();
        if owner.passengers.vehicle.is_some() || owner.passengers.open_pending() {
            if let Some(run) = run && owner.passengers.vehicle.is_some() {
                run.request_close();
            } else {
                owner.passengers.close(&mut owner.service, crowd)?;
            }
        } else {
            owner.open_doors(button,crowd,&mut || self.random.draw())?;
        }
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
                let owner=self.tram_service.owner.as_mut().unwrap();
                if owner.ride.vehicle.and_then(|id|owner.service.actor(id))
                    .and_then(|v|v.manual.as_ref()).is_some_and(|d| !d.doors && d.t15.is_some_and(|c|
                        c.panel.supply==sop_core::trams::t15::Supply::Disconnected || c.panel.starting())) {
                    return Ok(true);
                }
                let run=owner.ride.vehicle.and_then(|id|owner.service.actor_mut(id))
                    .and_then(|v|v.manual.as_mut()).and_then(|d|d.duty.as_mut());
                if let Some(r)=run && r.held!=0 {
                    r.request_close();
                }else {
                    self.tram_door_command(sop_render::tram_service::cab::Button::Open)?;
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
