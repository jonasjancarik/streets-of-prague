//! Source JOBS.ambulance terms. The mission passenger is not an injured Crowd
//! patient or an AI ambulance call; the existing pickup/dropoff owns that actor.
use crate::{interaction::distance, money::js_round, taxi_mission::Error};
pub const BRIEFING: [&str; 2] = [
    "I won’t ask how you came by that ambulance. I have a patient and no crew.",
    "Pick them up at {from} and get them to {to}. Gently, if you can.",
];
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Terms {
    pub pay: f64,
    pub bonus: f64,
    pub pickup_limit: f64,
    pub dropoff_limit: f64,
}
pub fn terms(me: [f64; 2], from: [f64; 2], to: [f64; 2]) -> Result<Terms, Error> {
    if me
        .into_iter()
        .chain(from)
        .chain(to)
        .any(|v| !v.is_finite() || v.abs() > 10_000_000.)
    {
        return Err(Error::Invalid("ambulance job coordinates"));
    }
    let d = distance(to[0] - from[0], to[1] - from[1]);
    let pay = js_round((250. + d * 1.3 / 1000. * 120.) / 10.) * 10.;
    Ok(Terms {
        pay,
        bonus: js_round(pay * 0.5 / 10.) * 10.,
        pickup_limit: js_round(60. + distance(me[0] - from[0], me[1] - from[1]) * 1.3 / 7.),
        dropoff_limit: js_round(40. + d * 1.3 / 7.),
    })
}
