//! Pure source main.ts composition. Real support, boarding, covered/grid and
//! rendered-pose producers remain host-owned; no Eye/gait or crash camera here.
use super::{
    ChaseOptions, Error, FollowCamera, FollowKey, Followed, Foot, FootOptions, distance, dt_ok,
    finite,
};
use crate::{
    boarding::{InPhase, Play},
    driving::Car,
    player::Walker,
    support::{ROOFTOP, Support},
};
use serde::{Deserialize, Serialize};
#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub struct Eyes {
    pub yaw: f64,
    pub pitch: f64,
    pub still: Option<f64>,
}
#[derive(Clone, Copy, Debug, Serialize)]
pub struct Anchor {
    pub key: FollowKey,
    pub x: f64,
    pub y: f64,
}
#[derive(Clone, Copy, Debug, Default, Serialize)]
pub struct Recentring {
    anchor: Option<Anchor>,
}
#[derive(Clone, Copy, Debug)]
pub struct LookInput {
    pub dt: f64,
    pub carried: Option<Followed>,
    pub vehicle: bool,
    pub headset: bool,
}
impl Recentring {
    pub fn anchor(&self) -> Option<Anchor> {
        self.anchor
    }
    /// Source main's >2 m anchor and standing semantics, with Eyes in degrees.
    pub fn update(
        &mut self,
        camera: &mut FollowCamera,
        eyes: &mut Eyes,
        input: LookInput,
    ) -> Result<bool, Error> {
        dt_ok(input.dt)?;
        finite([eyes.yaw, eyes.pitch, eyes.still.unwrap_or(1.)])?;
        if let Some(v) = input.carried {
            finite([v.x, v.y])?;
        } else if input.vehicle {
            return Err(Error::Invalid);
        }
        let mut memory = *self;
        let mut follow = *camera;
        let mut next = *eyes;
        let carried = input.carried;
        if (carried.is_some() && next.still.unwrap_or(1.) <= 0.4)
            || memory.anchor.map(|a| a.key) != carried.map(|v| v.key)
        {
            memory.anchor = carried.map(|v| Anchor {
                key: v.key,
                x: v.x,
                y: v.y,
            });
        }
        let moved = match (carried, memory.anchor) {
            (Some(v), Some(a)) => distance(v.x - a.x, v.y - a.y) > 2.,
            _ => false,
        };
        if carried.is_some() && !moved {
            next.still = Some(next.still.unwrap_or(1.) + input.dt);
        } else if carried.is_some() && !input.headset {
            follow.recentre_inner(&mut next, input.dt);
        } else if input.vehicle {
            next.still = Some(next.still.unwrap_or(1.) + input.dt);
            if next.still.unwrap() > 0.4 {
                let k = (-input.dt * 5.).exp();
                next.yaw = if next.yaw.abs() < 0.05 {
                    0.
                } else {
                    next.yaw * k
                };
                next.pitch = if next.pitch.abs() < 0.05 {
                    0.
                } else {
                    next.pitch * k
                };
            }
        }
        finite([next.yaw, next.pitch, next.still.unwrap_or(1.)])?;
        follow.check()?;
        *self = memory;
        *camera = follow;
        *eyes = next;
        Ok(moved)
    }
}
#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
#[serde(tag = "kind", content = "height", rename_all = "snake_case")]
pub enum Floor {
    /// The actual source ground result. None is unready, never zero/terrain.
    Ground(Option<f64>),
    /// Source deep && body ? body.gz ?? 0. None is a known absent gz field.
    Deep(Option<f64>),
}
impl Floor {
    fn height(self) -> Result<f64, Error> {
        let z = match self {
            Self::Ground(z) => z.ok_or(Error::Unready)?,
            Self::Deep(z) => z.unwrap_or(0.),
        };
        finite([z])?;
        Ok(z)
    }
    fn deep(self) -> bool {
        matches!(self, Self::Deep(_))
    }
}
#[derive(Clone, Copy, Debug, Serialize)]
pub struct PreparedFoot {
    pub actor: Foot,
    pub options: FootOptions,
    pub blocked: bool,
}
pub fn foot(
    walker: &Walker,
    support: &Support,
    play: Option<Play>,
    floor: Floor,
    yaw: f64,
    pitch: f64,
) -> Result<PreparedFoot, Error> {
    finite([
        walker.x,
        walker.y,
        walker.h,
        walker.z,
        walker.perch,
        yaw,
        pitch,
    ])?;
    let lift = if walker.flight.is_some() {
        walker.z
    } else {
        walker.z * 0.35
    };
    let door_yaw = match play {
        Some(Play::In {
            phase: InPhase::Sit,
            h0,
            ..
        }) => h0 - walker.h,
        _ => 0.,
    };
    finite([door_yaw])?;
    let base = floor.height()? + lift + walker.perch + 1.75;
    let yaw = yaw + door_yaw;
    finite([base, yaw])?;
    Ok(PreparedFoot {
        actor: Foot {
            x: walker.x,
            y: walker.y,
            h: walker.h,
        },
        options: FootOptions { base, yaw, pitch },
        blocked: support.level != Some(ROOFTOP) && walker.flight.is_none(),
    })
}
#[derive(Clone, Copy, Debug, Serialize)]
pub struct PreparedCar {
    pub actor: Followed,
    pub options: ChaseOptions,
    pub blocked: bool,
}
/// Ordinary source inCar composition. Generic chase still accepts exact source
/// tram/heli options, but no unsupported actor/floor producer is invented here.
pub fn car(
    car: &Car,
    key: FollowKey,
    floor: Floor,
    covered: bool,
    yaw: f64,
    pitch: f64,
) -> Result<PreparedCar, Error> {
    if car.bridge().is_some_and(|b| b.fatal().is_some())
        || car
            .physical
            .as_ref()
            .is_some_and(|p| p.fatal_rim().is_some())
    {
        return Err(Error::Invalid);
    }
    let shape = car.dimensions();
    let ground = if car
        .bridge()
        .is_some_and(|b| b.snapshot().overboard.is_some())
        && (car.physical.is_some() || car.external_motion.is_some())
    {
        car.origin[2]
    } else {
        floor.height()?
    };
    let speed = car.forward();
    finite([
        car.x,
        car.y,
        car.h,
        car.vx,
        car.vy,
        ground,
        shape.length,
        shape.height,
        speed,
        yaw,
        pitch,
    ])?;
    Ok(PreparedCar {
        actor: Followed {
            key,
            x: car.x,
            y: car.y,
            h: car.h,
            vx: car.vx,
            vy: car.vy,
        },
        options: ChaseOptions {
            ground,
            len: shape.length,
            tall: shape.height,
            car: true,
            tram: false,
            forward_speed: speed,
            slide: car.physical.is_some(),
            yaw,
            pitch,
        },
        blocked: !floor.deep() && !covered,
    })
}
