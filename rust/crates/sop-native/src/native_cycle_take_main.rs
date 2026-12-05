//! Existing Native E and pre-step readiness adapter for the same occupied cycle.
use crate::*;
impl App {
    #[cfg(feature = "rapier-physics")]
    fn cycle_take_sequence(&self, id: sop_core::city_identity::CityActorId) -> Result<u64> {
        anyhow::ensure!(
            self.r2_prefix.is_none()
                && self.city_continuation.is_none()
                && self.physics.r2_ridden_ids().any(|key| key == id),
            "The actual cycle is still preparing"
        );
        self.physics
            .r2_next_sequence()?
            .checked_sub(1)
            .filter(|s| *s > 0)
            .context("actual cycle readback sequence")
    }
    #[cfg(not(feature = "rapier-physics"))]
    fn cycle_take_sequence(&self, _id: sop_core::city_identity::CityActorId) -> Result<u64> {
        anyhow::bail!("This cycle requires the physical vehicle owner")
    }
    pub(crate) fn occupied_cycle_interact(
        &mut self,
        selected: Option<native_motion::Key>,
    ) -> Result<bool> {
        let Some(native_motion::Key::City(id)) = selected else {
            return Ok(false);
        };
        if !self
            .city_traffic
            .as_ref()
            .and_then(|t| t.vehicle(id))
            .is_some_and(|v| v.car.two_wheel().is_some() && v.car.cycle_rider().is_some())
        {
            return Ok(false);
        }
        anyhow::ensure!(
            self.options.rapier_r2 && self.police.owner.is_some(),
            "Cycle and Police are still preparing"
        );
        let sequence = self.cycle_take_sequence(id)?;
        let stream = self.streaming.as_ref().context("actual cycle navigation")?;
        let mvp = self.mvp.as_ref().context("actual cycle model")?;
        let world = GroundView::new(&mvp.world, Some(stream));
        let r = &self.gpu.as_ref().context("actual cycle renderer")?.renderer;
        let view = self
            .cycle_visuals
            .as_ref()
            .context("actual Source cycle pictures")?;
        anyhow::ensure!(
            r.city_cycles_ready()
                && r.city_ridden_wheels_ready(&view.assets.bodies)
                && r.detailed_avatar_active()
                && r.simple_people_ready()
                && r.ground_bags_ready(),
            "Cycle, rider and bag pictures are preparing"
        );
        if self.player_vehicle.original_present()
            && self
                .player_vehicle
                .retained_transform(native_motion::Key::Foreground)
                .is_none()
        {
            self.player_vehicle
                .prepare_original(&mut self.game, &world)
                .map_err(|e| anyhow::anyhow!("actual Original before cycle entry: {e:?}"))?;
        }
        let v = self
            .city_traffic
            .as_ref()
            .unwrap()
            .vehicle(id)
            .context("same selected Traffic cycle")?;
        anyhow::ensure!(
            v.car
                .external_motion
                .is_some_and(|m| m.owner == u64::from(self.scene_epoch)
                    && m.sequence == sequence
                    && m.wheel_count == 2
                    && m.valid_wheels()),
            "The actual cycle readback is still preparing"
        );
        self.player_vehicle
            .preflight_cycle_entry(&self.game, v, &world, sop_core::crowd::Look::SOURCE_SELF)
            .map_err(|e| anyhow::anyhow!("actual cycle entry: {e:?}"))?;
        anyhow::ensure!(
            !stream.navigation.city_is_held() && stream.navigation.city_hold_ready(),
            "Source navigation is still preparing"
        );
        let begun = self.cycle_take.begin(
            self.scene_epoch,
            sequence,
            v,
            self.city_ids.as_ref().context("actual cycle namespace")?,
            &self
                .city_motion
                .as_ref()
                .context("actual cycle return owner")?
                .0,
            self.city_crowd
                .as_mut()
                .context("actual cycle rider Crowd")?,
            self.cycle_contacts
                .as_ref()
                .context("actual cycle bag owner")?,
            &stream.navigation.walk,
            [self.game.walker.x, self.game.walker.y],
            &self.random,
        )?;
        if begun {
            self.streaming
                .as_mut()
                .unwrap()
                .navigation
                .hold_city((u64::from(self.scene_epoch), sequence))?;
        }
        // A genuine capacity refusal leaves this E unconsumed; normal World
        // retirement may create room. Never choose a different, vacant cycle.
        Ok(true)
    }
    pub(crate) fn cancel_cycle_take(&mut self) -> Result<()> {
        let Some(scope) = self.cycle_take.key() else {
            return Ok(());
        };
        self.cycle_take.cancel(
            self.city_crowd
                .as_mut()
                .context("actual cancelled cycle Crowd")?,
        )?;
        self.police.sight_target = None;
        if scope.0 == u64::from(self.scene_epoch) {
            self.streaming
                .as_mut()
                .context("actual cycle navigation")?
                .navigation
                .release_city(scope)?;
        }
        Ok(())
    }
    pub(crate) fn prepare_cycle_take(&mut self) -> Result<bool> {
        let Some(id) = self.cycle_take.car() else {
            return Ok(true);
        };
        if self.game.paused {
            return Ok(false);
        }
        if self
            .cycle_take
            .key()
            .is_some_and(|k| k.0 != u64::from(self.scene_epoch))
            || !self
                .city_traffic
                .as_ref()
                .is_some_and(|t| t.vehicle(id).is_some())
        {
            self.cancel_cycle_take()?;
            return Ok(true);
        }
        let sequence = self.cycle_take_sequence(id)?;
        let scope = self
            .cycle_take
            .key()
            .context("actual cycle command scope")?;
        let mvp = self.mvp.as_ref().context("same held cycle model")?;
        let stream = self
            .streaming
            .as_ref()
            .context("same held cycle navigation")?;
        let world = GroundView::new(&mvp.world, Some(stream));
        let season = sop_core::season::Season::at(self.progress.season_day)
            .context("actual rider season")?;
        let wardrobe = sop_core::crowd::Wardrobe {
            cold: season.cold,
            warm: season.shares()[1],
        };
        let people = &self.people_visuals;
        let cycles = &self.cycle_visuals;
        let figure_ready = self
            .gpu
            .as_ref()
            .is_some_and(|g| g.renderer.simple_people_ready());
        let ready = self.cycle_take.prepare(
            self.scene_epoch,
            sequence,
            self.city_traffic
                .as_ref()
                .context("same selected cycle Traffic")?
                .vehicle(id)
                .context("same selected cycle lifetime")?,
            &world,
            &stream.navigation.walk,
            self.city_crowd.as_mut().context("same rider Crowd")?,
            self.cycle_contacts.as_ref().context("same bag owner")?,
            wardrobe,
            &self.random,
            &mut |p| {
                figure_ready
                    && (people
                        .as_ref()
                        .is_some_and(|v| v.assets.supports(&mvp.avatar, p.appearance.look))
                        || cycles
                            .as_ref()
                            .is_some_and(|v| v.assets.supports(&mvp.avatar, p.appearance.look)))
            },
        )?;
        if !ready {
            return Ok(false);
        }
        let v = self.city_traffic.as_ref().unwrap().vehicle(id).unwrap();
        self.police.sight_target = self
            .police
            .owner
            .as_ref()
            .context("same carjack Police")?
            .sight_support(
                self.city_traffic.as_ref().unwrap(),
                &world,
                &stream.coverage,
                [v.car.x, v.car.y],
                self.city_crowd.as_ref().unwrap(),
            )?;
        if self.police.sight_target.is_some() {
            return Ok(false);
        }
        self.cycle_take.commit(
            self.scene_epoch,
            sequence,
            self.city_traffic.as_mut().unwrap(),
            &mut self
                .city_motion
                .as_mut()
                .context("same cycle return owner")?
                .0,
            &mut self.player_vehicle,
            self.city_crowd.as_mut().unwrap(),
            self.cycle_contacts.as_mut().unwrap(),
            &mut self.game,
            &world,
            &mut self.carried_bag,
            &mut self.random,
        )?;
        self.player_vehicle
            .advance_presentation(&mut self.game, 0.)
            .map_err(|e| anyhow::anyhow!("actual mounted SELF pose: {e:?}"))?;
        self.controlled_appearance = Some(presentation::ControlledAppearance::from_owner(
            &self.game,
            &self.player_vehicle,
        )?);
        self.foreground_bodies = None;
        self.streaming
            .as_mut()
            .unwrap()
            .navigation
            .release_city(scope)?;
        self.commit_carjack_crime()?;
        Ok(true)
    }
}
