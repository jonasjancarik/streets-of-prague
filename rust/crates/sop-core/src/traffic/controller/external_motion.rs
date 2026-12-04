//! Source AI intent for a separately owned physical mover. No body advancement.
use super::*;

/// Source Traffic's rear-lane reference, distinct from physical axle geometry.
/// Bus/Minibus deliberately use Source's 6m default, not their 7.2/4.5m axles.
#[derive(Clone, Copy)]
pub(super) struct HeavyReference {
    pub wheelbase: f64,
    pub centre_offset: f64,
}
pub(super) fn heavy_reference(car: &Car) -> Option<HeavyReference> {
    let c = car.four_wheel()?;
    let wheelbase = match c.class {
        FourWheelClass::Bus | FourWheelClass::Minibus => 6.,
        FourWheelClass::Truck
        | FourWheelClass::Artic
        | FourWheelClass::Garbage
        | FourWheelClass::Fire => c.axles.front - c.axles.rear,
        _ => return None,
    };
    Some(HeavyReference {
        wheelbase,
        centre_offset: wheelbase * 0.42,
    })
}

#[derive(Clone, Copy, Debug, serde::Serialize)]
pub struct MotionIntent {
    pub target: [f64; 2],
    pub heading: f64,
    /// Signed longitudinal request. Forward is the ordinary Source speed;
    /// negative is only its rear-clearance-checked, same-leg four-wheel retreat
    /// (at most 1.2 m/s). This is intent for pedals, never a velocity assignment.
    pub speed: f64,
    pub braking: bool,
}
impl Agent {
    /// A newly constructed Source agent has a real route/speed before its first
    /// ordinary AI update. This read-only initial intent consumes no RNG/time.
    pub fn motion_intent(&self) -> MotionIntent {
        self.controller.motion_intent.unwrap_or_else(|| {
            let p = self
                .route
                .lookahead(
                    2. + self.speed * 0.4
                        + heavy_reference(&self.vehicle.car).map_or(0., |r| r.centre_offset),
                )
                .p;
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
    let offset = heavy_reference(c).map_or(0., |r| r.centre_offset);
    let x = c.x - c.h.cos() * offset;
    let y = c.y - c.h.sin() * offset;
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
    let p = crate::network::project(head.path(), x, y, head.start(), head.end());
    if !p.d.is_finite() {
        return Err(NetworkError::Invalid("external route projection"));
    }
    let mut station = p.s.clamp(head.start(), head.end());
    if let Some(next) = a.route.legs().get(1) {
        let end = head.path().at(head.end());
        let reach = 2. + c.speed() / 60.;
        if (x - end.x).hypot(y - end.y) <= reach {
            let q = crate::network::project(next.path(), x, y, next.start(), next.end());
            if q.d < p.d && q.s > next.start() {
                station = head.end() + q.s.clamp(next.start(), next.end()) - next.start();
            }
        }
    }
    Ok(station - a.route.station())
}
