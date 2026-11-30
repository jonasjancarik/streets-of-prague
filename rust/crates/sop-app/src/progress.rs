//! Shared runtime owners for the source clock, wallet and health. Save documents
//! stay separate and authoritative for systems not yet represented here.
use crate::{
    hud::{self, HudSnapshot},
    persistence::live::TicketCapture,
};
use anyhow::{Result, ensure};
use sop_core::{
    clock::{Clock, ClockOptions, PragueTime},
    health::Health,
    money::Wallet,
    season::Season,
    weather::{Kind, Weather},
};
#[derive(Clone)]
pub struct Progress {
    pub clock: Clock,
    pub wallet: Wallet,
    pub health: Health,
    pub season_day: f64,
    pub weather: Weather,
    pub ticket_capture: TicketCapture,
}
impl Progress {
    pub fn new(now: PragueTime, season_day: f64) -> Result<Self> {
        ensure!(
            (0..7).contains(&now.day)
                && now.seconds.is_finite()
                && (0. ..86400.).contains(&now.seconds),
            "invalid Prague civil time"
        );
        ensure!(
            season_day.is_finite() && (1. ..=365.).contains(&season_day),
            "invalid source season day"
        );
        let clock = Clock::new(ClockOptions::default(), now);
        // Current native profile: actual source fixed-clear state. Other
        // presentation/ambient-randomness producers remain separately gated.
        let weather = Weather::new(
            Some(Kind::Clear),
            clock.t,
            Season::at(season_day).expect("validated source season"),
            11,
        )?;
        Ok(Self {
            clock,
            wallet: Wallet::default(),
            health: Health::new(),
            season_day,
            weather,
            ticket_capture: TicketCapture::Unchanged,
        })
    }
    pub fn hud(&mut self) -> HudSnapshot {
        let snapshot = hud::sample_hud(&mut self.wallet, &self.health, &self.clock);
        if snapshot.ticket_expired {
            self.ticket_capture = TicketCapture::Expired;
        }
        snapshot
    }
    pub fn snapshot(&self) -> serde_json::Value {
        serde_json::json!({"clock":self.clock.t,"money":self.wallet.balance,"health":self.health.value,"season":self.season_day,"weather":{"kind":self.weather.kind(),"fixed":self.weather.fixed,"conditions":self.weather.conditions()},"ticket":self.wallet.held().map(|t|serde_json::json!({"from":t.from,"minutes":t.minutes}))})
    }
}
