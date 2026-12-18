//! Insertion-ordered aircraft explosions on the retained positive Source frame.
//! Every chosen support and mutable car owner is checked before emission/RNG.
use super::*;
use crate::native_motion::HostBodies;
use sop_core::{helicopter as air, network::NetworkError, play::Ground};
pub(crate) struct Credit {
    pub epoch: u32,
    pub stamp: u64,
    pub dt: f64,
    pub me: [f64; 2],
    pub receipt: (u64, u64),
    frame: native_motion::SourceFrame,
    next: usize,
}
#[derive(Clone, Copy)]
pub(crate) enum HealthStage {
    Prepare,
    Apply,
}
pub(crate) enum HealthResult {
    Hold,
    Ready { clear_air: bool },
}
pub(crate) struct Frame<'a, H, W, E> {
    pub state: &'a mut State,
    pub host: &'a mut H,
    pub traffic: &'a mut native_traffic::NativeTraffic,
    pub motion: &'a mut native_motion::NativeMotion,
    pub parked: Option<&'a mut crate::native_parking_registry::Registry>,
    pub sources: &'a mut native_fire_sources::Sources,
    pub fires: &'a mut native_fires::State,
    pub particles: &'a mut native_fire_particles::Particles,
    pub world: &'a W,
    pub environment: &'a E,
    pub epoch: u32,
    pub stamp: u64,
    pub dt: f64,
    pub me: [f64; 2],
    pub receipt: (u64, u64),
    pub sound: Option<&'a mut audio::Sound>,
    pub ear: Option<sop_app::sound::EarRight>,
    pub shake: &'a mut f64,
    /// Source hapticBlast beside sound.boom; the host's sole haptic owner.
    pub haptics: Option<crate::native_gamepad::BlastSink<'a>>,
}
fn player<H: HostBodies>(host: &H, air: Option<(Key, Snapshot)>) -> Result<[f64; 3]> {
    if let Some((_, a)) = air {
        return Ok([a.point[0], a.point[1], a.z]);
    }
    let game = host.game();
    if game.driving {
        let b = host
            .body(host.controlled_key())
            .context("aircraft explosion actual driven support")?;
        Ok([
            b.car.x,
            b.car.y,
            b.support
                .height
                .context("aircraft explosion controlled height")?,
        ])
    } else {
        Ok([
            game.walker.x,
            game.walker.y,
            game.walker
                .flight
                .map(|f| f.height)
                .or_else(|| {
                    game.walker_support
                        .height
                        .map(|h| h + game.walker.visual_offset())
                })
                .context("aircraft explosion actual Walker height")?,
        ])
    }
}
pub(crate) fn update<H: HostBodies, W: Ground, E: native_fire::Environment>(
    mut f: Frame<'_, H, W, E>,
    random: &mut impl FnMut() -> f64,
    mut hurt: impl FnMut(
        HealthStage,
        &mut H,
        &mut native_traffic::NativeTraffic,
        &mut native_motion::NativeMotion,
        Option<(Key, Snapshot)>,
        f64,
        &mut dyn FnMut() -> f64,
        &mut native_fire_sources::Sources,
        &mut native_fires::State,
        Option<&mut crate::native_parking_registry::Registry>,
    ) -> Result<HealthResult, NetworkError>,
) -> Result<bool> {
    if f.state.effects_finished == Some((f.epoch, f.stamp)) {
        return Ok(true);
    }
    anyhow::ensure!(
        f.epoch > 0 && f.stamp > 0 && f.dt > 0.,
        "actual aircraft effects frame"
    );
    if f.state.effects.is_none() {
        f.state.effects = Some(Credit {
            epoch: f.epoch,
            stamp: f.stamp,
            dt: f.dt,
            me: f.me,
            receipt: f.receipt,
            frame: f
                .motion
                .retain_source_frame(f.epoch)
                .map_err(|e| anyhow::anyhow!("aircraft Source frame receipt: {e:?}"))?,
            next: 0,
        });
    }
    let credit = f.state.effects.as_ref().unwrap();
    anyhow::ensure!(
        credit.epoch == f.epoch
            && credit.stamp == f.stamp
            && credit.dt == f.dt
            && credit.me == f.me
            && credit.receipt == f.receipt
            && f.receipt.0 == u64::from(f.epoch)
            && f.motion.active_source_frame(&credit.frame, f.epoch).ok() == Some(f.stamp)
            && f.state
                .owner
                .as_deref()
                .is_some_and(|o| o.finished(f.receipt.1)),
        "same retained aircraft Source prefix"
    );
    loop {
        let i = f.state.effects.as_ref().unwrap().next;
        let owner = f
            .state
            .owner
            .as_deref()
            .context("aircraft actual effects owner")?;
        let Some(entry) = owner.entries().get(i) else {
            f.state.effects = None;
            f.state.effects_finished = Some((f.epoch, f.stamp));
            return Ok(true);
        };
        if !entry.exploded {
            f.state.effects.as_mut().unwrap().next += 1;
            continue;
        }
        let key = entry.key;
        let a = entry.aircraft.snapshot();
        anyhow::ensure!(
            key.epoch() == f.epoch && a.wrecked && !owner.pending(),
            "aircraft explosion actual committed Source pose"
        );
        if !f
            .environment
            .scope(a.point, a.point, sop_core::fire::BLAST)?
        {
            return Ok(false);
        }
        let surface = match air::surface(f.world, a.point, a.z) {
            Ok(v) => v,
            Err(air::Error::Waiting(p)) => {
                f.state.interaction_needed = Some(p);
                return Ok(false);
            }
            Err(e) => anyhow::bail!("actual aircraft explosion surface: {e:?}"),
        };
        let controlled = f.host.controlled_key();
        let driving = f.host.game().driving || f.host.game().boarding.active();
        f.sources.collect_with_parked(
            f.epoch,
            f.stamp,
            native_fire_sources::Phase::PlayerAir,
            f.host,
            f.traffic,
            f.motion,
            |k| driving && k == controlled,
            |_| false,
            f.parked.as_deref(),
        )?;
        f.sources.near(f.traffic, a.point, sop_core::fire::BLAST)?;
        let current = f.state.current();
        let p = player(f.host, current)?;
        let d = (a.point[0] - p[0])
            .hypot(a.point[1] - p[1])
            .hypot(a.z - p[2]);
        let damage = 100. * (1. - d / sop_core::fire::BLAST).max(0.);
        if matches!(
            hurt(
                HealthStage::Prepare,
                f.host,
                f.traffic,
                f.motion,
                current,
                damage,
                random,f.sources,f.fires,f.parked.as_deref_mut()
            )?,
            HealthResult::Hold
        ) {
            return Ok(false);
        }
        // No fallible Source query or IO remains past this first cosmetic/RNG.
        f.particles
            .aircraft_fireball(key, [a.point[0], a.point[1], a.z], random)?;
        if let Some(sound) = f.sound.as_deref_mut() {
            sound.boom(d, a.point[0] - p[0], a.point[1] - p[1], f.ear);
        }
        if let Some(haptics) = f.haptics.as_mut() {
            haptics.blast(d);
        }
        *f.shake = (*f.shake).max(1.4 * 30. / (30. + d));
        let occupied = current.is_some_and(|(k, _)| k == key);
        if occupied {
            let game = f.host.game_mut();
            [game.walker.x, game.walker.y] = a.point;
            game.walker.end_flight();
            game.walker.z = 0.;
            game.walker.perch = 0.;
            game.walker_support
                .place(f.world, a.point[0], a.point[1], surface.level);
            game.walker_support.height = Some(a.z);
            f.state.owner.as_deref_mut().unwrap().set_occupied(None)?;
        }
        let result = hurt(
            HealthStage::Apply,
            f.host,
            f.traffic,
            f.motion,
            if occupied { None } else { current },
            damage,
            random,f.sources,f.fires,f.parked.as_deref_mut(),
        )?;
        match result {
            HealthResult::Ready { clear_air: true } => {
                f.state.owner.as_deref_mut().unwrap().set_occupied(None)?
            }
            HealthResult::Ready { clear_air: false } => {}
            HealthResult::Hold => anyhow::bail!("aircraft recovery changed after preflight"),
        }
        // Later aircraft already received this exact hit in their pure Source
        // request before their own update. Earlier ones receive it now.
        for n in 0..i {
            let other = &f.state.owner.as_deref().unwrap().entries()[n];
            let b = other.aircraft.snapshot();
            let points = 120.
                * (1.
                    - (a.point[0] - b.point[0])
                        .hypot(a.point[1] - b.point[1])
                        .hypot(a.z - b.z)
                        / sop_core::fire::BLAST)
                    .max(0.);
            let other = other.key;
            f.state.owner.as_deref_mut().unwrap().hit(other, points)?;
        }
        let mut n = 0;
        while let Some(car) = f.sources.near_key(n) {
            n += 1;
            let b = f
                .sources
                .body(car)
                .context("aircraft explosion actual car snapshot")?;
            let points = 120.
                * (1.
                    - (a.point[0] - b.point[0])
                        .hypot(a.point[1] - b.point[1])
                        .hypot(a.z - b.ground)
                        / sop_core::fire::BLAST)
                    .max(0.);
            f.sources.mutate_with_parked(car, f.host, f.traffic, f.motion, |car| {
                car.damage += points;
                Ok(())
            }, f.parked.as_deref_mut())?;
            f.fires.check(f.sources.body(car).unwrap())?;
        }
        f.state
            .owner
            .as_deref_mut()
            .unwrap()
            .consume_explosion(key)?;
        f.state.interaction_needed = None;
        f.state.effects.as_mut().unwrap().next += 1;
    }
}
