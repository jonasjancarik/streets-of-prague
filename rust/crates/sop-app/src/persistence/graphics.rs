//! Source graphics.ts preference keys: `graphics` (the level), `graphicsCustom`
//! (Custom's own settings, one JSON object), `reflections` (Settings > Wet
//! streets) and `water`. Preference data and Source's caught writes only: what
//! a host draws from them is its own business (native: PostState and
//! ReflectionState through their owners). Nothing here touches a game save.
use super::preferences::PersistenceOutcome;
use super::{DecodeLimits, Storage, json};
pub mod auto;

macro_rules! source_key {
    ($name:ident { $($variant:ident => $key:literal),+ $(,)? }) => {
        #[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize)]
        pub enum $name { $(#[serde(rename = $key)] $variant),+ }
        impl $name {
            pub fn as_str(self) -> &'static str { match self { $(Self::$variant => $key),+ } }
            pub fn parse(s: &str) -> Option<Self> { match s { $($key => Some(Self::$variant)),+, _ => None } }
        }
    };
}
// graphics.ts CHOICES (the G key's order) and REFLECTIONS.
source_key!(Choice { Auto => "auto", Ultra => "ultra", High => "high", Medium => "medium", Low => "low", Lowest => "lowest", Custom => "custom" });
source_key!(Tier { Lowest => "lowest", Low => "low", Medium => "medium", High => "high", Ultra => "ultra" });
source_key!(Reflections { None => "none", Lights => "lights", Mirror => "mirror" });

/// Source population rows and Other (0..10, rounded to tenths).
#[derive(Clone,Copy,Debug,PartialEq,Eq,serde::Serialize)]
pub enum PopulationKind { Crowd, Traffic }
#[derive(Clone,Copy,Debug,PartialEq,Eq,serde::Serialize)]
pub struct PopulationEdit { pub kind:PopulationKind, pub hundredths:u16 }
pub const POPULATION_CHIPS:[u16;6]=[25,50,75,100,150,200];
impl PopulationEdit {
    pub fn valid(self)->bool{self.hundredths<=1000&&(self.hundredths.is_multiple_of(10)||POPULATION_CHIPS.contains(&self.hundredths))}
    pub fn factor(self)->f64{f64::from(self.hundredths)/100.}
}

/// Source settings.ts ground chips, in authored order. Flat spacing is not a
/// separate preference: every STREET_TIERS entry keeps it at8m.
pub const GROUND_FINE_CHIPS:[u8;3]=[4,2,1];
pub fn ground_fine_chip(value:f64)->Option<u8>{GROUND_FINE_CHIPS.into_iter().find(|n|f64::from(*n)==value)}
/// settings.ts authored filtering chips. Arbitrary finite imported Source
/// scales remain opaque until the user actually chooses one of these chips.
pub const FILTERING_CHIPS:[f64;5]=[0.,0.5,1.,2.,16.];
/// settings.ts Sharpness, stored only as canonical Custom maxRatio.
pub const VIEW_DISTANCE_CHIPS:[u16;6]=[250,300,400,500,700,1000];
pub fn view_distance_chip(value:f64)->Option<u8>{VIEW_DISTANCE_CHIPS.iter().position(|v|f64::from(*v)==value).map(|i|i as u8)}
pub fn filtering_chip(scale:f64)->Option<u8>{FILTERING_CHIPS.iter().position(|v|*v==scale).map(|i|i as u8)}
/// graphics.ts REFLECTIONS order (the Settings chips).
pub const REFLECTIONS: [Reflections; 3] =
    [Reflections::None, Reflections::Lights, Reflections::Mirror];
/// Where Source Auto starts on a screen without touch whose graphics chip is
/// not in AUTO_START (autoStart: 'high'). Until a host connects the paid live
/// frame owner in `auto`, its canonical-only Auto fallback stays here.
pub const AUTO_TIER: Tier = Tier::High;

/// Identity of the accepted paused canvas for one manual preset request.
/// A resize, map publication, device replacement or resumed simulation cancels
/// that request before any GPU publication or preference write.
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub struct ManualBoundary {pub epoch:u32,pub device:u64,pub viewport:[u32;2]}
impl ManualBoundary {
    pub fn check(self,current:Self,paused:bool,cancelled:bool)->Result<(),&'static str>{
        if self!=current||!paused||cancelled{return Err("manual Quality accepted canvas changed; previous choice kept");}
        Ok(())
    }
}

impl Choice {
    pub fn tier(self) -> Option<Tier> {
        Some(match self {
            Self::Ultra => Tier::Ultra,
            Self::High => Tier::High,
            Self::Medium => Tier::Medium,
            Self::Low => Tier::Low,
            Self::Lowest => Tier::Lowest,
            Self::Auto | Self::Custom => return None,
        })
    }
}
impl Tier {
    /// graphics.ts extras(t).post: the glow on High and Ultra.
    pub fn glow(self) -> bool {
        matches!(self, Self::High | Self::Ultra)
    }
    /// The actual immutable graphics.ts preset. Evaluated at admission/change,
    /// never decoded by a renderer's per-frame path.
    pub fn settings(self) -> Effective {
        let level=LEVELS.iter().find(|l|l.tier==self).expect("every Source tier");
        Effective::decode(&level.values, self).expect("literal Source tier values")
    }
}

/// Exact streetQuality.ts budget/reach row, independent of host render banks.
#[derive(Clone,Copy,Debug,PartialEq,serde::Serialize)]
pub struct Street {
    pub avatars:u8,pub avatar_reach:f64,pub car_reach:f64,pub walls:u8,pub wall_reach:f64,
    pub castings:f64,pub few_reach:f64,pub tree_wood:f64,pub vr_scale:f64,
}
/// A validated canonical close-detail consumer input, not a new preference.
#[derive(Clone,Copy,Debug,PartialEq,serde::Serialize)]
pub struct CloseFacades{pub walls:usize,pub reach:f64}
impl CloseFacades{pub const fn keep(self)->f64{self.reach+8.}}
impl Street{
    /// streetQuality.ts streetNear: exact strict squared-distance hysteresis.
    /// Above/invalid distances cannot reveal detail; canonical cached rows and
    /// finite nonnegative model reaches are the live input domain.
    pub fn few_near(self,shown:bool,distance2:f64,base:f64)->bool{
        if !distance2.is_finite()||distance2<0.||!base.is_finite()||base<0.||!self.few_reach.is_finite()||self.few_reach<0.{return false;}
        let reach=base*self.few_reach*if shown{1.15}else{1.};
        let limit=reach*reach;limit.is_finite()&&distance2<limit
    }

    /// graphics.ts overhead(). Called on the immutable tier row each frame.
    /// Only distances grow. Pool sizes and detail budgets stay with the tier.
    pub fn overhead(self, radius:f64)->Self {
        let r=((radius/5.).round()*5.).min(140.);
        Self {
            avatar_reach:self.avatar_reach.max(r),
            car_reach:self.car_reach.max(r),
            wall_reach:self.wall_reach.max(r),
            castings:self.castings.max(r),
            ..self
        }
    }
    /// Validate only at admission/change; render/selection reads this typed row.
    pub fn close_facades(self)->Option<CloseFacades>{
        ["lowest","low","medium","high","ultra","max"].into_iter()
            .any(|key|Self::from_source(key).is_some_and(|base| {
                base==self || [self.avatar_reach,self.car_reach,self.wall_reach,self.castings]
                    .into_iter().any(|r| r.is_finite() && base.overhead(r)==self)
            }))
            .then_some(CloseFacades{walls:usize::from(self.walls),reach:self.wall_reach})
    }

    pub fn model_chip(self) -> Option<u8> {
        STREETS.iter().position(|key|Self::from_source(key)==Some(self)).map(|i|i as u8)
    }

    pub fn from_source(key:&str)->Option<Self>{
        let (avatars,avatar_reach,car_reach,walls,wall_reach,castings,few_reach,tree_wood,vr_scale)=match key{
            "lowest"=>(2,8.,12.,0,0.,0.,1.,0.5,0.45),
            "low"=>(6,14.,16.,8,20.,9.,1.,0.5,0.55),
            "medium"=>(12,22.,20.,12,27.,15.,1.,0.75,0.65),
            "high"=>(24,36.,30.,24,42.,24.,1.25,1.,0.75),
            "ultra"=>(32,45.,40.,36,56.,32.,1.6,1.,0.75),
            "max"=>(48,65.,60.,54,84.,48.,2.4,1.,0.9),_=>return None,
        };
        Some(Self{avatars,avatar_reach,car_reach,walls,wall_reach,castings,few_reach,tree_wood,vr_scale})
    }
}
/// Source graphics.ts Settings + extras, not a second renderer configuration.
/// A host must prove every required consumer before committing this request.
#[derive(Clone,Copy,Debug,PartialEq,serde::Serialize)]
pub struct Effective {
    pub tier:Tier,
    pub street:Street,
    pub look:bool,
    pub max_ratio:f64,
    pub samples:u32,
    pub shadow_size:u32,
    pub shadow_blur:f64,
    pub sun_every_frame:bool,
    pub roofs:bool,
    pub clutter:bool,
    pub crowd:f64,
    pub traffic:f64,
    pub cars:u8,
    pub lights:bool,
    pub lamp_map:u32,
    pub people_simple:bool,
    pub view:f64,
    pub aniso:f64,
    pub half_textures:bool,
    pub post:bool,
    pub ao:u8,
    pub probe:bool,
    pub canopy:bool,
    pub street_detail:bool,
    pub close_relief:bool,
    pub soft_shadows:bool,
    pub ground_fine:f64,
    pub ground_flat:f64,
}
impl Effective {
    fn decode(v:&[&str;17],tier:Tier)->Result<Self,&'static str>{
        let boolean=|i:usize|match v[i]{"true"=>Ok(true),"false"=>Ok(false),_=>Err("Source boolean")};
        let number=|i:usize|v[i].parse::<f64>().map_err(|_|"Source number");
        let integer=|i:usize|v[i].parse::<u32>().map_err(|_|"Source integer");
        let top=tier==Tier::Ultra;let high=top||tier==Tier::High;
        Ok(Self{tier,street:Street::from_source(tier.as_str()).ok_or("Source street tier")?,look:boolean(0)?,max_ratio:number(1)?,samples:integer(2)?,shadow_size:integer(3)?,shadow_blur:number(4)?,sun_every_frame:boolean(5)?,roofs:boolean(6)?,clutter:boolean(7)?,crowd:number(8)?,traffic:number(9)?,cars:u8::try_from(integer(10)?).map_err(|_|"Source lamp level")?,lights:boolean(11)?,lamp_map:integer(12)?,people_simple:match v[13]{"\"full\""=>false,"\"simple\""=>true,_=>return Err("Source people shadow")},view:number(14)?,aniso:number(15)?,half_textures:match v[16]{"\"full\""=>false,"\"half\""=>true,_=>return Err("Source texture size")},post:high,ao:0,probe:top,canopy:high,street_detail:high||tier==Tier::Medium,close_relief:high,soft_shadows:top,ground_fine:if matches!(tier,Tier::Low|Tier::Lowest){4.}else{2.},ground_flat:8.})
    }
}

const LIMITS: DecodeLimits = DecodeLimits {
    max_bytes: 64 * 1024,
    max_depth: 64,
    max_members: 1024,
};

/// Existing Source settings.ts Custom shadow chips, no renderer schema.
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum ShadowEdit { SunSize(u32), Edges{blur:u8,soft:bool}, EveryFrame(bool), LampSize(u32), LampLevel(u8) }
/// What the post chain draws from the graphics choice: Source POST.value
/// (`post`) and POST.aoValue (`ao`, 0..3).
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize)]
pub struct Drawn {
    pub glow: bool,
    pub ao: u8,
}
/// Part of Custom's settings (settings.ts CUSTOM rows) for setCustom.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RoofEdit{Detail(bool),Clutter(bool)}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct CustomEdit {
    /// 'Glow round bright lights'.
    pub post: Option<bool>,
    /// 'AO (shade in corners and under cars)': 0 Off, 1 Light, 2 Medium, 3 Strong.
    pub ao: Option<u8>,
}

#[derive(Clone,Copy,Debug,PartialEq,Eq)]
struct RuntimeAuto {tier:Tier,aniso:u64,lamp_map:u32,half:bool}
pub const AUTO_SESSION_PREF_CPU_BYTES:usize=std::mem::size_of::<Option<RuntimeAuto>>();
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GraphicsPrefs {
    /// Independent of quality, including Auto. Zero retains the automatic DPR cap.
    pub render_scale: u8,
    pub has_preset: bool,
    /// Process-session only, admitted by the actual live resource owner. Never
    /// a Source storage key; restart still uses autoStart and captured textures.
    runtime_auto:Option<RuntimeAuto>,
    /// Source savedChoice: launch override, stored graphics, then Auto.
    /// An unknown stored value stays on disk.
    pub choice: Choice,
    /// Source `custom` as the game holds it (loadCustom: Ultra's settings,
    /// then the saved ones, street checked), encoded; None until there is one.
    custom: Option<String>,
    /// Source `reflections`: the stored one if valid, else 'lights'.
    pub reflections: Reflections,
    /// Source waterChoice: a stored non-empty `water` ('on' or anything else
    /// for off); None follows the level.
    pub water: Option<bool>,
    /// settings()'s post switches for `choice`/`custom`, kept with them so a
    /// per-frame reader never parses Custom again.
    drawn: Drawn,
    look:bool,
    custom_tier:Option<Tier>,
    above:bool,
}
impl Default for GraphicsPrefs {
    fn default() -> Self {
        Self {
            runtime_auto:None, render_scale:0, has_preset:false,
            choice: Choice::Auto,
            custom: None,
            reflections: Reflections::Lights,
            water: None,
            custom_tier:None,
            look:true,
            above:false,
            drawn: Drawn {
                glow: AUTO_TIER.glow(),
                ao: 0,
            },
        }
    }
}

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
fn raw(text: &str) -> Box<serde_json::value::RawValue> {
    json::raw_value(text.into()).expect("literal JSON")
}

/// One row of graphics.ts TIERS with its extras/street/ground, as
/// JSON.stringify writes each value.
struct Level {
    tier: Tier,
    values: [&'static str; 17],
    ground: &'static str,
}
const SETTINGS_KEYS: [&str; 17] = [
    "look",
    "maxRatio",
    "samples",
    "shadowSize",
    "shadowBlur",
    "sunEveryFrame",
    "roofs",
    "clutter",
    "crowd",
    "traffic",
    "cars",
    "lights",
    "lampMap",
    "people",
    "view",
    "aniso",
    "textures",
];
#[rustfmt::skip]
const LEVELS: [Level; 5] = [
    Level { tier: Tier::Ultra, values: ["true", "2", "4", "4096", "2", "false", "true", "true", "1", "1", "3", "true", "2048", "\"full\"", "500", "2", "\"full\""], ground: "2" },
    Level { tier: Tier::High, values: ["true", "2", "4", "2048", "1", "false", "true", "true", "1", "1", "2", "true", "2048", "\"full\"", "400", "1", "\"full\""], ground: "2" },
    Level { tier: Tier::Medium, values: ["true", "1.5", "0", "2048", "1", "false", "true", "false", "0.75", "1", "1", "false", "1024", "\"full\"", "400", "1", "\"full\""], ground: "2" },
    Level { tier: Tier::Low, values: ["true", "1", "0", "1024", "1", "false", "true", "false", "0.5", "0.75", "1", "false", "1024", "\"simple\"", "300", "0.5", "\"full\""], ground: "4" },
    Level { tier: Tier::Lowest, values: ["false", "0.75", "0", "512", "1", "false", "false", "false", "0.25", "0.5", "0", "false", "1024", "\"simple\"", "250", "0", "\"half\""], ground: "4" },
];
/// streetQuality.ts STREET_TIERS keys (loadCustom keeps a saved `street` only
/// when it is one of them).
const STREETS: [&str; 6] = ["lowest", "low", "medium", "high", "ultra", "max"];

/// graphics.ts customFrom(t) as JSON.stringify writes it:
/// { ...TIERS[t], ...extras(t), street: t, ground: groundFine, above: false }.
pub fn custom_from(tier: Tier) -> String {
    let level = LEVELS.iter().find(|l| l.tier == tier).expect("every tier");
    let flag = |b: bool| if b { "true" } else { "false" };
    let top = tier == Tier::Ultra;
    let high = top || tier == Tier::High;
    let mut out = String::with_capacity(480);
    out.push('{');
    for (key, value) in SETTINGS_KEYS.iter().zip(level.values) {
        out.push_str(&format!("\"{key}\":{value},"));
    }
    out.push_str(&format!(
        "\"post\":{},\"ao\":0,\"probe\":{},\"canopy\":{},\"streetDetail\":{},\"closeRelief\":{},\"softShadows\":{},\"street\":\"{}\",\"ground\":{},\"above\":false}}",
        flag(high),
        flag(top),
        flag(high),
        flag(high || tier == Tier::Medium),
        flag(high),
        flag(top),
        tier.as_str(),
        level.ground,
    ));
    out
}

/// graphics.ts loadCustom: anything saved that is a JSON object, over
/// Ultra's settings, with a `street` that isn't a STREET_TIERS key put back
/// to 'ultra'. Anything else (absent, unreadable, not an object) is null.
fn load_custom(saved: &str) -> Option<String> {
    let saved = object(saved)?;
    let mut merged = object(&custom_from(Tier::Ultra)).expect("customFrom is an object");
    merged.spread(&saved);
    let kept = saved
        .get("street")
        .and_then(|v| json::string(v.get()))
        .is_some_and(|s| STREETS.contains(&s.as_str()));
    if !kept {
        merged.set("street", raw("\"ultra\"")).ok()?;
    }
    merged.bounded_size(LIMITS).ok()?;
    Some(merged.encode())
}

/// JS truthiness of a stored JSON value (`own.post ? 1 : 0`).
fn truthy(v: Option<&serde_json::value::RawValue>) -> bool {
    let Some(v) = v.map(|v| v.get()) else {
        return false;
    };
    match v.as_bytes().first() {
        Some(b'"') => v != "\"\"",
        Some(b'-' | b'0'..=b'9') => v.parse::<f64>().is_ok_and(|n| n != 0. && !n.is_nan()),
        _ => !matches!(v, "false" | "null"),
    }
}
/// JS Number() of a stored JSON value; NaN where JS gives NaN.
fn number(v: Option<&serde_json::value::RawValue>) -> f64 {
    let Some(v) = v.map(|v| v.get()) else {
        return f64::NAN;
    };
    match v {
        "true" => 1.,
        "false" | "null" => 0.,
        _ if v.starts_with('"') => {
            let s = json::string(v).unwrap_or_default();
            let s = s.trim();
            if s.is_empty() {
                0.
            } else if s
                .bytes()
                .all(|b| b.is_ascii_digit() || b".+-eE".contains(&b))
            {
                s.parse().unwrap_or(f64::NAN)
            } else {
                f64::NAN
            }
        }
        _ => json::number(v).unwrap_or(f64::NAN),
    }
}
/// graphics.ts POST.aoValue = Math.min(3, Number(own.ao) || 0); post.ts draws
/// it when above 0. Settings only ever writes 0..3; a hand-made fraction is
/// shown and drawn at the nearest level, never below Light while above 0.
fn ao_level(v: Option<&serde_json::value::RawValue>) -> u8 {
    let n = number(v);
    if n.is_nan() || n <= 0. {
        0
    } else {
        n.min(3.).round().clamp(1., 3.) as u8
    }
}
fn custom_drawn(custom: &str) -> Drawn {
    let o = object(custom).expect("held Custom is an object");
    Drawn {
        glow: truthy(o.get("post")),
        ao: ao_level(o.get("ao")),
    }
}

/// Fractions of the physical viewport, independent of OS display scaling.
pub const SCALES: [u8; 6] = [0, 50, 67, 75, 85, 100];
pub fn scale_percent(chip: u8) -> Option<u8> {
    SCALES.get(usize::from(chip)).copied().filter(|&n| n != 0)
}
impl GraphicsPrefs {
    /// Seed edits from the visible settings, including the two values held by Auto.
    fn working_copy(&self) -> String {
        if self.choice == Choice::Custom {
            return self.custom.clone().expect("active custom");
        }
        // Keep unknown extension fields, but replace every known quality field.
        let mut o = self.custom.as_deref().and_then(object).unwrap_or_else(|| object("{}").unwrap());
        o.spread(&object(&custom_from(self.tier())).unwrap());
        o.set("baseTier", raw(&format!("\"{}\"", self.tier().as_str()))).unwrap();
        if self.choice == Choice::Auto && let Some(a) = self.runtime_auto {
            o.set("aniso", raw(&f64::from_bits(a.aniso).to_string())).unwrap();
            o.set("lampMap", raw(&a.lamp_map.to_string())).unwrap();
        }
        o.encode()
    }
    pub fn save_preset(&mut self, store: &mut impl Storage) -> PersistenceOutcome {
        if self.effective().is_err() || store.set_item("savedQuality", &self.working_copy()).is_err() {
            return PersistenceOutcome::Failed;
        }
        self.has_preset = true;
        PersistenceOutcome::Stored
    }
    /// Loading is a candidate until all rendering and simulation owners accept it.
    pub fn preset_candidate(&self, store: &impl Storage) -> Result<Self, &'static str> {
        let saved = read(store, "savedQuality").and_then(|v| load_custom(&v)).ok_or("Missing saved preset")?;
        let mut next = self.clone();
        next.custom = Some(saved);
        next.choice = Choice::Custom;
        next.refresh();
        next.effective()?;
        Ok(next)
    }

    /// Preflight the exact Source tier plus Auto's two installed-value holds.
    /// This does not admit a device, start a policy or write any preference.
    pub fn admit_auto_session(&mut self,inputs:Effective,active_half:bool)->Result<(),&'static str>{
        if self.choice!=Choice::Auto{return Err("Auto session requires canonical Auto choice");}
        let mut expected=inputs.tier.settings();expected.aniso=inputs.aniso;expected.lamp_map=inputs.lamp_map;
        if expected!=inputs||!inputs.aniso.is_finite()||inputs.lamp_map==0{return Err("not an authenticated Source Auto tier");}
        self.runtime_auto=Some(RuntimeAuto{tier:inputs.tier,aniso:inputs.aniso.to_bits(),lamp_map:inputs.lamp_map,half:active_half});self.refresh();Ok(())
    }
    pub const fn has_auto_session(&self)->bool{self.runtime_auto.is_some()}
    /// Source Graphics.set for the finite manual choices. The host must stage
    /// every effective consumer before calling edit_manual_choice; Auto's
    /// measured-frame policy has a separate owner and is deliberately refused.
    pub fn with_manual_choice(&self,choice:Choice)->Result<Self,&'static str>{
        if choice==Choice::Auto{return Err("Source Auto frame policy is not installed");}
        let mut next=self.clone();
        if choice==Choice::Custom&&next.custom.is_none(){next.custom=Some(custom_from(self.tier()));}
        next.choice=choice;next.refresh();Ok(next)
    }
    /// Source set writes ONLY `graphics`. Entering Custom for the first time
    /// makes its in-memory copy from the previous tier; only a subsequent
    /// setCustom writes `graphicsCustom`. Existing opaque Custom is untouched.
    pub fn edit_manual_choice(&mut self,choice:Choice,store:&mut impl Storage)->PersistenceOutcome{
        let Ok(next)=self.with_manual_choice(choice)else{return PersistenceOutcome::Failed;};
        self.accept_manual_choice(next,store)
    }
    /// Move the host's already validated/prepaid candidate after its atomic
    /// publication. No Custom copy/allocation is needed at that boundary.
    pub fn accept_manual_choice(&mut self,next:Self,store:&mut impl Storage)->PersistenceOutcome{
        if next.choice==Choice::Auto{return PersistenceOutcome::Failed;}
        let choice=next.choice;
        *self=next;
        if store.set_item("graphics",choice.as_str()).is_ok(){PersistenceOutcome::Stored}else{PersistenceOutcome::Failed}
    }
    /// Apply constructor arguments before any resource owners capture their tier.
    /// No settings write occurs until an explicit edit in this session.
    pub fn apply_launch(&mut self, choice:Option<Choice>, water:Option<bool>) {
        if let Some(choice)=choice {
            self.choice=choice;
            self.runtime_auto=None;
            if choice==Choice::Custom && self.custom.is_none(){
                self.custom=Some(custom_from(Tier::Ultra));
            }
        }
        if let Some(on)=water {self.water=Some(on);}
        self.refresh();
    }
    pub fn load(store: &impl Storage) -> Self {
        let choice = read(store, "graphics")
            .as_deref()
            .and_then(Choice::parse)
            .unwrap_or(Choice::Auto);
        let mut custom = read(store, "graphicsCustom")
            .as_deref()
            .and_then(load_custom);
        // Source constructor: Custom chosen with nothing saved starts at Ultra.
        if choice == Choice::Custom && custom.is_none() {
            custom = Some(custom_from(Tier::Ultra));
        }
        let mut prefs = Self {
            choice,
            render_scale: read(store, "renderScale").and_then(|v| v.parse().ok())
                .filter(|&i| scale_percent(i).is_some()).unwrap_or_default(),
            has_preset: read(store, "savedQuality").is_some_and(|v| load_custom(&v).is_some()),
            custom,
            reflections: read(store, "reflections")
                .as_deref()
                .and_then(Reflections::parse)
                .unwrap_or(Reflections::Lights),
            water: read(store, "water")
                .filter(|w| !w.is_empty())
                .map(|w| w == "on"),
            ..Self::default()
        };
        prefs.refresh();
        prefs
    }
    fn refresh(&mut self) {
        self.custom_tier = self.custom.as_deref().and_then(object)
            .and_then(|o| json::string(o.get("baseTier")?.get()))
            .and_then(|name| Choice::parse(&name)).and_then(Choice::tier);
        self.above=self.choice==Choice::Custom && self.custom.as_deref().and_then(object).is_some_and(|o|truthy(o.get("above")));
        self.look=match (self.choice,self.custom.as_deref()){
            (Choice::Custom,Some(custom))=>object(custom).is_some_and(|o|truthy(o.get("look"))),
            _=>self.tier()!=Tier::Lowest,
        };
        self.drawn = match (self.choice, self.custom.as_deref()) {
            (Choice::Custom, Some(custom)) => custom_drawn(custom),
            _ => Drawn {
                glow: self.tier().glow(),
                ao: 0,
            },
        };
    }
    /// Keep the tier that seeded an edit. Older Custom records default to Ultra.
    pub fn tier(&self) -> Tier {
        match self.choice {
            Choice::Custom => self.custom_tier.unwrap_or(Tier::Ultra),
            Choice::Auto => self.runtime_auto.map_or(AUTO_TIER,|a|a.tier),
            fixed => fixed.tier().expect("a fixed level"),
        }
    }
    /// Source settings(): Custom's own glow and AO while Custom is chosen,
    /// else the level's (every level's AO is 0).
    pub fn drawn(&self) -> Drawn {
        self.drawn
    }
    /// Source `water`: the player's choice, else waves on every level but Lowest.
    /// Admission/change only. Invalid or unsupported stored Custom values are
    /// explicit refusals; opaque Source preferences are never rewritten here.
    pub fn effective(&self)->Result<Effective,&'static str>{
        if self.choice!=Choice::Custom{
            let mut effective=self.tier().settings();
            if self.choice==Choice::Auto&&let Some(a)=self.runtime_auto{effective.aniso=f64::from_bits(a.aniso);effective.lamp_map=a.lamp_map;}
            return Ok(effective);
        }
        let o=object(self.custom.as_deref().ok_or("Source Custom is absent")?).ok_or("Source Custom is not an object")?;
        let mut values=["";17];for (i,key) in SETTINGS_KEYS.iter().enumerate(){values[i]=o.get(key).ok_or("Source Custom field absent")?.get();}
        let mut e=Effective::decode(&values,self.tier())?;
        e.post=truthy(o.get("post"));e.ao=ao_level(o.get("ao"));e.probe=truthy(o.get("probe"));e.canopy=truthy(o.get("canopy"));e.street_detail=truthy(o.get("streetDetail"));e.close_relief=truthy(o.get("closeRelief"));e.soft_shadows=truthy(o.get("softShadows"));
        e.street=Street::from_source(&json::string(o.get("street").ok_or("Source street tier absent")?.get()).ok_or("Source street tier type")?).ok_or("Source street tier unsupported")?;
        e.ground_fine=number(o.get("ground"));
        if !e.ground_fine.is_finite()||e.ground_fine<=0.{return Err("Source Custom ground spacing unsupported");}
        if [e.max_ratio,e.shadow_blur,e.crowd,e.traffic,e.view,e.aniso,e.ground_fine,e.ground_flat].into_iter().any(|v|!v.is_finite()){return Err("Source Custom nonfinite control");}
        Ok(e)
    }
    pub const fn look(&self)->bool{self.look}
    pub fn water_effective(&self)->bool{self.look&&self.water()}
    pub fn water(&self) -> bool {
        self.water.unwrap_or(self.tier() != Tier::Lowest)
    }
    /// Custom as the game holds it (for status), if there is one.
    /// Source sizes Crowd from saved Custom even under a different preset.
    pub fn saved_crowd_at_start(&self)->Result<Option<f64>,&'static str>{
        let Some(text)=self.custom.as_deref()else{return Ok(None);};
        let o=object(text).ok_or("Source saved Custom object")?;let n=number(o.get("crowd"));
        if !n.is_finite()||n<0.{return Err("Source saved Custom crowd room");}Ok(Some(n))
    }
    pub fn with_population(&self,edit:PopulationEdit)->Result<Self,&'static str>{
        if !edit.valid(){return Err("Source population factor");}
        let mut next=self.clone();next.custom_memory(CustomEdit::default());
        let mut o=object(next.custom.as_deref().expect("Custom exists")).expect("held Source Custom");
        let key=match edit.kind{PopulationKind::Crowd=>"crowd",PopulationKind::Traffic=>"traffic"};
        o.set(key,raw(&edit.factor().to_string())).expect("Source population key");next.custom=Some(o.encode());next.refresh();Ok(next)
    }
    pub fn edit_population(&mut self,edit:PopulationEdit,store:&mut impl Storage)->PersistenceOutcome{
        let Ok(next)=self.with_population(edit)else{return PersistenceOutcome::Failed;};let switched=self.choice!=Choice::Custom;*self=next;
        let chosen=!switched||store.set_item("graphics",Choice::Custom.as_str()).is_ok();
        let written=json::normalize_numbers(self.custom.as_deref().unwrap(),LIMITS).is_ok_and(|text|store.set_item("graphicsCustom",&text).is_ok());
        if chosen&&written{PersistenceOutcome::Stored}else{PersistenceOutcome::Failed}
    }
    pub fn custom(&self) -> Option<&str> {
        self.custom.as_deref()
    }
    /// What `edit_custom` would leave in memory, without writing: a host
    /// prepares the effect first and only then commits.
    pub fn with_custom(&self, change: CustomEdit) -> Self {
        let mut next = self.clone();
        next.custom_memory(change);
        next
    }
    /// Returns whether the choice moved to Custom.
    fn custom_memory(&mut self, change: CustomEdit) -> bool {
        let switched = self.choice != Choice::Custom;
        if switched {
            self.custom = Some(self.working_copy());
            self.choice = Choice::Custom;
        }
        let mut o = object(self.custom.as_deref().expect("Custom exists"))
            .expect("held Custom is an object");
        if let Some(post) = change.post {
            o.set("post", raw(if post { "true" } else { "false" }))
                .expect("plain key");
        }
        if let Some(ao) = change.ao {
            o.set("ao", raw(&ao.min(3).to_string())).expect("plain key");
        }
        self.custom = Some(o.encode());
        self.refresh();
        switched
    }
    /// Source setCustom: set('custom') when another level was chosen (memory,
    /// its caught `graphics` write), then Custom merged with the change
    /// (memory, its caught `graphicsCustom` write of JSON.stringify(custom)).
    pub fn edit_custom(
        &mut self,
        change: CustomEdit,
        store: &mut impl Storage,
    ) -> PersistenceOutcome {
        let switched = self.custom_memory(change);
        let chosen = !switched || store.set_item("graphics", Choice::Custom.as_str()).is_ok();
        let custom = self.custom.as_deref().expect("Custom exists");
        let written = json::normalize_numbers(custom, LIMITS)
            .is_ok_and(|text| store.set_item("graphicsCustom", &text).is_ok());
        if chosen && written {
            PersistenceOutcome::Stored
        } else {
            PersistenceOutcome::Failed
        }
    }
    pub fn with_light_fx(&self,on:bool)->Self{let mut next=self.clone();next.light_fx_memory(on);next}
    fn light_fx_memory(&mut self,on:bool)->bool{let switched=self.custom_memory(CustomEdit::default());let mut o=object(self.custom.as_deref().expect("Custom exists")).expect("held Source Custom");o.set("lights",raw(if on{"true"}else{"false"})).expect("Source lights key");self.custom=Some(o.encode());self.refresh();switched}
    pub fn edit_light_fx(&mut self,on:bool,store:&mut impl Storage)->PersistenceOutcome{let switched=self.light_fx_memory(on);let chosen=!switched||store.set_item("graphics",Choice::Custom.as_str()).is_ok();let written=json::normalize_numbers(self.custom.as_deref().unwrap(),LIMITS).is_ok_and(|text|store.set_item("graphicsCustom",&text).is_ok());if chosen&&written{PersistenceOutcome::Stored}else{PersistenceOutcome::Failed}}
    pub fn with_canopy(&self,on:bool)->Self{let mut next=self.clone();next.canopy_memory(on);next}
    fn canopy_memory(&mut self,on:bool)->bool{
        let switched=self.custom_memory(CustomEdit::default());let mut o=object(self.custom.as_deref().expect("Custom exists")).expect("held Source Custom");
        o.set("canopy",raw(if on{"true"}else{"false"})).expect("Source canopy key");self.custom=Some(o.encode());self.refresh();switched
    }
    pub fn edit_canopy(&mut self,on:bool,store:&mut impl Storage)->PersistenceOutcome{
        let switched=self.canopy_memory(on);let chosen=!switched||store.set_item("graphics",Choice::Custom.as_str()).is_ok();
        let written=json::normalize_numbers(self.custom.as_deref().unwrap(),LIMITS).is_ok_and(|text|store.set_item("graphicsCustom",&text).is_ok());
        if chosen&&written{PersistenceOutcome::Stored}else{PersistenceOutcome::Failed}
    }
    pub fn with_roof(&self,change:RoofEdit)->Self{let mut next=self.clone();next.roof_memory(change);next}
    fn roof_memory(&mut self,change:RoofEdit)->bool{
        let switched=self.custom_memory(CustomEdit::default());let mut o=object(self.custom.as_deref().expect("Custom exists")).expect("held Source Custom");
        let(key,on)=match change{RoofEdit::Detail(on)=>("roofs",on),RoofEdit::Clutter(on)=>("clutter",on)};
        o.set(key,raw(if on{"true"}else{"false"})).expect("Source roof key");self.custom=Some(o.encode());self.refresh();switched
    }
    pub fn edit_roof(&mut self,change:RoofEdit,store:&mut impl Storage)->PersistenceOutcome{
        let switched=self.roof_memory(change);let chosen=!switched||store.set_item("graphics",Choice::Custom.as_str()).is_ok();
        let written=json::normalize_numbers(self.custom.as_deref().unwrap(),LIMITS).is_ok_and(|text|store.set_item("graphicsCustom",&text).is_ok());
        if chosen&&written{PersistenceOutcome::Stored}else{PersistenceOutcome::Failed}
    }
    pub fn with_ground_fine(&self,fine:u8)->Self{let mut next=self.clone();next.ground_memory(fine);next}
    fn ground_memory(&mut self,fine:u8)->bool{
        let switched=self.custom_memory(CustomEdit::default());
        let mut o=object(self.custom.as_deref().expect("Custom exists")).expect("held Source Custom");
        o.set("ground",raw(&fine.to_string())).expect("Source ground key");self.custom=Some(o.encode());self.refresh();switched
    }
    pub fn edit_ground_fine(&mut self,fine:u8,store:&mut impl Storage)->PersistenceOutcome{
        if !GROUND_FINE_CHIPS.contains(&fine){return PersistenceOutcome::Failed;}
        let switched=self.ground_memory(fine);let chosen=!switched||store.set_item("graphics",Choice::Custom.as_str()).is_ok();
        let written=json::normalize_numbers(self.custom.as_deref().unwrap(),LIMITS).is_ok_and(|text|store.set_item("graphicsCustom",&text).is_ok());
        if chosen&&written{PersistenceOutcome::Stored}else{PersistenceOutcome::Failed}
    }
    pub fn with_look(&self,on:bool)->Self{let mut next=self.clone();next.look_memory(on);next}
    fn look_memory(&mut self,on:bool)->bool{
        let switched=self.custom_memory(CustomEdit::default());
        let mut o=object(self.custom.as_deref().expect("Custom exists")).expect("held Source Custom");
        o.set("look",raw(if on{"true"}else{"false"})).expect("Source look key");self.custom=Some(o.encode());self.refresh();switched
    }
    pub fn edit_look(&mut self,on:bool,store:&mut impl Storage)->PersistenceOutcome{
        let switched=self.look_memory(on);let chosen=!switched||store.set_item("graphics",Choice::Custom.as_str()).is_ok();
        let written=json::normalize_numbers(self.custom.as_deref().unwrap(),LIMITS).is_ok_and(|text|store.set_item("graphicsCustom",&text).is_ok());
        if chosen&&written{PersistenceOutcome::Stored}else{PersistenceOutcome::Failed}
    }
    /// settings.ts Detailed models up close changes only Custom.street. In
    /// particular the separate ground mesh and view distance remain intact.
    pub fn with_street_models(&self, chip: u8) -> Result<Self, &'static str> {
        let key = STREETS.get(usize::from(chip)).ok_or("Source street model chip")?;
        let mut next = self.clone();
        next.custom_memory(CustomEdit::default());
        let mut o = object(next.custom.as_deref().ok_or("Source Custom absent")?)
            .ok_or("Source Custom object")?;
        o.set("street", raw(&format!("\"{key}\""))).map_err(|_|"Source street preference")?;
        next.custom = Some(o.encode());
        next.refresh();
        Ok(next)
    }
    pub fn with_view_distance(&self,chip:u8)->Result<Self,&'static str>{
        let distance=VIEW_DISTANCE_CHIPS.get(usize::from(chip)).ok_or("Source street distance chip")?;
        let mut next=self.clone();next.custom_memory(CustomEdit::default());
        let mut o=object(next.custom.as_deref().expect("Custom exists")).expect("held Source Custom");
        o.set("view",raw(&distance.to_string())).expect("Source view key");next.custom=Some(o.encode());next.refresh();Ok(next)
    }
    pub fn edit_view_distance(&mut self,chip:u8,store:&mut impl Storage)->PersistenceOutcome{
        let Ok(next)=self.with_view_distance(chip)else{return PersistenceOutcome::Failed;};
        self.accept_custom_candidate(next,store)
    }
    /// Publish an already prepared setCustom candidate only after its consumers accept it.
    pub fn accept_custom_candidate(&mut self, next:Self, store:&mut impl Storage)->PersistenceOutcome {
        if next.choice!=Choice::Custom || next.custom.is_none() {return PersistenceOutcome::Failed;}
        let switched=self.choice!=Choice::Custom;
        *self=next;
        let chosen=!switched||store.set_item("graphics",Choice::Custom.as_str()).is_ok();
        let written=json::normalize_numbers(self.custom.as_deref().unwrap(),LIMITS).is_ok_and(|text|store.set_item("graphicsCustom",&text).is_ok());
        if chosen&&written{PersistenceOutcome::Stored}else{PersistenceOutcome::Failed}
    }
    pub fn with_close_relief(&self,on:bool)->Self{let mut next=self.clone();next.close_relief_memory(on);next}
    fn close_relief_memory(&mut self,on:bool)->bool{
        let switched=self.custom_memory(CustomEdit::default());
        let mut o=object(self.custom.as_deref().expect("Custom exists")).expect("held Source Custom");
        o.set("closeRelief",raw(if on{"true"}else{"false"})).expect("Source closeRelief key");
        self.custom=Some(o.encode());self.refresh();switched
    }
    pub fn edit_close_relief(&mut self,on:bool,store:&mut impl Storage)->PersistenceOutcome{
        let switched=self.close_relief_memory(on);let chosen=!switched||store.set_item("graphics",Choice::Custom.as_str()).is_ok();
        let written=json::normalize_numbers(self.custom.as_deref().unwrap(),LIMITS).is_ok_and(|text|store.set_item("graphicsCustom",&text).is_ok());
        if chosen&&written{PersistenceOutcome::Stored}else{PersistenceOutcome::Failed}
    }
    pub const fn above(&self)->bool { self.above }
    pub fn with_above(&self,on:bool)->Self {
        let mut next=self.clone();
        next.model_detail_memory("above",on);
        next
    }
    pub fn edit_above(&mut self,on:bool,store:&mut impl Storage)->PersistenceOutcome {
        self.edit_model_detail("above",on,store)
    }
    pub fn with_street_detail(&self,on:bool)->Self{let mut next=self.clone();next.model_detail_memory("streetDetail",on);next}
    fn model_detail_memory(&mut self,key:&str,on:bool)->bool{
        let switched=self.custom_memory(CustomEdit::default());
        let mut o=object(self.custom.as_deref().expect("Custom exists")).expect("held Source Custom");
        o.set(key,raw(if on{"true"}else{"false"})).expect("Source detail key");
        self.custom=Some(o.encode());self.refresh();switched
    }
    pub fn edit_street_detail(&mut self,on:bool,store:&mut impl Storage)->PersistenceOutcome{
        self.edit_model_detail("streetDetail",on,store)
    }
    fn edit_model_detail(&mut self,key:&str,on:bool,store:&mut impl Storage)->PersistenceOutcome {
        let switched=self.model_detail_memory(key,on);let chosen=!switched||store.set_item("graphics",Choice::Custom.as_str()).is_ok();
        let written=json::normalize_numbers(self.custom.as_deref().unwrap(),LIMITS).is_ok_and(|text|store.set_item("graphicsCustom",&text).is_ok());
        if chosen&&written{PersistenceOutcome::Stored}else{PersistenceOutcome::Failed}
    }
    /// textureQuality.ts savedHalf(), independent of unprepared live controls.
    pub fn textures_at_start(&self)->bool{self.choice==Choice::Lowest||(self.choice==Choice::Custom&&self.texture_choice()==Some(true))}
    pub fn texture_choice(&self)->Option<bool>{
        if self.choice!=Choice::Custom{return Some(self.choice==Choice::Lowest);}
        let o=object(self.custom.as_deref()?)?;match json::string(o.get("textures")?.get())?.as_str(){"half"=>Some(true),"full"=>Some(false),_=>None}
    }
    pub fn with_textures(&self,half:bool)->Self{let mut next=self.clone();next.textures_memory(half);next}
    fn textures_memory(&mut self,half:bool)->bool{let switched=self.custom_memory(CustomEdit::default());let mut o=object(self.custom.as_deref().expect("Custom exists")).expect("held Source Custom");o.set("textures",raw(if half{r#""half""#}else{r#""full""#})).expect("Source textures key");self.custom=Some(o.encode());self.refresh();switched}
    pub fn edit_textures(&mut self,half:bool,store:&mut impl Storage)->PersistenceOutcome{let switched=self.textures_memory(half);let chosen=!switched||store.set_item("graphics",Choice::Custom.as_str()).is_ok();let written=json::normalize_numbers(self.custom.as_deref().unwrap(),LIMITS).is_ok_and(|text|store.set_item("graphicsCustom",&text).is_ok());if chosen&&written{PersistenceOutcome::Stored}else{PersistenceOutcome::Failed}}
    pub fn with_sharpness(&self,chip:u8)->Result<Self,&'static str>{let mut next=self.clone();next.sharpness_memory(chip)?;Ok(next)}
    pub fn with_probe(&self,on:bool)->Self{let mut next=self.clone();next.probe_memory(on);next}
    fn probe_memory(&mut self,on:bool)->bool{let switched=self.custom_memory(CustomEdit::default());let mut o=object(self.custom.as_deref().expect("Custom exists")).expect("held Source Custom");o.set("probe",raw(if on{"true"}else{"false"})).expect("Source probe key");self.custom=Some(o.encode());self.refresh();switched}
    pub fn edit_probe(&mut self,on:bool,store:&mut impl Storage)->PersistenceOutcome{let switched=self.probe_memory(on);let chosen=!switched||store.set_item("graphics",Choice::Custom.as_str()).is_ok();let written=json::normalize_numbers(self.custom.as_deref().unwrap(),LIMITS).is_ok_and(|text|store.set_item("graphicsCustom",&text).is_ok());if chosen&&written{PersistenceOutcome::Stored}else{PersistenceOutcome::Failed}}
    pub fn with_people_shadows(&self,simple:bool)->Self{let mut next=self.clone();next.people_shadows_memory(simple);next}
    fn people_shadows_memory(&mut self,simple:bool)->bool{let switched=self.custom_memory(CustomEdit::default());let mut o=object(self.custom.as_deref().expect("Custom exists")).expect("held Source Custom");o.set("people",raw(if simple{r#""simple""#}else{r#""full""#})).expect("Source people shadow key");self.custom=Some(o.encode());self.refresh();switched}
    pub fn edit_people_shadows(&mut self,simple:bool,store:&mut impl Storage)->PersistenceOutcome{let switched=self.people_shadows_memory(simple);let chosen=!switched||store.set_item("graphics",Choice::Custom.as_str()).is_ok();let written=json::normalize_numbers(self.custom.as_deref().unwrap(),LIMITS).is_ok_and(|text|store.set_item("graphicsCustom",&text).is_ok());if chosen&&written{PersistenceOutcome::Stored}else{PersistenceOutcome::Failed}}
    pub fn with_samples(&self,samples:u32)->Result<Self,&'static str>{let mut next=self.clone();next.samples_memory(samples)?;Ok(next)}
    fn samples_memory(&mut self,samples:u32)->Result<bool,&'static str>{
        if !matches!(samples,0|4){return Err("Source samples must be Off or 4x");}
        let switched=self.custom_memory(CustomEdit::default());
        let mut o=object(self.custom.as_deref().expect("Custom exists")).expect("held Source Custom");
        o.set("samples",raw(&samples.to_string())).expect("Source samples key");self.custom=Some(o.encode());self.refresh();Ok(switched)
    }
    pub fn edit_samples(&mut self,samples:u32,store:&mut impl Storage)->PersistenceOutcome{
        let Ok(switched)=self.samples_memory(samples)else{return PersistenceOutcome::Failed;};
        let chosen=!switched||store.set_item("graphics",Choice::Custom.as_str()).is_ok();
        let written=json::normalize_numbers(self.custom.as_deref().unwrap(),LIMITS).is_ok_and(|text|store.set_item("graphicsCustom",&text).is_ok());
        if chosen&&written{PersistenceOutcome::Stored}else{PersistenceOutcome::Failed}
    }
    fn sharpness_memory(&mut self, chip: u8) -> Result<(), &'static str> {
        if usize::from(chip) >= SCALES.len() { return Err("Invalid render scale"); }
        self.render_scale = chip;
        Ok(())
    }
    pub fn edit_sharpness(&mut self, chip: u8, store: &mut impl Storage) -> PersistenceOutcome {
        if self.sharpness_memory(chip).is_ok() && store.set_item("renderScale", &chip.to_string()).is_ok() {
            PersistenceOutcome::Stored
        } else { PersistenceOutcome::Failed }
    }
    pub fn with_filtering(&self,chip:u8)->Result<Self,&'static str>{let mut next=self.clone();next.filtering_memory(chip)?;Ok(next)}
    fn filtering_memory(&mut self,chip:u8)->Result<bool,&'static str>{
        let scale=*FILTERING_CHIPS.get(usize::from(chip)).ok_or("Source filtering chip")?;
        let switched=self.custom_memory(CustomEdit::default());
        let mut o=object(self.custom.as_deref().expect("Custom exists")).expect("held Source Custom");
        o.set("aniso",raw(&scale.to_string())).expect("Source filtering key");self.custom=Some(o.encode());self.refresh();Ok(switched)
    }
    pub fn edit_filtering(&mut self,chip:u8,store:&mut impl Storage)->PersistenceOutcome{
        let Ok(switched)=self.filtering_memory(chip)else{return PersistenceOutcome::Failed;};
        let chosen=!switched||store.set_item("graphics",Choice::Custom.as_str()).is_ok();
        let written=json::normalize_numbers(self.custom.as_deref().unwrap(),LIMITS).is_ok_and(|text|store.set_item("graphicsCustom",&text).is_ok());
        if chosen&&written{PersistenceOutcome::Stored}else{PersistenceOutcome::Failed}
    }
    pub fn with_shadow(&self,edit:ShadowEdit)->Self{let mut next=self.clone();next.shadow_memory(edit);next}
    fn shadow_memory(&mut self,edit:ShadowEdit)->bool{
        let switched=self.custom_memory(CustomEdit::default());
        let mut o=object(self.custom.as_deref().expect("Custom exists")).expect("held Source Custom");
        let mut set=|key,value:String|{o.set(key,raw(&value)).expect("Source shadow key");};
        match edit{
            ShadowEdit::SunSize(n)=>set("shadowSize",n.to_string()),
            ShadowEdit::Edges{blur,soft}=>{set("shadowBlur",blur.to_string());set("softShadows",soft.to_string());},
            ShadowEdit::EveryFrame(on)=>set("sunEveryFrame",on.to_string()),
            ShadowEdit::LampSize(n)=>set("lampMap",n.to_string()),ShadowEdit::LampLevel(n)=>set("cars",n.to_string()),
        }
        self.custom=Some(o.encode());self.refresh();switched
    }
    pub fn edit_shadow(&mut self,edit:ShadowEdit,store:&mut impl Storage)->PersistenceOutcome{
        let switched=self.shadow_memory(edit);
        let chosen=!switched||store.set_item("graphics",Choice::Custom.as_str()).is_ok();
        let written=json::normalize_numbers(self.custom.as_deref().unwrap(),LIMITS).is_ok_and(|text|store.set_item("graphicsCustom",&text).is_ok());
        if chosen&&written{PersistenceOutcome::Stored}else{PersistenceOutcome::Failed}
    }
    /// Source setReflections: memory first, then its caught write.
    pub fn set_reflections(
        &mut self,
        r: Reflections,
        store: &mut impl Storage,
    ) -> PersistenceOutcome {
        self.reflections = r;
        if store.set_item("reflections", r.as_str()).is_ok() {
            PersistenceOutcome::Stored
        } else {
            PersistenceOutcome::Failed
        }
    }
    /// Source Graphics.setWater: memory first, then its caught on/off write.
    /// Hosts call this only after the actual prepared-water owner accepted it.
    pub fn set_water(&mut self,on:bool,store:&mut impl Storage)->PersistenceOutcome{
        self.water=Some(on);
        if store.set_item("water",if on{"on"}else{"off"}).is_ok(){PersistenceOutcome::Stored}else{PersistenceOutcome::Failed}
    }
}

#[cfg(test)]
#[path = "graphics/tests.rs"]
mod tests;
