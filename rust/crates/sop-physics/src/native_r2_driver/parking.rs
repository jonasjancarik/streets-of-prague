//! Parking is an obstacle query until it needs its own dynamic body. The
//! radial filter is useful for finding candidates, but propagating spheres
//! down tightly spaced rows can admit a whole street through empty space.
use super::{contact_envelope, contact_query_reachable, legacy_query_reachable};
use glam::DVec3;
use sop_core::{
    driving::Car,
    play::Ground,
    presentation::{Transform, car_transform},
    support::Support,
};

/// Use only for parking admission and the inverse settled handback. Leave
/// route turns without solved poses and unsupported shapes on the full path.
pub fn reachable(a: &Car, sa: &Support, b: &Car, sb: &Support, world: &impl Ground) -> bool {
    if !contact_query_reachable(a, sa.height, b, sb.height) {
        return false;
    }
    let eligible = |c: &Car, s: &Support| {
        s.height.is_some_and(f64::is_finite)
            && c.four_wheel().is_some()
            && c.physical.is_none()
            && (c.external_motion.is_some() || (c.vx == 0. && c.vy == 0. && c.w == 0.))
    };
    if !eligible(a, sa) || !eligible(b, sb) {
        return true;
    }
    let sweep = contact_envelope(a).1 + contact_envelope(b).1;
    // Source uses support floors and projected heading even if the body
    // rolled. Keep *both* directions of the standing and circle queries.
    if legacy_query_reachable(a, b, sweep) {
        return true;
    }
    // Same ground sampling / external readback as native_ridden_host::matrix.
    // Unknown ground must still take the normal support/readiness path.
    let (Ok(pa), Ok(pb)) = (car_transform(a, sa, world), car_transform(b, sb, world)) else {
        return true;
    };
    overlaps(a, pa, b, pb, sweep)
}

struct Footprint {
    axes: [DVec3; 3],
    half: [f64; 3],
}
impl Footprint {
    fn new(car: &Car, pose: Transform) -> Option<Self> {
        let d = car.dimensions();
        let axle = car.four_wheel()?.axles;
        // Hatch::insert_class_policy offsets the cuboid upward from the
        // origin. Rays run from radius + neutral down through rest + radius.
        // The entire ray is enclosed because 0 < neutral <= rest <= .29 m.
        let half = [
            (d.length * 0.5).max(axle.front.abs()).max(axle.rear.abs()),
            (d.width * 0.5).max(axle.track.abs() * 0.5),
            d.height.max(axle.radius + 0.30),
        ];
        let axes = pose.axes.map(DVec3::from_array);
        if !half.iter().all(|x| x.is_finite() && *x > 0.)
            || !axes.iter().all(|n| (n.length_squared() - 1.).abs() < 1e-8)
        {
            return None;
        }
        Some(Self { axes, half })
    }

    fn extent(&self, n: DVec3) -> f64 {
        self.axes
            .iter()
            .zip(self.half)
            .map(|(axis, h)| axis.dot(n).abs() * h)
            .sum()
    }
}

// One separating projection is sufficient. Include bank, pitch, suspension,
// and the entire existing fixed-step linear + angular sweep on every axis.
// Omitting edge cross products can only keep additional candidates.
fn overlaps(a: &Car, pa: Transform, b: &Car, pb: Transform, sweep: f64) -> bool {
    let (Some(x), Some(y)) = (Footprint::new(a, pa), Footprint::new(b, pb)) else {
        return true;
    };
    let delta = DVec3::from_array(pa.origin) - DVec3::from_array(pb.origin);
    !x.axes
        .iter()
        .chain(&y.axes)
        .any(|&axis| delta.dot(axis).abs() > x.extent(axis) + y.extent(axis) + sweep + 1e-6)
}

#[cfg(test)]
mod tests {
    use super::*;
    use sop_core::{driving::ExternalMotion, vehicle};
    struct Flat;
    impl Ground for Flat {
        fn height(&self, _: f64, _: f64) -> f64 {
            0.
        }
        fn ready(&self, _: f64, _: f64) -> bool {
            true
        }
        fn solid(&self, _: f64, _: f64) -> bool {
            false
        }
    }
    fn floor() -> Support {
        let mut support = Support::default();
        support.height = Some(0.);
        support
    }

    #[test]
    fn only_separated_parked_shapes_break_contact_expansion() {
        let s = floor();
        for p in vehicle::profiles() {
            let a = Car::from_profile(p, 0., 0., 0.).unwrap();
            let d = a.dimensions();
            let peer = |x, y, h| {
                Car::from_profile(
                    vehicle::profile(vehicle::FourWheelClass::Hatch, None).unwrap(),
                    x,
                    y,
                    h,
                )
                .unwrap()
            };
            let b = peer(0., 0., 0.).dimensions();
            let end = (d.length + b.length) * 0.5;
            let side = (d.width + b.width) * 0.5;
            for (x, y, h, want) in [
                (end + 0.4, 0., 0., false),
                (0., side + 0.55, 0., false),
                (end + 0.09, 0., 0., true),
                (0., side + 0.13, 0., true),
                (end - 0.02, side - 0.02, 0., true),
                (
                    0.,
                    (d.width + b.length) * 0.5 - 0.02,
                    std::f64::consts::FRAC_PI_2,
                    true,
                ),
            ] {
                let other = peer(x, y, h);
                assert!(contact_query_reachable(&a, s.height, &other, s.height));
                assert_eq!(reachable(&a, &s, &other, &s, &Flat), want, "{x},{y},{h}");
                assert_eq!(reachable(&other, &s, &a, &s, &Flat), want);
                assert!(reachable(&a, &Support::default(), &other, &s, &Flat));
            }
        }
    }

    #[test]
    fn readback_sweep_and_bank_preserve_interactions() {
        let s = floor();
        let mut a = Car::new(0., 0., 0.);
        let b = Car::new(0., a.dimensions().width + 0.4, 0.);
        let pose = car_transform(&a, &s, &Flat).unwrap();
        a.origin = pose.origin;
        a.axes = pose.axes;
        let mut m = ExternalMotion {
            owner: 1,
            sequence: 31,
            linear_velocity: [0.; 3],
            angular_velocity: [0.; 3],
            wheel_rotation: [0.; 4],
            wheel_steering: [0.; 4],
            wheel_contact: [true; 4],
            suspension_length: [0.; 4],
            up: 1.,
            sleeping: false,
            wheel_count: 4,
        };
        a.external_motion = Some(m);
        assert!(!reachable(&a, &s, &b, &s, &Flat));
        m.linear_velocity[1] = 15.;
        a.external_motion = Some(m);
        assert!(reachable(&a, &s, &b, &s, &Flat));
        m.linear_velocity[1] = 0.;
        m.angular_velocity[2] = 12.;
        a.external_motion = Some(m);
        assert!(reachable(&a, &s, &b, &s, &Flat));
        m.angular_velocity[2] = 0.;
        let (sin, cos) = 0.45f64.sin_cos();
        a.axes[1] = [0., cos, -sin];
        a.axes[2] = [0., sin, cos];
        m.up = cos;
        a.external_motion = Some(m);
        assert!(reachable(&a, &s, &b, &s, &Flat));
    }
}
