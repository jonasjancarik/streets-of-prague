//! Bounded source tram/metro documents, separate from runnable schedule extraction.
//! These wrappers do not prepare routes, create vehicles or validate boarding.
use serde_json::Value;
use sop_core::timetables::{HourlySchedule, TramTimetable};
use std::{error::Error, fmt};
pub mod buses;

#[derive(Clone, Copy, Debug)]
pub struct Limits {
    pub bytes: usize,
    pub depth: usize,
    /// Structural values and object keys, counted before allocating a Value tree.
    pub nodes: usize,
    pub lines: usize,
}
impl Default for Limits {
    fn default() -> Self {
        Self {
            bytes: 16 * 1024 * 1024,
            depth: 64,
            nodes: 750_000, // Praha: ~172k tram points, three JSON nodes each, plus stops and speeds.
            lines: 512,
        }
    }
}

#[derive(Debug, PartialEq, Eq)]
pub enum DecodeError {
    Resource(&'static str),
    /// serde JSON's finite-number/Unicode profile is narrower than JSON.parse.
    Json(String),
    SourceShape(&'static str),
    Schedule {
        line: usize,
        field: &'static str,
    },
}
impl fmt::Display for DecodeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Resource(name) => write!(f, "transit document exceeds {name} budget"),
            Self::Json(error) => write!(f, "transit JSON parser: {error}"),
            Self::SourceShape(kind) => write!(f, "The {kind} line data has invalid fields"),
            Self::Schedule { line, field } => {
                write!(f, "line {line} has no runnable {field} schedule")
            }
        }
    }
}
impl Error for DecodeError {}

#[derive(Debug)]
pub struct TramDocument {
    raw: Value,
}
#[derive(Debug)]
pub struct MetroDocument {
    raw: Value,
}

pub fn parse_trams(bytes: &[u8], limits: Limits) -> Result<TramDocument, DecodeError> {
    let raw = parse(bytes, limits)?;
    let lines = lines(&raw, limits, "tram")?;
    if !lines.iter().all(tram_line) {
        return Err(DecodeError::SourceShape("tram"));
    }
    Ok(TramDocument { raw })
}
pub fn parse_metro(bytes: &[u8], limits: Limits) -> Result<MetroDocument, DecodeError> {
    let raw = parse(bytes, limits)?;
    let lines = lines(&raw, limits, "metro")?;
    if !lines.iter().all(metro_line) {
        return Err(DecodeError::SourceShape("metro"));
    }
    Ok(MetroDocument { raw })
}

impl TramDocument {
    pub fn raw(&self) -> &Value {
        &self.raw
    }
    pub fn lines(&self) -> &[Value] {
        self.raw["lines"].as_array().unwrap()
    }
    pub fn timetable(&self, line: usize) -> Result<TramTimetable, DecodeError> {
        let value = self.lines().get(line).ok_or(DecodeError::Schedule {
            line,
            field: "line index",
        })?;
        let per_hour = match value.get("perHour") {
            // Source `if (line.perHour)` uses JS truthiness, not just presence.
            None | Some(Value::Null) | Some(Value::Bool(false)) => None,
            Some(Value::String(s)) if s.is_empty() => None,
            Some(Value::Number(n)) if n.as_f64() == Some(0.0) => None,
            Some(raw) => Some(schedule(raw, line)?),
        };
        Ok(TramTimetable {
            night: value["night"].as_bool().unwrap(),
            per_hour,
        })
    }
}
pub const TRAIN_BYTES: usize = 128 * 1024;
impl MetroDocument {
    /// Prefer the same-root train file. The embedded survey is only for
    /// pre-train Prague installs in its exact transverse Mercator frame.
    pub(crate) fn with_rail(mut self, index: &crate::MapIndex, supplied: Option<&[u8]>) -> Result<Self, DecodeError> {
        if self.lines().iter().any(|line| line["kind"] == "train") {
            return Ok(self);
        }
        let bytes = match supplied {
            Some(data) => data,
            None if index.area == "praha" && index.bbox_wgs84 == Some([14.2244, 49.9419, 14.7068, 50.1774]) =>
                include_bytes!("../../../assets/praha-trains-e0af0444.json"),
            None => return Ok(self),
        };
        // main.ts treats a missing or malformed optional train document as
        // no train service. Resource refusals must still reach the owner.
        let mut rail = match parse_metro(bytes,
            Limits { bytes: TRAIN_BYTES, depth: 32, nodes: 16384, lines: sop_core::metro_trip::MAX_LINES }) {
            Ok(doc) => doc,
            Err(DecodeError::Json(_) | DecodeError::SourceShape(_)) => return Ok(self),
            Err(error) => return Err(error),
        };
        if !rail.lines().iter().all(|l| l["kind"] == "train"
            && l["refs"].as_array().is_some_and(|r| r.iter().all(Value::is_string))
            && l["towards"].as_array().is_some_and(|v| v.len() == 2 && v.iter().all(Value::is_string))
            && points(&l["tunnels"]))
            || !rail.raw["transfers"].as_array().is_some_and(|rows| rows.iter().all(|w|
                w["train"].is_string() && w["metro"].is_string() && w["s"].is_number()))
        {
            return Ok(self);
        }
        if rail.lines().len() + self.lines().len() > sop_core::metro_trip::MAX_LINES {
            return Err(DecodeError::Resource("rail lines"));
        }
        self.raw["lines"].as_array_mut().unwrap().append(rail.raw["lines"].as_array_mut().unwrap());
        self.raw["transfers"] = rail.raw["transfers"].take();
        Ok(self)
    }

    pub fn raw(&self) -> &Value {
        &self.raw
    }
    pub fn lines(&self) -> &[Value] {
        self.raw["lines"].as_array().unwrap()
    }
    pub fn timetable(&self, line: usize) -> Result<HourlySchedule, DecodeError> {
        let value = self.lines().get(line).ok_or(DecodeError::Schedule {
            line,
            field: "line index",
        })?;
        schedule(&value["perHour"], line)
    }
}

fn schedule(value: &Value, line: usize) -> Result<HourlySchedule, DecodeError> {
    let mut rows = [[0.0; 24]; 3];
    for (i, name) in ["weekday", "saturday", "sunday"].iter().enumerate() {
        let error = || DecodeError::Schedule { line, field: name };
        let values = value
            .get(name)
            .and_then(Value::as_array)
            .ok_or_else(error)?;
        if values.len() < 24 {
            return Err(error());
        }
        for (dst, src) in rows[i].iter_mut().zip(values) {
            *dst = src.as_f64().filter(|n| n.is_finite()).ok_or_else(error)?;
        }
    }
    HourlySchedule::new(rows[0], rows[1], rows[2]).ok_or(DecodeError::Schedule {
        line,
        field: "perHour",
    })
}

fn lines<'a>(
    value: &'a Value,
    limits: Limits,
    kind: &'static str,
) -> Result<&'a [Value], DecodeError> {
    let values = value
        .get("lines")
        .and_then(Value::as_array)
        .ok_or(DecodeError::SourceShape(kind))?;
    if values.len() > limits.lines {
        return Err(DecodeError::Resource("line count"));
    }
    Ok(values)
}
fn pair(value: &Value) -> bool {
    value
        .as_array()
        .is_some_and(|v| v.len() == 2 && v.iter().all(Value::is_number))
}
fn points(value: &Value) -> bool {
    value.as_array().is_some_and(|v| v.iter().all(pair))
}
fn tram_line(line: &Value) -> bool {
    line.is_object()
        && line["ref"].is_string()
        && matches!(line.get("colour"), Some(Value::String(_) | Value::Null))
        && line["from"].is_string()
        && line["to"].is_string()
        && line["night"].is_boolean()
        && points(&line["pts"])
        && pair(&line["ends"])
        && ["stops", "turns", "speed"]
            .iter()
            .all(|key| line[key].is_array())
}
fn metro_line(line: &Value) -> bool {
    line.is_object()
        && line["ref"].is_string()
        && line["colour"].is_string()
        && line["perHour"].is_object()
        && line["stations"].as_array().is_some_and(|stations| {
            stations.iter().all(|s| {
                s.is_object()
                    && s["name"].is_string()
                    && s["t"].is_number()
                    && s.get("d").is_none_or(Value::is_number)
                    && pair(&s["at"])
                    && points(&s["entrances"])
            })
        })
        && line.get("path").is_none_or(points)
}

fn parse(bytes: &[u8], limits: Limits) -> Result<Value, DecodeError> {
    parse_as(bytes,limits)
}
fn parse_as<T:serde::de::DeserializeOwned>(bytes:&[u8],limits:Limits)->Result<T,DecodeError>{
    if bytes.len() > limits.bytes {
        return Err(DecodeError::Resource("byte"));
    }
    // Never permit a custom cap to bypass Value parser/drop stack safety.
    let depth_cap = limits.depth.min(64);
    let mut depth = 0usize;
    let mut nodes = 0usize;
    let mut string = false;
    let mut escaped = false;
    let mut atom = false;
    for &byte in bytes {
        if string {
            if escaped {
                escaped = false;
            } else if byte == b'\\' {
                escaped = true;
            } else if byte == b'"' {
                string = false;
            }
            continue;
        }
        match byte {
            b'"' => {
                string = true;
                atom = false;
                nodes += 1;
            }
            b'[' | b'{' => {
                depth += 1;
                atom = false;
                nodes += 1;
                if depth > depth_cap {
                    return Err(DecodeError::Resource("depth"));
                }
            }
            b']' | b'}' => {
                depth = depth.saturating_sub(1);
                atom = false;
            }
            b':' | b',' | b' ' | b'\t' | b'\n' | b'\r' => {
                atom = false;
            }
            _ if !atom => {
                atom = true;
                nodes += 1;
            }
            _ => {}
        }
        if nodes > limits.nodes {
            return Err(DecodeError::Resource("node count"));
        }
    }
    serde_json::from_slice(bytes).map_err(|e| DecodeError::Json(e.to_string()))
}
