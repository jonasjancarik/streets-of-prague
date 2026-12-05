//! Flat, lossless JSON objects. RawValue validates syntax using its iterative
//! ignored-value parser; opaque children are owned strings, never recursive Value.
use super::lossless::{DecodeError, DecodeLimits};
use serde_json::{Number, Value, value::RawValue};
use std::collections::BTreeMap;

#[derive(Clone, Debug)]
struct Member {
    key: String,
    value: Box<RawValue>,
}
#[derive(Clone, Debug)]
pub(super) struct Object {
    members: Vec<Member>,
    index: BTreeMap<Vec<u16>, usize>,
}
impl Object {
    pub fn parse(raw: &str, limits: DecodeLimits) -> Result<Self, DecodeError> {
        if !is_object(raw) {
            return Err(DecodeError::InvalidPath);
        }
        let mut out = Self {
            members: Vec::new(),
            index: BTreeMap::new(),
        };
        let mut i = space(raw, 1);
        let mut count = 0;
        while raw.as_bytes()[i] != b'}' {
            count += 1;
            if count > limits.max_members {
                return Err(DecodeError::ResourceLimit);
            }
            let start = i;
            let end = string_end(raw, i);
            let key = &raw[start..end];
            let units = string_units(key);
            i = space(raw, end);
            debug_assert_eq!(raw.as_bytes()[i], b':');
            i = space(raw, i + 1);
            let end = value_end(raw, i);
            let value = raw_value(raw[i..end].to_owned())?;
            if let Some(&at) = out.index.get(&units) {
                out.members[at].value = value;
            } else {
                out.index.insert(units, out.members.len());
                out.members.push(Member {
                    key: key.into(),
                    value,
                });
            }
            i = space(raw, end);
            if raw.as_bytes()[i] == b'}' {
                break;
            }
            debug_assert_eq!(raw.as_bytes()[i], b',');
            i = space(raw, i + 1);
        }
        Ok(out)
    }
    pub fn get(&self, key: &str) -> Option<&RawValue> {
        self.index
            .get(&key.encode_utf16().collect::<Vec<_>>())
            .map(|&i| &*self.members[i].value)
    }
    pub fn set(&mut self, key: &str, value: Box<RawValue>) -> Result<(), DecodeError> {
        let units = key.encode_utf16().collect::<Vec<_>>();
        if let Some(&i) = self.index.get(&units) {
            self.members[i].value = value;
        } else {
            self.index.insert(units, self.members.len());
            self.members.push(Member {
                key: serde_json::to_string(key).map_err(|_| DecodeError::InvalidJson)?,
                value,
            });
        }
        Ok(())
    }
    /// JS `{ ...self, ...other }`: each of `other`'s members replaces the same
    /// key in place or is appended, in `other`'s order.
    pub fn spread(&mut self, other: &Self) {
        for m in &other.members {
            let units = string_units(&m.key);
            if let Some(&i) = self.index.get(&units) {
                self.members[i].value = m.value.clone();
            } else {
                self.index.insert(units, self.members.len());
                self.members.push(m.clone());
            }
        }
    }
    pub fn remove(&mut self, key: &str) {
        if let Some(at) = self.index.remove(&key.encode_utf16().collect::<Vec<_>>()) {
            self.members.remove(at);
            for index in self.index.values_mut() {
                if *index > at {
                    *index -= 1;
                }
            }
        }
    }
    pub fn encode(&self) -> String {
        let mut out = String::from("{");
        for (i, m) in self.members.iter().enumerate() {
            if i > 0 {
                out.push(',');
            }
            out.push_str(&m.key);
            out.push(':');
            out.push_str(m.value.get());
        }
        out.push('}');
        out
    }
    pub fn bounded_size(&self, limits: DecodeLimits) -> Result<(), DecodeError> {
        let bytes = self.members.iter().fold(2_usize, |sum, m| {
            sum.saturating_add(m.key.len())
                .saturating_add(m.value.get().len())
                .saturating_add(2)
        });
        if bytes.saturating_sub(usize::from(!self.members.is_empty())) > limits.max_bytes
            || self.members.len() > limits.max_members
        {
            return Err(DecodeError::ResourceLimit);
        }
        Ok(())
    }
    pub fn patch(
        &mut self,
        path: &[String],
        value: Box<RawValue>,
        limits: DecodeLimits,
    ) -> Result<(), DecodeError> {
        if path.is_empty() || path.len() > 64 {
            return Err(DecodeError::InvalidPath);
        }
        if path.len() == 1 {
            self.set(&path[0], value)?;
            return self.bounded_size(limits);
        }
        let first = self.get(&path[0]).ok_or(DecodeError::InvalidPath)?;
        let mut child = Self::parse(first.get(), limits)?;
        let mut parents = Vec::new();
        for key in &path[1..path.len() - 1] {
            let next = child.get(key).ok_or(DecodeError::InvalidPath)?;
            let next = Self::parse(next.get(), limits)?;
            parents.push((child, key));
            child = next;
        }
        child.set(path.last().unwrap(), value)?;
        child.bounded_size(limits)?;
        while let Some((mut parent, key)) = parents.pop() {
            parent.set(key, raw_value(child.encode())?)?;
            parent.bounded_size(limits)?;
            child = parent;
        }
        self.set(&path[0], raw_value(child.encode())?)?;
        self.bounded_size(limits)
    }
}
pub(super) fn raw_value(text: String) -> Result<Box<RawValue>, DecodeError> {
    RawValue::from_string(text).map_err(|_| DecodeError::InvalidJson)
}
pub(super) fn is_object(raw: &str) -> bool {
    raw.as_bytes().first() == Some(&b'{')
}
pub(super) fn is_string(raw: &str) -> bool {
    raw.as_bytes().first() == Some(&b'"')
}
pub(super) fn string(raw: &str) -> Option<String> {
    is_string(raw)
        .then(|| String::from_utf16(&string_units(raw)).ok())
        .flatten()
}
pub(super) fn number(raw: &str) -> Option<f64> {
    matches!(raw.as_bytes().first(), Some(b'-' | b'0'..=b'9'))
        .then(|| raw.parse::<f64>().ok())
        .flatten()
        .filter(|x| x.is_finite())
}
pub(super) fn boolean(raw: &str) -> bool {
    raw == "true" || raw == "false"
}
pub(super) fn text_or_null(raw: &str) -> bool {
    raw == "null" || is_string(raw)
}
fn space(s: &str, mut i: usize) -> usize {
    while s
        .as_bytes()
        .get(i)
        .is_some_and(|b| matches!(b, b' ' | b'\n' | b'\r' | b'\t'))
    {
        i += 1;
    }
    i
}
fn string_end(s: &str, mut i: usize) -> usize {
    debug_assert_eq!(s.as_bytes()[i], b'"');
    i += 1;
    loop {
        match s.as_bytes()[i] {
            b'"' => return i + 1,
            b'\\' => i += 2,
            _ => i += 1,
        }
    }
}
fn value_end(s: &str, start: usize) -> usize {
    let b = s.as_bytes();
    if b[start] == b'"' {
        return string_end(s, start);
    }
    if !matches!(b[start], b'{' | b'[') {
        return (start..b.len())
            .find(|&i| matches!(b[i], b',' | b'}' | b']' | b' ' | b'\n' | b'\r' | b'\t'))
            .unwrap_or(b.len());
    }
    let mut i = start;
    let mut depth = 0;
    loop {
        match b[i] {
            b'"' => {
                i = string_end(s, i);
                continue;
            }
            b'{' | b'[' => depth += 1,
            b'}' | b']' => {
                depth -= 1;
                if depth == 0 {
                    return i + 1;
                }
            }
            _ => {}
        }
        i += 1;
    }
}
/// Equality of JS object property names is equality of UTF-16 code units. This
/// handles escaped ASCII, paired/unpaired surrogates and duplicate last-wins keys.
pub(super) fn string_units(raw: &str) -> Vec<u16> {
    let mut units = Vec::new();
    let mut i = 1;
    let end = raw.len() - 1;
    while i < end {
        if raw.as_bytes()[i] != b'\\' {
            let start = i;
            while i < end && raw.as_bytes()[i] != b'\\' {
                i += 1;
            }
            units.extend(raw[start..i].encode_utf16());
            continue;
        }
        i += 1;
        let ch = raw.as_bytes()[i];
        i += 1;
        units.push(match ch {
            b'"' => 34,
            b'\\' => 92,
            b'/' => 47,
            b'b' => 8,
            b'f' => 12,
            b'n' => 10,
            b'r' => 13,
            b't' => 9,
            b'u' => {
                let v = u16::from_str_radix(&raw[i..i + 4], 16).expect("validated JSON escape");
                i += 4;
                v
            }
            _ => unreachable!("validated JSON escape"),
        });
    }
    units
}
pub(super) struct Array<'a> {
    raw: &'a str,
    i: usize,
    count: usize,
    limit: usize,
}
impl<'a> Array<'a> {
    pub fn new(raw: &'a str, limits: DecodeLimits) -> Option<Self> {
        (raw.as_bytes().first() == Some(&b'[')).then_some(Self {
            raw,
            i: space(raw, 1),
            count: 0,
            limit: limits.max_members,
        })
    }
}
impl<'a> Iterator for Array<'a> {
    type Item = Result<&'a str, DecodeError>;
    fn next(&mut self) -> Option<Self::Item> {
        if self.raw.as_bytes()[self.i] == b']' {
            return None;
        }
        self.count += 1;
        if self.count > self.limit {
            self.i = self.raw.len() - 1;
            return Some(Err(DecodeError::ResourceLimit));
        }
        let start = self.i;
        let end = value_end(self.raw, start);
        self.i = space(self.raw, end);
        if self.raw.as_bytes()[self.i] == b',' {
            self.i = space(self.raw, self.i + 1);
        }
        Some(Ok(&self.raw[start..end]))
    }
}
pub(super) fn bounded(raw: &str, limits: DecodeLimits) -> Result<(), DecodeError> {
    if raw.len() > limits.max_bytes {
        return Err(DecodeError::ResourceLimit);
    }
    let mut depth = 0_usize;
    let mut quoted = false;
    let mut escaped = false;
    for b in raw.bytes() {
        if quoted {
            if escaped {
                escaped = false;
            } else if b == b'\\' {
                escaped = true;
            } else if b == b'"' {
                quoted = false;
            }
            continue;
        }
        match b {
            b'"' => quoted = true,
            b'{' | b'[' => {
                depth += 1;
                if depth > limits.max_depth {
                    return Err(DecodeError::ResourceLimit);
                }
            }
            b'}' | b']' => depth = depth.checked_sub(1).ok_or(DecodeError::InvalidJson)?,
            _ => {}
        }
    }
    Ok(())
}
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
fn number_text(f: f64) -> String {
    if !f.is_finite() {
        "null".into()
    } else if f == 0. {
        "0".into()
    } else if f.fract() == 0. && f < 0. && f >= i64::MIN as f64 {
        (f as i64).to_string()
    } else if f.fract() == 0. && f > 0. && f < u64::MAX as f64 {
        (f as u64).to_string()
    } else {
        Number::from_f64(f).unwrap().to_string()
    }
}
/// JSON.parse uses binary64 for every number; JSON.stringify emits overflow as
/// null. Strings (including escapes and lone surrogates) remain byte-for-byte raw.
pub(super) fn normalize_numbers(raw: &str, limits: DecodeLimits) -> Result<String, DecodeError> {
    let b = raw.as_bytes();
    let mut out = String::with_capacity(raw.len());
    let mut start = 0;
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'"' {
            i = string_end(raw, i);
            continue;
        }
        if b[i] == b'-' || b[i].is_ascii_digit() {
            let end = (i + 1..b.len())
                .find(|&k| !b[k].is_ascii_digit() && !b"eE+-.".contains(&b[k]))
                .unwrap_or(b.len());
            let token = &raw[i..end];
            if json_number(token)
                && let Ok(n) = token.parse::<f64>()
            {
                let normalized = number_text(n);
                if out
                    .len()
                    .saturating_add(i - start)
                    .saturating_add(normalized.len())
                    > limits.max_bytes
                {
                    return Err(DecodeError::ResourceLimit);
                }
                out.push_str(&raw[start..i]);
                out.push_str(&normalized);
                start = end;
            }
            i = end;
        } else {
            i += 1;
        }
    }
    if out.len().saturating_add(raw.len() - start) > limits.max_bytes {
        return Err(DecodeError::ResourceLimit);
    }
    out.push_str(&raw[start..]);
    Ok(out)
}
/// Drop a caller-provided recursive serde Value iteratively, including error paths.
fn drain(values: &mut Vec<(Value, usize)>) {
    while let Some((v, depth)) = values.pop() {
        match v {
            Value::Array(a) => values.extend(a.into_iter().map(|v| (v, depth))),
            Value::Object(o) => values.extend(o.into_values().map(|v| (v, depth))),
            _ => {}
        }
    }
}
pub(super) fn from_value(value: Value, limits: DecodeLimits) -> Result<String, DecodeError> {
    // Consume in explicit frames so neither encoding nor rejection/drop depends
    // on the caller's nesting. No recursion-limit flag is disabled.
    enum Token {
        Value(Value, usize),
        Text(String),
    }
    let mut stack = vec![Token::Value(value, 0)];
    let mut out = String::new();
    let mut error = None;
    while let Some(token) = stack.pop() {
        match token {
            Token::Text(t) => out.push_str(&t),
            Token::Value(v, depth) => {
                if depth > limits.max_depth {
                    let mut values = vec![(v, depth)];
                    drain(&mut values);
                    error = Some(DecodeError::ResourceLimit);
                    break;
                }
                match v {
                    Value::Null => out.push_str("null"),
                    Value::Bool(v) => out.push_str(if v { "true" } else { "false" }),
                    Value::Number(n) => out.push_str(&number_text(n.as_f64().unwrap())),
                    Value::String(s) => out.push_str(
                        &serde_json::to_string(&s).expect("Rust UTF-8 string serializes"),
                    ),
                    Value::Array(a) => {
                        out.push('[');
                        stack.push(Token::Text("]".into()));
                        for (i, v) in a.into_iter().enumerate().rev() {
                            if i > 0 {
                                stack.push(Token::Value(v, depth + 1));
                                stack.push(Token::Text(",".into()));
                            } else {
                                stack.push(Token::Value(v, depth + 1));
                            }
                        }
                    }
                    Value::Object(o) => {
                        out.push('{');
                        stack.push(Token::Text("}".into()));
                        for (i, (k, v)) in o.into_iter().enumerate().rev() {
                            stack.push(Token::Value(v, depth + 1));
                            stack.push(Token::Text(":".into()));
                            stack.push(Token::Text(
                                serde_json::to_string(&k)
                                    .expect("Rust UTF-8 object key serializes"),
                            ));
                            if i > 0 {
                                stack.push(Token::Text(",".into()));
                            }
                        }
                    }
                }
            }
        }
        if out.len() > limits.max_bytes {
            error = Some(DecodeError::ResourceLimit);
            break;
        }
    }
    if let Some(error) = error {
        let mut values = stack
            .into_iter()
            .filter_map(|t| {
                if let Token::Value(v, d) = t {
                    Some((v, d))
                } else {
                    None
                }
            })
            .collect();
        drain(&mut values);
        return Err(error);
    }
    Ok(out)
}
