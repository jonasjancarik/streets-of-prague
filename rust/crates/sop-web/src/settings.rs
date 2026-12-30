//! Browser adapter for the shared Source Settings rows (sop_app::settings).
//! Source main.ts: Escape pauses the game by opening Settings. This host applies
//! Camera view (Source `playerView`), the First-person controls (Source
//! `firstPersonOptions`, a nested page with the shared sop_app::first_person
//! rows) and, where it draws a minimap, Minimap (Source `minimap`). Every other
//! row the shared panel lists shows its stored value and an explicit gate: the
//! browser applies glow and driving motion with the prepared HDR/depth kit.
//! Sharpness stages the shared resolution target and commits maxRatio only
//! after acknowledgement; canvas/HUD/input remain at physical window DPR.
//! Ambient shading stages the genuine shared GTAO kit and replacement target
//! before committing its existing graphics/graphicsCustom Source keys. Wet-street
//! reflections remain gated; their stored values stay opaque.
//! Sound (Source's Sound tab: Sound, Car radio, Noise cancelling, Mixer) is a
//! sibling page of the main rows, as Source keeps it on its own tab, with the
//! shared sop_app::sound_settings rows. Car radio is editable while the
//! browser radio owner (`crate::radio`, the shared Source controller) exists:
//! its choice goes to that owner as Source `sound.setRadio` -> `radio.set`,
//! which stores the intent itself; before sound starts the row keeps its
//! stored value read-only. Source `settingsTab` chooses which page opens.
//! Game (Source's Game tab) holds Source's Weather row (shared
//! sop_app::weather_settings): Changing or a kind, applied by the host to the
//! one Core Weather. It is saved with the game, never as a preference.
//! Preferences are never part of the opaque Source save data.
use sop_app::first_person::{self, Row as FirstPersonRow};
use sop_app::persistence::preferences::{Bus, SettingsTab};
use sop_app::persistence::{
    Storage,
    graphics::{AUTO_TIER, Effective, PopulationEdit, PopulationKind},
    preferences::{
        FirstPersonPrefs, LoadContext, PersistenceOutcome, PreferenceEdit, Preferences, SourceView,
        ViewFlags,
    },
};
use sop_app::settings::{Action, Edit, Graphics, Key, Panel, Row, Save, Snapshot, Supports};
use sop_app::sound_settings::{self as sound, Output};
use sop_app::weather_settings as weather;
use sop_core::play::View;

/// What the browser host can apply. `minimap`: the host draws a minimap
/// (the streamed Source world with the renderer's minimap capability).
pub fn supports(minimap: bool) -> Supports {
    Supports {
        manual_quality:false,automatic_quality:false,
        tunnels:false,
        crowd_density:false,traffic_density:false,
        roof_quality:false,canopy:false,light_fx:false,filtering:false,sharpness:false,textures:false,antialiasing:false,people_shadows:false,probe:false,
        first_person: true,
        crash_camera: false,
        motion_blur: false,
        minimap,
        glow: false,
        ambient: false,
        reflections: false,
        water: false,
        shadows:false,materials:false,street_detail:false,
    }
}

/// What the browser can sound (Settings > Sound): the car radio while its
/// owner exists (`radio`, also the Car radio bus producer); a
/// producer on Engine, Tyres, City and birds, Rain and wind, and Bangs.
/// Traffic around you only while the last passing update actually fed it
/// (`traffic_audio::fed`). Horns and sirens is NOT complete: traffic horns
/// and bicycle bells may play (`horns::fed`) and so may your own horn or
/// bell (`player_horn`, while the synth exists), shown by the row's partial
/// note and `status().sound.horns`, but there is no siren voice, so the
/// whole group stays unfed here. Trams have no browser producer.
pub fn sound_supports(traffic: Option<crate::traffic_audio::Outcome>, radio: bool) -> sound::Supports {
    let traffic = crate::traffic_audio::fed(traffic);
    let fed = |b: Bus| match b {
        Bus::Engine | Bus::Tyres | Bus::City | Bus::Weather | Bus::Bangs => true,
        Bus::Traffic => traffic,
        Bus::Radio => radio,
        Bus::Horns | Bus::Trams => false,
    };
    sound::Supports {
        radio,
        fed: sop_app::persistence::preferences::BUSES.map(fed),
    }
}
/// The Horns and sirens row note while any horn part plays: the Source
/// group label stays; the note says exactly which parts play (`player` is
/// your own horn/bell, `traffic` the traffic horns and bells). None while
/// neither plays (the panel's own "nothing plays" note stays).
fn horns_note(
    lang: sop_app::persistence::preferences::Lang,
    player: bool,
    traffic: bool,
) -> Option<&'static str> {
    let en = lang == sop_app::persistence::preferences::Lang::En;
    Some(match (player, traffic, en) {
        (true, true, true) => "YOUR HORN, TRAFFIC HORNS AND BICYCLE BELLS PLAY HERE - NO SIRENS YET",
        (true, true, false) => "Váš klakson, klaksony provozu a zvonky kol tu hrají - sirény zatím ne",
        (true, false, true) => "YOUR HORN AND BICYCLE BELL PLAY HERE - NO TRAFFIC HORNS OR SIRENS YET",
        (true, false, false) => "Váš klakson a zvonek kola tu hrají - klaksony provozu a sirény zatím ne",
        (false, true, true) => "HORNS AND BICYCLE BELLS PLAY HERE - NO SIRENS YET",
        (false, true, false) => "Klaksony a zvonky kol tu hrají - sirény zatím ne",
        (false, false, _) => return None,
    })
}

/// What a Settings input changed for the host to apply.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Applied {
    /// The camera to present (Source V/Camera view).
    pub view: Option<View>,
    /// Stored Source `sound`, `mix` or `anc` changed: re-apply the output.
    pub audio: bool,
    /// Settings > Game > Weather chose this: the host applies it to the one
    /// Core Weather (never a preference; Source keeps it in the saved game).
    pub weather: Option<weather::Choice>,
    /// A People/Moving cars chip or accepted Other number. The host preflights
    /// the actual City, commits its scalar, then calls `accept_population`
    /// (or `refuse_population`); nothing is stored before that.
    pub population: Option<PopulationEdit>,
}
/// The Source tab list this host presents, in Source order (Game first).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tab {
    /// Source's Game tab: its Weather row (saved games/difficulty/language
    /// rows stay with their own browser owners).
    Game,
    /// Display and Controls rows (Source Display/Controls tabs).
    Main,
    Sound,
}
impl Tab {
    pub fn parse(id: &str) -> Option<Self> {
        Some(match id {
            "game" => Self::Game,
            "main" => Self::Main,
            "sound" => Self::Sound,
            _ => return None,
        })
    }
}

pub struct Settings<S> {
    reload: bool,
    store: S,
    /// False when the browser refused storage: edits last this session only.
    persistent: bool,
    prefs: Preferences,
    panel: Panel,
    first_person: first_person::Panel,
    /// Settings > Sound, a sibling of the main page (Source's Sound tab).
    sound: sound::Panel,
    /// Settings > Game (Source's Game tab, its Weather row), a sibling page.
    game: bool,
    /// Platform reduce-motion request read by the page (`prefers-reduced-motion`);
    /// None where the browser reports no such setting.
    reduced_motion: Option<bool>,
    /// Cached only from the actual current renderer+target, never a stored claim.
    glow_ready: bool,
    motion_ready:bool,blur_asked_off:bool,
    ambient_ready:bool,ambient_asked:Option<u8>,ambient_pending:Option<u8>,ambient_refused:bool,
    post_asked:Option<bool>,
    textures_ready:bool,textures_active_half:Option<bool>,textures_refused:bool,
    shadow_ready:bool,shadow_quality:sop_render::shadow_quality::Quality,shadow_pending:Option<sop_app::persistence::graphics::ShadowEdit>,shadow_refused:Option<Row>,
    sharpness_ready:bool,sharpness_fixed:bool,sharpness_pending:Option<u8>,sharpness_refused:bool,
    last: Option<PersistenceOutcome>,
    /// The last passing-traffic update the host ran (None before the first):
    /// the only input for whether Traffic around you is fed.
    traffic: Option<crate::traffic_audio::Outcome>,
    /// The last accepted-step horn consumption (None before the first): with
    /// `traffic`, whether horns and bells play (never sirens).
    horns: Option<crate::foreground_audio::horns::Outcome>,
    /// The player's own horn/bell voice exists and its input is wired
    /// (`Audio::player_horn_ready`, set by the host each render frame).
    player_horn: bool,
    police_audio:bool,
    /// Some(a station is tuned) while the browser radio owner exists: Source
    /// `sound.radioOn` reads the Radio then, else the stored intent.
    radio: Option<bool>,
    /// A Car radio choice for the owner (Source setRadio -> radio.set).
    radio_request: Option<bool>,
    /// The actual City's accepted room/factors (None: no Source City here),
    /// refreshed by the host before every Settings read or input.
    population: Option<crate::traffic::Population>,
    /// Why the City cannot take a paused People/Moving cars scalar now (None: it can).
    population_gate: Option<&'static str>,
    population_refused: Option<Row>,
}

pub fn key(name: &str) -> Option<Key> {
    Some(match name {
        "up" => Key::Up,
        "down" => Key::Down,
        "left" => Key::Left,
        "right" => Key::Right,
        "activate" => Key::Activate,
        _ => return None,
    })
}
pub fn first_person_row(name: &str) -> Option<FirstPersonRow> {
    Some(match name {
        "fov" => FirstPersonRow::FieldOfView,
        "sensitivity" => FirstPersonRow::LookSensitivity,
        "motion" => FirstPersonRow::WalkingCamera,
        _ => return None,
    })
}

impl<S: Storage> Settings<S> {
    /// Source i18n.ts/streetView.ts precedence: `?lang`, stored `lang`, then
    /// the browser language; `?vr/?tps/?fps` before a stored `playerView`.
    pub fn load(
        store: S,
        persistent: bool,
        lang_query: Option<&str>,
        host_language: &str,
        view_flags: ViewFlags,
    ) -> Self {
        let prefs = Preferences::load(
            &store,
            LoadContext {
                lang_query,
                host_language,
                view_flags,
            },
        );
        let mut panel = Panel::default();
        panel.set_language(prefs.lang);
        let mut first_person = first_person::Panel::default();
        first_person.set_language(prefs.lang);
        let mut sound = sound::Panel::default();
        sound.set_language(prefs.lang);
        Self {
            reload: false,
            store,
            persistent,
            prefs,
            panel,
            first_person,
            sound,
            game: false,
            reduced_motion: None,
            shadow_ready:false,shadow_quality:Default::default(),shadow_pending:None,shadow_refused:None,
            glow_ready:false,post_asked:None,textures_ready:false,textures_active_half:None,textures_refused:false,sharpness_ready:false,sharpness_fixed:false,sharpness_pending:None,sharpness_refused:false,motion_ready:false,blur_asked_off:false,ambient_ready:false,ambient_asked:None,ambient_pending:None,ambient_refused:false,
            last: None,
            traffic: None,
            horns: None,
            player_horn: false,police_audio:false,
            radio: None,
            radio_request: None,
            population: None,
            population_gate: Some("no Source City"),
            population_refused: None,
        }
    }
    /// The host's actual City snapshot and its live-edit preflight result.
    pub fn set_population(&mut self, accepted: Option<crate::traffic::Population>, gate: Result<(), &'static str>) {
        self.population = accepted;
        self.population_gate = gate.err();
    }
    /// What the canonical Source Custom write would make effective. Refuses
    /// a change that would also switch other, unprepared consumers.
    pub fn population_inputs(&self, edit: PopulationEdit) -> Result<Effective, &'static str> {
        if self.sharpness_pending.is_some() || self.ambient_pending.is_some() {
            return Err("another graphics change is preparing");
        }
        let old = self.prefs.graphics.effective()?;
        let next = self.prefs.graphics.with_population(edit)?.effective()?;
        let mut compared = next;
        compared.tier = old.tier;
        match edit.kind {
            PopulationKind::Crowd => compared.crowd = old.crowd,
            PopulationKind::Traffic => compared.traffic = old.traffic,
        }
        if compared != old {
            return Err("stored Custom requires other unprepared consumers; current population kept");
        }
        Ok(next)
    }
    /// After the actual City committed: Source's caught graphics/graphicsCustom
    /// write; unrelated opaque Custom members are preserved by the shared codec.
    pub fn accept_population(&mut self, edit: PopulationEdit) {
        self.population_refused = None;
        self.edit(PreferenceEdit::Population(edit));
    }
    /// Held/failed request: accepted values and stored preferences untouched.
    pub fn refuse_population(&mut self, kind: PopulationKind) {
        self.population_refused = Some(match kind {
            PopulationKind::Crowd => Row::CrowdDensity,
            PopulationKind::Traffic => Row::TrafficDensity,
        });
    }
    /// The numeric Other field owns keyboard text while it is focused.
    /// Same accepted/fallback Source inputs as the existing browser consumers;
    /// this does not unlock or rewrite an unprepared quality preset.
    pub fn metro_few_reach(&self)->f64{self.prefs.graphics.effective().unwrap_or_else(|_|AUTO_TIER.settings()).street.few_reach}
    pub fn population_entry_active(&self) -> bool {
        self.panel.population_entry_active()
    }
    /// Digits, decimal point or Czech comma into the fixed 32-byte field.
    pub fn population_text(&mut self, text: &str) -> bool {
        self.panel.population_text(text)
    }
    pub fn population_backspace(&mut self) -> bool {
        self.panel.population_backspace()
    }
    /// Pointer selection of a main-page row; cancels an open Other field
    /// instead of moving through it (no stale row can apply).
    pub fn pointer_focus(&mut self, item: usize) -> bool {
        !self.sound.is_open() && !self.first_person.is_open() && !self.game && self.panel.pointer_focus(item)
    }
    pub fn set_glow_ready(&mut self,ready:bool,asked:Option<bool>){self.glow_ready=ready;self.post_asked=asked;}
    pub fn set_motion_ready(&mut self,ready:bool,asked_off:bool){self.motion_ready=ready;self.blur_asked_off=asked_off;}
    pub fn motion_blur(&self)->bool{self.prefs.motion_blur&&!self.blur_asked_off}
    pub fn gun_difficulty(&self)->sop_core::police::GunDifficulty{self.prefs.difficulty}
    pub fn set_ambient_ready(&mut self,ready:bool,asked:Option<u8>){self.ambient_ready=ready;self.ambient_asked=asked;}
    pub fn ambient(&self)->u8{self.ambient_asked.unwrap_or(self.prefs.graphics.drawn().ao)}
    pub fn pending_ambient(&self)->Option<u8>{self.ambient_pending}
    pub fn finish_ambient(&mut self,level:u8,accepted:bool){
        if self.ambient_pending!=Some(level){return;}self.ambient_pending=None;self.ambient_refused = !accepted;
        if accepted{self.edit(PreferenceEdit::GraphicsCustom(sop_app::persistence::graphics::CustomEdit{post:None,ao:Some(level)}));}
    }
    pub fn set_textures_ready(&mut self,ready:bool,active_half:Option<bool>){self.textures_ready=ready;self.textures_active_half=active_half;}
    pub fn requested_half(&self)->Option<bool>{self.prefs.graphics.texture_choice()}
    fn textures(&mut self,half:bool){
        let accepted=(||->Result<(),&'static str>{
            let old=self.prefs.graphics.effective()?;let next=self.prefs.graphics.with_textures(half).effective()?;
            let mut compared=next;compared.tier=old.tier;compared.half_textures=old.half_textures;
            if compared!=old{return Err("stored Custom requires other unprepared consumers; current pictures kept");}Ok(())
        })().is_ok();
        self.textures_refused = !accepted;if accepted{self.edit(PreferenceEdit::Textures(half));}
    }
    pub fn set_sharpness_ready(&mut self,ready:bool,fixed:bool){self.sharpness_ready=ready;self.sharpness_fixed=fixed;}
    pub fn set_shadow_ready(&mut self,ready:bool,q:sop_render::shadow_quality::Quality){self.shadow_ready=ready;self.shadow_quality=q;}
    pub fn pending_shadow(&self)->Option<sop_app::persistence::graphics::ShadowEdit>{self.shadow_pending}
    pub fn shadow_input(&self,edit:sop_app::persistence::graphics::ShadowEdit)->Result<sop_render::shadow_quality::Quality,&'static str>{
        let old=self.prefs.graphics.effective()?;let next=self.prefs.graphics.with_shadow(edit).effective()?;
        let mut compared=next;compared.tier=old.tier;compared.shadow_size=old.shadow_size;
        compared.shadow_blur=old.shadow_blur;compared.sun_every_frame=old.sun_every_frame;
        compared.lamp_map=old.lamp_map;compared.cars=old.cars;compared.soft_shadows=old.soft_shadows;
        if compared!=old{return Err("stored Custom requires other unprepared consumers; current shadows kept");}
        Ok(crate::shadows::quality(next))
    }
    pub fn finish_shadow(&mut self,edit:sop_app::persistence::graphics::ShadowEdit,accepted:bool){
        if self.shadow_pending!=Some(edit){return;}self.shadow_pending=None;
        self.shadow_refused=if accepted{None}else{Some(match edit{
            sop_app::persistence::graphics::ShadowEdit::SunSize(_)=>Row::SunSize,
            sop_app::persistence::graphics::ShadowEdit::Edges{..}=>Row::ShadowEdges,
            sop_app::persistence::graphics::ShadowEdit::EveryFrame(_)=>Row::SunUpdates,
            sop_app::persistence::graphics::ShadowEdit::LampSize(_)=>Row::LampSize,
            sop_app::persistence::graphics::ShadowEdit::LampLevel(_)=>Row::LampLevel})};
        if accepted{self.edit(PreferenceEdit::Shadows(edit));}
    }
    pub fn pending_sharpness(&self)->Option<u8>{self.sharpness_pending}
    pub fn sharpness_ratio(&self,chip:u8)->Result<f64,&'static str>{
        let old=self.prefs.graphics.effective()?;let next=self.prefs.graphics.with_sharpness(chip)?.effective()?;
        let mut compared=next;compared.tier=old.tier;compared.max_ratio=old.max_ratio;
        if compared!=old{return Err("stored Custom requires other unprepared consumers; current sharpness kept");}Ok(next.max_ratio)
    }
    pub fn finish_sharpness(&mut self,chip:u8,accepted:bool){
        if self.sharpness_pending!=Some(chip){return;}self.sharpness_pending=None;self.sharpness_refused = !accepted;
        if accepted{self.edit(PreferenceEdit::Sharpness(chip));}
    }
    /// Source WEATHER_DETAIL follows canonical cached Global Look.
    pub fn weather_detail(&self)->bool{self.prefs.graphics.look()}
    pub fn glow(&self)->bool{self.post_asked.unwrap_or(self.prefs.graphics.drawn().glow)}
    fn supports(&self,minimap:bool)->Supports{let mut s=supports(minimap);s.manual_quality=self.persistent && self.sharpness_ready;s.shadows=self.shadow_ready&&self.shadow_pending.is_none()&&self.ambient_pending.is_none()&&self.sharpness_pending.is_none();s.glow=self.glow_ready&&self.post_asked.is_none();s.motion_blur=self.motion_ready;s.ambient=self.shadow_pending.is_none()&&self.glow_ready&&self.ambient_asked.is_none()&&self.ambient_pending.is_none()&&self.sharpness_pending.is_none();s.sharpness=self.shadow_pending.is_none()&&self.sharpness_ready&&self.sharpness_pending.is_none()&&self.ambient_pending.is_none();s.textures=self.shadow_pending.is_none()&&self.textures_ready&&self.sharpness_pending.is_none()&&self.ambient_pending.is_none();
        // People and Moving cars: only the actual quiescent City (shared
        // Crowd/Traffic predicates) and no other graphics change preparing.
        let population=self.shadow_pending.is_none()&&self.population.is_some()&&self.population_gate.is_none()&&self.sharpness_pending.is_none()&&self.ambient_pending.is_none();
        s.traffic_density=population;s.crowd_density=population;s}
    /// The host's passing-traffic outcome of this render frame. Display
    /// support only: never stored, never an edit.
    pub fn set_traffic(&mut self, outcome: crate::traffic_audio::Outcome) {
        self.traffic = Some(outcome);
    }
    /// The host's latest accepted-step horn outcome. Display support only.
    pub fn set_horns(&mut self, outcome: Option<crate::foreground_audio::horns::Outcome>) {
        self.horns = outcome;
    }
    fn horns_fed(&self) -> bool {
        crate::foreground_audio::horns::fed(self.horns, self.traffic)
    }
    /// The host's player-horn readiness this render frame. Display only.
    pub fn set_police_audio(&mut self,ready:bool){self.police_audio=ready;}
    pub fn language(&self)->sop_app::persistence::preferences::Lang{self.prefs.lang}
    pub fn set_player_horn(&mut self, ready: bool) {
        self.player_horn = ready;
    }
    /// The browser radio owner's state (`crate::radio::Radio::tuned`): the
    /// Car radio row shows and edits it while Some; None (no owner, or it
    /// went with its audio context) reads the stored Source intent again.
    pub fn set_radio_owner(&mut self, tuned: Option<bool>) {
        match tuned {
            Some(on) => self.prefs.audio.radio_on = on,
            None if self.radio.is_some() => {
                self.prefs.audio.radio_on = sop_app::persistence::preferences::radio_intent(&self.store);
            }
            None => {}
        }
        self.radio = tuned;
    }
    /// The Car radio choice the owner must apply, once.
    pub fn take_radio_request(&mut self) -> Option<bool> {
        self.radio_request.take()
    }
    /// The owner's own caught `radio` intent write, for the page's save line.
    pub fn observe_radio_save(&mut self, outcome: Option<PersistenceOutcome>) {
        if outcome.is_some() {
            self.last = outcome;
        }
    }
    fn supports_sound(&self) -> sound::Supports {
        let mut supports=sound_supports(self.traffic,self.radio.is_some());supports.fed[3]=self.police_audio;supports
    }
    /// A Sound edit: Car radio goes to the radio owner while it exists.
    fn sound_edit(&mut self, edit: PreferenceEdit) {
        match edit {
            PreferenceEdit::Radio(on) if self.radio.is_some() => self.radio_request = Some(on),
            edit => self.edit(edit),
        }
    }
    /// Same shared start rule as native: only a stored choice replaces TPV.
    pub fn startup_view(&self) -> Option<View> {
        self.prefs.startup_view()
    }
    /// The stored Source first-person values the camera and look input read.
    pub fn first_person(&self) -> &FirstPersonPrefs {
        &self.prefs.first_person
    }
    /// Source Sound's stored `sound`, `mix` bus volumes and `anc` (read as
    /// Source's caught reads; the page applies them as initial node values).
    pub fn audio(&self) -> &sop_app::persistence::preferences::AudioPrefs {
        &self.prefs.audio
    }
    /// Source M / Sound button: memory first, then the caught `sound` write.
    /// Returns the new state.
    pub fn toggle_sound(&mut self) -> bool {
        self.edit(PreferenceEdit::ToggleSound);
        self.prefs.audio.on
    }
    /// Source minimapOn().
    pub fn minimap(&self) -> bool {
        self.prefs.minimap
    }
    pub fn set_reduced_motion(&mut self, reduced: Option<bool>) {
        self.reduced_motion = reduced;
    }
    /// Source main.ts: gait sway/rise only when the walking camera allows it.
    pub fn walking_motion(&self) -> bool {
        self.prefs
            .first_person
            .motion
            .walking_motion(self.reduced_motion == Some(true))
    }
    pub fn is_open(&self) -> bool {
        self.panel.is_open()
    }
    /// Opens where Source would: on the Sound page when the stored Source
    /// `settingsTab` is Sound, else on the main rows. A stored `game` (also
    /// Source's fallback for an absent key) still opens the main rows, as
    /// this host always has: the Game tab is one press away.
    pub fn open(&mut self) {
        self.first_person.close();
        self.sound.close();
        self.game = false;
        self.panel.open();
        if self.prefs.tab == SettingsTab::Sound {
            self.sound.open();
        }
    }
    /// Leave Settings entirely (resume, scene change, headset).
    pub fn close(&mut self) -> bool {
        self.first_person.close();
        self.sound.close();
        self.game = false;
        self.panel.close()
    }
    /// Escape/B: the first-person or Graphics page goes back to the main page;
    /// the main page and the Sound and Game pages (Source tabs) close.
    /// Returns whether Settings are still open.
    pub fn back(&mut self) -> bool {
        if self.first_person.close() {
            return self.panel.is_open();
        }
        if self.sound.is_open() || self.game {
            self.close();
            return false;
        }
        self.panel.back()
    }
    /// The tab currently shown.
    pub fn tab(&self) -> Tab {
        if self.sound.is_open() {
            Tab::Sound
        } else if self.game {
            Tab::Game
        } else {
            Tab::Main
        }
    }
    /// The Source tab list: `game` shows Settings > Game (Weather), `sound`
    /// Settings > Sound, `main` the other rows. The choice is Source's stored
    /// `settingsTab` (Game, Sound, or Controls for the rows that start with
    /// Camera view).
    pub fn page(&mut self, to: Tab) -> bool {
        if !self.panel.is_open() || self.tab() == to {
            return false;
        }
        self.first_person.close();
        self.sound.close();
        self.game = false;
        match to {
            Tab::Sound => {
                self.sound.open();
                self.edit(PreferenceEdit::Tab(SettingsTab::Sound));
            }
            Tab::Game => {
                self.game = true;
                self.edit(PreferenceEdit::Tab(SettingsTab::Game));
            }
            Tab::Main => self.edit(PreferenceEdit::Tab(SettingsTab::Controls)),
        }
        true
    }
    pub fn game_open(&self) -> bool {
        self.panel.is_open() && self.game
    }
    /// The Source tab list the page presents (localized labels, Source order).
    pub fn tabs(&self) -> serde_json::Value {
        let lang = self.prefs.lang;
        let tab = self.tab();
        serde_json::json!([
            {"id":"game","label":weather::text(lang, "Game"),"selected":tab==Tab::Game},
            {"id":"main","label":sop_app::settings::text(lang, "DISPLAY AND CONTROLS"),"selected":tab==Tab::Main},
            {"id":"sound","label":sound::text(lang, "Sound"),"selected":tab==Tab::Sound},
        ])
    }
    /// Settings > Game rows for the current Core Weather choice. `drawn`: the
    /// host has the genuine admitted falling rain/snow bank.
    pub fn game_items(&self, choice: weather::Choice, drawn: bool) -> serde_json::Value {
        weather::items(choice, drawn, self.prefs.lang)
    }
    fn sound_snapshot(&self, output: Output) -> sound::Snapshot<'_> {
        sound::Snapshot {
            prefs: &self.prefs.audio,
            output,
            supports: self.supports_sound(),
            save: self.save(),
        }
    }
    /// Pointer/touch on a Sound control (`sound`, `radio`, `anc`,
    /// `mix.<bus>`): Source chip onclick / slider oninput with its value.
    /// Also selects that row. Returns whether a stored value changed.
    pub fn set_sound(&mut self, row: sound::Row, value: &str) -> bool {
        if !self.panel.is_open() || !self.sound.is_open() {
            return false;
        }
        self.sound.focus(row);
        match sound::set(row, value, &self.prefs.audio, self.supports_sound()) {
            Some(edit) => {
                self.sound_edit(edit);
                true
            }
            None => false,
        }
    }
    fn save(&self) -> Save {
        if !self.persistent {
            return Save::SessionOnly;
        }
        match self.last {
            Some(PersistenceOutcome::Stored) => Save::Stored,
            Some(PersistenceOutcome::Failed) => Save::Failed,
            _ => Save::Automatic,
        }
    }
    pub fn snapshot(&self, view: View, view_available: bool, minimap: bool) -> Snapshot {
        Snapshot {
            tunnel_view:self.prefs.tunnel_view,
            view: SourceView::from_native(view),
            view_available,
            motion_blur: self.motion_blur(),
            minimap: self.prefs.minimap,
            crash_slow_mo: self.prefs.crash_slow_mo,
            graphics: self.graphics(),
            supports: self.supports(minimap),
            save: self.save(),
        }
    }
    /// Keyboard/controller/tap-to-choose input on the open page. Every write
    /// is Source's caught memory-first write for that key.
    /// `weather`: the current Core Weather choice the Game page's row shows.
    pub fn input(&mut self, key: Key, view: View, view_available: bool, minimap: bool, weather: weather::Choice) -> Applied {
        if self.game {
            return Applied {
                weather: weather::input(key, weather),
                ..Applied::default()
            };
        }
        if self.sound.is_open() {
            let supports = self.supports_sound();
            let edit = self.sound.input(key, &self.prefs.audio, supports);
            if let Some(edit) = edit {
                self.sound_edit(edit);
            }
            return Applied {
                audio: edit.is_some(),
                ..Applied::default()
            };
        }
        if self.first_person.is_open() {
            if let Some(edit) = self.first_person.input(key, &self.prefs.first_person) {
                self.edit(PreferenceEdit::FirstPerson(edit));
            }
            return Applied::default();
        }
        let snapshot = self.snapshot(view, view_available, minimap);
        let action = self.panel.input(key, snapshot);
        match action {
            Action::SavePreset => {
                self.last = Some(self.prefs.graphics.save_preset(&mut self.store));
                Applied::default()
            }
            // The browser builds its city at startup. Keep the running owners coherent
            // until reload and block subsequent edits to the staged quality settings.
            Action::LoadPreset | Action::Edit(Edit::ManualQuality(_)) => {
                let mut next = self.prefs.graphics.clone();
                let result = match action {
                    Action::LoadPreset => match next.preset_candidate(&self.store) {
                        Ok(candidate) => next.accept_custom_candidate(candidate, &mut self.store),
                        Err(_) => PersistenceOutcome::Failed,
                    },
                    Action::Edit(Edit::ManualQuality(sop_app::persistence::graphics::Choice::Auto)) => {
                        if self.store.set_item("graphics", "auto").is_ok() { PersistenceOutcome::Stored }
                        else { PersistenceOutcome::Failed }
                    }
                    Action::Edit(Edit::ManualQuality(choice)) => next.edit_manual_choice(choice, &mut self.store),
                    _ => unreachable!(),
                };
                self.reload = result == PersistenceOutcome::Stored;
                self.last = Some(result);
                Applied::default()
            }
            Action::Edit(Edit::View(v)) => {
                let Some(native) = v.native_view() else {
                    return Applied::default();
                };
                self.edit(PreferenceEdit::View(v));
                Applied {
                    view: Some(native),
                    ..Applied::default()
                }
            }
            // Shared intent is displayed; browser cutaway consumer is pending.
            Action::Edit(Edit::Tunnels(_))=>Applied::default(),
            // Source setMinimap; the next frame's minimap.update reads it.
            Action::Edit(Edit::Minimap(on)) => {
                self.edit(PreferenceEdit::Minimap(on));
                Applied::default()
            }
            Action::OpenFirstPerson => {
                self.first_person.open();
                Applied::default()
            }
            Action::Edit(Edit::Glow(on))=>{
                // The prepared target already owns all Source bloom resources;
                // the next packet changes only the cached uniform/request.
                if self.glow_ready { self.edit(PreferenceEdit::GraphicsCustom(sop_app::persistence::graphics::CustomEdit{post:Some(on),ao:None})); }
                Applied::default()
            }
            Action::Edit(Edit::Statistics(_) | Edit::CrashSlowMo(_) | Edit::TouchDrive(_))=>Applied::default(),
            Action::Edit(Edit::MotionBlur(on))=>{if self.motion_ready{self.edit(PreferenceEdit::MotionBlur(on));}Applied::default()}
            Action::Edit(Edit::Ambient(level))=>{
                self.ambient_refused=false;
                if self.ambient_ready||level==0{self.edit(PreferenceEdit::GraphicsCustom(sop_app::persistence::graphics::CustomEdit{post:None,ao:Some(level)}));}
                else{self.ambient_pending=Some(level);}
                Applied::default()
            }
            Action::Edit(Edit::Shadows(edit))=>{self.shadow_refused=None;self.shadow_pending=Some(edit);Applied::default()}
            Action::Edit(Edit::Sharpness(chip))=>{self.sharpness_refused=false;self.sharpness_pending=Some(chip);Applied::default()}
            Action::Edit(Edit::Textures(half))=>{self.textures(half);Applied::default()}
            // The host owns the actual City transaction and the caught write.
            Action::Edit(Edit::Population(edit))=>Applied{population:Some(edit),..Applied::default()},
            // supports() gates these rows, so the shared panel never emits them here.
            Action::Edit(
                Edit::Reflections(_) | Edit::Water(_) | Edit::Look(_) | Edit::CloseRelief(_) | Edit::Above(_) | Edit::StreetDetail(_) | Edit::GroundFine(_) | Edit::StreetDistance(_) | Edit::Roof(_) | Edit::Canopy(_) | Edit::LightFx(_) | Edit::Filtering(_) | Edit::Samples(_) | Edit::PeopleShadows(_) | Edit::Probe(_),
            )
            | Action::CancelLevel
            | Action::Neural(_) | Action::ToggleFullscreen | Action::SaveGraphicsMode(_)
            | Action::Consumed
            | Action::Ignored => Applied::default(),
        }
    }
    /// Pointer/touch on a first-person control: Source slider `oninput` /
    /// select `onchange`. Also selects that row. Returns whether it changed.
    pub fn set_first_person(&mut self, row: FirstPersonRow, value: &str) -> bool {
        if !self.panel.is_open() || !self.first_person.is_open() {
            return false;
        }
        self.first_person.focus(row);
        match first_person::set(row, value, &self.prefs.first_person) {
            Some(edit) => {
                self.edit(PreferenceEdit::FirstPerson(edit));
                true
            }
            None => false,
        }
    }
    fn edit(&mut self, edit: PreferenceEdit) {
        self.last = Some(self.prefs.edit(edit, &mut self.store));
    }
    /// Stored Source graphics values with the actual current glow owner.
    /// Other unsupported effects remain explicit in Supports.
    fn graphics(&self) -> Graphics {
        let g = &self.prefs.graphics;
        let material=g.effective().ok().map_or_else(||Graphics::default().materials,|e|sop_app::settings::Materials{above:g.above(),look:e.look,close_relief:e.close_relief,street_detail:e.street_detail,ground_fine:match e.ground_fine{1.=>1,2.=>2,4.=>4,_=>0},ground_flat:match e.ground_flat{8.=>8,_=>0},roofs:e.roofs,clutter:e.clutter,canopy:e.canopy,lights:e.lights});
        Graphics {
            // The actual City's accepted factors and process room; without a
            // City only the stored values are shown (rows stay gated).
            population:match self.population{
                Some(p)=>sop_app::settings::Population{crowd_bits:Some(p.crowd().factor().to_bits()),traffic_bits:Some(p.traffic().to_bits()),room:p.room() as u8,crowd_fixed:false},
                None=>sop_app::settings::Population{crowd_bits:g.effective().ok().map(|e|e.crowd.to_bits()),traffic_bits:g.effective().ok().map(|e|e.traffic.to_bits()),room:2,crowd_fixed:false},
            },
            shadows:sop_app::settings::Shadows{sun_size:self.shadow_quality.sun_size,
                edges:if self.shadow_quality.soft&&self.shadow_quality.sun_blur==2.{2}else if !self.shadow_quality.soft&&self.shadow_quality.sun_blur==1.{0}else if !self.shadow_quality.soft&&self.shadow_quality.sun_blur==2.{1}else{3},
                every_frame:self.shadow_quality.sun_every_frame,lamp_size:self.shadow_quality.lamp_size,
                lamp_level:self.shadow_quality.lamp_level,lamp_fixed:false},
            materials:material,
            street_distance:g.effective().ok().and_then(|e|sop_app::persistence::graphics::view_distance_chip(e.view)),street_distance_ready:false,street_models:None,
            samples:g.effective().ok().map(|e|e.samples),
            probe:g.effective().ok().map(|e|e.probe),
            people_simple:g.effective().ok().map(|e|e.people_simple),
            choice: g.choice,
            textures_requested_half:g.texture_choice(),
            textures_active_half:self.textures_active_half,
            sharpness_fixed:self.sharpness_fixed,
            ground_preparing:self.sharpness_pending.is_some()||self.ambient_pending.is_some()||self.shadow_pending.is_some(),
            sharpness:Some(g.render_scale), fullscreen:None, render_size:None, has_preset:g.has_preset, reload:self.reload,
            auto_tier: AUTO_TIER,
            glow: self.glow(),
            glow_fixed:self.post_asked.is_some(),
            post_ready:self.glow_ready,post_on:self.glow()||self.ambient()>0,
            ambient: self.ambient(),ambient_ready:self.ambient_ready,ambient_fixed:self.ambient_asked.is_some(),
            refused:self.shadow_refused.or(self.textures_refused.then_some(Row::TextureResolution).or(self.sharpness_refused.then_some(Row::Sharpness)).or(self.ambient_refused.then_some(Row::Ambient))).or(self.population_refused),
            reflections: g.reflections,
            water: g.water(),
            ..Graphics::default()
        }
    }
    /// Localized structured rows of the open page, for the accessible panel.
    /// `output` is the page's sound output readiness (Sound page status line).
    pub fn items(
        &mut self,
        view: View,
        view_available: bool,
        minimap: bool,
        output: Output,
    ) -> serde_json::Value {
        if self.sound.is_open() {
            let mut items = self.sound.items(self.sound_snapshot(output));
            // Horns and sirens stays unfed as a group (no sirens); while your
            // horn or traffic horns and bells play, its note says which
            // instead of "nothing plays".
            if let Some(note) =
                if self.police_audio{None}else{horns_note(self.prefs.lang, self.player_horn, self.horns_fed())}
            {
                for row in &mut items.rows {
                    if row.row == sound::Row::Mix(Bus::Horns) {
                        row.note = Some(note);
                    }
                }
            }
            return serde_json::json!(items);
        }
        if self.first_person.is_open() {
            return serde_json::json!(self.first_person.items(
                &self.prefs.first_person,
                self.reduced_motion,
                self.save()
            ));
        }
        let mut items = self
            .panel
            .items(self.snapshot(view, view_available, minimap));
        if self.ambient_pending.is_some(){items.message=if self.prefs.lang==sop_app::persistence::preferences::Lang::Cs{"PŘIPRAVUJI STÍNOVÁNÍ"}else{"PREPARING SHADING"};}
        if self.shadow_pending.is_some(){items.message=if self.prefs.lang==sop_app::persistence::preferences::Lang::Cs{"PŘIPRAVUJI STÍNY"}else{"PREPARING SHADOWS"};}
        if self.sharpness_pending.is_some(){items.message=if self.prefs.lang==sop_app::persistence::preferences::Lang::Cs{"PŘIPRAVUJI OSTROST"}else{"PREPARING SHARPNESS"};}
        let entry=self.population_entry_active();
        if entry{items.message=sop_app::settings::text(self.prefs.lang,"Type a number from 0 to 10.");}
        // The native "F11" shortcut is not a browser key: the row opens its page.
        for row in &mut items.rows {
            if row.row == Row::FirstPerson {
                row.value = "";
            }
        }
        // The shared fixed array fits the largest page. Export only this
        // page's live rows so DOM/input consumers never expose padding slots.
        let mut value=serde_json::json!(items);
        value["rows"].as_array_mut().expect("structured Settings rows").truncate(items.row_count);
        if entry{
            // The focused Other field's own fixed text, from the shared panel's
            // retained selected line (" - Times the usual: 2.5").
            let snapshot=self.snapshot(view,view_available,minimap);
            let text=self.panel.rows(snapshot).iter().find_map(|l|l.strip_prefix(" - ")).and_then(|l|l.rsplit_once(": ")).map(|(_,n)|n.to_owned());
            if let Some(row)=value["rows"].as_array_mut().and_then(|rows|rows.iter_mut().find(|r|r["selected"]==true)){
                row["value"]=text.unwrap_or_default().into();row["entry"]=true.into();
            }
        }
        value["population_entry"]=entry.into();
        value
    }
    pub fn status(&self, minimap: bool) -> serde_json::Value {
        let fp = &self.prefs.first_person;
        serde_json::json!({
            "open": self.panel.is_open(),
            "selected": self.panel.selected(),
            "page": if self.sound.is_open() { "Sound" } else if self.game { "Game" } else if self.first_person.is_open() { "FirstPerson" } else { match self.panel.page() {
                sop_app::settings::Page::Main => "Main",
                sop_app::settings::Page::Overview => "Overview",
                sop_app::settings::Page::SlowOffer => "SlowOffer",
                sop_app::settings::Page::Graphics => "Graphics",
                sop_app::settings::Page::Shadows => "Shadows",
                sop_app::settings::Page::Materials => "Materials",
                sop_app::settings::Page::Roofs => "Roofs",
                sop_app::settings::Page::Population=>"Population",
                sop_app::settings::Page::Quality=>"Quality",
                sop_app::settings::Page::GraphicsMode=>"GraphicsMode",
                sop_app::settings::Page::Image=>"Image",
                sop_app::settings::Page::Neural=>"Neural",
                sop_app::settings::Page::Effects=>"Effects",
            } },
            "graphics": self.graphics(),"shadow_pending":self.shadow_pending.is_some(),"ambient_pending":self.ambient_pending,"sharpness_pending":self.sharpness_pending,
            "population_entry":self.panel.population_entry_active(),
            "population":{"accepted":self.population.map(crate::traffic::Population::status),"edit_gate":self.population_gate,"refused":self.population_refused,"presets":if self.reload {"pending_reload"} else {"reload"}},
            "lang": self.prefs.lang.as_str(),
            "stored_view": self.prefs.view.as_str(),
            "first_person": {
                "fov": fp.fov,
                "sensitivity": fp.sensitivity,
                "motion": fp.motion.as_str(),
                // VR-only Source row: kept as stored, no Rust host draws it.
                "vr_short_view": fp.vr_short_view,
                "selected": self.first_person.is_open().then(|| self.first_person.selected()),
                "reduced_motion": self.reduced_motion,
                "walking_motion": self.walking_motion(),
            },
            "sound": {
                "on": self.prefs.audio.on,
                "anc": self.prefs.audio.anc,
                "radio": self.prefs.audio.radio_on,
                "volumes": sop_app::persistence::preferences::BUSES.map(|b| self.prefs.audio.volume(b)),
                "selected": self.sound.is_open().then(|| self.sound.selected().id()),
                "supports": self.supports_sound(),
                // The browser radio owner (shared Source controller) exists.
                "radio_owner": if self.radio.is_some() { "installed" } else { "awaiting_sound_start" },
                // Traffic around you: installed (fed by the last update) or
                // unavailable (with that update's reason), and muted by the
                // stored Source sound off or a 0 % mix (it stays installed).
                "traffic": {
                    "producer": if crate::traffic_audio::fed(self.traffic) { "installed" } else { "unavailable" },
                    "last": self.traffic.map_or_else(|| "NotUpdated".to_owned(), |o| format!("{o:?}")),
                    "muted": !self.prefs.audio.on || self.prefs.audio.volume(Bus::Traffic) == 0.,
                },
                // Horns and sirens: `partial` while traffic horns and bicycle
                // bells are fed or your own horn/bell is installed (sirens
                // still required), else `unavailable`. The group's
                // `supports.fed` entry stays false either way.
                "horns": {
                    "producer": if self.police_audio{"installed"}else if self.horns_fed() || self.player_horn { "partial" } else { "unavailable" },
                    "horns_and_bells": if self.horns_fed() { "installed" } else { "unavailable" },
                    "player_horn": if self.player_horn { "installed" } else { "unavailable" },
                    "sirens": if self.police_audio{"installed"}else{"required"},
                    "last": self.horns.map_or_else(|| "NotConsumed".to_owned(), |o| format!("{o:?}")),
                    "muted": !self.prefs.audio.on || self.prefs.audio.volume(Bus::Horns) == 0.,
                },
                "tab": self.prefs.tab.as_str(),
            },
            "motion_blur": self.prefs.motion_blur,
            "minimap": self.prefs.minimap,
            "crash_slow_mo": self.prefs.crash_slow_mo,
            "supports": self.supports(minimap),
            "persistent": self.persistent,
            "last": self.last.map(|o| format!("{o:?}")),
            "handling": "physical",
            "revision": self.panel.revision(),
        })
    }
}
