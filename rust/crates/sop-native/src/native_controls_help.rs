//! Keyboard help adapted from Source keyhelp to the controls actually installed
//! by the native host. Cached while open; no simulation, clock or saved state.
use sop_app::persistence::preferences::Lang;
pub const ROWS: usize = 15;
pub use sop_app::controls_help::{Context,Mode};
#[path="native_controls_help/emergency.rs"]
mod emergency;
mod controller;
pub(crate) use controller::pause_shortcut;
#[derive(Clone,Copy,PartialEq,Eq)]
enum Page { Controls, Credits, Authors, Services, Updates, CreditsPrivacy, ServicesPrivacy }
const _:()=assert!(std::mem::size_of::<Page>()==std::mem::size_of::<bool>());
pub struct Panel {
    open: bool,
    prior_pause: bool,
    page: Page,
    automatic_checks: bool,
    beacon: bool,
    bus_doors: bool,
    pistol: bool,
    gi_shortcut: Option<&'static str>,
    context: Option<Context>,
    lines: [String; ROWS],
}
impl Default for Panel {
    fn default() -> Self {
        Self {
            open: false,
            prior_pause: false,
            page: Page::Controls,
            automatic_checks: false,
            beacon: false,
            bus_doors: false,
            pistol: false,
            gi_shortcut: None,
            context: None,
            lines: std::array::from_fn(|_| String::with_capacity(96)),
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
        self.lines[1].push_str(t("C CREDITS AND SOURCE    W WEB SERVICES", "C ZDROJE A KÓD    W WEBOVÉ SLUŽBY"));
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
            _ => t("E ENTER / EXIT / INTERACT WHEN NEARBY", "E NASTOUPIT / VYSTOUPIT / PŘEDAT ZBLÍZKA"),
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
        if let Some(row)=emergency::row(matches!(context.mode,Mode::Car),beacon,context.streaming,context.lang==Lang::Cs){
            self.lines[5].clear();self.lines[5].push_str(row);
        }
        self.lines[6].push_str(match context.mode {
            Mode::TaxiBooking | Mode::Taxi | Mode::Tram | Mode::Bus | Mode::Funicular | Mode::Ferry =>
                t("V CYCLE VIEW", "V PŘEPNOUT POHLED"),
            Mode::Helicopter => "",
            _ => t("1 THIRD   2 OVERHEAD   3 FIRST   V CYCLE VIEW", "1 TŘETÍ OSOBA   2 SHORA   3 PRVNÍ   V PŘEPNOUT"),
        });
        self.lines[7].push_str(t(
            "CLICK LOOK  ESC RELEASE  RIGHT DRAG  WHEEL ZOOM",
            "KLIK POHLED  ESC UVOLNIT  TAH PRAVÝM  KOLO ZOOM",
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
            self.lines[5].push_str(t("AT A STOP HOLD SPACE TO WAIT", "NA ZASTÁVCE DRŽET MEZERNÍK PRO ČEKÁNÍ"));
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
                "HOLD F OR CLICK TO SHOOT    BULLETS NEVER HIT PEOPLE",
                "DR\u{17d}ET F NEBO KLIKNOUT PRO ST\u{158}ELBU    KULKY NEZAS\u{c1}HNOU LIDI",
            ));
        } else if context.radio {
            self.lines[11].push_str(t(
                "R NEXT   SHIFT R PREVIOUS   CLICK STATION NAME TO CHOOSE",
                "R DALŠÍ   SHIFT R PŘEDCHOZÍ   VÝBĚR KLIKNUTÍM NA NÁZEV STANICE",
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
        self.lines[14].push_str(t("ALT ENTER FULLSCREEN    F1 / ESC / P CLOSE HELP", "ALT ENTER CELÁ OBRAZOVKA    F1 / ESC / P ZAVŘÍT"));
        debug_assert!(self.lines.iter().all(|l| l.chars().count() <= 64));
    }
    pub fn credits_open(&self) -> bool {
        self.open && self.page == Page::Credits
    }
    pub fn toggle_credits(&mut self) {
        let Some(context) = self.context else {
            return;
        };
        if self.page == Page::Credits {
            self.open(self.prior_pause, context, self.beacon, self.bus_doors);
            return;
        }
        self.page = Page::Credits;
        for (line, text) in self
            .lines
            .iter_mut()
            .zip(sop_app::credits::rows(context.lang))
        {
            line.clear();
            line.push_str(text);
        }
    }
    pub fn authors_open(&self) -> bool {
        self.open && self.page == Page::Authors
    }
    fn show_authors(&mut self) {
        let Some(context) = self.context else { return };
        self.page = Page::Authors;
        for (line, text) in self.lines.iter_mut().zip(sop_app::credits::authors(context.lang)) {
            line.clear();
            line.push_str(text);
        }
    }
    pub fn privacy_open(&self) -> bool {
        self.open && matches!(self.page, Page::CreditsPrivacy | Page::ServicesPrivacy)
    }
    fn toggle_privacy(&mut self) {
        let Some(context) = self.context else { return };
        self.page = match self.page {
            Page::Credits => Page::CreditsPrivacy,
            Page::Services => Page::ServicesPrivacy,
            Page::CreditsPrivacy => return self.toggle_credits(),
            Page::ServicesPrivacy => return self.toggle_services(),
            _ => return,
        };
        for (line, text) in self.lines.iter_mut().zip(crate::native_web_services::privacy(context.lang)) {
            line.clear();
            line.push_str(text);
        }
    }
    pub fn services_open(&self)->bool {self.open&&self.page==Page::Services}
    pub fn updates_open(&self)->bool{self.open&&self.page==Page::Updates}
    pub fn show_updates(&mut self,state:&crate::native_update::State, automatic: bool){
        if let Some(context)=self.context{self.page=Page::Updates;state.rows(&mut self.lines,context.lang==Lang::Cs);
            self.automatic_checks = automatic;
            self.lines[5].push_str(match (context.lang==Lang::Cs,automatic) {
                (true,true) => "A Automatické kontroly pro tuto relaci zapnuty",
                (true,false) => "A Automatické kontroly pro tuto relaci vypnuty",
                (false,true) => "A Automatic checks this session on",
                (false,false) => "A Automatic checks this session off",
            });}
    }
    pub fn toggle_services(&mut self){
        let Some(context)=self.context else{return;};
        if self.page==Page::Services {self.open(self.prior_pause,context,self.beacon,self.bus_doors);return;}
        self.page=Page::Services;
        for (line,text) in self.lines.iter_mut().zip(crate::native_web_services::rows(context.lang)){line.clear();line.push_str(text);}
    }
    pub fn show_controls(&mut self){if let Some(context)=self.context{self.open(self.prior_pause,context,self.beacon,self.bus_doors);}}
    pub fn accepts_link(&self,destination:Option<sop_app::credits::Destination>)->bool {
        use sop_app::credits::Destination;
        match destination {Some(Destination::Newsletter|Destination::Feedback)=>self.services_open(),Some(Destination::PublishedGame)=>self.updates_open(),Some(Destination::Credits|Destination::Source)=>self.credits_open(),Some(Destination::Artwork)=>self.authors_open(),Some(Destination::Audio)=>self.credits_open()||self.authors_open(),None=>false}
    }
    pub fn report_service_link(&mut self,destination:sop_app::credits::Destination,opened:bool){self.lines[13].clear();self.lines[13].push_str(destination.url());self.report_link(opened);}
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
    pub fn report_feedback(&mut self,en:&str,cs:&str){self.lines[10].clear();self.lines[10].push_str(if self.context.is_some_and(|c|c.lang==Lang::Cs){cs}else{en});self.lines[13].clear();self.lines[13].push_str(crate::native_feedback::PAGE);}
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
        (self.open&&match self.page{Page::Credits|Page::Authors=>matches!(row,11|12|14),Page::CreditsPrivacy|Page::ServicesPrivacy=>row==14,Page::Services=>matches!(row,1|2|5|6|8|14),Page::Updates=>matches!(row,5|11|12|14),Page::Controls=>matches!(row,1|14)}).then(||self.lines[row].as_str())
    }
    pub fn rows(&self) -> &[String] {
        &self.lines
    }
    pub fn status(&self) -> serde_json::Value {
        serde_json::json!({"open":self.open,"credits":self.credits_open(),"authors":self.authors_open(),"privacy":self.privacy_open(),"services":self.services_open(),"updates":self.updates_open(),"context":self.context,"rows":self.lines,"retained_bytes":std::mem::size_of::<Self>()+self.lines.iter().map(String::capacity).sum::<usize>()})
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
            ControlsHelpAction::Updates|ControlsHelpAction::ToggleWebChecks|ControlsHelpAction::CheckUpdates|ControlsHelpAction::OpenPublishedGame=>return self.version_notice_action(action),
            ControlsHelpAction::Authors => {
                anyhow::ensure!(self.controls_help.credits_open(), "open credits first");
                self.controls_help.show_authors();
                self.clear_play_input();
                return Ok(());
            }
            ControlsHelpAction::Privacy => {
                anyhow::ensure!(self.controls_help.credits_open() || self.controls_help.services_open()
                    || self.controls_help.privacy_open(), "open credits or web services first");
                self.controls_help.toggle_privacy();
                self.clear_play_input();
                return Ok(());
            }
            ControlsHelpAction::Services => {
                self.update_notice.leave_panel();
                anyhow::ensure!(self.controls_help.is_open(), "open help first");
                self.controls_help.toggle_services();
                self.clear_play_input();
                return Ok(());
            }
            ControlsHelpAction::PrepareFeedback=>{
                let result=self.export_native_feedback(None);
                if let Err(e)=&result{tracing::warn!(error=%e,"Native feedback export");self.controls_help.report_feedback("REPORT NOT SAVED - TRY AGAIN WHEN READY","ZPRÁVA NEULOŽENA - ZKUSTE TO ZNOVU");}
                return result;
            }
            ControlsHelpAction::OpenFeedback=>{
                anyhow::ensure!(self.controls_help.services_open(),"open web services first");
                if !self.feedback.exported{self.controls_help.report_feedback("F SAVE A NATIVE REPORT FIRST","NEJPRVE F ULOŽTE ZPRÁVU");return Ok(()); }
                let result=self.source_links.open(sop_app::credits::Destination::Feedback);self.controls_help.report_service_link(sop_app::credits::Destination::Feedback,result.is_ok());return result;
            }
            ControlsHelpAction::OpenNewsletter => {
                anyhow::ensure!(self.controls_help.services_open(), "open web services first");
                let result=self.source_links.open(sop_app::credits::Destination::Newsletter);
                self.controls_help.report_service_link(sop_app::credits::Destination::Newsletter,result.is_ok());
                return result;
            }
            ControlsHelpAction::Credits => {
                anyhow::ensure!(self.controls_help.is_open(), "open help first");
                self.update_notice.leave_panel();
                if self.controls_help.services_open()||self.controls_help.updates_open(){self.controls_help.show_controls();}else{self.controls_help.toggle_credits();}
                self.clear_play_input();
                return Ok(());
            }
            ControlsHelpAction::OpenCredits
            | ControlsHelpAction::OpenSource
            | ControlsHelpAction::OpenArtwork
            | ControlsHelpAction::OpenAudio => {
                let destination = match action {
                    ControlsHelpAction::OpenArtwork => sop_app::credits::Destination::Artwork,
                    ControlsHelpAction::OpenSource => sop_app::credits::Destination::Source,
                    ControlsHelpAction::OpenAudio => sop_app::credits::Destination::Audio,
                    _ => sop_app::credits::Destination::Credits,
                };
                anyhow::ensure!(self.controls_help.accepts_link(Some(destination)), "open the matching credits page first");
                let result = self.source_links.open(destination);
                self.controls_help.report_link(result.is_ok());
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
                panel.toggle_services();
                panel.show_controls();
                assert_eq!(panel.rows()[11].contains(" F "),armed);
                assert_eq!(panel.pad_lines()[11].contains(" RB "),armed);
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
                panel.toggle_services();
                panel.show_controls();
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
    #[test]
    fn service_page_preserves_the_original_pause_and_owns_only_its_shortcuts(){
        for prior in [false,true] {for lang in [Lang::En,Lang::Cs] {
            let mut panel=Panel::default();
            panel.open(prior,Context{mode:Mode::Foot,lang,streaming:true,photo:true,jobs:true,radio:false},false,false);
            let retained=panel.lines.iter().map(String::capacity).sum::<usize>();
            assert!(panel.pointer_footer(1).unwrap().contains("W "));
            panel.toggle_services();assert!(panel.services_open());assert!(!panel.credits_open());
            assert!(panel.accepts_link(Some(sop_app::credits::Destination::Newsletter)));
            assert!(!panel.accepts_link(Some(sop_app::credits::Destination::Source)));
            assert_eq!(panel.pointer_footer(2),Some(panel.lines[2].as_str()));assert!(panel.pointer_footer(6).unwrap().starts_with("F "));assert!(panel.pointer_footer(8).unwrap().starts_with("B "));assert!(panel.pointer_footer(13).is_none());
            panel.report_link(false);assert!(panel.lines[10].contains(if lang==Lang::Cs{"NELZE"}else{"COULD NOT"}));
            assert_eq!(panel.lines[13],sop_app::credits::Destination::Newsletter.url());
            panel.report_feedback("EXPORT CANCELLED","EXPORT ZRUŠEN");assert_eq!(panel.lines[13],crate::native_feedback::PAGE);
            panel.report_service_link(sop_app::credits::Destination::Feedback,false);assert!(panel.accepts_link(Some(sop_app::credits::Destination::Feedback)));
            panel.toggle_credits();assert!(panel.credits_open());assert!(!panel.services_open());
            panel.toggle_services();assert!(panel.services_open());
            assert!(panel.pointer_footer(5).unwrap().starts_with("U "));
            panel.show_updates(&crate::native_update::State::default(),false);assert!(panel.pointer_footer(5).unwrap().starts_with("A "));assert!(panel.updates_open());
            assert!(panel.accepts_link(Some(sop_app::credits::Destination::PublishedGame)));
            assert!(!panel.accepts_link(Some(sop_app::credits::Destination::Newsletter)));
            assert!(panel.pointer_footer(11).unwrap().starts_with("R "));
            assert!(panel.pointer_footer(12).unwrap().starts_with("B "));
            panel.report_link(false);assert_eq!(panel.lines[13],sop_app::credits::Destination::PublishedGame.url());
            panel.show_controls();assert!(!panel.services_open()&&!panel.credits_open());
            assert_eq!(panel.lines.iter().map(String::capacity).sum::<usize>(),retained,"same prepaid panel rows; no new form owner");
            assert_eq!(panel.close(),Some(prior));assert!(!panel.is_open());
        }}
    }
}
