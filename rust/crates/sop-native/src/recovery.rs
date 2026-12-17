//! Health and hospital transitions. The isolated foreground path is also
//! exercised by the player fixtures. Live exits use native_foot_injury.
use anyhow::Result;
use sop_app::{
    progress::Progress,
    recovery::{
        Action, Capabilities, Context, HospitalTarget, RecoveryEffects, RecoveryState,
        TeleportOutcome,
    },
};
use sop_core::{driving::Controls, play::Game, player::Clip, random::SessionRandom};
use sop_world::MapIndex;

#[derive(Default)]
pub struct Recovery {
    /// Source testkit.unhurt. Session-only and never part of save data.
    pub unhurt: bool,
    pub state: RecoveryState,
    pub pending: Option<HospitalTarget>,
    pub wasted: u64,
    pub killed_events: u64,
}

enum Random<'a> {
    Session(&'a mut SessionRandom),
    Callback(&'a mut dyn FnMut() -> f64),
}
impl Random<'_> {
    fn draw(&mut self) -> f64 {
        match self {
            Self::Session(r) => r.draw(),
            Self::Callback(r) => r(),
        }
    }
}
struct Effects<'a> {
    game: &'a mut Game,
    random: Random<'a>,
    pending: &'a mut Option<HospitalTarget>,
    wasted: &'a mut u64,
    killed_events: &'a mut u64,
}
impl RecoveryEffects for Effects<'_> {
    type Error = &'static str;
    fn random(&mut self) -> f64 {
        self.random.draw()
    }
    fn emit(&mut self, action: Action, _: RecoveryState) -> Result<(), Self::Error> {
        match action {
            // Explicitly absent in this foreground-only host; these arms must
            // change when a live producer is admitted. No active handler stub.
            Action::MissionWasted { active: false }
            | Action::ClearBoat { active: false }
            | Action::ResetInspector { active: false }
            | Action::PoliceForgive { live: false }
            | Action::ClearInspectorOwed => {}
            Action::ShowWalker | Action::ShowWastedBanner => {}
            Action::Knock { east, north } => self.game.walker.knock(east, north),
            Action::Down(t) => self.game.walker.down = t,
            Action::PlayIdle => self.game.walker.animation.play(Clip::Idle, true, 0.15),
            Action::IncrementWasted => {
                *self.wasted = self.wasted.checked_add(1).expect("wasted count exhausted")
            }
            Action::TelemetryKilled => {
                *self.killed_events = self
                    .killed_events
                    .checked_add(1)
                    .expect("killed count exhausted")
            }
            _ => return Err("active recovery dependency has no native handler"),
        }
        Ok(())
    }
    fn teleport(
        &mut self,
        target: HospitalTarget,
        _: RecoveryState,
    ) -> Result<TeleportOutcome, Self::Error> {
        if self.pending.is_some() {
            return Err("hospital placement already pending");
        }
        *self.pending = Some(target);
        Ok(TeleportOutcome::Pending)
    }
}
struct LiveEffects<'a,F>{random:&'a mut dyn FnMut()->f64,emit:&'a mut F,wasted:&'a mut u64,killed:&'a mut u64}
impl<F> RecoveryEffects for LiveEffects<'_,F> where F:FnMut(Action,RecoveryState,&mut dyn FnMut()->f64)->Result<(),sop_core::network::NetworkError>{
 type Error=sop_core::network::NetworkError;
 fn random(&mut self)->f64{(self.random)()}
 fn emit(&mut self,action:Action,state:RecoveryState)->Result<(),Self::Error>{
  match action{Action::IncrementWasted=>*self.wasted=self.wasted.checked_add(1).ok_or(Self::Error::Limit("wasted counter"))?,Action::TelemetryKilled=>*self.killed=self.killed.checked_add(1).ok_or(Self::Error::Limit("killed counter"))?,_ => (self.emit)(action,state,self.random)?}Ok(())
 }
 fn teleport(&mut self,_:HospitalTarget,_:RecoveryState)->Result<TeleportOutcome,Self::Error>{Err(Self::Error::Invalid("injury callback cannot initiate recovery teleport"))}
}
impl Recovery {
    /// A fatal return reserves real seat and landing owners before effects.
    /// Use the same admission as apply_hit so immunity cannot reserve a return.
    pub(crate) fn fatal_hit(&self,health:&sop_core::health::Health,points:f64)->bool{
        sop_core::health::damage_allowed(self.unhurt,self.state.wasted_t)
            && points>0. && health.value>0. && health.value<=points
    }
    fn effects<'a>(&'a mut self, game: &'a mut Game, random: &'a mut SessionRandom) -> Effects<'a> {
        Effects {
            game,
            random: Random::Session(random),
            pending: &mut self.pending,
            wasted: &mut self.wasted,
            killed_events: &mut self.killed_events,
        }
    }
    #[allow(
        dead_code,
        reason = "Legacy atomic prefix wrapper; live arrest inserts its shared owner between phases"
    )]
    pub fn prefix(
        &mut self,
        game: &mut Game,
        progress: &mut Progress,
        random: &mut SessionRandom,
        index: &MapIndex,
        mut ctl: Controls,
        dt: f64,
    ) -> Result<Controls> {
        ctl = self.before_arrest(progress, ctl, dt);
        self.after_arrest(game, progress, random, index, ctl, dt)
    }
    pub fn before_arrest(
        &mut self,
        progress: &mut Progress,
        mut ctl: Controls,
        dt: f64,
    ) -> Controls {
        if self.state.before_arrest(&mut progress.clock, dt) {
            ctl.throttle = 0.;
            ctl.steer = 0.;
            ctl.aim = None;
            ctl.run = false;
            ctl.handbrake = true;
        }
        ctl
    }
    pub fn after_arrest(
        &mut self,
        game: &mut Game,
        progress: &mut Progress,
        random: &mut SessionRandom,
        index: &MapIndex,
        ctl: Controls,
        dt: f64,
    ) -> Result<Controls> {
        let position = if game.driving {
            [game.car.x, game.car.y]
        } else {
            [game.walker.x, game.walker.y]
        };
        let mut state = self.state;
        let outcome = state.after_arrest(
            &mut progress.health,
            &mut progress.clock,
            dt,
            position,
            index,
            &mut self.effects(game, random),
        );
        self.state = state;
        outcome.map_err(|e| anyhow::anyhow!("{e}"))?;
        Ok(ctl)
    }
    #[cfg(test)]
    pub fn landing(
        &mut self,
        game: &mut Game,
        progress: &mut Progress,
        random: &mut SessionRandom,
    ) -> Result<()> {
        let points = game.player_outcomes.hurt_points;
        if points <= 0. {
            return Ok(());
        }
        if game.driving {
            anyhow::bail!("landing injury cannot come from an occupied car");
        }
        self.hurt(game, progress, random, points)
    }
    #[cfg(test)]
    pub fn hurt(
        &mut self,
        game: &mut Game,
        progress: &mut Progress,
        random: &mut SessionRandom,
        points: f64,
    ) -> Result<()> {
        self.hurt_inner(game, progress, Random::Session(random), points)
    }
    pub fn hurt_with_random(
        &mut self,
        game: &mut Game,
        progress: &mut Progress,
        random: &mut dyn FnMut() -> f64,
        points: f64,
    ) -> Result<()> {
        self.hurt_inner(game, progress, Random::Callback(random), points)
    }
    fn hurt_inner<'a>(
        &'a mut self,
        game: &'a mut Game,
        progress: &mut Progress,
        random: Random<'a>,
        points: f64,
    ) -> Result<()> {
        anyhow::ensure!(points.is_finite() && points >= 0., "invalid native injury");
        let context = Context {
            mission: false,
            funicular: false,
            ferry: false,
            bus: false,
            boat: false,
            helicopter: None,
            car: false,
            inspector: false,
            police: false,
            arrest: false,
        };
        let mut state = self.state;
        let outcome = state.hurt(
            &mut progress.health,
            points,
            self.unhurt,
            context,
            Capabilities::default(),
            &mut Effects {
                game,
                random,
                pending: &mut self.pending,
                wasted: &mut self.wasted,
                killed_events: &mut self.killed_events,
            },
        );
        self.state = state;
        outcome.map_err(|e| anyhow::anyhow!("{e}"))?;
        Ok(())
    }
    /// Actual service callbacks run synchronously in Source order before the
    /// death knock consumes its two session draws. Callers must certify their
    /// chosen exit support before entering this mutating operation.
    #[allow(clippy::too_many_arguments,reason="Actual Health, source stream and live activity capabilities stay explicit")]
    pub(crate) fn hurt_live(
        &mut self,
        health: &mut sop_core::health::Health,
        points: f64,
        context: Context,
        capabilities: Capabilities,
        random: &mut dyn FnMut() -> f64,
        emit: &mut impl FnMut(
            Action,
            RecoveryState,
            &mut dyn FnMut() -> f64,
        ) -> Result<(), sop_core::network::NetworkError>,
    ) -> Result<(), sop_core::network::NetworkError> {
        let mut state = self.state;
        let result = state.hurt(
            health,
            points,
            self.unhurt,
            context,
            capabilities,
            &mut LiveEffects {
                random,
                emit,
                wasted: &mut self.wasted,
                killed: &mut self.killed_events,
            },
        );
        self.state = state;
        result.map(|_| ()).map_err(|error| match error {
            sop_app::recovery::RecoveryError::Effect(error) => error,
            _ => sop_core::network::NetworkError::Invalid("actual live recovery dependency"),
        })
    }
    pub fn status(&self, random: &SessionRandom) -> serde_json::Value {
        serde_json::json!({"unhurt":self.unhurt,"frozen":self.state.frozen,"wasted_in":self.state.wasted_t,"wasted":self.wasted,"killed_events":self.killed_events,"random_draws":random.draws(),"hospital":self.pending.map(|h|serde_json::json!({"id":h.id,"name":h.name,"target":h.local}))})
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn developer_health_guard_skips_fatal_return_and_effect_draws(){
        let mut r=Recovery::default();
        let mut hp=sop_core::health::Health::new();
        assert!(r.fatal_hit(&hp,100.));
        r.unhurt=true;
        assert!(!r.fatal_hit(&hp,100.));
        let ctx=Context{mission:false,funicular:false,ferry:false,bus:false,boat:false,
            helicopter:None,car:true,inspector:false,police:false,arrest:false};
        r.hurt_live(&mut hp,100.,ctx,Capabilities::default(),
            &mut ||panic!("immune hit drew randomness"),
            &mut |_,_,_|panic!("immune hit emitted recovery effects")).unwrap();
        assert_eq!((hp.value,r.wasted),(100.,0));
        r.unhurt=false;
        r.state.wasted_t=0.1;
        assert!(!r.fatal_hit(&hp,100.));
    }
    #[test]
    fn actual_source_session_stream_and_host_health_effects_match() {
        let data: serde_json::Value =
            serde_json::from_slice(include_bytes!("../../../tests/fixtures/recovery.json"))
                .unwrap();
        let mut random = SessionRandom::default();
        for expected in data["sessionDraws"].as_array().unwrap() {
            assert_eq!(random.draw(), expected.as_f64().unwrap());
        }
        for case in data["cases"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|c| c["name"].as_str().unwrap().starts_with("native-host-"))
        {
            let input = &case["input"];
            let index=MapIndex::decode(&serde_json::to_vec(&serde_json::json!({"format":2,"area":input["frame"]["area"],"built":"source","size":[1000,1000],"origin":[500,500],"tile":250,"cols":4,"rows":4,"tiles":[[0,0,0]],"terrain":{"n":2,"step":250},"bbox_wgs84":input["frame"]["bbox_wgs84"]})).unwrap()).unwrap();
            let mut game = Game::default();
            game.walker.x = 0.;
            game.walker.y = 0.;
            let mut progress = Progress::new(
                sop_core::clock::PragueTime {
                    day: 0,
                    seconds: 0.,
                },
                1.,
            )
            .unwrap();
            progress.clock.t = input["clock"].as_f64().unwrap();
            let mut random = SessionRandom::default();
            let mut recovery = Recovery::default();
            for step in case["steps"].as_array().unwrap() {
                let op = &step["op"];
                if op["op"] == "hurt" {
                    game.player_outcomes.hurt_points = op["value"].as_f64().unwrap();
                    recovery
                        .landing(&mut game, &mut progress, &mut random)
                        .unwrap();
                } else {
                    let controls = Controls {
                        throttle: 1.,
                        steer: 1.,
                        run: true,
                        jump: true,
                        ..Default::default()
                    };
                    let ctl = recovery
                        .prefix(
                            &mut game,
                            &mut progress,
                            &mut random,
                            &index,
                            controls,
                            op["value"].as_f64().unwrap(),
                        )
                        .unwrap();
                    assert_eq!(ctl.handbrake, step["freeze"].as_bool().unwrap());
                    if ctl.handbrake {
                        assert_eq!(ctl.throttle, 0.);
                        assert_eq!(ctl.steer, 0.);
                        assert!(!ctl.run);
                        assert!(ctl.jump);
                    }
                }
                for (actual, expected) in [
                    (progress.health.value, &step["health"]["value"]),
                    (progress.health.quiet, &step["health"]["quiet"]),
                    (progress.health.flash, &step["health"]["flash"]),
                    (progress.clock.t, &step["clock"]),
                    (recovery.state.frozen, &step["frozen"]),
                    (recovery.state.wasted_t, &step["wasted_t"]),
                ] {
                    assert!(
                        (actual - expected.as_f64().unwrap()).abs() < 1e-7,
                        "{} {op}: {actual} != {expected}",
                        case["name"]
                    );
                }
                assert_eq!(random.draws(), step["used"].as_u64().unwrap());
                for action in step["actions"].as_array().unwrap() {
                    match action["action"].as_str().unwrap() {
                        "knock" => {
                            assert_eq!(game.walker.vx, action["east"].as_f64().unwrap());
                            assert_eq!(game.walker.vy, action["north"].as_f64().unwrap());
                            assert_eq!(game.walker.animation.name, Clip::Fall);
                        }
                        "down" => assert_eq!(game.walker.down, action["value"].as_f64().unwrap()),
                        "play_idle" => assert_eq!(game.walker.animation.name, Clip::Idle),
                        "teleport" => {
                            let target = recovery.pending.unwrap();
                            for (i, &actual) in target.local.iter().enumerate() {
                                assert!(
                                    (actual - action["target"][i].as_f64().unwrap()).abs() < 1e-5
                                );
                            }
                        }
                        _ => {}
                    }
                }
            }
            assert_eq!(
                recovery.wasted,
                if case["name"] == "native-host-nonlethal" {
                    0
                } else {
                    1
                }
            );
            assert_eq!(recovery.killed_events, recovery.wasted);
        }
    }
}
