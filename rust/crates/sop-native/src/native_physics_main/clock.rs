//! R1-only fixed-step admission. This is wall-time scheduling, not a second game
//! clock. Paused/hidden/unready debt is discarded, never played back later.
use anyhow::{Result, ensure};
pub const DT: f64 = 1. / 60.;
/// Scheduling remainder only. Game/Scene still advance together once per DT;
/// Wallet and other real-frame consumers keep the Source real_dt unchanged.
#[derive(Default)]
pub struct TransitClock { left:f64 }
impl TransitClock {
    pub fn discard(&mut self){self.left=0.;}
    pub fn remainder(&self)->f64{self.left}
    /// Keep the continuous dt * run for Weather.update independently of the
    /// integer Rapier tick count. A slow-motion frame may have no body tick.
    pub fn admit(&mut self, source: sop_core::trams::WorldSteps, crash_scale: f64)
        -> Result<(sop_core::trams::WorldSteps, f64)> {
        let steps = self.steps(source, crash_scale)?;
        let weather_dt = if source.count == 0 { 0. } else {
            source.real_dt * (source.scale * crash_scale)
        };
        Ok((steps, weather_dt))
    }
    pub fn steps(&mut self,source:sop_core::trams::WorldSteps,crash_scale:f64)->Result<sop_core::trams::WorldSteps>{
        if source.count==0{self.discard();return Ok(source);}
        FixedClock::scripted(source.real_dt)?;
        ensure!(source.dt.is_finite()&&source.dt>0.&&source.count<=12&&(1. ..=12.).contains(&source.scale),"R2 transit Source frame bounds");
        ensure!((0.3..=1.).contains(&crash_scale),"Source crash clock scale");
        let total=self.left+source.dt*source.count as f64*crash_scale;
        let count=((total+1e-12)/DT).floor() as usize;
        ensure!(count<=12,"R2 transit fixed substep bound");
        self.left=(total-count as f64*DT).max(0.);
        ensure!(self.left<DT,"R2 transit fractional scheduling remainder");
        Ok(sop_core::trams::WorldSteps{count,dt:if count>0{DT}else{0.},..source})
    }
}
#[derive(Default, PartialEq)]
enum ClockState {
    #[default]
    Running,
    Waiting,
    Paused,
}
#[derive(Default)]
pub struct FixedClock {
    left: f64,
    dropped: f64,
    state: ClockState,
    pace_fifo: bool,
}
impl FixedClock {
    pub fn pace_fifo(&mut self, enabled: bool) {
        self.pace_fifo = enabled;
    }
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
        if std::mem::take(&mut self.state) == ClockState::Paused {
            self.dropped += elapsed;
            return Ok(0);
        }
        self.dropped += elapsed - elapsed.min(0.15);
        self.left += elapsed.min(0.15);
        let mut steps = (self.left / DT).floor() as usize;
        // At a refresh near 60 Hz a late wake can cross the second tick
        // boundary and the next early wake misses its first tick. Keep
        // the extra credit through that short wobble. A real slow frame
        // still catches up. Never borrow time or exceed the nine-tick cap.
        if self.pace_fifo && steps == 2 && (elapsed - DT).abs() <= DT * 0.4
            && self.left < 2.25 * DT
        {
            steps = 1;
        }
        // One deferred tick can remain across a long frame or mode switch.
        ensure!(
            steps <= 10 && self.dropped.is_finite(),
            "R1 fixed-step scheduler bounds"
        );
        steps = steps.min(9);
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
        self.state = ClockState::Paused;
    }
    // Live data waits invalidate interpolation, but they do not change the
    // time origin. Keep only the paid fraction. Never replay a whole tick.
    pub fn wait_for_data(&mut self, elapsed: f64) -> Result<()> {
        ensure!(elapsed.is_finite() && elapsed >= 0., "invalid live wait");
        self.dropped += elapsed;
        self.discard_planned(0);
        Ok(())
    }
    pub fn discard_planned(&mut self, steps: usize) {
        let fraction = self.left % DT;
        self.dropped += steps as f64 * DT + (self.left - fraction);
        self.left = fraction;
        self.state = ClockState::Waiting;
    }
    /// A hold invalidates the picture pair even when the fractional time
    /// happens to be zero. Do not infer this from a profiling sample.
    pub fn motion_remainder(&self) -> Option<f64> {
        (self.state == ClockState::Running).then_some(self.left)
    }
    pub fn remainder_s(&self) -> f64 {
        self.left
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
    fn live_wait_keeps_phase_and_never_charges_the_first_healthy_frame() -> Result<()> {
        let mut clock = FixedClock::default();
        clock.pace_fifo(true);
        assert_eq!(clock.realtime(DT + 0.003, false)?, 1);
        clock.discard_planned(0); // that tick is retained, not dropped
        for elapsed in [DT, 1., DT] {
            clock.wait_for_data(elapsed)?;
            assert_eq!(clock.motion_remainder(), None);
        }
        assert_eq!(clock.realtime(DT - 0.001, false)?, 1);
        assert!((clock.remainder_s() - 0.002).abs() < 1e-10);
        assert!((clock.dropped() - 1. - 2. * DT).abs() < 1e-10);
        assert!(clock.wait_for_data(f64::NAN).is_err());
        Ok(())
    }
    #[test]
    fn denied_batch_never_replays_whole_deferred_ticks() -> Result<()> {
        let mut c = FixedClock::default();
        c.pace_fifo(true);
        assert_eq!(c.realtime(DT - 0.001, false)?, 0);
        assert_eq!(c.realtime(DT + 0.002, false)?, 1);
        c.discard_planned(1);
        assert_eq!(c.realtime(0., false)?, 0);
        assert!((c.dropped() - 2. * DT).abs() < 1e-10);
        assert_eq!(c.realtime(DT, false)?, 1);
        Ok(())
    }
    #[test]
    fn accepted_motion_excludes_waits_and_denied_steps() -> Result<()> {
        let mut clock = FixedClock::default();
        assert_eq!(clock.realtime(DT, false)?, 1);
        assert_eq!(clock.motion_remainder(), Some(0.));
        clock.discard_planned(1);
        assert_eq!(clock.motion_remainder(), None);
        assert_eq!(clock.realtime(1., true)?, 0);
        assert_eq!(clock.motion_remainder(), None);
        assert_eq!(clock.realtime(1., false)?, 0);
        assert_eq!(clock.motion_remainder(), Some(0.));
        assert_eq!(clock.realtime(DT / 2., false)?, 0);
        assert_eq!(clock.motion_remainder(), Some(DT / 2.));
        Ok(())
    }
    #[test]
    fn transit_scaling_keeps_one_fixed_world_and_unscaled_frame_consumers()->Result<()>{
        let mut clock=TransitClock::default();let mut expected=0.;let mut simulated=0.;
        for n in 0..200{let scale=if n%2==0{1.125}else{3.5};let source=sop_core::trams::WorldSteps::new(DT,scale,false)?;expected+=DT*scale;let fixed=clock.steps(source,1.)?;assert_eq!(fixed.real_dt,DT);assert_eq!(fixed.scale,scale);FixedClock::scripted(fixed.dt)?;simulated+=fixed.dt*fixed.count as f64;assert!((simulated+clock.remainder()-expected).abs()<1e-10);}
        let held=clock.steps(sop_core::trams::WorldSteps::new(DT,12.,true)?,1.)?;assert_eq!(held.count,0);assert_eq!(held.real_dt,0.);assert_eq!(clock.remainder(),0.);
        let next=clock.steps(sop_core::trams::WorldSteps::new(DT,1.,false)?,1.)?;assert_eq!(next.count,1);assert_eq!(next.dt,DT);Ok(())
    }
    #[test]
    fn weather_keeps_fractional_ride_and_crash_time_when_ticks_carry() -> Result<()> {
        use sop_core::trams::WorldSteps;
        let mut clock = TransitClock::default();
        let (slow, wet) = clock.admit(WorldSteps::new(DT, 1., false)?, 0.3)?;
        assert_eq!(slow.count, 0);
        assert_eq!(wet, DT * 0.3);
        assert_eq!(slow.real_dt, DT);
        let (ride, storm) = clock.admit(WorldSteps::new(DT, 3.75, false)?, 1.)?;
        assert_eq!(ride.count, 4);
        assert_eq!(storm, DT * 3.75);
        assert!((ride.dt * ride.count as f64 + clock.remainder() - wet - storm).abs() < 1e-12);
        let (paused, held) = clock.admit(WorldSteps::new(DT, 12., true)?, 1.)?;
        assert_eq!((paused.count, paused.real_dt, held), (0, 0., 0.));
        Ok(())
    }
    #[test]
    fn crash_clock_scales_only_simulation_credit()->Result<()>{
        let mut clock=TransitClock::default();
        let mut ticks=0;
        for _ in 0..600 {
            let step=clock.steps(sop_core::trams::WorldSteps::new(DT,1.,false)?,0.3)?;
            assert_eq!(step.real_dt,DT);
            if step.count>0{assert_eq!(step.dt,DT);}
            ticks+=step.count;
        }
        assert_eq!(ticks,180);
        assert!(clock.remainder()<1e-10);
        Ok(())
    }
    #[test]
    fn fifo_jitter_carries_paid_time_across_a_late_then_early_present() -> Result<()> {
        let mut c = FixedClock::default();
        c.pace_fifo(true);
        let mut elapsed = 0.;
        let mut ticks = 0;
        for i in 0..600 {
            let dt = DT + if i % 2 == 0 { -0.002 } else { 0.002 };
            let n = c.realtime(dt, false)?;
            assert_eq!(n, usize::from(i != 0));
            elapsed += dt;
            ticks += n;
            assert!(c.left >= 0. && c.left < 1.25 * DT);
            assert!((elapsed - c.left - ticks as f64 * DT).abs() < 1e-10);
        }
        assert_eq!(c.realtime(0.15, false)?, 9);
        assert_eq!(c.realtime(0.01, true)?, 0);
        assert_eq!(c.realtime(0.5, false)?, 0);
        assert_eq!(c.realtime(DT, false)?, 1);
        c.pace_fifo(false);
        assert_eq!(c.realtime(DT - 0.001, false)?, 0);
        assert_eq!(c.realtime(DT + 0.002, false)?, 2);
        Ok(())
    }
    #[test]
    fn fifo_slow_frames_and_high_refresh_keep_exact_credit() -> Result<()> {
        let mut c = FixedClock::default();
        c.pace_fifo(true);
        let mut elapsed = 0.;
        let mut ticks = 0;
        for input in [1. / 144., 1. / 120., 1. / 72., DT, 1. / 55., 1. / 50., 1. / 30., 0.11] {
            for _ in 0..300 {
                elapsed += input;
                ticks += c.realtime(input, false)?;
                assert!(c.left >= 0. && c.left < 1.25 * DT);
                assert!((elapsed - c.left - ticks as f64 * DT).abs() < 1e-9);
            }
        }
        Ok(())
    }
    #[test]
    fn fixed_clock_has_no_pause_debt_or_script_double_accumulation() -> Result<()> {
        let mut c = FixedClock::default();
        assert_eq!(c.realtime(DT / 2., false)?, 0);
        assert_eq!(c.realtime(DT / 2., false)?, 1);
        assert_eq!(c.realtime(20., true)?, 0);
        assert_eq!(c.realtime(DT, false)?, 0);
        assert_eq!(c.realtime(DT, false)?, 1);
        assert_eq!(c.realtime(0.05, false)?, 3);
        // main.ts MAX_FRAME, in native fixed 60 Hz ticks.
        assert_eq!(c.realtime(0.1, false)?, 6);
        assert_eq!(c.realtime(1., false)?, 9);
        FixedClock::scripted(DT)?;
        assert!(FixedClock::scripted(0.02).is_err());
        assert_eq!(c.realtime(0., false)?, 0);
        assert!(c.dropped() >= 20.);
        assert!(c.realtime(f64::NAN, false).is_err());
        Ok(())
    }
}
