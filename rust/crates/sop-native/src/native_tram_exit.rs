//! Source main.ts getOff(true) -> fallOut. Read the actual cab speed and
//! middle-section angle before leaving. Apply only after landing is committed.
use anyhow::{Context as _, Result, ensure};
use sop_app::recovery::{
    Action, Capabilities, Context, HospitalTarget, RecoveryEffects, RecoveryState, TeleportOutcome,
};

pub(super) struct Fall {
    velocity: [f64; 2],
    points: f64,
}

impl Fall {
    pub(super) fn prepare(driver_exit: bool, speed: f64, heading: f64) -> Result<Option<Self>> {
        if !driver_exit {
            return Ok(None);
        }
        ensure!(speed.is_finite() && speed >= 0. && heading.is_finite(), "invalid tram exit motion");
        let vx = heading.cos() * speed;
        let vy = heading.sin() * speed;
        let speed = sop_core::interaction::distance(vx, vy);
        let points = speed * 1.2;
        ensure!(points.is_finite(), "invalid tram exit damage");
        Ok((speed >= 4.).then_some(Self { velocity: [vx * 0.6, vy * 0.6], points }))
    }

    fn knock(&self, game: &mut sop_core::play::Game) {
        game.walker.knock(self.velocity[0], self.velocity[1]);
    }

    pub(super) fn preflight(&self, app: &crate::App) -> Result<(Context, Capabilities)> {
        let context = Context {
            mission: app.missions.as_ref().is_some_and(|m| m.snapshot().state != sop_core::taxi_mission::State::Idle),
            inspector: app.police.inspector.is_some(),
            police: app.police.owner.is_some(),
            car: app.game.driving,
            arrest: app.police.active(),
            bus: app.bus_service.active(),
            boat: app.boats.active(),
            funicular: app.funicular.active(),
            ferry: app.ferries.active(),
            helicopter: None,
        };
        let caps = Capabilities { mission: true, inspector: true, police: true, ..Default::default() };
        ensure!(!app.player_air.active() && context.qualify(caps).is_ok(), "conflicting tram exit owner");
        Ok((context, caps))
    }

    pub(super) fn apply(self, app: &mut crate::App, (context,caps): (Context,Capabilities)) -> Result<()> {
        ensure!(!app.tram_service.active(), "tram must release rider before fall");
        self.knock(&mut app.game);
        let mut state = app.recovery.state;
        let result = state.hurt_owner(&mut Effects(app), |e| &mut e.0.progress.health, self.points, context, caps);
        app.recovery.state = state;
        result?;
        app.camera_shake = app.camera_shake.max(0.6);
        Ok(())
    }
}

struct Effects<'a>(&'a mut crate::App);
impl RecoveryEffects for Effects<'_> {
    type Error = anyhow::Error;
    fn random(&mut self) -> f64 {
        self.0.random.draw()
    }
    fn emit(&mut self, action: Action, _: RecoveryState) -> Result<()> {
        let app = &mut *self.0;
        match action {
            Action::MissionWasted { active: true } => {
                app.mission_action(crate::native_mission_host::Action::Interrupted(true))?;
            }
            Action::Knock { east, north } => app.game.walker.knock(east, north),
            Action::Down(t) => app.game.walker.down = t,
            Action::ResetInspector { active: true } => {
                app.police.inspector.as_mut().context("missing tram inspector")?.wasted();
            }
            Action::PoliceForgive { live: true } => {
                app.police.owner.as_mut().context("missing tram police")?.wanted.forgive();
            }
            Action::IncrementWasted => {
                app.recovery.wasted = app.recovery.wasted.checked_add(1).context("wasted count exhausted")?;
                app.police.wasted_seen = Some(app.recovery.wasted);
            }
            Action::TelemetryKilled => {
                app.recovery.killed_events = app.recovery.killed_events.checked_add(1).context("killed count exhausted")?;
            }
            // Inspector.wasted already cleared the debt. The native walker and
            // wasted banner are published from the committed game/recovery state.
            Action::MissionWasted { active: false } | Action::ClearBoat { active: false }
            | Action::ResetInspector { active: false } | Action::PoliceForgive { live: false }
            | Action::ClearInspectorOwed | Action::ShowWalker | Action::ShowWastedBanner => {}
            _ => anyhow::bail!("unexpected activity during tram exit: {action:?}"),
        }
        Ok(())
    }
    fn teleport(&mut self, _: HospitalTarget, _: RecoveryState) -> Result<TeleportOutcome> {
        anyhow::bail!("hospital transfer belongs to the later recovery tick")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn driver_only_uses_source_threshold_direction_and_knock() {
        for speed in [0.,0.2,3.9999999999999996] {
            assert!(Fall::prepare(true,speed,0.).unwrap().is_none());
        }
        assert!(Fall::prepare(false,19.,1.).unwrap().is_none());
        assert!(Fall::prepare(true,f64::INFINITY,0.).is_err());
        assert!(Fall::prepare(true,4.,f64::NAN).is_err());
        let mut game=sop_core::play::Game::default();
        for (speed,h,v) in [(4.,0.,[2.4,0.]),(10.,-std::f64::consts::FRAC_PI_2,[0.,-6.]),
            (19.,std::f64::consts::PI,[-11.4,0.])] {
            let fall=Fall::prepare(true,speed,h).unwrap().unwrap();
            assert!((fall.points-speed*1.2).abs()<1e-12);
            fall.knock(&mut game);
            assert_eq!(game.walker.down,2.2);
            assert!((game.walker.vx-v[0]).hypot(game.walker.vy-v[1])<1e-12);
        }
    }
}
