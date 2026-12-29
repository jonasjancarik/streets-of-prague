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
    presentation::{ExtractError, car_transform},
};
/// Support::View supplies heights on the selected level, but does not forward
/// Ground::ready. Probe the actual source owner before asking it for any pose.
fn actual_support_pose(
    car: &sop_core::driving::Car,
    support: &sop_core::support::Support,
    ground: &impl Ground,
) -> Result<Option<[[f64; 4]; 4]>> {
    match sop_core::play::native_car::readiness(car, ground, native_physics_main::DT) {
        Ok(()) => {}
        Err(sop_core::play::native_car::Error::Unready) => return Ok(None),
        Err(error) => anyhow::bail!("R1 actual support readiness: {error:?}"),
    }
    match car_transform(car, support, ground) {
        Ok(pose) => Ok(Some(pose.render_matrix_f64().to_cols_array_2d())),
        Err(ExtractError::Unready) => Ok(None),
        Err(error) => anyhow::bail!("R1 actual support pose: {error:?}"),
    }
}
#[cfg(feature="rapier-physics")]
pub(super) fn walker_anchor(game:&Game,ground:&impl Ground)->Result<Option<[[f64;4];4]>>{
    let w=&game.walker;
    if !ground.ready(w.x,w.y){return Ok(None);}
    let mut support=game.walker_support.clone();support.track(ground,w.x,w.y);
    let Some(z)=w.flight.map(|f|f.height-w.z).or(support.height) else{return Ok(None);};
    anyhow::ensure!([w.x,w.y,w.h,w.z,z].into_iter().all(f64::is_finite),"R2 actual Walker anchor");
    Ok(Some(glam::DMat4::from_rotation_translation(glam::DQuat::from_rotation_y(w.h),glam::DVec3::new(w.x,z+w.z,-w.y)).to_cols_array_2d()))
}
#[cfg(feature="rapier-physics")]
pub(super) fn without_original_anchor(player:&crate::native_player_vehicle::NativePlayerVehicle,game:&Game,ground:&impl Ground)->Result<Option<[[f64;4];4]>>{
    if let Some(id)=player.city_id()&&let Some((car,support))=player.body(game,Key::City(id)){return actual_support_pose(car,support,ground);}
    walker_anchor(game,ground)
}
pub fn initialize_driven_original(
    player: &crate::native_player_vehicle::NativePlayerVehicle,
    game: &mut Game,
    ground: &impl Ground,
) -> Result<()> {
    if player.controls(game, Key::Foreground) && game.car.physical.is_none() {
        anyhow::ensure!(
            sop_core::play::native_car::ready(&game.car, ground, native_physics_main::DT),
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
    #[cfg(feature="rapier-physics")]
    if player.body(game,Key::Foreground).is_none(){
        let matrix=without_original_anchor(player,game,ground)?.context("R2 actual no-Original contact anchor unready")?;
        physics.finish_r2_anchor(epoch,native_physics_main::DT,matrix)?;return Ok(());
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
    #[cfg(feature="rapier-physics")]
    if host.body(Key::Foreground).is_none(){
        let matrix=if let Some(b)=host.body(host.controlled_key()){actual_support_pose(b.car,b.support,ground)?}else{walker_anchor(host.game(),ground)?}.context("R2 no-Original owned contact anchor unready")?;
        physics.finish_r2_anchor(epoch,native_physics_main::DT,matrix)?;return Ok(());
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
// A waiting tick can already advance twelve fixed world steps. Multiplying
// those by a late redraw's nine catch-up ticks delays the very key release
// that ends the wait. Estimate the next tick at the current scale, allowing
// about one fully accelerated tick per redraw. A started tick always finishes.
fn wait_batch_full(world_steps: u64, scale: f64) -> bool {
    scale > 1. && world_steps as f64 + scale > 12.
}

impl App {
    pub(super) fn physics_status(&self)->serde_json::Value {
        let mut status=self.physics.status();
        status["actor_anchor"]=serde_json::json!(if self.player_vehicle.original_present(){"original_vehicle"}else if self.player_vehicle.city_id().is_some(){"owned_city_vehicle"}else{"walker"});
        #[cfg(feature="rapier-physics")]
        {status["held_source_prefix"]=self.r2_prefix.is_some_and(|p|p.epoch==self.scene_epoch).into();
        status["person_floor"]=self.r2_prefix.filter(|p|p.epoch==self.scene_epoch)
            .and_then(|p|p.person_floor.map(|(id,point)|serde_json::json!({"epoch":p.epoch,"id":id,"point":point,"bounds":crate::native_crowd::support_bounds(point)}))).into();
        status["finite_vehicle_support"]=self.r2_prefix.filter(|p|p.epoch==self.scene_epoch)
            .and_then(|p|p.support.filter(|s|!s.cpu_only()).map(|s|serde_json::json!({"epoch":p.epoch,"id":s.id,"region":s.region}))).into();
        status["source_consumer_support"]=self.r2_prefix.filter(|p|p.epoch==self.scene_epoch).and_then(|p|p.support.filter(|s|s.cpu_only()).map(|s|serde_json::json!({"epoch":p.epoch,"id":s.id,"region":s.region,"cpu_only":true}))).into();}
        status["io"]=self.streaming.as_ref().map(|s|s.physics_io_status()).into();
        #[cfg(feature="rapier-physics")]
        if self.options.rapier_r2{status["r2_people"]=self.city_crowd.as_ref().map(|c|c.rigid_contacts.status()).into();status["r2_external_people"]=serde_json::json!({"officers":self.police.owner.as_ref().map(|p|p.r2_people_status()),"inspector":self.police.inspector.as_ref().map(|i|i.r2_people.status())});}
        status
    }
    pub(super) fn retained_r2_frame(&self) -> bool {
        let retained = self.city_continuation.is_some()
            || self.contact_prefix.is_some()
            || self.tram_service.frame_pending();
        #[cfg(feature = "rapier-physics")]
        let retained = retained || self.r2_prefix.is_some();
        self.options.rapier_r2 && retained
    }
    pub(super) fn fixed_frame_held(&self) -> bool {
        self.game.paused
            || self.suspended
            || self.occluded
            || self.startup_pending()
            || self.menu_loading
            || self.mvp.is_none()
    }
    fn step_wait(&self) -> &'static str {
        #[cfg(feature = "rapier-physics")]
        if let Some(reason) = self.physics.consumer_wait_reason(true) {
            return reason;
        }
        self.tram_service.hold.unwrap_or("world_preparing")
    }
    pub(super) fn advance_r1_frame(&mut self, elapsed: f64, wait: &mut Option<&'static str>) -> Result<()> {
        let lifecycle_held = self.fixed_frame_held();
        if self.exit_after_source.is_some() && self.metro_trip.arrival.is_some() {
            // Arrival may still be waiting for its real street, crowd and
            // collision cohort. Finish that transaction before capturing.
            self.physics.realtime_steps(elapsed, true)?;
            if !lifecycle_held { self.tick_metro_trip(0.)?; }
            return Ok(());
        }
        // A retained Source phase owns an existing fixed credit. It may be
        // waiting for new support/pictures that temporarily invalidate Scene
        // readiness. Fresh-clock admission must not prevent that same phase
        // from observing its real resources and releasing its own wait.
        if self.retained_r2_frame() {
            if lifecycle_held {
                self.physics.realtime_steps(elapsed, true)?;
                return Ok(());
            }
            self.physics.wait_for_data(elapsed)?;
            if !self.tick_game(native_physics_main::DT)? {
                *wait = Some(self.step_wait());
            }
            return Ok(());
        }
        // Metro.update consumes real frame time. Feeding the street clock
        // and then discarding its debt on each train tick would suppress
        // the next frame and require the old street to stay resident.
        if self.metro_trip.active() {
            self.physics.realtime_steps(elapsed, true)?;
            if !lifecycle_held && self.exit_after_source.is_none() {
                self.tick_game(elapsed.min(0.05))?;
            }
            return Ok(());
        }
        // Photo sets game.paused, so no fixed tick will dispatch its picture clock.
        if self.photo.active() && !self.suspended && !self.occluded && !self.menu_loading
            && !self.startup_pending() && self.mvp.is_some() {
            self.physics.realtime_steps(elapsed, true)?;
            return self.photo_weather(elapsed);
        }
        // A denied fresh step has no retained prefix. Record the actual gate
        // here, before extraction can change readiness. Never probe twice.
        let paused = lifecycle_held || self.exit_after_source.is_some();
        *wait = if paused {
            None
        } else if !self.physics.ready() {
            Some(self.step_wait())
        } else if let Some(stream) = &self.streaming {
            if !stream.built_up_ready() {
                Some("built_up_navigation")
            } else if !self.options.rapier_r2 && !stream.can_tick_with_options(&self.game, self.play_options()) {
                Some("r1_initial_picture")
            } else { None }
        } else {
            Some("stream_preparing")
        };
        if wait.is_some() {
            return self.physics.wait_for_data(elapsed);
        }
        let count = self.physics.realtime_steps(elapsed, paused)?;
        let start = self.tram_service.completed_world_steps();
        for i in 0..count {
            if !self.tick_game(native_physics_main::DT)? {
                *wait = Some(self.step_wait());
                let retained = usize::from(self.retained_r2_frame());
                self.physics.discard_planned(count - i - retained);
                break;
            }
            if i + 1 < count
                && self.options.rapier_r2
                && wait_batch_full(
                    self.tram_service.completed_world_steps() - start,
                    self.tram_service.wait_scale,
                )
            {
                // Discard only unused wall-time credit. A retained world step
                // takes the separate path above, with its input still intact.
                self.physics.discard_planned(count - i - 1);
                break;
            }
        }
        Ok(())
    }
    pub(super) fn synchronize_r1(&mut self) -> Result<()> {
        self.synchronized_anchor().map(|_| ())
    }
    fn synchronized_anchor(&mut self) -> Result<Option<[[f64;4];4]>> {
        if !self.physics.requested() || self.startup_pending() || self.menu_loading {
            return Ok(None);
        }
        self.yield_parking_for_required_world();
        let (Some(mvp), Some(stream), Some(assets)) =
            (&self.mvp, &self.streaming, &self.bin_source)
        else {
            return Ok(None);
        };
        let ground = GroundView::new(&mvp.world, Some(stream));
        #[cfg(feature="rapier-physics")]
        if self.options.rapier_r2&&self.player_vehicle.body(&self.game,Key::Foreground).is_none(){
            let anchor=if let Some(matrix)=self.player_air_anchor(){Some(matrix)}else{without_original_anchor(&self.player_vehicle,&self.game,&ground)?};
            let Some(matrix)=anchor else{self.physics.hold_support();return Ok(None);};
            self.physics.configure_without_original(u64::from(self.scene_epoch),stream.physics_map_scope().context("R2 actual map scope absent")?.clone(),assets.model.clone(),[matrix[3][0],-matrix[3][2]],&stream.cache)?;
            self.physics.synchronize_anchor(matrix, &stream.cache)?;
            return Ok(Some(matrix));
        }
        if !self.options.rapier_r2 && self.player_vehicle.controls(&self.game, Key::Foreground)
            && self.game.car.physical.is_none()
        {
            if actual_support_pose(&self.game.car, &self.game.car_support, &ground)?.is_none() {
                self.physics.hold_support();
                return Ok(None);
            }
            initialize_driven_original(&self.player_vehicle, &mut self.game, &ground)?;
        }
        let (car, support) = self
            .player_vehicle
            .body(&self.game, Key::Foreground)
            .context("R1 original Hatch owner absent")?;
        let role = if self.player_vehicle.controls(&self.game, Key::Foreground) {
            LegacyHatchRole::DrivenPhysical
        } else {
            LegacyHatchRole::NullControl
        };
        let Some(matrix) = actual_support_pose(car, support, &ground)? else {
            self.physics.hold_support();
            return Ok(None);
        };
        self.physics.configure(
            u64::from(self.scene_epoch),
            stream.physics_map_scope().context("R1 actual map source scope absent")?.clone(),
            assets.model.clone(),
            car,
            role,
            &stream.cache,
        )?;
        self.physics.synchronize_anchor(matrix, &stream.cache)?;
        Ok(Some(matrix))
    }
    pub(super) fn begin_r1_fixed(&mut self, dt: f64) -> Result<bool> {
        if !self.physics.requested() {
            return Ok(true);
        }
        native_physics_main::clock::FixedClock::scripted(dt)?;
        if self.game.paused || self.startup_pending() || self.menu_loading {
            return Ok(false);
        }
        let Some(matrix) = self.synchronized_anchor()? else {
            return Ok(false);
        };
        if !self.physics.ready() {
            // The first swept query in a retained R2 prefix can install a
            // cooked neighbour after frame admission. Complete its bench
            // transaction without waiting for another redraw. Recheck all
            // support, since that transaction may also change rigid pins.
            #[cfg(feature = "rapier-physics")]
            if self.publish_pending_benches() {
                let stream = self.streaming.as_ref().context("R2 bench support owner absent")?;
                self.physics.synchronize_anchor(matrix, &stream.cache)?;
            }
            if !self.physics.ready() {
                return Ok(false);
            }
        }
        // No pose, cache or Scene writer between the above synchronization
        // and this point. R2 uses the same anchor with or without a Hatch.
        #[cfg(feature="rapier-physics")]
        if self.options.rapier_r2 {
            return self.physics.begin_synchronized_r2(u64::from(self.scene_epoch), dt, matrix);
        }
        let (Some(mvp), Some(stream), Some(assets), Some(gpu)) =
            (&self.mvp, &self.streaming, &self.bin_source, &self.gpu)
        else {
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
        if !self.options.rapier_r2 && controlled && self.game.car.physical.is_none() {
            if !sop_core::play::native_car::ready(&self.game.car, &ground, dt) {
                return Ok(false);
            }
            initialize_driven_original(&self.player_vehicle, &mut self.game, &ground)?;
        }
        let (car, _) = self
            .player_vehicle
            .body(&self.game, Key::Foreground)
            .unwrap();
        let admitted=self.physics.begin_fixed(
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
        )?;
        Ok(admitted)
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
    #[test]
    fn accelerated_wait_yields_before_another_full_batch_and_does_not_replay_debt() -> Result<()> {
        use native_physics_main::clock::{DT, FixedClock, TransitClock};
        use sop_core::trams::WorldSteps;
        let mut clock = FixedClock::default();
        let mut transit = TransitClock::default();
        for (scale, expected) in [(12., 1), (8., 1), (4., 3), (2., 6), (1., 9)] {
            let planned = clock.realtime(9. * DT, false)?;
            let mut steps = 0;
            let mut ticks = 0;
            for _ in 0..planned {
                steps += transit.steps(WorldSteps::new(DT, scale, false)?, 1.)?.count;
                ticks += 1;
                if ticks < planned && wait_batch_full(steps as u64, scale) {
                    clock.discard_planned(planned - ticks);
                    break;
                }
            }
            assert_eq!(ticks, expected);
            assert_eq!(steps, ticks * scale as usize);
            assert_eq!(clock.realtime(0., false)?, 0);
            assert_eq!(clock.realtime(DT, false)?, 1);
        }
        assert!((clock.dropped() - 25. * DT).abs() < 1e-10);
        assert!(wait_batch_full(7, 5.25));
        assert!(!wait_batch_full(7, 4.75));
        assert!(!wait_batch_full(12, 1.));
        Ok(())
    }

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
    #[test]
    fn actual_page_readiness_holds_before_any_height_query_and_keeps_real_errors() {
        use std::cell::Cell;
        struct Pages {
            stage: u8,
            queries: Cell<usize>,
            bad_height: bool,
        }
        impl Ground for Pages {
            fn ready(&self, x: f64, y: f64) -> bool {
                self.stage == 2 || (self.stage == 1 && x == 1. && y == -179.)
            }
            fn height(&self, _: f64, _: f64) -> f64 {
                assert_eq!(
                    self.stage, 2,
                    "unready page must not supply a fallback height"
                );
                self.queries.set(self.queries.get() + 1);
                if self.bad_height { f64::NAN } else { 7. }
            }
            fn solid(&self, _: f64, _: f64) -> bool {
                false
            }
        }
        let game = Game::default();
        for stage in [0, 1] {
            let ground = Pages {
                stage,
                queries: Cell::new(0),
                bad_height: false,
            };
            // Reproduce the old false-positive readiness path precisely.
            assert!(sop_core::play::native_car::ready(
                &game.car,
                &game.car_support.view(&ground),
                native_physics_main::DT
            ));
            assert!(
                actual_support_pose(&game.car, &game.car_support, &ground)
                    .unwrap()
                    .is_none()
            );
            assert_eq!(ground.queries.get(), 0);
        }
        let ground = Pages {
            stage: 2,
            queries: Cell::new(0),
            bad_height: false,
        };
        assert_eq!(
            actual_support_pose(&game.car, &game.car_support, &ground)
                .unwrap()
                .unwrap()[3][1],
            7.
        );
        assert_eq!(ground.queries.get(), 4);
        let bad = Pages {
            bad_height: true,
            ..ground
        };
        assert!(actual_support_pose(&game.car, &game.car_support, &bad).is_err());
        assert!(game.car.physical.is_none());
        assert_eq!(game.elapsed, 0.);
    }
}
