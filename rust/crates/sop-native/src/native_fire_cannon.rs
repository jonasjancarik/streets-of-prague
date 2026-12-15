//! Source's player cannon phase: after responders, before Traffic. Readiness is
//! checked before tank/knock/RNG; a retained Main prefix retries only this phase.
use crate::{
    native_crowd::NativeCrowd,
    native_fire,
    native_fire_sources::{self, Sources},
    native_fires,
    native_motion::{HostBodies, NativeMotion},
    native_police,
    native_traffic::NativeTraffic,
    navigation::Navigation,
};
use sop_core::{
    cannon::{self, Cannon},
    crowd::State as PersonState,
    network::NetworkError,
    play::Ground,
};
use sop_world::streaming::Coverage;
#[allow(
    clippy::too_many_arguments,
    reason = "Actual linear Source owners and read-only providers remain independent"
)]
pub(crate) fn update<H: HostBodies, E: native_police::Environment, F: native_fire::Environment>(
    cannon: &mut Cannon,
    fires: &mut native_fires::State,
    sources: &mut Sources,
    bodies: &mut native_police::Bodies<'_, H>,
    traffic: &mut NativeTraffic,
    motion: &mut NativeMotion,
    parked:Option<&mut crate::native_parking_registry::Registry>,
    crowd: &mut NativeCrowd,
    environment: &E,
    fire_environment: &F,
    navigation: &Navigation,
    coverage: &Coverage,
    dim: f64,
    epoch: u32,
    stamp: u64,
    dt: f64,
    held: bool,
    knocked: &mut u64,
    random: &mut impl FnMut() -> f64,
) -> Result<bool, NetworkError> {
    sources.ensure_live_room(traffic.police_ids())?;fires.prepare_source_union(traffic.police_ids())?;
    let active = bodies.game().driving
        && sop_core::traffic::CityVehicle::supported_fire_body(&bodies.game().car);
    let c = &bodies.game().car;
    let at = [c.x, c.y];
    let h = c.h;
    let spec = c.dimensions();
    let key = native_fire_sources::source_key(bodies.controlled_key());
    let body = active.then_some(cannon::Body {
        point: at,
        heading: h,
        length: spec.length,
        height: spec.height,
    });
    let mut next = *cannon;
    if active && held {
        let from = [
            at[0] + h.cos() * spec.length * 0.2,
            at[1] + h.sin() * spec.length * 0.2,
        ];
        let to = [
            at[0] + h.cos() * cannon::REACH,
            at[1] + h.sin() * cannon::REACH,
        ];
        if !fire_environment.scope(from, from, 0.)? || !fire_environment.scope(to, to, 0.)? {
            return Ok(false);
        }
    }
    let level = bodies.game().car_support.level.unwrap_or(0);
    next.update(dt, body, held, |x, y| {
        environment.world().level_height(x, y, level)
    })?;
    if next.jet.is_some()
        && let Some(police) = bodies.police.as_deref()
    {
        // Crime witnesses may need geometry beyond the nozzle endpoints. Do
        // not call crime with an unknown LOS after the first actual knock.
        for p in crowd.poses() {
            let point = [p.x, p.y];
            if p.state != PersonState::Down
                && next.hit(at, point, 1.8).is_some()
                && let Some(missing) =
                    police.sight_support(traffic, environment.world(), coverage, point, crowd)?
            {
                fire_environment.scope(missing, missing, 0.)?;
                return Ok(false);
            }
        }
        for o in police.contact_officers() {
            if o.state.down <= 0.
                && next.hit(at, o.actor.point, 1.8).is_some()
                && let Some(missing) = police.sight_support(
                    traffic,
                    environment.world(),
                    coverage,
                    o.actor.point,
                    crowd,
                )?
            {
                fire_environment.scope(missing, missing, 0.)?;
                return Ok(false);
            }
        }
    }
    *cannon = next;
    if cannon.jet.is_none() {
        return Ok(true);
    }
    let controlled = bodies.controlled_key();
    let player = bodies.game().driving || bodies.game().boarding.active();
    sources.collect_with_parked(
        epoch,
        stamp,
        native_fire_sources::Phase::Cannon,
        bodies,
        traffic,
        motion,
        |k| k == controlled && player || bodies.service_driven(k),
        |_| false,parked.as_deref(),
    )?;
    // Source uses all actual cars here, unlike spatial flame/blast queries.
    let mut i = 0;
    while let Some(b) = sources.body_at(i) {
        let live=sources.source_live_at(i);
        i += 1;
        if !live {continue;}
        let other = b.key;
        if other != key
            && fires.on_fire(other, b.state.burnt)
            && cannon.hit(at, b.point, 2. + b.length / 2.).is_some()
        {
            use native_fire::Targets;
            sources.douse(fires, other, cannon::HOSE * dt)?;
        }
    }
    sources.flush_with_parked(
        epoch,
        stamp,
        native_fire_sources::Phase::Cannon,
        bodies,
        traffic,
        motion,parked,
    )?;
    let velocity = cannon.direction.map(|v| v * 3.);
    for i in 0..crowd.poses().len() {
        let p = crowd.poses()[i];
        let point = [p.x, p.y];
        if p.state != PersonState::Down && cannon.hit(at, point, 1.8).is_some() {
            crowd.fire_knock(p.id, velocity, 0, random)?;
            *knocked = knocked
                .checked_add(1)
                .ok_or(NetworkError::Limit("Source cannon knocked statistic"))?;
            if let Some(police) = bodies.police.as_deref_mut() {
                police.crime(
                    sop_core::police::Crime::Knock,
                    point,
                    None,
                    environment,
                    traffic,
                    motion,
                    crowd,
                    navigation,
                    coverage,
                    dim,
                    random,
                )?;
            }
        }
    }
    if let Some(police) = bodies.police.as_deref_mut() {
        let count = police.officers_mut().len();
        for i in 0..count {
            let o = &mut police.officers_mut()[i];
            let point = o.actor.point;
            if o.state.down <= 0. && cannon.hit(at, point, 1.8).is_some() {
                o.state.knock(&mut o.actor, velocity)?;
                police.crime(
                    sop_core::police::Crime::HitCop,
                    point,
                    None,
                    environment,
                    traffic,
                    motion,
                    crowd,
                    navigation,
                    coverage,
                    dim,
                    random,
                )?;
            }
        }
    }
    // Source does not knock Medical or Inspector with the water cannon.
    if let Some(fire) = bodies.fire.as_deref_mut() {
        for p in fire.crew_mut() {
            if p.policy.down <= 0. && cannon.hit(at, p.policy.point, 1.8).is_some() {
                p.knock(velocity)?;
            }
        }
    }
    Ok(true)
}
