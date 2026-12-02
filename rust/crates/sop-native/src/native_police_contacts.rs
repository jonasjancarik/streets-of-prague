//! Inline Source crime effects over the actual current pair, never last_impact.
use super::*;
use native_motion::{Key, NativeMotion, PairNotice, PairPhase};
pub struct PairInput<'a, E: Environment> {
    pub environment: &'a E,
    pub navigation: &'a Navigation,
    pub coverage: &'a Coverage,
    pub crowd: &'a NativeCrowd,
    pub random: &'a mut dyn FnMut() -> f64,
    pub dim: f64,
}
fn car<'a, H: HostBodies>(
    host: &'a H,
    traffic: &'a NativeTraffic,
    motion: &'a NativeMotion,
    key: Key,
) -> Option<&'a Car> {
    host.body(key).map(|b| b.car).or_else(|| match key {
        Key::City(id) => traffic
            .vehicle(id)
            .or_else(|| motion.vehicle(id))
            .map(|v| &v.car),
        _ => None,
    })
}
impl<E: Environment> PairInput<'_, E> {
    pub fn apply<H: HostBodies>(
        &mut self,
        host: &mut Bodies<'_, H>,
        traffic: &mut NativeTraffic,
        motion: &mut NativeMotion,
        notice: PairNotice,
    ) -> Result<(), NetworkError> {
        if !notice.closing.is_finite() || !notice.hit.is_finite() {
            return Err(NetworkError::Invalid("police actual pair values"));
        }
        if notice.phase == PairPhase::Released && (!notice.shunted || notice.closing <= 3.5) {
            return Err(NetworkError::Invalid("police actual release proof"));
        }
        if notice.phase == PairPhase::Resolved && notice.shunted {
            return Ok(());
        }
        if host.police.is_none() || !host.controls(notice.a) {
            return Ok(());
        }
        let b = car(host, traffic, motion, notice.b)
            .ok_or(NetworkError::Invalid("police actual contact body"))?;
        let police = b
            .four_wheel()
            .is_some_and(|c| c.class == sop_core::vehicle::FourWheelClass::Police);
        let cop = match notice.b {
            Key::City(id) if police => Some(id),
            _ => None,
        };
        if notice.phase == PairPhase::Preflight {
            if let Some(id) = cop {
                host.police
                    .as_deref()
                    .unwrap()
                    .preflight_hit_cop(id, b, self.environment)?;
            }
            return Ok(());
        }
        let at = [b.x, b.y];
        let kind = if notice.phase == PairPhase::Released {
            Some(if police { Crime::HitCop } else { Crime::Wreck })
        } else if police {
            let a = car(host, traffic, motion, notice.a)
                .ok_or(NetworkError::Invalid("police actual player pair"))?;
            let dx = b.x - a.x;
            let dy = b.y - a.y;
            let d = dx.hypot(dy);
            let d = if d == 0. { 1. } else { d };
            let mode_police =
                cop.is_some_and(|id| host.police.as_deref().unwrap().vehicle(id).is_some());
            ((notice.traffic || mode_police && notice.hit > 2.) && (a.vx * dx + a.vy * dy) / d > 3.)
                .then_some(Crime::HitCop)
        } else {
            None
        };
        if let Some(kind) = kind {
            let mut random = || (self.random)();
            host.police.as_deref_mut().unwrap().crime(
                kind,
                at,
                cop,
                self.environment,
                traffic,
                motion,
                self.crowd,
                self.navigation,
                self.coverage,
                self.dim,
                &mut random,
            )?;
        }
        Ok(())
    }
}
