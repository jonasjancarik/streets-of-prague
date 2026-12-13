//! main.ts buyTicket/showBanner for surface PID rides. The existing ride owns
//! eligibility and the wallet remains the sole payment and expiry authority.
use sop_app::{persistence::{live::TicketCapture, preferences::Lang}, progress::Progress};
use sop_core::money::{PidRide, PidState, TicketKind};

#[derive(Default)]
pub(crate) struct TicketNotice {
    text: String,
    left: f64,
}

impl TicketNotice {
    pub fn buy(&mut self, pid: &mut PidRide, progress: &mut Progress, kind: TicketKind, lang: Lang) {
        if !matches!(pid.state, Some(PidState::Grace | PidState::Dodging)) {
            return;
        }
        let price = kind.price;
        self.text = if pid.buy(&mut progress.wallet, progress.clock.t, kind) {
            progress.ticket_capture = TicketCapture::Purchased;
            let validity = if kind.minutes < 180. {
                format!("{} min", kind.minutes)
            } else {
                format!("{} h", (kind.minutes / 60.).round())
            };
            if lang == Lang::Cs {
                format!("Jízdenka na {validity}: {price} Kč")
            } else {
                format!("Ticket for {validity}: {price} Kč")
            }
        } else if lang == Lang::Cs {
            format!("Nemáš dost peněz na jízdenku ({price} Kč)")
        } else {
            format!("Not enough money for a ticket ({price} Kč)")
        };
        self.left = 2.6;
    }

    pub fn advance(&mut self, real_dt: f64) {
        self.left = (self.left - real_dt).max(0.);
    }

    pub fn message(&self) -> Option<&str> {
        (self.left > 0.).then_some(&self.text)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use sop_core::{clock::PragueTime, money::TICKETS};

    fn progress() -> Progress {
        Progress::new(PragueTime { day: 1, seconds: 36000. }, 100.).unwrap()
    }

    #[test]
    fn one_debit_and_notice_per_eligible_ride() {
        for (ticket, label) in TICKETS.into_iter().zip(["30 min", "90 min", "24 h", "72 h"]) {
            for (lang, prefix) in [(Lang::Cs, "Jízdenka na"), (Lang::En, "Ticket for")] {
                let mut p = progress();
                let mut pid = PidRide::default();
                let mut notice = TicketNotice::default();
                let start = p.wallet.balance;
                pid.board(&mut p.wallet, p.clock.t);
                notice.buy(&mut pid, &mut p, ticket, lang);
                let expected = format!("{prefix} {label}: {} Kč", ticket.price);
                assert_eq!(notice.message(), Some(expected.as_str()));
                assert!(matches!(p.ticket_capture, TicketCapture::Purchased));
                notice.advance(2.);
                notice.buy(&mut pid, &mut p, TICKETS[0], Lang::En);
                assert_eq!(p.wallet.balance, start - ticket.price);
                let held = p.wallet.held().unwrap();
                assert_eq!((held.from, held.minutes), (p.clock.t, ticket.minutes));
                notice.advance(0.);
                assert_eq!(notice.message(), Some(expected.as_str()));
                notice.advance(0.61);
                assert_eq!(notice.message(), None);
            }
        }
    }

    #[test]
    fn rejection_keeps_the_ride_and_save_state() {
        for (lang, message) in [
            (Lang::Cs, "Nemáš dost peněz na jízdenku (46 Kč)"),
            (Lang::En, "Not enough money for a ticket (46 Kč)"),
        ] {
            let mut p = progress();
            p.wallet.balance = 45.;
            p.ticket_capture = TicketCapture::Expired;
            let mut pid = PidRide::default();
            let mut notice = TicketNotice::default();
            for state in [None, Some(PidState::Checked), Some(PidState::Ticket)] {
                pid.state = state;
                notice.buy(&mut pid, &mut p, TICKETS[1], lang);
                assert_eq!(notice.message(), None);
            }
            pid.state = Some(PidState::Dodging);
            notice.buy(&mut pid, &mut p, TICKETS[1], lang);
            assert_eq!(notice.message(), Some(message));
            assert_eq!(pid.state, Some(PidState::Dodging));
            assert_eq!(p.wallet.balance, 45.);
            assert!(p.wallet.held().is_none());
            assert!(matches!(p.ticket_capture, TicketCapture::Expired));
            notice.buy(&mut pid, &mut p, TICKETS[0], lang);
            assert_eq!(p.wallet.balance, 9.);
            assert!(matches!(p.ticket_capture, TicketCapture::Purchased));
        }
    }
}
