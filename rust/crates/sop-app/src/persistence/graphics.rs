//! Source graphics.ts preference keys: `graphics` (the level), `graphicsCustom`
//! (Custom's own settings, one JSON object), `reflections` (Settings > Wet
//! streets) and `water`. Preference data and Source's caught writes only: what
//! a host draws from them is its own business (native: PostState and
//! ReflectionState through their owners). Nothing here touches a game save.
use super::preferences::PersistenceOutcome;
use super::{DecodeLimits, Storage, json};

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

/// graphics.ts REFLECTIONS order (the Settings chips).
pub const REFLECTIONS: [Reflections; 3] =
    [Reflections::None, Reflections::Lights, Reflections::Mirror];
/// Where Source Auto starts on a screen without touch whose graphics chip is
/// not in AUTO_START (autoStart: 'high'). A Rust host has no AutoTier frame
/// stepping yet, so Auto stays here.
pub const AUTO_TIER: Tier = Tier::High;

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
}

const LIMITS: DecodeLimits = DecodeLimits {
    max_bytes: 64 * 1024,
    max_depth: 64,
    max_members: 1024,
};

/// What the post chain draws from the graphics choice: Source POST.value
/// (`post`) and POST.aoValue (`ao`, 0..3).
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize)]
pub struct Drawn {
    pub glow: bool,
    pub ao: u8,
}
/// Part of Custom's settings (settings.ts CUSTOM rows) for setCustom.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct CustomEdit {
    /// 'Glow round bright lights'.
    pub post: Option<bool>,
    /// 'AO (shade in corners and under cars)': 0 Off, 1 Light, 2 Medium, 3 Strong.
    pub ao: Option<u8>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GraphicsPrefs {
    /// Source savedChoice: the stored `graphics`, else Auto (a Rust host has
    /// no `?graphics`). An unknown stored value reads Auto and stays on disk.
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
}
impl Default for GraphicsPrefs {
    fn default() -> Self {
        Self {
            choice: Choice::Auto,
            custom: None,
            reflections: Reflections::Lights,
            water: None,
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

impl GraphicsPrefs {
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
        self.drawn = match (self.choice, self.custom.as_deref()) {
            (Choice::Custom, Some(custom)) => custom_drawn(custom),
            _ => Drawn {
                glow: self.tier().glow(),
                ao: 0,
            },
        };
    }
    /// Source `tier`: Custom draws as Ultra, Auto at Auto's level.
    pub fn tier(&self) -> Tier {
        match self.choice {
            Choice::Custom => Tier::Ultra,
            Choice::Auto => AUTO_TIER,
            fixed => fixed.tier().expect("a fixed level"),
        }
    }
    /// Source settings(): Custom's own glow and AO while Custom is chosen,
    /// else the level's (every level's AO is 0).
    pub fn drawn(&self) -> Drawn {
        self.drawn
    }
    /// Source `water`: the player's choice, else waves on every level but Lowest.
    pub fn water(&self) -> bool {
        self.water.unwrap_or(self.tier() != Tier::Lowest)
    }
    /// Custom as the game holds it (for status), if there is one.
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
            // set('custom'): the first time, from the level being drawn.
            if self.custom.is_none() {
                self.custom = Some(custom_from(self.tier()));
            }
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
}

#[cfg(test)]
#[path = "graphics/tests.rs"]
mod tests;
