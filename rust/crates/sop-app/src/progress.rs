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
    /// TileWorld.night is sampled on start and restore, not on every streamed tile.
    pub parking_night: bool,
    pub wallet: Wallet,
    pub health: Health,
    pub season_day: f64,
    pub weather: Weather,
    pub ticket_capture: TicketCapture,
}
impl Progress {
    pub fn new(now: PragueTime, season_day: f64) -> Result<Self> {
        Self::at_launch(now, season_day, ClockOptions::default(), Some(Kind::Clear), 11)
    }
    pub fn at_launch(
        now: PragueTime, season_day: f64, options: ClockOptions<'_>,
        asked: Option<Kind>, weather_seed: u32,
    ) -> Result<Self> {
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
        let mut clock = Clock::new(options, now);
        // Source accepts minutes up to 99. Only a Sunday overflow can
        // exceed the weekly interval expected by weather and timetables.
        if clock.t >= sop_core::clock::WEEK {
            clock.advance(0.);
        }
        let weather = Weather::new(
            asked, clock.t, Season::at(season_day).expect("validated source season"), weather_seed,
        )?;
        Ok(Self {
            clock,
            parking_night: options.night || clock.night(),
            wallet: Wallet::default(),
            health: Health::new(),
            season_day,
            weather,
            ticket_capture: TicketCapture::Unchanged,
        })
    }
    /// Observe the real wallet at a Source frame or interaction boundary.
    /// Record the transition once, even when no HUD is painted before save.
    pub fn observe_ticket(&mut self) -> bool {
        if self.wallet.held().is_none() {
            return false;
        }
        let valid = self.wallet.has_ticket(self.clock.t);
        if !valid {
            self.ticket_capture = TicketCapture::Expired;
        }
        valid
    }

    /// The caller has already admitted the seat. A stale imported ticket
    /// must be captured as expired even if PidRide starts grace immediately.
    pub fn board_pid(&mut self, pid: &mut sop_core::money::PidRide) -> bool {
        let valid = self.observe_ticket();
        pid.board(&mut self.wallet, self.clock.t);
        valid
    }

    pub fn finish_pid(&mut self, pid: &mut sop_core::money::PidRide, was: &mut bool) {
        let valid = self.observe_ticket();
        if *was && !valid {
            pid.board(&mut self.wallet, self.clock.t);
        }
        *was = valid;
    }

    /// Rendering a retained frame or taking a screenshot cannot mutate a
    /// save. The numeric HUD reader still applies Source's exact ticketLeft.
    pub fn hud(&self) -> HudSnapshot {
        hud::sample_hud(&mut self.wallet.clone(), &self.health, &self.clock)
    }
    pub fn snapshot(&self) -> serde_json::Value {
        serde_json::json!({"clock":self.clock.t,"money":self.wallet.balance,"health":self.health.value,"season":self.season_day,"weather":{"kind":self.weather.kind(),"fixed":self.weather.fixed,"conditions":self.weather.conditions()},"ticket":self.wallet.held().map(|t|serde_json::json!({"from":t.from,"minutes":t.minutes}))})
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use sop_core::money::{GRACE, HeldTicket, PidRide, PidState, TICKET};

    fn rider() -> Progress {
        let mut p = Progress::new(PragueTime { day: 6, seconds: 86399. }, 100.).unwrap();
        p.wallet.set_held(Some(HeldTicket { from: p.clock.t, minutes: 30. }));
        p
    }

    #[test]
    fn ticket_expiry_is_independent_of_draw_count_and_crosses_the_week() {
        for draws in [0, 1, 60] {
            let mut p = rider();
            let from = p.clock.t;
            p.clock.t = 1798.99;
            assert!(p.observe_ticket());
            p.clock.t = 1799.;
            for _ in 0..draws {
                assert!(p.hud().ticket.is_none());
            }
            assert_eq!(p.wallet.held().unwrap().from, from);
            assert!(matches!(p.ticket_capture, TicketCapture::Unchanged));
            assert!(!p.observe_ticket());
            assert!(p.wallet.held().is_none());
            assert!(matches!(p.ticket_capture, TicketCapture::Expired));
            p.ticket_capture = TicketCapture::Cleared;
            assert!(!p.observe_ticket());
            assert!(matches!(p.ticket_capture, TicketCapture::Cleared));
        }
    }

    #[test]
    fn stale_boarding_and_mid_ride_expiry_each_start_one_grace_window() {
        for already_riding in [false, true] {
            let mut p = rider();
            let mut pid = PidRide::default();
            let mut was = already_riding && p.board_pid(&mut pid);
            p.clock.t = 1799.;
            if !already_riding { was = p.board_pid(&mut pid); }
            p.finish_pid(&mut pid, &mut was);
            assert!(!was);
            assert!(matches!(p.ticket_capture, TicketCapture::Expired));
            assert_eq!(pid.state, Some(PidState::Grace));
            assert_eq!(pid.left, GRACE);
            pid.update(1.);
            p.finish_pid(&mut pid, &mut was);
            assert_eq!(pid.left, GRACE - 1.);
            p.wallet.balance = 200.;
            assert!(pid.buy(&mut p.wallet, p.clock.t, TICKET));
            p.ticket_capture = TicketCapture::Purchased;
            p.finish_pid(&mut pid, &mut was);
            assert!(was && matches!(p.ticket_capture, TicketCapture::Purchased));
        }
    }
}
