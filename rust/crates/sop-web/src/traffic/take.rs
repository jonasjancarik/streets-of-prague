//! Browser host adapter for the same linear Native ordinary-driver cursor.
use super::*;
use anyhow::Context;
use sop_app::road_motion::Key;
use sop_core::{
    city_identity::CityActorId,
    play::{Game, Ground},
};
impl City {
    pub fn cancel_cycle_command(&mut self,scene:&sop_physics::Scene)->Result<()>{
        if !self.cycle_take.active(){return Ok(())}
        ensure!(self.pending.is_none()&&!scene.r2_pending_contacts(),"actual unconsumed cycle E phase");
        self.cycle_take.cancel(&mut self.crowd)?;self.held=false;self.control=None;self.wait=None;Ok(())
    }
    #[allow(clippy::too_many_arguments,reason="Actual E selection, one Scene, shared picture/ground owners and the session cursor")]
    pub fn interact(
        &mut self,
        physics: &mut crate::rapier::State,
        mvp: &sop_app::mvp::Mvp,
        game: &mut Game,
        world: &impl Ground,
        roads: &crate::van::Assets,
        r: &sop_render::Renderer,
        random:&mut SessionRandom,
        original_exit:&mut Option<sop_app::road_player::FallOut>,
    ) -> Result<bool> {
        if !physics.credit_ready(){self.wait=Some("capturing_worker_shape_credit");return Ok(false);}

        if self.wanted.police_mut().is_some_and(|p|p.cancel_take()){ensure!(self.pending.is_none()&&!physics.scene.r2_pending_contacts(),"Police E cancellation before sole solve");self.held=false;self.control=None;self.wait=None;self.witness_support=None;return Ok(true);}
        if self.cycle_take.active(){self.cancel_cycle_command(&physics.scene)?;return Ok(true);}
        ensure!(
            !self.held && self.pending.is_none() && !physics.scene.r2_pending_contacts(),
            "E waits for the current actual Source step"
        );
        let owner = physics.owner.as_mut().context("same city player owner")?;
        if self.take.active() {
            if game.boarding.direct_driver() { return Ok(true); }
            self.take.request_cancel();
            return Ok(true);
        }
        if owner.player.city_id().is_some() {
            if game.car.two_wheel().is_some(){
                owner.outcome=Some(owner.player.quick_exit(game,&mut owner.motion,world,sop_app::road_player::ExitCause::Exit).map_err(|e|anyhow::anyhow!("same actual cycle exit: {e:?}"))?);return Ok(true);
            }
            return owner.interact(game, world, roads, r);
        }
        // The on-foot selector deliberately returns None while seated or in
        // GetIn. Original has no City lease, so its exit/cancel must reach the
        // same Core cabin authority before that selector (as Native does).
        if owner.player.original_present() && (game.driving || game.boarding.active()) {
            *original_exit=owner.player.original_immediate_exit(game,world)
                .map_err(|e|anyhow::anyhow!("startup car exit: {e:?}"))?;
            return Ok(original_exit.is_some() || game.interact(world));
        }
        let bags=if self.carried.carried().is_some(){&[][..]}else{self.contacts.bags()};
        let police=self.wanted.police().context("same ready Police E provider")?;
        let choice=owner.player.interaction_choice_with_external(game,&owner.motion,&self.runtime.traffic,world,bags,&self.carried,police.owner.cars().iter().map(|c|&c.vehicle)).map_err(|e|anyhow::anyhow!("actual Source E selection: {e:?}"))?;
        let selected=match choice{
            sop_app::road_player::InteractionChoice::Vehicle(key)=>key,
            sop_app::road_player::InteractionChoice::Bag(action)=>{
                ensure!(r.ground_bags_ready(),"actual Source bag pictures");
                match action{sop_app::road_player::BagAction::Take(id)=>self.contacts.take_bag(id,&mut self.carried)?,sop_app::road_player::BagAction::PutDown=>{let w=&game.walker;self.contacts.put_down_bag(&mut self.carried,[w.x+w.h.cos()*0.7,w.y+w.h.sin()*0.7],w.h,world)?;}}
                return Ok(true);
            }
        };
        if let Some(Key::City(id)) = selected {
            let police=self.wanted.police().and_then(|p|p.owner.vehicle(id)).or_else(||self.runtime.traffic.vehicle(id)).or_else(||owner.motion.vehicle(id));
            if let Some(point)=police.filter(|v|v.police_body_key().is_some()).map(|v|[v.car.x,v.car.y]){
                if !physics.scene.r2_ridden_ids().any(|key|key==id){return Ok(false);}
                let _=point;
                let police=self.wanted.police_mut().context("same selected Police owner")?;
                let vehicle=police.owner.vehicle(id).or_else(||self.runtime.traffic.vehicle(id)).or_else(||owner.motion.vehicle(id)).context("same chosen Police car")?;
                // Retain the actual selected full key. No crew/lease/RNG/body
                // changes occur until this exact choice is ready before solve.
                let choice=crate::police::take::Pending::new(self.epoch,vehicle,game);
                police.pending_take=Some(choice);
                return Ok(true);
            }
            if self.runtime.traffic.ordinary_driver_candidate(id) {
                return self.take_ordinary(id, physics, mvp, game, world, roads, r);
            }
            if self.runtime.traffic.vehicle(id).is_some_and(|v|v.car.two_wheel().is_some()){
                ensure!(r.city_cycles_ready()&&self.view.as_ref().is_some_and(|v|r.city_ridden_wheels_ready(&v.assets.bodies))&&r.detailed_avatar_active()&&r.simple_people_ready()&&r.ground_bags_ready(),"actual cycle/rider/box pictures preparing");
                ensure!(physics.scene.r2_ridden_ids().any(|key|key==id),"actual selected cycle awaits finite authority");
                if owner.player.original_present()&&owner.player.retained_transform(Key::Foreground).is_none(){owner.player.prepare_original(game,world).map_err(|e|anyhow::anyhow!("actual Original before cycle entry: {e:?}"))?;}
                let v=self.runtime.traffic.vehicle(id).expect("same chosen real cycle");
                let next=physics.scene.r2_next_sequence().map_err(|e|anyhow::anyhow!("actual cycle E Scene sequence: {e:?}"))?;
                ensure!(v.car.external_motion.is_some_and(|m|m.owner==self.epoch&&m.sequence.checked_add(1)==Some(next)&&m.wheel_count==2&&m.valid_wheels()),"actual current cycle readback");
                owner.player.preflight_cycle_entry(game,v,world,sop_core::crowd::Look::SOURCE_SELF).map_err(|e|anyhow::anyhow!("actual cycle entry: {e:?}"))?;
                return self.cycle_take.begin(u32::try_from(self.epoch)?,next-1,v,&self.ids,&owner.motion,&mut self.crowd,&self.contacts,&self.roads.walk,[game.walker.x,game.walker.y],random);
            }
        }
        if let Some(Key::City(id)) = selected {
            let vehicle = owner
                .motion
                .vehicle(id)
                .context("actual selected loose road car")?;
            ensure!(
                roads.request().admits(&vehicle.car)||vehicle.car.two_wheel().is_some(),
                "actual selected road body capability"
            );
            if vehicle.car.two_wheel().is_some(){
                ensure!(r.city_cycles_ready()&&self.view.as_ref().is_some_and(|v|r.city_ridden_wheels_ready(&v.assets.bodies))&&r.detailed_avatar_active()&&r.ground_bags_ready(),"actual cycle body/SELF/box pictures");
                owner.player.interact_selected_cabin(game,&mut owner.motion,world,selected,sop_core::crowd::Look::SOURCE_SELF,&mut|v|v.car.two_wheel().is_some()).map_err(|e|anyhow::anyhow!("actual vacant cycle E: {e:?}"))?;
                owner.player.source_box_after_mount(game,&mut self.carried).map_err(|e|anyhow::anyhow!("actual mounted courier box: {e:?}"))?;
                owner.player.advance_presentation(game,0.).map_err(|e|anyhow::anyhow!("actual SELF ride clock: {e:?}"))?;
                owner.adopt_cycle_picture(game)?;return Ok(true);
            }
            let class = vehicle
                .car
                .four_wheel()
                .context("actual loose road profile")?
                .class;
            let matrix =
                sop_core::presentation::car_transform(&vehicle.car, &vehicle.support, world)
                    .map_err(|e| anyhow::anyhow!("actual loose entry support: {e:?}"))?
                    .render_matrix_f64();
            sop_render::near_city_cars::player::preflight_seat(
                &roads.near,
                mvp.driver_seats
                    .as_ref()
                    .context("actual SELF seat donor")?,
                class,
                matrix,
            )?;
            let picture = r.near_city_motion(&roads.near, id)?.unwrap_or(
                sop_render::near_city_cars::player::ControlledMotion::new(&roads.near, id, class)?,
            );
            let action = owner
                .player
                .interact_selected_cabin(
                    game,
                    &mut owner.motion,
                    world,
                    selected,
                    sop_core::crowd::Look::SOURCE_SELF,
                    &mut |v| roads.request().admits(&v.car),
                )
                .map_err(|e| anyhow::anyhow!("actual loose entry: {e:?}"))?;
            if owner.player.city_id() == Some(id) {
                owner.adopt_picture(game, &roads.near, Some(picture))?;
            }
            return Ok(!matches!(
                action,
                sop_app::road_player::CabinAction::Progress(
                    sop_app::road_player::CabinProgress::None
                )
            ));
        }
        let action = owner
            .player
            .interact_selected_cabin(
                game,
                &mut owner.motion,
                world,
                selected,
                sop_core::crowd::Look::SOURCE_SELF,
                &mut |_| false,
            )
            .map_err(|e| anyhow::anyhow!("actual Original E: {e:?}"))?;
        // The shared selector returns Hatch to let the host run the SAME
        // ordinary Core boarding action (as native Main does). Merely reporting
        // that selection as success never starts its door/approach animation.
        use sop_app::road_player::{CabinAction, CabinProgress, MountAction};
        match action {
            CabinAction::Legacy(MountAction::Hatch) => Ok(game.interact(world)),
            CabinAction::Legacy(MountAction::None)
            | CabinAction::Progress(CabinProgress::None) => Ok(false),
            CabinAction::ImmediateExit(outcome) => {
                owner.outcome = Some(outcome);
                Ok(true)
            }
            CabinAction::Legacy(MountAction::Mounted(_)) | CabinAction::Progress(_) => Ok(true),
        }
    }
    #[allow(
        clippy::too_many_arguments,
        reason = "Existing Source boarding preflight over the actual Scene/body/driver resources"
    )]
    fn take_ordinary(
        &mut self,
        id: CityActorId,
        physics: &mut crate::rapier::State,
        mvp: &sop_app::mvp::Mvp,
        game: &mut Game,
        world: &impl Ground,
        roads: &crate::van::Assets,
        r: &sop_render::Renderer,
    ) -> Result<bool> {
        let owner = physics
            .owner
            .as_mut()
            .context("same actual takeover owner")?;
        ensure!(
            !self.take.active()
                && !game.driving
                && !game.boarding.active()
                && owner.player.city_id().is_none(),
            "finish actual boarding first"
        );
        ensure!(
            roads.ready(r) && r.simple_people_ready() && r.detailed_avatar_active(),
            "actual car/driver pictures preparing"
        );
        ensure!(
            physics.scene.r2_ridden_ids().any(|key| key == id),
            "actual chosen car awaits finite admission"
        );
        if owner.player.original_present()
            && owner.player.retained_transform(Key::Foreground).is_none()
        {
            owner
                .player
                .prepare_original(game, world)
                .map_err(|e| anyhow::anyhow!("actual Original preparation: {e:?}"))?;
        }
        let v = self
            .runtime
            .traffic
            .vehicle(id)
            .context("same actual chosen Traffic car")?;
        ensure!(
            v.car.physical.is_none()
                && v.car.external_motion.is_some_and(|m| m.owner == self.epoch
                    && m.wheel_count == 4
                    && m.valid_wheels()
                    && physics
                        .scene
                        .r2_next_sequence()
                        .is_ok_and(|s| m.sequence.checked_add(1) == Some(s))),
            "actual current sole-step body readback"
        );
        owner
            .player
            .preflight_ordinary_entry(game, v, world, sop_core::crowd::Look::SOURCE_SELF)
            .map_err(|e| anyhow::anyhow!("actual ordinary door: {e:?}"))?;
        sop_render::near_city_cars::dents::Dents::from_car(&v.car).validate()?;
        let class = v
            .car
            .four_wheel()
            .context("actual ordinary road profile")?
            .class;
        ensure!(
            roads.request().admits(&v.car),
            "actual ordinary Source body bank"
        );
        let matrix = sop_core::presentation::car_transform(&v.car, &v.support, world)
            .map_err(|e| anyhow::anyhow!("actual entry support: {e:?}"))?
            .render_matrix_f64();
        sop_render::near_city_cars::player::preflight_seat(
            &roads.near,
            mvp.driver_seats.as_ref().context("actual SELF seat")?,
            class,
            matrix,
        )?;
        let picture = r.near_city_motion(&roads.near, id)?.unwrap_or(
            sop_render::near_city_cars::player::ControlledMotion::new(&roads.near, id, class)?,
        );
        let memory = crate::native_traffic_take::State::reserve(&self.graph)?;
        let reservation = owner
            .motion
            .reserve_city_control_slot(id)
            .map_err(|e| anyhow::anyhow!("actual return slot: {e:?}"))?;
        let mounted = self.runtime.traffic.mounted_riders() + owner.motion.mounted_riders();
        let driver = self
            .crowd
            .reserve_ordinary_driver(&self.roads.walk, mounted, false, false)?;
        let (vehicle, authority) = match self.runtime.traffic.take_ordinary_driver(id) {
            Ok(v) => v,
            Err(e) => {
                self.crowd.cancel_bus_driver_reservation(driver);
                return Err(e.into());
            }
        };
        self.take.pending = Some(Box::new(crate::native_traffic_take::Pending {
            epoch: u32::try_from(self.epoch)?,
            id,
            authority: Some(crate::native_traffic_take::Authority::Ordinary(authority)),
            driver,
            cursor: None,
            region: None,
            exit: None,
            anchor: None,
            cancel: false,
            _memory: memory,
        }));
        if let Err(rejected) = owner.player.enter_ordinary_traffic(
            game,
            reservation.attach(vehicle),
            &owner.motion,
            world,
            sop_core::crowd::Look::SOURCE_SELF,
        ) {
            let error = owner.player.retain_bus_refusal(rejected);
            anyhow::bail!("preflighted actual take changed; same owner retained: {error:?}");
        }
        owner.adopt_picture(game, &roads.near, Some(picture))?;
        self.take.last_car = Some(id);
        self.take.takeovers += 1;
        Ok(true)
    }
    #[allow(
        clippy::too_many_arguments,
        reason = "Existing Source boarding preflight over the actual Scene/body/driver resources"
    )]
    pub fn prepare_driver(
        &mut self,
        owner: &crate::van::Owner,
        mvp: &sop_app::mvp::Mvp,
        assets: &assets::Assets,
        game: &Game,
        world: &impl Ground,
        wardrobe: sop_core::crowd::Wardrobe,
        random: &mut SessionRandom,
    ) -> Result<bool> {
        if !self.take.active() {
            return Ok(true);
        }
        if !self.take.prepare(
            u32::try_from(self.epoch)?,
            &owner.player,
            game,
            world,
            &self.roads.walk,
            wardrobe,
            &mut || random.draw(),
            &mut |p| assets.person(mvp, p),
            if self.take.cancelling() { 0. } else { 1. / 60. },
            self.take.cancelling(),
            &mut self.crowd,
        )? {
            self.wait = Some("actual_ordinary_driver_support_or_picture");
            return Ok(false);
        }
        if self.take.preparing(){return self.carjack_witness_ready([game.car.x,game.car.y],world);}
        Ok(true)
    }
    pub fn carjack_witness_ready(&mut self,at:[f64;2],world:&impl Ground)->Result<bool>{
            if let Some(police)=self.wanted.police_mut()&&let Some(point)=police.owner.sight_support(&self.runtime.traffic,world,&self.coverage,at,&self.crowd)?{
                police.owner.shot_readiness(Some(point));self.wait=Some("actual_carjack_police_sight_support");return Ok(false);
            }
            // Prove only genuine current witness rays; missing support never
            // turns into unseen or zero reports, and no new actor is invented.
            for point in self
                .crowd
                .contact_people()
                .filter(|(_, p, _)| p.state != sop_core::crowd::State::Down)
                .map(|(_, p, _)| [p.x, p.y])
                .chain(
                    self.runtime
                        .traffic
                        .agents()
                        .iter()
                        .filter(|a| a.vehicle().police_body_key().is_none())
                        .map(|a| [a.vehicle().car.x, a.vehicle().car.y]),
                )
            {
                if (point[0] - at[0]).hypot(point[1] - at[1]) >= 35. {
                    continue;
                }
                let n = ((point[0] - at[0]).hypot(point[1] - at[1]) / 2.).ceil() as usize;
                for i in 1..n {
                    let t = i as f64 / n as f64;
                    let p = [
                        at[0] + (point[0] - at[0]) * t,
                        at[1] + (point[1] - at[1]) * t,
                    ];
                    if !world.ready(p[0], p[1]) {
                        self.witness_support =
                            Some([[p[0] - 8., p[1] - 8.], [p[0] + 8., p[1] + 8.]]);
                        self.wait = Some("actual_carjack_witness_support");
                        return Ok(false);
                    }
                }
            }
        self.witness_support = None;
        Ok(true)
    }
    pub fn update_wanted(
        &mut self,
        game: &Game,
        world: &impl Ground,
        random: &mut SessionRandom,
    ) -> Result<()> {
        let point = if game.driving {
            [game.car.x, game.car.y]
        } else {
            [game.walker.x, game.walker.y]
        };
        let support = if game.driving {
            &game.car_support
        } else {
            &game.walker_support
        };
        let z = support.height.context("actual wanted target support")?;
        let level = support.level.context("actual wanted target level")?;
        let limit = self.roads.speed_limit(&self.coverage, point)?;
        let mut eyes = Eyes {
            traffic: &self.runtime.traffic,
            crowd: &self.crowd,
            world,
            limit,
        };
        self.wanted.update(
            1. / 60.,
            sop_core::police::Target {
                point,
                z,
                level,
                velocity: if game.driving {
                    [game.car.vx, game.car.vy]
                } else {
                    [game.walker.vx, game.walker.vy]
                },
                speed: if game.driving {
                    game.car.speed()
                } else {
                    game.walker.vx.hypot(game.walker.vy)
                },
                in_car: game.driving,
                air: false,
                riding: false,
                armed:false, duty: false,
            },
            &mut eyes,
            &mut || random.draw(),
        )?;
        Ok(())
    }
    pub fn finish_driver(
        &mut self,
        owner: &mut crate::van::Owner,
        game: &Game,
        world: &impl Ground,
        random: &mut SessionRandom,
        id: CityActorId,
    ) -> Result<()> {
        self.take.last_driver = Some(id);
        self.take
            .finish(u32::try_from(self.epoch)?, &mut owner.player)?;
        self.crime_carjack(game,world,&mut owner.motion,random)
    }
    pub fn crime_carjack(&mut self,game:&Game,world:&impl Ground,motion:&mut sop_app::road_motion::NativeMotion,random:&mut SessionRandom)->Result<()>{
        if let Some(police)=self.wanted.police_mut(){return police.crime(sop_core::police::Crime::Carjack,[game.car.x,game.car.y],None,&mut self.runtime.traffic,motion,&self.crowd,&self.roads,&self.coverage,world,random);}
        let limit = self.wanted.speed_limit();
        let mut eyes = Eyes {
            traffic: &self.runtime.traffic,
            crowd: &self.crowd,
            world,
            limit,
        };
        self.wanted.crime(
            sop_core::police::Crime::Carjack,
            [game.car.x, game.car.y],
            game.car_support.height.context("actual crime height")?,
            game.car_support.level.context("actual crime level")?,
            &mut eyes,
            &mut || random.draw(),
        )?;
        Ok(())
    }
}
struct Eyes<'a, G> {
    traffic: &'a shared::NativeTraffic,
    crowd: &'a crate::native_crowd::NativeCrowd,
    world: &'a G,
    limit: f64,
}
impl<G: Ground> sop_core::police::Observations for Eyes<'_, G> {
    fn sees(
        &mut self,
        _: [f64; 2],
        _: f64,
        _: f64,
        _: i32,
    ) -> Result<bool, sop_core::network::NetworkError> {
        // This profile requests ordinary ambient Traffic only. A genuine Police
        // provider must join the shared owner before it can observe a crime.
        if self
            .traffic
            .agents()
            .iter()
            .any(|a| a.vehicle().police_body_key().is_some())
        {
            return Err(sop_core::network::NetworkError::Invalid(
                "actual Police observation owner required",
            ));
        }
        Ok(false)
    }
    fn witnesses(
        &mut self,
        crime: sop_core::police::Crime,
        at: [f64; 2],
    ) -> Result<usize, sop_core::network::NetworkError> {
        let hear = crime.heard();
        let radius = if hear { 120. } else { 35. };
        let mut count = 0;
        for p in self
            .crowd
            .contact_people()
            .filter(|(_, p, _)| p.state != sop_core::crowd::State::Down)
            .map(|(_, p, _)| [p.x, p.y])
            .chain(
                self.traffic
                    .agents()
                    .iter()
                    .filter(|a| a.vehicle().police_body_key().is_none())
                    .map(|a| [a.vehicle().car.x, a.vehicle().car.y]),
            )
        {
            if (p[0] - at[0]).hypot(p[1] - at[1]) < radius
                && (hear || crate::native_police_support::clear(self.world, p, at)?)
            {
                count += 1;
                if count == 9 {
                    return Ok(count);
                }
            }
        }
        Ok(count)
    }
    fn speed_limit(&mut self, _: [f64; 2]) -> Result<f64, sop_core::network::NetworkError> {
        Ok(self.limit)
    }
}
