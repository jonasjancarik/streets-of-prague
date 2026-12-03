//! Source cannon.ts water/tank policy. Actual body/profile/controls and ground
//! preparation belong to Native; this creates no mover or damage authority.
use crate::network::{NetworkError, Point};
pub const TANK: f64 = 30.;
pub const REACH: f64 = 17.;
pub const HOSE: f64 = 1.6;
const REFILL: f64 = 0.2;
const RESTART: f64 = 2.;
#[derive(Clone, Copy, Debug, serde::Serialize)]
pub struct Jet {
    pub from: [f64; 3],
    pub to: [f64; 3],
}
#[derive(Clone, Copy, Debug)]
pub struct Body {
    pub point: Point,
    pub heading: f64,
    pub length: f64,
    pub height: f64,
}
#[derive(Clone, Copy, Debug, serde::Serialize)]
pub struct Cannon {
    pub tank: f64,
    pub jet: Option<Jet>,
    pub direction: Point,
    dry: bool,
}
impl Default for Cannon {
    fn default() -> Self {
        Self {
            tank: TANK,
            jet: None,
            direction: [1., 0.],
            dry: false,
        }
    }
}
impl Cannon {
    /// Caller certifies BOTH selected genuine next sample points before credit.
    /// Source order is tank/jet before douse/person contacts; the enclosing
    /// Source cursor retains this result across any later contact birth hold.
    pub fn update(
        &mut self,
        dt: f64,
        body: Option<Body>,
        held: bool,
        height: impl Fn(f64, f64) -> f64,
    ) -> Result<(), NetworkError> {
        if !dt.is_finite() || !(0. ..=0.05).contains(&dt) {
            return Err(NetworkError::Invalid("actual cannon frame"));
        }
        let Some(c) = body else {
            self.jet = None;
            self.tank = (self.tank + REFILL * dt).min(TANK);
            return Ok(());
        };
        if !c
            .point
            .into_iter()
            .chain([c.heading, c.length, c.height])
            .all(f64::is_finite)
            || c.length <= 0.
            || c.height <= 0.
        {
            return Err(NetworkError::Invalid("actual cannon body"));
        }
        let mut dry = self.dry;
        if dry && self.tank > RESTART {
            dry = false;
        }
        if held && !dry && self.tank > 0. {
            let direction = [c.heading.cos(), c.heading.sin()];
            let from = [0, 1].map(|a| c.point[a] + direction[a] * c.length * 0.2);
            let to = [0, 1].map(|a| c.point[a] + direction[a] * REACH);
            let heights = [height(from[0], from[1]), height(to[0], to[1])];
            if !heights.into_iter().all(f64::is_finite) {
                return Err(NetworkError::Invalid("actual cannon selected support"));
            }
            self.tank = (self.tank - dt).max(0.);
            self.dry = self.tank <= 0.;
            self.direction = direction;
            self.jet = Some(Jet {
                from: [from[0], from[1], heights[0] + c.height],
                to: [to[0], to[1], heights[1] + 0.3],
            });
        } else {
            self.jet = None;
            self.dry = dry;
            self.tank = (self.tank + REFILL * dt).min(TANK);
        }
        Ok(())
    }
    /// Source planar hit cone/strip. The actual host retains Source eligibility,
    /// full IDs and once-only knock/crime/douse callbacks for affected actors.
    pub fn hit(&self, car: Point, point: Point, radius: f64) -> Option<f64> {
        let delta = [point[0] - car[0], point[1] - car[1]];
        let along = delta[0] * self.direction[0] + delta[1] * self.direction[1];
        if along < 0. || along > REACH + radius {
            return None;
        }
        ((-delta[0] * self.direction[1] + delta[1] * self.direction[0]).abs() <= radius)
            .then_some(along)
    }
}
