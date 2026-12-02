//! Source AI intent for a separately owned physical mover. No body advancement.
use super::*;

#[derive(Clone, Copy, Debug, serde::Serialize)]
pub struct MotionIntent {
    pub target: [f64; 2],
    pub heading: f64,
    pub speed: f64,
    pub braking: bool,
}
impl Agent {
    /// A newly constructed Source agent has a real route/speed before its first
    /// ordinary AI update. This read-only initial intent consumes no RNG/time.
    pub fn motion_intent(&self) -> MotionIntent {
        self.controller.motion_intent.unwrap_or_else(|| {
            let p = self.route.lookahead(2. + self.speed * 0.4).p;
            MotionIntent {
                target: [p.x + p.ang.sin() * self.off, p.y - p.ang.cos() * self.off],
                heading: p.ang,
                speed: self.speed,
                braking: self.vehicle.car.braking,
            }
        })
    }
}
/// Keep the current authored route cursor at the real physical position. Only
/// the actual head and its adjacent leg can win; no arbitrary graph shortcut.
/// The caller advances once at the original Source route-choice/RNG boundary.
pub(super) fn actual_progress(a: &Agent, point_limit: usize) -> Result<f64, NetworkError> {
    let c = &a.vehicle.car;
    let head = &a.route.legs()[0];
    let count = a
        .route
        .legs()
        .iter()
        .take(2)
        .try_fold(0usize, |n, l| n.checked_add(l.path().pts().len()))
        .ok_or(NetworkError::Limit("external route work"))?;
    if count > point_limit {
        return Err(NetworkError::Limit("external route work"));
    }
    let p = crate::network::project(head.path(), c.x, c.y, head.start(), head.end());
    if !p.d.is_finite() {
        return Err(NetworkError::Invalid("external route projection"));
    }
    let mut station = p.s.clamp(head.start(), head.end());
    if let Some(next) = a.route.legs().get(1) {
        let end = head.path().at(head.end());
        let reach = 2. + c.speed() / 60.;
        if (c.x - end.x).hypot(c.y - end.y) <= reach {
            let q = crate::network::project(next.path(), c.x, c.y, next.start(), next.end());
            if q.d < p.d && q.s > next.start() {
                station = head.end() + q.s.clamp(next.start(), next.end()) - next.start();
            }
        }
    }
    Ok(station - a.route.station())
}
