//! Refine rotation radius and remote speed only when a step would be refused.
//! Follow overlapping full sweeps, including chains through stopped vehicles.
//! Keep one conservative speed for the union of ALL detached props.

use super::{BodyRow, BodyScratch, DT, Error};

/// Return the full sweep and the part due to this prop alone. Before
/// refusing a step, bound the speed of every corner by its actual maximum
/// distance from the rotation centre. A small bin spinning at the solver
/// limit cannot reach as far as the generic two-metre lever would imply.
/// The linear velocity, contact-speed allowance and work limits stay intact.
pub(super) fn margins(
    velocity: f64,
    omega: f64,
    speed: f64,
    cuboid_radius: impl FnOnce() -> Option<f64>,
) -> (f64, f64) {
    let estimate = |radius| {
        let own = velocity + omega * radius;
        ((own + speed * 2.5) * DT + 0.25, own * DT + 0.25)
    };
    let wide = estimate(2.);
    if wide.0 > 5. && wide.0.is_finite() && omega > 0. {
        if let Some(radius) = cuboid_radius().filter(|r| (0.0..2.0).contains(r)) {
            return estimate(radius);
        }
    }
    wide
}

fn charge(work: &mut usize, amount: usize) -> Result<(), Error> {
    *work = work.checked_add(amount).ok_or(Error::Limit)?;
    if *work > 65536 {
        return Err(Error::Limit);
    }
    Ok(())
}

impl BodyScratch {
    // All car sweeps have already passed the five-metre guard. Props at
    // the end of the array still include the *global* speed term. Use
    // these larger boxes throughout the closure, before any refinement.
    // The row index does not exist until body_query sorts this scratch.
    // Its two u16 columns serve as independent visited and queue arrays.
    #[cold]
    pub(super) fn prop_contact_speed(
        &mut self,
        cars: usize,
        speeds: impl Iterator<Item = f64>,
        work: &mut usize,
    ) -> Result<f64, Error> {
        if cars > self.len {
            return Err(Error::Invalid);
        }
        let rows = &mut self.rows[..self.len];
        charge(work, self.len * 2 + cars)?;
        let mut end = 0;
        for i in cars..self.len {
            rows[end].end = i as u16;
            end += 1;
        }
        let mut cursor = 0;
        while cursor < end {
            let at = usize::from(rows[cursor].end);
            cursor += 1;
            charge(work, cars)?;
            for i in 0..cars {
                if rows[i].first == 0 && self.bodies[i].overlaps(self.bodies[at]) {
                    rows[i].first = 1;
                    rows[end].end = i as u16;
                    end += 1;
                }
            }
        }
        let mut speed = 0_f64;
        let mut count = 0;
        for (i, v) in speeds.enumerate() {
            if i >= cars || !v.is_finite() || v < 0. {
                return Err(Error::Invalid);
            }
            if rows[i].first != 0 {
                speed = speed.max(v);
            }
            count += 1;
        }
        if count != cars {
            return Err(Error::Invalid);
        }
        rows.fill(BodyRow::default());
        Ok(speed)
    }
}

#[cfg(test)]
mod tests {
    use super::super::Bounds;
    use super::*;
    use glam::DVec3;

    fn margin(v: f64, omega: f64, speed: f64) -> f64 {
        margins(v, omega, speed, || None).0
    }

    #[test]
    fn jindrisska_bin_uses_its_own_swept_radius_before_refusing_the_step() {
        let model = sop_world::models::furniture_bins::PreparedBins::prepare().unwrap();
        let assets = super::super::super::bins::Assets::prepare(std::sync::Arc::new(model)).unwrap();
        let radius = DVec3::from_array(assets.half()).length();
        let v = 211.6260907366571;
        let omega = 47.1238898038469;
        let speed = 10.42884513077922;
        let wide = margin(v, omega, speed);
        assert!((wide - 5.782433052854983).abs() < 1e-10);
        let (extra, own) = margins(v, omega, speed, || Some(radius));
        assert!(extra <= 5. && own > v * DT + 0.25, "{radius} {extra} {own}");
        assert!((extra - own - speed * 2.5 * DT).abs() < 1e-10);
        // Keep the entire box, including any offset from the rigid body's COM.
        assert!(margins(v, omega, speed, || Some(radius + 0.9)).0 > 5.);
        assert_eq!(margins(v, omega, speed, || Some(3.)).0, wide);
        assert!(margins(290., omega, speed, || Some(radius)).1 > 5.);
        assert_eq!(margins(1., omega, speed, || panic!()).0, margin(1., omega, speed));
    }

    const FAST: f64 = 182.7096197519751;
    fn body(x: f64, radius: f64) -> Bounds {
        Bounds::points([DVec3::new(x, 0., 0.)]).expand(radius)
    }

    fn set(cars: &[Bounds], props: &[Bounds]) -> BodyScratch {
        let mut a = BodyScratch::new();
        for &b in cars.iter().chain(props) {
            a.push(b).unwrap();
        }
        a
    }

    #[test]
    fn arbesovo_stationary_prop_cannot_inherit_speed_from_a_disjoint_vehicle() {
        let big = margin(0., 0., FAST);
        assert!((big - 7.862900822998963).abs() < 1e-10);
        let mut a = set(&[body(-67., 6.), body(4., 3.)], &[body(0., big)]);
        let mut work = 0;
        let speed = a
            .prop_contact_speed(2, [FAST, 5.].into_iter(), &mut work)
            .unwrap();
        assert_eq!(speed, 5.);
        assert_eq!(margin(0., 0., speed), margin(0., 0., 5.));
        assert!(margin(0., 0., speed) < 5.);
        assert!(work > 0);
        assert!(a.rows[..a.len].iter().all(|r| r.first == 0 && r.end == 0));
        // A prop's own motion still fails independently.
        assert!(margin(290., 0., speed) > 5.);
    }

    #[test]
    fn direct_and_relayed_impacts_keep_the_whole_speed_and_work_limit() {
        let big = margin(0., 0., FAST);
        // Only the last of two props touches the first slow vehicle.
        // Discover the fast vehicle last through two touching buffers.
        let mut a = set(
            &[body(20., 3.), body(14., 3.), body(8., 3.)],
            &[body(-100., big), body(0., big)],
        );
        let run = |a: &mut BodyScratch, work: &mut usize| {
            a.prop_contact_speed(3, [FAST, 0., 0.].into_iter(), work)
        };
        assert_eq!(run(&mut a, &mut 0).unwrap(), FAST);
        a.bodies[1] = body(65., 3.);
        assert_eq!(run(&mut a, &mut 0).unwrap(), 0.);
        a.bodies[0] = body(-93., 3.);
        assert_eq!(run(&mut a, &mut 0).unwrap(), FAST);
        assert!(matches!(run(&mut a, &mut 65535), Err(Error::Limit)));
    }
}
