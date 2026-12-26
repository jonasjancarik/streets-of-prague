//! Native shortcuts for existing panel actions. Standard gameplay buttons
//! remain owned by sop_app. Only the currently visible page accepts a tap.
use super::{Mode, Page, Panel, ROWS};
use sop_app::persistence::preferences::Lang;
use winit::keyboard::KeyCode;

pub(crate) fn pause_shortcut(button: u32) -> Option<KeyCode> {
    Some(match button {
        2 => KeyCode::F1,
        3 => KeyCode::KeyL,
        8 => KeyCode::KeyD,
        10 => KeyCode::KeyN,
        _ => return None,
    })
}

impl Panel {
    pub(crate) fn pad_lines(&self) -> [&str; ROWS] {
        let mut lines = self.lines.each_ref().map(String::as_str);
        let Some(c) = self.context else { return lines };
        let t = |en, cs| if c.lang == Lang::Cs { cs } else { en };
        // Everywhere else the list is the same and only the buttons differ.
        if self.page != Page::Controls {
            lines[ROWS-1] = if self.page == Page::Privacy { t("B Back", "B Zpět") } else {
                t("DPAD/LS Select - A Choose - B Back", "DPAD/LS Výběr - A Potvrdit - B Zpět")
            };
            return lines;
        }
        {
            {
                lines.fill("");
                lines[0] = &self.pad_title;
                lines[2] = t("LS STEER    RT/LT GO / BRAKE", "LS ŘÍZENÍ    RT/LT PLYN / BRZDA");
                lines[3] = t("A BRAKE    Y HORN / BELL", "A BRZDA    Y KLAKSON / ZVONEK");
                lines[4] = t("X EXIT", "X VYSTOUPIT");
                match c.mode {
                    Mode::Foot => {
                        if self.pistol {
                            lines[11] = t("RB SHOOT AHEAD (HOLD)    BULLETS NEVER HIT PEOPLE",
                                "RB STŘÍLET VPŘED (DRŽET)    KULKY NEZASÁHNOU LIDI");
                        }
                        lines[2] = t("LS WALK    LB RUN", "LS CHŮZE    LB BĚH");
                        lines[3] = t("A JUMP / OPEN PARACHUTE", "A SKOK / OTEVŘÍT PADÁK");
                        lines[4] = t("X INTERACT / BOARD", "X AKCE / NASTOUPIT");
                        if c.streaming {
                            lines[5] = t("A WAIT AT A STOP (HOLD)", "A ČEKAT NA ZASTÁVCE (DRŽET)");
                            lines[8] = t("VIEW TAXI    B TICKET / PAY FINE", "VIEW TAXI    B JÍZDENKA / ZAPLATIT POKUTU");
                        }
                    }
                    Mode::TaxiBooking => {
                        lines[2] = t("DPAD UP/DOWN CHOOSE A TAXI", "DPAD NAHORU/DOLŮ VYBRAT TAXI");
                        lines[3] = t("A CONFIRM", "A POTVRDIT");
                        lines[4] = t("VIEW CLOSE TAXI MENU", "VIEW ZAVŘÍT NABÍDKU TAXI");
                    }
                    Mode::Taxi => {
                        lines[2] = t("DPAD UP/DOWN CHOOSE DESTINATION", "DPAD NAHORU/DOLŮ VOLBA CÍLE");
                        lines[3] = t("A CONFIRM    LB SPEED UP", "A POTVRDIT    LB ZRYCHLIT");
                        lines[4] = t("X GET OUT", "X VYSTOUPIT");
                    }
                    Mode::Helicopter => {
                        lines[2] = t("LS TURN    RT/LT FORWARD / BACK", "LS ZATÁČET    RT/LT VPŘED / VZAD");
                        lines[3] = t("A CLIMB    LB DESCEND", "A STOUPAT    LB KLESAT");
                        lines[4] = t("X EXIT WHEN LANDED OR JUMP OUT", "X VYSTOUPIT PO PŘISTÁNÍ NEBO VYSKOČIT");
                        lines[5] = t("EXIT BEFORE SAVING", "PŘED ULOŽENÍM VYSTOUPIT");
                    }
                    Mode::Tram | Mode::Bus => {
                        lines[2] = t("DPAD UP/DOWN SELECT STOP", "DPAD NAHORU/DOLŮ VOLBA ZASTÁVKY");
                        lines[3] = t("LB SPEED UP    B TICKET", "LB ZRYCHLIT    B JÍZDENKA");
                        lines[4] = if c.mode == Mode::Bus {
                            t("X GET OFF", "X VYSTOUPIT")
                        } else {
                            t("X REQUEST STOP / GET OFF", "X POŽÁDAT O ZASTAVENÍ / VYSTOUPIT")
                        };
                        lines[5] = t("RB TAKE OVER AS DRIVER", "RB PŘEVZÍT ŘÍZENÍ");
                    }
                    Mode::TramDriver => {
                        lines[2] = t("RT/LT ACCELERATE / BRAKE    LS TURN", "RT/LT ZRYCHLIT / BRZDIT    LS SMĚR");
                        lines[3] = t("A HARD BRAKE    Y BELL", "A PRUDCE BRZDIT    Y ZVONEK");
                        lines[5] = t("R3 DOORS AT STOP", "R3 DVEŘE V ZASTÁVCE");
                    }
                    Mode::Funicular | Mode::Ferry => {
                        lines[2] = t("LB SPEED UP THE RIDE", "LB ZRYCHLIT JÍZDU");
                        lines[3] = t("B TICKET / PAY", "B JÍZDENKA / ZAPLATIT");
                        lines[4] = t("X GET OFF AT A STOP", "X VYSTOUPIT V ZASTÁVCE");
                    }
                    Mode::Boat => {
                        lines[2] = t("LS TURN    RT/LT PEDAL / REVERSE", "LS ZATÁČET    RT/LT ŠLAPAT / COUVAT");
                        lines[3] = "";
                        lines[4] = t("X GET OUT BY A REACHABLE BANK", "X VYSTOUPIT U PŘÍSTUPNÉHO BŘEHU");
                    }
                    Mode::Car | Mode::Fire => {
                        if c.streaming {
                            lines[5] = t("LB LANE ASSIST    LS CHOOSE TURN", "LB ASISTENT    LS VOLBA SMĚRU");
                        }
                        if self.beacon {
                            lines[6] = t("R3 LIGHTS / SIREN / OFF", "R3 MAJÁKY / SIRÉNA / VYPNOUT");
                        }
                        if self.bus_doors {
                            lines[6] = t("R3 DOORS AT BUS STOP SIGN", "R3 DVEŘE U OZNAČNÍKU ZASTÁVKY");
                        }
                        if c.mode == Mode::Fire {
                            lines[8] = t("RB WATER CANNON (HOLD)", "RB VODNÍ DĚLO (DRŽET)");
                        }
                    }
                    Mode::Bike | Mode::Moto => {
                        lines[4] = t("X DISMOUNT", "X SESEDNOUT");
                    }
                }
                lines[7] = t("RS LOOK AROUND / ZOOM OVERHEAD", "RS ROZHLÍŽENÍ / PŘIBLÍŽENÍ SHORA");
                if c.jobs { lines[9] = t("DPAD RIGHT JOBS", "DPAD VPRAVO ZAKÁZKY"); }
                if c.radio { lines[11] = t("L3 NEXT RADIO STATION", "L3 DALŠÍ STANICE RÁDIA"); }
                lines[12] = t("MENU PAUSE / SETTINGS", "MENU PAUZA / NASTAVENÍ");
                lines[ROWS-1] = t("B BACK", "B ZPĚT");
            }
        }
        lines
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::native_controls_help::Context;

    #[test]
    fn pause_and_help_bind_only_the_visible_panel_in_both_languages() {
        for (button, key) in [(2, KeyCode::F1), (3, KeyCode::KeyL), (8, KeyCode::KeyD), (10, KeyCode::KeyN)] {
            assert_eq!(pause_shortcut(button), Some(key));
        }
        // The shoulder buttons change tabs in every menu page.
        assert!(pause_shortcut(4).is_none() && pause_shortcut(5).is_none());
        let mut panel = Panel::default();
        let mut hints = crate::native_gamepad::Hints::default();
        for lang in [Lang::En, Lang::Cs] {
            for mode in [Mode::Foot, Mode::Car, Mode::Fire, Mode::Bike, Mode::Moto, Mode::Boat,
                Mode::Tram, Mode::TramDriver, Mode::Bus, Mode::Ferry, Mode::Funicular, Mode::TaxiBooking, Mode::Taxi, Mode::Helicopter] {
                panel.open(true, Context { mode, lang, streaming: true, jobs: mode == Mode::Foot,
                    photo: true, radio: mode == Mode::Car }, matches!(mode, Mode::Car | Mode::Fire), false);
                let rows = hints.controls_card(panel.pad_lines());
                assert!(rows[0].ends_with(&mode.title(lang).to_uppercase()));
                assert!(rows[1].is_empty() && rows[15].starts_with("B "));
                assert!(rows.iter().all(|l| l.chars().count() <= 64 && l.len() <= 96));
                assert_eq!(rows[6].contains("R3 "), matches!(mode, Mode::Car | Mode::Fire));
                let keyboard = panel.rows();
                assert!(keyboard[0].ends_with(&mode.title(lang).to_uppercase()));
                if mode == Mode::TaxiBooking {
                    assert!(keyboard[2].starts_with("1-3 ") && keyboard[4].starts_with("T "));
                    assert!(rows[4].starts_with("VIEW ") && rows[2].starts_with("DPAD "));
                    assert!(!keyboard[6].contains('1'));
                }
                if matches!(mode, Mode::Taxi | Mode::Helicopter) {
                    assert!(keyboard[4].starts_with("E ") && rows[4].starts_with("X "));
                    assert!(!keyboard[6].contains('1') && !keyboard[10].contains("Q "));
                    assert_eq!(keyboard[12].contains("F5"), mode == Mode::Taxi);
                    assert_eq!(keyboard[2].starts_with("1-0 "), mode == Mode::Taxi);
                    assert_eq!(rows[2].starts_with("DPAD "), mode == Mode::Taxi);
                    assert!(rows[3].starts_with("A ") && rows[3].contains("LB "));
                }
                let ptr = rows[2].as_ptr();
                assert_eq!(hints.controls_card(panel.pad_lines())[2].as_ptr(), ptr);
            }
            panel.show_more();
            assert_eq!(panel.pad_lines()[..ROWS-1], panel.rows()[..ROWS-1]);
            assert!(panel.pad_lines()[ROWS-1].contains("- B "));
        }
    }
}
