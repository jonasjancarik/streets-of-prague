//! Cold startup-stock and existing metadata-union adapters. No tick or live mover.
use crate::*;

/// Only diagnostic resume replays the pre-load population. The save and
/// subsequent live tile constructors must continue to use their own clocks.
pub(super) fn parking_night(
    civil: &civil_time::PragueClock,
    replay: Option<i64>,
    current: bool,
) -> Result<bool> {
    let Some(ms) = replay else { return Ok(current) };
    Ok(sop_core::clock::Clock::new(Default::default(), civil.at_millis(ms)?.time).night())
}

pub(super) fn prepare_starter(
    stock: &mut native_startup_stock::State,
    nav: &navigation::Navigation,
    ids: &sop_core::city_identity::CityIds,
    world: &impl sop_core::play::Ground,
    random: &mut sop_core::random::SessionRandom,
) -> Result<Option<sop_core::traffic::CityVehicle>> {
    let p = stock
        .starter_pose()
        .context("Source startup Bike pose absent")?;
    let car =
        sop_core::driving::Car::from_two_wheel(sop_core::two_wheel::Kind::Bike, p[0], p[1], p[2])
            .context("Source startup Bike profile")?;
    let mut support = sop_core::support::Support::default();
    if stock.starter_kept() { support.track(world, p[0], p[1]); }
    let prepared = sop_core::traffic::StartupBike::prepare(
        nav.drive.budget(),
        ids,
        car,
        support,
        stock.starter_kept(),
    )?;
    let before = random.draws();
    let bike = prepared.construct(ids, &mut || random.draw())?;
    stock.record_starter(bike.as_ref(), [before, random.draws()]);
    Ok(bike)
}

pub(super) fn attach_starter(
    motion: &mut Option<(
        native_motion::NativeMotion,
        native_motion_bridge::NativeMotionBridge,
    )>,
    starter: Option<sop_core::traffic::CityVehicle>,
    world: &impl sop_core::play::Ground,
    budget: &sop_core::network::GraphBudget,
    memory: native_motion::MotionStorage,
) -> Result<()> {
    if motion.is_none() {
        *motion = Some((
            native_motion::NativeMotion::with_storage(Default::default(), memory)
                .map_err(|e| anyhow::anyhow!("startup Motion: {e:?}"))?,
            native_motion_bridge::NativeMotionBridge::new(budget)
                .map_err(|e| anyhow::anyhow!("startup Bridge: {e:?}"))?,
        ));
    }
    if let Some(bike) = starter {
        motion
            .as_mut()
            .unwrap()
            .0
            .insert_startup_bike(bike, world)
            .map_err(|r| anyhow::anyhow!("startup Bike admission: {:?}", r.error))?;
    }
    Ok(())
}

impl App {
    pub(super) fn cycle_consumers_requested(&self) -> bool {
        self.options.cycles || self.options.stream && !self.options.foundation
    }
    pub(super) fn startup_pending(&self) -> bool {
        // Taking pending_restore only transfers ownership. The placeholder
        // remains unpublished until population and the auto write commit.
        self.cold_startup.is_some()
            || self.pending_restore.is_some()
            || self.menu_candidate.as_ref().is_some_and(|candidate| candidate.startup)
    }
    /// Publish only a complete fresh, unpublished Source scene. No synthetic
    /// Resume, save document, world tick or population constructor is involved.
    pub(super) fn maybe_commit_cold_startup(&mut self) -> Result<()> {
        let Some(target) = self.cold_startup else {
            return Ok(());
        };
        if !self.startup_stock_ready()? || !self.cycle_resources_ready() || !self.tram_cold_ready()
        {
            return Ok(());
        }
        if self.options.crowd && self.options.stream && !self.options.foundation {
            return self.maybe_commit_source_cold_startup(target);
        }
        let stream = self
            .streaming
            .as_ref()
            .context("startup streaming absent")?;
        let mvp = self.mvp.as_ref().context("startup World absent")?;
        let world = GroundView::new(&mvp.world, Some(stream));
        let ids = if let Some(ids)=self.parking.candidate_ids(self.scene_epoch,target){ids.clone()}else{match &self.city_ids {
            Some(ids) => ids.clone(),
            None => sop_core::city_identity::CityIds::new(stream.navigation.drive.budget(), 1024)?,
        }};
        let mut game = Game::default();
        game.view = self.game.view;
        let stock = self
            .startup_stock
            .as_mut()
            .context("startup selection absent")?;
        anyhow::ensure!(stock.ready(stream.index(),&stream.navigation,u64::from(self.scene_epoch),target,&world)?,"Source startup readiness changed");
        let foot = stock.foot().context("Source startup foot absent")?;
        game.walker.x = foot[0];
        game.walker.y = foot[1];
        game.walker.h = stock.heading().context("Source startup heading absent")?;
        game.refresh_support(&world);
        let mut people = native_person_contacts::NativePersonContacts::new(Default::default())?;
        let mut random = self.random;
        let trams =
            self.construct_tram_candidate(self.scene_epoch, &self.progress.clock, &mut random)?;
        let stock = self.startup_stock.as_mut().unwrap();
        self.parking.initialize_departures(self.scene_epoch,&mut random)?;
        ids.source_loose_append_room(2)?;
        let mut player=stock.prepare_source(stream.index(),&stream.navigation,(u64::from(self.scene_epoch),target),&mut game,&world,&mut random)?;
        player.publish_source_original(&mut game,&ids).map_err(|e|anyhow::anyhow!("Source Original membership: {e:?}"))?;
        let starter = prepare_starter(stock, &stream.navigation, &ids, &world, &mut random)?;
        let mut motion = None;
        attach_starter(&mut motion, starter, &world, stream.navigation.drive.budget(), native_motion::MotionStorage::cache(&stream.cache,Default::default()).map_err(|e|anyhow::anyhow!("Motion CPU credit: {e:?}"))?)?;
        let mut traffic = native_traffic::NativeTraffic::new(
            &stream.navigation.drive,
            ids.clone(),
            Default::default(),
        )?;
        let mut contacts = native_motion_bridge::cycles::NativeCycleContacts::new(
            stream.navigation.drive.budget(),
        )?;
        let crowd = native_crowd::NativeCrowd::new_with_capacity(
            &stream.navigation.walk,
            ids.clone(),
            usize::from(self.options.crowd),
            8,
        )?;
        self.parking.bind_queries(stream,self.scene_epoch,&mut traffic,&mut people)?;
        self.parking.omit_startup_overlap(self.scene_epoch,&player,&game)?;
        {
            let (body, bridge) = motion.as_mut().unwrap();
            bridge
                .refresh_poses_owned_with_cycles(
                    body,
                    &mut traffic,
                    &mut player.bodies(&mut game),
                    &world,
                    &mut contacts,
                )
                .map_err(|e| anyhow::anyhow!("startup poses: {e:?}"))?;
        }
        let poses = presentation::ForegroundPoses::new(
            mvp,
            presentation::HatchInput::from_game(&game, self.progress.clock.night()),
        )?;
        let _ = poses.avatar_packet(mvp)?;
        self.game = game;
        self.player_vehicle = player;
        self.city_ids = Some(ids);
        self.city_traffic = Some(traffic);
        self.city_motion = motion;
        self.city_crowd = Some(crowd);
        self.cycle_contacts = Some(contacts);
        self.person_contacts = Some(people);
        self.random = random;
        self.tram_service.publish_candidate(trams);
        self.poses = Some(poses);
        self.startup_stock.as_mut().unwrap().commit();
        self.cold_startup = None;
        self.parking.publish(self.scene_epoch,self.city_ids.as_ref().unwrap(),self.streaming.as_mut())?;self.street_lamps.parking_live_epoch(self.scene_epoch);
        self.source_crowd.publish_support(self.scene_epoch)?;
        Ok(())
    }
    pub(super) fn startup_stock_ready(&mut self) -> Result<bool> {
        if !self.tram_cold_ready() {
            return Ok(false);
        }
        if !self.options.stream || self.options.foundation {
            return Ok(true);
        }
        let (target, kind, epoch) = if let Some(resume) = &self.pending_restore {
            (
                resume.target,
                if resume.is_cycle() || resume.is_owned_four_wheel() {
                    native_startup_stock::Kind::Owned
                } else {
                    native_startup_stock::Kind::SavedFoot
                },
                u64::from(
                    self.scene_epoch
                        .checked_add(1)
                        .context("startup scene lifetime exhausted")?,
                ),
            )
        } else if let Some(target) = self.cold_startup {
            (
                target,
                native_startup_stock::Kind::FreshFoot,
                u64::from(self.scene_epoch),
            )
        } else {
            return Ok(true);
        };
        let stream = self
            .streaming
            .as_ref()
            .context("geographic startup stock requires streaming")?;
        let mvp = self.mvp.as_ref().context("startup stock World absent")?;
        if self.startup_stock.as_ref().is_none_or(|s| {
            s.kind() != kind || !s.matches(stream.index(), &stream.navigation, epoch, target)
        }) {
            self.startup_stock = Some(native_startup_stock::State::with_kind(
                stream.index(),
                &stream.navigation,
                &stream.coverage,
                epoch,
                target,
                kind,
            )?);
        }
        if self.startup_stock.as_ref().unwrap().wanted().iter().any(|&tile|
            !stream.cache.resident(tile).is_some_and(|r|r.payload.is_some() && stream.navigation.owns_world(r.ticket))) {
            return Ok(false);
        }
        if stream.index().is_source_anywhere()&&self.startup_stock.as_ref().unwrap().wanted().iter().any(|t|!stream.cache.playable(*t)){
            return Ok(false);
        }
        let linked=kind==native_startup_stock::Kind::FreshFoot && self.scene_epoch==1
            && self.start.place.link()==Some(target)
            && (!self.start.screen.is_open()||self.start.screen.place()==sop_app::start::Place::Link);
        let spot=self.options.location.spot_heading().filter(|_|linked);
        self.startup_stock.as_mut().unwrap().set_spot(spot);
        let ready=self.startup_stock.as_mut().unwrap().ready(
            stream.index(),
            &stream.navigation,
            epoch,
            target,
            &GroundView::new(&mvp.world, Some(stream)),
        )?;
        if !ready{return Ok(false);}
        let replay = (kind != native_startup_stock::Kind::FreshFoot)
            .then_some(self.options.profile_population_time_ms).flatten();
        let night = parking_night(&self.civil_clock, replay, self.progress.parking_night)?;
        if !self.poll_parking_constructors(u32::try_from(epoch)?,target,night)?{return Ok(false);}
        if self.options.crowd {self.poll_source_constructors(u32::try_from(epoch)?,target,kind)}else{Ok(true)}
    }
}
