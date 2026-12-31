//! Entry order and short exits for a road user crossing the tracks.
//! Geometry and driver intent only. Occupancy, authority to drive and
//! the actual pedal and tyre response stay with the runtime.
use super::MotionIntent;
use crate::{driving::Car, play::Ground};

pub mod entry;
pub mod left_turn;
pub mod passage;
pub mod reposition;

const MAX_TRAVEL: f64 = 18.;
pub const RAIL_MARGIN: f64 = 1.7;
pub const CRAWL: f64 = 0.9;

#[derive(Clone, Copy)]
pub struct Corridor {
    x: f64,
    y: f64,
    c: f64,
    s: f64,
    half: f64,
    width: f64,
    end: f64,
    perpendicular_exit: f64,
    reverse: bool,
}

impl Corridor {
    pub fn new(car: &Car) -> Self {
        let d = car.dimensions();
        let (s, c) = car.h.sin_cos();
        Self {
            x: car.x,
            y: car.y,
            c,
            s,
            half: d.length * 0.5,
            width: d.width * 0.5,
            end: 0.,
            perpendicular_exit: 0.,
            reverse: false,
        }
    }

    /// Evaluate a straight reverse move with exactly the same footprint,
    /// swept margins, road coverage and rail-exit test as forward travel.
    pub fn backing(car: &Car) -> Self {
        let mut lane = Self::new(car);
        lane.reverse = true;
        lane.c = -lane.c;
        lane.s = -lane.s;
        lane
    }

    pub fn reversing(&self) -> bool {
        self.reverse
    }

    pub fn crawl_speed(&self) -> f64 {
        if self.reverse { 0.7 } else { CRAWL }
    }

    pub fn local(&self, x: f64, y: f64) -> [f64; 2] {
        let (dx, dy) = (x - self.x, y - self.y);
        [dx * self.c + dy * self.s, dy * self.c - dx * self.s]
    }

    fn at(&self, along: f64, side: f64) -> [f64; 2] {
        [
            self.x + self.c * along - self.s * side,
            self.y + self.s * along + self.c * side,
        ]
    }

    // Clip the actual rail segment in the car's crossing direction. A
    // second track or turnout can extend the exit beyond the first one.
    fn rail(&mut self, a: [f64; 2], b: [f64; 2]) {
        let [u, v] = self.local(a[0], a[1]);
        let [x, y] = self.local(b[0], b[1]);
        let side = self.width + RAIL_MARGIN;
        let nose = self.half + RAIL_MARGIN;
        if v.min(y) > side || v.max(y) < -side || u.max(x) < -nose || u.min(x) > MAX_TRAVEL + nose {
            return;
        }
        let (mut lo, mut hi) = (0., 1.);
        if (v - y).abs() > 1e-8 {
            let from = (-side - v) / (y - v);
            let to = (side - v) / (y - v);
            lo = from.min(to).max(0.);
            hi = from.max(to).min(1.);
        }
        let p = u + (x - u) * lo;
        let q = u + (x - u) * hi;
        if p.min(q) <= MAX_TRAVEL + nose && p.max(q) >= -nose {
            let square = p.max(q) + nose;
            self.end = self.end.max(square);
            // The square around a rail point overestimates the space
            // needed at an oblique crossing. Project the whole car on the
            // normal to the infinite rail as a second conservative bound.
            // At either bound the body is at least RAIL_MARGIN from this
            // segment. Keep the larger requirement across all segments.
            let mut exit = square;
            if (v - y).abs() > 1e-8 {
                let slope = (x - u) / (y - v);
                let normal = u - slope * v
                    + self.half
                    + slope.abs() * self.width
                    + RAIL_MARGIN * slope.hypot(1.);
                exit = exit.min(normal);
            }
            self.perpendicular_exit = self.perpendicular_exit.max(exit);
        }
    }

    pub fn origin(&self) -> [f64; 2] {
        [self.x, self.y]
    }

    pub fn reach(&self) -> f64 {
        self.end + self.half
    }

    pub fn distance(&self) -> f64 {
        self.end
    }

    pub fn intersects_rail(&self, x: f64, y: f64) -> bool {
        let [u, v] = self.local(x, y);
        (u.abs() - self.half)
            .max(0.)
            .hypot((v.abs() - self.width).max(0.))
            < 1.4
    }

    pub fn crossing<'a>(mut self, paths: impl IntoIterator<Item = &'a [[f64; 2]]>) -> Option<Self> {
        for line in paths {
            for pair in line.windows(2) {
                self.rail(pair[0], pair[1]);
            }
        }
        (self.end > 0. && self.end <= MAX_TRAVEL).then_some(self)
    }

    // Prefer the usual generous exit. At a tight kerb, try the shorter
    // distance only if the entire car clears every track and the full
    // braking strip is still paved. Never extend MAX_TRAVEL.
    pub fn paved_exit(mut self, world: &impl Ground) -> Option<Self> {
        if self.paved(world, 0.) {
            return Some(self);
        }
        if self.perpendicular_exit <= 0. || self.perpendicular_exit >= self.end {
            return None;
        }
        self.end = self.perpendicular_exit;
        self.paved(world, 0.).then_some(self)
    }

    // Only the strip the front end will enter. The original resting
    // footprint may already be partly on a kerb after the impact.
    pub fn paved(&self, world: &impl Ground, along: f64) -> bool {
        let mut d = along + self.half;
        let far = self.end + self.half + 0.35;
        loop {
            for side in [-self.width, 0., self.width] {
                let [x, y] = self.at(d, side);
                if !world.ready(x, y) || world.road_at(x, y) != Some(true) || world.solid(x, y) {
                    return false;
                }
            }
            if d >= far {
                return true;
            }
            d = (d + 0.45).min(far);
        }
    }

    // Project the occupant's swept rectangle over the next second on
    // both crossing axes. Check again on every physical step.
    pub fn blocked(
        &self,
        along: f64,
        point: [f64; 2],
        velocity: [f64; 2],
        extents: [f64; 2],
    ) -> bool {
        let [x, y] = point;
        let [u, v] = self.local(x, y);
        let [q, r] = self.local(x + velocity[0], y + velocity[1]);
        let [front, side] = extents;
        u.max(q) + front >= along - self.half
            && u.min(q) - front <= self.end + self.half + 0.35
            && v.min(r) <= self.width + side
            && v.max(r) >= -self.width - side
    }

    pub fn project(&self, c: f64, s: f64, half: f64, width: f64) -> [f64; 2] {
        let forward = (self.c * c + self.s * s).abs();
        let cross = (self.c * s - self.s * c).abs();
        [
            forward * half + cross * width + 0.25,
            forward * width + cross * half + 0.25,
        ]
    }

    pub fn car(&self, along: f64, car: &Car) -> bool {
        let reach = MAX_TRAVEL + self.half + 16. + car.vx.abs() + car.vy.abs();
        if (car.x - self.x).abs() > reach || (car.y - self.y).abs() > reach {
            return false;
        }
        let d = car.dimensions();
        let (s, c) = car.h.sin_cos();
        self.blocked(
            along,
            [car.x, car.y],
            [car.vx, car.vy],
            self.project(c, s, d.length * 0.5, d.width * 0.5),
        )
    }

    pub fn pedal(&self, x: f64, y: f64, h: f64) -> Option<MotionIntent> {
        let [along, side] = self.local(x, y);
        let left = self.end - along;
        let direction = if self.reverse { -1. } else { 1. };
        if left <= 0.
            || along < -0.3
            || side.abs() > 0.35
            || direction * (h.cos() * self.c + h.sin() * self.s) < 0.98
        {
            return None;
        }
        let crawl = self.crawl_speed();
        let speed = crawl.min((2. * left).sqrt());
        Some(MotionIntent {
            target: self.at(along + 3., 0.),
            heading: (self.s * direction).atan2(self.c * direction),
            speed: speed * direction,
            braking: speed < crawl,
        })
    }
}

fn single_unparked_lane(edge: &crate::network::RawStreetEdge) -> bool {
    use crate::network::ParkingOrientation;
    edge.oneway && edge.lanes.is_none_or(|n| n == 1.)
        && edge.park.and_then(|k| k[0]).is_none_or(|p| p == ParkingOrientation::No)
}

fn paired_kerb(edge: &crate::network::RawStreetEdge) -> Option<f64> {
    let lane = edge.source_lane.as_ref()?;
    let [r, l] = lane.kerbs?;
    if edge.hw != "residential" || !single_unparked_lane(edge)
        || r < 3.3
        || l < 3.3
        || lane.offset > -0.3
        || (lane.offset - lane.middle).abs() > 0.1
    {
        return None;
    }
    Some(r)
}

// A single marked lane can run between two tracks without a fitted
// lane. Require measured kerbs on both sides of the actual path.
// This evidence is only for steering along the street. Reversing
// across it in reposition::return_to_lane still needs a fitted lane.
pub(super) fn running_kerb(road: &crate::network::DriveEdge) -> Option<f64> {
    let edge = road.raw();
    if edge.source_lane.is_some() {
        return paired_kerb(edge);
    }
    if edge.lanes.is_none() || edge.hw == "busway" || !single_unparked_lane(edge) {
        return None;
    }
    let [Some(right), Some(left)] = edge.kerb? else { return None };
    let r = right - road.lane_offset();
    (r >= 3.3 && left + road.lane_offset() >= 3.3).then_some(r)
}

/// A one-way road may have its centreline surveyed over the whole
/// double track. Follow the track on the right before an approaching
/// tram occupies the left one. The two samples are 3.6 m apart, wider
/// than the 3.3 m band of a single rail. Never infer a lane on a crossing,
/// another deck, or an edge reserved for parking.
pub fn paired_street(
    a: &super::Agent,
    at: [f64; 2],
    [fx, fy]: [f64; 2],
    right: f64,
    world: &impl Ground,
) -> Option<f64> {
    let r = running_kerb(a.route().head())?;
    let vehicle = a.vehicle();
    let level = vehicle
        .support
        .level
        .or(vehicle.support.road_level)
        .unwrap_or(0);
    let point = |side: f64| [at[0] + fy * side, at[1] - fx * side];
    let mut limit = right;
    for side in [-0.95, 2.65] {
        let [x, y] = point(side);
        if !world.crossing_rail(x, y, level, [fy, -fx]) {
            return None;
        }
        // An extra rail at a turnout does not end the two parallel
        // tracks. Keep the existing side while waiting there. Starting
        // a new lateral move across the turnout is still forbidden.
        if world.crossing_rail(x, y, level, [fx, fy]) {
            limit = limit.min(a.off);
        }
    }
    let car = &vehicle.car;
    let d = car.dimensions();
    let half = d.width * 0.5;
    // The front or rear corner reaches farther towards the kerb before
    // the chassis is parallel to the tracks. Project both body axes onto
    // the lane normal, including the overhang outside the wheels.
    let (s, c) = car.h.sin_cos();
    let reach = d.length * 0.5 * (fy * c - fx * s).abs() + half * (fx * c + fy * s).abs();
    // Allow the nose of a long vehicle to turn a further 0.1 rad
    // while the steering follows this target.
    let margin = (d.length * 0.05).clamp(0.42, 0.65);
    if car.external_motion.is_none() && right > 1.25 && a.route().legs().front()?.edge().is_some() {
        // Stay near the centre of the right-hand track before the tyre
        // controller takes over. A bend can move both tracks relative to
        // the road centreline by more than a metre. Probe the outside of
        // the 1.65 m rail band to follow that shift while still rolling.
        let mut running = 1.25;
        for side in [3.05, 3.55] {
            let [x, y] = point(side);
            if !world.crossing_rail(x, y, level, [fy, -fx]) {
                break;
            }
            running += 0.5;
        }
        limit = limit.min(running);
    }
    let shift = limit.min(r - reach.max(half) - margin).min(2.7);
    if shift < 0.2 {
        return None;
    }
    for side in [shift, shift + half] {
        let [x, y] = point(side);
        if !world.ready(x, y) || world.solid(x, y) || world.road_at(x, y) != Some(true) {
            return None;
        }
    }
    Some(shift)
}

/// Clearance beside a track while joining a stationary queue. Only a
/// surveyed two-way lane with room on the right can use this shoulder.
/// Use the same 1.65 m rail band as the crossing gate. Query the side of
/// the vehicle towards the rail, in 20 cm lateral steps. No road or no
/// reliable margin means keep the existing lane.
pub fn queue_line(
    a: &super::Agent,
    at: [f64; 2],
    [fx, fy]: [f64; 2],
    right: f64,
    world: &impl Ground,
) -> Option<f64> {
    use crate::network::ParkingOrientation;
    let edge = a.route().legs().front()?.edge()?.raw();
    let lane = edge.source_lane.as_ref()?;
    if edge.oneway
        || lane.kerbs.is_none()
        || right < 0.6
        || edge
            .park
            .and_then(|k| k[0])
            .is_some_and(|p| p != ParkingOrientation::No)
        || edge.lanes.is_some_and(|n| n > 2.)
    {
        return None;
    }
    let v = a.vehicle();
    let level = v.support.level.or(v.support.road_level).unwrap_or(0);
    let half = v.car.dimensions().width * 0.5;
    let point = |side: f64| [at[0] + fy * side, at[1] - fx * side];
    let track = |side: f64| {
        let [x, y] = point(side);
        world.crossing_rail(x, y, level, [fy, -fx]) && !world.crossing_rail(x, y, level, [fx, fy])
    };
    // Allow the rear corner to swing back towards the rail as the
    // chassis straightens. A small heading error matters on a long body.
    let inside = half + 0.18 + 0.5 * v.car.dimensions().length * 0.18;
    if !track(-inside) || track(0.35) {
        return None;
    }
    for step in 1..=11 {
        let offset = step as f64 * 0.2;
        if offset > right - 0.4 {
            break;
        }
        if track(offset - inside) {
            continue;
        }
        let clear = [offset, offset + half].into_iter().all(|side| {
            let [x, y] = point(side);
            world.ready(x, y) && !world.solid(x, y) && world.road_at(x, y) == Some(true)
        });
        return clear.then_some(offset);
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    fn truck() -> Corridor {
        let (s, c) = 1.15_f64.sin_cos();
        Corridor {
            x: -3337.682,
            y: 2514.432,
            c,
            s,
            half: 4.8,
            width: 1.25,
            end: 0.,
            perpendicular_exit: 0.,
            reverse: false,
        }
    }

    #[test]
    fn slanska_oblique_exit_fits_the_kerb_and_clears_both_full_rail_bands() {
        use crate::vehicle::{FourWheelClass, profile};
        let mini = Car::from_profile(
            profile(FourWheelClass::Mini, None).unwrap(),
            -11428.582340471188,
            673.9204756641863,
            0.6194694943211668,
        )
        .unwrap();
        let rails: [&[[f64; 2]]; 2] = [
            &[
                [-11439.54, 678.80],
                [-11433.93, 676.75],
                [-11427.86, 674.09],
                [-11416.50, 667.71],
            ],
            &[
                [-11414.75, 670.37],
                [-11425.57, 676.52],
                [-11434.66, 680.46],
                [-11439.41, 682.12],
            ],
        ];
        struct Kerb(Corridor, f64);
        impl Ground for Kerb {
            fn solid(&self, _: f64, _: f64) -> bool { false }
            fn ready(&self, _: f64, _: f64) -> bool {
                true
            }
            fn height(&self, _: f64, _: f64) -> f64 {
                0.
            }
            fn road_at(&self, x: f64, y: f64) -> Option<bool> {
                Some(self.0.local(x, y)[0] < self.1)
            }
        }
        let lane = Corridor::new(&mini).crossing(rails).unwrap();
        assert!((8.80..8.81).contains(&lane.distance()));
        let open = lane.paved_exit(&Kerb(lane, 11.)).unwrap();
        assert_eq!(open.distance(), lane.distance());
        // Along the left edge of the mini the road ends between 10.4 and 10.5 m.
        let street = Kerb(lane, 10.4);
        assert!(!lane.paved(&street, 0.));
        let exit = lane.paved_exit(&street).unwrap();
        assert!((8.18..8.21).contains(&exit.distance()));
        assert!(lane.paved_exit(&Kerb(lane, 10.3)).is_none());
        let mut closest = f64::INFINITY;
        for rail in rails {
            for pair in rail.windows(2) {
                for j in 0..=1000 {
                    let t = f64::from(j) / 1000.;
                    let [u, v] = exit.local(
                        pair[0][0] + (pair[1][0] - pair[0][0]) * t,
                        pair[0][1] + (pair[1][1] - pair[0][1]) * t,
                    );
                    let d = ((u - exit.end).abs() - exit.half)
                        .max(0.)
                        .hypot((v.abs() - exit.width).max(0.));
                    closest = closest.min(d);
                }
            }
        }
        assert!(
            (RAIL_MARGIN - 1e-10..RAIL_MARGIN + 0.001).contains(&closest),
            "{closest}"
        );
        let reversed = [rails[1], rails[0]];
        let other = Corridor::new(&mini).crossing(reversed).unwrap();
        assert_eq!(
            other.paved_exit(&street).unwrap().distance(),
            exit.distance()
        );
    }

    #[test]
    fn motol_checks_the_rear_path_separately_and_keeps_both_tracks_clear() {
        use crate::vehicle::{FourWheelClass, profile};
        let pickup = Car::from_profile(
            profile(FourWheelClass::Pickup, None).unwrap(),
            -10311.786681876361,
            620.5947454829281,
            -2.2933266936676917,
        )
        .unwrap();
        let rails: [&[[f64; 2]]; 2] = [
            &[[-10363.81, 622.05], [-10248.1, 621.48]],
            &[[-10247.9, 624.53], [-10305.8, 624.97], [-10363.93, 625.09]],
        ];
        let front = Corridor::new(&pickup).crossing(rails).unwrap();
        let rear = Corridor::backing(&pickup).crossing(rails).unwrap();
        let queue = Car::from_profile(
            profile(FourWheelClass::Hatch, None).unwrap(),
            -10315.95,
            614.15,
            0.,
        )
        .unwrap();
        assert!(front.car(0., &queue));
        assert!(!rear.car(0., &queue));
        assert!(rear.distance() > 12. && rear.distance() < 14.);
        let mid = rear.at(6., 0.);
        assert!(rear.blocked(0., mid, [0.; 2], [0.55; 2]));
        assert!(rear.blocked(0., rear.at(7., 2.), [2. * rear.s, -2. * rear.c], [0.55; 2]));
        assert!(rear.car(0., &Car::new(mid[0], mid[1], 0.)));
        let wrong = pickup.h + std::f64::consts::PI;
        assert!(rear.pedal(pickup.x, pickup.y, wrong).is_none());
        let pedal = rear.pedal(pickup.x, pickup.y, pickup.h).unwrap();
        assert!(pedal.speed < 0. && pedal.speed.abs() < CRAWL);
        assert!(rear.local(pedal.target[0], pedal.target[1])[0] > 0.);
    }

    #[test]
    fn both_rails_and_parallel_tracks_define_the_exit() {
        let mut lane = truck();
        // Both directions of line 9 in front of Národní třída.
        for pair in [
            [-3342.08, 2518.32],
            [-3338.95, 2518.45],
            [-3335.87, 2518.12],
            [-3332.58, 2517.21],
            [-3329.75, 2515.91],
        ]
        .windows(2)
        {
            lane.rail(pair[0], pair[1]);
        }
        let first = lane.end;
        for pair in [
            [-3325.41, 2517.8],
            [-3328.97, 2519.96],
            [-3332.22, 2521.27],
            [-3335.63, 2522.09],
            [-3339.3, 2522.2],
        ]
        .windows(2)
        {
            lane.rail(pair[0], pair[1]);
        }
        assert!((10. ..13.).contains(&first), "{first}");
        assert!(
            lane.end > first + 2. && (14. ..16.).contains(&lane.end),
            "{}",
            lane.end
        );
        lane.rail(lane.at(-10., 0.), lane.at(50., 0.));
        assert!(lane.end > MAX_TRAVEL);
    }

    #[test]
    fn crossing_protects_the_whole_path_and_stops_at_exit() {
        let mut lane = truck();
        lane.end = 15.;
        let [x, y] = lane.at(1., 0.);
        let request = lane.pedal(x, y, 1.15).unwrap();
        assert_eq!(request.speed, CRAWL);
        assert!(lane.blocked(0., lane.at(18., 0.), [0.; 2], [0.55; 2]));
        assert!(!lane.blocked(0., lane.at(6., 3.), [0.; 2], [0.55; 2]));
        assert!(lane.blocked(0., lane.at(6., 3.), [2. * lane.s, -2. * lane.c], [0.55; 2]));
        assert!(!lane.blocked(10., lane.at(0., 0.), [0.; 2], [0.55; 2]));
        assert!(lane.pedal(x, y, 1.55).is_none());
        for (u, v) in [(0., 0.4), (-1., 0.), (15.1, 0.)] {
            let [x, y] = lane.at(u, v);
            assert!(lane.pedal(x, y, 1.15).is_none());
        }
    }

    #[test]
    fn no_driving_across_an_unloaded_kerb_or_a_wall() {
        struct Street(bool, Option<bool>, bool);
        impl Ground for Street {
            fn ready(&self, _: f64, _: f64) -> bool {
                self.0
            }
            fn height(&self, _: f64, _: f64) -> f64 {
                0.
            }
            fn road_at(&self, x: f64, y: f64) -> Option<bool> {
                if truck().local(x, y)[1] > 1. {
                    self.1
                } else {
                    Some(true)
                }
            }
            fn solid(&self, x: f64, y: f64) -> bool {
                self.2 && truck().local(x, y)[0] > 19.
            }
        }
        let mut lane = truck();
        lane.end = 15.;
        assert!(lane.paved(&Street(true, Some(true), false), 0.));
        for street in [
            Street(false, Some(true), false),
            Street(true, None, false),
            Street(true, Some(false), false),
            Street(true, Some(true), true),
        ] {
            assert!(!lane.paved(&street, 0.));
        }
    }
}
