//! Native shortcuts for existing panel actions. Standard gameplay buttons
//! remain owned by sop_app. Only the currently visible page accepts a tap.
use super::{Mode, Page, Panel, ROWS};
use sop_app::persistence::preferences::Lang;
use winit::keyboard::KeyCode;

pub(crate) fn pause_shortcut(button: u32) -> Option<KeyCode> {
    Some(match button {
        2 => KeyCode::F1,
        3 => KeyCode::KeyL,
        4 => KeyCode::F10,
        5 => KeyCode::F11,
        8 => KeyCode::KeyD,
        10 => KeyCode::KeyN,
        _ => return None,
    })
}

impl Panel {
    pub(crate) fn pad_shortcut(&self, button: u32) -> Option<KeyCode> {
        if !self.open { return None; }
        Some(match (self.page, button) {
            (Page::Controls, 2) | (Page::Credits | Page::Authors | Page::Services, 8) => KeyCode::KeyC,
            (Page::Controls, 3) | (Page::Updates, 8) => KeyCode::KeyW,
            (Page::Credits | Page::Services, 10)
            | (Page::CreditsPrivacy | Page::ServicesPrivacy, 8) => KeyCode::KeyD,
            (Page::Credits, 2) => KeyCode::KeyS,
            (Page::Credits | Page::Authors, 3) => KeyCode::KeyA,
            (Page::Credits, 4) => KeyCode::KeyL,
            (Page::Services, 2) => KeyCode::KeyN,
            (Page::Services, 3) => KeyCode::KeyU,
            (Page::Services, 4) => KeyCode::KeyF,
            (Page::Services, 5) | (Page::Updates, 3) => KeyCode::KeyB,
            (Page::Updates, 4) => KeyCode::KeyA,
            (Page::Updates, 2) => KeyCode::KeyR,
            _ => return None,
        })
    }

    pub(crate) fn pad_lines(&self) -> [&str; ROWS] {
        let mut lines = self.lines.each_ref().map(String::as_str);
        let Some(c) = self.context else { return lines };
        let t = |en, cs| if c.lang == Lang::Cs { cs } else { en };
        // Preserve the actual licence, service and status text including
        // dynamic URLs and the feedback response. Only replace control rows.
        lines[14] = t("VIEW CONTROLS    B CLOSE", "VIEW OVLÁDÁNÍ    B ZAVŘÍT");
        match self.page {
            Page::CreditsPrivacy | Page::ServicesPrivacy => {
                lines[14] = t("VIEW BACK    B CLOSE", "VIEW ZPĚT    B ZAVŘÍT");
            }
            Page::Authors => {
                lines[11] = t("A PHOTOGRAPHS, MODELS AND LICENCES", "A FOTOGRAFIE, MODELY A LICENCE");
                lines[12] = t("Y RECORDINGS AND LICENCES", "Y NAHRÁVKY A LICENCE");
                lines[14] = t("VIEW BACK    B CLOSE", "VIEW ZPĚT    B ZAVŘÍT");
            }
            Page::Credits => {
                lines[11] = t("A FULL CREDITS AND LICENCES    L3 PRIVACY", "A ZDROJE A LICENCE    L3 SOUKROMÍ");
                lines[12] = t("X SOURCE CODE    Y AUDIO    LB LANDMARKS AND RECORDINGS", "X ZDROJOVÝ KÓD    Y ZVUKY    LB PAMÁTKY A NAHRÁVKY");
            }
            Page::Services => {
                lines[1] = t("L3 PRIVACY", "L3 SOUKROMÍ");
                lines[2] = t("X NEWS BY EMAIL", "X NOVINKY E-MAILEM");
                lines[5] = t("Y BUILD AND PUBLISHED VERSION", "Y SESTAVA A ZVEŘEJNĚNÁ VERZE");
                lines[6] = t("LB PREPARE NATIVE FEEDBACK", "LB PŘIPRAVIT ZPĚTNOU VAZBU");
                lines[8] = t("RB REVIEW IN YOUR BROWSER", "RB ZKONTROLOVAT V PROHLÍŽEČI");
                if lines[10] == "F SAVE A NATIVE REPORT FIRST" || lines[10] == "NEJPRVE F ULOŽTE ZPRÁVU" {
                    lines[10] = t("LB SAVE A REPORT FIRST", "NEJPRVE LB ULOŽTE ZPRÁVU");
                }
            }
            Page::Updates => {
                lines[5] = if self.automatic_checks {
                    t("LB Automatic checks this session on", "LB Automatické kontroly pro tuto relaci zapnuty")
                } else {
                    t("LB Automatic checks this session off", "LB Automatické kontroly pro tuto relaci vypnuty")
                };
                lines[11] = t("X CHECK (15 MINUTE INTERVAL)", "X ZKONTROLOVAT (INTERVAL 15 MINUT)");
                lines[12] = t("Y OPEN PUBLISHED WEB GAME", "Y OTEVŘÍT ZVEŘEJNĚNOU WEBOVOU HRU");
                lines[14] = t("VIEW WEB SERVICES    B CLOSE", "VIEW WEBOVÉ SLUŽBY    B ZAVŘÍT");
            }
            Page::Controls => {
                lines.fill("");
                lines[0] = c.mode.title(c.lang);
                lines[1] = t("X CREDITS AND SOURCE    Y WEB SERVICES", "X ZDROJE A KÓD    Y WEBOVÉ SLUŽBY");
                lines[2] = t("LS STEER    RT/LT GO / BRAKE", "LS ŘÍZENÍ    RT/LT PLYN / BRZDA");
                lines[3] = t("A BRAKE    Y HORN / BELL", "A BRZDA    Y KLAKSON / ZVONEK");
                lines[4] = t("X EXIT", "X VYSTOUPIT");
                match c.mode {
                    Mode::Foot => {
                        if self.pistol {
                            lines[11] = t("HOLD RB TO SHOOT AHEAD    BULLETS NEVER HIT PEOPLE",
                                "DR\u{17d}ET RB PRO ST\u{158}ELBU VP\u{158}ED    KULKY NEZAS\u{c1}HNOU LIDI");
                        }
                        lines[2] = t("LS WALK    LB RUN", "LS CHŮZE    LB BĚH");
                        lines[3] = t("A JUMP / OPEN PARACHUTE", "A SKOK / OTEVŘÍT PADÁK");
                        lines[4] = t("X INTERACT / BOARD", "X AKCE / NASTOUPIT");
                        if c.streaming {
                            lines[5] = t("AT A STOP HOLD A TO WAIT", "NA ZASTÁVCE DRŽET A PRO ČEKÁNÍ");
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
                            lines[8] = t("HOLD RB WATER CANNON", "DRŽET RB VODNÍ DĚLO");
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
                lines[14] = t("B CLOSE HELP", "B ZAVŘÍT NÁPOVĚDU");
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
        for (button, key) in [(2, KeyCode::F1), (3, KeyCode::KeyL), (4, KeyCode::F10),
            (5, KeyCode::F11), (8, KeyCode::KeyD), (10, KeyCode::KeyN)] {
            assert_eq!(pause_shortcut(button), Some(key));
        }
        let mut panel = Panel::default();
        let mut hints = crate::native_gamepad::Hints::default();
        for lang in [Lang::En, Lang::Cs] {
            for mode in [Mode::Foot, Mode::Car, Mode::Fire, Mode::Bike, Mode::Moto, Mode::Boat,
                Mode::Tram, Mode::TramDriver, Mode::Bus, Mode::Ferry, Mode::Funicular, Mode::TaxiBooking, Mode::Taxi, Mode::Helicopter] {
                panel.open(true, Context { mode, lang, streaming: true, jobs: mode == Mode::Foot,
                    photo: true, radio: mode == Mode::Car }, matches!(mode, Mode::Car | Mode::Fire), false);
                assert_eq!(panel.pad_shortcut(2), Some(KeyCode::KeyC));
                assert_eq!(panel.pad_shortcut(3), Some(KeyCode::KeyW));
                let rows = hints.controls_card(panel.pad_lines());
                assert_eq!(rows[0], mode.title(lang));
                assert!(rows[1].starts_with("X ") && rows[14].starts_with("B "));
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
                let ptr = rows[1].as_ptr();
                assert_eq!(hints.controls_card(panel.pad_lines())[1].as_ptr(), ptr);
                assert!(panel.rows()[1].starts_with("C "));
            }
            panel.toggle_credits();
            for services in [false, true] {
                if services { panel.toggle_services(); }
                assert_eq!(panel.pad_shortcut(10), Some(KeyCode::KeyD));
                panel.toggle_privacy();
                assert!(panel.privacy_open() && panel.pointer_footer(14).is_some());
                assert_eq!(panel.pad_shortcut(8), Some(KeyCode::KeyD));
                assert_eq!(panel.pad_shortcut(2), None);
                assert!(panel.rows().iter().all(|l| l.len() <= 96 && l.chars().count() <= 64));
                assert!(panel.rows()[13].contains("@streetsofprague.com"));
                panel.toggle_privacy();
                assert_eq!(panel.services_open(), services);
                if services { panel.toggle_credits(); }
            }
            assert_eq!(panel.pad_shortcut(4), Some(KeyCode::KeyL));
            panel.show_authors();
            assert!(panel.authors_open() && panel.pointer_footer(11).is_some());
            assert!(panel.accepts_link(Some(sop_app::credits::Destination::Artwork)));
            assert!(!panel.accepts_link(Some(sop_app::credits::Destination::Source)));
            assert_eq!(panel.pad_shortcut(3), Some(KeyCode::KeyA));
            assert_eq!(panel.pad_shortcut(8), Some(KeyCode::KeyC));
            assert!(panel.rows().iter().all(|l| l.len() <= 96 && l.chars().count() <= 64));
            panel.toggle_credits();
            assert!(!panel.accepts_link(Some(sop_app::credits::Destination::Artwork)));
            assert_eq!(panel.pad_shortcut(2), Some(KeyCode::KeyS));
            assert_eq!(panel.pad_shortcut(3), Some(KeyCode::KeyA));
            assert!(panel.pad_lines()[11].starts_with("A "));
            assert_eq!(panel.pad_lines()[13], panel.rows()[13]);
            panel.toggle_services();
            assert_eq!(panel.pad_shortcut(3), Some(KeyCode::KeyU));
            assert_eq!(panel.pad_shortcut(4), Some(KeyCode::KeyF));
            assert_eq!(panel.pad_shortcut(5), Some(KeyCode::KeyB));
            panel.report_feedback("EXPORT CANCELLED", "EXPORT ZRUŠEN");
            for i in [10, 13] { assert_eq!(panel.pad_lines()[i], panel.rows()[i]); }
            panel.show_updates(&crate::native_update::State::default(),true);
            assert_eq!(panel.pad_shortcut(4),Some(KeyCode::KeyA));
            assert_eq!(panel.pad_shortcut(8), Some(KeyCode::KeyW));
            assert!(panel.pad_lines()[11].starts_with("X "));
            assert!(panel.pad_lines()[12].starts_with("Y "));
            assert_eq!(panel.close(), Some(true));
            assert_eq!(panel.pad_shortcut(2), None);
        }
    }
}
