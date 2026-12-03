//! Ordinary nearest-car E takeover of the same real brigade engine.
use crate::native_fire_main::Environment;
use crate::*;
impl App {
    /// Ordinary E uses the same Source nearest-body/bag order. No special
    /// responder hotkey, fabricated driver or forced seat is introduced.
    pub(crate) fn fire_interact(&mut self) -> Result<bool> {
        if !self.options.fire_brigade
            || self.game.paused
            || self.game.driving
            || self.game.boarding.active()
            || self.game.walker.flight.is_some()
            || self.fire.pending()
            || self.player_vehicle.city_id().is_some()
        {
            return Ok(false);
        }
        let (
            Some(owner),
            Some(assets),
            Some(stream),
            Some(mvp),
            Some(gpu),
            Some(traffic),
            Some((motion, _)),
            Some(police),
            Some(crowd),
            Some(camera),
            Some(window),
        ) = (
            &mut self.fire.owner,
            &self.fire.assets,
            &self.streaming,
            &self.mvp,
            &self.gpu,
            &self.city_traffic,
            &mut self.city_motion,
            &mut self.police.owner,
            &mut self.city_crowd,
            self.camera,
            &self.window,
        )
        else {
            return Ok(false);
        };
        let world = GroundView::new(&mvp.world, Some(stream));
        let foot = &self.game.walker_support;
        let at = [self.game.walker.x, self.game.walker.y];
        let mut best = f64::INFINITY;
        let mut selected = None;
        let mut inspect = |id: Option<sop_core::city_identity::CityActorId>,
                           car: &sop_core::driving::Car,
                           support: &sop_core::support::Support,
                           fire: bool|
         -> Result<()> {
            if car.overturned() {
                return Ok(());
            }
            let gap = car.interaction_vehicle().gap(at);
            if gap > 1.8 || gap >= best {
                return Ok(());
            }
            anyhow::ensure!(
                world.ready(car.x, car.y),
                "ordinary fire engine selection support preparing"
            );
            if sop_core::driving::body_contact::apart(foot.height, support.height) {
                return Ok(());
            }
            best = gap;
            selected = if fire { id } else { None };
            Ok(())
        };
        if self.player_vehicle.original_present() {
            inspect(None, &self.game.car, &self.game.car_support, false)?;
        }
        for v in motion.loose() {
            let v = v.vehicle();
            inspect(Some(v.id()), &v.car, &v.support, false)?;
        }
        for a in traffic.agents() {
            let v = a.vehicle();
            inspect(Some(v.id()), &v.car, &v.support, false)?;
        }
        for c in police.cars() {
            inspect(
                Some(c.vehicle.id()),
                &c.vehicle.car,
                &c.vehicle.support,
                false,
            )?;
        }
        if let Some(other) = &self.medical.owner {
            for r in other.rigs() {
                inspect(
                    Some(r.vehicle.id()),
                    &r.vehicle.car,
                    &r.vehicle.support,
                    false,
                )?;
            }
        }
        for r in owner.rigs() {
            inspect(
                Some(r.vehicle.id()),
                &r.vehicle.car,
                &r.vehicle.support,
                true,
            )?;
        }
        let Some(id) = selected else {
            return Ok(false);
        };
        if self.carried_bag.carried().is_none()
            && self.cycle_contacts.as_ref().is_some_and(|c| {
                c.bags().iter().any(|b| {
                    (b.x - at[0]).hypot(b.y - at[1]) < 2.
                        && (b.x - at[0]).hypot(b.y - at[1]) <= best
                })
            })
        {
            return Ok(false);
        }
        let rig = owner.vehicle(id).context("actual selected fire rig")?;
        anyhow::ensure!(
            self.game
                .interaction_plan_for_car(&rig.car, &rig.support, &world)
                .is_some(),
            "actual fire engine door is unreachable"
        );
        anyhow::ensure!(
            rig.car.physical.is_none()
                && rig
                    .car
                    .external_motion
                    .is_some_and(|m| m.wheel_count == 4 && m.valid_wheels()),
            "actual fire engine finite body preparing"
        );
        if self.player_vehicle.original_present()
            && self
                .player_vehicle
                .retained_transform(native_motion::Key::Foreground)
                .is_none()
        {
            self.player_vehicle
                .prepare_original(&mut self.game, &world)
                .map_err(|e| anyhow::anyhow!("fire engine Original: {e:?}"))?;
        }
        self.player_vehicle
            .preflight_fire_entry(
                &self.game,
                owner.vehicle(id).unwrap(),
                &world,
                sop_core::crowd::Look::SOURCE_SELF,
            )
            .map_err(|e| anyhow::anyhow!("ordinary fire engine entry preparing: {e:?}"))?;
        let size = window.inner_size();
        let radius = self.overhead_zoom.offscreen_radius(
            camera.fov,
            f64::from(size.width.max(1)) / f64::from(size.height.max(1)),
        )?;
        let env = Environment {
            world: &world,
            stream,
            renderer: Some(&gpu.renderer),
            assets,
            camera,
            radius,
            signals: self.signal_head_placement.as_ref(),
            clock: self.progress.clock.t,
            waits: &self.fire.waits,
            population: 1024,
        };
        let stamp = owner
            .completed_stamp()
            .context("actual fire completed Source frame")?;
        let protected =
            traffic.mounted_riders() + motion.mounted_riders() + crowd.future_actor_obligations();
        let frame = native_fire::Frame {
            environment: &env,
            navigation: &stream.navigation,
            coverage: &stream.coverage,
            traffic,
            motion,
            routes: self
                .fire
                .routes
                .as_deref_mut()
                .context("actual Fire routing owner")?,
            targets: self
                .fire
                .sources
                .as_deref_mut()
                .context("actual Fire target owner")?,
            fires: self
                .fire
                .fires
                .as_deref_mut()
                .context("actual Fire blaze owner")?,
            me: at,
            radius,
            dt: 0.,
            stamp,
            conditions: sop_core::vehicle::RoadConditions {
                wet: self.progress.weather.conditions().wet,
                snow: self.progress.weather.conditions().cover,
                street_snow: 1. - self.progress.weather.conditions().cleared,
                driven: false,
            },
            protected_ids: protected,
        };
        let Some(proof) = owner.prepare_takeover(id, &frame)? else {
            anyhow::bail!("actual fire engine crew/ground/presentation preparing");
        };
        let reservation = motion
            .reserve_city_control_slot(proof.id())
            .map_err(|e| anyhow::anyhow!("fire engine return reservation: {e:?}"))?;
        let vehicle = owner.take_vehicle(proof, &frame)?;
        if let Err(rejected) = self.player_vehicle.enter_fire(
            &mut self.game,
            reservation.attach(vehicle),
            motion,
            &world,
            sop_core::crowd::Look::SOURCE_SELF,
        ) {
            let error = self.player_vehicle.retain_bus_refusal(rejected);
            anyhow::bail!(
                "preflighted fire engine takeover changed, actual owner retained: {error:?}"
            );
        }
        self.controlled_appearance = Some(presentation::ControlledAppearance::from_owner(
            &self.game,
            &self.player_vehicle,
        )?);
        self.foreground_bodies = None;
        let crime_env = native_police_main::Environment {
            world: &world,
            stream,
            signals: self.signal_head_placement.as_ref(),
            clock: self.progress.clock.t,
            camera,
            radius,
            nearby: self.police.nearby.as_ref(),
        };
        police.crime(
            sop_core::police::Crime::Carjack,
            [self.game.car.x, self.game.car.y],
            None,
            &crime_env,
            self.city_traffic.as_mut().unwrap(),
            motion,
            crowd,
            &stream.navigation,
            &stream.coverage,
            self.lighting_state.map_or(0., |s| s.dark),
            &mut || self.random.draw(),
        )?;
        Ok(true)
    }
}
