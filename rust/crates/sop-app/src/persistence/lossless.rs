//! Validated save DTO with raw opaque subtrees and transactional object-path edits.
use super::{
    VERSION,
    json::{self, Object},
};
use serde_json::{Value, value::RawValue};
use std::fmt;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DecodeLimits {
    pub max_bytes: usize,
    pub max_depth: usize,
    pub max_members: usize,
}
impl Default for DecodeLimits {
    fn default() -> Self {
        Self {
            max_bytes: 16 * 1024 * 1024,
            max_depth: 65_536,
            max_members: 65_536,
        }
    }
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GeographicPosition {
    pub lat: f64,
    pub lon: f64,
    pub heading: f64,
}
#[derive(Clone, Debug)]
pub struct SaveData {
    object: Object,
    area: Option<String>,
    position: GeographicPosition,
    at: f64,
    clock: f64,
    limits: DecodeLimits,
}
impl PartialEq for SaveData {
    fn eq(&self, other: &Self) -> bool {
        self.object.encode() == other.object.encode()
    }
}
#[derive(Clone, Debug)]
pub struct SavePatch {
    path: Vec<String>,
    value: Result<Box<RawValue>, DecodeError>,
}
impl SavePatch {
    pub fn set(path: &[&str], value: Value) -> Self {
        Self {
            path: path.iter().map(|s| (*s).into()).collect(),
            // Flatten immediately, so even a rejected or unused patch cannot
            // recursively drop a caller's deeply nested serde Value.
            value: json::from_value(value, DecodeLimits::default()).and_then(json::raw_value),
        }
    }
    pub fn from_raw(path: &[&str], raw: &str) -> Self {
        let value = (|| {
            json::bounded(raw, DecodeLimits::default())?;
            let raw = json::raw_value(raw.into())?;
            json::raw_value(json::normalize_numbers(raw.get(), DecodeLimits::default())?)
        })();
        Self {
            path: path.iter().map(|s| (*s).into()).collect(),
            value,
        }
    }
}
/// A bounded lossless object subtree, for owned field edits without decoding
/// opaque metadata or unpaired UTF-16 strings into Rust String/Value.
pub struct RawObject {
    object: Object,
    limits: DecodeLimits,
}
impl RawObject {
    pub fn parse(raw: &RawValue) -> Result<Self, DecodeError> {
        let limits = DecodeLimits::default();
        json::bounded(raw.get(), limits)?;
        Ok(Self {
            object: Object::parse(raw.get(), limits)?,
            limits,
        })
    }
    pub fn get(&self, key: &str) -> Option<&RawValue> {
        self.object.get(key)
    }
    /// Omit a source undefined property without decoding opaque siblings. Keys
    /// use JavaScript UTF-16 identity, including escaped duplicate spellings.
    pub fn without(mut self, key: &str) -> Result<Box<RawValue>, DecodeError> {
        self.object.remove(key);
        json::raw_value(self.object.encode())
    }
    pub fn patched(
        mut self,
        patches: impl IntoIterator<Item = SavePatch>,
    ) -> Result<Box<RawValue>, DecodeError> {
        for (i, patch) in patches.into_iter().enumerate() {
            if i >= 256 {
                return Err(DecodeError::ResourceLimit);
            }
            self.object.patch(&patch.path, patch.value?, self.limits)?;
        }
        let encoded = self.object.encode();
        json::bounded(&encoded, self.limits)?;
        json::raw_value(encoded)
    }
}
impl SaveData {
    /// An optional UTF-8 view; None preserves an unpaired UTF-16 area opaquely.
    pub fn area(&self) -> Option<&str> {
        self.area.as_deref()
    }
    pub fn matches_area(&self, area: &str) -> bool {
        self.area() == Some(area)
    }
    pub fn position(&self) -> GeographicPosition {
        self.position
    }
    pub fn at(&self) -> f64 {
        self.at
    }
    pub fn clock(&self) -> f64 {
        self.clock
    }
    /// A convenience view only. Failure never drops/replaces opaque JSON state.
    pub fn try_value(&self) -> serde_json::Result<Value> {
        serde_json::from_str(&self.object.encode())
    }
    /// Return an owned raw value at an object path, without decoding its children.
    pub fn field_raw(&self, path: &[&str]) -> Result<Option<Box<RawValue>>, DecodeError> {
        if path.is_empty() {
            return json::raw_value(self.object.encode()).map(Some);
        }
        if path.len() > 64 {
            return Err(DecodeError::InvalidPath);
        }
        let Some(first) = self.object.get(path[0]) else {
            return Ok(None);
        };
        let mut value = first.to_owned();
        for key in &path[1..] {
            let object = Object::parse(value.get(), self.limits)?;
            let Some(next) = object.get(key) else {
                return Ok(None);
            };
            value = next.to_owned();
        }
        Ok(Some(value))
    }
    pub fn field_value(&self, path: &[&str]) -> Result<Option<Value>, DecodeError> {
        self.field_raw(path)?
            .map(|raw| {
                serde_json::from_str(raw.get()).map_err(|_| DecodeError::ValueViewUnavailable)
            })
            .transpose()
    }
    /// Apply only named fields. Opaque siblings (including unknown object keys and
    /// lone surrogate strings) survive unchanged; failure preserves the original.
    pub fn patched(
        &self,
        patches: impl IntoIterator<Item = SavePatch>,
    ) -> Result<Self, DecodeError> {
        let mut object = self.object.clone();
        let mut count = 0;
        for patch in patches {
            count += 1;
            if count > 256 {
                return Err(DecodeError::ResourceLimit);
            }
            let raw = patch.value?;
            object.patch(&patch.path, raw, self.limits)?;
        }
        decode_with_limits(&object.encode(), self.limits)
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DecodeError {
    InvalidJson,
    InvalidSave,
    InvalidPath,
    ResourceLimit,
    ValueViewUnavailable,
}
impl fmt::Display for DecodeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::InvalidJson => "invalid saved-game JSON",
            Self::InvalidSave => "unsupported or invalid saved game",
            Self::InvalidPath => "save edit path is not an object field",
            Self::ResourceLimit => "save exceeds configured decoding limits",
            Self::ValueViewUnavailable => {
                "save field cannot be represented as a bounded UTF-8 JSON value"
            }
        })
    }
}
impl std::error::Error for DecodeError {}
fn get<'a>(o: &'a Object, key: &str) -> Option<&'a str> {
    o.get(key).map(RawValue::get)
}
fn num(o: &Object, key: &str) -> Option<f64> {
    get(o, key).and_then(json::number)
}
fn optional_num(o: &Object, key: &str) -> bool {
    get(o, key).is_none_or(|s| json::number(s).is_some())
}
fn obj(raw: Option<&str>, limits: DecodeLimits) -> Result<Option<Object>, DecodeError> {
    raw.filter(|raw| json::is_object(raw))
        .map(|raw| Object::parse(raw, limits))
        .transpose()
}
fn between(o: &Object, key: &str, min: f64, max: f64) -> bool {
    num(o, key).is_some_and(|n| n >= min && n < max)
}
fn car(raw: Option<&str>, limits: DecodeLimits) -> Result<bool, DecodeError> {
    let Some(raw) = raw else {
        return Ok(false);
    };
    if raw == "null" {
        return Ok(true);
    }
    let Some(c) = obj(Some(raw), limits)? else {
        return Ok(false);
    };
    if !get(&c, "type").is_some_and(json::is_string)
        || !get(&c, "paint").is_some_and(json::is_string)
        || !get(&c, "variant").is_some_and(json::text_or_null)
        || num(&c, "damage").is_none()
        || !get(&c, "box").is_none_or(json::is_string)
        || !optional_num(&c, "radio")
        || !optional_num(&c, "broken")
        || !get(&c, "ram").is_none_or(json::boolean)
    {
        return Ok(false);
    }
    if let Some(raw) = get(&c, "crush") {
        let Some(values) = json::Array::new(raw, limits) else {
            return Ok(false);
        };
        let mut count = 0;
        for v in values {
            count += 1;
            if json::number(v?).is_none() {
                return Ok(false);
            }
        }
        if count != 6 {
            return Ok(false);
        }
    }
    if let Some(raw) = get(&c, "blows") {
        let Some(values) = json::Array::new(raw, limits) else {
            return Ok(false);
        };
        for v in values {
            let Some(b) = obj(Some(v?), limits)? else {
                return Ok(false);
            };
            if ["x", "z", "dx", "dz", "depth", "r"]
                .iter()
                .any(|k| num(&b, k).is_none())
                || !optional_num(&b, "y")
                || !optional_num(&b, "dy")
            {
                return Ok(false);
            }
        }
    }
    Ok(true)
}
fn ticket(raw: Option<&str>, limits: DecodeLimits) -> Result<bool, DecodeError> {
    let Some(raw) = raw else {
        return Ok(false);
    };
    if raw == "null" {
        return Ok(true);
    }
    Ok(obj(Some(raw), limits)?
        .is_some_and(|t| num(&t, "from").is_some() && num(&t, "minutes").is_some_and(|n| n > 0.)))
}
fn validated(object: Object, limits: DecodeLimits) -> Result<SaveData, DecodeError> {
    let valid = num(&object, "v") == Some(VERSION as f64)
        && get(&object, "area").is_some_and(json::is_string)
        && ["money", "health", "heat", "at"]
            .iter()
            .all(|k| num(&object, k).is_some())
        && num(&object, "lat").is_some_and(|n| n.abs() < 90.)
        && num(&object, "lon").is_some_and(|n| n.abs() <= 180.)
        && between(&object, "heading", 0., 360.)
        && between(&object, "clock", 0., 7. * 86400.)
        && get(&object, "street").is_some_and(json::text_or_null)
        && optional_num(&object, "season")
        && car(get(&object, "car"), limits)?
        && ticket(get(&object, "ticket"), limits)?;
    if !valid {
        return Err(DecodeError::InvalidSave);
    }
    let Some(weather) = obj(get(&object, "weather"), limits)? else {
        return Err(DecodeError::InvalidSave);
    };
    let Some(jobs) = obj(get(&object, "jobs"), limits)? else {
        return Err(DecodeError::InvalidSave);
    };
    if !get(&weather, "kind")
        .and_then(json::string)
        .is_some_and(|k| ["clear", "cloudy", "rain", "storm", "mist", "snow"].contains(&k.as_str()))
        || !get(&weather, "fixed").is_some_and(json::boolean)
        || !get(&jobs, "done").is_some_and(json::is_object)
        || num(&jobs, "failed").is_none()
        || num(&jobs, "earned").is_none()
        || !get(&object, "rep").is_some_and(json::is_object)
    {
        return Err(DecodeError::InvalidSave);
    }
    let area = get(&object, "area").and_then(json::string);
    let position = GeographicPosition {
        lat: num(&object, "lat").unwrap(),
        lon: num(&object, "lon").unwrap(),
        heading: num(&object, "heading").unwrap(),
    };
    let at = num(&object, "at").unwrap();
    let clock = num(&object, "clock").unwrap();
    Ok(SaveData {
        object,
        area,
        position,
        at,
        clock,
        limits,
    })
}
pub fn decode(raw: &str) -> Result<SaveData, DecodeError> {
    decode_with_limits(raw, DecodeLimits::default())
}
pub fn decode_with_limits(raw: &str, limits: DecodeLimits) -> Result<SaveData, DecodeError> {
    json::bounded(raw, limits)?;
    let syntax = json::raw_value(raw.to_owned())?;
    let normalized = json::normalize_numbers(syntax.get(), limits)?;
    let normalized = json::raw_value(normalized)?;
    if !json::is_object(normalized.get()) {
        return Err(DecodeError::InvalidSave);
    }
    let mut object = Object::parse(normalized.get(), limits)?;
    if num(&object, "v") == Some(1.) {
        object.set("v", json::raw_value("2".into())?)?;
        object.set(
            "jobs",
            json::raw_value("{\"done\":{},\"failed\":0,\"earned\":0}".into())?,
        )?;
        object.set("rep", json::raw_value("{}".into())?)?;
    }
    object.bounded_size(limits)?;
    validated(object, limits)
}
pub fn upgrade(value: Value) -> Option<SaveData> {
    decode(&json::from_value(value, DecodeLimits::default()).ok()?).ok()
}
pub fn encode(data: &SaveData) -> serde_json::Result<String> {
    Ok(data.object.encode())
}
#[derive(Clone, Debug, PartialEq)]
pub enum Check {
    Ok(SaveData),
    OtherArea,
    Unreadable,
}
pub fn check(raw: &str, area: &str) -> Check {
    match decode(raw) {
        Ok(data) if data.matches_area(area) => Check::Ok(data),
        Ok(_) => Check::OtherArea,
        Err(_) => Check::Unreadable,
    }
}

#[cfg(test)]
mod omission_tests {
    use super::*;
    #[test]
    fn undefined_omission_uses_js_key_identity_and_retains_opaque_siblings() {
        let raw = json::raw_value(
            r#"{"before":1,"box":"old","b\u006fx":"last","opaque":{"text":"\ud800"},"after":2}"#
                .into(),
        )
        .unwrap();
        let object = RawObject::parse(&raw).unwrap().without("box").unwrap();
        let object = RawObject::parse(&object).unwrap();
        assert!(object.get("box").is_none());
        assert_eq!(object.get("before").unwrap().get(), "1");
        assert_eq!(object.get("after").unwrap().get(), "2");
        assert_eq!(object.get("opaque").unwrap().get(), r#"{"text":"\ud800"}"#);
        let raw = object
            .patched([SavePatch::set(&["after"], serde_json::json!(3))])
            .unwrap();
        assert_eq!(
            RawObject::parse(&raw).unwrap().get("after").unwrap().get(),
            "3"
        );
        assert_eq!(
            RawObject::parse(&raw)
                .unwrap()
                .without("absent")
                .unwrap()
                .get(),
            raw.get()
        );
    }
}
