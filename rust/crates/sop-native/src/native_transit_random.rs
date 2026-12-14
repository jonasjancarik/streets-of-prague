//! Source metro.ts and main.ts use Math.random for line waits and fare
//! checks. Keep them independent of seeded city generation and of how often
//! the native renderer samples camera shake. No seed or roll override.
use std::hash::{BuildHasher, RandomState};

#[derive(Default)]
pub(super) struct TransitRandom {
    launch: RandomState,
    waits: u64,
    checks: u64,
    last_check: Option<f64>,
}

fn fraction(bits: u64) -> f64 {
    (bits >> 11) as f64 / (1u64 << 53) as f64
}
impl TransitRandom {
    fn next(&self) -> f64 {
        fraction(self.launch.hash_one(self.waits + self.checks))
    }
    pub(super) fn wait(&mut self) -> f64 {
        let r = self.next();
        self.waits += 1;
        r
    }
    pub(super) fn check(&mut self) -> f64 {
        let r = self.next();
        self.checks += 1;
        self.last_check = Some(r);
        r
    }
    pub(super) fn status(&self) -> serde_json::Value {
        serde_json::json!({"line_waits":self.waits,"fare_draws":self.checks,"last_fare_draw":self.last_check})
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use sop_core::money::{CHECK_METRO, CHECK_STOP, PidRide, PidState, TICKET, Wallet};
    #[test]
    fn one_draw_per_leg_or_fare_check_with_no_camera_or_city_dependency() {
        let mut r = TransitRandom::default();
        let mut camera = sop_core::random::SessionRandom::default();
        let launch = r.launch.clone();
        let expected = |n: u64| fraction(launch.hash_one(n));
        assert_eq!(r.wait(), expected(0));
        for _ in 0..1800 {
            camera.draw();
        }
        assert_eq!(r.wait(), expected(1));
        assert_eq!(r.check(), expected(2));
        let snapshot = r.status();
        assert_eq!(snapshot["line_waits"], 2);
        assert_eq!(snapshot["fare_draws"], 1);
        assert_eq!(snapshot["last_fare_draw"], expected(2));
        assert_eq!(r.check(), expected(3));
        assert_eq!(camera.draws(), 1800);
    }
    #[test]
    fn typescript_paid_and_unpaid_boundaries_and_no_repeat() {
        assert_eq!(fraction(0), 0.);
        assert_eq!(fraction(u64::MAX), 1. - 2f64.powi(-53));
        for paid in [false, true] {
            let mut w = Wallet::new(None);
            let mut pid = PidRide::default();
            if paid {
                assert!(w.buy_ticket(0., TICKET));
            }
            for (i, roll) in [
                0.,
                0.049999999999999996,
                0.05,
                0.14999999999999997,
                0.15,
                fraction(u64::MAX),
            ]
            .into_iter()
            .enumerate()
            {
                pid.board(&mut w, 0.);
                assert_eq!(pid.check(CHECK_STOP, roll), !paid && i < 2);
                assert_eq!(
                    pid.state,
                    (!paid).then_some(if i < 2 {
                        PidState::Checked
                    } else {
                        PidState::Grace
                    })
                );
                assert!(!pid.check(CHECK_STOP, roll));
                assert_eq!(roll < CHECK_METRO, i < 4);
            }
        }
    }
}
