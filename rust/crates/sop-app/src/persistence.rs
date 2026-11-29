//! Source save.ts v1/v2 validation and slot semantics, without host storage or
//! gameplay mutation. Unsupported state stays in the owned JSON payload.
use serde_json::{Map, Number, Value};
use std::fmt;
#[cfg(not(target_arch = "wasm32"))]
mod native;
#[cfg(not(target_arch = "wasm32"))]
pub use native::{FileStorage, MAX_STORED_BYTES};

pub const VERSION: u32 = 2;
const HAND_PREFIX: &str = "save:hand:";

#[derive(Clone, Debug, PartialEq)]
pub struct SaveData(Value);

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GeographicPosition {
    pub lat: f64,
    pub lon: f64,
    /// Compass heading in degrees, [0, 360).
    pub heading: f64,
}

impl SaveData {
    pub fn value(&self) -> &Value {
        &self.0
    }
    pub fn into_value(self) -> Value {
        self.0
    }
    pub fn area(&self) -> &str {
        self.0["area"].as_str().expect("validated save area")
    }
    pub fn position(&self) -> GeographicPosition {
        GeographicPosition {
            lat: self.0["lat"].as_f64().unwrap(),
            lon: self.0["lon"].as_f64().unwrap(),
            heading: self.0["heading"].as_f64().unwrap(),
        }
    }
    pub fn at(&self) -> f64 {
        self.0["at"].as_f64().unwrap()
    }
    pub fn clock(&self) -> f64 {
        self.0["clock"].as_f64().unwrap()
    }
    pub fn car(&self) -> Option<&Map<String, Value>> {
        self.0["car"].as_object()
    }
    /// Edits are transactional: failure preserves the original validated payload.
    pub fn with_value(&self, edit: impl FnOnce(&mut Value)) -> Result<Self, DecodeError> {
        let mut value = self.0.clone();
        edit(&mut value);
        upgrade(value).ok_or(DecodeError::InvalidSave)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DecodeError {
    InvalidJson,
    InvalidSave,
}
impl fmt::Display for DecodeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::InvalidJson => "invalid saved-game JSON",
            Self::InvalidSave => "unsupported or invalid saved game",
        })
    }
}
impl std::error::Error for DecodeError {}

fn number(value: Option<&Value>) -> bool {
    value.and_then(Value::as_f64).is_some_and(f64::is_finite)
}
fn object(value: Option<&Value>) -> bool {
    value.is_some_and(Value::is_object)
}
fn text_or_null(value: Option<&Value>) -> bool {
    value.is_some_and(|v| v.is_null() || v.is_string())
}
fn optional_number(o: &Map<String, Value>, key: &str) -> bool {
    !o.contains_key(key) || number(o.get(key))
}
fn between(value: Option<&Value>, min: f64, max: f64) -> bool {
    value
        .and_then(Value::as_f64)
        .is_some_and(|v| v.is_finite() && v >= min && v < max)
}
fn car_data(value: Option<&Value>) -> bool {
    let Some(value) = value else {
        return false;
    };
    if value.is_null() {
        return true;
    }
    let Some(c) = value.as_object() else {
        return false;
    };
    c.get("type").is_some_and(Value::is_string)
        && c.get("paint").is_some_and(Value::is_string)
        && text_or_null(c.get("variant"))
        && number(c.get("damage"))
        && (!c.contains_key("box") || c["box"].is_string())
        && optional_number(c, "radio")
        && optional_number(c, "broken")
        && (!c.contains_key("crush")
            || c["crush"]
                .as_array()
                .is_some_and(|a| a.len() == 6 && a.iter().all(|v| number(Some(v)))))
        && (!c.contains_key("blows")
            || c["blows"].as_array().is_some_and(|a| {
                a.iter().all(|b| {
                    b.as_object().is_some_and(|b| {
                        ["x", "z", "dx", "dz", "depth", "r"]
                            .iter()
                            .all(|k| number(b.get(*k)))
                            && optional_number(b, "y")
                            && optional_number(b, "dy")
                    })
                })
            }))
        && (!c.contains_key("ram") || c["ram"].is_boolean())
}
fn ticket_data(value: Option<&Value>) -> bool {
    let Some(value) = value else {
        return false;
    };
    value.is_null()
        || value.as_object().is_some_and(|t| {
            number(t.get("from"))
                && t.get("minutes")
                    .and_then(Value::as_f64)
                    .is_some_and(|n| n.is_finite() && n > 0.)
        })
}
fn valid(value: &Value) -> bool {
    let Some(s) = value.as_object() else {
        return false;
    };
    s.get("v").and_then(Value::as_f64) == Some(VERSION as f64)
        && s.get("area").is_some_and(Value::is_string)
        && ["money", "health", "heat", "at"]
            .iter()
            .all(|k| number(s.get(*k)))
        && s.get("lat")
            .and_then(Value::as_f64)
            .is_some_and(|n| n.is_finite() && n.abs() < 90.)
        && s.get("lon")
            .and_then(Value::as_f64)
            .is_some_and(|n| n.is_finite() && n.abs() <= 180.)
        && between(s.get("heading"), 0., 360.)
        && between(s.get("clock"), 0., 7. * 86400.)
        && text_or_null(s.get("street"))
        && optional_number(s, "season")
        && car_data(s.get("car"))
        && ticket_data(s.get("ticket"))
        && s.get("weather")
            .and_then(Value::as_object)
            .is_some_and(|w| {
                w.get("kind").and_then(Value::as_str).is_some_and(|k| {
                    ["clear", "cloudy", "rain", "storm", "mist", "snow"].contains(&k)
                }) && w.get("fixed").is_some_and(Value::is_boolean)
            })
        && s.get("jobs").and_then(Value::as_object).is_some_and(|j| {
            object(j.get("done")) && number(j.get("failed")) && number(j.get("earned"))
        })
        && object(s.get("rep"))
}
/// Source upgrade: v1's jobs/rep are replaced, not merged; all other fields stay.
pub fn upgrade(mut value: Value) -> Option<SaveData> {
    normalize_numbers(&mut value);
    if value.get("v").and_then(Value::as_f64) == Some(1.) {
        let o = value.as_object_mut()?;
        o.insert("v".into(), VERSION.into());
        o.insert(
            "jobs".into(),
            serde_json::json!({"done":{},"failed":0,"earned":0}),
        );
        o.insert("rep".into(), serde_json::json!({}));
    }
    valid(&value).then_some(SaveData(value))
}
/// Normalize JSON numbers through JS Number precision before validation/encoding.
/// In particular, integers above 2^53 round exactly as JSON.parse in the reference.
fn normalize_numbers(value: &mut Value) {
    match value {
        Value::Number(n) => {
            let f = n.as_f64().expect("JSON number converts to double");
            *n = if f == 0. {
                Number::from(0)
            } else if f.fract() == 0. && f < 0. && f >= i64::MIN as f64 {
                Number::from(f as i64)
            } else if f.fract() == 0. && f > 0. && f < u64::MAX as f64 {
                Number::from(f as u64)
            } else {
                Number::from_f64(f).expect("finite JSON number")
            };
        }
        Value::Array(a) => {
            for v in a {
                normalize_numbers(v);
            }
        }
        Value::Object(o) => {
            for v in o.values_mut() {
                normalize_numbers(v);
            }
        }
        _ => {}
    }
}
// JSON.parse permits numeric overflow in unknown fields. JSON.stringify converts
// those values to null. Required finite-number fields still fail the validator.
fn json_number(token: &str) -> bool {
    let b = token.as_bytes();
    let mut i = usize::from(b.first() == Some(&b'-'));
    match b.get(i) {
        Some(b'0') => i += 1,
        Some(b'1'..=b'9') => {
            i += 1;
            while b.get(i).is_some_and(u8::is_ascii_digit) {
                i += 1;
            }
        }
        _ => return false,
    }
    if b.get(i) == Some(&b'.') {
        i += 1;
        let first = i;
        while b.get(i).is_some_and(u8::is_ascii_digit) {
            i += 1;
        }
        if i == first {
            return false;
        }
    }
    if matches!(b.get(i), Some(b'e' | b'E')) {
        i += 1;
        if matches!(b.get(i), Some(b'+' | b'-')) {
            i += 1;
        }
        let first = i;
        while b.get(i).is_some_and(u8::is_ascii_digit) {
            i += 1;
        }
        if i == first {
            return false;
        }
    }
    i == b.len()
}
fn stringify_overflow(raw: &str) -> String {
    let bytes = raw.as_bytes();
    let mut out = String::with_capacity(raw.len());
    let mut start = 0;
    let mut i = 0;
    let mut quoted = false;
    let mut escaped = false;
    while i < bytes.len() {
        let b = bytes[i];
        if quoted {
            if escaped {
                escaped = false;
            } else if b == b'\\' {
                escaped = true;
            } else if b == b'"' {
                quoted = false;
            }
            i += 1;
            continue;
        }
        if b == b'"' {
            quoted = true;
            i += 1;
            continue;
        }
        if b == b'-' || b.is_ascii_digit() {
            let end = (i + 1..bytes.len())
                .find(|&k| !bytes[k].is_ascii_digit() && !b"eE+-.".contains(&bytes[k]))
                .unwrap_or(bytes.len());
            let token = &raw[i..end];
            if json_number(token) && token.parse::<f64>().is_ok_and(|n| !n.is_finite()) {
                out.push_str(&raw[start..i]);
                out.push_str("null");
                start = end;
            }
            i = end;
        } else {
            i += 1;
        }
    }
    out.push_str(&raw[start..]);
    out
}
pub fn decode(raw: &str) -> Result<SaveData, DecodeError> {
    let parsed =
        serde_json::from_str(&stringify_overflow(raw)).map_err(|_| DecodeError::InvalidJson)?;
    upgrade(parsed).ok_or(DecodeError::InvalidSave)
}
pub fn encode(data: &SaveData) -> Result<String, serde_json::Error> {
    serde_json::to_string(data.value())
}

#[derive(Clone, Debug, PartialEq)]
pub enum Check {
    Ok(SaveData),
    OtherArea,
    Unreadable,
}
pub fn check(raw: &str, area: &str) -> Check {
    match decode(raw) {
        Ok(data) if data.area() == area => Check::Ok(data),
        Ok(_) => Check::OtherArea,
        Err(_) => Check::Unreadable,
    }
}

/// Browser-shaped synchronous key/value boundary. Native files and browser
/// localStorage implement this separately; read failures never delete a slot.
pub trait Storage {
    type Error;
    fn length(&self) -> Result<usize, Self::Error>;
    fn key(&self, index: usize) -> Result<Option<String>, Self::Error>;
    fn get_item(&self, key: &str) -> Result<Option<String>, Self::Error>;
    fn set_item(&mut self, key: &str, value: &str) -> Result<(), Self::Error>;
    fn remove_item(&mut self, key: &str) -> Result<(), Self::Error>;
}
pub fn key(slot: &str) -> String {
    format!("save:{slot}")
}
pub fn new_slot(at_millis: u64) -> String {
    format!("hand:{at_millis}")
}
pub fn read_save(store: &impl Storage, slot: &str, area: &str) -> Option<SaveData> {
    let raw = store.get_item(&key(slot)).ok().flatten()?;
    if raw.is_empty() {
        return None;
    }
    match check(&raw, area) {
        Check::Ok(data) => Some(data),
        _ => None,
    }
}
pub fn unreadable(store: &impl Storage, slot: &str, area: &str) -> bool {
    store
        .get_item(&key(slot))
        .ok()
        .flatten()
        .is_some_and(|raw| matches!(check(&raw, area), Check::Unreadable))
}
pub fn write_save(store: &mut impl Storage, slot: &str, data: &SaveData) -> bool {
    encode(data).is_ok_and(|raw| store.set_item(&key(slot), &raw).is_ok())
}
pub fn clear_save(store: &mut impl Storage, slot: &str) -> bool {
    store.remove_item(&key(slot)).is_ok()
}
#[derive(Clone, Debug, PartialEq)]
pub struct ListedSave {
    pub slot: String,
    pub data: Option<SaveData>,
}
pub fn list_saves(store: &impl Storage, area: &str) -> Vec<ListedSave> {
    let mut out = Vec::new();
    let mut i = 0;
    loop {
        let Ok(length) = store.length() else {
            break;
        };
        if i >= length {
            break;
        }
        let Ok(k) = store.key(i) else {
            break;
        };
        i += 1;
        let Some(k) = k.filter(|k| k.starts_with(HAND_PREFIX)) else {
            continue;
        };
        let Ok(raw) = store.get_item(&k) else {
            break;
        };
        match check(raw.as_deref().unwrap_or(""), area) {
            Check::OtherArea => {}
            Check::Ok(data) => out.push(ListedSave {
                slot: k["save:".len()..].into(),
                data: Some(data),
            }),
            Check::Unreadable => out.push(ListedSave {
                slot: k["save:".len()..].into(),
                data: None,
            }),
        }
    }
    out.sort_by(|a, b| {
        b.data
            .as_ref()
            .map_or(0., SaveData::at)
            .total_cmp(&a.data.as_ref().map_or(0., SaveData::at))
    });
    out
}
