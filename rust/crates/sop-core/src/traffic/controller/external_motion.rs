//! Source AI intent for a separately owned physical mover. No body advancement.
use super::*;

/// Source Traffic's rear-lane reference, distinct from physical axle geometry.
/// Bus/Minibus deliberately use Source's 6m default, not their 7.2/4.5m axles.
#[derive(Clone, Copy)]
pub(super) struct HeavyReference {
    pub wheelbase: f64,
    pub centre_offset: f64,
}
pub(super) fn heavy_reference(car: &Car) -> Option<HeavyReference> {
    let c = car.four_wheel()?;
    let wheelbase = match c.class {
        FourWheelClass::Bus | FourWheelClass::Minibus => 6.,
        FourWheelClass::Truck
        | FourWheelClass::Artic
        | FourWheelClass::Garbage
        | FourWheelClass::Fire => c.axles.front - c.axles.rear,
        _ => return None,
    };
    Some(HeavyReference {
        wheelbase,
        centre_offset: wheelbase * 0.42,
    })
}

#[derive(Clone, Copy, Debug, serde::Serialize)]
pub struct MotionIntent {
    pub target: [f64; 2],
    pub heading: f64,
    /// Signed longitudinal request. Forward is the ordinary Source speed;
    /// negative is only a rear-clearance-checked four-wheel retreat or taxi shunt
    /// (at most 1.2 m/s). This is intent for pedals, never a velocity assignment.
    pub speed: f64,
    pub braking: bool,
}
impl Agent {
    /// A newly constructed Source agent has a real route/speed before its first
    /// ordinary AI update. This read-only initial intent consumes no RNG/time.
    pub fn motion_intent(&self) -> MotionIntent {
        self.controller.motion_intent.unwrap_or_else(|| {
            let p = self
                .route
                .lookahead(
                    2. + self.speed * 0.4
                        + heavy_reference(&self.vehicle.car).map_or(0., |r| r.centre_offset),
                )
                .p;
            MotionIntent {
                target: [p.x + p.ang.sin() * self.off, p.y - p.ang.cos() * self.off],
                heading: p.ang,
                speed: self.speed,
                braking: self.vehicle.car.braking,
            }
        })
    }
}
/// Keep the current authored route cursor at the real physical position. Only
/// the actual head and its adjacent leg can win; no arbitrary graph shortcut.
/// The caller advances once at the original Source route-choice/RNG boundary.
pub(super) fn actual_progress(a: &Agent, point_limit: usize) -> Result<f64, NetworkError> {
    let c = &a.vehicle.car;
    let head = &a.route.legs()[0];
    let offset = heavy_reference(c).map_or(0., |r| r.centre_offset);
    let x = c.x - c.h.cos() * offset;
    let y = c.y - c.h.sin() * offset;
    let count = a
        .route
        .legs()
        .iter()
        .take(2)
        .try_fold(0usize, |n, l| n.checked_add(l.path().pts().len()))
        .ok_or(NetworkError::Limit("external route work"))?;
    if count > point_limit {
        return Err(NetworkError::Limit("external route work"));
    }
    let p = crate::network::project(head.path(), x, y, head.start(), head.end());
    if !p.d.is_finite() {
        return Err(NetworkError::Invalid("external route projection"));
    }
    let mut station = p.s.clamp(head.start(), head.end());
    if let Some(next) = a.route.legs().get(1) {
        let end = head.path().at(head.end());
        let reach = 2. + c.speed() / 60.;
        // A physical turn can cross the connector end outside its 2 m
        // circle. Only the immediately adjoining, forward-facing return
        // lane within Source's lateral envelope can take over.
        let near = (x - end.x).hypot(y - end.y) <= reach;
        let returning = a.controller.taxi.is_some()
            && head.turn().is_some_and(|t| t >= 3.05)
            && turn_of(c.h, next.path().at(next.start()).ang).abs() < 0.8;
        if near || returning {
            let q = crate::network::project(next.path(), x, y, next.start(), next.end());
            if q.d < p.d && q.s > next.start() && (near || q.d <= 3.2) {
                station = head.end() + q.s.clamp(next.start(), next.end()) - next.start();
            }
        }
    }
    Ok(station - a.route.station())
}

/// Relative closest approach of two Source collision circles during the
/// physical braking horizon. Ignore separating pairs and limit straight-line
/// extrapolation through turns. Stationary queues use the normal gap policy.
pub(super) fn crossing_conflict(
    [x, y]: [f64; 2],
    [vx, vy]: [f64; 2],
    radius: f64,
    speed: f64,
) -> bool {
    let closing = -(x * vx + y * vy);
    if closing <= 0. {
        return false;
    }
    let horizon = (0.18 + speed / 5.5).min(1.5);
    let time = (closing / (vx * vx + vy * vy)).min(horizon);
    (x + vx * time).powi(2) + (y + vy * time).powi(2) < (radius + 0.15).powi(2)
}

#[cfg(test)]
#[test]
fn passenger_taxi_yields_to_crossing_rear_before_lane_entry() {
    // Újezd step 6862, taxi 30 and sedan 1. Replay with the front
    // and rear sample points 1.35 m from their respective centres.
    let x = -4352.8192 - -4353.8188 - 1.35 * ((-0.7718_f64).cos() + 1.7033_f64.cos());
    let y = 2236.5779 - 2232.9424 - 1.35 * ((-0.7718_f64).sin() + 1.7033_f64.sin());
    let (vx, vy) = (4.0826 + 0.6866, -2.5623 - 6.7969);
    for lead in [0., 0.5, 0.8] {
        assert!(crossing_conflict([x - lead * vx, y - lead * vy], [vx, vy], 1.8, 6.83));
    }
    assert!(!crossing_conflict([x, y], [-vx, -vy], 1.8, 6.83));
    assert!(!crossing_conflict([x + 4., y], [vx, vy], 1.8, 6.83));
    assert!(!crossing_conflict([x, y + 30.], [vx, vy], 1.8, 6.83));
}

// The physical brake transmits about 0.62 of the nominal deceleration.
// Leave room for tyre slip and pedal response. Only count escape speed
// along our heading, so a stopped or crossing vehicle gets the full gap.
pub(super) fn taxi_approach(gap: f64, forward: f64, buffer: f64) -> f64 {
    let distance = (gap - buffer).max(0.);
    (forward.max(0.).powi(2) + 2. * 3.8 * distance).sqrt()
}

#[cfg(test)]
#[test]
fn taxi_brakes_before_reaching_a_stopped_crossing_car() {
    // At 11 m/s Source's app following curve still requests acceleration
    // with 13 metres left. A physical cab needs to be braking already.
    assert!(taxi_approach(13., 0., 0.8) < 11.);
    assert_eq!(taxi_approach(13., -1., 0.8), taxi_approach(13., 0., 0.8));
    assert!(taxi_approach(13., 9., 0.8) > 11.);
    assert_eq!(taxi_approach(0.7, 0., 0.8), 0.);
}

// A route may join twin lanes with a straight transverse connector narrower
// than the physical turning circle. Follow that exact connector with a
// three-point turn. Only steering and pedals change, never pose or route.
pub(super) fn taxi_turn(a: &Agent, obstacles: &[Obstacle], dt: f64) -> Option<MotionIntent> {
    a.controller.taxi.as_ref()?;
    let car = &a.vehicle.car;
    let profile = car.four_wheel()?;
    let head = &a.route.legs()[0];
    let (link, exit, approach) = if head.edge().is_some() {
        (
            a.route.legs().get(1)?,
            a.route.legs().get(2)?,
            head.end() - a.route.station(),
        )
    } else {
        (head, a.route.legs().get(1)?, 0.)
    };
    if approach > 1. || link.turn()? < 3.05 {
        return None;
    }
    let outgoing = exit.path().at(exit.start());
    let start = link.path().at(link.start());
    let width = (outgoing.x - start.x).hypot(outgoing.y - start.y);
    let radius = profile.physical_spec.radius;
    if width < 0.5 || width >= 2. * radius {
        return None;
    }
    let side = ((outgoing.x - start.x) * outgoing.ang.sin()
        - (outgoing.y - start.y) * outgoing.ang.cos())
    .signum();
    let remaining = side * turn_of(car.h, outgoing.ang);
    if (-2.9..0.35).contains(&remaining) {
        return None;
    }
    let (fx, fy) = (car.h.cos(), car.h.sin());
    let forward = car.vx * fx + car.vy * fy;
    // Two forward arcs and one opposite-lock reverse arc. Start braking
    // before each change of gear to account for steering and inertia.
    let sweep = ((2. * radius - width) / (4. * radius)).acos();
    let backing = remaining > sweep && remaining < std::f64::consts::PI - sweep + 0.12;
    let speed = if backing {
        let tail = a.vehicle.collision_offsets().next()?;
        let key = CarKey(a.vehicle.id().encoded());
        let blocked = obstacles.iter().any(|o| {
            if o.car_key == Some(key) || apart(o.z, a.vehicle.support.height) {
                return false;
            }
            let dx = o.x - car.x;
            let dy = o.y - car.y;
            let along = dx * fx + dy * fy;
            let lateral = dx * fy - dy * fx;
            let margin = a.vehicle.collision_radius() + o.r + 0.55;
            along < tail
                && lateral.abs() < margin
                && tail - along < 1.2 * dt + (margin * margin - lateral * lateral).sqrt()
        });
        if blocked { 0. } else { -1.2 }
    } else {
        a.speed.min(2.4)
    };
    let lock = if (backing && forward < 0.15) || (!backing && forward < -0.15) {
        -side
    } else {
        side
    };
    let along = if backing { -1. } else { 1. };
    Some(MotionIntent {
        target: [
            car.x + fx * along - fy * lock,
            car.y + fy * along + fx * lock,
        ],
        heading: outgoing.ang,
        speed,
        braking: speed == 0. || forward > speed + 0.4,
    })
}
