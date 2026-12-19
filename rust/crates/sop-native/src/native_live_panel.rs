//! Changes in the localized, published picture. Only inspect marker columns
//! in authored control rows. Free text (queries, imports, names) is content.
use crate::{
    native_fares::{Card, Seat},
    native_metro_trip::Phase,
    native_pointer::Panel,
};

#[path = "native_control_text.rs"]
mod control_text;
pub(super) use control_text::{control, describe};

/// Only use complete submitted controls. Never read a preceding job as a stop.
#[derive(Clone, Copy)]
pub(super) struct Ride {
    first: usize,
    kind: Owner,
}
impl Ride {
    fn picture(visible: &[String], rows: &[String], kind: Owner) -> Option<Self> {
        visible.ends_with(rows).then(|| Self {
            first: visible.len() - rows.len(),
            kind,
        })
    }
    pub fn platform(visible: &[String], rows: &[String], seat: Seat) -> Option<Self> {
        if !matches!(rows.len(), 4 | 12) || !matches!(seat, Seat::Tram | Seat::Bus) {
            return None;
        }
        Self::picture(visible, rows, Owner::Platform(seat, rows.len()))
    }
    pub fn published(
        visible: &[String],
        rows: &[String],
        seat: Seat,
        driver: bool,
    ) -> Option<Self> {
        match seat {
            Seat::Tram | Seat::Bus if rows.len() >= 12 => {}
            Seat::Ferry | Seat::Funicular if !driver && rows.len() == 12 => {}
            _ => return None,
        }
        Self::picture(visible, rows, Owner::Ride(seat, driver))
    }
    pub fn vehicle(visible: &[String], rows: &[String], flight: bool) -> Option<Self> {
        if rows.len() != 4 && !(flight && rows.len() == 5) {
            return None;
        }
        Self::picture(
            visible,
            rows,
            if flight { Owner::Aircraft } else { Owner::Boat },
        )
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Owner {
    Panel(Panel, bool),
    StartChoices,
    Dispatch,
    Metro(Phase),
    Fare(Seat, bool),
    Ride(Seat, bool),
    Platform(Seat, usize),
    Aircraft,
    Boat,
    Map(bool),
    Photo,
}

#[derive(Default)]
pub(super) struct Reader {
    owner: Option<Owner>,
    previous: Vec<String>,
    message: String,
    spoken: String,
}

impl Reader {
    pub fn reset(&mut self) {
        self.owner = None;
    }
    pub fn update(&mut self, panel: Panel, dialog: bool, rows: &[String]) -> Option<&str> {
        if panel == Panel::Taxi && !dialog && let [title, status] = rows && !title.contains(" KM/H   ") {
            let mut fields = title.split("   ");
            // TAXI, wallet, firm, running range/bearing, optional cancel.
            // Suppress movement and changing ETA. Keep proximity actions,
            // localized wait controls and terminal messages intact.
            let firm = fields.nth(2).unwrap_or("");
            let cancel = fields.nth(1).unwrap_or("");
            let (cue, keys) = status.split_once("   ").unwrap_or((status, ""));
            let cue = cue.split_once("  ").map_or(cue, |(label, _)| label);
            return self.read(Owner::Dispatch, &[], &[firm, cue, keys, cancel]);
        }
        if !dialog && matches!(panel, Panel::Audio | Panel::Camera) {
            self.spoken.clear();
            if let Some(value) = control(panel, rows) {
                describe(panel, rows, value, &mut self.spoken);
            }
        }
        self.read(Owner::Panel(panel, dialog), rows, &[])
    }

    pub fn start_choices(&mut self, rows:&[String], choices:std::ops::Range<usize>)->Option<&str>{
        if rows.len()!=sop_app::start::ROWS || choices.is_empty() || choices.len()>3
            || choices.start<7 || choices.end>rows.len()-3 {return None;}
        // The title, Continue card or storage warning and the link
        // result remain visible even while a row of choices is expanded.
        let mut lines = [""; 14];
        for (dst,s) in lines[..6].iter_mut().zip(&rows[..6]) { *dst=s; }
        lines[6]=&rows[choices.start-1];
        for (dst,s) in lines[7..10].iter_mut().zip(&rows[choices.clone()]){*dst=s;}
        lines[10]=rows[6..rows.len()-3].iter().enumerate()
            .find_map(|(i,s)|if !choices.contains(&(i+6)) && i+7!=choices.start {
                s.strip_prefix(" - ")
            } else {None}).unwrap_or("");
        for (dst,s) in lines[11..].iter_mut().zip(&rows[rows.len()-3..]){*dst=s;}
        self.read(Owner::StartChoices,&[],&lines)
    }

    pub fn photo(&mut self, rows: &[String]) -> Option<&str> {
        let [title, _, _, _, _, _, keys, notice] = rows else {
            self.reset();
            return None;
        };
        let Some(i) = (1..=5).find(|&i| rows[i].starts_with("> ")) else {
            self.reset();
            return None;
        };
        let row = &rows[i];
        let end = if i < 4 {
            row.char_indices()
                .nth(crate::native_photo::track_start(i))
                .map_or(row.len(), |(n, _)| n)
        } else {
            row.len()
        };
        self.read(Owner::Photo, &[], &[title, &row[2..end], keys, notice])
    }

    pub fn map(&mut self, start: bool, rows: &[String], centre: &str) -> Option<&str> {
        let expected = if start { 7 } else { 6 };
        if rows.len() != 8 {
            self.reset();
            return None;
        }
        let row = |i: usize| rows[i].as_str();
        self.read(
            Owner::Map(start),
            &[],
            &[
                row(0),
                row(1),
                row(2),
                row(3),
                centre,
                row(expected - 2),
                row(expected - 1),
            ],
        )
    }

    pub fn metro(&mut self, phase: Phase, rows: &[String], first: usize) -> Option<&str> {
        let row = |i: usize| rows.get(i).map_or("", String::as_str);
        let riding = matches!(phase, Phase::Ride | Phase::Arriving);
        let start = first + 1 + usize::from(riding);
        let footer = rows.len().checked_sub(2)?;
        let focus = rows
            .get(start..footer)?
            .iter()
            .find_map(|r| r.strip_prefix("> "))
            .unwrap_or("");
        let mut lines = [""; 9];
        // Notes, rejected fares and streaming holds all precede the choices.
        for (i, line) in rows.get(..first)?.iter().enumerate() {
            lines[i] = line;
        }
        lines[4] = if riding {
            row(first)
                .rsplit_once("   ")
                .map_or(row(first), |(name, _)| name)
        } else {
            row(first)
        };
        lines[5] = focus;
        if riding && row(first + 1) != row(footer) {
            lines[6] = row(first + 1);
        }
        lines[7] = row(footer);
        lines[8] = row(footer + 1);
        self.read(Owner::Metro(phase), &[], &lines)
    }

    pub fn ride(&mut self, ride: Ride, visible: &[String], card: Option<Card>) -> Option<&str> {
        let Ride { first, kind } = ride;
        if let Owner::Platform(seat, _) = kind {
            let rows = visible.get(first..)?;
            if !matches!(rows.len(), 4 | 12) {
                return None;
            }
            let mut lines = [""; 12];
            for (slot, row) in lines.iter_mut().zip(rows) {
                *slot = row;
            }
            let action = if seat == Seat::Bus { 1 } else { 2 };
            // A wait multiplier changes every few frames. Only remove that
            // suffix from the action slot, never a station or destination.
            if let Some((label, _)) = lines[action].split_once(" · ")
                && matches!(
                    label,
                    "WAITING FOR A BUS"
                        | "WAITING FOR A TRAM"
                        | "ČEKÁNÍ NA AUTOBUS"
                        | "ČEKÁNÍ NA TRAMVAJ"
                )
            {
                lines[action] = label;
            }
            return self.read(Owner::Platform(seat, rows.len()), &[], &lines[..rows.len()]);
        }
        let rows = visible.get(first..)?;
        if kind == Owner::Boat || kind == Owner::Aircraft {
            let [name, controls, status, exit, ..] = rows else {
                return None;
            };
            let flight = kind == Owner::Aircraft;
            let mut title = name.split("   ");
            let name = title.next()?;
            let health = if flight { title.nth(1).unwrap_or("") } else { "" };
            let condition = if flight {
                status.split_once("   ").map_or("", |(_, damage)| damage)
            } else {
                status.as_str()
            };
            return self.read(
                kind,
                &[],
                &[name, controls, condition, exit, health],
            );
        }
        let Owner::Ride(seat, driver) = kind else {
            return None;
        };
        let rows = rows.get(..12)?;
        if matches!(seat, Seat::Ferry | Seat::Funicular) {
            let i = if seat == Seat::Ferry { 1 } else { 2 };
            let control = rows[i + 1].as_str();
            let action = if control.contains('×') {
                control.split_once("   ").map_or("", |(_, action)| action)
            } else {
                control
            };
            let fare = if let Some(card) = card.filter(|c| c.seat == seat) {
                card.spoken(visible)?
            } else {
                ["", &rows[4], ""]
            };
            return self.read(kind, &[], &[&rows[0], &rows[i], action, fare[1], fare[2]]);
        }
        let tram = seat == Seat::Tram;
        let mut lines = [""; 12];
        let mut title = rows[0].split("   ");
        lines[0] = title.next()?;
        // The bus line follows the balance. Velocity, speed-up and fare
        // countdowns are not focus changes.
        if !tram && !driver {
            lines[1] = title.nth(1).unwrap_or("");
        }
        lines[2] = &rows[1];
        lines[3] = &rows[2];
        if driver {
            if tram {
                // Stable direction slots announce the available branches once.
                // A steering change then speaks only the new selection.
                let turns = &rows[4..7];
                for (slot, turn) in lines[4..7].iter_mut().zip(turns) {
                    *slot = turn.strip_prefix("> ").unwrap_or(turn).trim();
                }
                if turns.iter().filter(|s| !s.is_empty()).count() > 1 {
                    lines[9] = match turns.iter().find_map(|s| s.strip_prefix("> ")) {
                        Some("[LEFT]") => "Selected left",
                        Some("[STRAIGHT]") => "Selected straight",
                        Some("[RIGHT]") => "Selected right",
                        Some("[VLEVO]") => "Vybráno vlevo",
                        Some("[ROVNĚ]") => "Vybráno rovně",
                        Some("[VPRAVO]") => "Vybráno vpravo",
                        other => other.unwrap_or(""),
                    };
                }
                let stop = rows[7].as_str();
                lines[7] = if stop.starts_with("NEXT STOP: ")
                    || stop.starts_with("PŘÍŠTÍ ZASTÁVKA: ")
                {
                    stop.rsplit_once(", ").map_or(stop, |(name, _)| name)
                } else {
                    stop
                };
                lines[8] = rows[8].split("   ").next()?;
            } else {
                lines[4] = &rows[3];
            }
        } else {
            if tram {
                lines[4] = &rows[11];
            } else {
                lines[4] = &rows[9];
            }
            // Speak the next actual stop and any highlighted destination.
            // User-authored stop names are never parsed as controls.
            lines[5] = &rows[3];
            lines[6] = rows[4..9]
                .iter()
                .find_map(|s| s.strip_prefix("> "))
                .unwrap_or("");
            if let Some(card) = card.filter(|c| c.seat == seat) {
                lines[9..].copy_from_slice(&card.spoken(visible)?);
            } else {
                lines[9] = &rows[if tram { 9 } else { 10 }];
            }
        }
        self.read(Owner::Ride(seat, driver), &[], &lines)
    }

    pub fn fare(&mut self, card: Card, rows: &[String]) -> Option<&str> {
        self.read(Owner::Fare(card.seat, card.fine), &[], &card.spoken(rows)?)
    }

    fn read(&mut self, owner: Owner, rows: &[String], transit: &[&str]) -> Option<&str> {
        let (panel, dialog) = match owner {
            Owner::Panel(p, d) => (p, d),
            _ => (Panel::None, false),
        };
        let fresh = self.owner != Some(owner);
        self.owner = Some(owner);
        self.message.clear();
        let mut slot = 0;
        let mut add = |value: &str| {
            let value = value.trim();
            if slot >= self.previous.len() {
                self.previous.push(String::new());
            }
            let old = &mut self.previous[slot];
            slot += 1;
            if fresh || old != value {
                value.clone_into(old);
                if !value.is_empty() {
                    if !self.message.is_empty() {
                        self.message.push_str(". ");
                    }
                    self.message.push_str(value);
                }
            }
        };
        let row = |i: usize| rows.get(i).map_or("", String::as_str);
        let focused = |mut range: std::ops::Range<usize>| {
            range.find_map(|i| row(i).strip_prefix(" - ")).unwrap_or("")
        };
        if !transit.is_empty() {
            for line in transit {
                add(line);
            }
        } else if dialog || matches!(panel, Panel::Help | Panel::Transfer) {
            // A new speaker or page can have some lines identical to the last.
            // Read the complete message once, including any closing actions.
            if !fresh
                && self.previous.len() == rows.len()
                && self.previous.iter().zip(rows).all(|(a, b)| a == b.trim())
            {
                return None;
            }
            self.previous.clear();
            self.previous
                .extend(rows.iter().map(|r| r.trim().to_owned()));
            for line in &self.previous {
                if !line.is_empty() {
                    self.message.push_str(line);
                    self.message.push(' ');
                }
            }
        } else {
            match panel {
                Panel::Start if rows.len() == 6 => {
                    add(row(0));
                    add(row(1));
                    add(focused(3..4));
                    add(row(4));
                    add(row(5));
                }
                Panel::Start => {
                    add(row(0));
                    add(focused(6..17));
                    for i in [1, 2, 3, 4, 5, 17, 18, 19, 20, 21] {
                        add(row(i));
                    }
                }
                Panel::Pause => {
                    add(row(0));
                    add(focused(4..13));
                    for i in [2, 1, 13, 14, 15] {
                        add(row(i));
                    }
                }
                Panel::Camera => {
                    add(row(0));
                    add(&self.spoken);
                    for i in [6, 7, 8, 9] {
                        add(row(i));
                    }
                }
                Panel::Audio => {
                    add(row(0));
                    add(&self.spoken);
                    for i in [1, 2, 11, 12, 13] {
                        add(row(i));
                    }
                    for line in rows.iter().skip(14) {
                        add(line);
                    }
                }
                Panel::Settings => {
                    add(row(0));
                    add(row(1));
                    add(focused(3..12));
                    for i in [12, 13, 14] {
                        add(row(i));
                    }
                }
                Panel::Weather => {
                    add(row(0));
                    add(focused(2..10));
                    add(row(1));
                    add(row(10));
                    add(row(11));
                }
                Panel::Saves => {
                    add(row(0));
                    let current = (2..12).step_by(2).find(|&i| row(i).starts_with("- "));
                    add(current
                        .and_then(|i| row(i).strip_prefix("- "))
                        .unwrap_or_else(|| row(2)));
                    add(current.map_or("", |i| row(i + 1)));
                    add(row(1));
                    let button = row(13)
                        .split_once('(')
                        .and_then(|(_, s)| s.split_once(')'))
                        .map_or(row(13), |(s, _)| s);
                    add(button);
                    add(row(12));
                }
                Panel::MapSearch => {
                    add(row(0));
                    add(row(1));
                    add((3..11)
                        .find_map(|i| row(i).strip_prefix("> "))
                        .unwrap_or(""));
                    add(row(2));
                    let key = row(11)
                        .split_once('[')
                        .and_then(|(_, s)| s.split_once(']'))
                        .map_or(row(11), |(s, _)| s);
                    add(key);
                }
                Panel::Taxi if rows.len() == 4 && !row(0).contains(" KM/H   ") => {
                    add(row(0));
                    if let Some(selected) = (1..4).find_map(|i| row(i).strip_prefix("> ")) {
                        add(selected);
                    } else {
                        for i in 1..4 {
                            add(row(i));
                        }
                    }
                }
                Panel::Taxi if (2..=7).contains(&rows.len()) => {
                    // Do not read the running meter or the fast-forward multiplier.
                    let mut status = row(1).split("   ");
                    add(status.next().unwrap_or(""));
                    let choose = status.next().unwrap_or("");
                    // Fixed slots keep the destination cursor independent of
                    // loading, blocked streets, and changing control devices.
                    add(row(0).split("   ").nth(5).unwrap_or(""));
                    add(status.next().filter(|s| !s.contains('×')).unwrap_or(""));
                    let mut choices = [""; 10];
                    let half = rows.len() - 2;
                    for (i, line) in rows.iter().skip(2).enumerate() {
                        let split = line
                            .char_indices()
                            .nth(crate::native_taxi::PLACE_COLUMN)
                            .map_or(line.len(), |(i, _)| i);
                        (choices[i], choices[i + half]) = line.split_at(split);
                    }
                    if let Some(focus) = choices.iter().find_map(|s| s.strip_prefix("> ")) {
                        add(focus);
                    } else {
                        // Before the first arrow key, the keyboard and touch
                        // menus have no cursor. Read the actual numbered order.
                        add(choose);
                        for choice in choices {
                            add(choice);
                        }
                    }
                }
                _ => {
                    self.reset();
                    return None;
                }
            }
        }
        (!self.message.is_empty()).then_some(self.message.trim())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn expanded_choices_speak_once_and_track_focus_below_the_normal_card() {
        let mut r=Reader::default();
        let mut rows=vec![String::new();sop_app::start::ROWS];
        rows[0]="Ulice Prahy".into();
        rows[3]="COULD NOT READ THE SAVE".into();
        rows[13]=" - Grafika".into();
        rows[14]=" [Auto]   Nejvyšší   Vysoká ".into();
        rows[15]=" Střední  Nízká      Nejnižší ".into();
        rows[16]=" Vlastní ".into();
        rows[17]=" Zvuk".into();
        let first=r.start_choices(&rows,14..17).unwrap();
        assert!(first.contains("COULD NOT READ THE SAVE"));
        assert!(first.contains("Nejvyšší") && first.contains("Vlastní") && !first.contains("Zvuk"));
        assert!(r.start_choices(&rows,14..17).is_none());
        rows[17]=" - Zvuk".into();
        assert_eq!(r.start_choices(&rows,14..17),Some("Zvuk"));
        assert!(r.start_choices(&rows,17..21).is_none());
    }
    #[test]
    fn published_map_controls_and_selected_street_are_distinct() {
        use sop_app::persistence::preferences::Lang;
        let mut r = Reader::default();
        let mut state = crate::native_navigation_map::State::default();
        let rows = state.rows(Lang::Cs, true, false, false);
        let first = r.map(false, rows, "").unwrap();
        assert!(first.contains("MAPA A NAVIGACE") && first.contains("F HLEDAT"));
        assert_eq!(r.map(false, rows, "Újezd"), Some("Újezd"));
        assert_eq!(r.map(false, rows, "Újezd"), None);
        let mut start = crate::native_start_place::State::default();
        let rows = crate::native_start_place_main::map_rows(&mut start, &state, Lang::En, true);
        let spoken = r.map(true, rows, "").unwrap();
        assert!(spoken.contains("Where do you want to start") && spoken.contains("DPAD"));
        assert!(r.map(true, &rows[..2], "").is_none());
    }
    #[test]
    fn photo_reads_selected_value_without_slider_marks() {
        let mut r = Reader::default();
        let mut photo = crate::native_photo::State::default();
        photo
            .enter(
                1,
                sop_core::Camera {
                    eye: [12., 137.5, -8.999],
                    target: [12., 37.5, -9.],
                    up: [0., 0., -1.],
                    fov: 55.,
                    near: 1.,
                },
                100.,
                false,
            )
            .unwrap();
        let rows = photo.rows(705, true, true, None);
        let line = r.photo(rows).unwrap();
        assert!(line.contains("Denní doba 11:45") && !line.contains("---"));
        assert_eq!(r.photo(rows), None);
        photo.select(1, 1).unwrap();
        assert_eq!(r.photo(photo.rows(706, true, true, None)), Some("Sklon 0°"));
        assert_eq!(
            r.photo(photo.rows(707, true, true, Some("Uloženo"))),
            Some("Uloženo")
        );
        let lines = photo.rows(707, true, true, None).clone();
        photo.hide(1).unwrap();
        assert!(!photo.owns_rows(&lines));
    }
    #[test]
    fn metro_rejects_repeated_progress_and_preserves_czech_focus() {
        let mut reader = Reader::default();
        let mut lines = [
            "[X] Metro - Muzeum",
            "A/D: [A] B C   Přestup: Můstek",
            "> Smíchov",
            "  Dejvická",
            "E jet",
            "P nabídka",
        ]
        .map(String::from);
        let first = reader.metro(Phase::Pick, &lines, 1).unwrap();
        assert!(
            first.contains("Můstek") && first.contains("Smíchov") && !first.contains("Dejvická")
        );
        lines[2] = "  Smíchov".into();
        lines[3] = "> Dejvická".into();
        assert_eq!(reader.metro(Phase::Pick, &lines, 1), Some("Dejvická"));
        let mut train = [
            "Metro - Muzeum",
            "A směr Nemocnice Motol   1%",
            "Příští: Můstek",
            "> Muzeum",
            "E přeskočit cestu",
            "P nabídka",
        ]
        .map(String::from);
        assert!(
            reader
                .metro(Phase::Ride, &train, 1)
                .unwrap()
                .contains("Příští: Můstek")
        );
        for pct in 2..100 {
            train[1] = format!("A směr Nemocnice Motol   {pct}%");
            assert_eq!(reader.metro(Phase::Ride, &train, 1), None);
        }
        train[2] = "Příjezd: Staroměstská".into();
        train[3] = "> Můstek".into();
        assert_eq!(
            reader.metro(Phase::Ride, &train, 1),
            Some("Můstek. Příjezd: Staroměstská")
        );
    }

    #[test]
    fn short_rides_preserve_service_names_hours_and_actual_actions() {
        let mut reader = Reader::default();
        for seat in [Seat::Ferry, Seat::Funicular] {
            let mut rows = vec![String::new(); 12];
            let i = if seat == Seat::Ferry { 1 } else { 2 };
            rows[0] = "Petřín".into();
            rows[i] = "Lanovka jezdí".into();
            rows[i + 1] = "8:00-20:00".into();
            let ride = Ride::published(&rows, &rows, seat, false).unwrap();
            assert!(
                reader
                    .ride(ride, &rows, None)
                    .unwrap()
                    .contains("8:00-20:00")
            );
            rows[i] = "Směr E · 2×".into();
            rows[i + 1] = "2× rychleji   X vystoupit".into();
            rows[4] = "B Koupit jízdenku".into();
            rows[5] = "zbývá 9 s".into();
            let card = Card::from_rows(&rows, &rows, seat, false, 1);
            let speech = reader.ride(ride, &rows, card).unwrap();
            assert!(
                speech.contains("Směr E · 2×")
                    && speech.contains("X vystoupit")
                    && speech.contains("Koupit")
            );
            rows[i + 1] = "6× rychleji   X vystoupit".into();
            rows[5] = "zbývá 8 s".into();
            assert!(reader.ride(ride, &rows, card).is_none());
            rows[4] = "Platná jízdenka PID".into();
            assert_eq!(reader.ride(ride, &rows, None), Some(rows[4].as_str()));
        }
        let mut rows =
            ["SWAN BOAT", "W/S PEDAL", "RETURN TO A REACHABLE BANK", ""].map(str::to_string);
        let boat = Ride::vehicle(&rows, &rows, false).unwrap();
        assert!(reader.ride(boat, &rows, None).unwrap().contains("PEDAL"));
        rows[2] = "X GET OUT BY THE BANK".into();
        assert_eq!(reader.ride(boat, &rows, None), Some(rows[2].as_str()));
        rows = [
            "VRTULNÍK   13 KM/H",
            "A STOUPAT",
            "4 M NAD ZEMÍ",
            "X VYSKOČIT",
        ]
        .map(str::to_string);
        let flight = Ride::vehicle(&rows, &rows, true).unwrap();
        let speech = reader.ride(flight, &rows, None).unwrap();
        assert!(speech.contains("VYSKOČIT") && !speech.contains("KM/H"));
        rows[2] = "7 M NAD ZEMÍ".into();
        assert!(reader.ride(flight, &rows, None).is_none());
        rows[1] = "SELHÁNÍ MOTORU".into();
        assert_eq!(reader.ride(flight, &rows, None), Some(rows[1].as_str()));
    }

    #[test]
    fn cockpit_changes_announce_damage_health_and_turns_without_motion_noise() {
        let mut reader = Reader::default();
        let mut rows = ["HELICOPTER   9 KM/H   HP 82", "CLIMB", "5 M UP   DAMAGE 1%", "EXIT"].map(str::to_string);
        let ride = Ride::vehicle(&rows,&rows,true).unwrap();
        assert_eq!(reader.ride(ride,&rows,None),Some("HELICOPTER. CLIMB. DAMAGE 1%. EXIT. HP 82"));
        rows[0]="HELICOPTER   15 KM/H   HP 82".into();
        rows[2]="19 M UP   DAMAGE 1%".into();
        assert!(reader.ride(ride,&rows,None).is_none());
        rows[2]="20 M UP   DAMAGE 23%".into();
        assert_eq!(reader.ride(ride,&rows,None),Some("DAMAGE 23%"));
        rows[0]="HELICOPTER   15 KM/H   HP 77".into();
        assert_eq!(reader.ride(ride,&rows,None),Some("HP 77"));
        let mut rows=vec![String::new();12];
        rows[4]="  [VLEVO]".into();
        rows[6]="> [VPRAVO]".into();
        let cab=Ride::published(&rows,&rows,Seat::Tram,true).unwrap();
        let speech=reader.ride(cab,&rows,None).unwrap();
        assert!(speech.contains("[VLEVO]") && speech.contains("[VPRAVO]"));
        rows[3]="KŘIŽOVATKA ZA 70 M".into();
        assert!(reader.ride(cab,&rows,None).is_none());
        rows[4]="> [VLEVO]".into();
        rows[6]="  [VPRAVO]".into();
        assert_eq!(reader.ride(cab,&rows,None),Some("Vybráno vlevo"));
    }

    #[test]
    fn spoken_board_prioritizes_real_door_and_preserves_platform_names() {
        for seat in [Seat::Bus, Seat::Tram] {
            let mut reader = Reader::default();
            let action = if seat == Seat::Bus { 1 } else { 2 };
            let mut rows = vec![String::new(); 4];
            rows[0] = "+ TIMETABLE   BUS   200 Kč".into();
            rows[action] = "WAITING FOR A BUS · 2× SPEED".into();
            rows[3 - action] = "Újezd · A".into();
            rows[3] = "> 3  NOW Dvorce".into();
            let board = Ride::platform(&rows, &rows, seat).unwrap();
            let msg = reader.ride(board, &rows, None).unwrap();
            assert!(
                msg.contains("Újezd · A")
                    && msg.contains("3  NOW Dvorce")
                    && !msg.contains("SPEED")
            );
            rows[action] = "WAITING FOR A BUS · 9× SPEED".into();
            assert!(reader.ride(board, &rows, None).is_none());
            rows[action] = "E GET ON THE 3 TO Dvorce · B".into();
            assert_eq!(reader.ride(board, &rows, None), Some(rows[action].as_str()));
            rows.resize(12, String::new());
            rows[11] = "SAT 09:00 Dvorce · SCHEDULED".into();
            let full = Ride::platform(&rows, &rows, seat).unwrap();
            assert!(reader.ride(full, &rows, None).unwrap().contains("09:00"));
            assert!(Ride::platform(&rows, &rows[1..], seat).is_none());
        }
    }

    #[test]
    fn spoken_rides_follow_visible_actions_without_motion_noise() {
        for seat in [Seat::Bus, Seat::Tram] {
            let tram = seat == Seat::Tram;
            let mut reader = Reader::default();
            let mut rows = vec![String::new(); 12];
            rows[0] = if tram {
                "TRAM 22   90 Kč   5 KM/H"
            } else {
                "BUS   90 Kč   119   5 KM/H"
            }
            .into();
            rows[1] = "SMĚR CENTRUM".into();
            rows[2] = "E VYSTOUPIT   ZASTÁVKA Újezd".into();
            rows[3] = "> Národní".into();
            rows[5] = "> Karlovo náměstí".into();
            let price = if tram { 9 } else { 10 };
            rows[price] = "1 30 min 36 Kč".into();
            rows[price + 1] = "3 24 h   zbývá 9 s".into();
            let mut visible = vec!["> unrelated".to_string()];
            visible.extend_from_slice(&rows);
            assert!(Ride::published(&visible, &rows[..11], seat, false).is_none());
            let ride = Ride::published(&visible, &rows, seat, false).unwrap();
            let card = Card::from_rows(&visible, &rows, seat, false, 1);
            let speech = reader.ride(ride, &visible, card).unwrap();
            for label in [
                "Újezd",
                "Národní",
                "Karlovo náměstí",
                "3 24 h",
                if tram { "22" } else { "119" },
            ] {
                assert!(speech.contains(label));
            }
            for noise in ["unrelated", "KM/H", "zbývá"] {
                assert!(!speech.contains(noise));
            }
            visible[1] = visible[1].replace("5 KM/H", "18 KM/H   4× SPEED");
            visible[price + 2] = "3 24 h   zbývá 8 s".into();
            assert!(Ride::published(&visible, &rows, seat, false).is_none());
            assert!(reader.ride(ride, &visible, card).is_none());
            visible[6] = "> Anděl".into();
            assert_eq!(reader.ride(ride, &visible, card), Some("Anděl"));
            rows[1] = "OPEN DOORS".into();
            rows[2] = "AT Újezd".into();
            rows[4..].fill(String::new());
            rows[7] = "PŘÍŠTÍ ZASTÁVKA: Praha, Smíchov, 30 M".into();
            rows[8] = "DVEŘE OTEVŘENÉ   1 VYSTOUPILO".into();
            rows[9] = "job".into();
            let cab = Ride::published(&rows, &rows, seat, true).unwrap();
            let speech = reader.ride(cab, &rows, None).unwrap();
            assert!(speech.contains("OPEN DOORS") && !speech.contains("job"));
            assert_eq!(speech.contains("Praha, Smíchov"), tram);
            rows[7] = rows[7].replace("30 M", "13 M");
            rows[8] = rows[8].replace("1 ", "3 ");
            assert!(reader.ride(cab, &rows, None).is_none());
            rows[4] = "> [LEFT]".into();
            assert_eq!(reader.ride(cab, &rows, None), tram.then_some("[LEFT]"));
        }
    }

    #[test]
    fn fare_actions_are_announced_without_timer_restarts() {
        let mut reader = Reader::default();
        for (seat, offset) in [
            (Seat::Bus, 10),
            (Seat::Tram, 9),
            (Seat::Ferry, 4),
            (Seat::Funicular, 4),
            (Seat::Street, 1),
        ] {
            let mut rows = vec![String::new(); offset + 2];
            if seat != Seat::Street {
                rows[offset] = "1 30 min   2 90 min".into();
                rows[offset + 1] = "3 24 h   4 72 h   8 s left".into();
                let card = Card::from_rows(&rows, &rows, seat, false, 1).unwrap();
                assert!(reader.fare(card, &rows).unwrap().contains("4 72 h"));
                rows[offset + 1] = "3 24 h   4 72 h   7 s left".into();
                assert_eq!(reader.fare(card, &rows), None);
            }
            rows[0] = "Revize!".into();
            rows[offset] = "B zaplatit pokutu (1 200 Kč)".into();
            rows[offset + 1] = "Odejít a utéct   6 s".into();
            let card = Card::from_rows(&rows, &rows, seat, true, 2).unwrap();
            let message = reader.fare(card, &rows).unwrap();
            assert!(
                message.contains("1 200 Kč")
                    && message.contains("utéct")
                    && !message.contains("6 s")
            );
            assert_eq!(message.contains("Revize!"), seat == Seat::Street);
            rows[offset + 1] = "Odejít a utéct   5 s".into();
            assert_eq!(reader.fare(card, &rows), None);
        }
    }

    #[test]
    fn mixer_focus_speaks_values_without_arrow_marks() {
        let mut reader = Reader::default();
        let mut rows = vec![String::new(); 14];
        rows[0] = "Nastavení zvuku - hra pozastavena".into();
        rows[4] = " - Motor               125 % [<] [>]".into();
        let message = reader.update(Panel::Audio, false, &rows).unwrap();
        assert!(message.ends_with("Motor 125 %. Posuvník 0 až 200 %, krok 5 %"));
        assert_eq!(reader.update(Panel::Audio, false, &rows), None);
        rows[4] = " - Motor               130 % [<] [>]".into();
        assert!(reader.update(Panel::Audio, false, &rows).unwrap().starts_with("Motor 130 %"));
    }
    #[test]
    fn menu_changes_confirmation_and_controller_focus() {
        let mut reader = Reader::default();
        let mut rows = vec![String::new(); 16];
        rows[0] = "GAME PAUSED".into();
        rows[4] = " - RESUME".into();
        assert_eq!(
            reader.update(Panel::Pause, false, &rows),
            Some("GAME PAUSED. RESUME")
        );
        rows[4] = "   RESUME".into();
        rows[11] = " - NEW GAME".into();
        assert_eq!(reader.update(Panel::Pause, false, &rows), Some("NEW GAME"));
        rows[2] = "NEW GAME - PRESS AGAIN WITHIN 3 S".into();
        assert_eq!(
            reader.update(Panel::Pause, false, &rows),
            Some(rows[2].as_str())
        );
        rows[0] = "ULOŽENÉ HRY".into();
        rows[2] = "- 1 Smíchov".into();
        rows[3] = "  90 Kč".into();
        rows[13] = "(NAČÍST) SMAZAT".into();
        assert_eq!(
            reader.update(Panel::Saves, false, &rows),
            Some("ULOŽENÉ HRY. 1 Smíchov. 90 Kč. NAČÍST")
        );
        rows[13] = "NAČÍST (SMAZAT)".into();
        assert_eq!(reader.update(Panel::Saves, false, &rows), Some("SMAZAT"));
        reader.reset();
        assert!(
            reader
                .update(Panel::Saves, false, &rows)
                .unwrap()
                .contains("Smíchov")
        );
    }
    #[test]
    fn content_markers_never_take_focus_and_dialog_lines_stay_together() {
        let mut reader = Reader::default();
        let mut rows = vec![String::new(); 12];
        rows[1] = "> Prague".into();
        rows[3] = "> Řepy".into();
        rows[11] = "< X [Ž] K >".into();
        assert_eq!(
            reader.update(Panel::MapSearch, false, &rows),
            Some("> Prague. Řepy. Ž")
        );
        rows[3] = "> Malá Strana".into();
        assert_eq!(
            reader.update(Panel::MapSearch, false, &rows),
            Some("Malá Strana")
        );
        let mut dialog = ["Jarka".to_string(), "Ahoj".into(), "Enter".into()];
        assert_eq!(
            reader.update(Panel::None, true, &dialog),
            Some("Jarka Ahoj Enter")
        );
        assert_eq!(reader.update(Panel::None, true, &dialog), None);
        dialog[1] = "Díky".into();
        assert_eq!(
            reader.update(Panel::None, true, &dialog),
            Some("Jarka Díky Enter")
        );
    }
    #[test]
    fn shortened_destination_list_does_not_read_firm_or_dispatch_controls() {
        let mut reader = Reader::default();
        let rows = ["TAXI   150   Zipp   20 KM/H   Meter 25   X Get out",
            "Where to?   D-PAD  A", ">    Main Station", "     Charles Square"].map(String::from);
        assert_eq!(reader.update(Panel::Taxi, false, &rows), Some("Where to?. X Get out. Main Station"));
        let mut reader = Reader::default();
        assert_eq!(reader.update(Panel::Taxi, false, &rows[..2]), Some("Where to?. X Get out. D-PAD  A"));
    }
    #[test]
    fn riding_announces_exit_and_blocked_streets_once_without_reading_the_meter() {
        let mut reader = Reader::default();
        let mut rows = vec![String::new(); 7];
        rows[0] = "TAXI   150 Kč   Hopla   20 KM/H   Meter 25 Kč   X Get out".into();
        rows[1] = "Where to?   D-PAD  A   Loading streets".into();
        rows[2] = ">    Anděl".into();
        assert_eq!(reader.update(Panel::Taxi, false, &rows), Some("Where to?. X Get out. Loading streets. Anděl"));
        rows[0] = "TAXI   150 Kč   Hopla   7 KM/H   Meter 29 Kč   X Get out".into();
        assert!(reader.update(Panel::Taxi, false, &rows).is_none());
        rows[1] = "Where to?   D-PAD  A   Stuck in traffic".into();
        assert_eq!(reader.update(Panel::Taxi, false, &rows), Some("Stuck in traffic"));
        rows[1] = "Where to?   D-PAD  A   4× speed".into();
        assert!(reader.update(Panel::Taxi, false, &rows).is_none());
        rows[0] = "TAXI   150 Kč   Hopla   5 KM/H   Taxametr 29 Kč   E Vystoupit".into();
        rows[1] = "Kam pojedeme?   1-0 UP/DOWN SPACE   Uvízl v koloně".into();
        assert_eq!(reader.update(Panel::Taxi, false, &rows), Some("Kam pojedeme?. E Vystoupit. Uvízl v koloně"));
    }

    #[test]
    fn taxi_status_preserves_wait_board_and_cancel_without_clock_chatter() {
        let mut reader = Reader::default();
        let mut rows = ["TAXI   10 000 Kč   Zipp   65 m SW    T Cancel".to_string(),
            "On the way  20 s   Space Wait".to_string()];
        assert_eq!(reader.update(Panel::Taxi, false, &rows), Some("Zipp. On the way. Space Wait. T Cancel"));
        rows[0] = "TAXI   10 000 Kč   Zipp   8 m S    T Cancel".into();
        rows[1] = "On the way  10 s   Space Wait".into();
        assert_eq!(reader.update(Panel::Taxi, false, &rows), None);
        rows[1] = "Waiting at the kerb. Walk to the yellow marker".into();
        assert_eq!(reader.update(Panel::Taxi, false, &rows), Some(rows[1].as_str()));
        rows[1] = "Waiting at the kerb   E Get in".into();
        assert_eq!(reader.update(Panel::Taxi, false, &rows), Some("Waiting at the kerb. E Get in"));
        rows[0] = "TAXI   10 000 Kč".into();
        rows[1] = "Taxi zrušeno".into();
        assert_eq!(reader.update(Panel::Taxi, false, &rows), Some("Taxi zrušeno"));
        assert_eq!(reader.update(Panel::Taxi, false, &rows), None);
    }

    #[test]
    fn taxi_list_reads_both_columns_in_number_order_until_focus() {
        let mut reader = Reader::default();
        let mut rows = vec![String::new(); 7];
        rows[1] = "Kam pojedeme?   1-0 UP/DOWN SPACE".into();
        rows[2] = format!("{:25}  6  Smíchov", "  1  Újezd");
        rows[3] = format!("{:25}  7  Dejvice", "  2  Malá Strana");
        assert_eq!(reader.update(Panel::Taxi, false, &rows),
            Some("Kam pojedeme?. 1-0 UP/DOWN SPACE. 1  Újezd. 2  Malá Strana. 6  Smíchov. 7  Dejvice"));
        rows[2].replace_range(..1, ">");
        assert_eq!(reader.update(Panel::Taxi, false, &rows), Some("1  Újezd"));
        rows[1].push_str("   4× rychlost");
        assert_eq!(reader.update(Panel::Taxi, false, &rows), None);
    }

    #[test]
    fn taxi_second_column_after_unicode_and_no_meter_spam() {
        let mut reader = Reader::default();
        let mut rows = vec![String::new(); 7];
        rows[0] = "TAXI   150 Kč".into();
        rows[1] = "Kam pojedeme?   1-0".into();
        rows[3] = format!("{:25}> 7  Smíchov", "  2  Malá Strana");
        assert_eq!(
            reader.update(Panel::Taxi, false, &rows),
            Some("Kam pojedeme?. 7  Smíchov")
        );
        rows[0] = "TAXI   190 Kč".into();
        assert_eq!(reader.update(Panel::Taxi, false, &rows), None);
    }
}
