//! Shared view-model for the Source Settings rows a Rust host actually applies.
//! It holds no storage, clock, camera, renderer or gameplay authority: the host
//! reports the current values and what it can apply, then applies returned
//! edits through the canonical owners and preference store. Labels are the
//! Source settings.ts/cs.ts strings; native-only status and keyboard hints are
//! listed beside them. A Source row a host cannot apply stays visible with its
//! stored value and an explicit gate, never an editable control without effect.
//!
//! Pages: the main one (Source Controls rows, Minimap and the gates) and
//! Graphics, Source's Display-tab graphics rows (Graphics, Custom's glow and
//! AO, Wet streets, Water, Motion blur when driving), opened from its row.
//! Its Graphics row opens admitted Source shadow/surface chips. A host with the
//! complete manual transaction also exposes levels on Left; Auto remains separate.
use crate::persistence::graphics::{Choice, REFLECTIONS, Reflections, Tier, GROUND_FINE_CHIPS, VIEW_DISTANCE_CHIPS};
use crate::persistence::preferences::{Lang, SourceView};
use std::fmt::Write;
mod population;
pub use population::Population;
use population::{FactorEntry,factor_label};
pub const POPULATION_CPU_BYTES:usize=population::CPU_BYTES;

pub const ROWS: usize = FIRST_ROW + ITEMS as usize + 3;
/// Widest page line (Graphics): 3 + GRAPHICS_LABEL + 1 + "Plné zrcadlení (náročné)".
pub const WIDTH: usize = 64;
/// Widest main-page line.
pub const MAIN_WIDTH: usize = 48;
// Every data row has its own slot; the note and two hints follow the largest
// page. In particular RoofBack must never share storage with the row note.
const ITEMS: u8 = 9;
const FIRST_ROW: usize = 3;
const MESSAGE_ROW: usize = FIRST_ROW + ITEMS as usize;
/// Widest main label: Czech "Rozmazání pohybem při jízdě" (27).
const LABEL: usize = 28;
/// Widest Graphics label: "AO (shade in corners and under cars)" (36; Source
/// cs.ts has no Czech for it).
const GRAPHICS_LABEL: usize = 36;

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
    Graphics,
    Shadows,
    Materials,
    Roofs,
    Population,
    Quality,
    SlowOffer,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize)]
pub enum Row {
    KeepLevel,
    SwitchAuto,
    // Main page.
    CameraView,
    FirstPerson,
    /// Opens the Graphics page; shows the Source graphics choice.
    Graphics,
    Minimap,
    Tunnels,
    CarHandling,
    CrashSlowMo,
    TouchDrive,
    Statistics,
    // Graphics page, Source Display order.
    /// Source 'Graphics' (Auto/Ultra/.../Custom).
    Quality,
    Levels, Surfaces, ManualQuality, StreamingMemory, StreetModels, QualityBack,
    /// Custom 'Glow round bright lights'.
    Glow,
    /// Custom 'AO (shade in corners and under cars)'.
    Ambient,
    WetStreets,
    Water,
    MotionBlur,
    SunSize, ShadowEdges, SunUpdates, LampSize, LampLevel, PeopleShadows, CarProbe, ShadowBack,
    MaterialLook,CloseRelief,StreetDetail,Above,GroundFine,StreetDistance,MaterialBack,RoofControls,RoofDetail,RoofClutter,CanopyLeaves,LightBeams,TextureFiltering,Sharpness,TextureResolution,Antialiasing,RoofBack,PopulationControls,CrowdDensity,TrafficDensity,PopulationBack,
}
pub const ORDER: [Row; 7] = [
    Row::CameraView,
    Row::FirstPerson,
    Row::Graphics,
    Row::Minimap,
    Row::Tunnels,
    Row::CarHandling,
    Row::CrashSlowMo,
];
const TOUCH_ORDER: [Row; 8] = {
    let mut rows = [Row::TouchDrive; 8];
    let mut i = 0;
    while i < ORDER.len() { rows[i] = ORDER[i]; i += 1; }
    rows
};
const STATS_ORDER:[Row;8]={
    let mut rows=TOUCH_ORDER;
    rows[7]=Row::Statistics;
    rows
};
const TOUCH_STATS_ORDER:[Row;9]={
    let mut rows=[Row::Statistics;9];
    let mut i=0;
    while i<TOUCH_ORDER.len(){rows[i]=TOUCH_ORDER[i];i+=1;}
    rows
};
pub const GRAPHICS_ORDER: [Row; 9] = [
    Row::Quality,
    Row::Glow,
    Row::Ambient,
    Row::WetStreets,
    Row::Water,
    Row::MotionBlur,
    Row::Levels,
    Row::Surfaces,
    Row::Antialiasing,
];
const SHADOW_ORDER:[Row;8]=[Row::SunSize,Row::ShadowEdges,Row::SunUpdates,Row::LampLevel,Row::LampSize,Row::PeopleShadows,Row::CarProbe,Row::ShadowBack];
const MODEL_LABELS:[&str;6]=["Lowest","Low","Medium","High","Ultra","Furthest (demanding)"];
const SUN_SIZES:[u32;5]=[512,1024,2048,4096,8192];
const SUN_NAMES:[&str;5]=["Very coarse (512)","Coarse (1024)","Normal (2048)","Sharp (4096)","Sharpest (8192, demanding)"];
const EDGES:[&str;3]=["Crisp","Soft","Softer further off"];
#[derive(Clone,Copy,Debug,PartialEq,Eq,serde::Serialize)]
pub struct Shadows{pub sun_size:u32,pub edges:u8,pub every_frame:bool,pub lamp_size:u32,pub lamp_level:u8,pub lamp_fixed:bool}
impl Default for Shadows{fn default()->Self{Self{sun_size:2048,edges:0,every_frame:false,lamp_size:2048,lamp_level:2,lamp_fixed:false}}}
const MATERIAL_ORDER:[Row;9]=[Row::MaterialLook,Row::CloseRelief,Row::StreetDetail,Row::GroundFine,Row::RoofControls,Row::StreetDistance,Row::PopulationControls,Row::Above,Row::MaterialBack];
#[cfg(not(target_arch="wasm32"))]
const QUALITY_ORDER:[Row;4]=[Row::ManualQuality,Row::StreamingMemory,Row::StreetModels,Row::QualityBack];
#[cfg(target_arch="wasm32")]
const QUALITY_ORDER:[Row;2]=[Row::ManualQuality,Row::QualityBack];
pub(crate) const AUTO_CHOICES:[Choice;7]=[Choice::Auto,Choice::Ultra,Choice::High,Choice::Medium,Choice::Low,Choice::Lowest,Choice::Custom];
const MANUAL_CHOICES:[Choice;6]=[Choice::Ultra,Choice::High,Choice::Medium,Choice::Low,Choice::Lowest,Choice::Custom];
const POPULATION_ORDER:[Row;3]=[Row::CrowdDensity,Row::TrafficDensity,Row::PopulationBack];
const ROOF_ORDER:[Row;9]=[Row::RoofDetail,Row::RoofClutter,Row::CanopyLeaves,Row::LightBeams,Row::TextureFiltering,Row::Sharpness,Row::TextureResolution,Row::Antialiasing,Row::RoofBack];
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
    /// Source setCustom first reopens the entire saved Custom object. The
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
    Ignored,
    Consumed,
    Edit(Edit),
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
    pub population:Population,
    /// The stored Source choice.
    pub choice: Choice,
    pub shadows:Shadows,
    pub materials:Materials,
    pub applying:Option<Choice>,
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
            ground_preparing:false,
            filtering:Some(2),
            streaming_memory:None,street_distance:None,street_distance_ready:false,street_models:None,
            sharpness:Some(3),sharpness_fixed:false,samples:Some(4),people_simple:Some(false),probe:Some(false),probe_preparing:false,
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
}
pub struct Panel {
    web_differs: bool,
    touch_drive: Option<bool>,
    statistics: Option<bool>,
    factor_entry:Option<FactorEntry>,
    lang: Lang,
    open: bool,
    page: Page,
    selected: u8,
    cache: Option<DisplayKey>,
    lines: [String; ROWS],
    revision: u64,
}
impl Default for Panel {
    fn default() -> Self {
        Self {
            web_differs: false,
            touch_drive: None,
            statistics: None,
            factor_entry:None,
            lang: Lang::En,
            open: false,
            page: Page::Main,
            selected: 0,
            cache: None,
            lines: std::array::from_fn(|_| String::with_capacity(WIDTH * 4)),
            revision: 0,
        }
    }
}
/// Source onOff chip order is On, Off: Left picks On, Right picks Off, Enter
/// flips. Returns the new value only when it differs (no redundant write).
pub(crate) fn on_off(current: bool, step: i8) -> Option<bool> {
    let on = match step {
        0 => !current,
        -1 => true,
        _ => false,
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
        Page::Main => &ORDER,
        Page::Graphics => &GRAPHICS_ORDER,
        Page::Shadows => &SHADOW_ORDER,
        Page::Materials => &MATERIAL_ORDER,
        Page::Roofs => &ROOF_ORDER,
        Page::Population=>&POPULATION_ORDER,
        Page::Quality=>&QUALITY_ORDER,
        Page::SlowOffer=>&[Row::KeepLevel,Row::SwitchAuto],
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
            if statistics {self.selected=8;}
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
    fn order(&self) -> &'static [Row] {
        if self.page==Page::Main && self.statistics.is_some(){
            if self.touch_drive.is_some(){&TOUCH_STATS_ORDER}else{&STATS_ORDER}
        }else if self.page == Page::Main && self.touch_drive.is_some() {
            &TOUCH_ORDER
        } else {
            order(self.page)
        }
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
        self.factor_entry=None;self.selected=item as u8; self.cache=None; true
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
    /// Leave the whole panel; returns whether it was open. The next open
    /// starts on the main page (on the Graphics row if that page was left).
    pub fn close(&mut self) -> bool {
        let was = self.open;
        self.open = false;
        self.factor_entry=None;
        self.leave_graphics();
        self.cache = None;
        was
    }
    /// Escape/B: the Graphics page goes back to the main page; the main page
    /// closes. Returns whether the panel is still open.
    pub fn back(&mut self) -> bool {
        if self.factor_entry.take().is_some(){self.cache=None;return true;}
        if self.open&&self.page==Page::SlowOffer{self.leave_graphics();self.cache=None;return true;}
        if self.open&&self.page==Page::Population{self.page=Page::Materials;self.selected=6;self.cache=None;return true;}
        if self.open&&self.page==Page::Roofs{self.page=Page::Materials;self.selected=4;self.cache=None;return true;}
        if self.open&&matches!(self.page,Page::Shadows|Page::Materials|Page::Quality){self.page=Page::Graphics;self.selected=0;self.cache=None;return true;}
        if self.open && self.page == Page::Graphics {
            self.leave_graphics();
            self.cache = None;
            return true;
        }
        self.close();
        false
    }
    fn leave_graphics(&mut self) {
        if self.page != Page::Main {
            self.page = Page::Main;
            self.selected = ORDER.iter().position(|r| *r == Row::Graphics).unwrap() as u8;
        }
    }
    /// Whole scene replacement discards the menu stack.
    pub fn dismiss(&mut self) {
        self.open = false;
        self.factor_entry=None;
        self.page = Page::Main;
        self.selected = 0;
        self.cache = None;
    }
    pub fn input(&mut self, key: Key, s: Snapshot) -> Action {
        if !self.open {
            return Action::Ignored;
        }
        if self.factor_entry.is_some(){return self.factor_input(key,s);}
        let step: i8 = match key {
            Key::Up | Key::Down => {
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
        if !editable(row, s) {
            return Action::Consumed;
        }
        match row {
            Row::KeepLevel|Row::SwitchAuto=>{
                if step!=0 {return Action::Consumed;}
                self.leave_graphics();
                self.cache=None;
                if row==Row::SwitchAuto{Action::Edit(Edit::ManualQuality(Choice::Auto))}else{Action::Consumed}
            },
            Row::QualityBack=>{self.page=Page::Graphics;self.selected=0;self.cache=None;Action::Consumed},
            Row::ManualQuality=>{
                if g.choice==Choice::Auto&&step==0{return Action::Edit(Edit::ManualQuality(Choice::parse(g.auto_tier.as_str()).expect("Source drawn tier")));}
                let choices:&[Choice]=if s.supports.automatic_quality{&AUTO_CHOICES}else{&MANUAL_CHOICES};
                let at=choices.iter().position(|c|*c==g.choice);
                let next=match at{
                    None=>{let drawn=choices.iter().position(|c|c.tier()==Some(g.auto_tier)).unwrap_or(1);if step==0{Some(drawn)}else{chip(drawn,choices.len(),step)}},
                    Some(at)=>chip(at,choices.len(),step)
                };
                next.map_or(Action::Consumed,|i|Action::Edit(Edit::ManualQuality(choices[i])))
            },
            Row::PopulationControls=>{self.page=Page::Population;self.selected=0;self.cache=None;Action::Consumed},
            Row::PopulationBack=>{self.page=Page::Materials;self.selected=6;self.cache=None;Action::Consumed},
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
            Row::Graphics if step == 0 => {
                self.page = Page::Graphics;
                self.selected = 0;
                self.cache = None;
                Action::Consumed
            }
            Row::Levels | Row::Quality if row==Row::Levels || (step<0&&s.supports.manual_quality)=>{self.page=Page::Quality;self.selected=0;self.cache=None;Action::Consumed},
            Row::Surfaces | Row::Quality if row==Row::Surfaces||(step>0&&(s.supports.materials||s.supports.sharpness||s.supports.textures||population_owner(s)))||(step==0&&!s.supports.shadows&&(s.supports.sharpness||s.supports.textures||population_owner(s)))=>{self.page=Page::Materials;self.selected=0;self.cache=None;Action::Consumed},
            Row::Quality if step==0&&s.supports.shadows=>{self.page=Page::Shadows;self.selected=0;self.cache=None;Action::Consumed},
            Row::MaterialLook=>on_off(g.materials.look,step).map_or(Action::Consumed,|on|Action::Edit(Edit::Look(on))),
            Row::Above=>on_off(g.materials.above,-step).map_or(Action::Consumed,|on|Action::Edit(Edit::Above(on))),
            Row::StreetDetail=>on_off(g.materials.street_detail,step).map_or(Action::Consumed,|on|Action::Edit(Edit::StreetDetail(on))),
            Row::RoofControls if step==0=>{self.page=Page::Roofs;self.selected=0;self.cache=None;Action::Consumed},
            Row::RoofBack if step==0=>{self.page=Page::Materials;self.selected=4;self.cache=None;Action::Consumed},
            Row::RoofDetail=>on_off(g.materials.roofs,step).map_or(Action::Consumed,|on|Action::Edit(Edit::Roof(crate::persistence::graphics::RoofEdit::Detail(on)))),
            Row::CarProbe=>chip(usize::from(g.probe.unwrap_or(false)),2,step).map_or(Action::Consumed,|i|Action::Edit(Edit::Probe(i==1))),
            Row::PeopleShadows=>chip(usize::from(g.people_simple.unwrap_or(false)),2,step).map_or(Action::Consumed,|i|Action::Edit(Edit::PeopleShadows(i==1))),
            Row::Antialiasing=>chip(usize::from(g.samples.unwrap_or(4)==4),2,step).map_or(Action::Consumed,|i|Action::Edit(Edit::Samples(if i==0{0}else{4}))),
            Row::TextureResolution=>chip(usize::from(!g.textures_requested_half.unwrap_or(false)),2,step).map_or(Action::Consumed,|i|Action::Edit(Edit::Textures(i==0))),
            Row::Sharpness=>chip(usize::from(g.sharpness.unwrap_or(3)),5,step).map_or(Action::Consumed,|i|Action::Edit(Edit::Sharpness(i as u8))),
            Row::TextureFiltering=>chip(usize::from(g.filtering.unwrap_or(2)),5,step).map_or(Action::Consumed,|i|Action::Edit(Edit::Filtering(i as u8))),
            Row::LightBeams=>on_off(g.materials.lights,step).map_or(Action::Consumed,|on|Action::Edit(Edit::LightFx(on))),
            Row::CanopyLeaves=>on_off(g.materials.canopy,step).map_or(Action::Consumed,|on|Action::Edit(Edit::Canopy(on))),
            Row::RoofClutter=>on_off(g.materials.clutter,step).map_or(Action::Consumed,|on|Action::Edit(Edit::Roof(crate::persistence::graphics::RoofEdit::Clutter(on)))),
            #[cfg(target_arch="wasm32")]
            Row::StreamingMemory|Row::StreetModels=>Action::Consumed,
            #[cfg(not(target_arch="wasm32"))]
            Row::StreetModels=>chip(usize::from(g.street_models.unwrap_or(4)),MODEL_LABELS.len(),step).map_or(Action::Consumed,|i|Action::Edit(Edit::StreetModels(i as u8))),
            #[cfg(not(target_arch="wasm32"))]
            Row::StreamingMemory=>chip(usize::from(g.streaming_memory.unwrap_or(0)),5,step).map_or(Action::Consumed,|i|Action::Edit(Edit::StreamingMemory(i as u8))),
            Row::StreetDistance=>chip(usize::from(g.street_distance.unwrap_or(2)),VIEW_DISTANCE_CHIPS.len(),step).map_or(Action::Consumed,|i|Action::Edit(Edit::StreetDistance(i as u8))),
            Row::GroundFine=>chip(GROUND_FINE_CHIPS.iter().position(|v|*v==g.materials.ground_fine).unwrap_or(1),GROUND_FINE_CHIPS.len(),step).map_or(Action::Consumed,|i|Action::Edit(Edit::GroundFine(GROUND_FINE_CHIPS[i]))),
            Row::CloseRelief=>on_off(g.materials.close_relief,step).map_or(Action::Consumed,|on|Action::Edit(Edit::CloseRelief(on))),
            Row::MaterialBack if step==0=>{self.back();Action::Consumed},
            Row::ShadowBack if step==0=>{self.back();Action::Consumed},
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
            Row::TouchDrive => on_off(self.touch_drive.unwrap_or(false), -step)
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
        let key = DisplayKey {
            snapshot,
            page: self.page,
            selected: self.selected,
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
        let (title, width) = match self.page {
            Page::Main => (TITLE[1], LABEL),
            Page::Graphics => (GRAPHICS_TITLE, GRAPHICS_LABEL),
            Page::Shadows => ("DISPLAY - SHADOWS",28),
            Page::Materials => ("DISPLAY - SURFACES",28),
            Page::Roofs => ("DISPLAY - SCENE DETAILS",36),
            Page::Population=>("DISPLAY - PEOPLE AND CARS",28),
            Page::SlowOffer=>("GAME RUNNING SLOWLY",28),
            Page::Quality=>("DISPLAY - GRAPHICS LEVELS",28),
        };
        self.lines[0].push_str(t(TITLE[0]));
        if self.web_differs {
            self.lines[0].push_str(match self.lang {
                Lang::En => " | WEB VERSION DIFFERS - F1 W U",
                Lang::Cs => " | WEBOVÁ VERZE SE LIŠÍ - F1 W U",
            });
        }
        self.lines[1].push_str(t(title));
        for (i, row) in self.order().iter().enumerate() {
            let (label, value) = cell(*row, snapshot, self.touch_drive, self.statistics);
            let line = &mut self.lines[FIRST_ROW + i];
            line.push_str(if i == usize::from(self.selected) {
                " - "
            } else {
                "   "
            });
            let label = t(label);
            line.push_str(label);
            for _ in label.chars().count()..width {
                line.push(' ');
            }
            let _ = write!(line, " {}", t(value));
            if i==usize::from(self.selected)&&let Some(entry)=&self.factor_entry{line.clear();let _=write!(line," - {}: {}",t("Times the usual"),entry.text());}
        }
        let note = message(self.selected(), snapshot);
        self.lines[MESSAGE_ROW].push_str(t(note));
        if self.selected()==Row::CrowdDensity&&snapshot.graphics.population.restart_needed()&&snapshot.graphics.refused!=Some(Row::CrowdDensity){self.lines[MESSAGE_ROW].clear();let _=write!(self.lines[MESSAGE_ROW],"{} {}×",t("MORE PEOPLE NEED A RESTART - ROOM AT START"),snapshot.graphics.population.room);}
        if self.factor_entry.is_some(){self.lines[MESSAGE_ROW].clear();self.lines[MESSAGE_ROW].push_str(t("ENTER ACCEPTS NUMBER - ESC CANCELS"));}
        self.lines[MESSAGE_ROW + 1].push_str(t(HINTS[0]));
        self.lines[MESSAGE_ROW + 2].push_str(t(HINTS[1]));
        debug_assert!(self.lines.iter().all(|l| l.chars().count() <= WIDTH));
        &self.lines
    }
    /// The same rows, localized and structured, for hosts that present them
    /// as accessible widgets (browser listbox) instead of HUD text.
    pub fn items(&self, snapshot: Snapshot) -> Items {
        let t = |en| text(self.lang, en);
        let title = match self.page {
            Page::Main => TITLE[1],
            Page::Graphics => GRAPHICS_TITLE,
            Page::Shadows => "DISPLAY - SHADOWS",
            Page::Materials => "DISPLAY - SURFACES",
            Page::Roofs => "DISPLAY - SCENE DETAILS",
            Page::Population=>"DISPLAY - PEOPLE AND CARS",
            Page::SlowOffer=>"GAME RUNNING SLOWLY",
            Page::Quality=>"DISPLAY - GRAPHICS LEVELS",
        };
        Items {
            row_count:self.order().len(),
            page: self.page,
            title: [t(TITLE[0]), t(title)],
            rows: std::array::from_fn(|i| {
                let row = self.order().get(i).copied().unwrap_or(Row::RoofBack);
                let (label, value) = cell(row, snapshot, self.touch_drive, self.statistics);
                Item {
                    row,
                    label: t(label),
                    value: t(value),
                    selected: i<self.order().len()&&i == usize::from(self.selected),
                    editable: i<self.order().len()&&editable(row, snapshot),
                }
            }),
            message: t(message(self.selected(), snapshot)),
            hints: HINTS.map(t),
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
const TITLE: [&str; 2] = ["SETTINGS - GAME PAUSED", "DISPLAY AND CONTROLS"];
const GRAPHICS_TITLE: &str = "DISPLAY - GRAPHICS";
const HINTS: [&str; 2] = [
    "UP DOWN SELECT - LEFT RIGHT CHANGE",
    "ENTER CHOOSE - ESC BACK",
];
/// settings.ts GRAPHICS labels; Auto shows its level ('Auto ({tier})').
/// Source graphics.ts Graphics.cycle(), including the return from Custom to Auto.
pub fn next_graphics_choice(current: Choice) -> Choice {
    let i=AUTO_CHOICES.iter().position(|&c|c==current).expect("all Source choices");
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
        Row::FirstPerson => (
            "First-person controls",
            if s.supports.first_person { "F11" } else { "-" },
        ),
        Row::KeepLevel=>("Keep these settings","ENTER"),
        Row::SwitchAuto=>("Switch to Auto","ENTER"),
        Row::Quality if s.supports.shadows => ("Shadows","ENTER"),
        Row::Surfaces => ("Surfaces","ENTER"),
        Row::ManualQuality | Row::Levels if g.applying.is_some() => ("Applying",preset_label(g.applying.unwrap(),g.auto_tier)),
        Row::Levels => ("Graphics level",choice_label(g)),
        Row::Graphics | Row::Quality | Row::ManualQuality => ("Graphics", choice_label(g)),
        Row::MaterialLook=>("Grime, leaves and weathering",on(g.materials.look)),
        Row::CloseRelief=>("Relief up close",on(g.materials.close_relief)),
        Row::Above=>("Street models from above",if g.materials.above{"When zoomed in (demanding)"}else{"Off"}),
        Row::StreetDetail=>("Hedges and grass up close",on(g.materials.street_detail)),
        Row::GroundFine=>("Ground spacing",match g.materials.ground_fine{1=>"Fine (1 m, demanding)",2=>"Normal (2 m)",4=>"Coarse (4 m)",_=>"Custom"}),
        Row::StreetModels=>("Detailed models up close",g.street_models.and_then(|i|MODEL_LABELS.get(usize::from(i)).copied()).unwrap_or("Custom (kept)")),
        Row::StreamingMemory=>("Streaming memory",if g.choice==Choice::Custom {match g.streaming_memory{Some(1)=>"2 GiB",Some(2)=>"3 GiB",Some(3)=>"4 GiB",Some(4)=>"6 GiB",_=>"Auto"}}else{"Auto"}),
        Row::StreetDistance=>("View distance from the street",match g.street_distance{Some(0)=>"250 m",Some(1)=>"300 m",Some(2)=>"400 m",Some(3)=>"500 m",Some(4)=>"700 m (demanding)",Some(5)=>"1000 m (demanding)",_=>"Custom (kept)"}),
        Row::PopulationControls=>("People and moving cars","ENTER"),
        Row::PopulationBack|Row::QualityBack=>("Back","ENTER"),
        Row::CrowdDensity=>("People in the streets",factor_label(g.population.crowd_bits)),
        Row::TrafficDensity=>("Moving cars",factor_label(g.population.traffic_bits)),
        Row::RoofControls=>("Roofs, trees and lights","ENTER"),
        Row::RoofDetail=>("Detailed roofs",on(g.materials.roofs)),
        Row::RoofClutter=>("Chimneys and roof clutter",on(g.materials.clutter)),
        Row::CanopyLeaves=>("Leaves on tree crowns",on(g.materials.canopy)),
        Row::LightBeams=>("Light beams and glints",on(g.materials.lights)),
        Row::CarProbe=>("Cars mirror the street",if g.probe==Some(true){"On"}else if g.probe==Some(false){"Off"}else{"Custom (kept)"}),
        Row::PeopleShadows=>("People’s shadows",if g.people_simple==Some(true){"Simple"}else if g.people_simple==Some(false){"Their own shape"}else{"Custom (kept)"}),
        Row::Antialiasing=>("Smooth edges (MSAA)",match g.samples{Some(0)=>"Off",Some(4)=>"4×",_=>"Custom (kept)"}),
        Row::TextureResolution=>("Texture resolution (from the next start)",match g.textures_requested_half{Some(true)=>"Half",Some(false)=>"Full",None=>"Custom (kept)"}),
        Row::Sharpness=>("Sharpness",match g.sharpness{Some(0)=>"Up to 0.75×",Some(1)=>"Up to 1×",Some(2)=>"Up to 1.5×",Some(3)=>"Up to 2×",Some(4)=>"Up to 3× (demanding)",_=>"Custom (kept)"}),
        Row::TextureFiltering=>("Texture filtering",match g.filtering{Some(0)=>"Off",Some(1)=>"Half",Some(2)=>"As made",Some(3)=>"Double",Some(4)=>"Most (16×)",_=>"Custom (kept)"}),
        Row::RoofBack=>("Back","ENTER"),
        Row::MaterialBack=>("Back","ENTER"),
        Row::SunSize=>("Sun shadows",SUN_SIZES.iter().position(|n|*n==g.shadows.sun_size).map_or("Custom",|i|SUN_NAMES[i])),
        Row::ShadowEdges=>("Shadow edges",EDGES.get(usize::from(g.shadows.edges)).copied().unwrap_or("Custom")),
        Row::SunUpdates=>("Sun shadow updates",if g.shadows.every_frame{"Every frame (demanding)"}else{"About 40 times a second"}),
        Row::LampSize=>("Lamp shadow detail",if g.shadows.lamp_size==1024{"Normal (1024)"}else{"Sharp (2048)"}),
        Row::LampLevel=>("Shadows in lamplight",["None","Soft under cars","Cars","Cars, people, trams and posts"][usize::from(g.shadows.lamp_level.min(3))]),
        Row::ShadowBack=>("Back","Enter"),
        Row::Minimap => ("Minimap", on(s.minimap)),
        Row::Tunnels=>("Tunnels",match s.tunnel_view{sop_core::source_cutaway::Mode::Normal=>"Usual view",sop_core::source_cutaway::Mode::Wide=>"Wider view",sop_core::source_cutaway::Mode::Full=>"Whole tunnel"}),
        Row::Statistics => ("Anonymous statistics",on(statistics.unwrap_or(false))),
        Row::TouchDrive => ("Driving", if touch == Some(true) { "Stick only" } else { "Stick and pedals" }),
        Row::CarHandling => ("Car handling", "Physical"),
        Row::CrashSlowMo => ("Crash slow motion", on(s.crash_slow_mo)),
        Row::Glow => ("Glow round bright lights", on(g.glow)),
        Row::Ambient => (
            "AO (shade in corners and under cars)",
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
/// Population controls are an independent owner of the Surfaces page.
fn population_owner(s:Snapshot)->bool{s.supports.crowd_density||s.supports.traffic_density}
/// Whether `Panel::input` can produce an edit or action for this row now.
fn editable(row: Row, s: Snapshot) -> bool {
    if s.graphics.ground_preparing && matches!(row,Row::Glow|Row::Ambient|Row::WetStreets|Row::Water|Row::MotionBlur|Row::MaterialLook|Row::CloseRelief|Row::StreetDetail|Row::Above|Row::GroundFine|Row::StreetDistance|Row::RoofDetail|Row::RoofClutter|Row::CanopyLeaves|Row::LightBeams|Row::TextureFiltering|Row::SunSize|Row::ShadowEdges|Row::SunUpdates|Row::LampSize|Row::LampLevel){return false;}
    match row {
        Row::KeepLevel=>true,
        Row::SwitchAuto=>s.supports.automatic_quality&&!s.graphics.ground_preparing,
        Row::PopulationControls|Row::PopulationBack=>true,
        Row::CrowdDensity=>s.supports.crowd_density&&!s.graphics.population.crowd_fixed&&!s.graphics.ground_preparing,
        Row::TrafficDensity=>s.supports.traffic_density&&!s.graphics.ground_preparing,
        Row::CameraView => s.view_available,
        Row::FirstPerson => s.supports.first_person,
        Row::Graphics => true,
        Row::Minimap => s.supports.minimap,
        Row::Tunnels=>s.supports.tunnels,
        Row::Glow => s.supports.glow,
        Row::Ambient => s.supports.ambient,
        Row::WetStreets => s.supports.reflections,
        Row::MotionBlur => s.supports.motion_blur,
        Row::Water=>s.supports.water,
        Row::StreetModels=>s.graphics.street_models.is_some()&&s.supports.manual_quality&&!s.graphics.ground_preparing,
        Row::Levels=>s.supports.manual_quality || s.graphics.streaming_memory.is_some(),
        Row::Surfaces=>s.supports.materials||s.supports.sharpness||s.supports.textures||population_owner(s),
        Row::ManualQuality=>s.supports.manual_quality&&!s.graphics.ground_preparing,
        Row::StreamingMemory=>s.graphics.choice==Choice::Custom&&s.graphics.streaming_memory.is_some()&&!s.graphics.ground_preparing,
        Row::QualityBack=>true,
        Row::Quality=>s.supports.manual_quality||s.supports.shadows||s.supports.materials||s.supports.sharpness||s.supports.textures||population_owner(s),
        Row::CloseRelief=>s.supports.materials,
        Row::MaterialBack=>true,
        Row::StreetDetail=>s.supports.street_detail,
        Row::Above=>s.supports.materials,
        Row::StreetDistance=>s.graphics.street_distance_ready&&s.graphics.street_distance.is_some()&&!s.graphics.ground_preparing,
        Row::GroundFine=>s.supports.materials&&!s.graphics.ground_preparing,
        Row::MaterialLook=>s.graphics.look_ready,
        Row::RoofControls|Row::RoofBack=>true,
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
        Row::ShadowBack=>true,
        Row::TouchDrive | Row::Statistics => true,
        Row::CarHandling => false,
        Row::CrashSlowMo => s.supports.crash_camera,
    }
}
fn message(selected: Row, s: Snapshot) -> &'static str {
    let g = s.graphics;
    let waiting = "SHOWS ONCE THE GRAPHICS ARE READY";
    let custom = "CHANGING THIS CHOOSES CUSTOM GRAPHICS";
    let fixed = "SET FOR THIS RUN BY A LAUNCH OPTION";
    match selected {
        Row::Statistics => "SEND PLAY AND PERFORMANCE TOTALS",
        Row::TouchDrive => "STICK ONLY - PULL BACK TO BRAKE, LET GO TO COAST",
        Row::CameraView if !s.view_available => "CAMERA CANNOT CHANGE RIGHT NOW",
        Row::FirstPerson if s.supports.first_person => {
            "ENTER OPENS FIELD OF VIEW AND WALKING CAMERA"
        }
        Row::SwitchAuto if !editable(selected,s)=>waiting,
        Row::KeepLevel|Row::SwitchAuto=>"AUTO LOWERS GRAPHICS FOR SMOOTHER PLAY",
        Row::PopulationControls=>"ENTER OPENS PEOPLE AND MOVING CARS",
        Row::PopulationBack=>"ENTER RETURNS TO SURFACES",
        Row::CrowdDensity if g.population.crowd_fixed=>fixed,
        Row::CrowdDensity|Row::TrafficDensity if g.refused==Some(selected)=>"COULD NOT CHANGE THIS - KEPT AS BEFORE",
        Row::CrowdDensity if g.population.restart_needed()=>"MORE PEOPLE NEED A RESTART - CURRENT ROOM KEPT",
        Row::CrowdDensity|Row::TrafficDensity if !editable(selected,s)=>"PEOPLE AND TRAFFIC CANNOT CHANGE RIGHT NOW",
        Row::CrowdDensity|Row::TrafficDensity=>"OTHER ACCEPTS 0 TO 10 TIMES THE USUAL",
        Row::Graphics => "ENTER OPENS GRAPHICS",
        Row::Tunnels if s.supports.tunnels=>"HOW MUCH OF A TUNNEL YOU SEE FROM ABOVE",
        Row::Tunnels=>"NOT AVAILABLE IN THIS GAME YET",
        Row::CarHandling => "PHYSICAL IS THE ONLY HANDLING",
        Row::Levels|Row::Surfaces if !editable(selected,s)=>"NOT AVAILABLE IN THIS GAME YET",
        Row::Levels=>"ENTER OPENS GRAPHICS LEVELS",
        Row::Surfaces=>"ENTER OPENS SURFACE CONTROLS",
        Row::Quality if g.streaming_memory.is_some() && s.supports.shadows=>"ENTER SHADOWS - CHOOSE GRAPHICS LEVEL BELOW",
        Row::Quality if s.supports.manual_quality=>"LEFT LEVELS - ENTER SHADOWS - RIGHT SURFACES",
        Row::ManualQuality|Row::StreetModels if g.ground_preparing=>"PREPARING LEVEL - PREVIOUS PICTURE KEPT",
        Row::ManualQuality if !s.supports.manual_quality=>"SCENE BUSY - RESUME PLAY BRIEFLY THEN TRY AGAIN",
        Row::ManualQuality if g.refused==Some(Row::Quality)=>"COULD NOT CHANGE THIS - KEPT AS BEFORE",
        Row::StreetModels if g.refused==Some(selected)=>"COULD NOT CHANGE THIS - KEPT AS BEFORE",
        Row::StreetModels=>custom,
        Row::ManualQuality if s.supports.automatic_quality=>"AUTO USES ACTUAL FRAMES - TEXTURES NEXT START",
        Row::ManualQuality=>"LEFT OR RIGHT TO CHANGE - ENTER TO CYCLE",
        Row::StreamingMemory if g.choice!=Choice::Custom=>"SELECT CUSTOM TO LIMIT STREAMING MEMORY",
        Row::StreamingMemory=>"CACHE TARGET PER RAM AND VRAM POOL - HARDWARE LIMITS APPLY",
        Row::QualityBack=>"ENTER RETURNS TO GRAPHICS",
        Row::Quality if s.supports.materials=>"ENTER SHADOWS - RIGHT SURFACES - PRESETS PENDING",
        Row::Quality if (s.supports.sharpness||s.supports.textures||population_owner(s))&&!s.supports.shadows=>"ENTER OPENS SURFACE CONTROLS - PRESETS PENDING",
        Row::Quality if s.supports.shadows=>"ENTER OPENS SHADOW CONTROLS - PRESETS PENDING",
        row if matches!(row,Row::SunSize|Row::ShadowEdges|Row::SunUpdates|Row::LampSize|Row::LampLevel)&&g.refused==Some(row)=>"COULD NOT CHANGE THIS - KEPT AS BEFORE",
        Row::LampLevel if g.shadows.lamp_fixed=>fixed,
        Row::ShadowBack|Row::MaterialBack=>"ENTER RETURNS TO GRAPHICS",
        Row::StreetDistance if g.refused==Some(Row::StreetDistance)=>"COULD NOT CHANGE THIS - KEPT AS BEFORE",
        Row::StreetDistance if g.ground_preparing=>"PREPARING VIEW - ESC TO GO BACK",
        Row::StreetDistance if !g.street_distance_ready=>"STREET DISTANCE CONTROL IS NOT READY HERE",
        Row::StreetDistance=>"CHANGING THIS CHOOSES CUSTOM GRAPHICS",
        Row::GroundFine if g.ground_preparing=>"PREPARING GROUND - ESC TO GO BACK",
        Row::RoofClutter if g.ground_preparing=>"PREPARING ROOFS - ESC TO GO BACK",
        Row::RoofDetail|Row::RoofClutter if !s.supports.roof_quality=>waiting,
        Row::CanopyLeaves if !s.supports.canopy=>waiting,
        Row::LightBeams if !s.supports.light_fx=>waiting,
        Row::CarProbe if g.probe_preparing=>"PREPARING CAR REFLECTION - ESC TO GO BACK",
        Row::CarProbe if g.refused==Some(Row::CarProbe)=>"COULD NOT CHANGE THIS - KEPT AS BEFORE",
        Row::CarProbe if !s.supports.probe=>waiting,
        Row::CarProbe=>custom,
        Row::PeopleShadows if g.refused==Some(Row::PeopleShadows)=>"COULD NOT CHANGE THIS - KEPT AS BEFORE",
        Row::PeopleShadows if !s.supports.people_shadows=>waiting,
        Row::PeopleShadows=>"STREET VIEWS ALWAYS USE THEIR OWN SHAPE",
        Row::Antialiasing if g.refused==Some(Row::Antialiasing)=>"COULD NOT CHANGE THIS - KEPT AS BEFORE",
        Row::Antialiasing if !s.supports.antialiasing && g.streaming_memory.is_some()=>"SCENE BUSY - RESUME PLAY BRIEFLY THEN TRY AGAIN",
        Row::Antialiasing if !s.supports.antialiasing=>"NOT AVAILABLE IN THIS GAME YET",
        Row::Antialiasing=>custom,
        Row::TextureResolution if g.refused==Some(Row::TextureResolution)=>"COULD NOT CHANGE THIS - KEPT AS BEFORE",
        Row::TextureResolution if !s.supports.textures=>waiting,
        Row::TextureResolution=>"APPLIES THE NEXT TIME THE GAME STARTS",
        Row::Sharpness if g.sharpness_fixed=>fixed,
        Row::Sharpness if g.refused==Some(Row::Sharpness)=>"COULD NOT CHANGE THIS - KEPT AS BEFORE",
        Row::Sharpness if !s.supports.sharpness=>waiting,
        Row::Sharpness=>custom,
        Row::TextureFiltering if !s.supports.filtering=>waiting,
        Row::TextureFiltering if g.refused==Some(Row::TextureFiltering)=>"COULD NOT CHANGE THIS - KEPT AS BEFORE",
        Row::TextureFiltering=>"SHARPNESS ON SLOPING SURFACES",
        row if matches!(row,Row::MaterialLook|Row::CloseRelief|Row::StreetDetail|Row::Above|Row::GroundFine|Row::RoofDetail|Row::RoofClutter|Row::CanopyLeaves|Row::LightBeams)&&g.refused==Some(row)=>"COULD NOT CHANGE THIS - KEPT AS BEFORE",
        Row::Quality if g.choice == Choice::Custom => "SOME CUSTOM SETTINGS ARE NOT AVAILABLE YET",
        Row::Quality => "GRAPHICS LEVELS ARE NOT IN THIS GAME YET",
        row if !editable(row, s) => "NOT AVAILABLE IN THIS GAME YET",
        Row::Glow if g.refused == Some(Row::Glow) => "COULD NOT CHANGE THIS - KEPT AS BEFORE",
        Row::Ambient if g.refused == Some(Row::Ambient) => {
            "AO COULD NOT BE PREPARED - KEPT AS BEFORE"
        }
        Row::WetStreets if g.refused == Some(Row::WetStreets) => {
            "REFLECTIONS COULD NOT BE PREPARED - KEPT AS BEFORE"
        }
        Row::Glow if g.glow_fixed => fixed,
        Row::Ambient if g.ambient_fixed => fixed,
        Row::Glow if g.glow && !g.post_ready => waiting,
        Row::Ambient if g.ambient > 0 && !g.ambient_ready => waiting,
        Row::Glow | Row::Ambient if g.choice != Choice::Custom => custom,
        Row::WetStreets if !g.reflections_ready => waiting,
        Row::WetStreets if g.reflections != Reflections::None && !g.wet => {
            "REFLECTIONS SHOW ON WET STREETS"
        }
        Row::RoofControls=>"ENTER OPENS ROOFS",
        Row::RoofBack=>"ENTER RETURNS TO SURFACES",
        Row::GroundFine=>"FINE TERRAIN ONLY - FLAT GROUND STAYS 8 M",
        Row::MotionBlur if !g.post_on => "MOTION BLUR SHOWS WITH GLOW OR AO ON",
        Row::MotionBlur if s.motion_blur && !g.post_ready => waiting,
        _ => match s.save {
            Save::Automatic => "SETTINGS SAVE AUTOMATICALLY",
            Save::Stored => "CHANGES SAVED",
            Save::SessionOnly => "CHANGES LAST THIS SESSION",
            Save::Failed => "COULD NOT SAVE SETTINGS",
        },
    }
}
/// Source cs.ts strings for Source labels; native status/hints beside them.
/// A Source label cs.ts leaves untranslated stays English, as Source shows it.
pub fn text(lang: Lang, en: &'static str) -> &'static str {
    if lang == Lang::En {
        return en;
    }
    match en {
        "Keep these settings"=>"Nechat nastavení",
        "Switch to Auto"=>"Přepnout na Auto",
        "GAME RUNNING SLOWLY"=>"HRA BĚŽÍ POMALU",
        "AUTO LOWERS GRAPHICS FOR SMOOTHER PLAY"=>"AUTO SNÍŽÍ GRAFIKU PRO PLYNULOU HRU",
        "Streaming memory" => "Paměť pro načítání okolí",
        "Auto" => "Automaticky",
        "AUTO USES ACTUAL FRAMES - TEXTURES NEXT START" => "AUTO PODLE SNÍMKOVÉ FREKVENCE - TEXTURY OD PŘÍŠTÍHO SPUŠTĚNÍ",
        "SELECT CUSTOM TO LIMIT STREAMING MEMORY" => "PRO OMEZENÍ PAMĚTI VYBER VLASTNÍ NASTAVENÍ",
        "CACHE TARGET PER RAM AND VRAM POOL - HARDWARE LIMITS APPLY" => "CÍL PRO RAM A VRAM ZVLÁŠŤ PODLE MOŽNOSTÍ ZAŘÍZENÍ",
        "DISPLAY - GRAPHICS LEVELS"=>"OBRAZ - ÚROVNĚ GRAFIKY",
        "LEFT LEVELS - ENTER SHADOWS - RIGHT SURFACES"=>"VLEVO ÚROVNĚ - ENTER STÍNY - VPRAVO POVRCHY",
        "PREPARING LEVEL - PREVIOUS PICTURE KEPT"=>"PŘIPRAVUJI ÚROVEŇ - PŮVODNÍ OBRAZ ZŮSTÁVÁ",
        "LEFT OR RIGHT TO CHANGE - ENTER TO CYCLE"=>"VLEVO ČI VPRAVO ZMĚNIT - ENTER PROCHÁZET",
        // Source settings.ts labels, exactly as cs.ts translates them.
        "People in the streets"=>"Lidé v ulicích",
        "Moving cars"=>"Jedoucí auta",
        "A quarter"=>"Čtvrtina",
        "Three quarters"=>"Tři čtvrtiny",
        "As usual"=>"Jako obvykle",
        "1.5× (demanding)"=>"1,5× (náročné)",
        "Double (demanding)"=>"Dvojnásobek (náročné)",
        "Anonymous statistics"=>"Anonymní statistiky",
        "SEND PLAY AND PERFORMANCE TOTALS"=>"ODESLAT SOUHRNY HRY A VÝKONU",
        "Other…"=>"Jiné…",
        "Times the usual"=>"Krát obvyklý počet",
        "People and moving cars"=>"Lidé a jedoucí auta",
        "DISPLAY - PEOPLE AND CARS"=>"OBRAZ - LIDÉ A AUTA",
        "ENTER OPENS PEOPLE AND MOVING CARS"=>"ENTER OTEVŘE LIDI A JEDOUCÍ AUTA",
        "ENTER ACCEPTS NUMBER - ESC CANCELS"=>"ENTER POTVRDÍ ČÍSLO - ESC ZRUŠÍ",
        "MORE PEOPLE NEED A RESTART - CURRENT ROOM KEPT"=>"VÍCE LIDÍ POTŘEBUJE RESTART - SOUČASNÝ POČET ZŮSTÁVÁ",
        "MORE PEOPLE NEED A RESTART - ROOM AT START"=>"VÍCE LIDÍ POTŘEBUJE RESTART - POČET PŘI STARTU",
        "PEOPLE AND TRAFFIC CANNOT CHANGE RIGHT NOW"=>"POČET LIDÍ A AUT NYNÍ NELZE ZMĚNIT",
        "OTHER ACCEPTS 0 TO 10 TIMES THE USUAL"=>"JINÉ PŘIJÍMÁ 0 AŽ 10KRÁT OBVYKLÝ POČET",
        "People’s shadows"=>"Stíny lidí",
        "Their own shape"=>"Podle postavy",
        "Simple"=>"Jednoduché",
        "STREET VIEWS ALWAYS USE THEIR OWN SHAPE"=>"Pohledy z ulice vždy použijí tvar postavy",
        "Camera view" => "Pohled kamery",
        "From above" => "Shora",
        "First person" => "Z první osoby",
        "Third person" => "Z třetí osoby",
        "First-person controls" => "Ovládání z první osoby",
        "Motion blur when driving" => "Rozmazání pohybem při jízdě",
        "Minimap" => "Minimapa",
        "Tunnels"=>"Tunely",
        "Usual view"=>"Běžný pohled",
        "Wider view"=>"Širší pohled",
        "Whole tunnel"=>"Celý tunel",
        "HOW MUCH OF A TUNNEL YOU SEE FROM ABOVE"=>"KOLIK TUNELU VIDÍTE SHORA",
        "On" => "Zapnutý",
        "Off" => "Vypnutý",
        "Driving" => "Řízení",
        "Stick only" => "Jen páka",
        "Stick and pedals" => "Páka a pedály",
        "STICK ONLY - PULL BACK TO BRAKE, LET GO TO COAST" => "JEN PÁKA - TAHEM ZPĚT BRZDÍŠ, PUSŤ PRO DOJEZD",
        "Car handling" => "Jízdní model",
        "Physical" => "Fyzikální",
        "Crash slow motion" => "Zpomalení při nehodě",
        "Graphics" => "Grafika",
        "Graphics level"=>"Úroveň grafiky",
        "Applying"=>"Nastavuji",
        "ENTER SHADOWS - CHOOSE GRAPHICS LEVEL BELOW"=>"ENTER STÍNY - ÚROVEŇ GRAFIKY VYBERTE NÍŽE",
        "SCENE BUSY - RESUME PLAY BRIEFLY THEN TRY AGAIN"=>"SCÉNA SE NAČÍTÁ - CHVÍLI HRAJTE A ZKUSTE TO ZNOVU",
        "Surfaces"=>"Povrchy",
        "Shadows"=>"Stíny",
        "ENTER OPENS GRAPHICS LEVELS"=>"ENTER OTEVŘE ÚROVNĚ GRAFIKY",
        "ENTER OPENS SURFACE CONTROLS"=>"ENTER OTEVŘE NASTAVENÍ POVRCHŮ",
        "Roofs, trees and lights"=>"Střechy, stromy a světla",
        "Leaves on tree crowns"=>"Listí v korunách stromů",
        "Light beams and glints"=>"Kužely světla a odlesky",
        "Texture resolution (from the next start)"=>"Rozlišení textur (od příštího spuštění)",
        "APPLIES THE NEXT TIME THE GAME STARTS"=>"PROJEVÍ SE PŘI PŘÍŠTÍM SPUŠTĚNÍ HRY",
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
        "SHARPNESS ON SLOPING SURFACES"=>"OSTROST NA ŠIKMÝCH POVRŠÍCH",
        "FINE TERRAIN ONLY - FLAT GROUND STAYS 8 M"=>"JEN PODROBNÝ TERÉN - ROVNÝ MÁ VŽDY 8 M",
        "ENTER OPENS SURFACE CONTROLS - PRESETS PENDING"=>"ENTER otevře povrchy - předvolby zatím nejsou úplné",
        "ENTER OPENS ROOFS"=>"ENTER OTEVŘE STŘECHY",
        "ENTER RETURNS TO SURFACES"=>"ENTER ZPĚT NA POVRCHY",
        "DISPLAY - SCENE DETAILS"=>"OBRAZ - DETAILY SCÉNY",
        "Detailed roofs"=>"Podrobné střechy",
        "Chimneys and roof clutter"=>"Komíny a věci na střechách",
        "PREPARING ROOFS - ESC TO GO BACK"=>"PŘIPRAVUJÍ SE STŘECHY - ESC ZPĚT",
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
        // Native panel status and keyboard hints.
        "SETTINGS - GAME PAUSED" => "Nastavení - hra pozastavena",
        "DISPLAY AND CONTROLS" => "Obraz a ovládání",
        "DISPLAY - GRAPHICS" => "Obraz - grafika",
        "DISPLAY - SURFACES"=>"Obraz - povrchy",
        "Relief up close"=>"Hloubka zblízka",
        "PREPARING GROUND - ESC TO GO BACK"=>"Příprava terénu - ESC pro návrat",
        "SOURCE TIER SPACING - ALWAYS 8 M"=>"Rozestup na rovině - vždy 8 m",
        "View distance from the street"=>"Dohled z ulice",
        "700 m (demanding)"=>"700 m (náročné)",
        "1000 m (demanding)"=>"1000 m (náročné)",
        "PREPARING CAR REFLECTION - ESC TO GO BACK"=>"Příprava odrazů na autě - ESC pro návrat",
        "PREPARING VIEW - ESC TO GO BACK"=>"Příprava dohledu - ESC pro návrat",
        "STREET DISTANCE CONTROL IS NOT READY HERE"=>"Dohled z ulice zde zatím nelze změnit",
        "Ground spacing"=>"Rozestup bodů terénu",
        "Coarse (4 m)"=>"Hrubá (4 m)",
        "Normal (2 m)"=>"Běžná (2 m)",
        "Fine (1 m, demanding)"=>"Jemná (1 m, náročné)",
        "Flat ground spacing"=>"Rozestup na rovině",
        "Grime, leaves and weathering"=>"Špína, listí a zvětrání",
        "Street models from above"=>"Modely z ulice i shora",
        "When zoomed in (demanding)"=>"Při přiblížení (náročné)",
        "Hedges and grass up close"=>"Živé ploty a tráva zblízka",
        "ENTER SHADOWS - RIGHT SURFACES - PRESETS PENDING"=>"ENTER stíny - VPRAVO povrchy - předvolby zatím nejsou úplné",
        "DISPLAY - SHADOWS"=>"Obraz - stíny",
        "ENTER OPENS SHADOW CONTROLS - PRESETS PENDING"=>"ENTER otevře stíny - předvolby zatím nejsou úplné",
        "ENTER RETURNS TO GRAPHICS"=>"ENTER se vrátí ke grafice",
        "Back"=>"Zpět",
        "CAMERA CANNOT CHANGE RIGHT NOW" => "Kameru teď nelze změnit",
        "ENTER OPENS FIELD OF VIEW AND WALKING CAMERA" => {
            "ENTER otevře zorné pole a kameru při chůzi"
        }
        "ENTER OPENS GRAPHICS" => "ENTER otevře grafiku",
        "PHYSICAL IS THE ONLY HANDLING" => "Jediný jízdní model je fyzikální",
        "NOT AVAILABLE IN THIS GAME YET" => "V této hře zatím nedostupné",
        "GRAPHICS LEVELS ARE NOT IN THIS GAME YET" => "Úrovně grafiky v této hře zatím nejsou",
        "SOME CUSTOM SETTINGS ARE NOT AVAILABLE YET" => {
            "Některá vlastní nastavení zatím nejsou dostupná"
        }
        "CHANGING THIS CHOOSES CUSTOM GRAPHICS" => "Změna zvolí vlastní grafiku",
        "SET FOR THIS RUN BY A LAUNCH OPTION" => "Pro toto spuštění dáno parametrem",
        "SHOWS ONCE THE GRAPHICS ARE READY" => "Projeví se, až bude grafika připravena",
        "COULD NOT CHANGE THIS - KEPT AS BEFORE" => "Nelze změnit - ponecháno jako dříve",
        "AO COULD NOT BE PREPARED - KEPT AS BEFORE" => {
            "AO se nepodařilo připravit - ponecháno jako dříve"
        }
        "REFLECTIONS COULD NOT BE PREPARED - KEPT AS BEFORE" => {
            "Odlesky se nepodařilo připravit - ponecháno jako dříve"
        }
        "REFLECTIONS SHOW ON WET STREETS" => "Odlesky jsou vidět na mokrých ulicích",
        "MOTION BLUR SHOWS WITH GLOW OR AO ON" => "Rozmazání je vidět se zapnutou září nebo AO",
        "SETTINGS SAVE AUTOMATICALLY" => "Nastavení se ukládá automaticky",
        "CHANGES SAVED" => "Změny uloženy",
        "CHANGES LAST THIS SESSION" => "Změny platí jen pro tuto hru",
        "COULD NOT SAVE SETTINGS" => "Nastavení se nepodařilo uložit",
        "UP DOWN SELECT - LEFT RIGHT CHANGE" => "NAHORU DOLŮ VÝBĚR - VLEVO VPRAVO ZMĚNA",
        "ENTER CHOOSE - ESC BACK" => "ENTER POTVRDIT - ESC ZPĚT",
        _ => en,
    }
}

#[cfg(test)]
#[path = "settings/tests.rs"]
mod tests;
