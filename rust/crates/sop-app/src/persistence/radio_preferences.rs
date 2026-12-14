//! Source station exclusions/distribution. No native UI or radio/network backend.
use super::{DecodeError, DecodeLimits, Storage, json, preferences::PersistenceOutcome};
use serde_json::value::RawValue;
pub const KEY: &str = "radio-preferences";
pub const MAX_BYTES: usize = 65536;
pub const MAX_BLOCKED: usize = 4096;
pub const MAX_STRING_UNITS: usize = 4096;
pub const MAX_LISTENERS: usize = 8;
pub const STATION_IDS: [&str; 10] = [
    "wave", "beat", "hit80", "hit90", "oldies", "kiss", "evropa2", "casrock", "vltava", "paradise",
];
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Distribution {
    Random,
    Audience,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Policy {
    pub allowed: [bool; 10],
    pub distribution: Distribution,
}
impl Default for Policy {
    fn default() -> Self {
        Self {
            allowed: [true; 10],
            distribution: Distribution::Random,
        }
    }
}
impl Policy {
    pub fn allows(self, index: i32) -> bool {
        usize::try_from(index)
            .ok()
            .and_then(|i| self.allowed.get(i))
            .copied()
            .unwrap_or(false)
    }
    pub(crate) fn weight(self, index: usize) -> f64 {
        if self.distribution == Distribution::Random {
            1.
        } else {
            [38., 277., 38., 38., 38., 500., 668., 38., 42., 38.][index]
        }
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ListenerId(pub u64);
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ResourceError {
    Bytes,
    DepthOrMembers,
    Blocked,
    String,
    Listeners,
    Full,
    Generation,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LoadError {
    Resource(ResourceError),
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EditError {
    Resource(ResourceError),
}
#[derive(Clone, Copy, Debug)]
pub enum Change<'a> {
    Allowed { id: &'a str, allowed: bool },
    AllowedUnits { id: &'a [u16], allowed: bool },
    Distribution(Distribution),
}
/// Admission reserves ALL listener effects before the first memory/store write.
/// Notifications cannot throw, register/reenter or allocate unreserved resources.
pub trait PolicyEffects {
    type Permit;
    fn prepare_change(
        &mut self,
        policy: Policy,
        listeners: &[ListenerId],
    ) -> Result<Self::Permit, ResourceError>;
    fn notify(&mut self, permit: &mut Self::Permit, listener: ListenerId, policy: Policy);
}
#[derive(Clone)]
struct Blocked {
    raw: Box<RawValue>,
    units: Vec<u16>,
}
pub struct RadioPreferences {
    blocked: Vec<Blocked>,
    distribution: Distribution,
    listeners: Vec<ListenerId>,
}
impl Default for RadioPreferences {
    fn default() -> Self {
        Self {
            blocked: Vec::new(),
            distribution: Distribution::Random,
            listeners: Vec::new(),
        }
    }
}
fn limits() -> DecodeLimits {
    DecodeLimits {
        max_bytes: MAX_BYTES,
        max_depth: 256,
        max_members: 4096,
    }
}
fn resource(e: DecodeError) -> ResourceError {
    match e {
        DecodeError::ResourceLimit => ResourceError::DepthOrMembers,
        _ => unreachable!("validated bounded raw JSON"),
    }
}
// Syntax was already validated by RawValue. Bound ALL opaque containers and
// strings too, without constructing or recursively dropping a serde Value.
fn shape_bounds(raw: &str) -> Result<(), ResourceError> {
    let b = raw.as_bytes();
    let mut counts = [0usize; 256];
    let mut depth = 0;
    let mut i = 0;
    while i < b.len() {
        match b[i] {
            b' ' | b'\n' | b'\r' | b'\t' => {}
            b'}' | b']' => {
                depth -= 1;
            }
            b',' => {
                counts[depth - 1] += 1;
                if counts[depth - 1] > 4096 {
                    return Err(ResourceError::DepthOrMembers);
                }
            }
            token => {
                if depth > 0 && counts[depth - 1] == 0 {
                    counts[depth - 1] = 1;
                }
                if matches!(token, b'{' | b'[') {
                    if depth == 256 {
                        return Err(ResourceError::DepthOrMembers);
                    }
                    counts[depth] = 0;
                    depth += 1;
                } else if token == b'"' {
                    let start = i;
                    i += 1;
                    while b[i] != b'"' {
                        if b[i] == b'\\' {
                            i += 1;
                        }
                        i += 1;
                    }
                    if json::string_units(&raw[start..=i]).len() > MAX_STRING_UNITS {
                        return Err(ResourceError::String);
                    }
                }
            }
        }
        i += 1;
    }
    Ok(())
}
impl RadioPreferences {
    /// Retained owned payload/layout, excluding allocator bookkeeping and
    /// temporary parsing scratch. Used by explicit native context budgets.
    pub fn retained_bytes(&self) -> usize {
        std::mem::size_of::<Self>()
            + self.blocked.capacity() * std::mem::size_of::<Blocked>()
            + self.listeners.capacity() * std::mem::size_of::<ListenerId>()
            + self
                .blocked
                .iter()
                .map(|b| b.units.capacity() * 2 + b.raw.get().len())
                .sum::<usize>()
    }
    /// Source catches storage/JSON failures. Resource refusals remain explicit.
    pub fn load(store: &impl Storage) -> Result<Self, LoadError> {
        let Ok(Some(raw)) = store.get_item(KEY) else {
            return Ok(Self::default());
        };
        Self::parse(&raw)
    }
    pub fn parse(raw: &str) -> Result<Self, LoadError> {
        if raw.len() > MAX_BYTES {
            return Err(LoadError::Resource(ResourceError::Bytes));
        }
        if let Err(e) = json::bounded(raw, limits()) {
            if e == DecodeError::ResourceLimit {
                return Err(LoadError::Resource(ResourceError::DepthOrMembers));
            }
            return Ok(Self::default());
        }
        if json::raw_value(raw.to_owned()).is_err() {
            return Ok(Self::default());
        }
        shape_bounds(raw).map_err(LoadError::Resource)?;
        if !json::is_object(raw.trim()) {
            return Ok(Self::default());
        }
        let object = match json::Object::parse(raw.trim(), limits()) {
            Ok(v) => v,
            Err(DecodeError::ResourceLimit) => {
                return Err(LoadError::Resource(ResourceError::DepthOrMembers));
            }
            Err(_) => return Ok(Self::default()),
        };
        let mut out = Self::default();
        if let Some(array) = object
            .get("blocked")
            .and_then(|r| json::Array::new(r.get(), limits()))
        {
            for raw in array {
                let raw = raw.map_err(|e| LoadError::Resource(resource(e)))?;
                if !json::is_string(raw) {
                    continue;
                }
                let units = json::string_units(raw);
                if units.len() > MAX_STRING_UNITS {
                    return Err(LoadError::Resource(ResourceError::String));
                }
                if out.blocked.len() == MAX_BLOCKED {
                    return Err(LoadError::Resource(ResourceError::Blocked));
                }
                out.blocked.push(Blocked {
                    raw: json::raw_value(raw.to_owned()).expect("validated raw child"),
                    units,
                });
            }
        }
        if object.get("distribution").is_some_and(|r| {
            json::is_string(r.get())
                && json::string_units(r.get()) == "audience".encode_utf16().collect::<Vec<_>>()
        }) {
            out.distribution = Distribution::Audience;
        }
        out.encode().map_err(LoadError::Resource)?;
        Ok(out)
    }
    pub fn policy(&self) -> Policy {
        Policy {
            allowed: STATION_IDS.map(|id| {
                let units: Vec<_> = id.encode_utf16().collect();
                !self.blocked.iter().any(|b| b.units == units)
            }),
            distribution: self.distribution,
        }
    }
    pub fn register(&mut self, listener: ListenerId) -> Result<(), ResourceError> {
        if self.listeners.len() == MAX_LISTENERS {
            return Err(ResourceError::Listeners);
        }
        self.listeners.push(listener);
        Ok(())
    }
    pub fn listener_count(&self) -> usize {
        self.listeners.len()
    }
    /// The actual audio-context owner ended; it must not receive later edits.
    pub fn unregister(&mut self, listener: ListenerId) {
        self.listeners.retain(|id| *id != listener);
    }
    pub fn blocked_units(&self) -> impl ExactSizeIterator<Item = &[u16]> {
        self.blocked.iter().map(|b| b.units.as_slice())
    }
    pub fn encode(&self) -> Result<String, ResourceError> {
        let mut out = String::from("{\"blocked\":[");
        for (i, b) in self.blocked.iter().enumerate() {
            if i > 0 {
                out.push(',');
            }
            out.push_str(b.raw.get());
        }
        out.push_str("],\"distribution\":\"");
        out.push_str(if self.distribution == Distribution::Random {
            "random"
        } else {
            "audience"
        });
        out.push_str("\"}");
        if out.len() > MAX_BYTES {
            Err(ResourceError::Bytes)
        } else {
            Ok(out)
        }
    }
    pub fn edit(
        &mut self,
        change: Change<'_>,
        store: &mut impl Storage,
        effects: &mut impl PolicyEffects,
    ) -> Result<PersistenceOutcome, EditError> {
        self.edit_with_writer(change, effects, usize::MAX, |_, key, text| {
            store.set_item(key, text).is_ok()
        })
    }

    /// A native listener may own the same profile store it reads during notification.
    /// Keep the write between reservation and notification without aliasing the store.
    pub fn edit_with_writer<E: PolicyEffects>(
        &mut self,
        change: Change<'_>,
        effects: &mut E,
        max_retained: usize,
        write: impl FnOnce(&mut E, &str, &str) -> bool,
    ) -> Result<PersistenceOutcome, EditError> {
        let mut candidate = Self {
            blocked: self.blocked.clone(),
            distribution: self.distribution,
            listeners: Vec::new(),
        };
        match change {
            Change::Distribution(v) => candidate.distribution = v,
            Change::Allowed { id, allowed } => {
                if id.encode_utf16().take(MAX_STRING_UNITS + 1).count() > MAX_STRING_UNITS {
                    return Err(EditError::Resource(ResourceError::String));
                }
                let units: Vec<_> = id.encode_utf16().collect();
                candidate.allow_units(&units, allowed)?;
            }
            Change::AllowedUnits { id, allowed } => candidate.allow_units(id, allowed)?,
        }
        if candidate.retained_bytes().saturating_add(
            self.listeners.capacity() * std::mem::size_of::<ListenerId>(),
        ) > max_retained
        {
            return Err(EditError::Resource(ResourceError::Bytes));
        }
        let text = candidate.encode().map_err(EditError::Resource)?;
        let policy = candidate.policy();
        let mut permit = effects
            .prepare_change(policy, &self.listeners)
            .map_err(EditError::Resource)?;
        self.blocked = candidate.blocked;
        self.distribution = candidate.distribution;
        let persistence = if write(effects, KEY, &text) {
            PersistenceOutcome::Stored
        } else {
            PersistenceOutcome::Failed
        };
        for &listener in &self.listeners {
            effects.notify(&mut permit, listener, policy);
        }
        Ok(persistence)
    }
    fn allow_units(&mut self, units: &[u16], allowed: bool) -> Result<(), EditError> {
        if units.len() > MAX_STRING_UNITS {
            return Err(EditError::Resource(ResourceError::String));
        }
        self.blocked.retain(|b| b.units != units);
        if !allowed {
            if self.blocked.len() == MAX_BLOCKED {
                return Err(EditError::Resource(ResourceError::Blocked));
            }
            // Ordinary JSON escapes preserve JS strings, including lone UTF16.
            let mut raw = String::from("\"");
            for c in char::decode_utf16(units.iter().copied()) {
                match c {
                    Ok(c) => match c {
                        '"' => raw.push_str("\\\""),
                        '\\' => raw.push_str("\\\\"),
                        '\u{8}' => raw.push_str("\\b"),
                        '\t' => raw.push_str("\\t"),
                        '\n' => raw.push_str("\\n"),
                        '\u{c}' => raw.push_str("\\f"),
                        '\r' => raw.push_str("\\r"),
                        c if c < '\u{20}' => {
                            use std::fmt::Write;
                            write!(raw, "\\u{:04x}", c as u32).expect("String write");
                        }
                        c => raw.push(c),
                    },
                    Err(e) => {
                        use std::fmt::Write;
                        write!(raw, "\\u{:04x}", e.unpaired_surrogate()).expect("String write");
                    }
                }
            }
            raw.push('"');
            self.blocked.push(Blocked {
                raw: json::raw_value(raw).expect("encoded JS string"),
                units: units.to_vec(),
            });
        }
        Ok(())
    }
}
