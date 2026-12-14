//! One immutable broad phase between parked handback and promotion.
//! Sorting references changes no Source order: this is a read-only existence
//! query. The original exact test and promotion order stay with the caller.
use crate::{native_motion::NativeMotion, native_physics::driver, native_traffic::NativeTraffic};
use sop_core::{city_identity::CityActorId, driving::Car, traffic::CityVehicle};

fn movers<'a>(
    traffic: &'a NativeTraffic,
    motion: &'a NativeMotion,
) -> impl Iterator<Item = &'a CityVehicle> {
    traffic.agents().iter().map(|a| a.vehicle()).chain(
        motion.loose().iter().map(|v| v.vehicle()).filter(|v| {
            // Sleeping tile cars seed the separate sleeping contact closure.
            !v.source_parked_origin()
                || v.car.external_motion.as_ref().is_none_or(|m| {
                    !m.sleeping || m.linear_velocity != [0.; 3] || m.angular_velocity != [0.; 3]
                })
        }),
    )
}

// A fixed scratch window keeps allocation out of the tick. Larger rosters
// and invalid bounds always run the complete original scan.
#[derive(Clone, Copy)]
struct Mover<'a> {
    vehicle: &'a CityVehicle,
    x: f64,
    y: f64,
    radius: f64,
}
pub(super) struct Index<'a> {
    slots: [Option<Mover<'a>>; 256],
    len: usize,
    radius: f64,
}
impl<'a> Index<'a> {
    pub(super) fn build(traffic: &'a NativeTraffic, motion: &'a NativeMotion) -> Option<Self> {
        Self::from_movers(movers(traffic, motion))
    }
    fn from_movers(vehicles: impl Iterator<Item = &'a CityVehicle>) -> Option<Self> {
        let mut index = Self {
            slots: [None; 256],
            len: 0,
            radius: 0.,
        };
        for v in vehicles {
            let radius = driver::contact_radius(&v.car);
            let (x, y) = (v.car.x, v.car.y);
            if !radius.is_finite() || !x.is_finite() || !y.is_finite() {
                return None;
            }
            *index.slots.get_mut(index.len)? = Some(Mover {
                vehicle: v,
                x,
                y,
                radius,
            });
            index.len += 1;
            index.radius = index.radius.max(radius);
        }
        index.slots[..index.len].sort_unstable_by(|a, b| a.unwrap().x.total_cmp(&b.unwrap().x));
        Some(index)
    }
    // Keep the search on contiguous bounds until a pair can actually
    // reach both axes. Both exact paths start with these same radii.
    fn any(&self, car: &Car, test: impl Fn(&CityVehicle) -> bool) -> Option<bool> {
        let radius = driver::contact_radius(car);
        let r = self.radius + radius;
        if !r.is_finite() || !car.x.is_finite() || !car.y.is_finite() {
            return None;
        }
        let rows = &self.slots[..self.len];
        let start = rows.partition_point(|v| v.unwrap().x - car.x < -r);
        for row in rows[start..].iter().flatten() {
            let dx = row.x - car.x;
            if dx > r {
                break;
            }
            let reach = row.radius + radius;
            if dx.abs() <= reach && (row.y - car.y).abs() <= reach && test(row.vehicle) {
                return Some(true);
            }
        }
        Some(false)
    }
}
pub(super) fn reachable(
    index: Option<&Index<'_>>,
    traffic: &NativeTraffic,
    motion: &NativeMotion,
    id: CityActorId,
    car: &Car,
    support: &sop_core::support::Support,
    world: &impl sop_core::play::Ground,
) -> bool {
    let test = |v: &CityVehicle| {
        if v.id() == id {
            return false;
        }
        // Unsolved route traffic can turn at a junction in the Source tail.
        // Keep its full sweep until a physical readback owns that trajectory.
        if !v.source_parked_origin() && v.car.external_motion.is_none() {
            return driver::contact_query_reachable(&v.car, v.support.height, car, support.height);
        }
        driver::parking::reachable(&v.car, &v.support, car, support, world)
    };
    index
        .and_then(|ix| ix.any(car, test))
        .unwrap_or_else(|| movers(traffic, motion).any(test))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn swept_window_matches_exact_queries_including_boundaries_and_fallback() {
        let budget = sop_core::network::GraphBudget::new(Default::default());
        let ids = sop_core::city_identity::CityIds::new(&budget, 16).unwrap();
        let mut vehicles = Vec::new();
        for (x, y, speed, spin) in [
            (0., 0., 0., 0.),
            (19., 3., 47., 2.),
            (-10., -4., 10., 0.),
            (0., 81., 0., 0.),
            (-10., 5., 0., 6.),
        ] {
            let profile =
                sop_core::vehicle::profile(sop_core::vehicle::FourWheelClass::Van, None).unwrap();
            let car = Car::from_profile(profile, x, y, 0.).unwrap();
            let mut vehicle = CityVehicle::from_restored_four_wheel(
                &budget,
                &ids,
                car,
                Default::default(),
                "#123456",
            )
            .unwrap();
            vehicle.car.vx = speed;
            vehicle.car.w = spin;
            vehicles.push(vehicle);
        }
        let index = Index::from_movers(vehicles.iter()).unwrap();
        let mut parked = Car::from_profile(
            sop_core::vehicle::profile(sop_core::vehicle::FourWheelClass::Van, None).unwrap(),
            0.,
            0.,
            0.,
        )
        .unwrap();
        let r = driver::contact_radius(&parked) + driver::contact_radius(&vehicles[0].car);
        for (x, y) in [(r, 0.), (-r, 0.), (0., r), (0., -r)] {
            parked.x = x;
            parked.y = y;
            assert_eq!(
                index.any(&parked, |v| v.id() == vehicles[0].id()),
                Some(true)
            );
        }
        for x in -60..60 {
            for y in -24..24 {
                parked.x = f64::from(x) * 0.5;
                parked.y = f64::from(y) * 0.5;
                let test =
                    |v: &CityVehicle| driver::contact_query_reachable(&v.car, None, &parked, None);
                assert_eq!(index.any(&parked, test), Some(vehicles.iter().any(test)));
            }
        }
        parked.y = f64::NAN;
        assert_eq!(index.any(&parked, |_| true), None);
        assert!(Index::from_movers(std::iter::repeat_n(&vehicles[0], 257)).is_none());
    }
}
