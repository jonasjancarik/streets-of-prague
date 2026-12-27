//! Keyboard help adapted from Source keyhelp to the controls actually installed
//! by the native host. Cached while open; no simulation, clock or saved state.
use sop_app::persistence::preferences::Lang;
pub const ROWS: usize = 16;
pub use sop_app::controls_help::{Context,Mode};
#[path="native_controls_help/emergency.rs"]
mod emergency;
mod controller;
#[path="native_controls_help/more.rs"]
mod more;
pub(crate) use controller::pause_shortcut;
#[derive(Clone,Copy,PartialEq,Eq)]
enum Page { Controls, More, Credits, Authors, Services, Updates, Privacy }
const _:()=assert!(std::mem::size_of::<Page>()==std::mem::size_of::<bool>());
pub struct Panel {
    open: bool,
    prior_pause: bool,
    page: Page,
    selected: usize,
    automatic_checks: bool,
    beacon: bool,
    bus_doors: bool,
    pistol: bool,
    gi_shortcut: Option<&'static str>,
    context: Option<Context>,
    lines: [String; ROWS],
    /// "CONTROLLER - ON FOOT", for the pad's own chart.
    pad_title: String,
}
impl Default for Panel {
    fn default() -> Self {
        Self {
            open: false,
            prior_pause: false,
            page: Page::Controls,
            selected: 0,
            automatic_checks: false,
            beacon: false,
            bus_doors: false,
            pistol: false,
            gi_shortcut: None,
            context: None,
            lines: std::array::from_fn(|_| String::with_capacity(96)),
            pad_title: String::with_capacity(64),
        }
    }
}
impl Panel {
    pub fn is_open(&self) -> bool {
        self.open
    }
    fn open(&mut self, paused: bool, context: Context, beacon:bool, bus_doors:bool) {
        self.bus_doors = bus_doors && context.mode == Mode::Car && !beacon;
        self.prior_pause = paused;
        self.page = Page::Controls;
        self.context = Some(context);
        self.beacon=beacon;
        self.open = true;
        let t = |en, cs| if context.lang == Lang::Cs { cs } else { en };
        for line in &mut self.lines {
            line.clear();
        }
        let mode = match context.mode {
            Mode::TaxiBooking => t("BOOKING A TAXI", "OBJEDNÁNÍ TAXI"),
            Mode::Taxi => t("TAXI PASSENGER", "CESTUJÍCÍ TAXI"),
            Mode::Helicopter => t("FLYING A HELICOPTER", "PILOTOVÁNÍ VRTULNÍKU"),
            Mode::Foot => t("ON FOOT", "PĚŠKY"),
            Mode::Car | Mode::Fire => t("DRIVING", "V AUTĚ"),
            Mode::Bike => t("CYCLING", "NA KOLE"),
            Mode::Moto => t("RIDING", "NA MOTORCE"),
            Mode::Tram => t("TRAM PASSENGER", "CESTUJÍCÍ TRAMVAJE"),
            Mode::TramDriver => t("DRIVING THE TRAM", "ŘÍZENÍ TRAMVAJE"),
            Mode::Bus => t("BUS PASSENGER", "CESTUJÍCÍ AUTOBUSU"),
            Mode::Funicular => t("FUNICULAR PASSENGER", "CESTUJÍCÍ LANOVKY"),
            Mode::Boat => t("PEDAL / SWAN BOAT", "ŠLAPADLO / LABUŤ"),
            Mode::Ferry => t("FERRY PASSENGER", "CESTUJÍCÍ PŘÍVOZU"),
        };
        self.lines[0].push_str(t("KEYBOARD CONTROLS - ", "OVLÁDÁNÍ KLÁVESNICÍ - "));
        self.lines[0].push_str(mode);
        self.pad_title.clear();
        self.pad_title.push_str(t("CONTROLLER - ", "OVLÁDÁNÍ OVLADAČEM - "));
        self.pad_title.push_str(mode);
        self.lines[2].push_str(match context.mode {
            Mode::TaxiBooking => t("1-3 CHOOSE A TAXI", "1-3 VYBRAT TAXI"),
            Mode::Taxi => t("1-0 DESTINATION    UP/DOWN + SPACE SELECT", "1-0 CÍL    NAHORU/DOLŮ + MEZERNÍK VYBRAT"),
            Mode::Helicopter => t("W / S FORWARD / BACK    A / D TURN", "W / S VPŘED / VZAD    A / D ZATÁČET"),
            Mode::Boat => t("W / S PEDAL / REVERSE", "W / S ŠLAPAT / COUVAT"),
            Mode::Tram | Mode::Bus => t("W EARLIER STOP    S LATER STOP", "W DŘÍVĚJŠÍ ZASTÁVKA    S POZDĚJŠÍ ZASTÁVKA"),
            Mode::TramDriver => t("W ACCELERATE    S BRAKE", "W ZRYCHLIT    S BRZDIT"),
            Mode::Funicular | Mode::Ferry => t("SHIFT SPEED UP THE RIDE", "SHIFT ZRYCHLIT JÍZDU"),
            Mode::Foot => t(
                "W / S WALK    A / D MOVE OR TURN",
                "W / S CHŮZE    A / D POHYB NEBO OTOČENÍ",
            ),
            Mode::Car | Mode::Fire => t(
                "W ACCELERATE    S BRAKE / REVERSE (HOLD)",
                "W PLYN    S BRZDIT / COUVAT (DRŽET)",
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
        self.lines[3].push_str(if context.mode == Mode::TaxiBooking {
            t("UP/DOWN SELECT    SPACE CONFIRM", "NAHORU/DOLŮ VYBRAT    MEZERNÍK POTVRDIT")
        } else if context.mode == Mode::Taxi {
            t("SHIFT SPEED UP THE RIDE", "SHIFT ZRYCHLIT JÍZDU")
        } else if context.mode == Mode::Helicopter {
            t("SPACE CLIMB    SHIFT DESCEND", "MEZERNÍK STOUPAT    SHIFT KLESAT")
        } else if matches!(context.mode, Mode::Foot) {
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
        self.lines[4].push_str(match context.mode {
            Mode::Helicopter => t("E EXIT WHEN LANDED OR JUMP OUT", "E VYSTOUPIT PO PŘISTÁNÍ NEBO VYSKOČIT"),
            Mode::TaxiBooking => t("T CLOSE TAXI MENU", "T ZAVŘÍT NABÍDKU TAXI"),
            Mode::Taxi => t("E GET OUT", "E VYSTOUPIT"),
            _ => t("E ENTER / EXIT / INTERACT", "E NASTOUPIT / VYSTOUPIT / AKCE"),
        });
        if self.bus_doors {
            self.lines[4].clear();
            self.lines[4].push_str(t(
                "E GET OUT    X OPEN / CLOSE DOORS AT A BUS STOP SIGN",
                "E VYSTOUPIT    X OTEVŘÍT / ZAVŘÍT DVEŘE U OZNAČNÍKU",
            ));
        }
        if matches!(context.mode, Mode::Car | Mode::Fire) && context.streaming {
            self.lines[5].push_str(t(
                "SHIFT LANE ASSIST (HOLD)    A / D PICK NEXT TURN",
                "SHIFT ASISTENT (DRŽET)    A / D DALŠÍ ODBOČENÍ",
            ));
        }
        if matches!(context.mode, Mode::Fire) {
            self.lines[5].clear();
            self.lines[5].push_str(t(
                "F WATER CANNON (HOLD)    X LIGHTS / SIREN",
                "F VODNÍ DĚLO (DRŽET)    X MAJÁKY / SIRÉNA",
            ));
        }
        if let Some(row)=emergency::row(matches!(context.mode,Mode::Car),beacon,context.streaming,context.lang==Lang::Cs){
            self.lines[5].clear();self.lines[5].push_str(row);
        }
        self.lines[6].push_str(match context.mode {
            Mode::TaxiBooking | Mode::Taxi | Mode::Tram | Mode::Bus | Mode::Funicular | Mode::Ferry =>
                t("V NEXT VIEW", "V DALŠÍ POHLED"),
            Mode::Helicopter => "",
            _ => t("1 THIRD PERSON   2 FROM ABOVE   3 FIRST PERSON   V NEXT VIEW", "1 TŘETÍ OSOBA   2 SHORA   3 PRVNÍ OSOBA   V DALŠÍ POHLED"),
        });
        self.lines[7].push_str(t(
            "CLICK LOOK AROUND  ESC FREE MOUSE  RIGHT DRAG TURN  WHEEL ZOOM",
            "KLIK ROZHLÍŽENÍ  ESC UVOLNIT MYŠ  TAH OTÁČENÍ  KOLO ZOOM",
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
        if matches!(context.mode, Mode::Foot) && context.streaming {
            self.lines[5].push_str(t("SPACE WAIT AT A STOP (HOLD)", "MEZERNÍK ČEKAT NA ZASTÁVCE (DRŽET)"));
        }
        if matches!(context.mode, Mode::TramDriver) {
            self.lines[3].clear();
            self.lines[3].push_str(t("A / D CHOOSE TURN    SPACE HARD BRAKE", "A / D ZVOLIT SMĚR    MEZERNÍK PRUDCE BRZDIT"));
            self.lines[4].clear();
            self.lines[4].push_str(t("X DOORS AT STOP    Q BELL    E GET OFF", "X DVEŘE V ZASTÁVCE    Q ZVONEK    E VYSTOUPIT"));
        }
        if matches!(context.mode, Mode::Tram | Mode::Bus) {
            self.lines[3].clear();
            self.lines[3].push_str(t(
                "SHIFT SPEED UP THE WHOLE WORLD",
                "SHIFT ZRYCHLIT CELÝ SVĚT",
            ));
            self.lines[4].clear();
            self.lines[4].push_str(if context.mode == Mode::Bus {
                t("E GET OFF    B BUY A TICKET", "E VYSTOUPIT    B KOUPIT JÍZDENKU")
            } else {
                t("E REQUEST STOP / GET OFF   B BUY A TICKET", "E POŽÁDAT O ZASTAVENÍ / VYSTOUPIT   B JÍZDENKA")
            });
            self.lines[5].push_str(t(
                "F TAKE OVER AS DRIVER    1-4 TICKET CHOICES WHEN ASKED",
                "F PŘEVZÍT ŘÍZENÍ    1-4 VOLBA JÍZDENKY PŘI VÝZVĚ",
            ));
        }
        if context.jobs && !matches!(context.mode, Mode::Tram | Mode::Bus) {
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
                "B JÍZDENKA / ZAPLATIT   1-4 VOLBA JÍZDENKY",
            ));
        }
        self.lines[10].push_str(if context.mode == Mode::Foot && context.streaming {
            t("T CALL / CANCEL TAXI    M SOUND ON / OFF", "T ZAVOLAT / ZRUŠIT TAXI    M ZAPNOUT / VYPNOUT ZVUK")
        } else if !matches!(context.mode, Mode::Car | Mode::Fire | Mode::Bike | Mode::Moto) {
            t("M SOUND ON / OFF", "M ZAPNOUT / VYPNOUT ZVUK")
        } else if context.streaming {
            t(
                "Q HORN / BELL WHEN RIDING    M SOUND ON / OFF",
                "Q KLAKSON / ZVONEK ZA JÍZDY    M ZAPNOUT ZVUK",
            )
        } else {
            t("P PAUSE    R RESET", "P PAUZA    R OBNOVIT")
        });
        if self.pistol && context.mode==Mode::Foot {
            self.lines[11].push_str(t(
                "F SHOOT (HOLD OR CLICK)    BULLETS NEVER HIT PEOPLE",
                "F STŘÍLET (DRŽET NEBO KLIK)    KULKY NEZASÁHNOU LIDI",
            ));
        } else if context.radio {
            self.lines[11].push_str(t(
                "R NEXT STATION   SHIFT R PREVIOUS   CLICK PICK A STATION",
                "R DALŠÍ STANICE   SHIFT R PŘEDCHOZÍ   KLIK VÝBĚR STANICE",
            ));
        }
        self.lines[12].push_str(if context.mode == Mode::Helicopter {
            t("EXIT BEFORE SAVING    ESC/P PAUSE    G QUALITY", "PŘED ULOŽENÍM VYSTOUPIT    ESC/P PAUZA    G KVALITA")
        } else {
            t("F5 SAVE  ESC/P PAUSE  SHIFT P WEATHER  G QUALITY", "F5 ULOŽIT  ESC/P PAUZA  SHIFT P POČASÍ  G KVALITA")
        });
        self.lines[13].push_str(t(
            "F10 SOUND SETTINGS    F11 FIRST-PERSON SETTINGS",
            "F10 NASTAVENÍ ZVUKU    F11 PRVNÍ OSOBA",
        ));
        if let Some(key) = self.gi_shortcut {
            self.lines[13].push_str(key);
        }
        self.lines[more::FOOTER_ROW].push_str(t("ALT ENTER FULLSCREEN    ESC BACK", "ALT ENTER CELÁ OBRAZOVKA    ESC ZPĚT"));
        debug_assert!(self.lines.iter().all(|l| l.chars().count() <= 64));
    }
    pub fn credits_open(&self) -> bool {
        self.open && self.page == Page::Credits
    }
    pub fn authors_open(&self) -> bool {
        self.open && self.page == Page::Authors
    }
    pub fn privacy_open(&self) -> bool {
        self.open && self.page == Page::Privacy
    }
    pub fn services_open(&self)->bool {self.open&&self.page==Page::Services}
    pub fn updates_open(&self)->bool{self.open&&self.page==Page::Updates}
    /// The key chart itself. Every other page belongs to the More tab.
    pub fn chart_open(&self) -> bool { self.open && self.page == Page::Controls }
    pub fn below_more(&self) -> bool { self.open && !matches!(self.page, Page::Controls | Page::More) }
    pub fn page_number(&self) -> u64 { self.page as u64 }
    pub fn accepts_link(&self,destination:Option<sop_app::credits::Destination>)->bool {
        use sop_app::credits::Destination;
        match destination {Some(Destination::Newsletter|Destination::Feedback)=>self.services_open(),Some(Destination::PublishedGame)=>self.updates_open(),Some(Destination::Credits|Destination::Source)=>self.credits_open(),Some(Destination::Artwork)=>self.authors_open(),Some(Destination::Audio)=>self.credits_open()||self.authors_open(),None=>false}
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
    pub fn rows(&self) -> &[String] {
        &self.lines
    }
    pub fn status(&self) -> serde_json::Value {
        serde_json::json!({"open":self.open,"credits":self.credits_open(),"authors":self.authors_open(),"privacy":self.privacy_open(),"services":self.services_open(),"updates":self.updates_open(),"more":self.open&&self.page==Page::More,"selected":self.selected,"choice":self.chosen(),"context":self.context,"rows":self.lines,"retained_bytes":std::mem::size_of::<Self>()+self.lines.iter().map(String::capacity).sum::<usize>()})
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
            ControlsHelpAction::Updates if self.controls_help.updates_open() => return self.controls_help_action(ControlsHelpAction::More),
            ControlsHelpAction::Updates|ControlsHelpAction::ToggleWebChecks|ControlsHelpAction::CheckUpdates|ControlsHelpAction::OpenPublishedGame=>return self.version_notice_action(action),
            ControlsHelpAction::More | ControlsHelpAction::Credits | ControlsHelpAction::Services
            | ControlsHelpAction::Privacy | ControlsHelpAction::Authors => {
                anyhow::ensure!(self.controls_help.is_open(), "open help first");
                self.update_notice.leave_panel();
                // Asking for the page on show leads back to the list.
                let help = &mut self.controls_help;
                let page = match action {
                    ControlsHelpAction::Credits if !help.credits_open() => Page::Credits,
                    ControlsHelpAction::Services if !help.services_open() => Page::Services,
                    ControlsHelpAction::Privacy if !help.privacy_open() => Page::Privacy,
                    ControlsHelpAction::Authors if !help.authors_open() => Page::Authors,
                    _ => Page::More,
                };
                help.show(page);
                self.clear_play_input();
                return Ok(());
            }
            ControlsHelpAction::Up | ControlsHelpAction::Down => {
                self.controls_help.step(matches!(action, ControlsHelpAction::Down));
                return Ok(());
            }
            ControlsHelpAction::Activate => return match self.controls_help.chosen() {
                Some(chosen) => self.controls_help_action(chosen),
                None => Ok(()),
            },
            ControlsHelpAction::Back if self.controls_help.back() => {
                self.update_notice.leave_panel();
                self.clear_play_input();
                return Ok(());
            }
            ControlsHelpAction::PrepareFeedback=>{
                let result=self.export_native_feedback(None);
                if let Err(e)=&result{tracing::warn!(error=%e,"Native feedback export");self.controls_help.report("The report wasn't saved. Try again.","Zpráva se neuložila. Zkuste to znovu.");}
                return result;
            }
            ControlsHelpAction::OpenFeedback if !self.feedback.exported => {
                anyhow::ensure!(self.controls_help.services_open(),"open feedback first");
                self.controls_help.report("Save a report first","Nejdřív uložte zprávu");
                self.controls_help.focus(0);
                return Ok(());
            }
            ControlsHelpAction::OpenCredits
            | ControlsHelpAction::OpenSource
            | ControlsHelpAction::OpenArtwork
            | ControlsHelpAction::OpenAudio
            | ControlsHelpAction::OpenFeedback
            | ControlsHelpAction::OpenNewsletter => {
                use sop_app::credits::Destination;
                let destination = match action {
                    ControlsHelpAction::OpenArtwork => Destination::Artwork,
                    ControlsHelpAction::OpenSource => Destination::Source,
                    ControlsHelpAction::OpenAudio => Destination::Audio,
                    ControlsHelpAction::OpenFeedback => Destination::Feedback,
                    ControlsHelpAction::OpenNewsletter => Destination::Newsletter,
                    _ => Destination::Credits,
                };
                anyhow::ensure!(self.controls_help.accepts_link(Some(destination)), "open the page with this link first");
                let result = self.source_links.open(destination);
                self.controls_help.report_link(destination, result.is_ok());
                return result;
            }
            _ => {}
        }
        if self.controls_help.is_open() {
            self.update_notice.leave_panel();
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
            let mode = if self.player_air.active() {
                Mode::Helicopter
            } else if self.taxi.choosing_firm() {
                Mode::TaxiBooking
            } else if self.taxi.riding() {
                Mode::Taxi
            } else if self.boats.active() {
                Mode::Boat
            } else if self.ferries.active() {
                Mode::Ferry
            } else if self.funicular.active() {
                Mode::Funicular
            } else if self.tram_service.driving() {
                Mode::TramDriver
            } else if self.tram_service.active() {
                Mode::Tram
            } else if self.bus_service.active() {
                Mode::Bus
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
                jobs: self.missions.is_some() && !matches!(mode,Mode::Tram|Mode::Bus|Mode::Helicopter|Mode::Taxi|Mode::TaxiBooking)
                    && !(self.funicular.active() || self.ferries.active() || self.boats.active()),
                radio: self.game.driving
                    && self.game.car.two_wheel().is_none()
                    && self.radio.is_some(),
            };
            // Same actual owned/unburnt Source body predicates as the installed
            // X handlers. None is a valid initial beacon state, not incapacity.
            let beacon=self.game.driving&&self.player_vehicle.city_id().is_some()
                &&self.game.car.burnt!=Some(true)
                &&(sop_core::traffic::CityVehicle::supported_ambulance_body(&self.game.car)
                    ||sop_core::traffic::CityVehicle::supported_police_body(&self.game.car)
                    ||sop_core::traffic::CityVehicle::supported_fire_body(&self.game.car));
            let doors = self.options.stop_waiting && self.game.driving
                && self.player_vehicle.city_id().is_some()
                && sop_core::traffic::CityVehicle::supported_bus_body(&self.game.car);
            self.controls_help.pistol=self.pistol.armed;
            self.controls_help.gi_shortcut = (context.streaming && self.options.source_atmosphere)
                .then_some(if self.options.developer_pistol { "    SHIFT+F9 GI" } else { "    F9 GI" });
            self.controls_help.open(self.game.paused, context, beacon, doors);
            self.game.paused = true;
        } else {
            return Ok(());
        }
        self.clear_play_input();
        self.sync_audio_state();
        Ok(())
    }
}

#[cfg(test)]
mod service_tests {
    use super::*;
    #[test]
    fn optional_shooting_help_tracks_mode_and_page_return(){
        for lang in [Lang::Cs,Lang::En]{
            let mut panel=Panel::default();
            let mut context=Context{lang,mode:Mode::Foot,jobs:true,streaming:true,photo:true,radio:false};
            for armed in [false,true,false] {
                panel.pistol=armed;
                panel.open(false,context,false,false);
                assert_eq!(panel.rows()[11].starts_with("F "),armed);
                assert_eq!(panel.pad_lines()[11].starts_with("RB "),armed);
            }
            panel.pistol=true;
            context.mode=Mode::Car;
            context.radio=true;
            panel.open(false,context,false,false);
            assert!(panel.pad_lines()[11].starts_with("L3 "));
            assert!(panel.rows()[11].starts_with("R "));
        }
    }
    #[test]
    fn driver_door_hints_survive_help_pages_without_leaking_to_the_next_vehicle() {
        let mut panel = Panel::default();
        for lang in [Lang::Cs, Lang::En] {
            let context = Context {lang, mode:Mode::Car, jobs:true, streaming:true, photo:true, radio:true};
            for doors in [true, false] {
                panel.open(false, context, false, doors);
                assert_eq!(panel.rows()[4].contains("X "), doors);
                assert_eq!(panel.pad_lines()[6].contains("R3 "), doors);
                assert!(panel.rows()[5].contains("SHIFT"));
                assert!(panel.pad_lines()[5].contains("LB "));
                assert!(panel.rows().iter().all(|l| l.len() <= 96 && l.chars().count() <= 64));
            }
        }
    }
    #[test]
    fn transit_help_distinguishes_driving_and_passenger_controls() {
        let mut panel=Panel::default();
        let capacity=panel.lines.iter().map(String::capacity).sum::<usize>();
        for lang in [Lang::Cs,Lang::En] {
            for mode in [Mode::Bus,Mode::Tram,Mode::TramDriver] {
                let driver=mode==Mode::TramDriver;
                panel.open(false,Context{lang,mode,jobs:true,streaming:true,photo:true,radio:false},false,false);
                assert_eq!(panel.lines[4].contains("X "),driver);
                assert_eq!(panel.lines[9].contains("J "),driver);
                assert_eq!(panel.lines[5].starts_with("F "),!driver);
                assert_eq!(panel.lines[5].contains("1-4"),!driver);
                assert!(panel.lines[0].ends_with(&mode.title(lang).to_uppercase()));
                assert!(panel.lines.iter().all(|l|l.chars().count()<=64));
                assert_eq!(panel.lines.iter().map(String::capacity).sum::<usize>(),capacity);
            }
        }
    }
}
