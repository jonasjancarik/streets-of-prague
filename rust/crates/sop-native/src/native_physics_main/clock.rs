//! R1-only fixed-step admission. This is wall-time scheduling, not a second game
//! clock. Paused/hidden/unready debt is discarded, never played back later.
use anyhow::{Result, ensure};
pub const DT: f64 = 1. / 60.;
#[derive(Default)]
pub struct FixedClock {
    left: f64,
    dropped: f64,
    held: bool,
}
impl FixedClock {
    pub fn realtime(&mut self, elapsed: f64, held: bool) -> Result<usize> {
        ensure!(
            elapsed.is_finite() && elapsed >= 0.,
            "R1 invalid frame elapsed time"
        );
        if held {
            self.dropped += elapsed;
            self.discard();
            return Ok(0);
        }
        if std::mem::take(&mut self.held) {
            self.dropped += elapsed;
            return Ok(0);
        }
        self.dropped += elapsed - elapsed.min(0.05);
        self.left += elapsed.min(0.05);
        let steps = (self.left / DT).floor() as usize;
        ensure!(
            steps <= 4 && self.dropped.is_finite(),
            "R1 fixed-step scheduler bounds"
        );
        self.left -= steps as f64 * DT;
        Ok(steps)
    }
    pub fn scripted(dt: f64) -> Result<()> {
        ensure!(
            dt.is_finite() && (dt - DT).abs() <= 1e-12,
            "R1 scripted steps require exactly1/60s"
        );
        Ok(())
    }
    pub fn discard(&mut self) {
        self.dropped += self.left;
        self.left = 0.;
        self.held = true;
    }
    pub fn discard_planned(&mut self, steps: usize) {
        self.dropped += steps as f64 * DT;
        self.discard();
    }
    pub fn alpha(&self) -> f64 {
        (self.left / DT).clamp(0., 1.)
    }
    pub fn dropped(&self) -> f64 {
        self.dropped
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn fixed_clock_has_no_pause_debt_or_script_double_accumulation() -> Result<()> {
        let mut c = FixedClock::default();
        assert_eq!(c.realtime(DT / 2., false)?, 0);
        assert_eq!(c.realtime(DT / 2., false)?, 1);
        assert_eq!(c.realtime(20., true)?, 0);
        assert_eq!(c.realtime(DT, false)?, 0);
        assert_eq!(c.realtime(DT, false)?, 1);
        assert_eq!(c.realtime(0.05, false)?, 3);
        FixedClock::scripted(DT)?;
        assert!(FixedClock::scripted(0.02).is_err());
        assert_eq!(c.realtime(0., false)?, 0);
        assert!(c.dropped() >= 20.);
        assert!(c.realtime(f64::NAN, false).is_err());
        Ok(())
    }
}
