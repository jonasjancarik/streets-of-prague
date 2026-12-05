//! Ordinary Source E: one actual Traffic lease through the existing GetIn owner.
use crate::*;
use anyhow::ensure;
use sop_core::{
    city_identity::CityActorId,
    network::{GraphBudget, GraphMemory},
};
struct Pending {
    epoch: u32,
    id: CityActorId,
    authority: Option<sop_core::traffic::OrdinaryDriver>,
    driver: native_crowd::Driver,
    cursor: Option<sop_core::crowd::SpawnAtCursor>,
    region: Option<[[f64; 2]; 2]>,
    exit: Option<native_crowd::DriverExit>,
    anchor: Option<[f64; 3]>,
    cancel: bool,
    _memory: GraphMemory,
}
#[derive(Default)]
pub(crate) struct State {
    pending: Option<Box<Pending>>,
    last_car: Option<CityActorId>,
    pub(super) last_driver: Option<CityActorId>,
    takeovers: u64,
    evictions: u64,
    cancellations: u64,
}
impl State {
    pub(crate) fn active(&self) -> bool {
        self.pending.is_some()
    }
    pub(crate) fn preparing(&self) -> bool {
        self.pending.as_ref().is_some_and(|p| p.anchor.is_some())
    }
    pub(crate) fn request_cancel(&mut self) {
        if let Some(p) = &mut self.pending {
            p.cancel = true;
        }
    }
    pub(crate) fn cancelling(&self) -> bool {
        self.pending.as_ref().is_some_and(|p| p.cancel)
    }
    pub(crate) fn support_region(&self) -> Option<[[f64; 2]; 2]> {
        self.pending.as_ref().and_then(|p| p.region)
    }
    pub(crate) fn driver(&mut self) -> Option<&mut native_crowd::Driver> {
        self.pending.as_mut().map(|p| &mut p.driver)
    }
    pub(crate) fn reserve(budget: &GraphBudget) -> Result<GraphMemory> {
        Ok(budget.reserve_memory(Self::reservation_bytes())?)
    }
    const fn reservation_bytes() -> usize {
        std::mem::size_of::<Self>()
            + std::mem::size_of::<Pending>()
            + 2 * std::mem::size_of::<usize>()
    }
    pub(crate) fn status(&self) -> serde_json::Value {
        serde_json::json!({"record_capacity_bytes":Self::reservation_bytes(),"pending":self.pending.as_ref().map(|p|serde_json::json!({"epoch":p.epoch,"car":p.id,"support":p.region,"birth_started":p.anchor.is_some(),"cancel":p.cancel,"cursor_work":p.cursor.as_ref().map(|c|c.work()),"graph_bytes":p._memory.bytes()})),"last_car":self.last_car,"last_driver":self.last_driver,"takeovers":self.takeovers,"evictions":self.evictions,"cancellations":self.cancellations})
    }
}

impl App {
    /// Receives the SAME unfiltered nearest-car result that the generic E path
    /// will use on false; never searches for a more convenient occupied car.
    pub(crate) fn ordinary_traffic_interact(
        &mut self,
        selected: Option<native_motion::Key>,
    ) -> Result<bool> {
        let Some(native_motion::Key::City(id)) = selected else {
            return Ok(false);
        };
        if !self
            .city_traffic
            .as_ref()
            .is_some_and(|t| t.ordinary_driver_candidate(id))
        {
            return Ok(false);
        }
        ensure!(
            self.options.rapier_r2,
            "This car requires the physical vehicle owner"
        );
        ensure!(
            !self.traffic_take.active()
                && !self.game.driving
                && !self.game.boarding.active()
                && self.player_vehicle.city_id().is_none(),
            "Finish getting into the car first"
        );
        ensure!(self.police.owner.is_some(), "Police are still preparing");
        #[cfg(feature = "rapier-physics")]
        ensure!(
            self.physics.r2_ridden_ids().any(|key| key == id),
            "The car is still preparing"
        );
        let stream = self
            .streaming
            .as_ref()
            .context("ordinary car map preparing")?;
        let mvp = self.mvp.as_ref().context("ordinary car model preparing")?;
        let world = GroundView::new(&mvp.world, Some(stream));
        let gpu = self
            .gpu
            .as_ref()
            .context("ordinary car renderer preparing")?;
        ensure!(
            gpu.renderer.detailed_avatar_active()
                && gpu.renderer.hatch_active()
                && gpu.renderer.simple_people_ready(),
            "Car and driver pictures are preparing"
        );
        let figure_ready = self
            .people_visuals
            .as_ref()
            .is_some_and(|v| v.assets.owns(&mvp.avatar))
            || self
                .cycle_visuals
                .as_ref()
                .is_some_and(|v| v.assets.owns(&mvp.avatar));
        ensure!(figure_ready, "The driver is still preparing");
        if self.player_vehicle.original_present()
            && self
                .player_vehicle
                .retained_transform(native_motion::Key::Foreground)
                .is_none()
        {
            self.player_vehicle
                .prepare_original(&mut self.game, &world)
                .map_err(|e| anyhow::anyhow!("ordinary Original: {e:?}"))?;
        }
        let vehicle = self
            .city_traffic
            .as_ref()
            .unwrap()
            .vehicle(id)
            .context("actual selected Traffic car")?;
        ensure!(
            vehicle.car.physical.is_none()
                && vehicle
                    .car
                    .external_motion
                    .is_some_and(|m| m.owner == u64::from(self.scene_epoch)
                        && m.wheel_count == 4
                        && m.valid_wheels()),
            "The actual car readback is still preparing"
        );
        #[cfg(feature = "rapier-physics")]
        ensure!(
            vehicle.car.external_motion.is_some_and(|m| self
                .physics
                .r2_next_sequence()
                .is_ok_and(|next| m.sequence.checked_add(1) == Some(next))),
            "The actual car readback is stale"
        );
        self.player_vehicle
            .preflight_ordinary_entry(
                &self.game,
                vehicle,
                &world,
                sop_core::crowd::Look::SOURCE_SELF,
            )
            .map_err(|e| anyhow::anyhow!("ordinary door: {e:?}"))?;
        self.controlled_view.can_adopt(self.scene_epoch)?;
        let source = self
            .near_traffic_source
            .as_ref()
            .context("actual ordinary body bank preparing")?;
        let seats = mvp
            .driver_seats
            .as_ref()
            .context("actual ordinary SELF bounds preparing")?;
        sop_render::near_city_cars::dents::Dents::from_car(&vehicle.car).validate()?;
        let class = vehicle
            .car
            .four_wheel()
            .context("actual ordinary profile")?
            .class;
        ensure!(
            class != sop_core::vehicle::FourWheelClass::Taxi || self.mission_ready(),
            "Taxi jobs are preparing"
        );
        let matrix = sop_core::presentation::car_transform(&vehicle.car, &vehicle.support, &world)
            .map_err(|e| anyhow::anyhow!("ordinary body support: {e:?}"))?
            .render_matrix_f64();
        sop_render::near_city_cars::player::preflight_seat(source, seats, class, matrix)?;
        let picture = match gpu.renderer.near_city_motion(source, id)? {
            Some(p) => p,
            None => sop_render::near_city_cars::player::ControlledMotion::new(source, id, class)?,
        };
        let memory = State::reserve(stream.navigation.drive.budget())?;
        let motion = &self
            .city_motion
            .as_ref()
            .context("actual ordinary return owner")?
            .0;
        let reservation = motion
            .reserve_city_control_slot(id)
            .map_err(|e| anyhow::anyhow!("ordinary return: {e:?}"))?;
        let mounted =
            self.city_traffic.as_ref().unwrap().mounted_riders() + motion.mounted_riders();
        let crowd = self
            .city_crowd
            .as_mut()
            .context("actual ordinary driver Crowd preparing")?;
        let driver = crowd.reserve_ordinary_driver(
            &stream.navigation.walk,
            mounted,
            self.options.stop_waiting,
            self.options.buses,
        )?;
        let (vehicle, authority) =
            match self.city_traffic.as_mut().unwrap().take_ordinary_driver(id) {
                Ok(v) => v,
                Err(e) => {
                    crowd.cancel_bus_driver_reservation(driver);
                    return Err(e.into());
                }
            };
        let transfer = reservation.attach(vehicle);
        self.traffic_take.pending = Some(Box::new(Pending {
            epoch: self.scene_epoch,
            id,
            authority: Some(authority),
            driver,
            cursor: None,
            region: None,
            exit: None,
            anchor: None,
            cancel: false,
            _memory: memory,
        }));
        let motion = &self.city_motion.as_ref().unwrap().0;
        if let Err(rejected) = self.player_vehicle.enter_ordinary_traffic(
            &mut self.game,
            transfer,
            motion,
            &world,
            sop_core::crowd::Look::SOURCE_SELF,
        ) {
            let error = self.player_vehicle.retain_bus_refusal(rejected);
            anyhow::bail!("preflighted ordinary entry changed; actual owner retained: {error:?}");
        }
        self.controlled_view
            .adopt(self.scene_epoch, picture)
            .expect("ordinary picture owner was preflighted");
        self.controlled_appearance = Some(presentation::ControlledAppearance::from_owner(
            &self.game,
            &self.player_vehicle,
        )?);
        self.foreground_bodies = None;
        self.traffic_take.last_car = Some(id);
        self.traffic_take.takeovers += 1;
        Ok(true)
    }
    pub(crate) fn prepare_ordinary_eviction(&mut self, dt: f64, cancel: bool) -> Result<bool> {
        let p = self
            .traffic_take
            .pending
            .as_mut()
            .context("actual ordinary driver owner")?;
        ensure!(
            p.epoch == self.scene_epoch && self.player_vehicle.city_id() == Some(p.id),
            "ordinary eviction full owner changed"
        );
        p.cancel |= cancel;
        let pulled = if let Some(exit) = p.exit {
            Some(exit.pulled)
        } else if p.cancel {
            Some(false)
        } else {
            self.game
                .boarding
                .eviction_due(&self.game.car, &self.game.walker, dt)
        };
        let Some(pulled) = pulled else {
            return Ok(true);
        };
        let anchor = [self.game.car.x, self.game.car.y, self.game.car.h];
        if let Some(old) = p.anchor {
            ensure!(
                old == anchor,
                "ordinary Source exit pose changed during readiness hold"
            );
        } else {
            p.anchor = Some(anchor);
        }
        let world = GroundView::new(
            &self
                .mvp
                .as_ref()
                .context("actual ordinary driver World")?
                .world,
            self.streaming.as_ref(),
        );
        if p.exit.is_none() {
            let door = self
                .game
                .boarding
                .play
                .context("actual ordinary GetIn phase absent")?
                .door();
            match native_crowd::DriverExit::source_ready(&self.game.car, door, pulled, &world)? {
                native_crowd::DriverPlacement::Ready(exit) => p.exit = Some(exit),
                native_crowd::DriverPlacement::Support(at) => {
                    p.region = Some([[at[0] - 8., at[1] - 8.], [at[0] + 8., at[1] + 8.]]);
                    return Ok(false);
                }
            }
        }
        let stream = self
            .streaming
            .as_ref()
            .context("actual ordinary walk owner")?;
        let season = sop_core::season::Season::at(self.progress.season_day)
            .context("actual ordinary driver season")?;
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
        self.city_crowd
            .as_mut()
            .context("actual ordinary Crowd")?
            .prepare_ordinary_driver(
                &mut p.driver,
                &mut p.cursor,
                &mut p.region,
                p.exit.unwrap(),
                &stream.navigation.walk,
                &world,
                wardrobe,
                &mut || self.random.draw(),
                &mut |person| {
                    figure_ready
                        && model.is_some_and(|m| {
                            people
                                .as_ref()
                                .is_some_and(|v| v.assets.supports(m, person.appearance.look))
                                || cycles
                                    .as_ref()
                                    .is_some_and(|v| v.assets.supports(m, person.appearance.look))
                        })
                },
            )
            .map_err(Into::into)
    }
    pub(crate) fn finish_ordinary_eviction(&mut self) -> Result<()> {
        let p = self
            .traffic_take
            .pending
            .as_mut()
            .context("actual ordinary driver capability")?;
        ensure!(
            p.epoch == self.scene_epoch && self.player_vehicle.city_id() == Some(p.id),
            "ordinary release full owner changed"
        );
        let authority = p
            .authority
            .take()
            .context("ordinary driver already released")?;
        if let Err(refused) = self.player_vehicle.ordinary_driver_released(authority) {
            p.authority = Some(refused.driver);
            return Err(refused.error.into());
        }
        self.traffic_take.evictions += 1;
        if p.cancel {
            self.traffic_take.cancellations += 1;
        }
        self.traffic_take.pending.take();
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn actual_ordinary_takeover_storage_is_prepaid_before_detach() {
        let bytes = State::reservation_bytes();
        let budget = GraphBudget::new(sop_core::network::GraphLimits {
            bytes,
            ..Default::default()
        });
        let memory = State::reserve(&budget).unwrap();
        assert_eq!(memory.bytes(), bytes);
        assert_eq!(budget.usage().bytes, bytes);
        assert!(State::reserve(&budget).is_err());
        drop(memory);
        assert_eq!(budget.usage().bytes, 0);
        let tight = GraphBudget::new(sop_core::network::GraphLimits {
            bytes: bytes - 1,
            ..Default::default()
        });
        assert!(State::reserve(&tight).is_err());
        assert_eq!(tight.usage().bytes, 0);
        assert!(!State::default().active());
        eprintln!(
            "ordinary takeover State{}B/Pending{}B/paid{}B; same-Scene candidate overlap{}B before separately paid Source cursor topology",
            std::mem::size_of::<State>(),
            std::mem::size_of::<Pending>(),
            bytes,
            bytes * 2
        );
    }
}
