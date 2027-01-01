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
    axle_reference(c.class, c.axles)
}
pub(super) fn axle_reference(
    class: FourWheelClass,
    axles: crate::vehicle::Axles,
) -> Option<HeavyReference> {
    let wheelbase = match class {
        FourWheelClass::Bus | FourWheelClass::Minibus => 6.,
        FourWheelClass::Truck
        | FourWheelClass::Artic
        | FourWheelClass::Garbage
        | FourWheelClass::Fire => axles.front - axles.rear,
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
    /// Source switches the centre offset from lane tangent to axle chord
    /// at half a wheelbase. On folded connectors that can jump an entire
    /// vehicle width in one tick. Import the last continuous pose before
    /// this branch can change, then use ordinary steering and readback.
    pub fn requires_physical_turn(&self) -> bool {
        let Some(reference) = heavy_reference(&self.vehicle.car) else { return false };
        // A stopped bus needs room to turn from rest. Hand it off
        // before the nose enters the turn, while there is still room
        // to steer across a wide exit at parking speed.
        let car = &self.vehicle.car;
        if self.bus.is_some() && self.kerb.is_none()
            && car.four_wheel().is_some_and(|v| v.class == FourWheelClass::Bus)
        {
            let sight = reference.centre_offset + car.dimensions().length * 0.5 + 2.;
            if sharp_left_exit(&self.route, sight).is_some_and(wide_bus_exit) {
                return true;
            }
        }
        folded_reference(&self.route, reference, self.speed)
    }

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
pub(super) fn folded_reference(route: &Route, reference: HeavyReference, speed: f64) -> bool {
    let wb = reference.wheelbase;
    // A terminal lookahead clamped to the last endpoint is not a bend.
    let mut remaining = route.legs()[0].start() - route.station();
    for leg in route.legs() {
        remaining += leg.end() - leg.start();
        if remaining >= wb { break; }
    }
    if remaining < wb { return false; }
    let rear = route.lookahead(0.).p;
    let front = route.lookahead(wb).p;
    // Both endpoints can move by ds. Heavy acceleration and the allowed
    // reverse speed are each 1.2 in Traffic.step, at the fixed 60 Hz tick.
    let ds = (speed + 1.2 / 60.).max(1.2) / 60.;
    (front.x - rear.x).hypot(front.y - rear.y) <= wb / 2. + 2. * ds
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

#[derive(Clone, Copy)]
struct RearOverhang {
    half_width: f64,
    tail: f64,
}

impl RearOverhang {
    // At a folded junction the rear reference can pass a very short
    // exit while the closest point still lies on the bend. The final
    // tangent of that bend can even face backwards. Compare only the
    // immediate exit, while the rear overhang spans its end plane.
    fn spans_exit(self, at: [f64; 2], heading: f64, exit: PathPoint, distance: f64) -> bool {
        let delta = turn_of(heading, exit.ang).abs();
        if delta >= 0.8 { return false; }
        let (s, f) = exit.ang.sin_cos();
        let (dx, dy) = (at[0] - exit.x, at[1] - exit.y);
        let along = dx * f + dy * s;
        let side = (dy * f - dx * s).abs();
        let tail = self.tail * delta.cos() + self.half_width * delta.sin();
        along > 0. && along <= tail && side <= 3.2 && side < distance
    }
}

fn physical_station(
    head: &RouteLeg,
    next: &RouteLeg,
    [x, y]: [f64; 2],
    heading: f64,
    reach: f64,
    overhang: Option<RearOverhang>,
    car: Option<[f64; 2]>,
) -> f64 {
    let p = on_leg(head, x, y);
    let end = head.path().at(head.end());
    let near = (x - end.x).hypot(y - end.y) <= reach;
    let returning = head.turn().is_some_and(|t| t >= 3.05)
        && turn_of(heading, next.path().at(next.start()).ang).abs() < 0.8;
    if let Some(body) = overhang
        && head.end() - head.start() <= 2. && next.end() - next.start() <= 2.
        && next.end() > next.start()
        && body.spans_exit([x, y], heading, next.path().at(next.end()), p.d)
        // The inside wheels can cut across a very short bend. Its
        // closest sample may never reach the end before the whole
        // truck is past the next lane. Accept only the adjacent lane,
        // with a closer projection and its end still within the tail.
        && (p.s == head.end() || (head.turn().is_some()
            && (turn_of(end.ang, next.path().at(next.start()).ang).abs() > std::f64::consts::FRAC_PI_2
                || (next.edge().is_some() && on_leg(next, x, y).d < p.d))))
    {
        return head.end() + (next.end() - next.start());
    }
    // A real chassis can miss the 2m endpoint circle on either side of a
    // curve. Require the current leg to be exhausted and the adjacent leg
    // to be closer, forward-facing and within Source's lateral envelope.
    if near || returning || p.s == head.end() {
        let q = on_leg(next, x, y);
        let angle = turn_of(heading, q.ang).abs();
        // On the 253 a rear reference 3.5 m from the next arc can
        // still have its inside wheels in the 3.2 m corridor. Only use
        // the projected half-width after exhausting the incoming lane.
        let side = if let Some(body) = overhang
            && p.s == head.end() && angle < 0.8
            && head.edge().is_some() && next.turn().is_some_and(|t| (0.6..2.4).contains(&t))
        {
            body.half_width * angle.cos()
        } else if let Some([length, width]) = car
            && p.s == head.end() && angle < 0.8
            && head.turn().is_some_and(|t| (1.1..2.4).contains(&t))
            && next.edge().is_some() && next.end() - next.start() < length
        {
            // A wide turn can carry a van's centre past a short exit
            // while its inner side still overlaps the lane. Compare
            // the whole projected body only after exhausting the bend.
            (width * angle.cos() + length * angle.sin()) / 2.
        } else {
            0.
        };
        if q.s > next.start() && q.d < p.d
            && (near || (q.d <= 3.2 + side && (returning || angle < 0.8)))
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
        let overhang = (offset > 0.).then(|| RearOverhang {
            half_width: c.dimensions().width / 2.,
            tail: c.dimensions().length / 2. - offset,
        });
        let car = c.four_wheel().filter(|v| v.class.ordinary()).map(|_| {
            let dims = c.dimensions();
            [dims.length, dims.width]
        });
        let s = physical_station(head, next, [x, y], c.h, 2. + c.speed() / 60., overhang, car);
        // A connector shorter than the rear overhang can disappear
        // inside a turn together with its short exit lane. Test the
        // actual exit axis, not the tangent of an intermediate sample.
        if let Some(body) = overhang
            && s == head.end() && head.edge().is_some()
            && next.turn().is_some_and(|t| (0.6..2.4).contains(&t))
            && next.end() - next.start() <= 2.
            && let Some(exit) = a.route.legs().get(2)
            && exit.edge().is_some() && exit.end() - exit.start() <= 2.
            && body.spans_exit([x, y], c.h, exit.path().at(exit.end()), on_leg(head, x, y).d)
        {
            s + (next.end() - next.start()) + (exit.end() - exit.start())
        } else {
            s
        }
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

/// Source car circles stop one radius short of each end. At an angle the
/// physical box projects farther across the lane than that round cap.
/// Keep Source's passing side and margin, adjusting only the steering target.
#[derive(Clone, Copy)]
pub(super) struct ParkedCorners {
    low: f64,
    high: f64,
}

impl Default for ParkedCorners {
    fn default() -> Self {
        Self { low: f64::NEG_INFINITY, high: f64::INFINITY }
    }
}

impl ParkedCorners {
    pub(super) fn include(&mut self, lane: [f64; 2], heading: f64, radius: f64,
                          lateral: f64, need: f64, left_of: bool) {
        let (s, c) = heading.sin_cos();
        let along = (c * lane[0] + s * lane[1]).abs();
        let across = (s * lane[0] - c * lane[1]).abs();
        // Inverse of Car::collision_radius. End offset is L/2 - radius.
        let extra = radius * across + (radius - 0.02) * along - radius;
        if extra <= f64::EPSILON * radius * 2. { return; }
        if left_of {
            self.high = self.high.min(lateral - need - extra);
        } else {
            self.low = self.low.max(lateral + need + extra);
        }
    }

    pub(super) fn aim(self, current: f64, left: f64, right: f64, oncoming: bool) -> f64 {
        if self.low > self.high { return current; }
        let offset = current.clamp(self.low, self.high);
        if offset < left || offset > right
            || (oncoming && offset < current)
        {
            return current;
        }
        offset
    }
}

#[test]
fn angled_taxi_corner_projects_beyond_the_round_cap() {
    // R1198A 176 at t10859, before the first bus/taxi contact.
    let h = -2.351382439449711_f64;
    let taxi = 3.0417876816111895;
    let side = 3.566337114116289;
    let angle = taxi - h;
    let lat = side - (2.3 - 0.93) * angle.sin().abs();
    let expected = side - 2.3 * angle.sin().abs() - 0.91 * angle.cos().abs() - 1.275 - 0.35;
    let mut bounds = ParkedCorners::default();
    bounds.include([h.cos(), h.sin()], taxi, 0.93, lat, 2.555, true);
    assert!((bounds.aim(0., -3.2, 0.72, false) - expected).abs() < 1e-10);
    assert!(expected < -0.4);
    assert_eq!(bounds.aim(0., -0.3, 0.72, false), 0.);
    assert_eq!(bounds.aim(0., -3.2, 0.72, true), 0.);
    bounds.include([h.cos(), h.sin()], taxi, 0.93, -lat, 2.555, false);
    assert_eq!(bounds.aim(0., -3.2, 0.72, false), 0.);
}

#[test]
fn parallel_and_perpendicular_caps_preserve_source_aim() {
    for angle in [0., std::f64::consts::FRAC_PI_2, std::f64::consts::PI] {
        let mut bounds = ParkedCorners::default();
        bounds.include([1., 0.], angle, 0.93, -2.4, 2.555, false);
        assert_eq!(bounds.aim(0., -3.2, 0.72, false), 0.);
    }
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

/// A slow driver cannot use a gap in the planned lane to push a stranded
/// car with the front of the physical body. The bumper and lane direction
/// can differ by nearly a right angle halfway through a turn.
pub(super) fn at_front_bumper(
    [dx, dy]: [f64; 2],
    [fx, fy]: [f64; 2],
    length: f64,
    width: f64,
    radius: f64,
) -> bool {
    let ahead = dx * fx + dy * fy - 0.5 * length;
    let side = ((dx * fy - dy * fx).abs() - 0.5 * width).max(0.);
    // Use the rounded end of the other body's collision circle. Do not
    // hold someone leaving an obstacle behind or passing it on the side.
    ahead >= 0. && ahead * ahead + side * side < (radius + 0.20).powi(2)
}

#[test]
fn strazni_turn_keeps_the_stationary_sedan_at_the_vans_bumper() {
    let delta = [1229.1775620488272 - 1230.0215986144494,
                 3649.5399060483173 - 3652.962913467563];
    let (s, c) = (-1.8269852168207341_f64).sin_cos();
    let van = |p, axis| at_front_bumper(p, axis, 5.2, 2., 0.93);
    assert!(van(delta, [c, s]));
    // Looking along the lane instead would miss the sedan.
    assert!(!van(delta, [-1., -0.03]));
    assert!(!van(delta, [-c, -s]));
    assert!(!van([2.5, 0.], [1., 0.]));
    assert!(!van([3.8, 0.], [1., 0.]));
    assert!(!van([3.6, 1.8], [1., 0.]));
    assert!(van([3.6, 1.3], [1., 0.]));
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
    fn short_exit_must_be_inside_the_rear_overhang_and_aligned() {
        let bus = RearOverhang { half_width: 1.275, tail: 3.48 };
        let end = PathPoint { x: 0., y: 0., ang: 0. };
        // Rear reference when turning into Opletalova, in the axes
        // of the trimmed link. Preserve the same limits on both sides.
        for sign in [-1., 1.] {
            assert!(bus.spans_exit([3.36, 3.12 * sign], -0.44 * sign, end, 4.5));
            assert!(!bus.spans_exit([3.36, 3.12 * sign], PI, end, 4.5));
            assert!(!bus.spans_exit([3.36, 3.12 * sign], 0., end, 2.9));
            assert!(!bus.spans_exit([3.36, 3.21 * sign], 0., end, 4.5));
            assert!(!bus.spans_exit([3.49, 0.], 0., end, 4.5));
            assert!(!bus.spans_exit([-0.01, 0.], 0., end, 4.5));
        }
    }

    #[test]
    fn short_exit_must_overlap_the_body_after_the_turn() {
        for mirror in [false, true] {
            let (_graph, _receipt, route) = junction(mirror);
            let legs = route.legs();
            let (turn, lane) = (&legs[1], &legs[2]);
            let p = lane.path().at(lane.start() + 2.6);
            let side = turn_of(legs[0].path().at(legs[0].end()).ang, p.ang).signum();
            let at = |d: f64| [p.x + side * d * p.ang.sin(), p.y - side * d * p.ang.cos()];
            let enters = |d, heading, body| {
                physical_station(turn, lane, at(d), heading, 2., None, body) > turn.end()
            };
            // The centre is outside the 3.2 m corridor. Only an aligned
            // van spanning the short link can use its projected width.
            let van = Some([5.2, 2.]);
            assert!(enters(3.9, p.ang, van));
            assert!(!enters(3.9, p.ang, None));
            assert!(!enters(3.9, p.ang, Some([3.6, 2.])));
            assert!(!enters(3.9, p.ang + PI, van));
            assert!(!enters(4.3, p.ang, van));
        }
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
            let s = physical_station(lane, curve, at, p.ang, 2., None, None);
            assert!(s > lane.end() + 2. && s <= lane.end() + curve.end());
            let far = [p.x + 12. * p.ang.cos(), p.y + 12. * p.ang.sin()];
            let ahead = lane.path().at(lane.end() - 0.6);
            for side in [None, Some(RearOverhang { half_width: 1.275, tail: 3.48 })] {
                assert_eq!(physical_station(lane, curve, at, p.ang + PI, 2., side, None), lane.end());
                assert!(physical_station(lane, curve, far, p.ang, 2., side, None) <= lane.end());
                assert!(physical_station(lane, curve, [ahead.x, ahead.y], ahead.ang, 2., side, None) < lane.end());
            }
            let exit = &legs[4];
            let next = exit.path().at(exit.start() + 3.);
            assert!(physical_station(curve, exit, [next.x, next.y], next.ang, 2., None, None) > curve.end());
            if !mirror {
                // Step 953, already turning down Drtinova outside the former endpoint gate.
                let at = [-4550.651234757445, 1924.7557072325917];
                let projected = on_leg(curve, at[0], at[1]);
                assert!(physical_station(lane, curve, at, projected.ang, 2.11, None, None) > lane.end());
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
