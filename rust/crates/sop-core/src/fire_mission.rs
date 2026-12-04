//! Source JOBS.fire and missions.putOut selection/terms. Actor ownership and
//! ignition remain with the actual Native mission/Fires consumers.
use crate::{
    fetch_mission::{Existing, Found},
    interaction::distance,
    money::js_round,
    taxi_mission::Error,
};
pub const BRIEFING: [&str; 2] = [
    "You’ve got our engine, and every other one is out. So it’s you.",
    "A car is burning near {at}. Drive there and put it out with the water cannon before it goes up.",
];
pub fn limit(me: [f64; 2], at: [f64; 2]) -> Result<f64, Error> {
    if me
        .into_iter()
        .chain(at)
        .any(|v| !v.is_finite() || v.abs() > 10_000_000.)
    {
        return Err(Error::Invalid("Fire job coordinates"));
    }
    Ok(js_round(
        40. + distance(me[0] - at[0], me[1] - at[1]) * 1.3 / 6.,
    ))
}
pub fn existing<'a, K: Copy + Eq>(
    me: [f64; 2],
    mine: Option<K>,
    spot: [f64; 2],
    mut blazing: impl FnMut(K) -> bool,
    cars: impl IntoIterator<Item = Existing<'a, K>>,
) -> Result<Option<Found<K>>, Error> {
    if me.into_iter().chain(spot).any(|v| !v.is_finite()) {
        return Err(Error::Invalid("Fire job parked position"));
    }
    let mut best = None;
    let mut best_distance = f64::INFINITY;
    for (i, item) in cars.into_iter().enumerate() {
        if i >= crate::fetch_mission::MAX_LOOSE {
            return Err(Error::Limit("complete Fire job parked membership"));
        }
        let c = item.car;
        if ![c.x, c.y, c.damage].into_iter().all(f64::is_finite) {
            return Err(Error::Invalid("Fire job actual parked body"));
        }
        let d = distance(c.x - spot[0], c.y - spot[1]);
        if d >= 60.
            || c.two_wheel().is_some()
            || c.burnt == Some(true)
            || mine == Some(item.key)
            || matches!(c.logical_key(), "fire" | "ambulance" | "police")
            || distance(c.x - me[0], c.y - me[1]) <= 35.
            || blazing(item.key)
        {
            continue;
        }
        if d < best_distance {
            best_distance = d;
            best = Some(Found {
                key: item.key,
                at: [c.x, c.y],
            });
        }
    }
    Ok(best)
}
