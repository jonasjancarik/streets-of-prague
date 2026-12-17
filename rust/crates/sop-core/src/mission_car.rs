//! Shared Source missions.ts placeCar search and constructor order. The host
//! prepays ownership/pictures and authenticates whole-region collision support
//! before calling this synchronous search; there is no IO or retry cursor here.
use crate::{driving::Car, play::Ground, taxi_mission::Error, vehicle::FourWheelClass};

pub const SEARCH_RADIUS: f64 = 36.;
pub const MAX_ATTEMPTS: usize = 60;
/// Whole candidate and longest ordinary body envelope, for host readiness.
pub fn bounds(at: [f64; 2]) -> Result<[[f64; 2]; 2], Error> {
    if !at
        .into_iter()
        .all(|n| n.is_finite() && n.abs() <= 10_000_000.)
    {
        return Err(Error::Invalid("mission car placement position"));
    }
    let reach = SEARCH_RADIUS + 16.;
    Ok([
        [at[0] - reach, at[1] - reach],
        [at[0] + reach, at[1] + reach],
    ])
}
/// A collision error is a failed prerequisite, never clear ground. Constructor
/// randomness is consumed only for Source free/parked-qualified candidates.
/// Once prerequisites are ready, a complete failed search consumes the same
/// constructors and returns None, rather than retrying a partially run search.
pub fn place<'a>(
    class: FourWheelClass,
    at: [f64; 2],
    paint: Option<&'a str>,
    ground: &impl Ground,
    random: &mut dyn FnMut() -> f64,
    parked: &mut dyn FnMut([f64; 2], f64) -> Result<bool, Error>,
    clear: &mut dyn FnMut(&Car) -> Result<bool, Error>,
) -> Result<Option<(Car, &'a str)>, Error> {
    let area = bounds(at)?;
    if !class.ordinary() {
        return Err(Error::Invalid("mission ordinary constructor"));
    }
    if paint.is_some_and(|p| {
        p.len() != 7 || !p.starts_with('#') || !p.as_bytes()[1..].iter().all(u8::is_ascii_hexdigit)
    }) {
        return Err(Error::Invalid("mission car paint"));
    }
    if !ground.placement_region_ready(area) {
        return Err(Error::Unready("mission car whole ground region"));
    }
    let mut n = 0;
    for r in (0..=36).step_by(4) {
        for a in 0..if r == 0 { 1 } else { 8 } {
            if n == MAX_ATTEMPTS {
                return Ok(None);
            }
            n += 1;
            let angle = f64::from(a) * std::f64::consts::PI / 4.;
            let point = [
                at[0] + angle.cos() * f64::from(r),
                at[1] + angle.sin() * f64::from(r),
            ];
            if ground.grid_at(point[0], point[1]) != 0 || parked(point, 5.)? {
                continue;
            }
            let heading = random();
            if !(0. ..1.).contains(&heading) {
                return Err(Error::Invalid("mission constructor heading draw"));
            }
            let (profile, colour) = crate::traffic::source_constructor_profile(class, random)
                .map_err(|_| Error::Invalid("mission Source constructor"))?;
            let car =
                Car::from_profile(profile, point[0], point[1], heading * std::f64::consts::TAU)
                    .ok_or(Error::Invalid("mission constructor body"))?;
            if !car
                .world_samples()
                .all(|p| ground.grid_at(p[0], p[1]) == 0)
                || !clear(&car)?
            {
                continue;
            }
            return Ok(Some((car, paint.unwrap_or(colour))));
        }
    }
    Ok(None)
}
#[cfg(test)]
mod tests {
    use super::*;
    struct GroundReady(bool);
    impl Ground for GroundReady {
        fn ready_region(&self, _: [[f64; 2]; 2]) -> bool {
            self.0
        }
        fn height(&self, _: f64, _: f64) -> f64 {
            12.
        }
        fn solid(&self, _: f64, _: f64) -> bool {
            false
        }
    }
    #[test]
    fn permanent_gap_is_blocked_without_spending_a_constructor_draw() {
        struct Edge;
        impl Ground for Edge {
            fn placement_region_ready(&self, _: [[f64; 2]; 2]) -> bool { true }
            fn placement_cell(&self, x: f64, _: f64) -> Option<u8> {
                Some(if x < 0. { 255 } else { 0 })
            }
            fn height(&self, _: f64, _: f64) -> f64 { 12. }
            fn solid(&self, x: f64, _: f64) -> bool { x < 0. }
        }
        let mut draws = 0;
        let mut checks = 0;
        let (car, _) = place(FourWheelClass::Sedan, [-0.5, 0.], None, &std::sync::Arc::new(Edge),
            &mut || { draws += 1; 0.5 },
            &mut |_, _| { checks += 1; Ok(false) },
            &mut |_| Ok(true)).unwrap().unwrap();
        assert_eq!([car.x,car.y], [3.5,0.]);
        assert_eq!(checks, 1);
        let mut expected = 1;
        crate::traffic::source_constructor_profile(FourWheelClass::Sedan,
            &mut || { expected += 1; 0.5 }).unwrap();
        assert_eq!(draws, expected);
    }
    #[test]
    fn full_source_search_preserves_constructor_draws_and_refuses_unprepared_ground() {
        let mut draws = 0;
        let mut candidates = 0;
        let result = place(
            FourWheelClass::Sedan,
            [0., 0.],
            Some("#123456"),
            &GroundReady(false),
            &mut || {
                draws += 1;
                0.5
            },
            &mut |_, _| panic!("unprepared parked query"),
            &mut |_| panic!("unprepared collision query"),
        );
        assert!(matches!(result, Err(Error::Unready(_))));
        assert_eq!(draws, 0);
        let (car, paint) = place(
            FourWheelClass::Sedan,
            [0., 0.],
            Some("#123456"),
            &GroundReady(true),
            &mut || {
                draws += 1;
                0.5
            },
            &mut |_, _| Ok(false),
            &mut |_| {
                candidates += 1;
                Ok(candidates == 3)
            },
        )
        .unwrap()
        .unwrap();
        assert_eq!(draws, 9);
        assert_eq!(paint, "#123456");
        assert_eq!(car.h, std::f64::consts::PI);
        assert!((car.x - 4. * std::f64::consts::FRAC_1_SQRT_2).abs() < 1e-12);
        assert!((car.y - 4. * std::f64::consts::FRAC_1_SQRT_2).abs() < 1e-12);
        draws = 0;
        candidates = 0;
        assert!(
            place(
                FourWheelClass::Suv,
                [0., 0.],
                None,
                &GroundReady(true),
                &mut || {
                    draws += 1;
                    0.5
                },
                &mut |_, _| Ok(false),
                &mut |_| {
                    candidates += 1;
                    Ok(false)
                }
            )
            .unwrap()
            .is_none()
        );
        assert_eq!(candidates, 60);
        assert_eq!(draws, 180);
    }
}
