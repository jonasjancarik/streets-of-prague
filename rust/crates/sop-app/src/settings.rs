//! Shared view-model for the Source Settings rows a Rust host actually applies.
//! It holds no storage, clock, camera, renderer or gameplay authority: the host
//! reports the current values and what it can apply, then applies returned
//! edits through the canonical owners and preference store. Labels are the
//! Source settings.ts/cs.ts strings; native-only status and keyboard hints are
//! listed beside them. A Source row a host cannot apply stays visible with its
//! stored value and an explicit gate, never an editable control without effect.
//!
//! Pages: Main holds the graphics level and the everyday switches. The level
//! has its own page: pick one, then Apply, so moving from Ultra to Low rebuilds
//! the scene once. Graphics opens one short page per subject. Arrow keys change
//! a value, Enter opens or presses, Escape goes up one page. The three settings
//! that rebuild streets (spacing, distance, models) wait for Enter as well.
use crate::persistence::graphics::{Choice, REFLECTIONS, Reflections, Tier, GROUND_FINE_CHIPS, VIEW_DISTANCE_CHIPS};
use crate::persistence::preferences::{Lang, SourceView};
use std::fmt::Write;
mod population;
pub use population::Population;
use population::{FactorEntry,factor_label};
pub const POPULATION_CPU_BYTES:usize=population::CPU_BYTES;

pub const ROWS: usize = FIRST_ROW + ITEMS as usize + 3;
/// Widest line: a description of up to two drawn lines.
pub const WIDTH: usize = 128;
// Every data row has its own slot; the note and two hints follow the largest
// page. In particular RoofBack must never share storage with the row note.
const ITEMS: u8 = 9;
const FIRST_ROW: usize = 3;
const MESSAGE_ROW: usize = FIRST_ROW + ITEMS as usize;
/// Labels are padded to one column. Two spaces always precede the value.
const LABEL: usize = 40;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Key {
    Up,
    Down,
    Left,
    Right,
    Activate,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize)]
pub enum Page {
    Main,
    Overview,
    GraphicsMode,
    Graphics,
    Shadows,
    Materials,
    Roofs,
    Population,
    Quality,
    Image,
    Neural,
    Effects,
    SlowOffer,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize)]
pub enum Row {
    Neural, NrModel, NrProfile, NrIntensity, NrStructure, NrTone, NrSkin, NrReset,
    Overview, Fullscreen, SavePreset, LoadPreset,
    GraphicsMode,
    Classic,
    Enhanced,
    KeepLevel,
    SwitchAuto,
    // Main page.
    CameraView,
    FirstPerson,
    /// Opens the level picker; shows the level in use.
    Levels,
    /// Opens the Graphics page.
    Graphics,
    Minimap,
    Tunnels,
    CrashSlowMo,
    TouchDrive,
    Statistics,
    /// One level in the picker, and the button that starts it.
    Level(Choice),
    Apply,
    // Graphics page, one entry per subject.
    ShadowControls, Surfaces, RoofControls, PopulationControls, ImageQuality, Effects,
    /// Never listed. Hosts name a refused whole-level change with it.
    Quality,
    /// Last on every page below Main, for hosts without an Escape key.
    Back,
    StreamingMemory, StreetModels,
    /// Custom 'Glow round bright lights'.
    Glow,
    /// Custom 'AO (shade in corners and under cars)'.
    Ambient,
    WetStreets,
    Water,
    MotionBlur,
    SunSize, ShadowEdges, SunUpdates, LampSize, LampLevel, PeopleShadows, CarProbe,
    MaterialLook,CloseRelief,StreetDetail,Above,GroundFine,StreetDistance,RoofDetail,RoofClutter,CanopyLeaves,LightBeams,TextureFiltering,Sharpness,TextureResolution,Antialiasing,CrowdDensity,TrafficDensity,
}
pub const ORDER: [Row; 6] = [
    Row::Overview,
    Row::CameraView,
    Row::FirstPerson,
    Row::Minimap,
    Row::Tunnels,
    Row::CrashSlowMo,
];
const TOUCH_ORDER: [Row; 7] = {
    let mut rows = [Row::TouchDrive; 7];
    let mut i = 0;
    while i < ORDER.len() { rows[i] = ORDER[i]; i += 1; }
    rows
};
const STATS_ORDER:[Row;7]={
    let mut rows=TOUCH_ORDER;
    rows[6]=Row::Statistics;
    rows
};
const TOUCH_STATS_ORDER:[Row;8]={
    let mut rows=[Row::Statistics;8];
    let mut i=0;
    while i<TOUCH_ORDER.len(){rows[i]=TOUCH_ORDER[i];i+=1;}
    rows
};
pub const GRAPHICS_ORDER: [Row; 7] = [
    Row::ImageQuality,
    Row::ShadowControls,
    Row::Surfaces,
    Row::RoofControls,
    Row::PopulationControls,
    Row::Effects,
    Row::Back,
];
const SHADOW_ORDER:[Row;8]=[Row::SunSize,Row::ShadowEdges,Row::SunUpdates,Row::LampLevel,Row::LampSize,Row::PeopleShadows,Row::CarProbe,Row::Back];
const MODEL_LABELS:[&str;6]=["Lowest","Low","Medium","High","Ultra","Furthest (demanding)"];
const SUN_SIZES:[u32;5]=[512,1024,2048,4096,8192];
const SUN_NAMES:[&str;5]=["Very coarse (512)","Coarse (1024)","Normal (2048)","Sharp (4096)","Sharpest (8192, demanding)"];
const EDGES:[&str;3]=["Crisp","Soft","Softer further off"];
#[derive(Clone,Copy,Debug,PartialEq,Eq,serde::Serialize)]
pub struct Shadows{pub sun_size:u32,pub edges:u8,pub every_frame:bool,pub lamp_size:u32,pub lamp_level:u8,pub lamp_fixed:bool}
impl Default for Shadows{fn default()->Self{Self{sun_size:2048,edges:0,every_frame:false,lamp_size:2048,lamp_level:2,lamp_fixed:false}}}
const MATERIAL_ORDER:[Row;8]=[Row::MaterialLook,Row::CloseRelief,Row::StreetDetail,Row::GroundFine,Row::StreetDistance,Row::StreetModels,Row::Above,Row::Back];
const IMAGE_ORDER:[Row;5]=[Row::Antialiasing,Row::TextureFiltering,Row::TextureResolution,Row::StreamingMemory,Row::Back];
const EFFECTS_ORDER:[Row;6]=[Row::Glow,Row::Ambient,Row::WetStreets,Row::Water,Row::MotionBlur,Row::Back];
const QUALITY_ORDER:[Row;8]=[Row::Level(Choice::Auto),Row::Level(Choice::Ultra),Row::Level(Choice::High),Row::Level(Choice::Medium),
    Row::Level(Choice::Low),Row::Level(Choice::Lowest),Row::Apply,Row::Back];
pub(crate) const AUTO_CHOICES:[Choice;6]=[Choice::Auto,Choice::Ultra,Choice::High,Choice::Medium,Choice::Low,Choice::Lowest];
const POPULATION_ORDER:[Row;3]=[Row::CrowdDensity,Row::TrafficDensity,Row::Back];
const ROOF_ORDER:[Row;5]=[Row::RoofDetail,Row::RoofClutter,Row::CanopyLeaves,Row::LightBeams,Row::Back];
#[derive(Clone,Copy,Debug,PartialEq,Eq,serde::Serialize)]
pub struct Materials {pub above:bool,pub look:bool,pub close_relief:bool,pub street_detail:bool,pub ground_fine:u8,pub ground_flat:u8,pub roofs:bool,pub clutter:bool,pub canopy:bool,pub lights:bool}
impl Default for Materials{fn default()->Self{Self{above:false,look:true,close_relief:true,street_detail:true,ground_fine:2,ground_flat:8,roofs:true,clutter:true,canopy:true,lights:true}}}
/// Source chip order, without VR: no Rust host presents a headset view here.
const VIEWS: [SourceView; 3] = [SourceView::Overhead, SourceView::First, SourceView::Third];
/// settings.ts CUSTOM 'AO' options, ao 0..3.
const AMBIENT: [&str; 4] = ["Off", "Light", "Medium", "Strong"];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Edit {
    ManualQuality(Choice),
    Tunnels(sop_core::source_cutaway::Mode),
    View(SourceView),
    CrashSlowMo(bool),
    TouchDrive(bool),
    Statistics(bool),
    MotionBlur(bool),
    Minimap(bool),
    /// Source setCustom({ post }).
    Glow(bool),
    /// Source setCustom({ ao }), 0..3.
    Ambient(u8),
    /// Source setReflections.
    Reflections(Reflections),
    Water(bool),
    Shadows(crate::persistence::graphics::ShadowEdit),
    GroundFine(u8),
    #[cfg(not(target_arch="wasm32"))]
    StreamingMemory(u8),
    #[cfg(not(target_arch="wasm32"))]
    StreetModels(u8),
    StreetDistance(u8),
    Roof(crate::persistence::graphics::RoofEdit),
    Canopy(bool),
    LightFx(bool),
    Filtering(u8),
    Sharpness(u8),
    Samples(u32),
    PeopleShadows(bool),
    Probe(bool),
    Textures(bool),
    Population(crate::persistence::graphics::PopulationEdit),
    Look(bool),
    CloseRelief(bool),
    StreetDetail(bool),
    Above(bool),
}
#[cfg(not(target_arch="wasm32"))]
impl Edit {
    /// An edit starts with the settings that are currently in use. The
    /// host uses this recipe when changes span more than one live owner.
    pub fn custom_candidate(self, current: &crate::persistence::graphics::GraphicsPrefs)
        -> Result<crate::persistence::graphics::GraphicsPrefs, &'static str> {
        use crate::persistence::graphics::CustomEdit;
        Ok(match self {
            Self::Glow(on) => current.with_custom(CustomEdit { post:Some(on), ao:None }),
            Self::Ambient(ao) if ao <= 3 => current.with_custom(CustomEdit { post:None, ao:Some(ao) }),
            Self::Shadows(s) => current.with_shadow(s),
            Self::GroundFine(fine) if GROUND_FINE_CHIPS.contains(&fine) => current.with_ground_fine(fine),
            Self::StreetModels(i) => current.with_street_models(i)?,
            Self::StreetDistance(i) => current.with_view_distance(i)?,
            Self::Roof(s) => current.with_roof(s),
            Self::Canopy(on) => current.with_canopy(on),
            Self::LightFx(on) => current.with_light_fx(on),
            Self::Filtering(i) => current.with_filtering(i)?,
            Self::Sharpness(i) => current.with_sharpness(i)?,
            Self::Samples(n) => current.with_samples(n)?,
            Self::PeopleShadows(simple) => current.with_people_shadows(simple),
            Self::Probe(on) => current.with_probe(on),
            Self::Textures(half) => current.with_textures(half),
            Self::Population(edit) => current.with_population(edit)?,
            Self::Look(on) => current.with_look(on),
            Self::CloseRelief(on) => current.with_close_relief(on),
            Self::StreetDetail(on) => current.with_street_detail(on),
            Self::Above(on) => current.with_above(on),
            _ => return Err("not a Source Custom graphics edit"),
        })
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    ToggleFullscreen, SavePreset, LoadPreset,
    SaveGraphicsMode(bool),
    Neural(Neural),
    Ignored,
    Consumed,
    Edit(Edit),
    /// Give up the level that is being applied; the one in use stays.
    CancelLevel,
    /// Same first-person controls panel as F11, reachable from a controller.
    OpenFirstPerson,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize)]
pub enum Save {
    Automatic,
    Stored,
    SessionOnly,
    Failed,
}
/// Which Source settings this host can actually apply right now. A false flag
/// keeps the row visible, read-only, with the stored value preserved. Source
/// Graphics presets remain gated until every required tier consumer is ready.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize)]
pub struct Supports {
    /// Complete manual transaction. Source Auto is a separate required owner.
    pub manual_quality:bool,
    pub automatic_quality:bool,
    /// Automatic Source passage/tunnel cutaway is connected to accepted support.
    pub tunnels:bool,
    /// The host has the first-person field of view/look/walking camera panel.
    pub crowd_density:bool,
    pub traffic_density:bool,
    pub roof_quality:bool,
    pub canopy:bool,
    pub light_fx:bool,
    pub filtering:bool,
    pub sharpness:bool,
    pub textures:bool,
    pub antialiasing:bool,
    pub people_shadows:bool,
    pub probe:bool,
    pub first_person: bool,
    pub crash_camera: bool,
    /// The host draws a driving motion-blur pass that reads the preference.
    pub motion_blur: bool,
    /// The host draws a minimap that the preference shows or hides.
    pub minimap: bool,
    /// The host draws Source's glow from the graphics choice.
    pub glow: bool,
    /// The host draws Source's ambient shading (AO) from the graphics choice.
    pub ambient: bool,
    /// The host draws the wet streets' reflections from the Source setting.
    pub reflections: bool,
    /// Genuine prepared Source water, with its current/recovery shader input.
    pub water:bool,
    pub shadows:bool,
    pub materials:bool,
    pub street_detail:bool,
}
/// The graphics state the host reports for the Graphics page.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize)]
pub struct Graphics {
    pub fullscreen: Option<bool>,
    pub render_size: Option<[u32; 2]>,
    pub has_preset: bool,
    pub reload: bool,
    pub population:Population,
    /// The stored Source choice.
    pub choice: Choice,
    pub shadows:Shadows,
    pub materials:Materials,
    /// The level being prepared, or waiting for the scene to be ready.
    pub applying:Option<Choice>,
    pub preparing_level:bool,
    /// Per cent of the new level already prepared.
    pub level_progress:Option<u8>,
    pub ground_preparing:bool,
    pub filtering:Option<u8>,
    pub sharpness:Option<u8>,
    pub streaming_memory:Option<u8>,
    pub street_distance:Option<u8>,
    pub street_distance_ready:bool,
    pub street_models:Option<u8>,
    pub samples:Option<u32>,
    pub people_simple:Option<bool>,
    pub probe:Option<bool>,
    pub probe_preparing:bool,
    pub textures_requested_half:Option<bool>,
    pub textures_active_half:Option<bool>,
    pub sharpness_fixed:bool,
    /// All actual Source Look consumers, including fine leaves and car shade.
    pub look_ready:bool,
    /// Auto's level ("Auto (high)").
    pub auto_tier: Tier,
    /// What the choice draws: Custom's own glow/AO, else the level's.
    pub glow: bool,
    pub ambient: u8,
    pub reflections: Reflections,
    pub water: bool,
    /// A launch option fixes the effect for this run (Source ?post, ?ao).
    pub glow_fixed: bool,
    pub ambient_fixed: bool,
    /// Source POST.on this run: the motion blur is part of the same pass.
    pub post_on: bool,
    /// The owners are prepared for what is chosen: the post chain, the AO,
    /// and for Wet streets the street mirror (Full mirror) and the river's
    /// mirror (any choice but No reflections).
    pub post_ready: bool,
    pub ambient_ready: bool,
    pub reflections_ready: bool,
    /// The streets are wet enough for their reflections to show.
    pub wet: bool,
    /// The host refused the last change of this row and kept the previous one.
    pub refused: Option<Row>,
}
impl Default for Graphics {
    /// Source defaults on a desktop: Auto (High), the glow, no AO, lights reflect.
    fn default() -> Self {
        Self {
            population:Population::default(),
            choice: Choice::Auto,
            shadows:Default::default(),
            materials:Default::default(),
            applying:None,
            preparing_level:false,
            level_progress:None,
            ground_preparing:false,
            filtering:Some(2),
            streaming_memory:None,street_distance:None,street_distance_ready:false,street_models:None,
            fullscreen:None, render_size:None, has_preset:false, reload:false,
            sharpness:Some(0),sharpness_fixed:false,samples:Some(4),people_simple:Some(false),probe:Some(false),probe_preparing:false,
            textures_requested_half:Some(false),textures_active_half:None,
            look_ready:false,
            auto_tier: Tier::High,
            glow: true,
            ambient: 0,
            reflections: Reflections::Lights,
            water: true,
            glow_fixed: false,
            ambient_fixed: false,
            post_on: true,
            post_ready: true,
            ambient_ready: true,
            reflections_ready: true,
            wet: false,
            refused: None,
        }
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Snapshot {
    pub tunnel_view:sop_core::source_cutaway::Mode,
    /// The host's current camera, not the stored intent.
    pub view: SourceView,
    /// False while another owner (map, ride, flight) holds the camera.
    pub view_available: bool,
    /// Source motionBlurOn(): stored choice unless this run asked it off.
    pub motion_blur: bool,
    pub minimap: bool,
    /// Source opt-in, independent from motion blur.
    pub crash_slow_mo: bool,
    pub graphics: Graphics,
    pub supports: Supports,
    pub save: Save,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct DisplayKey {
    snapshot: Snapshot,
    page: Page,
    selected: u8,
    draft: Option<Draft>,
}
/// Picked on the page and not started yet.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Draft {
    Mode(bool),
    Level(Choice),
    /// A street setting and its position among that row's choices.
    Street(Row, u8),
}
mod neural;
pub use neural::Neural;
pub struct Panel {
    neural: Option<Neural>,
    // The running renderer and the choice stored for the next launch.
    graphics_mode: Option<(bool, bool)>,
    web_differs: bool,
    touch_drive: Option<bool>,
    statistics: Option<bool>,
    factor_entry:Option<FactorEntry>,
    /// A level was being prepared when the rows were last written.
    applying: bool,
    lang: Lang,
    open: bool,
    page: Page,
    selected: u8,
    draft: Option<Draft>,
    cache: Option<DisplayKey>,
    lines: [String; ROWS],
    revision: u64,
}
impl Default for Panel {
    fn default() -> Self {
        Self {
            neural: None,
            graphics_mode: None,
            web_differs: false,
            touch_drive: None,
            statistics: None,
            factor_entry:None,
            applying: false,
            lang: Lang::En,
            open: false,
            page: Page::Main,
            selected: 0,
            draft: None,
            cache: None,
            lines: std::array::from_fn(|_| String::with_capacity(WIDTH * 4)),
            revision: 0,
        }
    }
}
/// Left is off and Right is on, the way the switch is drawn. Enter flips.
/// Returns the new value only when it differs (no redundant write).
pub(crate) fn on_off(current: bool, step: i8) -> Option<bool> {
    let on = match step {
        0 => !current,
        -1 => false,
        _ => true,
    };
    (on != current).then_some(on)
}
/// A Source chip row: arrows stop at the ends, Enter cycles like a press.
fn chip(at: usize, len: usize, step: i8) -> Option<usize> {
    let next = match step {
        0 => (at + 1) % len,
        -1 => at.checked_sub(1)?,
        _ => (at + 1 < len).then_some(at + 1)?,
    };
    (next != at).then_some(next)
}
fn order(page: Page) -> &'static [Row] {
    match page {
        Page::GraphicsMode => &[Row::Classic, Row::Enhanced, Row::Apply, Row::Back],
        Page::Main => &ORDER,
        Page::Overview => &[Row::Levels, Row::Sharpness, Row::Graphics, Row::SavePreset, Row::LoadPreset, Row::Back],
        Page::Graphics => &GRAPHICS_ORDER,
        Page::Shadows => &SHADOW_ORDER,
        Page::Materials => &MATERIAL_ORDER,
        Page::Roofs => &ROOF_ORDER,
        Page::Population=>&POPULATION_ORDER,
        Page::Quality=>&QUALITY_ORDER,
        Page::Neural => &[Row::NrModel, Row::NrProfile, Row::NrIntensity, Row::NrStructure, Row::NrTone, Row::NrSkin, Row::NrReset, Row::Back],
        Page::Image=>&IMAGE_ORDER,
        Page::Effects=>&EFFECTS_ORDER,
        Page::SlowOffer=>&[Row::KeepLevel,Row::SwitchAuto],
    }
}
/// The page above and the row that opened this one.
fn parent(page: Page) -> Option<(Page, Row)> {
    Some(match page {
        Page::Main => return None,
        Page::Overview => (Page::Main, Row::Overview),
        Page::Graphics => (Page::Overview, Row::Graphics),
        Page::GraphicsMode => (Page::Overview, Row::GraphicsMode),
        Page::Quality => (Page::Overview, Row::Levels),
        Page::SlowOffer => (Page::Main, Row::Overview),
        Page::Shadows => (Page::Graphics, Row::ShadowControls),
        Page::Materials => (Page::Graphics, Row::Surfaces),
        Page::Roofs => (Page::Graphics, Row::RoofControls),
        Page::Population => (Page::Graphics, Row::PopulationControls),
        Page::Neural => (Page::Image, Row::Neural),
        Page::Image => (Page::Graphics, Row::ImageQuality),
        Page::Effects => (Page::Graphics, Row::Effects),
    })
}
fn opens(row: Row) -> Option<Page> {
    Some(match row {
        Row::Overview => Page::Overview,
        Row::Levels => Page::Quality,
        Row::Graphics => Page::Graphics,
        Row::GraphicsMode => Page::GraphicsMode,
        Row::ShadowControls => Page::Shadows,
        Row::Surfaces => Page::Materials,
        Row::RoofControls => Page::Roofs,
        Row::PopulationControls => Page::Population,
        Row::Neural => Page::Neural,
        Row::ImageQuality => Page::Image,
        Row::Effects => Page::Effects,
        _ => return None,
    })
}
/// Choices of the settings that rebuild streets, and the one in use.
fn street_choice(row: Row, g: Graphics) -> Option<(usize, usize)> {
    match row {
        Row::GroundFine => Some((GROUND_FINE_CHIPS.iter().position(|v| *v == g.materials.ground_fine).unwrap_or(1), GROUND_FINE_CHIPS.len())),
        Row::StreetDistance => Some((usize::from(g.street_distance.unwrap_or(2)), VIEW_DISTANCE_CHIPS.len())),
        Row::StreetModels => Some((usize::from(g.street_models.unwrap_or(4)), MODEL_LABELS.len())),
        _ => None,
    }
}
impl Panel {
    pub fn published_web_differs(&mut self, differs: bool) {
        if self.web_differs != differs {
            self.web_differs = differs;
            self.cache = None;
        }
    }

    /// Called only on touch-capable hosts. Appending the row preserves all
    /// existing menu indices and the non-touch keyboard wrap order.
    pub fn expose_touch_drive(&mut self, stick: bool) {
        if self.touch_drive != Some(stick) {
            let statistics=self.page==Page::Main && self.selected()==Row::Statistics;
            self.touch_drive = Some(stick);
            if statistics { self.selected = (self.order().len() - 1) as u8; }
            self.cache = None;
        }
    }
    pub fn expose_statistics(&mut self,enabled:bool){
        if self.statistics!=Some(enabled){
            let selected=self.selected();
            self.statistics=Some(enabled);
            if let Some(i)=self.order().iter().position(|row|*row==selected){self.selected=i as u8;}
            self.cache=None;
        }
    }
    pub fn expose_graphics_mode(&mut self, active: bool, saved: bool) {
        self.graphics_mode = Some((active, saved));
        self.cache = None;
    }
    fn can_edit(&self, row: Row, snapshot: Snapshot) -> bool {
        if self.page == Page::GraphicsMode && row == Row::Apply {
            return self.draft.is_some() && snapshot.graphics.applying.is_none();
        }
        editable(row, snapshot)
    }
    pub fn neural(&self) -> Option<Neural> { self.neural }
    pub fn expose_neural(&mut self, value: Neural) {
        if value.valid() {
            self.neural = Some(value);
            self.cache = None;
        }
    }
    fn order(&self) -> &'static [Row] {
        if self.page == Page::Image && self.neural.is_some() {
            return &[Row::Antialiasing, Row::Neural, Row::TextureFiltering, Row::TextureResolution, Row::StreamingMemory];
        }
        if self.page == Page::Overview && self.graphics_mode.is_some() {
            return &[Row::GraphicsMode, Row::Levels, Row::Sharpness, Row::Fullscreen,
                Row::Graphics, Row::SavePreset, Row::LoadPreset];
        }
        if self.page==Page::Main && self.statistics.is_some(){
            if self.touch_drive.is_some(){&TOUCH_STATS_ORDER}else{&STATS_ORDER}
        }else if self.page == Page::Main && self.touch_drive.is_some() {
            &TOUCH_ORDER
        } else {
            let rows = order(self.page);
            // The title line, Escape and B already lead back here.
            if cfg!(target_arch="wasm32") || rows.last() != Some(&Row::Back) { rows } else { &rows[..rows.len()-1] }
        }
    }
    /// The rows of the current page, in order.
    pub fn listed(&self) -> &'static [Row] {
        self.order()
    }
    pub fn is_open(&self) -> bool {
        self.open
    }
    pub fn page(&self) -> Page {
        self.page
    }
    pub fn selected(&self) -> Row {
        self.order()[usize::from(self.selected)]
    }
    /// Shortcuts are hit only on the exact footer written by this panel.
    pub fn pointer_footer(&self,row:usize)->Option<&str>{
        (self.open&&self.cache.is_some()&&(row==MESSAGE_ROW+2)).then(||self.lines[row].as_str())
    }
    pub fn pointer_item(&self,row:usize)->Option<usize>{
        (self.open&&self.cache.is_some()).then_some(row.checked_sub(FIRST_ROW)?).filter(|i|*i<self.order().len())
    }
    pub fn pointer_focus(&mut self,item:usize)->bool{
        if !self.open||item>=self.order().len()||usize::from(self.selected)==item{return false;}
        self.factor_entry=None;self.leave_row();self.selected=item as u8; self.cache=None; true
    }
    pub fn revision(&self) -> u64 {
        self.revision
    }
    pub fn language(&self) -> Lang {
        self.lang
    }
    pub fn set_language(&mut self, lang: Lang) {
        if self.lang != lang {
            self.lang = lang;
            self.cache = None;
        }
    }
    /// Nested under the host's pause, which keeps the pause lease and prior state.
    pub fn open(&mut self) {
        self.open = true;
        self.cache = None;
    }
    pub fn offer_auto(&mut self) {
        if self.open && self.page==Page::Main && self.factor_entry.is_none() {
            self.page=Page::SlowOffer;
            self.selected=0;
            self.cache=None;
        }
    }
    fn show(&mut self, page: Page, row: Option<Row>) {
        self.page = page;
        self.draft = None;
        self.selected = row.and_then(|row| self.order().iter().position(|r| *r == row)).unwrap_or(0) as u8;
        self.cache = None;
    }
    /// A street value that was only being looked at goes back with the focus.
    fn leave_row(&mut self) {
        if matches!(self.draft, Some(Draft::Street(..))) { self.draft = None; }
    }
    /// Leave the whole panel; returns whether it was open. The next open
    /// starts on the main page, on the row that led to the page left.
    pub fn close(&mut self) -> bool {
        let was = self.open;
        self.open = false;
        self.factor_entry=None;
        self.leave_graphics();
        self.cache = None;
        was
    }
    /// Escape/B: one page up; the main page closes. Returns whether the
    /// panel is still open.
    pub fn back(&mut self) -> bool {
        if self.factor_entry.take().is_some(){self.cache=None;return true;}
        if self.open && let Some((page,row))=parent(self.page) {
            self.show(page,Some(row));
            return true;
        }
        self.close();
        false
    }
    fn leave_graphics(&mut self) {
        while let Some((page,row))=parent(self.page) { self.show(page,Some(row)); }
        self.draft=None;
    }
    /// Whole scene replacement discards the menu stack.
    pub fn dismiss(&mut self) {
        self.open = false;
        self.factor_entry=None;
        self.page = Page::Main;
        self.selected = 0;
        self.draft = None;
        self.cache = None;
    }
    pub fn input(&mut self, key: Key, s: Snapshot) -> Action {
        if !self.open {
            return Action::Ignored;
        }
        if self.factor_entry.is_some(){return self.factor_input(key,s);}
        let step: i8 = match key {
            Key::Up | Key::Down => {
                self.leave_row();
                self.selected = if key == Key::Down {
                    (self.selected + 1) % self.order().len() as u8
                } else {
                    (self.selected + self.order().len() as u8 - 1) % self.order().len() as u8
                };
                return Action::Consumed;
            }
            Key::Left => -1,
            Key::Right => 1,
            Key::Activate => 0,
        };
        let g = s.graphics;
        let row = self.selected();
        if !self.can_edit(row, s) {
            return Action::Consumed;
        }
        if let Some(page)=opens(row) {
            // Right follows the arrow drawn on the row.
            if step>=0 {
                let focus = match page {
                    Page::GraphicsMode => self.graphics_mode.map(|(_, saved)| if saved { Row::Enhanced } else { Row::Classic }),
                    Page::Quality => Some(Row::Level(g.applying.unwrap_or(g.choice))),
                    _ => None,
                };
                self.show(page, focus);
            }
            return Action::Consumed;
        }
        if let Some((at,len))=street_choice(row,g) {
            let shown=match self.draft { Some(Draft::Street(r,i)) if r==row => usize::from(i), _ => at };
            if step==0 && shown!=at {
                self.draft=None;
                self.cache=None;
                return Action::Edit(match row {
                    Row::GroundFine => Edit::GroundFine(GROUND_FINE_CHIPS[shown]),
                    #[cfg(not(target_arch="wasm32"))]
                    Row::StreetModels => Edit::StreetModels(shown as u8),
                    _ => Edit::StreetDistance(shown as u8),
                });
            }
            if let Some(next)=chip(shown,len,step) {
                self.draft=(next!=at).then_some(Draft::Street(row,next as u8));
                self.cache=None;
            }
            return Action::Consumed;
        }
        match row {
            Row::NrModel | Row::NrProfile | Row::NrIntensity | Row::NrStructure | Row::NrTone | Row::NrSkin | Row::NrReset => self.neural.map_or(Action::Consumed, |n| n.change(row, step)),
            Row::SavePreset if step == 0 => Action::SavePreset,
            Row::LoadPreset if step == 0 => Action::LoadPreset,
            Row::Fullscreen if on_off(g.fullscreen.unwrap_or(false), step).is_some() => Action::ToggleFullscreen,
            Row::KeepLevel|Row::SwitchAuto=>{
                if step!=0 {return Action::Consumed;}
                self.leave_graphics();
                self.cache=None;
                if row==Row::SwitchAuto{Action::Edit(Edit::ManualQuality(Choice::Auto))}else{Action::Consumed}
            },
            Row::Back if step==0=>{self.back();Action::Consumed},
            Row::Classic | Row::Enhanced if step == 0 => {
                let Some((_, saved)) = self.graphics_mode else { return Action::Consumed };
                let enhanced = row == Row::Enhanced;
                self.draft = (enhanced != saved).then_some(Draft::Mode(enhanced));
                if self.draft.is_some() && let Some(i) = self.order().iter().position(|r| *r == Row::Apply) {
                    self.selected = i as u8;
                }
                self.cache = None;
                Action::Consumed
            }
            Row::Apply if self.page == Page::GraphicsMode && step == 0 => {
                if g.applying.is_some() { return Action::Consumed; }
                self.cache = None;
                match self.draft.take() {
                    Some(Draft::Mode(on)) => Action::SaveGraphicsMode(on),
                    _ => Action::Consumed,
                }
            }
            Row::Level(choice) if step==0=>{
                self.draft=(choice!=g.choice).then_some(Draft::Level(choice));
                // Enter again, or a click on the button, starts it.
                if self.draft.is_some() && let Some(i)=self.order().iter().position(|r|*r==Row::Apply) {self.selected=i as u8;}
                self.cache=None;
                Action::Consumed
            }
            Row::Apply if step==0=>{
                if g.applying.is_some() {return Action::CancelLevel;}
                let Some(Draft::Level(choice))=self.draft.take() else {return Action::Consumed};
                self.cache=None;
                Action::Edit(Edit::ManualQuality(choice))
            }
            Row::CrowdDensity|Row::TrafficDensity=>self.population_chip(row,step,s),
            Row::CameraView => {
                let at = VIEWS.iter().position(|v| *v == s.view);
                let next = match (at, step) {
                    // Enter cycles like a chip press; arrows stop at the ends.
                    (Some(i), _) => match chip(i, VIEWS.len(), step) {
                        Some(next) => next,
                        None => return Action::Consumed,
                    },
                    // An imported VR intent: any press picks a supported view.
                    (None, _) => VIEWS.len() - 1,
                };
                Action::Edit(Edit::View(VIEWS[next]))
            }
            Row::FirstPerson if step == 0 => Action::OpenFirstPerson,
            Row::MaterialLook=>on_off(g.materials.look,step).map_or(Action::Consumed,|on|Action::Edit(Edit::Look(on))),
            Row::Above=>on_off(g.materials.above,step).map_or(Action::Consumed,|on|Action::Edit(Edit::Above(on))),
            Row::StreetDetail=>on_off(g.materials.street_detail,step).map_or(Action::Consumed,|on|Action::Edit(Edit::StreetDetail(on))),
            Row::RoofDetail=>on_off(g.materials.roofs,step).map_or(Action::Consumed,|on|Action::Edit(Edit::Roof(crate::persistence::graphics::RoofEdit::Detail(on)))),
            Row::CarProbe=>chip(usize::from(g.probe.unwrap_or(false)),2,step).map_or(Action::Consumed,|i|Action::Edit(Edit::Probe(i==1))),
            Row::PeopleShadows=>chip(usize::from(g.people_simple.unwrap_or(false)),2,step).map_or(Action::Consumed,|i|Action::Edit(Edit::PeopleShadows(i==1))),
            Row::Antialiasing=>chip(usize::from(g.samples.unwrap_or(4)==4),2,step).map_or(Action::Consumed,|i|Action::Edit(Edit::Samples(if i==0{0}else{4}))),
            Row::TextureResolution=>chip(usize::from(!g.textures_requested_half.unwrap_or(false)),2,step).map_or(Action::Consumed,|i|Action::Edit(Edit::Textures(i==0))),
            Row::Sharpness=>chip(usize::from(g.sharpness.unwrap_or(0)),crate::persistence::graphics::SCALES.len(),step).map_or(Action::Consumed,|i|Action::Edit(Edit::Sharpness(i as u8))),
            Row::TextureFiltering=>chip(usize::from(g.filtering.unwrap_or(2)),5,step).map_or(Action::Consumed,|i|Action::Edit(Edit::Filtering(i as u8))),
            Row::LightBeams=>on_off(g.materials.lights,step).map_or(Action::Consumed,|on|Action::Edit(Edit::LightFx(on))),
            Row::CanopyLeaves=>on_off(g.materials.canopy,step).map_or(Action::Consumed,|on|Action::Edit(Edit::Canopy(on))),
            Row::RoofClutter=>on_off(g.materials.clutter,step).map_or(Action::Consumed,|on|Action::Edit(Edit::Roof(crate::persistence::graphics::RoofEdit::Clutter(on)))),
            #[cfg(target_arch="wasm32")]
            Row::StreamingMemory=>Action::Consumed,
            #[cfg(not(target_arch="wasm32"))]
            Row::StreamingMemory=>chip(usize::from(g.streaming_memory.unwrap_or(0)),5,step).map_or(Action::Consumed,|i|Action::Edit(Edit::StreamingMemory(i as u8))),
            Row::CloseRelief=>on_off(g.materials.close_relief,step).map_or(Action::Consumed,|on|Action::Edit(Edit::CloseRelief(on))),
            Row::SunSize=>chip(SUN_SIZES.iter().position(|n|*n==g.shadows.sun_size).unwrap_or(2),SUN_SIZES.len(),step).map_or(Action::Consumed,|i|Action::Edit(Edit::Shadows(crate::persistence::graphics::ShadowEdit::SunSize(SUN_SIZES[i])))),
            Row::ShadowEdges=>chip(usize::from(g.shadows.edges.min(2)),3,step).map_or(Action::Consumed,|i|Action::Edit(Edit::Shadows(crate::persistence::graphics::ShadowEdit::Edges{blur:if i==0{1}else{2},soft:i==2}))),
            Row::SunUpdates=>chip(usize::from(g.shadows.every_frame),2,step).map_or(Action::Consumed,|i|Action::Edit(Edit::Shadows(crate::persistence::graphics::ShadowEdit::EveryFrame(i!=0)))),
            Row::LampSize=>chip(usize::from(g.shadows.lamp_size==2048),2,step).map_or(Action::Consumed,|i|Action::Edit(Edit::Shadows(crate::persistence::graphics::ShadowEdit::LampSize(if i==0{1024}else{2048})))),
            Row::LampLevel=>chip(usize::from(g.shadows.lamp_level.min(3)),4,step).map_or(Action::Consumed,|i|Action::Edit(Edit::Shadows(crate::persistence::graphics::ShadowEdit::LampLevel(i as u8)))),
            Row::Glow => {
                on_off(g.glow, step).map_or(Action::Consumed, |on| Action::Edit(Edit::Glow(on)))
            }
            Row::Ambient => chip(usize::from(g.ambient.min(3)), AMBIENT.len(), step)
                .map_or(Action::Consumed, |n| Action::Edit(Edit::Ambient(n as u8))),
            Row::WetStreets => {
                let at = REFLECTIONS
                    .iter()
                    .position(|r| *r == g.reflections)
                    .unwrap_or(1);
                chip(at, REFLECTIONS.len(), step).map_or(Action::Consumed, |n| {
                    Action::Edit(Edit::Reflections(REFLECTIONS[n]))
                })
            }
            Row::Water => on_off(g.water,step).map_or(Action::Consumed,|on|Action::Edit(Edit::Water(on))),
            Row::Statistics => on_off(self.statistics.unwrap_or(false),step).map_or(Action::Consumed,|on|Action::Edit(Edit::Statistics(on))),
            Row::TouchDrive => on_off(self.touch_drive.unwrap_or(false), step)
                .map_or(Action::Consumed, |stick| Action::Edit(Edit::TouchDrive(stick))),
            Row::CrashSlowMo => on_off(s.crash_slow_mo, step)
                .map_or(Action::Consumed, |on| Action::Edit(Edit::CrashSlowMo(on))),
            Row::MotionBlur => on_off(s.motion_blur, step)
                .map_or(Action::Consumed, |on| Action::Edit(Edit::MotionBlur(on))),
            Row::Minimap => on_off(s.minimap, step)
                .map_or(Action::Consumed, |on| Action::Edit(Edit::Minimap(on))),
            Row::Tunnels=>{let modes=sop_core::source_cutaway::Mode::ALL;chip(modes.iter().position(|m|*m==s.tunnel_view).unwrap_or(0),3,step).map_or(Action::Consumed,|i|Action::Edit(Edit::Tunnels(modes[i])))},
            _ => Action::Consumed,
        }
    }
    /// Retained text rows. No storage, clock or camera work; unchanged
    /// snapshots return the same storage without formatting.
    pub fn rows(&mut self, snapshot: Snapshot) -> &[String] {
        // Cancel is gone once the level is ready: go on from the level in use.
        let applying = snapshot.graphics.applying.is_some();
        if std::mem::replace(&mut self.applying, applying) && !applying
            && self.page == Page::Quality && self.draft.is_none() && self.selected() == Row::Apply
            && let Some(i) = self.order().iter().position(|r| *r == Row::Level(snapshot.graphics.choice)) {
            self.selected = i as u8;
        }
        let key = DisplayKey {
            snapshot,
            page: self.page,
            selected: self.selected,
            draft: self.draft,
        };
        if self.cache == Some(key) {
            return &self.lines;
        }
        self.cache = Some(key);
        self.revision = self.revision.saturating_add(1);
        for line in &mut self.lines {
            line.clear();
        }
        let t = |en| text(self.lang, en);
        self.lines[0].push_str(t(TITLE));
        if self.page != Page::Main {
            self.lines[0].push_str(" | ");
            self.lines[0].push_str(t(title(self.page)));
        }
        self.lines[1].push_str(match (self.web_differs && self.page==Page::Main, self.lang) {
            (true, Lang::En) => "The web version differs. F1, then W and U",
            (true, Lang::Cs) => "Webová verze se liší. F1, potom W a U",
            _ => t(saved(snapshot.save)),
        });
        for (i, row) in self.order().iter().enumerate() {
            let (label, value) = self.shown(*row, snapshot);
            let mark = self.mark(*row, snapshot);
            let line = &mut self.lines[FIRST_ROW + i];
            line.push_str(if i == usize::from(self.selected) {
                " - "
            } else {
                "   "
            });
            if i==usize::from(self.selected)&&let Some(entry)=&self.factor_entry{let _=write!(line,"{}: {}",t("Times the usual"),entry.text());continue;}
            let label = t(label);
            line.push_str(label);
            if *row == Row::Apply {
                if !value.is_empty() { let _ = write!(line, " {}", t(value)); }
            } else if !value.is_empty() {
                for _ in label.chars().count()..LABEL {
                    line.push(' ');
                }
                let _ = write!(line, "  {}", t(value));
                if let (Row::Level(choice), Some(done)) = (*row, snapshot.graphics.level_progress)
                    && snapshot.graphics.applying == Some(choice) {
                    let _ = write!(line, " {done} %");
                }
            }
            if *row == Row::Sharpness && let Some([w,h]) = snapshot.graphics.render_size {
                let _ = write!(line, "  {w} × {h}");
            }
            line.push_str(mark);
        }
        let note = self.note(snapshot);
        self.lines[MESSAGE_ROW].push_str(t(note));
        if self.selected()==Row::CrowdDensity&&snapshot.graphics.population.restart_needed()&&snapshot.graphics.refused!=Some(Row::CrowdDensity){
            let _=write!(self.lines[MESSAGE_ROW]," {} {}×.",t("There is room now for"),snapshot.graphics.population.room);
        }
        if self.factor_entry.is_some(){self.lines[MESSAGE_ROW].clear();self.lines[MESSAGE_ROW].push_str(t("Type a number from 0 to 10."));}
        self.lines[MESSAGE_ROW + 2].push_str(t(self.hint(snapshot)));
        debug_assert!(self.lines.iter().all(|l| l.chars().count() <= WIDTH), "{:?}", self.lines);
        &self.lines
    }
    /// Label and value as they stand on the page, including what is picked
    /// and not applied yet.
    fn shown(&self, row: Row, s: Snapshot) -> (&'static str, &'static str) {
        let g = s.graphics;
        if matches!(row, Row::Neural | Row::NrModel | Row::NrProfile | Row::NrIntensity | Row::NrStructure | Row::NrTone | Row::NrSkin | Row::NrReset) {
            return (cell(row, s, None, None).0, self.neural.map_or("", |n| n.value(row)));
        }
        match (row, self.draft) {
            (Row::GraphicsMode, _) => ("Graphics mode", if self.graphics_mode.is_some_and(|(_, saved)| saved) { "Enhanced" } else { "Classic" }),
            (Row::Classic | Row::Enhanced, draft) => {
                let (active, saved) = self.graphics_mode.unwrap_or_default();
                let on = row == Row::Enhanced;
                (if on { "Enhanced (experimental)" } else { "Classic" },
                    if draft == Some(Draft::Mode(on)) { "Selected" }
                    else if active == on { "In use" }
                    else if saved == on { "Next launch" } else { "" })
            }
            (Row::Apply, draft) if self.page == Page::GraphicsMode => ("Apply", match draft {
                Some(Draft::Mode(true)) => "Enhanced",
                Some(Draft::Mode(false)) => "Classic",
                _ => "",
            }),
            (Row::Level(choice), draft) => (
                if choice==Choice::Auto && g.choice==Choice::Auto {preset_label(choice,g.auto_tier)} else {level_name(choice)},
                if g.applying==Some(choice) {"Applying"} else if g.applying.is_none() && draft==Some(Draft::Level(choice)) {"Selected"}
                    else if g.choice==choice {"In use"} else {""},
            ),
            (Row::Apply, draft) => match (g.applying, draft) {
                (Some(_), _) => ("Cancel", ""),
                (None, Some(Draft::Level(choice))) => ("Apply", level_name(choice)),
                _ => ("Apply", ""),
            },
            (_, Some(Draft::Street(r, i))) if r == row => {
                let mut s = s;
                match row {
                    Row::GroundFine => s.graphics.materials.ground_fine = GROUND_FINE_CHIPS[usize::from(i)],
                    Row::StreetModels => s.graphics.street_models = Some(i),
                    _ => s.graphics.street_distance = Some(i),
                }
                cell(row, s, self.touch_drive, self.statistics)
            }
            _ => cell(row, s, self.touch_drive, self.statistics),
        }
    }
    /// The control ending of a row, as sop_render's `split_menu_mark` reads it.
    fn mark(&self, row: Row, s: Snapshot) -> &'static str {
        let g = s.graphics;
        if !self.can_edit(row, s) { return " [-]"; }
        match row {
            Row::Classic | Row::Enhanced => {
                let picked = match self.draft {
                    Some(Draft::Mode(on)) => on,
                    _ => self.graphics_mode.unwrap_or_default().1,
                };
                if picked == (row == Row::Enhanced) { " [o]" } else { " [ ]" }
            }
            Row::Level(choice) => {
                let picked = match (g.applying, self.draft) {
                    (Some(c), _) | (None, Some(Draft::Level(c))) => c,
                    _ => g.choice,
                };
                if picked == choice { " [o]" } else { " [ ]" }
            }
            Row::NrReset | Row::SavePreset | Row::LoadPreset => " [!]",
            Row::Apply if g.applying.is_some() || matches!(self.draft, Some(Draft::Level(_) | Draft::Mode(_))) => " [!]",
            Row::Apply => " [-]",
            Row::KeepLevel | Row::SwitchAuto | Row::Back => "",
            Row::FirstPerson => " [>]",
            row if opens(row).is_some() => " [>]",
            _ => " [<] [>]",
        }
    }
    fn hint(&self, s: Snapshot) -> &'static str {
        if self.factor_entry.is_some() { return HINTS[3]; }
        if s.graphics.applying.is_some() { return HINTS[4]; }
        if matches!(self.draft, Some(Draft::Street(..))) { return HINTS[2]; }
        match self.mark(self.selected(), s) { " [<] [>]" => HINTS[0], " [-]" => HINTS[5], _ => HINTS[1] }
    }
    fn note(&self, s: Snapshot) -> &'static str {
        let g = s.graphics;
        if g.reload { return "Saved. Reload the page to apply this preset."; }
        if cfg!(target_arch="wasm32") && matches!(self.selected(), Row::LoadPreset | Row::Apply)
            && self.can_edit(self.selected(), s) {
            return "Save your game first. Reload the page after applying quality settings.";
        }
        if self.page == Page::GraphicsMode {
            if self.draft.is_some() { return "Apply saves this mode. Restart the game to use it."; }
            if self.graphics_mode.is_some_and(|(active, saved)| active != saved) {
                return "Mode saved. Restart the game to switch graphics.";
            }
            return "Enhanced adds indirect light, reflections and shop shadows. Detail follows the graphics level.";
        }
        if matches!(self.draft, Some(Draft::Street(..))) {
            return "Press Enter to rebuild the streets with this value. Moving away keeps the old one.";
        }
        match self.selected() {
            Row::Level(_) | Row::Apply if g.refused==Some(Row::Quality) && self.draft.is_none() && g.applying.is_none() => REFUSED,
            Row::Level(_) | Row::Apply if g.applying.is_some() && g.preparing_level => "Preparing the new level. The picture stays still until it is ready.",
            Row::Level(_) | Row::Apply if g.applying.is_some() => "The scene is still loading. The new level starts as soon as it can.",
            Row::Level(choice) => level_note(choice),
            Row::Apply => match self.draft {
                Some(Draft::Level(choice)) => level_note(choice),
                _ => "Pick a level first. The game then prepares it once.",
            },
            row => message(row, s),
        }
    }
    /// The same rows, localized and structured, for hosts that present them
    /// as accessible widgets (browser listbox) instead of HUD text.
    pub fn items(&self, snapshot: Snapshot) -> Items {
        let t = |en| text(self.lang, en);
        Items {
            row_count:self.order().len(),
            page: self.page,
            title: [t(TITLE), t(title(self.page))],
            rows: std::array::from_fn(|i| {
                let row = self.order().get(i).copied().unwrap_or(Row::Back);
                let (label, value) = self.shown(row, snapshot);
                Item {
                    row,
                    label: t(label),
                    value: t(value),
                    selected: i<self.order().len()&&i == usize::from(self.selected),
                    editable: i<self.order().len()&&self.can_edit(row, snapshot),
                }
            }),
            message: t(self.note(snapshot)),
            hints: [t(self.hint(snapshot)), ""],
        }
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize)]
pub struct Item {
    pub row: Row,
    pub label: &'static str,
    pub value: &'static str,
    pub selected: bool,
    /// False for a gate: the value is shown, never changed by this host.
    pub editable: bool,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize)]
pub struct Items {
    pub row_count:usize,
    pub page: Page,
    pub title: [&'static str; 2],
    pub rows: [Item; ITEMS as usize],
    pub message: &'static str,
    pub hints: [&'static str; 2],
}
const TITLE: &str = "SETTINGS - GAME PAUSED";
fn title(page: Page) -> &'static str {
    match page {
        Page::Main => "Display",
        Page::Overview => "Graphics options",
        Page::Graphics => "Advanced settings",
        Page::GraphicsMode => "Graphics mode",
        Page::Quality => "Quality preset",
        Page::Shadows => "Shadows and reflections",
        Page::Materials => "Streets and surfaces",
        Page::Roofs => "Roofs, trees and lights",
        Page::Population => "People and traffic",
        Page::Neural => "DLSS 5 NR",
        Page::Image => "Image quality",
        Page::Effects => "Effects and water",
        Page::SlowOffer => "The game is running slowly",
    }
}
const HINTS: [&str; 6] = [
    "UP DOWN Select - LEFT RIGHT Change - ESC Back",
    "UP DOWN Select - ENTER Choose - ESC Back",
    "LEFT RIGHT Change - ENTER Apply - ESC Back",
    "UP DOWN Change - ENTER Apply - ESC Cancel",
    "ESC Cancel",
    "UP DOWN Select - ESC Back",
];
const REFUSED: &str = "This couldn't be changed. The previous setting stays.";
fn saved(save: Save) -> &'static str {
    match save {
        Save::Automatic => "Settings save automatically",
        Save::Stored => "Changes saved",
        Save::SessionOnly => "Changes last until you quit",
        Save::Failed => "Settings could not be saved",
    }
}
fn level_name(choice: Choice) -> &'static str {
    match choice { Choice::Auto => "Auto", _ => preset_label(choice, Tier::High) }
}
/// What each level draws (persistence/graphics.rs LEVELS), in a sentence.
fn level_note(choice: Choice) -> &'static str {
    match choice {
        Choice::Auto => "Follows your frame rate and moves between levels by itself.",
        Choice::Ultra => "The sharpest shadows, cars that mirror the street and the longest view. Needs a fast graphics card.",
        Choice::High => "Full detail with sharp edges, full crowds and glowing lights. Best for most gaming PCs.",
        Choice::Medium => "Full streets with slightly fewer people. Rougher edges and no glow round lights.",
        Choice::Low => "Simpler surfaces, fewer people and cars, and a shorter view.",
        Choice::Lowest => "A softer picture with quiet streets and basic detail. For slow or older computers.",
        Choice::Custom => "Your own mix from Graphics options.",
    }
}
/// settings.ts GRAPHICS labels; Auto shows its level ('Auto ({tier})').
/// Source graphics.ts Graphics.cycle(), including the return from Custom to Auto.
pub fn next_graphics_choice(current: Choice) -> Choice {
    let i=AUTO_CHOICES.iter().position(|&c|c==current).unwrap_or(AUTO_CHOICES.len()-1);
    AUTO_CHOICES[(i+1)%AUTO_CHOICES.len()]
}
pub fn choice_label(g: Graphics) -> &'static str {
    preset_label(g.choice, g.auto_tier)
}
pub(crate) fn preset_label(choice: Choice, auto_tier: Tier) -> &'static str {
    match choice {
        Choice::Auto => match auto_tier {
            Tier::Ultra => "Auto (ultra)",
            Tier::High => "Auto (high)",
            Tier::Medium => "Auto (medium)",
            Tier::Low => "Auto (low)",
            Tier::Lowest => "Auto (lowest)",
        },
        Choice::Ultra => "Ultra",
        Choice::High => "High",
        Choice::Medium => "Medium",
        Choice::Low => "Low",
        Choice::Lowest => "Lowest",
        Choice::Custom => "Custom",
    }
}
/// English label and value keys for one row.
fn cell(row: Row, s: Snapshot, touch: Option<bool>, statistics: Option<bool>) -> (&'static str, &'static str) {
    let on = |v: bool| if v { "On" } else { "Off" };
    let g = s.graphics;
    match row {
        Row::CameraView => (
            "Camera view",
            match s.view {
                SourceView::Overhead => "From above",
                SourceView::First => "First person",
                SourceView::Third => "Third person",
                SourceView::Vr => "VR",
            },
        ),
        Row::FirstPerson => ("First-person view", ""),
        Row::KeepLevel=>("Keep these settings",""),
        Row::SwitchAuto=>("Switch to Auto",""),
        Row::Levels if g.applying.is_some() => ("Quality preset","Applying"),
        Row::Levels | Row::Quality => ("Quality preset",choice_label(g)),
        Row::Level(choice) => (level_name(choice),""),
        Row::Apply => ("Apply",""),
        Row::GraphicsMode => ("Graphics mode", ""),
        Row::Classic => ("Classic", ""),
        Row::Enhanced => ("Enhanced (experimental)", ""),
        Row::Back => ("Back",""),
        Row::Overview => ("Graphics options",choice_label(g)),
        Row::Fullscreen => ("Fullscreen",on(g.fullscreen.unwrap_or(false))),
        Row::SavePreset => ("Save preset", if g.has_preset {"Replace saved"} else {""}),
        Row::LoadPreset => ("Load preset", if g.has_preset {""} else {"Empty"}),
        Row::Graphics => ("Advanced settings",""),
        Row::Neural => ("DLSS 5 NR", ""),
        Row::NrModel => ("Model", ""),
        Row::NrProfile => ("Profile", ""),
        Row::NrIntensity => ("Intensity", ""),
        Row::NrStructure => ("Surface detail", ""),
        Row::NrTone => ("Local tone", ""),
        Row::NrSkin => ("Skin detail", ""),
        Row::NrReset => ("Reset strengths", ""),
        Row::ImageQuality => ("Image quality",""),
        Row::ShadowControls => ("Shadows and reflections",""),
        Row::Surfaces => ("Streets and surfaces",""),
        Row::RoofControls => ("Roofs, trees and lights",""),
        Row::PopulationControls => ("People and traffic",""),
        Row::Effects => ("Effects and water",""),
        Row::MaterialLook=>("Grime, leaves and weathering",on(g.materials.look)),
        Row::CloseRelief=>("Relief up close",on(g.materials.close_relief)),
        Row::Above=>("Street models from above",if g.materials.above{"When zoomed in (demanding)"}else{"Off"}),
        Row::StreetDetail=>("Hedges and grass up close",on(g.materials.street_detail)),
        Row::GroundFine=>("Ground spacing",match g.materials.ground_fine{1=>"Fine (1 m, demanding)",2=>"Normal (2 m)",4=>"Coarse (4 m)",_=>"Custom"}),
        Row::StreetModels=>("Detailed models up close",g.street_models.and_then(|i|MODEL_LABELS.get(usize::from(i)).copied()).unwrap_or("Custom (kept)")),
        Row::StreamingMemory=>("Streaming memory",if g.choice==Choice::Custom {match g.streaming_memory{Some(1)=>"2 GiB",Some(2)=>"3 GiB",Some(3)=>"4 GiB",Some(4)=>"6 GiB",_=>"Auto"}}else{"Auto"}),
        Row::StreetDistance=>("View distance from the street",match g.street_distance{Some(0)=>"250 m",Some(1)=>"300 m",Some(2)=>"400 m",Some(3)=>"500 m",Some(4)=>"700 m (demanding)",Some(5)=>"1000 m (demanding)",_=>"Custom (kept)"}),
        Row::CrowdDensity=>("People in the streets",factor_label(g.population.crowd_bits)),
        Row::TrafficDensity=>("Moving cars",factor_label(g.population.traffic_bits)),
        Row::RoofDetail=>("Detailed roofs",on(g.materials.roofs)),
        Row::RoofClutter=>("Chimneys and roof clutter",on(g.materials.clutter)),
        Row::CanopyLeaves=>("Leaves on tree crowns",on(g.materials.canopy)),
        Row::LightBeams=>("Light beams and glints",on(g.materials.lights)),
        Row::CarProbe=>("Cars mirror the street",if g.probe==Some(true){"On"}else if g.probe==Some(false){"Off"}else{"Custom (kept)"}),
        Row::PeopleShadows=>("People’s shadows",if g.people_simple==Some(true){"Simple"}else if g.people_simple==Some(false){"Their own shape"}else{"Custom (kept)"}),
        Row::Antialiasing=>("Smooth edges (MSAA)",match g.samples{Some(0)=>"Off",Some(4)=>"4×",_=>"Custom (kept)"}),
        Row::TextureResolution=>("Texture resolution",match g.textures_requested_half{Some(true)=>"Half",Some(false)=>"Full",None=>"Custom (kept)"}),
        Row::Sharpness => ("Render resolution", match g.sharpness {
            Some(1) => "50%", Some(2) => "67%", Some(3) => "75%", Some(4) => "85%", Some(5) => "100%", _ => "Auto",
        }),
        Row::TextureFiltering=>("Texture filtering",match g.filtering{Some(0)=>"Off",Some(1)=>"Half",Some(2)=>"As made",Some(3)=>"Double",Some(4)=>"Most (16×)",_=>"Custom (kept)"}),
        Row::SunSize=>("Sun shadows",SUN_SIZES.iter().position(|n|*n==g.shadows.sun_size).map_or("Custom",|i|SUN_NAMES[i])),
        Row::ShadowEdges=>("Shadow edges",EDGES.get(usize::from(g.shadows.edges)).copied().unwrap_or("Custom")),
        Row::SunUpdates=>("Sun shadow updates",if g.shadows.every_frame{"Every frame (demanding)"}else{"About 40 times a second"}),
        Row::LampSize=>("Lamp shadow detail",if g.shadows.lamp_size==1024{"Normal (1024)"}else{"Sharp (2048)"}),
        Row::LampLevel=>("Shadows in lamplight",["None","Soft under cars","Cars","Cars, people, trams and posts"][usize::from(g.shadows.lamp_level.min(3))]),
        Row::Minimap => ("Minimap", on(s.minimap)),
        Row::Tunnels=>("Tunnels seen from above",match s.tunnel_view{sop_core::source_cutaway::Mode::Normal=>"Usual view",sop_core::source_cutaway::Mode::Wide=>"Wider view",sop_core::source_cutaway::Mode::Full=>"Whole tunnel"}),
        Row::Statistics => ("Anonymous statistics",on(statistics.unwrap_or(false))),
        Row::TouchDrive => ("Driving", if touch == Some(true) { "Stick only" } else { "Stick and pedals" }),
        Row::CrashSlowMo => ("Slow motion in crashes", on(s.crash_slow_mo)),
        Row::Glow => ("Glow round bright lights", on(g.glow)),
        Row::Ambient => (
            "Shade in corners and under cars",
            AMBIENT[usize::from(g.ambient.min(3))],
        ),
        Row::WetStreets => (
            "Wet streets",
            match g.reflections {
                Reflections::None => "No reflections",
                Reflections::Lights => "Lights reflect",
                Reflections::Mirror => "Full mirror (demanding)",
            },
        ),
        Row::Water => (
            "Water",
            if g.water {
                "Waves and reflections"
            } else {
                "Plain"
            },
        ),
        Row::MotionBlur => ("Motion blur when driving", on(s.motion_blur)),
    }
}
/// Only the game itself streams its city. It can also hold a level until the
/// scene is ready for it, so a busy moment never blocks the picker there.
fn levels_offered(s:Snapshot)->bool{s.supports.manual_quality||s.graphics.streaming_memory.is_some()}
/// Whether `Panel::input` can produce an edit or action for this row now.
fn editable(row: Row, s: Snapshot) -> bool {
    if s.graphics.reload && !matches!(row, Row::Overview | Row::Back | Row::CameraView | Row::FirstPerson |
        Row::Minimap | Row::Tunnels | Row::CrashSlowMo | Row::TouchDrive | Row::Statistics) { return false; }
    if s.graphics.ground_preparing && matches!(row,Row::Glow|Row::Ambient|Row::WetStreets|Row::Water|Row::MotionBlur|Row::MaterialLook|Row::CloseRelief|Row::StreetDetail|Row::Above|Row::GroundFine|Row::StreetDistance|Row::RoofDetail|Row::RoofClutter|Row::CanopyLeaves|Row::LightBeams|Row::TextureFiltering|Row::SunSize|Row::ShadowEdges|Row::SunUpdates|Row::LampSize|Row::LampLevel){return false;}
    match row {
        Row::Neural | Row::NrModel | Row::NrProfile | Row::NrIntensity | Row::NrStructure | Row::NrTone | Row::NrSkin | Row::NrReset => true,
        Row::Overview => true,
        Row::Fullscreen => s.graphics.fullscreen.is_some() && !s.graphics.ground_preparing,
        Row::SavePreset | Row::LoadPreset => !s.graphics.ground_preparing && s.graphics.applying.is_none()
            && levels_offered(s) && (row == Row::SavePreset || s.graphics.has_preset),
        Row::KeepLevel=>true,
        Row::GraphicsMode | Row::Classic | Row::Enhanced => s.graphics.applying.is_none(),
        Row::SwitchAuto=>s.supports.automatic_quality&&!s.graphics.ground_preparing,
        Row::PopulationControls|Row::Back|Row::Graphics|Row::RoofControls|Row::Effects|Row::ImageQuality|Row::ShadowControls|Row::Surfaces=>true,
        Row::Level(_)=>levels_offered(s)&&s.graphics.applying.is_none(),
        Row::Apply=>levels_offered(s),
        Row::CrowdDensity=>s.supports.crowd_density&&!s.graphics.population.crowd_fixed&&!s.graphics.ground_preparing,
        Row::TrafficDensity=>s.supports.traffic_density&&!s.graphics.ground_preparing,
        Row::CameraView => s.view_available,
        Row::FirstPerson => s.supports.first_person,
        Row::Minimap => s.supports.minimap,
        Row::Tunnels=>s.supports.tunnels,
        Row::Glow => s.supports.glow,
        Row::Ambient => s.supports.ambient,
        Row::WetStreets => s.supports.reflections,
        Row::MotionBlur => s.supports.motion_blur,
        Row::Water=>s.supports.water,
        Row::StreetModels=>s.graphics.street_models.is_some()&&s.supports.manual_quality&&!s.graphics.ground_preparing,
        Row::Levels|Row::Quality=>levels_offered(s),
        Row::StreamingMemory=>s.graphics.choice==Choice::Custom&&s.graphics.streaming_memory.is_some()&&!s.graphics.ground_preparing,
        Row::CloseRelief=>s.supports.materials,
        Row::StreetDetail=>s.supports.street_detail,
        Row::Above=>s.supports.materials,
        Row::StreetDistance=>s.graphics.street_distance_ready&&s.graphics.street_distance.is_some()&&!s.graphics.ground_preparing,
        Row::GroundFine=>s.supports.materials&&!s.graphics.ground_preparing,
        Row::MaterialLook=>s.graphics.look_ready,
        Row::CarProbe=>s.supports.probe&&(!s.graphics.ground_preparing||s.graphics.probe_preparing),
        Row::PeopleShadows=>s.supports.people_shadows&&!s.graphics.ground_preparing,
        Row::Antialiasing=>s.supports.antialiasing&&!s.graphics.ground_preparing,
        Row::TextureResolution=>s.supports.textures&&!s.graphics.ground_preparing,
        Row::Sharpness=>s.supports.sharpness&&!s.graphics.sharpness_fixed&&!s.graphics.ground_preparing,
        Row::TextureFiltering=>s.supports.filtering&&!s.graphics.ground_preparing,
        Row::LightBeams=>s.supports.light_fx&&!s.graphics.ground_preparing,
        Row::CanopyLeaves=>s.supports.canopy&&!s.graphics.ground_preparing,
        Row::RoofDetail|Row::RoofClutter=>s.supports.roof_quality&&!s.graphics.ground_preparing,
        Row::LampLevel=>s.supports.shadows&&!s.graphics.shadows.lamp_fixed,
        Row::SunSize|Row::ShadowEdges|Row::SunUpdates|Row::LampSize=>s.supports.shadows,
        Row::TouchDrive | Row::Statistics => true,
        Row::CrashSlowMo => s.supports.crash_camera,
    }
}
/// One sentence about the focused row: why it is off, else what it does.
fn message(selected: Row, s: Snapshot) -> &'static str {
    let g = s.graphics;
    let waiting = "You can change this once the city around you has loaded.";
    let fixed = "A launch option sets this for the current run.";
    let absent = "This isn't available here yet.";
    if g.refused == Some(selected) { return REFUSED; }
    if g.ground_preparing && !editable(selected, s) {
        return "Preparing the last change. The picture stays as it was until it is ready.";
    }
    match selected {
        Row::Overview => "Choose quality, resolution and advanced settings.",
        Row::Fullscreen => "Use the whole screen. Render resolution only changes the 3D view.",
        Row::SavePreset => "Save current quality settings in one slot. Display settings stay separate.",
        Row::LoadPreset if !g.has_preset => "Save a preset first.",
        Row::LoadPreset if g.refused == Some(Row::Quality) => REFUSED,
        Row::LoadPreset if g.applying.is_some() => "Applying",
        Row::LoadPreset => "Restore saved quality settings. Mode and resolution stay as they are.",
        Row::GraphicsMode | Row::Classic | Row::Enhanced => "Choose Classic or Enhanced for the next launch.",
        Row::CrowdDensity if g.population.crowd_fixed => fixed,
        Row::LampLevel if g.shadows.lamp_fixed => fixed,
        Row::Sharpness if g.sharpness_fixed => fixed,
        Row::Glow if g.glow_fixed => fixed,
        Row::Ambient if g.ambient_fixed => fixed,
        Row::CameraView if !s.view_available => "The view can't change right now.",
        Row::StreamingMemory if g.streaming_memory.is_none() => absent,
        Row::StreamingMemory if g.choice != Choice::Custom => "Change an advanced quality setting first to use Custom.",
        Row::Tunnels | Row::Minimap | Row::MotionBlur | Row::CrashSlowMo | Row::FirstPerson | Row::Levels
            | Row::Water | Row::StreetDetail if !editable(selected, s) => absent,
        row if !editable(row, s) => waiting,
        Row::Levels => "How much detail the game draws. Higher levels need a faster graphics card.",
        Row::Graphics => "Edit individual settings. Manual quality changes use Custom.",
        Row::CameraView => "From above, over the shoulder or through your own eyes.",
        Row::FirstPerson => "Field of view, look sensitivity and how much the camera moves when you walk.",
        Row::Minimap => "The small map in the corner of the street view.",
        Row::Tunnels => "How much of a tunnel opens up when you look from above.",
        Row::CrashSlowMo => "Hard crashes play in slow motion for a moment.",
        Row::TouchDrive => "Stick only: pull back to brake, let go to coast.",
        Row::Statistics => "Sends totals about play and performance, without your place on the map.",
        Row::KeepLevel | Row::SwitchAuto => "Auto lowers the graphics when the game slows down.",
        Row::Neural => "Adjust neural rendering before the HUD.",
        Row::NrModel => "Changing models may briefly pause rendering.",
        Row::NrProfile => "Choose a profile or adjust the values below.",
        Row::NrIntensity => "Overall strength of neural rendering.",
        Row::NrStructure => "Adjust fine surface texture.",
        Row::NrTone => "Adjust local light and contrast.",
        Row::NrSkin => "Strength of skin detail on faces.",
        Row::NrReset => "Set all four strengths to 100%.",
        Row::ImageQuality => "Smooth edges, textures and memory.",
        Row::ShadowControls => "Shadows from the sun and street lamps, and reflections on cars.",
        Row::Surfaces => "Weathering, relief, grass and how far streets are drawn.",
        Row::RoofControls => "Detail on roofs, tree crowns and light beams.",
        Row::PopulationControls => "How many people and cars share the city with you.",
        Row::Effects => "Glow, corner shading, wet streets, water and motion blur.",
        Row::Antialiasing => "Smooths jagged edges of buildings, cars and wires.",
        Row::Sharpness => "Scale the 3D view only. Auto follows quality. The pixel count shows the actual render size.",
        Row::TextureFiltering => "Keeps paving and walls sharp when you see them at an angle.",
        Row::TextureResolution => "Half saves graphics memory. It changes the next time the game starts.",
        Row::StreamingMemory => "City cache target for RAM and graphics memory separately. Required work can exceed it.",
        Row::SunSize => "How finely the sun's shadows are drawn.",
        Row::ShadowEdges => "Crisp or soft outlines of shadows.",
        Row::SunUpdates => "How often moving shadows are redrawn.",
        Row::LampLevel => "What casts a shadow under street lamps at night.",
        Row::LampSize => "How finely lamp shadows are drawn.",
        Row::PeopleShadows => "Simple shadows are used only from above. Street views always show the full shape.",
        Row::CarProbe => "Paint and windows reflect the real street. This is slow on older cards.",
        Row::MaterialLook => "Dirt, fallen leaves and worn surfaces.",
        Row::CloseRelief => "Paving and walls get real depth close to you.",
        Row::StreetDetail => "Leaves and blades of grass close to you.",
        Row::Above => "Draws detailed street objects also from above when you zoom in.",
        Row::GroundFine => "How closely the ground follows hills and slopes.",
        Row::StreetDistance => "How far you see along the street.",
        Row::StreetModels => "How far away buildings and street objects keep their full detail.",
        Row::RoofDetail => "Tiles, dormers and gutters on nearby roofs.",
        Row::RoofClutter => "Chimneys, aerials and other things on roofs.",
        Row::CanopyLeaves => "Single leaves on tree crowns.",
        Row::LightBeams => "Beams from headlights and glints on wet surfaces.",
        Row::CrowdDensity if g.population.restart_needed() => "More people need a restart.",
        Row::CrowdDensity => "How many people walk the streets. Other takes a number from 0 to 10.",
        Row::TrafficDensity => "How many cars drive around. Other takes a number from 0 to 10.",
        Row::Glow => "Bright lamps and signs glow at night.",
        Row::Ambient => "Soft shade where walls meet and under cars.",
        Row::WetStreets if g.reflections != Reflections::None && !g.wet => "What wet streets reflect. You will see it when it rains.",
        Row::WetStreets => "What wet streets reflect.",
        Row::Water => "Waves and reflections on the river, or a plain surface.",
        Row::MotionBlur if !g.post_on => "Shows only with glow or corner shading on.",
        Row::MotionBlur => "Blurs the edges of the picture at speed.",
        Row::Level(_) | Row::Apply | Row::Quality | Row::Back => "",
    }
}
/// Source cs.ts strings for Source labels; native status/hints beside them.
/// A Source label cs.ts leaves untranslated stays English, as Source shows it.
pub fn text(lang: Lang, en: &'static str) -> &'static str {
    if lang == Lang::En {
        return en;
    }
    match en {
        "Adjust neural rendering before the HUD." => "Úprava obrazu před vykreslením rozhraní.",
        "Changing models may briefly pause rendering." => "Změna modelu může na chvíli zastavit obraz.",
        "Profile" => "Profil",
        "Choose a profile or adjust the values below." => "Vyber profil nebo uprav hodnoty níže.",
        "Intensity" => "Intenzita",
        "Overall strength of neural rendering." => "Celková síla efektu.",
        "Surface detail" => "Detaily povrchů",
        "Adjust fine surface texture." => "Upraví jemné detaily povrchů.",
        "Local tone" => "Lokální tónování",
        "Adjust local light and contrast." => "Upraví místní jas a kontrast.",
        "Skin detail" => "Detaily tváří",
        "Strength of skin detail on faces." => "Síla úprav detailů pokožky na tvářích.",
        "Reset strengths" => "Obnovit hodnoty",
        "Set all four strengths to 100%." => "Nastaví všechny čtyři hodnoty na 100 %.",
        "Subtle" => "Jemný",
        "Natural" => "Přirozený",
        "Realistic" => "Realistický",
        "Maximum" => "Maximální",
        "Keep these settings"=>"Nechat nastavení",
        "Switch to Auto"=>"Přepnout na Auto",
        "Streaming memory" => "Paměť pro načítání okolí",
        "Auto" => "Automaticky",
        // Source settings.ts labels, exactly as cs.ts translates them.
        "People in the streets"=>"Lidé v ulicích",
        "Moving cars"=>"Jedoucí auta",
        "A quarter"=>"Čtvrtina",
        "Three quarters"=>"Tři čtvrtiny",
        "As usual"=>"Jako obvykle",
        "1.5× (demanding)"=>"1,5× (náročné)",
        "Double (demanding)"=>"Dvojnásobek (náročné)",
        "Anonymous statistics"=>"Anonymní statistiky",
        "Other…"=>"Jiné…",
        "Times the usual"=>"Krát obvyklý počet",
        "People’s shadows"=>"Stíny lidí",
        "Their own shape"=>"Podle postavy",
        "Simple"=>"Jednoduché",
        "Camera view" => "Pohled kamery",
        "From above" => "Shora",
        "First person" => "Z první osoby",
        "Third person" => "Z třetí osoby",
        "Motion blur when driving" => "Rozmazání pohybem při jízdě",
        "Minimap" => "Minimapa",
        "Usual view"=>"Běžný pohled",
        "Wider view"=>"Širší pohled",
        "Whole tunnel"=>"Celý tunel",
        "On" => "Zapnuto",
        "Off" => "Vypnuto",
        "Driving" => "Řízení",
        "Stick only" => "Jen páka",
        "Stick and pedals" => "Páka a pedály",
        "Quality preset"=>"Předvolba kvality",
        "Graphics mode"=>"Režim grafiky",
        "Advanced settings" => "Pokročilé nastavení",
        "Render resolution" => "Rozlišení 3D scény",
        "Fullscreen" => "Celá obrazovka",
        "Save preset" => "Uložit předvolbu",
        "Load preset" => "Načíst předvolbu",
        "Replace saved" => "Přepsat uloženou",
        "Empty" => "Prázdné",
        "Save your game first. Reload the page after applying quality settings." => "Nejdřív uložte hru. Změnu kvality dokončíte obnovením stránky.",
        "Save a preset first." => "Nejdřív uložte předvolbu.",
        "Saved. Reload the page to apply this preset." => "Uloženo. Předvolbu použijete obnovením stránky.",
        "Choose quality, resolution and advanced settings." => "Nastavte kvalitu, rozlišení a jednotlivé efekty.",
        "Use the whole screen. Render resolution only changes the 3D view." => "Použít celou obrazovku. Rozlišení mění jen 3D scénu.",
        "Save current quality settings in one slot. Display settings stay separate." => "Uloží aktuální kvalitu do jedné předvolby. Nastavení obrazovky zůstane zvlášť.",
        "Restore saved quality settings. Mode and resolution stay as they are." => "Obnoví uloženou kvalitu. Režim a rozlišení se nezmění.",
        "Scale the 3D view only. Auto follows quality. The pixel count shows the actual render size." => "Mění jen 3D scénu. Auto se řídí kvalitou. Rozměry udávají skutečné rozlišení.",
        "Classic"=>"Klasický",
        "Enhanced"=>"Vylepšený",
        "Enhanced (experimental)"=>"Vylepšený (experimentální)",
        "Next launch"=>"Po restartu",
        "Choose Classic or Enhanced for the next launch."=>"Vyberte režim grafiky pro příští spuštění.",
        "Apply saves this mode. Restart the game to use it."=>"Tlačítkem Použít režim uložíte. Změna se projeví po restartu hry.",
        "Mode saved. Restart the game to switch graphics."=>"Režim uložen. Změna se projeví po restartu hry.",
        "Enhanced adds indirect light, reflections and shop shadows. Detail follows the graphics level."=>"Vylepšený režim přidává nepřímé světlo, odrazy a stíny výloh podle úrovně grafiky.",
        "Roofs, trees and lights"=>"Střechy, stromy a světla",
        "Leaves on tree crowns"=>"Listí v korunách stromů",
        "Light beams and glints"=>"Kužely světla a odlesky",
        "Full"=>"Plné",
        "Cars mirror the street"=>"Auta zrcadlí ulici",
        "Smooth edges (MSAA)"=>"Vyhlazování hran (MSAA)",
        "Sharpness"=>"Ostrost",
        "Up to 0.75×"=>"Nejvýš 0,75×",
        "Up to 1×"=>"Nejvýš 1×",
        "Up to 1.5×"=>"Nejvýš 1,5×",
        "Up to 2×"=>"Nejvýš 2×",
        "Up to 3× (demanding)"=>"Nejvýš 3× (náročné)",
        "Texture filtering"=>"Filtrování textur",
        "Half"=>"Polovina",
        "As made"=>"Jak byly vytvořeny",
        "Double"=>"Dvojnásobné",
        "Most (16×)"=>"Nejvíc (16×)",
        "Custom (kept)"=>"Vlastní (ponecháno)",
        "Detailed roofs"=>"Podrobné střechy",
        "Chimneys and roof clutter"=>"Komíny a věci na střechách",
        // 'Auto ({tier})' with t(cap(tier)).toLowerCase().
        "Auto (ultra)" => "Auto (nejvyšší)",
        "Auto (high)" => "Auto (vysoká)",
        "Auto (medium)" => "Auto (střední)",
        "Auto (low)" => "Auto (nízká)",
        "Auto (lowest)" => "Auto (nejnižší)",
        "Detailed models up close" => "Podrobné modely zblízka",
        "Furthest (demanding)" => "Nejdál (náročné)",
        "Ultra" => "Nejvyšší",
        "High" => "Vysoká",
        "Medium" => "Střední",
        "Low" => "Nízká",
        "Lowest" => "Nejnižší",
        "Custom" => "Vlastní",
        "Glow round bright lights" => "Záře kolem jasných světel",
        "Wet streets" => "Mokré ulice",
        "No reflections" => "Bez odlesků",
        "Lights reflect" => "Odlesky světel",
        "Full mirror (demanding)" => "Plné zrcadlení (náročné)",
        "Water" => "Voda",
        "Waves and reflections" => "Vlny a odlesky",
        "Plain" => "Jednoduchá",
        "Sun shadows" => "Stíny od slunce",
        "Very coarse (512)" => "Velmi hrubé (512)",
        "Coarse (1024)" => "Hrubé (1024)",
        "Normal (2048)" => "Běžné (2048)",
        "Sharp (4096)" => "Ostré (4096)",
        "Sharpest (8192, demanding)" => "Nejostřejší (8192, náročné)",
        "Shadow edges" => "Okraje stínů",
        "Crisp" => "Ostré",
        "Soft" => "Měkké",
        "Softer further off" => "Měkčí v dálce",
        "Sun shadow updates" => "Překreslování stínů od slunce",
        "About 40 times a second" => "Asi 40krát za sekundu",
        "Every frame (demanding)" => "Každý snímek (náročné)",
        "Shadows in lamplight" => "Stíny ve světle lamp",
        "None" => "Žádné",
        "Soft under cars" => "Měkké pod auty",
        "Cars" => "Auta",
        "Cars, people, trams and posts" => "Auta, lidé, tramvaje a sloupy",
        "Lamp shadow detail" => "Detail stínů od lamp",
        "Normal (1024)" => "Běžný (1024)",
        "Sharp (2048)" => "Ostrý (2048)",
        // Page titles, states and one sentence per row.
        "First-person view" => "Pohled z první osoby",
        "Tunnels seen from above" => "Tunely při pohledu shora",
        "Slow motion in crashes" => "Zpomalení při nehodě",
        "Graphics options" => "Možnosti grafiky",
        "Shadows and reflections" => "Stíny a odrazy",
        "Streets and surfaces" => "Ulice a povrchy",
        "People and traffic" => "Lidé a provoz",
        "Image quality" => "Kvalita obrazu",
        "Effects and water" => "Efekty a voda",
        "Display" => "Obraz",
        "The game is running slowly" => "Hra běží pomalu",
        "Texture resolution" => "Rozlišení textur",
        "Shade in corners and under cars" => "Stín v rozích a pod auty",
        "Light" => "Slabý",
        "Strong" => "Silný",
        "Apply" => "Použít",
        "Applying" => "Připravuji",
        "Selected" => "Vybráno",
        "In use" => "Používá se",
        "There is room now for" => "Teď je místo pro",
        "Type a number from 0 to 10." => "Napište číslo od 0 do 10.",
        "UP DOWN Select - LEFT RIGHT Change - ESC Back" => "NAHORU DOLŮ Výběr - VLEVO VPRAVO Změna - ESC Zpět",
        "UP DOWN Select - ENTER Choose - ESC Back" => "NAHORU DOLŮ Výběr - ENTER Potvrdit - ESC Zpět",
        "LEFT RIGHT Change - ENTER Apply - ESC Back" => "VLEVO VPRAVO Změna - ENTER Použít - ESC Zpět",
        "UP DOWN Change - ENTER Apply - ESC Cancel" => "NAHORU DOLŮ Změna - ENTER Použít - ESC Zrušit",
        "ESC Cancel" => "ESC Zrušit",
        "UP DOWN Select - ESC Back" => "NAHORU DOLŮ Výběr - ESC Zpět",
        "This couldn't be changed. The previous setting stays." => "Změna se nepodařila. Platí předchozí nastavení.",
        "Settings save automatically" => "Nastavení se ukládá automaticky",
        "Changes saved" => "Změny uloženy",
        "Changes last until you quit" => "Změny platí do ukončení hry",
        "Settings could not be saved" => "Nastavení se nepodařilo uložit",
        "Follows your frame rate and moves between levels by itself." => "Sleduje plynulost hry a úroveň mění sama.",
        "The sharpest shadows, cars that mirror the street and the longest view. Needs a fast graphics card." => "Nejostřejší stíny, auta zrcadlí ulici a nejdelší dohled. Potřebuje rychlou grafickou kartu.",
        "Full detail with sharp edges, full crowds and glowing lights. Best for most gaming PCs." => "Plné detaily, hladké hrany, plné ulice a zářící světla. Vhodná pro většinu herních počítačů.",
        "Full streets with slightly fewer people. Rougher edges and no glow round lights." => "Plné ulice s o něco méně lidmi. Hrubší hrany a světla bez záře.",
        "Simpler surfaces, fewer people and cars, and a shorter view." => "Jednodušší povrchy, méně lidí a aut a kratší dohled.",
        "A softer picture with quiet streets and basic detail. For slow or older computers." => "Měkčí obraz, klidné ulice a základní detaily. Pro pomalé a starší počítače.",
        "Your own mix from Graphics options." => "Vaše vlastní volby z Možností grafiky.",
        "Press Enter to rebuild the streets with this value. Moving away keeps the old one." => "Enter přestaví ulice s touto hodnotou. Když přejdete jinam, zůstane původní.",
        "Preparing the new level. The picture stays still until it is ready." => "Připravuji novou úroveň. Obraz se zatím nehýbe.",
        "The scene is still loading. The new level starts as soon as it can." => "Scéna se ještě načítá. Nová úroveň začne, jakmile to půjde.",
        "Pick a level first. The game then prepares it once." => "Nejdřív vyberte úroveň. Hra ji pak připraví najednou.",
        "You can change this once the city around you has loaded." => "Půjde změnit, až se načte město kolem vás.",
        "A launch option sets this for the current run." => "Pro toto spuštění to určuje parametr hry.",
        "This isn't available here yet." => "Tady to zatím není dostupné.",
        "Preparing the last change. The picture stays as it was until it is ready." => "Připravuji poslední změnu. Obraz zatím zůstává původní.",
        "The view can't change right now." => "Pohled teď nejde změnit.",
        "Change an advanced quality setting first to use Custom." => "Limit paměti jde nastavit na úrovni Vlastní.",
        "How much detail the game draws. Higher levels need a faster graphics card." => "Kolik detailů hra kreslí. Vyšší úrovně potřebují rychlejší grafickou kartu.",
        "Edit individual settings. Manual quality changes use Custom." => "Stíny, ulice, lidé a efekty jednotlivě. Každá změna přepne úroveň na Vlastní.",
        "From above, over the shoulder or through your own eyes." => "Shora, přes rameno nebo vlastníma očima.",
        "Field of view, look sensitivity and how much the camera moves when you walk." => "Zorné pole, citlivost rozhlížení a pohyb kamery při chůzi.",
        "The small map in the corner of the street view." => "Malá mapa v rohu obrazovky.",
        "How much of a tunnel opens up when you look from above." => "Jak velká část tunelu se otevře při pohledu shora.",
        "Hard crashes play in slow motion for a moment." => "Tvrdé nárazy se na chvíli zpomalí.",
        "Stick only: pull back to brake, let go to coast." => "Jen páka: tahem zpět brzdíte, po puštění auto dojíždí.",
        "Sends totals about play and performance, without your place on the map." => "Odesílá souhrny o hře a výkonu, bez vaší polohy na mapě.",
        "Auto lowers the graphics when the game slows down." => "Automatická úroveň sníží grafiku, když se hra zpomalí.",
        "Smooth edges, textures and memory." => "Hladké hrany, textury a paměť.",
        "Shadows from the sun and street lamps, and reflections on cars." => "Stíny od slunce a lamp a odrazy na autech.",
        "Weathering, relief, grass and how far streets are drawn." => "Zvětrání, hloubka povrchů, tráva a dohled v ulicích.",
        "Detail on roofs, tree crowns and light beams." => "Detaily střech, korun stromů a kuželů světla.",
        "How many people and cars share the city with you." => "Kolik lidí a aut potkáte ve městě.",
        "Glow, corner shading, wet streets, water and motion blur." => "Záře, stín v rozích, mokré ulice, voda a rozmazání pohybem.",
        "Smooths jagged edges of buildings, cars and wires." => "Vyhladí zubaté hrany domů, aut a drátů.",
        "How many pixels are drawn for each pixel of your screen. High values are slow." => "Kolik bodů se kreslí na každý bod obrazovky. Vysoké hodnoty jsou pomalé.",
        "Keeps paving and walls sharp when you see them at an angle." => "Dlažba a zdi zůstanou ostré i při šikmém pohledu.",
        "Half saves graphics memory. It changes the next time the game starts." => "Poloviční šetří grafickou paměť. Změna platí od příštího spuštění hry.",
        "City cache target for RAM and graphics memory separately. Required work can exceed it." => "Cíl pro načítání okolí platí zvlášť pro RAM a grafickou paměť. Nutné úlohy ho mohou překročit.",
        "How finely the sun's shadows are drawn." => "Jak jemně se kreslí stíny od slunce.",
        "Crisp or soft outlines of shadows." => "Ostré nebo měkké okraje stínů.",
        "How often moving shadows are redrawn." => "Jak často se překreslují pohyblivé stíny.",
        "What casts a shadow under street lamps at night." => "Co v noci vrhá stín pod lampami.",
        "How finely lamp shadows are drawn." => "Jak jemně se kreslí stíny od lamp.",
        "Simple shadows are used only from above. Street views always show the full shape." => "Jednoduché stíny platí jen při pohledu shora. V ulici má stín vždy celý tvar.",
        "Paint and windows reflect the real street. This is slow on older cards." => "Lak a okna odrážejí skutečnou ulici. Na starších kartách je to pomalé.",
        "Dirt, fallen leaves and worn surfaces." => "Špína, spadané listí a opotřebené povrchy.",
        "Paving and walls get real depth close to you." => "Dlažba a zdi mají zblízka skutečnou hloubku.",
        "Leaves and blades of grass close to you." => "Listy a stébla trávy ve vaší blízkosti.",
        "Draws detailed street objects also from above when you zoom in." => "Podrobné předměty v ulicích uvidíte po přiblížení i shora.",
        "How closely the ground follows hills and slopes." => "Jak přesně terén sleduje kopce a svahy.",
        "How far you see along the street." => "Jak daleko vidíte ulicí.",
        "How far away buildings and street objects keep their full detail." => "Do jaké dálky mají domy a předměty plné detaily.",
        "Tiles, dormers and gutters on nearby roofs." => "Tašky, vikýře a okapy na blízkých střechách.",
        "Chimneys, aerials and other things on roofs." => "Komíny, antény a další věci na střechách.",
        "Single leaves on tree crowns." => "Jednotlivé listy v korunách stromů.",
        "Beams from headlights and glints on wet surfaces." => "Kužely světlometů a odlesky na mokrém povrchu.",
        "More people need a restart." => "Více lidí vyžaduje nové spuštění hry.",
        "How many people walk the streets. Other takes a number from 0 to 10." => "Kolik lidí chodí po ulicích. Jiné přijme číslo od 0 do 10.",
        "How many cars drive around. Other takes a number from 0 to 10." => "Kolik aut jezdí kolem. Jiné přijme číslo od 0 do 10.",
        "Bright lamps and signs glow at night." => "Jasné lampy a nápisy v noci září.",
        "Soft shade where walls meet and under cars." => "Jemný stín v koutech a pod auty.",
        "What wet streets reflect. You will see it when it rains." => "Co se odráží v mokrých ulicích. Uvidíte to, až bude pršet.",
        "What wet streets reflect." => "Co se odráží v mokrých ulicích.",
        "Waves and reflections on the river, or a plain surface." => "Vlny a odlesky na řece, nebo jednoduchá hladina.",
        "Shows only with glow or corner shading on." => "Je vidět jen se zapnutou září nebo stínem v rozích.",
        "Blurs the edges of the picture at speed." => "Při rychlé jízdě rozmaže okraje obrazu.",
        "SETTINGS - GAME PAUSED" => "Nastavení - hra pozastavena",
        "Relief up close"=>"Hloubka zblízka",
        "View distance from the street"=>"Dohled z ulice",
        "700 m (demanding)"=>"700 m (náročné)",
        "1000 m (demanding)"=>"1000 m (náročné)",
        "Ground spacing"=>"Rozestup bodů terénu",
        "Coarse (4 m)"=>"Hrubá (4 m)",
        "Normal (2 m)"=>"Běžná (2 m)",
        "Fine (1 m, demanding)"=>"Jemná (1 m, náročné)",
        "Grime, leaves and weathering"=>"Špína, listí a zvětrání",
        "Street models from above"=>"Modely z ulice i shora",
        "When zoomed in (demanding)"=>"Při přiblížení (náročné)",
        "Hedges and grass up close"=>"Živé ploty a tráva zblízka",
        "Back"=>"Zpět",
        _ => en,
    }
}

#[cfg(test)]
#[path = "settings/tests.rs"]
mod tests;
