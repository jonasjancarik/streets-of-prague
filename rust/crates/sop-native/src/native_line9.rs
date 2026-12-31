//! The post-run sheet is a read-only view of the closed working. All
//! movement, door proof and accounting stay on the actual service actor.
use crate::*;
use sop_app::persistence::preferences::Lang;
use sop_core::trams::{
    Line,
    line9::{COUNT, Phase, Trip},
};
use std::fmt::Write;

const PER_PAGE: usize = sop_render::Line9Sheet::PER_PAGE;
const TOTALS: usize = sop_render::Line9Sheet::TOTALS;
const NAV: usize = 13;
const WALK: usize = 15;
const NEXT: usize = 16;

#[derive(Default)]
pub(super) struct Debrief {
    opened: bool,
    visible: bool,
    page: usize,
    notice: u64,
    rows: [String; 17],
}
impl Debrief {
    pub fn visible(&self) -> bool {
        self.visible
    }
    pub fn page(&self) -> Option<usize> {
        self.visible.then_some(self.page)
    }
    pub fn hit(&self, row: usize, col: usize) -> Option<KeyCode> {
        if !self.visible || col >= self.rows.get(row)?.chars().count() {
            return None;
        }
        match row {
            NAV if col < 14 => Some(KeyCode::ArrowLeft),
            NAV if col >= 22 => Some(KeyCode::ArrowRight),
            WALK => Some(KeyCode::Enter),
            NEXT => Some(KeyCode::KeyM),
            _ => None,
        }
    }
    fn turn(&mut self, back: bool) {
        self.page = (self.page + if back { TOTALS } else { 1 }) % (TOTALS + 1);
    }
    pub fn sheet(&self, trip: &Trip, lang: Lang) -> sop_render::Line9Sheet {
        let mut sheet = sop_render::Line9Sheet {
            page: self.page as u8,
            cs: lang == Lang::Cs,
            complete: trip.phase == Phase::Complete,
            energy_bars: energy_bars(trip.meters.drawn_kwh, trip.meters.returned_kwh),
            ..Default::default()
        };
        for (i, c) in trip.calls.iter().enumerate() {
            let bit = 1u64 << i;
            if c.served {
                sheet.served |= bit;
            }
            if c.missed {
                sheet.missed |= bit;
            }
            if trip.scored_delta(c).is_some_and(|s| !Trip::on_time(s)) {
                sheet.late |= bit;
            }
        }
        sheet
    }
    pub fn rows(&mut self, trip: &Trip, line: &Line, lang: Lang, pad: bool) -> &[String] {
        let cs = lang == Lang::Cs;
        let t = |en: &'static str, cz: &'static str| if cs { cz } else { en };
        let d = trip.departure;
        let dir = d.direction;
        let rows = &mut self.rows;
        for row in rows.iter_mut() {
            row.clear();
        }
        let _ = write!(
            rows[0],
            "{}    9    ŠKODA 15T    {:02}:{:02}",
            t("DUTY", "SLUŽBA"),
            d.minute / 60,
            d.minute % 60
        );
        let _ = write!(
            rows[1],
            "{} {}  -  {} {}",
            dir.origin(),
            dir.platforms().0,
            dir.destination(),
            dir.platforms().1
        );
        if self.page == 0 {
            let headline = match trip.phase {
                Phase::Complete => t("DUTY COMPLETE", "SLUŽBA DOKONČENA"),
                Phase::WithErrors => t("COMPLETED WITH ERRORS", "DOKONČENO S CHYBAMI"),
                _ => t("EARLY HANDOVER", "PŘEDČASNÉ PŘEDÁNÍ"),
            };
            rows[3].push_str(headline);
            let _ = write!(
                rows[4],
                "{}  {}",
                t("Handover", "Předání"),
                line.halts[trip.halt].name
            );
            let _ = write!(
                rows[6],
                "{:<21} {:>2} / {COUNT}",
                t("Stops served", "Odbaveno"),
                trip.served
            );
            let _ = write!(
                rows[7],
                "{:<21} {:>2}",
                t("Stops missed", "Vynecháno"),
                trip.missed
            );
            let (on_time, measured) = trip.punctuality();
            if measured > 0 {
                let _ = write!(
                    rows[8],
                    "{:<21} {:>2} / {measured}",
                    t("On time", "Včas"),
                    on_time
                );
            } else {
                let _ = write!(rows[8], "{:<21} —", t("On time", "Včas"));
            }
            if let Some(dt) = trip.last_delta_s {
                let key = if trip.phase == Phase::Early {
                    t("Last departure", "Poslední odjezd")
                } else {
                    t("Arrival", "Příjezd")
                };
                let _ = write!(rows[9], "{key:<21} {dt:+} s");
            } else {
                let _ = write!(rows[9], "{:<21} —", t("Last departure", "Poslední odjezd"));
            }
            let _ = write!(
                rows[10],
                "{:<21} {:.1} s",
                t("Over the limit", "Nad limitem"),
                trip.overspeed_s
            );
            let _ = write!(
                rows[11],
                "{:<21} {}",
                t("Incidents", "Incidenty"),
                trip.incidents
            );
            let a = trip.assistance;
            if a.reports > 0 {
                let _ = write!(rows[12], "* {} {}   {} {}   {} {} s",
                    t("Reports", "Hlášení"), a.reports, t("Tows", "Odtahy"), a.tows,
                    t("Excused", "Omluveno"), a.waiting_s);
            }
        } else if self.page == TOTALS {
            let m = trip.meters;
            let seconds = m.elapsed_s.round() as u64;
            rows[2].push_str(t("OPERATING TOTALS", "PROVOZNÍ ÚDAJE"));
            let _ = write!(
                rows[3],
                "{:<21} {:02}:{:02}:{:02}",
                t("Duty time", "Délka služby"),
                seconds / 3600,
                seconds / 60 % 60,
                seconds % 60
            );
            distance_row(&mut rows[4], t("Distance", "Ujeto"), m.distance_m);
            let _ = write!(rows[5], "{:<21} {}", t("Boardings", "Nástupy"), m.boarded);
            let _ = write!(
                rows[6],
                "{:<21} {} / 200",
                t("Peak load", "Nejvíc ve voze"),
                m.peak
            );
            let _ = write!(
                rows[7],
                "{:<21} {}",
                t("At handover", "Při předání"),
                m.aboard
            );
            rows[8].push_str(t("LINE ENERGY", "ENERGIE V TROLEJI"));
            for (row, key, kwh) in [
                (9, t("Drawn from line", "Odběr ze sítě"), m.drawn_kwh),
                (10, t("Fed back", "Rekuperace"), m.returned_kwh),
                (
                    11,
                    t("Net draw", "Čistý odběr"),
                    m.drawn_kwh - m.returned_kwh,
                ),
            ] {
                let _ = write!(rows[row], "{key:<21} {kwh:.2} kWh");
            }
            if cs {
                for row in [4, 9, 10, 11] {
                    if let Some(i) = rows[row].find('.') {
                        rows[row].replace_range(i..i + 1, ",");
                    }
                }
            }
        } else {
            rows[2].push_str(t(
                "   PLAN   STOP                         DELTA",
                "   PLÁN   ZASTÁVKA                  ODCHYLKA",
            ));
            for (row, c) in rows[3..NAV]
                .iter_mut()
                .zip(trip.calls.iter().skip((self.page - 1) * PER_PAGE))
            {
                let halt = usize::from(c.halt);
                let h = &line.halts[halt];
                let pos = halt - trip.first + 1;
                let _ = write!(row, "{pos:02} {:02}:{:02}  ", c.minute / 60, c.minute % 60);
                row.extend(h.name.chars().take(24));
                while row.chars().count() < 35 {
                    row.push(' ');
                }
                if let Some(p) = &h.platform {
                    row.extend(p.chars().take(3));
                }
                while row.chars().count() < 39 {
                    row.push(' ');
                }
                if c.missed {
                    row.push_str(t("MISSED", "VYNECH."))
                } else if !c.served {
                    row.push('-')
                } else if let Some(dt) = trip.service_delta(c) {
                    let _ = write!(row, "{dt:+} s");
                    if dt > 0 && c.excused_s > 0 { row.push('*'); }
                } else {
                    row.push_str(t("SERVED", "ODBAV."))
                }
            }
        }
        let _ = write!(
            rows[NAV],
            "{:<14} {} / {}   {}",
            if self.page == 0 {
                t("LEFT  TOTALS", "VLEVO  PROVOZ")
            } else {
                t("LEFT  BACK", "VLEVO  ZPĚT")
            },
            self.page + 1,
            TOTALS + 1,
            if self.page == TOTALS {
                t("RIGHT  SUMMARY", "VPRAVO  SOUHRN")
            } else if self.page + 1 == TOTALS {
                t("RIGHT  TOTALS", "VPRAVO  PROVOZ")
            } else {
                t("RIGHT  LOG", "VPRAVO  ZÁZNAM")
            }
        );
        let _ = write!(
            rows[WALK],
            "{:<8}{}",
            if pad { "A" } else { "ENTER" },
            t("Continue on foot", "Pokračovat pěšky")
        );
        let _ = write!(
            rows[NEXT],
            "{:<8}{}",
            if pad { "Y" } else { "M" },
            t("Choose another duty", "Vybrat další službu")
        );
        rows
    }
}

fn distance_row(row: &mut String, label: &str, metres: f64) {
    // At an early relief even a real low-speed alignment used to read 0.00 km.
    if metres < 1000. {
        let _ = write!(row, "{label:<21} {metres:.1} m");
    } else {
        let _ = write!(row, "{label:<21} {:.2} km", metres / 1000.);
    }
}

fn energy_bars(drawn: f64, returned: f64) -> [u8; 2] {
    let high = drawn.max(returned);
    if high > 0. {
        [drawn, returned].map(|v| (v / high * 255.).round() as u8)
    } else {
        [0; 2]
    }
}

#[test]
fn operating_totals_are_one_page_left_of_summary_and_compare_both_energy_flows() {
    let mut report = Debrief::default();
    report.turn(true);
    assert_eq!(report.page, TOTALS);
    report.turn(false);
    assert_eq!(report.page, 0);
    for _ in 0..TOTALS {
        report.turn(false);
    }
    assert_eq!(report.page, TOTALS);
    let mut row = String::new();
    for (m, text) in [(1.4206, "1.4 m"), (1000., "1.00 km"), (17234., "17.23 km")] {
        row.clear();
        distance_row(&mut row, "Distance", m);
        assert_eq!(&row[22..], text);
    }
    assert_eq!(energy_bars(0., 0.), [0; 2]);
    assert_eq!(energy_bars(80., 16.), [255, 51]);
    assert_eq!(energy_bars(0.25, 0.5), [128, 255]);
}

impl App {
    pub(super) fn line9_frame(&mut self) {
        if self.start.screen.is_open() || self.menu_loading || self.exit_requested {
            return;
        }
        let Some(owner) = self.tram_service.owner.as_mut() else {
            return;
        };
        let Some(trip) = owner.service.trip() else {
            return;
        };
        let sheet = &mut self.tram_service.debrief;
        if !trip.phase.finished() {
            if let Some(notice) = self.police.owner.as_ref().and_then(|p| p.last_notice())
                && notice.sequence > sheet.notice
            {
                sheet.notice = notice.sequence;
                if notice.crime.is_some() {
                    owner.service.line9_incident(trip.tram);
                }
            }
            return;
        }
        if sheet.opened
            || owner.active()
            || self.game.paused
            || self.progress.health.dead()
            || self.profile_frame_pending()
            || self.pause_menu.is_open()
            || self.pending_restore.is_some()
        {
            return;
        }
        self.tram_service.debrief.opened = true;
        self.tram_service.debrief.visible = true;
        self.game.paused = true;
        self.clear_play_input();
        self.pointer.invalidate();
        self.sync_audio_state();
    }
    pub(super) fn line9_key(&mut self, key: KeyCode) {
        if self.menu_loading || self.exit_requested {
            return;
        }
        match key {
            KeyCode::Enter | KeyCode::Space | KeyCode::Escape => {
                self.tram_service.debrief.visible = false;
                self.game.paused = false;
                self.clear_play_input();
                self.pointer.invalidate();
                self.sync_audio_state();
            }
            KeyCode::KeyM => {
                let dep = self
                    .tram_service
                    .owner
                    .as_ref()
                    .and_then(|o| o.service.trip())
                    .map(|t| t.departure);
                match self.begin_return_to_menu() {
                    Ok(()) => self.start.next_departure = dep,
                    Err(error) => tracing::warn!(%error,"duty selection unavailable"),
                }
            }
            KeyCode::ArrowLeft | KeyCode::ArrowUp => self.tram_service.debrief.turn(true),
            KeyCode::ArrowRight | KeyCode::ArrowDown => self.tram_service.debrief.turn(false),
            _ => {}
        }
        if let Some(w) = &self.window {
            w.request_redraw();
        }
    }
}
