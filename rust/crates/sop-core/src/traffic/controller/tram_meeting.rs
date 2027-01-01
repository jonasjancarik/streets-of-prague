//! Leave room alongside oncoming trams and yield before turning left
//! across either track. The car can steer away from the rail,
//! the train cannot. Never infer the rail heading from a stopped vehicle's
//! velocity, the order of spatial cells or a different articulation.
use super::{Obstacle, Point};

/// Before committing to a left turn across a tram, a driver or rider
/// can take an open right turn if a disabled vehicle blocks the exit.
/// Never reroute a service, change a route on the connector or take a
/// dead end. The new route goes through the usual signal and gap checks.
pub(super) fn avoid_closed_exit(
    a: &mut super::Agent,
    graph: &super::DriveGraph,
    other: &super::Others<'_>,
    obstacles: &mut super::ObstacleBuffer,
    near: &mut super::Near<'_>,
    random: &mut dyn FnMut() -> f64,
) -> Result<Option<f64>, super::NetworkError> {
    use super::{CarKey, CarMode, ObstacleKind};
    use crate::network::{DriveEdge, JUNCTION_POINTS, junction_samples, junction_stations, project, seg_dist, turn_of};
    if other.external.is_empty() || !a.route.can_choose_exit() || a.hired
        || a.bus.is_some() || a.refuse.is_some() || a.controller.taxi.is_some()
        || a.kerb.is_some() || a.controller.turns.claimed()
    {
        return Ok(None);
    }
    match a.vehicle.car.kind() {
        crate::driving::VehicleKind::TwoWheel(_) => {}
        // A cruising cab has the same choice of exit as a private car.
        // Hired, ordered and planned routes were excluded above.
        crate::driving::VehicleKind::FourWheel(c) if c.ordinary() => {}
        _ => return Ok(None),
    }
    let legs = a.route.legs();
    let Some(on) = legs[0].edge() else { return Ok(None) };
    let remaining = legs[0].end() - a.route.station();
    if remaining > 23. || remaining < a.vehicle.car.dimensions().length / 2. + 0.5 { return Ok(None) }
    let Some(turn) = legs.get(2) else { return Ok(None) };
    let Some(into) = turn.edge() else { return Ok(None) };
    let heading = on.path().at(legs[0].end()).ang;
    if !(0.5..=2.1).contains(&turn_of(heading, turn.path().at(turn.start()).ang))
        || !on.opposing_track_at_exit()
    {
        return Ok(None);
    }
    let end = on.path().at(on.path().length());
    let dims = a.vehicle.car.dimensions();
    let key = CarKey(a.vehicle.id().encoded());
    let height = a.vehicle.support.height;
    obstacles.clear();
    near([end.x, end.y], 22., obstacles)?;
    let blocked = |e: &DriveEdge, disabled_only: bool| {
        // The raw arms overlap in the middle of the junction. Test the
        // rounded connector actually used by Route, then the part of the
        // exit needed to clear the rails. A wreck near the centre can
        // obstruct a left turn while leaving the right completely clear.
        let (end, trim) = junction_stations(on, e, false, legs[0].start());
        let from = on.path().at(end);
        let start = e.path().at(trim);
        let mut points = [[0.; 2]; JUNCTION_POINTS];
        let curve = junction_samples(from, start, &mut points);
        let until = (trim + dims.length + 1.5).min(e.path().length());
        let finish = e.path().at(until);
        obstacles.values.iter().any(|o| {
            if o.car_key == Some(key) || super::apart(o.z, height) { return false; }
            if disabled_only && (o.kind != ObstacleKind::Car
                || o.vx * o.vx + o.vy * o.vy > 0.09
                || !o.car_key.and_then(|k| other.external.get(&k)).is_some_and(|c| c.mode == CarMode::Loose))
            {
                return false;
            }
            let margin = if disabled_only { -0.15 } else { 0.5 };
            let clearance = o.r + dims.width / 2. + margin;
            let p = project(e.path(), o.x, o.y, trim, until);
            (p.s >= trim && p.s <= until && p.d < clearance)
                || (o.x - finish.x).hypot(o.y - finish.y) < clearance
                || curve.windows(2).any(|s| seg_dist(o.x, o.y, s[0], s[1]) < clearance)
        })
    };
    if !blocked(into, true) { return Ok(None) }
    let exits = graph.outgoing(&on.raw().v);
    if exits.len() > graph.budget().limits().candidates {
        return Err(super::NetworkError::Limit("alternate tram exits"));
    }
    let open = exits.iter().find(|e| {
        if e.serial() == into.serial() || Some(e.serial()) == on.twin() || e.refs() == 0
            || e.meets() || !e.allows_ordinary(false) || e.path().length() < dims.length + 14.
            || e.raw().bridge || e.raw().tunnel || crate::network::folds_back(on, e)
        {
            return false;
        }
        let (end, trim) = junction_stations(on, e, false, legs[0].start());
        let angle = turn_of(heading, e.path().at(trim).ang);
        let onward = graph.outgoing(&e.raw().v);
        (-1.9..=-0.3).contains(&angle)
            && end - a.route.station() >= dims.length / 2. + 1.
            && onward.len() <= graph.budget().limits().candidates
            && onward.iter().any(|f| f.refs() != 0 && Some(f.serial()) != e.twin()
                && f.allows_ordinary(false) && !graph.turns_on_rails(f))
            && !blocked(e, false)
    });
    let Some(road) = open else {
        // Leave the steering approach clear and recheck the frozen
        // snapshot while waiting for either road to open.
        return Ok(Some((remaining - 7.).max(0.)));
    };
    a.route.take_path(graph, std::slice::from_ref(road), random)?;
    Ok(None)
}

/// On a one-lane one-way street the mapped width can describe only
/// the marked lane, even though a surveyed kerb is farther to the right.
/// Use up to one extra tyre track, only while passing an oncoming tram.
/// Never borrow a parking strip, a second lane or unsurveyed ground.
pub(super) fn pass_room(
    edge: &crate::network::RawStreetEdge,
    offset: f64,
    width: f64,
    right: f64,
) -> f64 {
    use crate::network::ParkingOrientation;
    if edge.source_lane.is_some()
        || !edge.oneway
        || edge.lanes != Some(1.)
        || edge
            .park
            .and_then(|k| k[0])
            .is_some_and(|p| p != ParkingOrientation::No)
    {
        return right;
    }
    let Some(kerb) = edge.kerb.and_then(|k| k[0]) else {
        return right;
    };
    let available = kerb - offset - width * 0.5 - 0.4;
    right.max(available.min(right + 0.8).min(3.2))
}

#[derive(Debug)]
pub(super) struct Approach {
    origin: Point,
    lane: Point,
    half_length: f64,
    half_width: f64,
    reach: f64,
    aim: f64,
    level: Option<f64>,
    path: Option<Preview>,
    wait: bool,
}

impl Approach {
    pub(super) fn new(origin: Point, lane: Point, length: f64, width: f64, reach: f64) -> Self {
        Self {
            origin,
            lane,
            half_length: length * 0.5,
            half_width: width * 0.5,
            reach,
            aim: f64::NEG_INFINITY,
            level: None,
            path: None,
            wait: false,
        }
    }

    pub(super) fn level(&mut self, height: Option<f64>) {
        self.level = height;
    }

    // Look past the junction before steering into it. Otherwise a car and
    // tram side by side in different lanes see each other only after the
    // car's nose has already started turning across the rails.
    pub(super) fn preview(&mut self, car: Point, speed: f64, point: Point, angle: f64) {
        let (s, c) = angle.sin_cos();
        let nose = [
            point[0] + self.half_length * c,
            point[1] + self.half_length * s,
        ];
        let chord = [nose[0] - car[0], nose[1] - car[1]];
        let length = chord[0].hypot(chord[1]);
        if length > 0.01 {
            self.path = Some(Preview {
                car,
                nose,
                speed,
                length,
                direction: [chord[0] / length, chord[1] / length],
                turn: self.lane[0] * s - self.lane[1] * c,
            });
        }
    }

    pub(super) fn yield_to_tram(&self) -> bool {
        self.wait
    }

    /// A left turn also crosses drivers going straight on the other
    /// track. Look through the turn before the driver's nose points into
    /// that stream. Use each moving vehicle's actual velocity and width.
    pub(super) fn yield_to_oncoming(&self, o: Obstacle, speed: f64) -> bool {
        let Some(path) = self.path.as_ref() else { return false };
        if path.turn < 0.35 || speed < 1.
            || o.vx * self.lane[0] + o.vy * self.lane[1] > -0.87 * speed
        {
            return false;
        }
        path.conflict(o, [o.vx / speed, o.vy / speed], self.half_length, self.half_width)
    }

    pub(super) fn observe(&mut self, o: Obstacle, tangent: Point) {
        let [fx, fy] = self.lane;
        let [tx, ty] = tangent;
        // A left turn can cut off an oncoming car or the tram overtaking
        // the car from behind. Ignore crossing or degenerate track chords.
        let projection = tx * fx + ty * fy;
        let norm = tx * tx + ty * ty;
        if super::apart(self.level, o.z) || norm < 1e-8 {
            return;
        }
        // A side street may approach the rail nearly square. Compare the
        // occupation intervals while the entire car is still outside it.
        if !self.wait
            && projection * projection < 0.58 * norm
            && let Some(path) = &self.path
        {
            self.wait = path.crossing(o, tangent, norm, self.lane, self.half_length, self.half_width);
        }
        // A tram turning across a straight-ahead road stream presents
        // an oblique section to a driver still alongside the rear.
        if !self.wait
            && projection > 0.
            // A bend in the road ahead alone is handled by the car's
            // turn check below. The rail itself must leave our lane.
            && projection * projection < 0.97 * norm
            && let Some(path) = &self.path
        {
            self.wait = path.turning_tram(o, tangent, norm, self.half_length, self.half_width);
        }
        if projection * projection < 0.82 * norm {
            return;
        }
        if !self.wait
            && let Some(turn) = &self.path
            && turn.turn > 0.21
            // A spatial query returns whole cells. Use only the local
            // horizon for an oncoming section's instantaneous tangent.
            // A distant tram can follow a bend before reaching the car.
            // The crossing forecast follows its route through that bend.
            && (projection > 0.
                || (o.x - turn.car[0]).hypot(o.y - turn.car[1]) <= self.reach)
        {
            // Orient the chord against the car, on either track. Only
            // oncoming trams need the additional lateral steering below.
            let d = if projection > 0. {
                -norm.sqrt()
            } else {
                norm.sqrt()
            };
            self.wait = turn.conflict(o, [tx / d, ty / d], self.half_length, self.half_width);
        }
        if projection >= 0. {
            return;
        }
        // On a bend away from the tram the current tangent can be oblique
        // while the front of the car is already entering the parallel lane.
        // Start aiming right before the straight braking ray catches the
        // last section. Do not waive any yield or obstacle check.
        if projection * projection < 0.96 * norm
            && !self.path.as_ref().is_some_and(|path| {
                let along = path.direction[0] * tx + path.direction[1] * ty;
                path.turn < -0.15 && along < 0. && along * along >= 0.96 * norm
            })
        {
            return;
        }
        let dx = o.x - self.origin[0];
        let dy = o.y - self.origin[1];
        let along = dx * fx + dy * fy;
        if along < -self.half_length - o.r || along > self.reach {
            return;
        }
        let left = dy * fx - dx * fy;
        let clearance = self.half_width + o.r + 0.46;
        // Do not try to drive across a track to the right of our lane.
        if left > -0.15 && left < clearance {
            self.aim = self.aim.max(clearance - left);
        }
    }

    pub(super) fn offset(&self) -> f64 {
        self.aim
    }
}

#[derive(Debug)]
struct Preview {
    car: Point,
    nose: Point,
    speed: f64,
    length: f64,
    direction: Point,
    turn: f64,
}

impl Preview {
    /// A fast side street can enter and block a track before a snapshot
    /// circle reaches the road lane. Intersect the actual planned connector
    /// with the rail chord. Arrival at the intersection is not enough: both
    /// vehicles have length and need time to clear the conflict.
    fn crossing(
        &self,
        rail: Obstacle,
        [tx, ty]: Point,
        norm: f64,
        lane: Point,
        half_length: f64,
        half_width: f64,
    ) -> bool {
        let [fx, fy] = self.direction;
        let cross = fx * ty - fy * tx;
        if cross * cross < 0.42 * norm {
            return false;
        }
        let inverse = norm.sqrt().recip();
        let train = (rail.vx * tx + rail.vy * ty) * inverse;
        let dx = rail.x - self.car[0];
        let dy = rail.y - self.car[1];
        let along = (dx * ty - dy * tx) / cross;
        let skew = cross.abs() * inverse;
        let cosine = (fx * tx + fy * ty).abs() * inverse;
        let reach = half_length + (rail.r + half_width * cosine) / skew;
        // Once the nose is on the crossing, avoid stranding the car on
        // top of the rails. The ordinary obstacle check remains in force.
        if along < reach + 0.12 || along > self.length + rail.r {
            return false;
        }
        if train.abs() < 0.45 {
            // A stopped tram already in the lane is an obstacle. On an
            // oblique crossing, creeping up to its cab can strand a front
            // corner on the rail. Hold outside its swept width, but don't
            // project a stopped tram from another lane into the crossing.
            let side = (dx * lane[1] - dy * lane[0]).abs();
            return side < half_width + rail.r + 0.25
                && along - reach <= 1. + self.speed * self.speed / 6.;
        }
        let travel = ((dx * fy - dy * fx) / cross) / inverse * train.signum();
        let edge = rail.r + half_width / skew;
        if travel <= -edge {
            return false;
        }
        // From rest, allow time to move off. A car already braking must
        // keep yielding until the last approaching circle has passed.
        let speed = self.speed.max(2.4);
        let enters = (along - reach) / speed;
        let clears = ((along + reach) / speed + 0.45).min(4.65);
        (travel - edge) <= train.abs() * clears && (travel + edge) >= train.abs() * (enters - 0.18)
    }

    /// Detect the middle or leading section of a tram turning across
    /// the driver's intended path. The current lane gap can still be
    /// clear at the rear. Include the taper of the whole next section
    /// but ignore bends which the road and track take in parallel.
    fn turning_tram(
        &self,
        rail: Obstacle,
        [tx, ty]: Point,
        norm: f64,
        half_length: f64,
        half_width: f64,
    ) -> bool {
        let [fx, fy] = self.direction;
        let turn = fx * ty - fy * tx;
        if turn * turn < 0.03 * norm || fx * tx + fy * ty < 0.22 * norm.sqrt() {
            return false;
        }
        let dx = rail.x - self.car[0];
        let dy = rail.y - self.car[1];
        let along = dx * fx + dy * fy;
        let clearance = half_width + rail.r + 0.25;
        if along < half_length || along > self.length + rail.r {
            return false;
        }
        let side = dy * fx - dx * fy;
        let closing = fx * rail.vy - fy * rail.vx;
        // Hold the existing crossing through its last occupied circle.
        // Look up to one second ahead if that section is moving into
        // the lane, but do not stop for a receding or stationary neighbour.
        let horizon = ((along - half_length) / self.speed.max(2.5)).clamp(0., 1.);
        side.abs() <= clearance
            || (side * turn < 0.
                && side * closing < 0.
                && side.abs() <= clearance + closing.abs().min(2.) * horizon)
    }

    fn conflict(&self, rail: Obstacle, [tx, ty]: Point, half_length: f64, half_width: f64) -> bool {
        // Positive side means that the rail is to the left of the car.
        // A parallel lane or a car already committed to the crossing
        // must not be held across the tracks by this preview.
        let across = |[x, y]: Point| (y - rail.y) * tx - (x - rail.x) * ty;
        let clearance = rail.r + half_width;
        let side = across(self.car);
        let end = across(self.nose);
        if side < clearance - 0.08 || end > clearance + 0.28 || end > side - 0.64 {
            return false;
        }
        let along = |[x, y]: Point| (x - rail.x) * tx + (y - rail.y) * ty;
        let gap = along(self.car);
        let advance = (gap - along(self.nose)).max(0.);
        // A rider braking into a tight turn can take much longer to
        // clear the rail than advance / entry speed. Use the chord to
        // the intended nose (including lateral travel) and a lower mean
        // speed for sharper turns. Bound the estimate at walking speeds
        // so that a driver starting from rest can still take a clear gap.
        let mean = (self.speed * (1. - 0.4 * self.turn)).max(2.5);
        let duration = ((self.length + half_length) / mean + 0.4).min(4.5);
        let train = rail.vx * tx + rail.vy * ty;
        if train >= 0. {
            return gap >= -half_length - rail.r && gap <= advance + rail.r + train * duration;
        }
        // In the same direction the nose can catch us from behind. Test
        // overlap throughout a turn at the anticipated crossing speed,
        // including the tail of a tram already overtaking. A stopped car
        // must not start a turn just as the first section passes.
        let margin = rail.r + half_length;
        let after = gap - train * duration - advance;
        gap.max(after) >= -margin && gap.min(after) <= margin
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::traffic::ObstacleKind;
    fn circle(x: f64, y: f64) -> Obstacle {
        Obstacle {
            x,
            y,
            z: None,
            r: 1.25,
            vx: 0.,
            vy: 0.,
            kind: ObstacleKind::Tram,
            car_key: None,
            piece_key: None,
        }
    }

    #[test]
    fn car_on_approach_to_stopped_ujezd_tram_needs_the_entire_missing_width() {
        // Line 9 northbound front section and the southbound hatch on
        // approach to Újezd B, before braking. The tram has zero velocity.
        let angle = 1.6852689240973262_f64;
        let tangent = [angle.cos(), angle.sin()];
        let h = -1.47_f64;
        let mut p = Approach::new([-4367.06, 2334.97], [h.cos(), h.sin()], 4.1, 1.82, 31.);
        for d in [-3.85, -2.57, -1.28, 0., 1.28, 2.57, 3.85] {
            p.observe(
                circle(-4363.4033 + d * tangent[0], 2314.457 + d * tangent[1]),
                tangent,
            );
        }
        assert!((1.09..1.11).contains(&p.offset()), "{}", p.offset());
        // Parking and available width clamp this request in controller::step.
    }

    #[test]
    fn ujezd_southbound_suv_can_clear_the_front_of_the_standing_15t() {
        // Recorded centreline and front section at Újezd B. The following
        // surveyed leg is offset 1 m right of the end of this marked lane.
        let mut road: crate::network::RawStreetEdge = serde_json::from_value(serde_json::json!({
            "id":"1550175803>172515>0","u":"1550175803","v":"172515",
            "pts":[[-4367.94,2343.45],[-4365.92,2324.17]],
            "hw":"tertiary","width":3.75,"lanes":1,"oneway":true,"kerb":[8.78,9.51]
        }))
        .unwrap();
        let width = 1.88;
        let old = (road.width - width) * 0.5;
        let h = (-19.28_f64).atan2(2.02);
        let lane = [h.cos(), h.sin()];
        let rail = 1.6852689240973186_f64;
        let tangent = [rail.cos(), rail.sin()];
        for metres in [1., 5., 12., 18.72] {
            let origin = [
                road.pts[0][0] + metres * lane[0],
                road.pts[0][1] + metres * lane[1],
            ];
            let mut suv = Approach::new(origin, lane, 4.65, width, 35.);
            for d in [-3.85, -2.57, -1.28, 0., 1.28, 2.57, 3.85] {
                suv.observe(
                    circle(-4363.6038 + d * tangent[0], 2316.2007 + d * tangent[1]),
                    tangent,
                );
            }
            assert!(suv.offset() > old);
            assert!(pass_room(&road, 0., width, old) >= suv.offset());
        }
        road.kerb = Some([Some(2.3), None]);
        assert!((pass_room(&road, 0., width, old) - 0.96).abs() < 1e-8);
        road.kerb = None;
        assert_eq!(pass_room(&road, 0., width, old), old);
        road.kerb = Some([Some(8.78), None]);
        road.park = Some([Some(crate::network::ParkingOrientation::Parallel), None]);
        assert_eq!(pass_room(&road, 0., width, old), old);
        road.park = None;
        road.oneway = false;
        assert_eq!(pass_room(&road, 0., width, old), old);
    }

    #[test]
    fn left_turn_across_the_arbesovo_tracks_waits_for_the_oncoming_van() {
        let (s, c) = (-1.65_f64).sin_cos();
        let car = [-4401.41, 1871.51];
        let mut p = Approach::new(car, [c, s], 4.6, 1.82, 21.);
        let mut van = circle(-4400.69, 1849.62);
        van.kind = ObstacleKind::Car;
        van.r = 1.02;
        van.vx = 0.74;
        van.vy = 7.27;
        let speed = van.vx.hypot(van.vy);
        p.preview(car, 3.3, [-4402.2, 1861.6], -1.65);
        assert!(!p.yield_to_oncoming(van, speed));
        p.preview(car, 3.3, [-4396.6, 1863.5], -0.28);
        assert!(p.yield_to_oncoming(van, speed));
        assert!(!p.yield_to_oncoming(Obstacle { x: -4387., ..van }, speed));
        assert!(!p.yield_to_oncoming(Obstacle { vy: -van.vy, ..van }, speed));
        assert!(!p.yield_to_oncoming(Obstacle { vx: 0., vy: 0., ..van }, 0.));
        assert!(!p.yield_to_oncoming(Obstacle { x: -4399., y: 1890., ..van }, speed));
    }

    #[test]
    fn left_turn_waits_before_cutting_across_the_arbesovo_tracks() {
        // Estate approaching Švandovo divadlo in the opposing lane.
        // The driver had 3.10 m separation, closing at over 10 m/s.
        let mut p = Approach::new([0., 0.], [1., 0.], 4.6, 1.8, 23.);
        p.preview([0., 0.], 4.58, [9.8, 1.2], 0.64);
        let mut tram = circle(16.12, 3.10);
        tram.vx = -6.29;
        p.observe(tram, [-7.7, 0.]);
        assert!(p.yield_to_tram());
        assert!(!p.offset().is_finite(), "both lanes already have room");
        // A stopped train on the far side leaves a usable gap. The rear
        // of a moving tram still holds the turn until it passes.
        let mut clear = Approach::new([0., 0.], [1., 0.], 4.6, 1.8, 23.);
        clear.preview([0., 0.], 0., [5.5, 0.7], 0.41);
        for x in [-4.1, 16.12] {
            clear.observe(circle(x, 3.1), [-7.7, 0.]);
        }
        assert!(!clear.yield_to_tram());
        clear.observe(circle(-2.2, 3.1), [-7.7, 0.]);
        assert!(clear.yield_to_tram());
    }

    #[test]
    fn car_parallel_to_line_9_waits_for_the_last_section_before_turning_left() {
        // SUV on the right, 45 m before Arbesovo náměstí. The train
        // catches up as the driver slows for the connector.
        let check = |x, y, speed, car_speed, heading| {
            let mut p = Approach::new([0., 0.], [1., 0.], 4.7, 1.9, 28.);
            p.preview([0., 0.], car_speed, [9.4, 1.1], 0.54);
            let mut tram = circle(x, y);
            tram.vx = speed;
            p.observe(tram, heading);
            assert!(!p.offset().is_finite());
            p.yield_to_tram()
        };
        let same = [7.7, 0.];
        assert!(check(-1.5, 3.07, 7.97, 6.66, same));
        assert!(check(-9., 3.07, 7.97, 4., same));
        assert!(check(3., 3.07, 7.97, 0., same));
        assert!(!check(5.5, 3.07, 7.97, 0., same));
        assert!(!check(-12., 3.07, 2., 6., same));
        assert!(!check(-1., -3.1, 7.97, 6., same));
        assert!(!check(-1., 3.07, 7.97, 6., [0., 7.7]));
    }

    #[test]
    fn rider_slowing_into_a_left_turn_before_the_bridge_waits_for_the_tram() {
        // At the west approach a motorcycle 13.91 m ahead of the cab
        // slowed from 4.01 to 2.09 m/s in 0.4 seconds. The turn geometry
        // below is approximate. Test the decision before it reaches us.
        let wait = |ahead: f64, side: f64, speed: f64, train: f64, angle: f64| {
            let mut p = Approach::new([0., 0.], [1., 0.], 1.96, 0.84, 21.);
            p.preview([0., 0.], speed, [6.8, 3.8], angle);
            let mut tram = circle(-ahead - 1.25, side);
            tram.vx = train;
            p.observe(tram, [7.7, 0.]);
            p.yield_to_tram()
        };
        assert!(wait(13.91, 2.68, 4.01, 7.96, 0.86));
        assert!(wait(11.91, 2.23, 2.09, 7.77, 0.86));
        assert!(!wait(13.91, 2.68, 4.01, 3.1, 0.86), "clear gap");
        assert!(!wait(13.91, 2.68, 4.01, 7.96, 0.), "no turn");
        assert!(!wait(11.91, 1.12, 2.09, 7.77, 0.86), "committed");
    }

    #[test]
    fn estate_approaching_the_ujezd_tracks_waits_outside_the_swept_path() {
        // Recorded just after Švandovo divadlo. Relative to the tram,
        // the estate was 5.3 m left and 10.9 m ahead, moving right at
        // 5.1 m/s. Its rear was still in the way after two seconds.
        let crossing = |sign: f64, speed: f64, side: f64, rail_x: f64, v: f64, z: f64| {
            let car = [10.9, sign * side];
            let mut p = Approach::new(car, [0.19, -sign * 0.9818], 4.7, 1.9, 23.);
            p.level(Some(5.));
            p.preview(car, speed, [13., -sign * 6.], -sign * 1.38);
            let mut a = circle(rail_x, 0.);
            a.z = Some(z);
            a.vx = v;
            p.observe(a, [7.8, 0.]);
            p.yield_to_tram()
        };
        for s in [1., -1.] {
            assert!(crossing(s, 5.2, 5.3, -1.1, 5.7, 5.));
            assert!(crossing(s, 5.2, 9., -4., 5.2, 5.));
            assert!(crossing(s, 0., 4.6, 6., 5., 5.));
            assert!(!crossing(s, 5.2, 2.1, 0., 5.7, 5.), "committed");
            assert!(!crossing(s, 5.2, 5.3, 17., 5.7, 5.), "cleared");
            assert!(!crossing(s, 5.2, 5.3, -1., 5.7, 12.), "overpass");
            assert!(!crossing(s, 5.2, 5.3, -1., 0., 5.), "stopped short");
            assert!(!crossing(s, 5.2, 5.3, -1., -5., 5.), "receding");
            assert!(!crossing(s, 5.2, 5.3, -11., 1.4, 5.), "real gap");
        }
    }

    #[test]
    fn oblique_spojovaci_approach_keeps_the_cab_clear_even_as_it_stops() {
        // The sedan approached the westbound 15T diagonally. A normal
        // 1.5 m following gap to its cab left the corner over the track.
        let holds = |car: Point, speed: f64, x, y, tram_speed: f64| {
            let h = -0.9_f64;
            let lane = [h.cos(), h.sin()];
            let mut p = Approach::new(car, lane, 4.7, 1.86, 20.);
            p.preview(car, speed, [car[0] + lane[0] * 7., car[1] + lane[1] * 7.], h);
            let mut a = circle(x, y);
            a.vx = -0.995 * tram_speed;
            a.vy = 0.095 * tram_speed;
            p.observe(a, [-7.66, 0.73]);
            p.yield_to_tram()
        };
        assert!(holds([2321., 3588.62], 2.6, 2327.47, 3583.56, 1.99));
        let near = [2321.3, 3588.35];
        assert!(holds(near, 1.4, 2326.32, 3583.68, 0.));
        assert!(!holds(near, 1.4, 2331., 3583.21, 0.), "stopped short");
        assert!(!holds(near, 1.4, 2317., 3584.51, 0.), "tail clear");
        assert!(!holds([2323., 3586.], 2., 2326.32, 3583.68, 0.), "committed");
    }

    #[test]
    fn straight_right_turn_and_crossing_rails_do_not_stop_the_driver() {
        for (next, angle, dir) in [
            ([8., 0.], 0., [-1., 0.]),
            ([6., -4.], -0.8, [-1., 0.]),
            ([9., -0.5], -0.2, [1., 0.]),
            ([6., 2.], 0.6, [0., -1.]),
            ([6., 2.], 0.6, [0., 0.]),
        ] {
            let mut p = Approach::new([0., 0.], [1., 0.], 4.6, 1.8, 23.);
            p.preview([0., 0.], 4., next, angle);
            p.observe(circle(6., 3.1), dir);
            assert!(!p.yield_to_tram());
        }
    }

    #[test]
    fn inside_lane_waits_for_the_turn_at_narodni_trida() {
        // The middle car of line 9 at chainage 9912 is already angling
        // right. A hatch can still be alongside a parallel rear section.
        let h = 0.42_f64;
        let (s, c) = h.sin_cos();
        let car = [-3358.17, 2508.88];
        let ahead = [car[0] + c * 13.8, car[1] + s * 13.8];
        let mut p = Approach::new(car, [c, s], 4.1, 1.82, 25.);
        p.preview(car, 6.45, ahead, h);
        let mut segment = |along: f64, left: f64, angle: f64| {
            let axis = h + angle;
            let mut tram = circle(car[0] + along * c - left * s, car[1] + along * s + left * c);
            tram.vx = axis.cos() * 4.1;
            tram.vy = axis.sin() * 4.1;
            p.observe(tram, [axis.cos() * 7.7, axis.sin() * 7.7]);
            p.yield_to_tram()
        };
        assert!(!segment(6.91, 3.28, -0.02));
        // Last sample, 3.85 m behind the centre of the middle car.
        assert!(segment(13.49, 3.06, -0.25));
    }

    #[test]
    fn turning_tram_uses_actual_width_level_and_the_next_road_bend() {
        let run =
            |width: f64, heading: f64, rail_y: f64, rail_height: f64, next_y: f64, speed: f64| {
                let mut p = Approach::new([0., 0.], [1., 0.], 3., width, 25.);
                p.level(Some(4.));
                p.preview([0., 0.], 5., [11., next_y], 0.);
                let mut o = circle(9., rail_y);
                o.z = Some(rail_height);
                o.vx = heading.cos() * speed;
                o.vy = heading.sin() * speed;
                p.observe(o, [heading.cos(), heading.sin()]);
                p.yield_to_tram()
            };
        assert!(run(1.8, -0.41, 3.2, 4., 0., 3.));
        assert!(run(1.8, 0.41, -3.2, 4., 0., 3.));
        assert!(run(0.7, -0.41, 1.8, 4., 0., 3.));
        assert!(!run(0.7, -0.41, 3.2, 4., 0., 3.));
        assert!(!run(1.8, -0.41, 3.2, 4., 0., 0.));
        assert!(!run(1.8, 0.41, 3.2, 4., 0., 3.));
        assert!(!run(1.8, -0.41, 3.2, 4., -5., 3.));
        assert!(!run(1.8, -0.41, 3.2, 10., 0., 3.));
    }

    #[test]
    fn senovazne_bend_needs_room_alongside_the_trailing_section() {
        let (s, c) = 0.28_f64.sin_cos();
        let mut p = Approach::new([0., 0.], [c, s], 4.7, 1.82, 16.);
        let o = circle(5.55, 3.48);
        let rail = [-0.99953, 0.0307];
        p.observe(o, rail);
        assert!(!p.offset().is_finite());
        p.preview([0., 0.], 2., [5.9, 0.75], -0.03);
        p.observe(o, rail);
        assert!(p.offset() > 0.7);
    }

    #[test]
    fn preserve_following_crossing_and_clear_lanes() {
        let mut p = Approach::new([0., 0.], [1., 0.], 4., 1.8, 24.);
        for axis in [[1., 0.], [0., 0.], [0., 1.], [-0.8, 0.6]] {
            p.observe(circle(6., 1.), axis);
        }
        for (x, y) in [(25., 1.), (-3.3, 1.), (2., 2.7), (1., -0.8)] {
            p.observe(circle(x, y), [-7.7, 0.]);
        }
        assert!(!p.offset().is_finite());
        p.observe(circle(-3.2, 1.3), [-7.7, 0.]);
        assert!((p.offset() - 1.31).abs() < 1e-8);
    }
}
