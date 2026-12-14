//! Source preference keys and in-memory edits, not runtime settings controls.
//! The host binds only effects it can actually apply. Legacy handling is always
//! Physical by the user's explicit native-port policy, not source TS parity.
use super::{DecodeLimits, Storage, json};
use serde::{Deserialize, Serialize};
use serde_json::json;
use sop_core::{money::js_round, play::View};

macro_rules! key_enum {
    ($name:ident { $($variant:ident => $key:literal),+ $(,)? }) => {
        #[derive(Clone,Copy,Debug,PartialEq,Eq,Serialize,Deserialize)]
        pub enum $name { $(#[serde(rename=$key)] $variant),+ }
        impl $name {
            pub fn as_str(self)->&'static str {match self {$(Self::$variant=>$key),+}}
            pub fn parse(s:&str)->Option<Self>{match s {$($key=>Some(Self::$variant)),+, _=>None}}
        }
    };
}
key_enum!(Lang {En=>"en",Cs=>"cs"});
key_enum!(SourceView {Overhead=>"overhead",First=>"first",Third=>"third",Vr=>"vr"});
key_enum!(Motion {Device=>"device",Steady=>"steady",Gentle=>"gentle"});
key_enum!(SettingsTab {Game=>"game",Display=>"display",Controls=>"controls",Sound=>"sound",More=>"more"});
key_enum!(Bus {Engine=>"engine",Tyres=>"tyres",Traffic=>"traffic",Horns=>"horns",Trams=>"trams",City=>"city",Weather=>"weather",Radio=>"radio",Bangs=>"bangs"});
pub const BUSES: [Bus; 9] = [
    Bus::Engine,
    Bus::Tyres,
    Bus::Traffic,
    Bus::Horns,
    Bus::Trams,
    Bus::City,
    Bus::Weather,
    Bus::Radio,
    Bus::Bangs,
];

impl Motion {
    /// Source main.ts walking-camera gate: Gentle always moves, Steady never,
    /// Device follows the platform reduce-motion request (unknown = not reduced,
    /// as a browser without that media feature reports no preference).
    pub fn walking_motion(self, reduced_motion: bool) -> bool {
        match self {
            Self::Gentle => true,
            Self::Steady => false,
            Self::Device => !reduced_motion,
        }
    }
}

impl SourceView {
    /// Inverse native mapping for the persisted Source camera choice.
    pub fn from_native(view: View) -> Self {
        match view {
            View::Overhead => Self::Overhead,
            View::Eye => Self::First,
            View::Third => Self::Third,
        }
    }
    /// Mapping only; no camera changes. VR remains an unsupported imported intent.
    pub fn native_view(self) -> Option<View> {
        match self {
            Self::Overhead => Some(View::Overhead),
            Self::First => Some(View::Eye),
            Self::Third => Some(View::Third),
            Self::Vr => None,
        }
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Handling {
    Physical,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ViewOrigin {
    SourceDefault,
    Query,
    Stored,
    Edited,
}

#[derive(Clone, Copy, Debug)]
pub struct FirstPersonPrefs {
    pub fov: f64,
    pub sensitivity: f64,
    pub motion: Motion,
    pub vr_short_view: bool,
}
impl Default for FirstPersonPrefs {
    fn default() -> Self {
        Self {
            fov: 55.0,
            sensitivity: 100.0,
            motion: Motion::Device,
            vr_short_view: false,
        }
    }
}
#[derive(Clone, Copy, Debug, Default)]
pub struct FirstPersonEdit {
    pub fov: Option<f64>,
    pub sensitivity: Option<f64>,
    pub motion: Option<Motion>,
    pub vr_short_view: Option<bool>,
}
impl FirstPersonPrefs {
    /// The values setFirstPersonOptions would keep for this pick (a preview;
    /// nothing is stored).
    pub fn applied(mut self, pick: FirstPersonEdit) -> Self {
        self.apply(pick);
        self
    }
    fn apply(&mut self, pick: FirstPersonEdit) {
        if let Some(v) = pick.vr_short_view {
            self.vr_short_view = v;
        }
        if let Some(v) = pick.fov.filter(|v| v.is_finite()) {
            self.fov = js_round(v.clamp(45.0, 80.0));
        }
        if let Some(v) = pick.sensitivity.filter(|v| v.is_finite()) {
            self.sensitivity = js_round(v.clamp(25.0, 200.0));
        }
        if let Some(v) = pick.motion {
            self.motion = v;
        }
    }
    fn encoded(self) -> String {
        json!({"fov":self.fov,"sensitivity":self.sensitivity,"motion":self.motion.as_str(),"vrShortView":self.vr_short_view}).to_string()
    }
}

#[derive(Clone, Debug)]
pub struct AudioPrefs {
    pub on: bool,
    pub volumes: [f64; 9],
    pub anc: bool,
    pub radio_on: bool,
}
impl AudioPrefs {
    pub fn volume(&self, bus: Bus) -> f64 {
        self.volumes[bus as usize]
    }
    fn encoded_mix(&self) -> String {
        let mut map = serde_json::Map::new();
        for bus in BUSES {
            map.insert(bus.as_str().into(), json!(self.volume(bus)));
        }
        serde_json::Value::Object(map).to_string()
    }
}
#[derive(Clone, Copy, Debug, Default)]
pub struct ViewFlags {
    pub vr: bool,
    pub tps: bool,
    pub fps: bool,
}
pub struct LoadContext<'a> {
    pub lang_query: Option<&'a str>,
    pub host_language: &'a str,
    pub view_flags: ViewFlags,
}
#[derive(Clone, Debug)]
pub struct Preferences {
    /// Source tunnelView.ts; unknown intent stays stored until an actual edit.
    pub tunnel_view:sop_core::source_cutaway::Mode,
    pub difficulty: sop_core::police::GunDifficulty,
    pub lang: Lang,
    pub view: SourceView,
    /// Host may keep its native TPV default for SourceDefault; explicit stored
    /// overhead and unsupported VR intent must remain distinguishable.
    pub view_origin: ViewOrigin,
    pub first_person: FirstPersonPrefs,
    pub audio: AudioPrefs,
    pub tab: SettingsTab,
    /// Source minimap.ts: anything but a stored "off" (including read failure) is on.
    pub minimap: bool,
    /// Source crashCam.ts only enables a stored "on".
    pub crash_slow_mo: bool,
    pub help_folded: bool,
    /// Source post.ts blurOn: anything but a stored "off" (including read
    /// failure) is on. A one-run `motionblur=off` request is the host's, not this.
    pub motion_blur: bool,
    /// Source characters.ts savedCharacter: the stored AVATARS name's place, or
    /// None (someone new each game) when absent, unreadable or unknown. An
    /// unknown stored value stays on disk untouched until the player picks.
    pub character: crate::character::Character,
    /// Source graphics.ts keys: `graphics`, `graphicsCustom`, `reflections`, `water`.
    pub graphics: super::graphics::GraphicsPrefs,
}
const LIMITS: DecodeLimits = DecodeLimits {
    max_bytes: 64 * 1024,
    max_depth: 64,
    max_members: 1024,
};
fn read(store: &impl Storage, key: &str) -> Option<String> {
    store
        .get_item(key)
        .ok()
        .flatten()
        .filter(|s| s.len() <= LIMITS.max_bytes)
}
fn object(raw: &str) -> Option<json::Object> {
    json::bounded(raw, LIMITS).ok()?;
    let raw = json::raw_value(raw.into()).ok()?;
    if !json::is_object(raw.get()) {
        return None;
    }
    json::Object::parse(raw.get(), LIMITS).ok()
}
fn text(o: &json::Object, key: &str) -> Option<String> {
    o.get(key).and_then(|v| json::string(v.get()))
}

impl Preferences {
    pub fn load(store: &impl Storage, context: LoadContext<'_>) -> Self {
        // Nullish precedence matters: even an empty query/stored value wins.
        let stored_lang = if context.lang_query.is_none() {
            read(store, "lang")
        } else {
            None
        };
        let asked = context
            .lang_query
            .or(stored_lang.as_deref())
            .unwrap_or(context.host_language);
        let lang = if asked.to_lowercase().starts_with("cs") {
            Lang::Cs
        } else {
            Lang::En
        };
        let flags = context.view_flags;
        let (view, view_origin) = if flags.vr {
            (SourceView::Vr, ViewOrigin::Query)
        } else if flags.tps {
            (SourceView::Third, ViewOrigin::Query)
        } else if flags.fps {
            (SourceView::First, ViewOrigin::Query)
        } else {
            read(store, "playerView")
                .as_deref()
                .and_then(SourceView::parse)
                .map(|v| (v, ViewOrigin::Stored))
                .unwrap_or((SourceView::Overhead, ViewOrigin::SourceDefault))
        };
        let mut first_person = FirstPersonPrefs::default();
        if let Some(o) = read(store, "firstPersonOptions")
            .as_deref()
            .filter(|s| !s.is_empty())
            .and_then(object)
        {
            first_person.apply(FirstPersonEdit {
                fov: o.get("fov").and_then(|v| json::number(v.get())),
                sensitivity: o.get("sensitivity").and_then(|v| json::number(v.get())),
                motion: text(&o, "motion").as_deref().and_then(Motion::parse),
                vr_short_view: o.get("vrShortView").and_then(|v| match v.get() {
                    "true" => Some(true),
                    "false" => Some(false),
                    _ => None,
                }),
            });
        }
        // Source Sound reads are three independent try blocks, radio a fourth.
        let mut audio = AudioPrefs {
            on: read(store, "sound").as_deref() != Some("off"),
            volumes: [1.0; 9],
            anc: false,
            radio_on: true,
        };
        if let Some(o) = read(store, "mix").as_deref().and_then(object) {
            for bus in BUSES {
                if let Some(raw) = o.get(bus.as_str()) {
                    // RawValue has already checked JSON number grammar. Overflow
                    // is a JS Number infinity, which source clamp maps to 0/2.
                    if let Ok(n) = raw.get().parse::<f64>() {
                        audio.volumes[bus as usize] = volume_clamp(n);
                    }
                }
            }
        }
        audio.anc = read(store, "anc").as_deref() == Some("on");
        audio.radio_on = radio_intent(store);
        let tab = read(store, "settingsTab")
            .as_deref()
            .and_then(SettingsTab::parse)
            .unwrap_or(SettingsTab::Game);
        Self {
            tunnel_view:sop_core::source_cutaway::Mode::from_source(read(store,"tunnelView").as_deref()),
            difficulty: sop_core::police::GunDifficulty::from_source(read(store,"difficulty").as_deref()),
            lang,
            view,
            view_origin,
            first_person,
            audio,
            tab,
            minimap: read(store, "minimap").as_deref() != Some("off"),
            help_folded: read(store, "help-folded").as_deref() == Some("1"),
            crash_slow_mo: read(store, "crashSlowMo").as_deref() == Some("on"),
            motion_blur: read(store, "motionBlur").as_deref() != Some("off"),
            character: crate::character::saved(read(store, "character").as_deref()),
            graphics: super::graphics::GraphicsPrefs::load(store),
        }
    }
    pub fn handling(&self) -> Handling {
        Handling::Physical
    }
    /// Source initialView for a Rust host start: only an explicitly stored camera
    /// replaces the host's TPV default; an imported VR intent keeps TPV. Query
    /// flags are applied by the host's own options, not reinterpreted here.
    pub fn startup_view(&self) -> Option<View> {
        (self.view_origin == ViewOrigin::Stored)
            .then(|| self.view.native_view())
            .flatten()
    }

    /// Mutates only preference data, before attempting persistence as source does.
    /// A receipt is not acknowledgement that a native runtime effect was applied.
    pub fn edit(&mut self, edit: PreferenceEdit, store: &mut impl Storage) -> PersistenceOutcome {
        // Without a Radio backend, source setRadioSaved has no in-memory flag;
        // its getter reads storage again, including default-on read failures.
        if let PreferenceEdit::Radio(v) = edit {
            let outcome = save_radio_intent(v, store);
            self.audio.radio_on = radio_intent(store);
            return outcome;
        }
        // Source saveCharacter: the avatar's exact name, or the key removed
        // for someone new each game; caught, after main.ts's memory update.
        if let PreferenceEdit::Character(c) = edit {
            if c.is_some_and(|i| usize::from(i) >= crate::character::COUNT) {
                return PersistenceOutcome::NotNeeded;
            }
            self.character = c;
            let written = match crate::character::stored(c) {
                Some(name) => store.set_item("character", name),
                None => store.remove_item("character"),
            };
            return if written.is_ok() {
                PersistenceOutcome::Stored
            } else {
                PersistenceOutcome::Failed
            };
        }
        // Source Graphics.setCustom/setReflections own their keys' writes.
        match edit {
            PreferenceEdit::GraphicsCustom(change) => {
                return self.graphics.edit_custom(change, store);
            }
            PreferenceEdit::Reflections(r) => return self.graphics.set_reflections(r, store),
            PreferenceEdit::Above(on)=>return self.graphics.edit_above(on,store),
            PreferenceEdit::StreetDetail(on)=>return self.graphics.edit_street_detail(on,store),
            PreferenceEdit::Textures(half)=>return self.graphics.edit_textures(half,store),
            PreferenceEdit::Samples(samples)=>return self.graphics.edit_samples(samples,store),
            PreferenceEdit::Probe(on)=>return self.graphics.edit_probe(on,store),
            PreferenceEdit::Population(edit)=>return self.graphics.edit_population(edit,store),
            PreferenceEdit::PeopleShadows(simple)=>return self.graphics.edit_people_shadows(simple,store),
            PreferenceEdit::Sharpness(chip)=>return self.graphics.edit_sharpness(chip,store),
            PreferenceEdit::StreetDistance(chip)=>return self.graphics.edit_view_distance(chip,store),
            PreferenceEdit::Filtering(chip)=>return self.graphics.edit_filtering(chip,store),
            PreferenceEdit::LightFx(on)=>return self.graphics.edit_light_fx(on,store),
            PreferenceEdit::Canopy(on)=>return self.graphics.edit_canopy(on,store),
            PreferenceEdit::Roof(change)=>return self.graphics.edit_roof(change,store),
            PreferenceEdit::GroundFine(fine)=>return self.graphics.edit_ground_fine(fine,store),
            PreferenceEdit::Look(on)=>return self.graphics.edit_look(on,store),
            PreferenceEdit::CloseRelief(on)=>return self.graphics.edit_close_relief(on,store),
            PreferenceEdit::Shadows(edit)=>return self.graphics.edit_shadow(edit,store),
            PreferenceEdit::Water(on) => return self.graphics.set_water(on,store),
            _ => {}
        }
        let (key, value) = match edit {
            PreferenceEdit::TunnelView(mode)=>{self.tunnel_view=mode;("tunnelView",mode.as_str().into())}
            PreferenceEdit::Language(v) => {
                if self.lang == v {
                    return PersistenceOutcome::NotNeeded;
                }
                self.lang = v;
                ("lang", v.as_str().into())
            }
            PreferenceEdit::View(v) => {
                self.view = v;
                self.view_origin = ViewOrigin::Edited;
                ("playerView", v.as_str().into())
            }
            PreferenceEdit::FirstPerson(v) => {
                self.first_person.apply(v);
                ("firstPersonOptions", self.first_person.encoded())
            }
            PreferenceEdit::Difficulty(v) => {
                self.difficulty = v;
                ("difficulty", v.as_str().into())
            }
            PreferenceEdit::ToggleSound => {
                self.audio.on = !self.audio.on;
                ("sound", if self.audio.on { "" } else { "off" }.into())
            }
            PreferenceEdit::Volume(bus, n) => {
                self.audio.volumes[bus as usize] = volume_clamp(n);
                ("mix", self.audio.encoded_mix())
            }
            PreferenceEdit::Anc(v) => {
                self.audio.anc = v;
                ("anc", if v { "on" } else { "off" }.into())
            }
            PreferenceEdit::Radio(_)
            | PreferenceEdit::Character(_)
            | PreferenceEdit::GraphicsCustom(_)
            | PreferenceEdit::Reflections(_)|PreferenceEdit::Water(_)|PreferenceEdit::Shadows(_)|PreferenceEdit::Look(_)|PreferenceEdit::CloseRelief(_)|PreferenceEdit::Above(_)|PreferenceEdit::StreetDetail(_)|PreferenceEdit::GroundFine(_)|PreferenceEdit::Roof(_)|PreferenceEdit::Canopy(_)|PreferenceEdit::LightFx(_)|PreferenceEdit::Filtering(_)|PreferenceEdit::Sharpness(_)|PreferenceEdit::StreetDistance(_)|PreferenceEdit::Textures(_)|PreferenceEdit::Samples(_)|PreferenceEdit::PeopleShadows(_)|PreferenceEdit::Population(_)|PreferenceEdit::Probe(_) => unreachable!(),
            PreferenceEdit::Tab(v) => {
                self.tab = v;
                ("settingsTab", v.as_str().into())
            }
            // Source setMinimap: memory first, then the caught 'on'/'off' write.
            PreferenceEdit::Minimap(v) => {
                self.minimap = v;
                ("minimap", if v { "on" } else { "off" }.into())
            }
            PreferenceEdit::HelpFolded(v) => {
                self.help_folded = v;
                ("help-folded", if v { "1" } else { "" }.into())
            }
            PreferenceEdit::CrashSlowMo(v) => {
                self.crash_slow_mo=v;
                ("crashSlowMo",if v {"on"}else{"off"}.into())
            }
            // Source setMotionBlur: memory first, then the caught 'on'/'off' write.
            PreferenceEdit::MotionBlur(v) => {
                self.motion_blur = v;
                ("motionBlur", if v { "on" } else { "off" }.into())
            }
        };
        persist(store, key, &value)
    }
}
#[derive(Clone, Copy, Debug)]
pub enum PreferenceEdit {
    TunnelView(sop_core::source_cutaway::Mode),
    Difficulty(sop_core::police::GunDifficulty),
    Language(Lang),
    View(SourceView),
    FirstPerson(FirstPersonEdit),
    ToggleSound,
    Volume(Bus, f64),
    Anc(bool),
    Radio(bool),
    Tab(SettingsTab),
    Minimap(bool),
    CrashSlowMo(bool),
    HelpFolded(bool),
    MotionBlur(bool),
    /// Source saveCharacter (start screen Character / picker).
    Character(crate::character::Character),
    /// Source Graphics.setCustom (Custom's Glow round bright lights / AO).
    GraphicsCustom(super::graphics::CustomEdit),
    /// Source Graphics.setReflections (Settings > Wet streets).
    Reflections(super::graphics::Reflections),
    /// Source waterChoice (water=on/off), independent of the stored tier.
    Water(bool),
    Shadows(super::graphics::ShadowEdit),
    GroundFine(u8),
    Roof(super::graphics::RoofEdit),
    Canopy(bool),
    LightFx(bool),
    Filtering(u8),
    Sharpness(u8),
    StreetDistance(u8),
    Textures(bool),
    Samples(u32),
    PeopleShadows(bool),
    Population(super::graphics::PopulationEdit),
    Probe(bool),
    Look(bool),
    CloseRelief(bool),
    Above(bool),
    StreetDetail(bool),
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PersistenceOutcome {
    NotNeeded,
    Stored,
    Failed,
}
fn persist(store: &mut impl Storage, key: &str, value: &str) -> PersistenceOutcome {
    if store.set_item(key, value).is_ok() {
        PersistenceOutcome::Stored
    } else {
        PersistenceOutcome::Failed
    }
}
/// Source setRadioSaved: a caught write, with no additional getter/readback.
/// The backend-absent Preferences edit intentionally retains its later reread.
pub fn save_radio_intent(on: bool, store: &mut impl Storage) -> PersistenceOutcome {
    persist(store, "radio", if on { "on" } else { "off" })
}
/// Source radioOn: the exact caught read/default, also used after no-backend edits.
pub fn radio_intent(store: &impl Storage) -> bool {
    read(store, "radio").as_deref() != Some("off")
}
fn volume_clamp(n: f64) -> f64 {
    if n == 0.0 { 0.0 } else { n.clamp(0.0, 2.0) }
}

pub const HANDLING_KEYS: [&str; 5] = [
    "carHandling",
    "carHandling.overhead",
    "carHandling.first",
    "carHandling.third",
    "carHandling.vr",
];
/// Explicit optional native migration; never called during read. Every key is
/// attempted independently; failures do not resurrect a different handling mode.
pub fn migrate_handling(store: &mut impl Storage) -> [PersistenceOutcome; 5] {
    HANDLING_KEYS.map(|key| persist(store, key, "physical"))
}
