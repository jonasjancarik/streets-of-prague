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
pub(super) struct Index<'a> {
    slots: [Option<&'a CityVehicle>; 256],
    len: usize,
    radius: f64,
}
impl<'a> Index<'a> {
    pub(super) fn build(traffic: &'a NativeTraffic, motion: &'a NativeMotion) -> Option<Self> {
        let mut index = Self {
            slots: [None; 256],
            len: 0,
            radius: 0.,
        };
        for v in movers(traffic, motion) {
            let radius = driver::contact_radius(&v.car);
            if !radius.is_finite() || !v.car.x.is_finite() {
                return None;
            }
            *index.slots.get_mut(index.len)? = Some(v);
            index.len += 1;
            index.radius = index.radius.max(radius);
        }
        index.slots[..index.len]
            .sort_unstable_by(|a, b| a.unwrap().car.x.total_cmp(&b.unwrap().car.x));
        Some(index)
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
    if let Some(ix) = index {
        let r = ix.radius + driver::contact_radius(car);
        if r.is_finite() && car.x.is_finite() {
            let rows = &ix.slots[..ix.len];
            // Use the same subtraction as the exact test, including equality.
            let start = rows.partition_point(|v| v.unwrap().car.x - car.x < -r);
            return rows[start..]
                .iter()
                .flatten()
                .take_while(|v| v.car.x - car.x <= r)
                .any(|v| test(v));
        }
    }
    movers(traffic, motion).any(test)
}
