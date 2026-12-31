//! The tram card is opt-in. The normal place, view and saved-game card stay
//! available on Back. No game or save is touched by browsing departures.
use super::{Departure, Item, Lang, Notice, Phase, Saved, Screen, cycle};
use sop_core::trams::line9::{Direction, Unavailable};

/// Selected in-game workings in the daytime service window. The city owns
/// the actual weekday, frequency check, conditions and population.
pub(super) const TIMES: [u16; 9] = [320, 395, 485, 630, 785, 990, 1095, 1215, 1350];

#[derive(Default)]
pub(super) struct Roster {
    pub(super) offered: bool,
    pub(super) departure: Option<Departure>,
    return_to_save: bool,
    error: Option<Unavailable>,
}

pub(super) fn clock(minute: u16) -> String {
    format!("{:02}:{:02}", minute / 60, minute % 60)
}

impl Screen {
    pub fn offer_line9(&mut self) {
        self.roster.offered = true;
        self.touch();
    }
    pub fn departure(&self) -> Option<Departure> {
        self.roster.departure
    }

    /// Also used by the results card to select another working. If the
    /// asynchronous slot read is pending, Go remains disabled as usual.
    pub fn open_line9(&mut self, departure: Option<Departure>) {
        if !self.roster.offered {
            return;
        }
        self.roster.return_to_save = self.resuming;
        self.roster.departure = Some(departure.unwrap_or(Departure {
            direction: Direction::ToSpojovaci,
            minute: TIMES[2],
        }));
        self.roster.error = None;
        self.resuming = false;
        self.notice = Notice::None;
        self.selected = 1;
        self.highlighted = None;
        self.expanded = None;
        self.touch();
    }
    pub(super) fn close_line9(&mut self) {
        self.resuming = self.roster.return_to_save && matches!(self.saved, Saved::Found(_));
        self.roster.departure = None;
        self.roster.error = None;
        self.selected = 0;
        self.expanded = None;
        self.touch();
    }
    pub fn departure_unavailable(&mut self, error: Unavailable) {
        if self.departure().is_none() {
            return;
        }
        self.phase = Phase::Choosing;
        self.roster.error = Some(error);
        self.selected = 2;
        self.expanded = None;
        self.touch();
    }
    pub(super) fn saved_during_selection(&mut self, found: bool) -> bool {
        if self.departure().is_some() {
            self.roster.return_to_save = found;
            true
        } else {
            false
        }
    }
    pub(super) fn change_service(&mut self, item: Item, step: i8, chip: Option<usize>) {
        let Some(d) = &mut self.roster.departure else {
            return;
        };
        match item {
            Item::Direction => {
                d.direction = match chip {
                    Some(0) => Direction::ToSpojovaci,
                    Some(_) => Direction::ToRepy,
                    None => d.direction.reverse(),
                }
            }
            Item::Departure => {
                let at = TIMES.iter().position(|m| *m == d.minute);
                d.minute = TIMES[chip.unwrap_or_else(|| cycle(at, step, TIMES.len()))];
            }
            _ => return,
        }
        self.roster.error = None;
        self.touch();
    }
    pub(super) fn line9_card(&self, d: Departure) -> [String; 3] {
        let dir = d.direction;
        let (start, end) = dir.platforms();
        let cs = self.lang == Lang::Cs;
        let label = if cs { "Linka 9" } else { "Line 9" };
        let stops = if cs { "zastavení" } else { "stops" };
        let mut info = format!(
            "{} {}  -  {} {}",
            dir.origin(),
            start,
            dir.destination(),
            end
        );
        if self.phase == Phase::Starting {
            info = format!(
                "{}  -  {}",
                clock(d.minute),
                clock((d.minute + dir.minutes()) % 1440)
            );
        }
        [
            format!("{label}   15T    38 {stops}    {} min", dir.minutes()),
            info,
            match (cs, self.roster.error) {
                (true, Some(Unavailable::Diagram)) => {
                    "Trasa nesedí s jízdním řádem. Zpět přes Esc."
                }
                (false, Some(Unavailable::Diagram)) => {
                    "Route does not match the timetable. Esc back."
                }
                (true, Some(Unavailable::NoService)) => "Vůz není k dispozici. Zvol jiný odjezd.",
                (false, Some(Unavailable::NoService)) => {
                    "No car available. Choose another departure."
                }
                (true, None) => "Obsluž zastávky a na konečné předej vůz.",
                (false, None) => "Serve every stop and hand over at the terminus.",
            }
            .to_owned(),
        ]
    }
}
