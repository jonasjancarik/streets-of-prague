//! Exact Source SELF/car push, climb, carrier and knock branch. No car movement.
use crate::native_motion::Key;
use sop_core::city_identity::CityActorId;
use sop_core::{
    network::NetworkError,
    person_contact::Capsule,
    play::{Game, Ground},
};
#[derive(Clone, Copy, Debug)]
pub enum Event {
    PlayerHurt {
        points: f64,
    },
    Shake {
        amount: f64,
    },
    PersonCrash {
        /// None identifies SELF, whose lifetime is scoped to the current
        /// scene. Other people keep their generation through retirement.
        victim: Option<CityActorId>,
        car: Key,
        point: [f64; 2],
        speed: f64,
        mass: f64,
    },
}
/// Full actor generation and real owner; effect delivery must match both.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize)]
pub enum SourceExternalOwner {
    Dustman,
    Medic,
    Fighter,
    #[allow(
        dead_code,
        reason = "Actual police owner is wired with the complete arrest feature"
    )]
    Officer,
    #[allow(
        dead_code,
        reason = "Inspector admission awaits its actual arrest consumer"
    )]
    Inspector,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize)]
pub struct SourceExternalKey {
    pub id: CityActorId,
    pub owner: SourceExternalOwner,
}
/// Diagnostic source mutations, not invented global gameplay/audio events.
#[derive(Clone, Copy, Debug, serde::Serialize)]
pub enum SourceMutation {
    FunicularCivilianPush{person:CityActorId,epoch:u32,car:usize,from:[f64;2],to:[f64;2]},
    FunicularExternalPush{person:SourceExternalKey,epoch:u32,car:usize,from:[f64;2],to:[f64;2]},
    FunicularPlayerPush{epoch:u32,car:usize,from:[f64;2],to:[f64;2]},
    FunicularPlayerKnock{epoch:u32,car:usize,velocity:[f64;2]},
    TramCivilianLeap{person:CityActorId,tram:sop_core::trams::TramId,normal:[f64;2]},
    TramCivilianPush{person:CityActorId,tram:sop_core::trams::TramId,from:[f64;2],to:[f64;2]},
    TramExternalPush{person:SourceExternalKey,tram:sop_core::trams::TramId,from:[f64;2],to:[f64;2]},
    TramPlayerPush{tram:sop_core::trams::TramId,from:[f64;2],to:[f64;2]},
    TramPlayerKnock{tram:sop_core::trams::TramId,velocity:[f64;2]},
    ExternalKnock {
        person: SourceExternalKey,
        car: Key,
        velocity: [f64; 2],
    },
    ExternalPush {
        person: SourceExternalKey,
        car: Key,
        from: [f64; 2],
        to: [f64; 2],
    },
    CivilianLeap {
        person: CityActorId,
        car: Key,
        normal: [f64; 2],
    },
    CivilianPush {
        person: CityActorId,
        car: Key,
        from: [f64; 2],
        to: [f64; 2],
    },
    PlayerKnock {
        car: Key,
        velocity: [f64; 2],
        carried: bool,
    },
    PlayerPush {
        car: Key,
        from: [f64; 2],
        to: [f64; 2],
    },
    PlayerCarry {
        car: Key,
        from: [f64; 2],
        to: [f64; 2],
    },
}
#[path="road_people/records.rs"]
pub mod records;
#[cfg(test)]
#[path="road_people/footing_tests.rs"]
mod footing_tests;
#[derive(Clone, Copy)]
pub struct Body {
    pub key: Key,
    pub capsule: Capsule,
}
#[derive(Clone, Copy)]
pub struct Carrier {
    pub key: Key,
    pub position: [f64; 2],
    pub heading: f64,
}
#[derive(Clone, Copy)]
#[allow(clippy::enum_variant_names, reason = "Preserve the existing Source player-contact event names")]
pub enum Mutation {
    PlayerCarry {
        car: Key,
        from: [f64; 2],
        to: [f64; 2],
    },
    PlayerPush {
        car: Key,
        from: [f64; 2],
        to: [f64; 2],
    },
    PlayerKnock {
        car: Key,
        velocity: [f64; 2],
        carried: bool,
    },
}
/// The two real host snapshots retain source order, ownership and work/record charging.
/// No registry, allocator or mutable Car is exposed to the contact branch.
pub trait Context {
    fn body(&self, key: Key) -> Result<Body, NetworkError>;
    /// Rapier delivers the impact separately. The walker still needs Source
    /// footing, carrier motion and clearance from the vehicle outline.
    fn rigid_impact(&self, _key: Key) -> Result<bool, NetworkError> { Ok(false) }
    fn query(&mut self, point: [f64; 2]) -> Result<(), NetworkError>;
    fn candidates(&self) -> usize;
    fn candidate(&self, index: usize) -> Result<Key, NetworkError>;
    fn charge(&mut self) -> Result<(), NetworkError>;
    fn record(&self) -> Result<(), NetworkError>;
    fn hit(&mut self) -> Result<(), NetworkError>;
    fn event(&mut self, event: Event) -> Result<(), NetworkError>;
    fn mutation(&mut self, mutation: Mutation) -> Result<(), NetworkError>;
    fn free(&mut self, ground: &impl Ground, point: [f64; 2]) -> Result<bool, NetworkError>;
    fn walker_free(
        &mut self,
        ground: &impl Ground,
        game: &Game,
        point: [f64; 2],
    ) -> Result<bool, NetworkError>;
}
pub fn apply(
    game: &mut Game,
    ground: &impl Ground,
    dt: f64,
    carrier: &mut Option<Carrier>,
    ctx: &mut impl Context,
) -> Result<(), NetworkError> {
    if let Some(carrier) = (*carrier)
        && game.walker.down <= 0.
        && game.walker.perch > 0.3
    {
        let body = ctx.body(carrier.key)?;
        let c = body.capsule;
        let dh = c.heading - carrier.heading;
        let cs = dh.cos();
        let sn = dh.sin();
        let rx = game.walker.x - carrier.position[0];
        let ry = game.walker.y - carrier.position[1];
        let to = [
            c.position[0] + rx * cs - ry * sn,
            c.position[1] + rx * sn + ry * cs,
        ];
        if ctx.walker_free(ground, game, to)? {
            let from = [game.walker.x, game.walker.y];
            ctx.record()?;
            [game.walker.x, game.walker.y] = to;
            ctx.mutation(Mutation::PlayerCarry {
                car: body.key,
                from,
                to,
            })?;
        }
        game.walker.h += dh;
        if c.speed > 8. {
            let lx = -c.heading.sin();
            let ly = c.heading.cos();
            let side = if (game.walker.x - c.position[0]) * lx
                + (game.walker.y - c.position[1]) * ly
                >= 0.
            {
                1.
            } else {
                -1.
            };
            let velocity = [
                c.velocity[0] * 0.6 + side * lx * 3.,
                c.velocity[1] * 0.6 + side * ly * 3.,
            ];
            ctx.record()?;
            game.walker.knock(velocity[0], velocity[1]);
            ctx.mutation(Mutation::PlayerKnock {
                car: body.key,
                velocity,
                carried: true,
            })?;
            ctx.event(Event::Shake { amount: 0.6 })?;
        }
    }
    let mut top = 0.;
    let mut under = None;
    ctx.query([game.walker.x, game.walker.y])?;
    for i in 0..ctx.candidates() {
        ctx.charge()?;
        let body = ctx.body(ctx.candidate(i)?)?;
        let c = body.capsule;
        let Some(hit) = c.hit(
            [game.walker.x, game.walker.y],
            game.walker_support.height,
            0.35,
        )?
        else {
            continue;
        };
        ctx.hit()?;
        let on = game.walker.perch > 0.3;
        if !c.two_wheel
            && game.walker.down <= 0.
            && if c.speed < 2. {
                game.walker.jumping() || on
            } else {
                (*carrier).is_some_and(|old| old.key == body.key) && on
            }
        {
            if hit.distance < c.radius {
                let height = c.top_at([game.walker.x, game.walker.y])?;
                if height > top {
                    top = height;
                    under = Some(body)
                }
            }
            continue;
        }
        if c.speed > 4. && game.walker.down <= 0. && !game.walker.airborne()
            && !ctx.rigid_impact(body.key)? {
            let velocity = [
                c.velocity[0] + hit.normal[0] * 2.,
                c.velocity[1] + hit.normal[1] * 2.,
            ];
            ctx.record()?;
            game.walker.knock(velocity[0], velocity[1]);
            ctx.mutation(Mutation::PlayerKnock {
                car: body.key,
                velocity,
                carried: false,
            })?;
            ctx.event(Event::PlayerHurt {
                points: c.speed * 2.5,
            })?;
            ctx.event(Event::Shake { amount: 0.6 })?;
            ctx.event(Event::PersonCrash {
                victim: None,
                car: body.key,
                point: [game.walker.x, game.walker.y],
                speed: c.speed,
                mass: c.mass,
            })?;
        }
        if ctx.free(ground, hit.target)? {
            let from = [game.walker.x, game.walker.y];
            ctx.record()?;
            [game.walker.x, game.walker.y] = hit.target;
            ctx.mutation(Mutation::PlayerPush {
                car: body.key,
                from,
                to: hit.target,
            })?;
        }
    }
    game.walker.perch = if top > game.walker.perch {
        game.walker.perch + (top - game.walker.perch) * (dt * 14.).min(1.)
    } else {
        top.max(game.walker.perch - dt * 5.)
    };
    (*carrier) = under
        .filter(|_| game.walker.down <= 0.)
        .map(|body| Carrier {
            key: body.key,
            position: body.capsule.position,
            heading: body.capsule.heading,
        });
    if ground.ready(game.walker.x, game.walker.y) {
        game.walker_support
            .track(ground, game.walker.x, game.walker.y);
    }
    Ok(())
}
