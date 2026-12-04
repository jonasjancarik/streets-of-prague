//! Source JOBS.wreck terms and the real marked-car completion predicate.
use crate::{driving::Car, money::js_round, taxi_mission::Error};
pub const BRIEFING: [&str; 2] = [
    "He’s owed me for the tab since spring. Talking didn’t help.",
    "His car stands near {at}. Ram it till it catches fire, whatever it takes: I want to hear it’s burning. And nobody gets hurt, understood?",
];
pub fn limit(me: [f64; 2], at: [f64; 2]) -> Result<f64, Error> {
    if me
        .into_iter()
        .chain(at)
        .any(|n| !n.is_finite() || n.abs() > 10_000_000.)
    {
        return Err(Error::Invalid("Wreck actual selected coordinates"));
    }
    Ok(js_round(
        150. + (me[0] - at[0]).hypot(me[1] - at[1]) * 1.3 / 5.,
    ))
}
pub fn finished(car: &Car) -> Result<bool, Error> {
    if !car.damage.is_finite() {
        return Err(Error::Invalid("Wreck actual damage"));
    }
    Ok(car.burnt == Some(true) || car.damage >= crate::fire::BURNING)
}
