//! Keyboard help adapted from Source keyhelp to the controls actually installed
//! by the native host. Cached while open; no simulation, clock or saved state.
use sop_app::persistence::preferences::Lang;
pub const ROWS: usize = 15;
#[derive(Clone, Copy, Debug, serde::Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Mode {
    Foot,
    Car,
    Fire,
    Bike,
    Moto,
    Tram,
    Funicular,
    Ferry,
    Boat,
}
#[derive(Clone, Copy, Debug, serde::Serialize)]
pub struct Context {
    pub mode: Mode,
    pub lang: Lang,
    pub streaming: bool,
    pub photo: bool,
    pub jobs: bool,
    pub radio: bool,
}
pub struct Panel {
    open: bool,
    prior_pause: bool,
    credits: bool,
    context: Option<Context>,
    lines: [String; ROWS],
}
impl Default for Panel {
    fn default() -> Self {
        Self {
            open: false,
            prior_pause: false,
            credits: false,
            context: None,
            lines: std::array::from_fn(|_| String::with_capacity(96)),
        }
    }
}
impl Panel {
    pub fn is_open(&self) -> bool {
        self.open
    }
    pub fn open(&mut self, paused: bool, context: Context) {
        self.prior_pause = paused;
        self.credits = false;
        self.context = Some(context);
        self.open = true;
        let t = |en, cs| if context.lang == Lang::Cs { cs } else { en };
        for line in &mut self.lines {
            line.clear();
        }
        self.lines[1].push_str(t("C CREDITS AND SOURCE CODE", "C ZDROJE A ZDROJOVÝ KÓD"));
        let mode = match context.mode {
            Mode::Foot => t("ON FOOT", "PĚŠKY"),
            Mode::Car | Mode::Fire => t("DRIVING", "V AUTĚ"),
            Mode::Bike => t("CYCLING", "NA KOLE"),
            Mode::Moto => t("RIDING", "NA MOTORCE"),
            Mode::Tram => t("TRAM PASSENGER", "CESTUJICI TRAMVAJE"),
            Mode::Funicular => t("FUNICULAR PASSENGER", "CESTUJICI LANOVKY"),
            Mode::Boat => t("PEDAL / SWAN BOAT", "ŠLAPADLO / LABUŤ"),
            Mode::Ferry => t("FERRY PASSENGER", "CESTUJICI PRIVOZU"),
        };
        self.lines[0].push_str(t("KEYBOARD CONTROLS - ", "OVLÁDÁNÍ KLÁVESNICÍ - "));
        self.lines[0].push_str(mode);
        self.lines[2].push_str(match context.mode {
            Mode::Boat => t("W / S PEDAL / REVERSE", "W / S ŠLAPAT / COUVAT"),
            Mode::Tram => t("W / S SELECT A DESTINATION", "W / S VYBRAT CIL"),
            Mode::Funicular | Mode::Ferry => t("SHIFT SPEED UP THE RIDE", "SHIFT ZRYCHLIT JIZDU"),
            Mode::Foot => t(
                "W / S WALK    A / D MOVE OR TURN",
                "W / S CHŮZE    A / D POHYB NEBO OTOČENÍ",
            ),
            Mode::Car | Mode::Fire => t(
                "W ACCELERATE    S BRAKE / HOLD TO REVERSE",
                "W PLYN    S BRZDIT / DRŽET PRO COUVÁNÍ",
            ),
            Mode::Bike => t(
                "W PEDAL    S BRAKE / REVERSE",
                "W ŠLAPAT    S BRZDIT / COUVAT",
            ),
            Mode::Moto => t(
                "W THROTTLE    S BRAKE / REVERSE",
                "W PLYN    S BRZDIT / COUVAT",
            ),
        });
        self.lines[3].push_str(if matches!(context.mode, Mode::Foot) {
            t(
                "SHIFT RUN    SPACE JUMP / OPEN PARACHUTE",
                "SHIFT BĚH    MEZERNÍK SKOK / OTEVŘÍT PADÁK",
            )
        } else {
            t(
                "A / D STEER    SPACE HANDBRAKE / BRAKE",
                "A / D ŘÍZENÍ    MEZERNÍK RUČNÍ BRZDA / BRZDA",
            )
        });
        self.lines[4].push_str(t(
            "E ENTER / EXIT / INTERACT WHEN NEARBY",
            "E NASTOUPIT / VYSTOUPIT / PŘEDAT ZBLÍZKA",
        ));
        if matches!(context.mode, Mode::Car | Mode::Fire) && context.streaming {
            self.lines[5].push_str(t(
                "HOLD SHIFT: LANE ASSIST; A / D PICK NEXT TURN",
                "DRŽET SHIFT: ASISTENT; A / D DALŠÍ ODBOČENÍ",
            ));
        }
        if matches!(context.mode, Mode::Fire) {
            self.lines[5].clear();
            self.lines[5].push_str(t(
                "HOLD F WATER CANNON    X LIGHTS / SIREN",
                "DRŽET F VODNÍ DĚLO    X MAJÁKY / SIRÉNA",
            ));
        }
        self.lines[6].push_str(t(
            "1 THIRD PERSON    2 OVERHEAD    3 FIRST PERSON",
            "1 TŘETÍ OSOBA    2 SHORA    3 PRVNÍ OSOBA",
        ));
        self.lines[7].push_str(t(
            "DRAG RIGHT MOUSE TO LOOK; WHEEL ZOOMS OVERHEAD",
            "PRAVÁ MYŠ OTÁČÍ POHLED; KOLEČKO PŘIBLIŽUJE SHORA",
        ));
        self.lines[8].push_str(if context.photo {
            t(
                "C PHOTO MODE    N MAP / PICK A DESTINATION",
                "C FOTOREŽIM    N MAPA / VOLBA CÍLE",
            )
        } else if context.streaming {
            t("N MAP / PICK A DESTINATION", "N MAPA / VOLBA CÍLE")
        } else {
            t("C CENTRE CAMERA", "C VYSTŘEDIT KAMERU")
        });
        if matches!(context.mode, Mode::Tram) {
            self.lines[3].clear();
            self.lines[3].push_str(t(
                "SHIFT SPEED UP THE WHOLE WORLD",
                "SHIFT ZRYCHLIT CELY SVET",
            ));
            self.lines[4].clear();
            self.lines[4].push_str(t(
                "E REQUEST STOP / GET OFF   B BUY A TICKET",
                "E POZADAT O ZASTAVENI / VYSTOUPIT   B JIZDENKA",
            ));
        }
        if context.jobs {
            self.lines[9].push_str(t(
                "J JOBS    K ANOTHER OFFER    ENTER ANSWER PHONE",
                "J ZAKÁZKY    K DALŠÍ NABÍDKA    ENTER ODPOVĚDĚT",
            ));
        }
        if matches!(context.mode, Mode::Boat) {
            self.lines[3].clear();
            self.lines[3].push_str(t("A / D TURN", "A / D ZATÁČET"));
            self.lines[4].clear();
            self.lines[4].push_str(t(
                "E GET OUT BY A REACHABLE BANK",
                "E VYSTOUPIT U PŘÍSTUPNÉHO BŘEHU",
            ));
        }
        if matches!(context.mode, Mode::Funicular | Mode::Ferry) {
            self.lines[3].clear();
            self.lines[3].push_str(t(
                "E GET OFF AT A STATION / LANDING",
                "E VYSTOUPIT VE STANICI",
            ));
            self.lines[4].clear();
            self.lines[4].push_str(t(
                "B TICKET / PAY   1-4 TICKET CHOICES WHEN ASKED",
                "B JIZDENKA / ZAPLATIT   1-4 VOLBA JIZDENKY",
            ));
        }
        self.lines[10].push_str(if context.streaming {
            t(
                "Q HORN / BELL WHEN RIDING    M SOUND ON / OFF",
                "Q KLAKSON / ZVONEK ZA JÍZDY    M ZAPNOUT ZVUK",
            )
        } else {
            t("P PAUSE    R RESET", "P PAUZA    R OBNOVIT")
        });
        if context.radio {
            self.lines[11].push_str(t(
                "R NEXT RADIO STATION    SHIFT R PREVIOUS",
                "R DALŠÍ STANICE RÁDIA    SHIFT R PŘEDCHOZÍ",
            ));
        }
        self.lines[12].push_str(t(
            "F5 SAVE    ESC PAUSE MENU    P PAUSE / RESUME",
            "F5 ULOŽIT    ESC NABÍDKA    P PAUZA / POKRAČOVAT",
        ));
        self.lines[13].push_str(t(
            "F10 SOUND SETTINGS    F11 FIRST-PERSON SETTINGS",
            "F10 NASTAVENÍ ZVUKU    F11 PRVNÍ OSOBA",
        ));
        self.lines[14].push_str(t("F1 / ESC / P CLOSE HELP", "F1 / ESC / P ZAVŘÍT NÁPOVĚDU"));
        debug_assert!(self.lines.iter().all(|l| l.chars().count() <= 64));
    }
    pub fn credits_open(&self) -> bool {
        self.open && self.credits
    }
    pub fn toggle_credits(&mut self) {
        let Some(context) = self.context else {
            return;
        };
        if self.credits {
            self.open(self.prior_pause, context);
            return;
        }
        self.credits = true;
        for (line, text) in self
            .lines
            .iter_mut()
            .zip(sop_app::credits::rows(context.lang))
        {
            line.clear();
            line.push_str(text);
        }
    }
    pub fn report_link(&mut self, opened: bool) {
        let cs = self.context.is_some_and(|c| c.lang == Lang::Cs);
        self.lines[10].clear();
        self.lines[10].push_str(match (opened, cs) {
            (true, true) => "ODKAZ OTEVŘEN V PROHLÍŽEČI",
            (true, false) => "OPENED IN YOUR BROWSER",
            (false, true) => "PROHLÍŽEČ NELZE OTEVŘÍT - ADRESA JE NÍŽE",
            (false, false) => "COULD NOT OPEN BROWSER - ADDRESS BELOW",
        });
    }
    pub fn close(&mut self) -> Option<bool> {
        if !self.open {
            return None;
        }
        self.open = false;
        Some(self.prior_pause)
    }
    pub fn dismiss(&mut self) {
        self.open = false;
    }
    pub fn pointer_footer(&self,row:usize)->Option<&str>{
        (self.open&&if self.credits{matches!(row,11|12|14)}else{matches!(row,1|14)}).then(||self.lines[row].as_str())
    }
    pub fn rows(&self) -> &[String] {
        &self.lines
    }
    pub fn status(&self) -> serde_json::Value {
        serde_json::json!({"open":self.open,"credits":self.credits_open(),"context":self.context,"rows":self.lines,"retained_bytes":std::mem::size_of::<Self>()+self.lines.iter().map(String::capacity).sum::<usize>()})
    }
}

impl crate::App {
    pub(super) fn controls_help_action(
        &mut self,
        action: sop_app::mvp::ControlsHelpAction,
    ) -> anyhow::Result<()> {
        self.pointer.invalidate();
        use sop_app::mvp::ControlsHelpAction;
        match action {
            ControlsHelpAction::Credits => {
                anyhow::ensure!(self.controls_help.is_open(), "open help first");
                self.controls_help.toggle_credits();
                self.clear_play_input();
                return Ok(());
            }
            ControlsHelpAction::OpenCredits
            | ControlsHelpAction::OpenSource
            | ControlsHelpAction::OpenAudio => {
                anyhow::ensure!(self.controls_help.credits_open(), "open credits first");
                let destination = match action {
                    ControlsHelpAction::OpenSource => sop_app::credits::Destination::Source,
                    ControlsHelpAction::OpenAudio => sop_app::credits::Destination::Audio,
                    _ => sop_app::credits::Destination::Credits,
                };
                let result = self.source_links.open(destination);
                self.controls_help.report_link(result.is_ok());
                return result;
            }
            _ => {}
        }
        if self.controls_help.is_open() {
            if let Some(paused) = self.controls_help.close() {
                self.game.paused = paused;
            }
        } else if matches!(action, ControlsHelpAction::Toggle) {
            anyhow::ensure!(
                self.mvp.is_some()
                    && !self.exit_requested
                    && !self.menu_loading
                    && self.pending_restore.is_none()
                    && !self.audio_settings.is_open()
                    && !self.first_person_settings.is_open()
                    && !self.saved_games.is_open()
                    && !self.transfer.is_open()
                    && !self.transfer.busy()
                    && !self.weather.borrow().open
                    && !self.navigation_map.active()
                    && !self.photo.active()
                    && !self.metro_trip.active(),
                "controls help unavailable during another operation"
            );
            let mode = if self.boats.active() {
                Mode::Boat
            } else if self.ferries.active() {
                Mode::Ferry
            } else if self.funicular.active() {
                Mode::Funicular
            } else if self.tram_service.active() {
                Mode::Tram
            } else if !self.game.driving {
                Mode::Foot
            } else {
                match self.game.car.logical_key() {
                    "bike" => Mode::Bike,
                    "moto" => Mode::Moto,
                    "fire" => Mode::Fire,
                    _ => Mode::Car,
                }
            };
            let context = Context {
                mode,
                lang: self.pause_menu.status().language,
                streaming: self.options.stream,
                photo: self.photo_available(),
                jobs: self.missions.is_some()
                    && !(self.funicular.active() || self.ferries.active() || self.boats.active()),
                radio: self.game.driving
                    && self.game.car.two_wheel().is_none()
                    && self.radio.is_some(),
            };
            self.controls_help.open(self.game.paused, context);
            self.game.paused = true;
        } else {
            return Ok(());
        }
        self.clear_play_input();
        self.sync_audio_state();
        Ok(())
    }
}
