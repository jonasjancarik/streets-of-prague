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

// A 2 KiB occupancy mask over all real swept road and rail envelopes. Aliasing
// across the 1024 m period can only add exact tests. Never use a camera or a
// distance from the player as a proxy for road contacts. Exceptional queries
// always run the full scan. Props, sleeping contacts, fire and walker validation
// remain independent of this mask.
pub(super) struct Sweeps {
    rows: [u128; 128],
    full: bool,
}

impl Sweeps {
    // Cars exceeding either bound still take the exact path in may_reach.
    const PARKED_RADIUS: f64 = 4.;
    const PARKED_LENGTH: f64 = 8.;
    const CELL: f64 = 8.;

    pub(super) fn build(traffic: &NativeTraffic, motion: &NativeMotion,index:Option<&Index<'_>>) -> Self {
        let mut mask = Self {
            rows: [0; 128],
            full: false,
        };
        if let Some(ix)=index {
            for row in ix.slots[..ix.len].iter().flatten(){
                mask.mark([row.x,row.y],row.radius);
            }
        } else {
            for v in movers(traffic, motion) { mask.car(&v.car); }
        }
        mask
    }

    pub(super) fn car(&mut self, car: &Car) {
        self.mark([car.x, car.y], driver::contact_radius(car));
    }

    pub(super) fn approach(&mut self, point: [f64; 2], distance: f64) {
        self.mark(point, distance + Self::PARKED_LENGTH);
    }

    pub(super) fn mark(&mut self, [x, y]: [f64; 2], sweep: f64) {
        if self.full {
            return;
        }
        if !Self::valid(x, y) || !(0. ..=128.).contains(&sweep) {
            self.full = true;
            return;
        }
        // Extra metre keeps the indexing boundary strictly outside the
        // narrow phase even at a negative cell edge or different sum order.
        let reach = sweep + Self::PARKED_RADIUS + 1.;
        let [left, right, bottom, top] =
            [x - reach, x + reach, y - reach, y + reach].map(Self::cell);
        let bits = ((1u128 << (right - left + 1)) - 1).rotate_left((left & 127) as u32);
        for row in bottom..=top {
            self.rows[(row & 127) as usize] |= bits;
        }
    }

    fn valid(x: f64, y: f64) -> bool {
        x.abs() <= 1e7 && y.abs() <= 1e7
    }

    fn cell(v: f64) -> i32 {
        (v / Self::CELL).floor() as i32
    }

    pub(super) fn may_reach(&self, probe: driver::ParkedProbe<'_>) -> bool {
        let car = probe.car();
        self.full
            || !Self::valid(car.x, car.y)
            || self.rows[(Self::cell(car.y) & 127) as usize] & (1u128 << (Self::cell(car.x) & 127))
                != 0
            || !(0. ..=Self::PARKED_LENGTH).contains(&car.interaction_geometry.length)
            || !(0. ..=Self::PARKED_RADIUS).contains(&probe.radius())
    }
}

#[cfg(test)]
#[test]
fn road_mask_covers_cell_edges_wrapping_sweeps_and_full_fallback() {
    let mut car = Car::new(0., 0., 0.);
    for x in [-4096., -2048.1, -16., -8., -0.01, 0., 7.99, 15.99, 1024., 2048., 4302.7] {
        for speed in [0., 13., 73.] {
            let mut other = Car::new(x, -x, 0.2);
            other.vy = speed;
            other.w = 5.;
            let mut mask = Sweeps {
                rows: [0; 128],
                full: false,
            };
            mask.car(&other);
            for (dx, dy) in [(0., 1.), (1., 0.), (0., -1.), (-1., 0.)] {
                for step in 0..65 {
                    car.x = x + dx * f64::from(step) / 4.;
                    car.y = -x + dy * f64::from(step) / 4.;
                    if driver::contact_query_reachable(&other, None, &car, None) {
                        assert!(mask.may_reach(driver::ParkedProbe::new(&car, None)));
                    }
                }
            }
            car.x = x + 224.;
            assert!(!mask.may_reach(driver::ParkedProbe::new(&car, None)));
            car.vx = 800.;
            assert!(mask.may_reach(driver::ParkedProbe::new(&car, None)));
            car.vx = 0.;
            mask.mark([x, -x], 128.);
            assert!(!mask.may_reach(driver::ParkedProbe::new(&car, None)));
            car.x = x + 128.;
            car.y = -x - 128.;
            assert!(mask.may_reach(driver::ParkedProbe::new(&car, None)));
            car.x = x + 224.;
            mask.mark([x, -x], f64::INFINITY);
            assert!(mask.may_reach(driver::ParkedProbe::new(&car, None)));
        }
    }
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
    min_y: f64,
    max_y: f64,
    len: usize,
    radius: f64,
}
impl<'a> Index<'a> {
    pub(super) fn build(traffic: &'a NativeTraffic, motion: &'a NativeMotion) -> Option<Self> {
        Self::from_movers(movers(traffic, motion))
    }
    /// Cars at rest that are still in the solver. They are absent from the movers.
    pub(super) fn resting(motion: &'a NativeMotion) -> Option<Self> {
        Self::from_movers(resting(motion))
    }
    fn from_movers(vehicles: impl Iterator<Item = &'a CityVehicle>) -> Option<Self> {
        let mut index = Self {
            slots: [None; 256],
            min_y: f64::INFINITY,
            max_y: f64::NEG_INFINITY,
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
            index.min_y = index.min_y.min(y);
            index.max_y = index.max_y.max(y);
            index.radius = index.radius.max(radius);
        }
        index.slots[..index.len].sort_unstable_by(|a, b| a.unwrap().x.total_cmp(&b.unwrap().x));
        Some(index)
    }
    // Keep the search on contiguous bounds until a pair can actually
    // reach both axes. Both exact paths start with these same radii.
    fn any(&self, probe: driver::ParkedProbe<'_>, test: impl Fn(&CityVehicle) -> bool) -> Option<bool> {
        let radius = probe.radius();
        let car = probe.car();
        let r = self.radius + radius;
        if !r.is_finite() || !car.x.is_finite() || !car.y.is_finite() {
            return None;
        }
        // Most dormant cars are outside the entire resting cohort. Use
        // the same differences as the row test, keeping exact tangencies.
        // Empty rosters also exit here without a search for each car.
        if self.len == 0 || self.min_y - car.y > r || self.max_y - car.y < -r {
            return Some(false);
        }
        let rows = &self.slots[..self.len];
        if rows[0].unwrap().x - car.x > r || rows[self.len - 1].unwrap().x - car.x < -r {
            return Some(false);
        }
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
fn resting(motion: &NativeMotion) -> impl Iterator<Item = &CityVehicle> {
    motion.loose().iter().map(|v| v.vehicle())
        .filter(|v| v.source_parked_origin() && v.car.external_motion.is_some_and(|m| m.sleeping))
}
/// A resting car may wake in the coming step, so a dormant one it could touch joins it.
pub(super) fn beside_resting(
    index: Option<&Index<'_>>,
    motion: &NativeMotion,
    probe: driver::ParkedProbe<'_>,
    support: &sop_core::support::Support,
    world: &impl sop_core::play::Ground,
) -> bool {
    let test = |v: &CityVehicle| driver::parking::reachable(&v.car, &v.support, probe.car(), support, world);
    index.and_then(|ix| ix.any(probe, test)).unwrap_or_else(|| resting(motion).any(test))
}
pub(super) fn reachable(
    index: Option<&Index<'_>>,
    traffic: &NativeTraffic,
    motion: &NativeMotion,
    id: CityActorId,
    probe: driver::ParkedProbe<'_>,
    support: &sop_core::support::Support,
    world: &impl sop_core::play::Ground,
) -> bool {
    let car = probe.car();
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
        .and_then(|ix| ix.any(probe, test))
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
                index.any(driver::ParkedProbe::new(&parked,None), |v| v.id() == vehicles[0].id()),
                Some(true)
            );
        }
        for x in -60..60 {
            for y in -24..24 {
                parked.x = f64::from(x) * 0.5;
                parked.y = f64::from(y) * 0.5;
                let test =
                    |v: &CityVehicle| driver::contact_query_reachable(&v.car, None, &parked, None);
                assert_eq!(index.any(driver::ParkedProbe::new(&parked,None), test), Some(vehicles.iter().any(test)));
            }
        }
        // Each extreme is inclusive. Verify the actual visitation order
        // as well as the result, including parked rows on either side.
        for n in 0..=vehicles.len() {
            let ix = Index::from_movers(vehicles[..n].iter()).unwrap();
            for v in &vehicles {
                let r = driver::contact_radius(&v.car) + driver::contact_radius(&parked);
                for offset in [-r-1., -r, 0., r, r+1.] {
                    for (dx, dy) in [(offset, 0.), (0., offset)] {
                        parked.x = v.car.x + dx;
                        parked.y = v.car.y + dy;
                        let probe = driver::ParkedProbe::new(&parked, None);
                        let ids = std::cell::RefCell::new(Vec::new());
                        assert_eq!(ix.any(probe, |p| { ids.borrow_mut().push(p.id()); false }), Some(false));
                        let expected: Vec<_> = ix.slots[..n].iter().flatten().filter(|row| {
                            let reach = row.radius + probe.radius();
                            (row.x - parked.x).abs() <= reach && (row.y - parked.y).abs() <= reach
                        }).map(|row|row.vehicle.id()).collect();
                        assert_eq!(ids.into_inner(), expected);
                    }
                }
            }
        }
        parked.y = f64::NAN;
        assert_eq!(index.any(driver::ParkedProbe::new(&parked,None), |_| true), None);
        assert!(Index::from_movers(std::iter::repeat_n(&vehicles[0], 257)).is_none());
    }
}
