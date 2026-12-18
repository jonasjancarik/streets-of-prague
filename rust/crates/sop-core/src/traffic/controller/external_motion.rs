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
/// Source's segment query can project beyond the lane's trimmed end.
/// Compare the actual endpoints when choosing between adjacent route legs.
fn on_leg(leg: &RouteLeg, x: f64, y: f64) -> Projection {
    let mut p = project(leg.path(), x, y, leg.start(), leg.end());
    if p.s < leg.start() || p.s > leg.end() {
        p.s = p.s.clamp(leg.start(), leg.end());
        let end = leg.path().at(p.s);
        p.d = (x - end.x).hypot(y - end.y);
        p.ang = end.ang;
    }
    p
}

fn physical_station(head: &RouteLeg, next: &RouteLeg, [x, y]: [f64; 2], heading: f64, reach: f64) -> f64 {
    let p = on_leg(head, x, y);
    let end = head.path().at(head.end());
    let near = (x - end.x).hypot(y - end.y) <= reach;
    let returning = head.turn().is_some_and(|t| t >= 3.05)
        && turn_of(heading, next.path().at(next.start()).ang).abs() < 0.8;
    // A real chassis can miss the 2m endpoint circle on either side of a
    // curve. Require the current leg to be exhausted and the adjacent leg
    // to be closer, forward-facing and within Source's lateral envelope.
    if near || returning || p.s == head.end() {
        let q = on_leg(next, x, y);
        if q.s > next.start() && q.d < p.d
            && (near || (q.d <= 3.2 && (returning || turn_of(heading, q.ang).abs() < 0.8)))
        {
            return head.end() + (q.s - next.start());
        }
    }
    p.s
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
    // Source places route traffic directly. Every physical driver instead
    // needs the same trimmed comparison against the real chassis reference.
    let station = if let Some(next) = a.route.legs().get(1) {
        physical_station(head, next, [x, y], c.h, 2. + c.speed() / 60.)
    } else {
        let p = on_leg(head, x, y);
        if !p.d.is_finite() {
            return Err(NetworkError::Invalid("external route projection"));
        }
        p.s
    };
    if !station.is_finite() {
        return Err(NetworkError::Invalid("external route projection"));
    }
    Ok(station - a.route.station())
}

/// A physical bus cannot pass through an opposing body during Source's
/// timed ignore interval. Share the missing lateral clearance before the
/// noses meet. Measure against each opposing collision circle, including
/// the overhang through bends. Existing lane, parked-car and merge limits
/// cap the request, and the ordinary lateral controller still slews it.
pub(super) fn bus_meeting_offset(
    along: f64,
    side: f64,
    half_length: f64,
    clearance: f64,
    current: f64,
) -> Option<f64> {
    if along < -half_length || side.abs() > clearance + 0.5 {
        return None;
    }
    // Require right-hand running. Once the circles are abreast, retain
    // clearance until the tail has passed instead of cutting back early.
    Some(current + (clearance + side) * 0.5)
}

#[cfg(test)]
#[test]
fn opposing_buses_share_the_missing_width_and_release_after_passing() {
    assert_eq!(bus_meeting_offset(12., 0., 6., 2.8, 0.), Some(1.4));
    assert_eq!(bus_meeting_offset(0., -2.8, 6., 2.8, 1.4), Some(1.4));
    assert_eq!(bus_meeting_offset(-6.1, -2.8, 6., 2.8, 1.4), None);
    assert_eq!(bus_meeting_offset(5., -4., 6., 2.8, 0.), None);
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
pub(super) fn physical_approach(gap: f64, forward: f64, buffer: f64) -> f64 {
    let distance = (gap - buffer).max(0.);
    (forward.max(0.).powi(2) + 2. * 3.8 * distance).sqrt()
}

#[cfg(test)]
#[test]
fn physical_drivers_brake_before_reaching_a_stopped_crossing_car() {
    // At 11 m/s Source's app following curve still requests acceleration
    // with 13 metres left. A physical cab needs to be braking already.
    assert!(physical_approach(13., 0., 0.8) < 11.);
    assert_eq!(physical_approach(13., -1., 0.8), physical_approach(13., 0., 0.8));
    assert!(physical_approach(13., 9., 0.8) > 11.);
    assert_eq!(physical_approach(0.7, 0., 0.8), 0.);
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

// Real short block on Zubatého, tile 51_59. The mirrored layout also
// exercises both directions without using any simulation pose override.
#[cfg(test)]
mod junction_tests {
    use super::*;
    use std::f64::consts::PI;

    fn junction(mirror: bool) -> (DriveGraph, DriveBatch, Route) {
        let mut edges: Vec<RawStreetEdge> = serde_json::from_str(r#"[{"id":"338798771>338798772>0","u":"338798771","v":"338798772","hw":"residential","name":"Drtinova","oneway":true,"lanes":1,"maxspeed":null,"width":3.75,"bridge":false,"surface":"asphalt","pts":[[-4544.87,1773.92],[-4537.86,1910.92],[-4537.17,1924.66]],"kerb":[2.66,1.88]},{"id":"338798772>25675010>0","u":"338798772","v":"25675010","hw":"residential","name":"Zubatého","oneway":false,"lanes":null,"maxspeed":null,"width":9,"bridge":false,"surface":"asphalt","pts":[[-4537.17,1924.66],[-4549.23,1924.81]],"kerb":[6.76,7.1]},{"id":"25675010>338798771>0","u":"25675010","v":"338798771","hw":"residential","name":"Drtinova","oneway":true,"lanes":1,"maxspeed":null,"width":3.75,"bridge":false,"surface":"asphalt","pts":[[-4549.23,1924.81],[-4549.67,1914.02],[-4549.77,1911.47],[-4556.06,1775.62],[-4556.39,1769.22],[-4562.25,1666.01],[-4562.35,1664.19],[-4561.05,1661.99],[-4559.28,1660.4],[-4556.67,1659.62],[-4553.96,1659.96],[-4551.96,1661.42],[-4550.82,1663.81],[-4545.23,1768.38],[-4544.87,1773.92]],"kerb":[2.51,2.62]}]"#).unwrap();
        if mirror {
            for edge in &mut edges {
                for p in &mut edge.pts {
                    p[0] = -p[0];
                }
            }
        }
        let mut graph = DriveGraph::default();
        let receipt = graph.add_batch(edges).unwrap();
        let route = Route::new(
            &graph, graph.get("338798771>338798772>0").unwrap().clone(), 80.,
            &mut RouteChoice { random:&mut ||0.25, pick:None },
            RouteOptions::default(), SearchLimits::default(),
        ).unwrap();
        (graph, receipt, route)
    }

    #[test]
    fn short_blocks_keep_the_adjacent_turn_and_refuse_opposite_or_remote_lane() {
        for mirror in [false, true] {
            let (_graph, _receipt, route) = junction(mirror);
            let legs = route.legs();
            let lane = &legs[2];
            let curve = &legs[3];
            assert_eq!(lane.edge().unwrap().raw().id, "338798772>25675010>0");
            assert!(lane.end()-lane.start()<4.1 && curve.turn().unwrap()>1.);
            let p = curve.path().at(curve.end()*0.72);
            let at = [p.x,p.y];
            let s = physical_station(lane, curve, at, p.ang, 2.);
            assert!(s > lane.end()+2. && s <= lane.end()+curve.end());
            assert_eq!(physical_station(lane,curve,at,p.ang+PI,2.),lane.end());
            let far = [p.x+12.*p.ang.cos(),p.y+12.*p.ang.sin()];
            assert!(physical_station(lane,curve,far,p.ang,2.)<=lane.end());
            let ahead = lane.path().at(lane.end()-0.6);
            assert!(physical_station(lane,curve,[ahead.x,ahead.y],ahead.ang,2.)<lane.end());
            let exit = &legs[4];
            let next = exit.path().at(exit.start()+3.);
            assert!(physical_station(curve,exit,[next.x,next.y],next.ang,2.)>curve.end());
            if !mirror {
                // Step 953, already turning down Drtinova outside the former endpoint gate.
                let at = [-4550.651234757445,1924.7557072325917];
                let projected = on_leg(curve,at[0],at[1]);
                assert!(physical_station(lane,curve,at,projected.ang,2.11)>lane.end());
            }
        }
    }

    #[test]
    fn braking_and_crossing_for_both_turn_directions() {
        for side in [-1.,1.] {
            assert!(crossing_conflict([6.,side*6.],[-6.,-side*6.],2.,8.));
            assert!(!crossing_conflict([6.,side*6.],[-6.,side*6.],2.,8.));
            assert!(!crossing_conflict([6.,side*6.],[0.,0.],2.,8.));
        }
        for speed in [0.,2.,8.] {
            let mut last = 0.;
            for gap in 0..=40 {
                let allowed = physical_approach(f64::from(gap),speed,0.8);
                assert!(allowed >= last);
                last = allowed;
            }
        }
    }
}
