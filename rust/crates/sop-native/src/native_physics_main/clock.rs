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
        self.dropped += elapsed - elapsed.min(0.15);
        self.left += elapsed.min(0.15);
        let steps = (self.left / DT).floor() as usize;
        ensure!(
            steps <= 9 && self.dropped.is_finite(),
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
