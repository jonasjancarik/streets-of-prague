//! Source pressB and Digit1..4. A seat owns the input until an inspection
//! decision has finished, even when the inspector can't be updated yet.
use crate::App;
use anyhow::{Context, Result};
use sop_core::{
    inspector::Phase,
    money::{PidState, TICKET, TICKETS, TicketKind},
};
use winit::keyboard::KeyCode;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Seat {
    Tram,
    Bus,
    Ferry,
    Funicular,
    Street,
}

const DIGITS: [KeyCode; 4] = [
    KeyCode::Digit1,
    KeyCode::Digit2,
    KeyCode::Digit3,
    KeyCode::Digit4,
];

/// money.ts validity, shared by purchase prompts and receipts. The
/// remaining time on an active ticket uses a different HUD threshold.
pub(super) fn validity(kind: TicketKind) -> (f64, &'static str) {
    if kind.minutes < 180. {
        (kind.minutes, "min")
    } else {
        ((kind.minutes / 60.).round(), "h")
    }
}

fn kind(key: KeyCode) -> Option<TicketKind> {
    if key == KeyCode::KeyB {
        return Some(TICKET);
    }
    DIGITS.iter().position(|k| *k == key).map(|i| TICKETS[i])
}

#[derive(Debug, PartialEq)]
enum Action {
    Buy(TicketKind),
    PayFine,
    Consume,
}

fn action(key: KeyCode, deciding: bool) -> Option<Action> {
    let ticket = kind(key)?;
    Some(match (deciding, key) {
        (true, KeyCode::KeyB) => Action::PayFine,
        (true, _) => Action::Consume,
        _ => Action::Buy(ticket),
    })
}

impl App {
    fn deciding_fine(&self) -> bool {
        self.police
            .inspector
            .as_ref()
            .is_some_and(|i| i.core.phase == Phase::Decide)
    }

    pub(super) fn seat_fare(&mut self, seat: Seat, key: KeyCode) -> Result<bool> {
        let ticket = match action(key, self.deciding_fine()) {
            None => return Ok(false),
            Some(Action::PayFine) => {
                self.inspector_pay()?;
                return Ok(true);
            }
            Some(Action::Consume) => return Ok(true),
            Some(Action::Buy(ticket)) => ticket,
        };
        let pid = match seat {
            Seat::Tram => {
                &mut self
                    .tram_service
                    .owner
                    .as_mut()
                    .context("missing tram fare owner")?
                    .pid
            }
            Seat::Bus => &mut self.bus_service.pid,
            Seat::Ferry => &mut self.ferries.pid,
            Seat::Funicular => &mut self.funicular.pid,
            Seat::Street => return Ok(false),
        };
        // Preserve native camera shortcuts outside each existing fare context.
        if !pid.on() && seat != Seat::Bus && !(seat == Seat::Tram && key == KeyCode::KeyB) {
            return Ok(false);
        }
        self.ticket_notice.buy(
            pid,
            &mut self.progress,
            ticket,
            self.pause_menu.status().language,
        );
        Ok(true)
    }

    pub(super) fn fare_visible(&self, seat: Seat, fine: bool) -> bool {
        if self.deciding_fine() != fine || self.city_continuation.is_some() {
            return false;
        }
        let state = match seat {
            Seat::Street => {
                return fine
                    && self
                        .police
                        .inspector
                        .as_ref()
                        .is_some_and(|i| i.core.place == sop_core::inspector::Where::Street);
            }
            Seat::Tram
                if self.tram_service.active()
                    && !self.tram_service.driving()
                    && self.tram_service.takeover.is_none()
                    && self.tram_service.takeover_requested.is_none() =>
            {
                self.tram_service.owner.as_ref().and_then(|o| o.pid.state)
            }
            Seat::Bus if self.bus_service.active() => self.bus_service.pid.state,
            Seat::Ferry if self.ferries.active() => self.ferries.pid.state,
            Seat::Funicular if self.funicular.active() => self.funicular.pid.state,
            _ => return false,
        };
        fine || state == Some(PidState::Grace)
    }
}

#[derive(Clone, Copy)]
pub(super) struct Card {
    pub revision: u64,
    pub seat: Seat,
    pub fine: bool,
    first: usize,
}

impl Card {
    pub fn published(
        renderer: &sop_render::Renderer,
        rows: &[String],
        seat: Seat,
        fine: bool,
    ) -> Option<Self> {
        Self::from_rows(renderer.hud_lines()?,rows,seat,fine,renderer.hud_layout()?.revision)
    }

    pub(super) fn from_rows(visible:&[String],rows:&[String],seat:Seat,fine:bool,revision:u64)->Option<Self>{
        if !visible.ends_with(rows) {
            return None;
        }
        let offset = match seat {
            Seat::Street if !fine => return None,
            Seat::Street => 1,
            Seat::Tram => 9,
            Seat::Bus => 10,
            Seat::Ferry | Seat::Funicular => 4,
        };
        let line = rows.get(offset)?;
        if !fine && !(line.starts_with("1 ") || line.starts_with("B ")) {
            return None;
        }
        Some(Self {
            revision,
            seat,
            fine,
            first: visible.len() - rows.len() + offset,
        })
    }

    #[cfg(windows)]
    pub(super) fn spoken(self,visible:&[String])->Option<[&str;3]>{
        let first=visible.get(self.first)?.as_str();
        let second=visible.get(self.first+1)?.as_str();
        let title=if self.seat==Seat::Street {visible.get(self.first.checked_sub(1)?)?.as_str()} else {""};
        // Only the final field is a countdown. A controller ticket prompt
        // places its entire countdown on a separate line.
        let actions=second.rsplit_once("   ").map_or("",|(label,_)|label);
        Some([title,first,actions])
    }

    // Only the rendered fare spans. Never interpret a stop name, countdown,
    // keyboard separator, unpaid notice or partly clipped price as a button.
    pub fn hit(self, row: usize, column: usize, line: &str, visible: usize) -> Option<KeyCode> {
        let index = row.checked_sub(self.first)?;
        if self.fine && index == 1 && self.seat != Seat::Street {
            let (label, _) = line.split_once("   ")?;
            let action = label.strip_prefix("E ").or_else(|| label.strip_prefix("X ")).unwrap_or(label);
            let end = label.chars().count();
            return (matches!(action, "get off and run" | "vystoupit a utéct")
                && column < end && end <= visible).then_some(KeyCode::KeyE);
        }
        if self.fine || line.starts_with("B ") {
            let label = if self.fine && self.seat != Seat::Street {
                line.split_once("  ")?.1
            } else {
                line
            };
            let price = label.strip_prefix("B ").unwrap_or(label);
            if self.fine && (!price.ends_with(" Kč)") ||
                !(price.starts_with("pay the fine (") || price.starts_with("zaplatit pokutu ("))) {
                return None;
            }
            let end = line.chars().count();
            let start = end - label.chars().count();
            return (index == 0 && end <= visible && (start..end).contains(&column))
                .then_some(KeyCode::KeyB);
        }
        if index > 1 {
            return None;
        }
        let mut start = 0;
        for (i, label) in line.split("   ").take(3).enumerate() {
            if i==2 {
                let end=start+label.chars().count();
                return (index==0 && end<=visible && (start..end).contains(&column)
                    && (label.starts_with("Buy a ticket (") || label.starts_with("Koupit jízdenku ("))
                    && label.ends_with(" Kč)")).then_some(KeyCode::KeyB);
            }
            let n = 2 * index + i;
            if label.as_bytes().first() != Some(&(b'1' + n as u8)) || !label.ends_with(" Kč") {
                return None;
            }
            let end = start + label.chars().count();
            if end <= visible && (start..end).contains(&column) {
                return Some(DIGITS[n]);
            }
            start = end + 3;
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::native_passenger_hud::PassengerHud;
    use sop_app::persistence::preferences::Lang;
    use sop_core::money::PidRide;

    #[test]
    fn inspection_owns_fare_digits_without_buying_or_switching_camera() {
        for (key, ticket) in DIGITS.into_iter().zip(TICKETS) {
            assert_eq!(action(key, false), Some(Action::Buy(ticket)));
            assert_eq!(action(key, true), Some(Action::Consume));
        }
        assert_eq!(action(KeyCode::KeyB, true), Some(Action::PayFine));
        assert_eq!(action(KeyCode::KeyB, false), Some(Action::Buy(TICKET)));
        assert_eq!(action(KeyCode::KeyE, true), None);
    }

    #[test]
    fn published_fares_use_glyph_columns_and_ignore_timer_gaps_and_clipping() {
        let mut rows = [String::new(), String::new()];
        let pid = PidRide {
            state: Some(PidState::Grace),
            left: 0.01,
        };
        for lang in [Lang::Cs, Lang::En] {
            for seat in [Seat::Bus, Seat::Tram, Seat::Ferry, Seat::Funicular] {
                let mut card = Card {
                    seat,
                    revision: 1,
                    fine: false,
                    first: 11,
                };
                let mut hud = PassengerHud {
                    lang,
                    pad: false,
                    touch: false,
                    decision: None,
                };
                hud.fare(&mut rows, &pid, true);
                for (i, line) in rows.iter().enumerate() {
                    let mut pos = 0;
                    for (n, label) in line.split("   ").take(2).enumerate() {
                        let end = pos + label.chars().count();
                        let selected = DIGITS[i * 2 + n];
                        assert_eq!(card.hit(11 + i, pos, line, end - 1), None);
                        for col in pos..end {
                            assert_eq!(card.hit(11 + i, col, line, end), Some(selected));
                        }
                        assert_eq!(kind(selected).unwrap().price, TICKETS[i * 2 + n].price);
                        assert_eq!(card.hit(11 + i, end, line, 80), None);
                        pos = end + 3;
                    }
                    assert_eq!(card.hit(11 + i, pos, line, 80), None);
                    assert_eq!(card.hit(10, 0, line, 80), None);
                }
                hud.touch=true;
                hud.fare(&mut rows,&pid,true);
                let label=rows[0].split("   ").nth(2).unwrap();
                let end=rows[0].chars().count();
                let start=end-label.chars().count();
                assert!(label.ends_with(&format!("({} Kč)",TICKET.price)));
                assert_eq!(card.hit(11,start-1,&rows[0],end),None);
                assert_eq!(card.hit(11,start,&rows[0],end-1),None);
                assert_eq!(card.hit(11,start,&rows[0],end),Some(KeyCode::KeyB));
                assert_eq!(card.hit(12,rows[1].chars().count()-1,&rows[1],80),None);
                hud.touch=false;
                hud.pad = true;
                hud.fare(&mut rows, &pid, true);
                assert_eq!(card.hit(11, 0, &rows[0], 80), Some(KeyCode::KeyB));
                assert_eq!(card.hit(12, 0, &rows[1], 80), None);
                assert_eq!(kind(KeyCode::KeyB).unwrap().price, 46.);
                hud.decision = Some(1.);
                card.fine = true;
                hud.fare(&mut rows, &pid, true);
                assert_eq!(card.hit(11, 0, &rows[0], 80), None);
                assert_eq!(
                    card.hit(11, rows[0].chars().count() - 1, &rows[0], 80),
                    Some(KeyCode::KeyB)
                );
                for (pad, touch) in [(true, false), (false, true), (false, false)] {
                    hud.pad = pad;
                    hud.touch = touch;
                    hud.fare(&mut rows, &pid, true);
                    let end = rows[1].split_once("   ").unwrap().0.chars().count();
                    for col in [0, end - 1] {
                        assert_eq!(card.hit(12, col, &rows[1], end), Some(KeyCode::KeyE));
                        assert_eq!(card.hit(12, col, &rows[1], end - 1), None);
                    }
                    assert_eq!(card.hit(12, end, &rows[1], 80), None);
                    assert_eq!(card.hit(12, end+3, &rows[1], 80), None);
                    assert_eq!(card.hit(13, 0, &rows[1], 80), None);
                }
                hud.pad = false;
                hud.touch = true;
                hud.fare(&mut rows, &pid, true);
                let label = rows[0].split_once("  ").unwrap().1;
                assert!(!label.starts_with("B "));
                assert!(!rows[1].starts_with("E ") && rows[1].ends_with("1 s"));
                let end = rows[0].chars().count();
                let start = end - label.chars().count();
                assert_eq!(card.hit(11, start - 1, &rows[0], end), None);
                assert_eq!(card.hit(11, start, &rows[0], end - 1), None);
                assert_eq!(card.hit(11, start, &rows[0], end), Some(KeyCode::KeyB));
            }
        }
        let card = Card {
            seat: Seat::Street,
            revision: 7,
            fine: true,
            first: 1,
        };
        assert_eq!(
            card.hit(1, 2, "B pay the fine (1,200 Kč)", 80),
            Some(KeyCode::KeyB)
        );
        assert_eq!(card.hit(1, 2, "B pay the fine (1,200 Kč)", 10), None);
        assert_eq!(card.hit(1, 0, "zaplatit pokutu (1 200 Kč)", 80), Some(KeyCode::KeyB));
        assert_eq!(card.hit(1, 0, "Walk away to run", 80), None);
        assert_eq!(card.hit(2, 0, "get off and run   2 s", 80), None);
        assert!(kind(KeyCode::KeyE).is_none());
    }
}
