//! Actual original-Hatch/body ownership and the opt-in fixed-step boundary.
//! No camera body inference, synthetic floor, independent clock or RNG.
use crate::{
    App, GroundView,
    native_motion::Key,
    native_physics_main::{self, LegacyHatchRole, State},
};
use anyhow::{Context, Result};
use sop_core::{
    play::{Game, Ground},
    presentation::car_transform,
};
pub fn initialize_driven_original(
    player: &crate::native_player_vehicle::NativePlayerVehicle,
    game: &mut Game,
    ground: &impl Ground,
) -> Result<()> {
    if player.controls(game, Key::Foreground) && game.car.physical.is_none() {
        anyhow::ensure!(
            sop_core::play::native_car::ready(
                &game.car,
                &game.car_support.view(ground),
                native_physics_main::DT
            ),
            "R1 genuine driven transition support unavailable"
        );
        game.car.physical = Some(Box::new(
            sop_core::physical::Physics::new(&mut game.car, &game.car_support.view(ground))
                .map_err(|e| anyhow::anyhow!("R1 genuine driven transition: {e:?}"))?,
        ));
    }
    Ok(())
}

pub fn finish(
    physics: &mut State,
    epoch: u64,
    player: &crate::native_player_vehicle::NativePlayerVehicle,
    game: &Game,
    ground: &impl Ground,
) -> Result<()> {
    if !physics.requested() {
        return Ok(());
    }
    let (car, support) = player
        .body(game, Key::Foreground)
        .context("R1 original Hatch owner absent")?;
    let role = if player.controls(game, Key::Foreground) {
        LegacyHatchRole::DrivenPhysical
    } else {
        LegacyHatchRole::NullControl
    };
    let matrix = car_transform(car, support, ground)
        .map_err(|e| anyhow::anyhow!("R1 actual post-contact pose: {e:?}"))?
        .render_matrix_f64()
        .to_cols_array_2d();
    physics.finish_fixed(epoch, native_physics_main::DT, car, role, matrix)?;
    Ok(())
}
pub fn finish_owned(
    physics: &mut State,
    epoch: u64,
    host: &impl crate::native_motion::HostBodies,
    ground: &impl Ground,
) -> Result<()> {
    if !physics.requested() {
        return Ok(());
    }
    let b = host
        .body(Key::Foreground)
        .context("R1 original Hatch contact owner absent")?;
    let role = if host.controls(Key::Foreground) {
        LegacyHatchRole::DrivenPhysical
    } else {
        LegacyHatchRole::NullControl
    };
    let matrix = car_transform(b.car, b.support, ground)
        .map_err(|e| anyhow::anyhow!("R1 owned contact pose: {e:?}"))?
        .render_matrix_f64()
        .to_cols_array_2d();
    physics.finish_fixed(epoch, native_physics_main::DT, b.car, role, matrix)?;
    Ok(())
}
impl App {
    pub(super) fn physics_status(&self)->serde_json::Value {
        let mut status=self.physics.status();
        status["io"]=self.streaming.as_ref().map(|s|s.physics_io_status()).into();
        status
    }
    pub(super) fn advance_r1_frame(&mut self, elapsed: f64) -> Result<()> {
        let held = self.game.paused
            || self.suspended
            || self.occluded
            || self.pending_restore.is_some()
            || self.menu_loading
            || self.mvp.is_none()
            || !self.physics.ready()
            || self
                .streaming
                .as_ref()
                .is_none_or(|s| !s.can_tick_with_options(&self.game, self.play_options()));
        let count = self.physics.realtime_steps(elapsed, held)?;
        for i in 0..count {
            if !self.tick_game(native_physics_main::DT)? {
                self.physics.discard_planned(count - i);
                break;
            }
            self.input.jump = false;
        }
        Ok(())
    }
    pub(super) fn synchronize_r1(&mut self) -> Result<()> {
        if !self.physics.requested() || self.pending_restore.is_some() || self.menu_loading {
            return Ok(());
        }
        let (Some(mvp), Some(stream), Some(assets)) =
            (&self.mvp, &self.streaming, &self.bin_source)
        else {
            return Ok(());
        };
        let ground = GroundView::new(&mvp.world, Some(stream));
        if self.player_vehicle.controls(&self.game, Key::Foreground)
            && self.game.car.physical.is_none()
        {
            if !sop_core::play::native_car::ready(
                &self.game.car,
                &self.game.car_support.view(&ground),
                native_physics_main::DT,
            ) {
                return Ok(());
            }
            initialize_driven_original(&self.player_vehicle, &mut self.game, &ground)?;
        }
        let (car, _) = self
            .player_vehicle
            .body(&self.game, Key::Foreground)
            .context("R1 original Hatch owner absent")?;
        let role = if self.player_vehicle.controls(&self.game, Key::Foreground) {
            LegacyHatchRole::DrivenPhysical
        } else {
            LegacyHatchRole::NullControl
        };
        self.physics.configure(
            u64::from(self.scene_epoch),
            stream.index().clone(),
            assets.model.clone(),
            car,
            role,
            &stream.cache,
        )?;
        let (car, support) = self
            .player_vehicle
            .body(&self.game, Key::Foreground)
            .unwrap();
        if !sop_core::play::native_car::ready(car, &support.view(&ground), native_physics_main::DT)
        {
            return Ok(());
        }
        let matrix = car_transform(car, support, &ground)
            .map_err(|e| anyhow::anyhow!("R1 actual support pose: {e:?}"))?
            .render_matrix_f64()
            .to_cols_array_2d();
        self.physics.refresh_demands(matrix)?;
        self.physics.synchronize(&stream.cache)
    }
    pub(super) fn begin_r1_fixed(&mut self, dt: f64) -> Result<bool> {
        if !self.physics.requested() {
            return Ok(true);
        }
        native_physics_main::clock::FixedClock::scripted(dt)?;
        if self.game.paused || self.pending_restore.is_some() || self.menu_loading {
            self.physics.discard_wall_debt();
            return Ok(false);
        }
        self.synchronize_r1()?;
        let (Some(mvp), Some(stream), Some(assets), Some(gpu)) =
            (&self.mvp, &self.streaming, &self.bin_source, &self.gpu)
        else {
            self.physics.discard_wall_debt();
            return Ok(false);
        };
        anyhow::ensure!(
            gpu.renderer
                .furniture_bins_owns(&assets.model, &assets.atlas),
            "R1 actual bin renderer owner unavailable"
        );
        let ground = GroundView::new(&mvp.world, Some(stream));
        let controlled = self.player_vehicle.controls(&self.game, Key::Foreground);
        // Source creates Physical on a genuine driven transition. A parked
        // null-control car is never repeatedly initialized after planting.
        if controlled && self.game.car.physical.is_none() {
            if !sop_core::play::native_car::ready(
                &self.game.car,
                &self.game.car_support.view(&ground),
                dt,
            ) {
                self.physics.discard_wall_debt();
                return Ok(false);
            }
            initialize_driven_original(&self.player_vehicle, &mut self.game, &ground)?;
        }
        let (car, support) = self
            .player_vehicle
            .body(&self.game, Key::Foreground)
            .unwrap();
        if !sop_core::play::native_car::ready(car, &support.view(&ground), dt) {
            self.physics.discard_wall_debt();
            return Ok(false);
        }
        let matrix = car_transform(car, support, &ground)
            .map_err(|e| anyhow::anyhow!("R1 actual pre-step pose: {e:?}"))?
            .render_matrix_f64()
            .to_cols_array_2d();
        self.physics.begin_fixed(
            u64::from(self.scene_epoch),
            dt,
            car,
            if controlled {
                LegacyHatchRole::DrivenPhysical
            } else {
                LegacyHatchRole::NullControl
            },
            matrix,
            &stream.cache,
        )
    }
    pub(super) fn finish_r1_after_contacts(&mut self) -> Result<()> {
        if !self.physics.requested() {
            return Ok(());
        }
        let Some(mvp) = &self.mvp else {
            return Ok(());
        };
        finish(
            &mut self.physics,
            u64::from(self.scene_epoch),
            &self.player_vehicle,
            &self.game,
            &GroundView::new(&mvp.world, self.streaming.as_ref()),
        )
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    struct Plane; // Explicit support fixture, not a Prague collider receipt.
    impl Ground for Plane {
        fn height(&self, _: f64, _: f64) -> f64 {
            7.
        }
        fn solid(&self, _: f64, _: f64) -> bool {
            false
        }
    }
    #[test]
    fn real_seat_transition_initializes_once_while_cold_parked_stays_null_control() {
        let player = crate::native_player_vehicle::NativePlayerVehicle::default();
        let mut game = Game::default();
        assert!(game.car.physical.is_none());
        initialize_driven_original(&player, &mut game, &Plane).unwrap();
        assert!(game.car.physical.is_none());
        let parked = car_transform(&game.car, &game.car_support, &Plane).unwrap();
        assert_eq!(parked.render_matrix_f64().w_axis.y, 7.);
        game.take_seat(); // Actual shared Source quick-seat transition.
        initialize_driven_original(&player, &mut game, &Plane).unwrap();
        let pointer = std::ptr::from_ref(game.car.physical.as_deref().unwrap());
        initialize_driven_original(&player, &mut game, &Plane).unwrap();
        assert_eq!(
            pointer,
            std::ptr::from_ref(game.car.physical.as_deref().unwrap())
        );
        assert_eq!(game.elapsed, 0.);
    }
}
