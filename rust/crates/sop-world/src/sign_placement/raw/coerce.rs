use super::{
    Budget, Failure, Fallible, Text,
    json::{Arena, Tag},
};
use std::fmt::Write;
pub(super) fn eq(s: &[u16], value: &str) -> bool {
    s.iter().copied().eq(value.encode_utf16())
}
fn space(c: u16) -> bool {
    matches!(c,9..=13|32|160|5760|8192..=8202|8232|8233|8239|8287|12288|65279)
}
pub(super) fn trim(mut s: &[u16]) -> &[u16] {
    while s.first().is_some_and(|c| space(*c)) {
        s = &s[1..]
    }
    while s.last().is_some_and(|c| space(*c)) {
        s = &s[..s.len() - 1]
    }
    s
}
pub(super) fn truthy(a: &Arena<'_>, i: usize) -> bool {
    match a.tag(i) {
        Tag::Undefined | Tag::Null | Tag::False => false,
        Tag::Number => {
            let n = a.number(i);
            n != 0.0 && !n.is_nan()
        }
        Tag::String => !a_is_empty(a, i),
        _ => true,
    }
}
fn a_is_empty(a: &Arena<'_>, i: usize) -> bool {
    a.empty_string(i)
}
struct Stack {
    bytes: [u8; 1024],
    len: usize,
}
impl Stack {
    fn new() -> Self {
        Self {
            bytes: [0; 1024],
            len: 0,
        }
    }
    fn text(&self) -> &str {
        std::str::from_utf8(&self.bytes[..self.len]).expect("decimal ASCII")
    }
}
impl Write for Stack {
    fn write_str(&mut self, s: &str) -> std::fmt::Result {
        if self.len + s.len() > self.bytes.len() {
            return Err(std::fmt::Error);
        }
        self.bytes[self.len..self.len + s.len()].copy_from_slice(s.as_bytes());
        self.len += s.len();
        Ok(())
    }
}
impl std::io::Write for Stack {
    fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
        if self.len + bytes.len() > self.bytes.len() {
            return Err(std::io::ErrorKind::WriteZero.into());
        }
        self.bytes[self.len..self.len + bytes.len()].copy_from_slice(bytes);
        self.len += bytes.len();
        Ok(bytes.len())
    }
    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}
fn number_text(n: f64, b: &mut Budget) -> Fallible<Text> {
    if n.is_nan() {
        return ascii("NaN", b);
    }
    if n == f64::INFINITY {
        return ascii("Infinity", b);
    }
    if n == f64::NEG_INFINITY {
        return ascii("-Infinity", b);
    }
    if n == 0.0 {
        return ascii("0", b);
    }
    // serde_json's existing Ryu binary64 shortest formatter has round-to-even
    // ties. Rust Display chooses the other shortest digit for e.g.
    // 979791148435052.25 and is therefore unsuitable for JS String(number).
    let mut raw = Stack::new();
    serde_json::to_writer(&mut raw, &n.abs()).expect("bounded binary64 Ryu");
    let s = raw.text();
    let (mantissa, exp) = s.find('e').map_or((s, 0), |i| {
        (
            &s[..i],
            s[i + 1..].parse::<i32>().expect("decimal exponent"),
        )
    });
    let point = mantissa.find('.').unwrap_or(mantissa.len()) as i32;
    let mut digits = [0u8; 1024];
    let mut len = 0;
    for c in mantissa.bytes() {
        if c != b'.' {
            digits[len] = c;
            len += 1
        }
    }
    let first = digits[..len]
        .iter()
        .position(|c| *c != b'0')
        .expect("nonzero number");
    let mut last = len;
    while digits[last - 1] == b'0' {
        last -= 1
    }
    let d = &digits[first..last];
    let k = point + exp - first as i32;
    let mut out = Stack::new();
    if n < 0.0 {
        out.write_str("-").unwrap()
    }
    if k > 0 && k <= 21 {
        for i in 0..k as usize {
            out.write_char(d.get(i).copied().unwrap_or(b'0') as char)
                .unwrap()
        }
        if d.len() > k as usize {
            out.write_char('.').unwrap();
            out.write_str(std::str::from_utf8(&d[k as usize..]).unwrap())
                .unwrap()
        }
    } else if k <= 0 && k > -6 {
        out.write_str("0.").unwrap();
        for _ in 0..-k {
            out.write_char('0').unwrap()
        }
        out.write_str(std::str::from_utf8(d).unwrap()).unwrap()
    } else {
        out.write_char(d[0] as char).unwrap();
        if d.len() > 1 {
            out.write_char('.').unwrap();
            out.write_str(std::str::from_utf8(&d[1..]).unwrap())
                .unwrap()
        }
        write!(&mut out, "e{:+}", k - 1).unwrap();
    }
    ascii(out.text(), b)
}
fn ascii(s: &str, b: &mut Budget) -> Fallible<Text> {
    let mut v = Vec::new();
    b.grow(&mut v, s.len())?;
    for c in s.bytes() {
        v.push(c as u16)
    }
    b.take(s.len())?;
    b.text = b
        .text
        .checked_add(v.len())
        .ok_or(super::DecodeError::Limit)?;
    if b.text > b.limits.text_units {
        return Err(super::DecodeError::Limit.into());
    }
    Ok(v)
}
pub(super) fn string(a: &Arena<'_>, i: usize, b: &mut Budget) -> Fallible<Text> {
    b.take(1)?;
    match a.tag(i) {
        Tag::Undefined => ascii("undefined", b),
        Tag::Null => ascii("null", b),
        Tag::False => ascii("false", b),
        Tag::True => ascii("true", b),
        Tag::Number => number_text(a.number(i), b),
        Tag::String => Ok(a.text(i, b)?),
        Tag::Object => {
            if a.own_to_string(i, b)? {
                Err(Failure::Source)
            } else {
                ascii("[object Object]", b)
            }
        }
        Tag::Array => {
            let mut out = Vec::new();
            for (k, child) in a.children(i).enumerate() {
                b.take(1)?;
                if k > 0 {
                    b.push(&mut out, 44)?
                }
                if !a.nullish(child) {
                    let s = string(a, child, b)?;
                    let need = out.len() + s.len();
                    b.grow(&mut out, need)?;
                    out.extend_from_slice(&s);
                    b.drop_text(s);
                }
            }
            b.text = b
                .text
                .checked_add(out.len())
                .ok_or(super::DecodeError::Limit)?;
            if b.text > b.limits.text_units {
                return Err(super::DecodeError::Limit.into());
            }
            Ok(out)
        }
    }
}
fn number_units(s: &[u16], b: &mut Budget) -> Fallible<f64> {
    let s = trim(s);
    b.take(s.len())?;
    if s.iter().any(|c| *c > 127) {
        return Ok(f64::NAN);
    }
    let mut ascii = Vec::new();
    b.grow(&mut ascii, s.len())?;
    ascii.extend(s.iter().map(|c| *c as u8));
    let n = sop_core::money::number_from_string(std::str::from_utf8(&ascii).expect("ASCII"));
    b.release(ascii.capacity());
    Ok(n)
}
pub(super) fn number(a: &Arena<'_>, i: usize, b: &mut Budget) -> Fallible<f64> {
    b.take(1)?;
    match a.tag(i) {
        Tag::Undefined => Ok(f64::NAN),
        Tag::Null | Tag::False => Ok(0.0),
        Tag::True => Ok(1.0),
        Tag::Number => Ok(a.number(i)),
        Tag::Object => {
            if a.own_to_string(i, b)? {
                Err(Failure::Source)
            } else {
                Ok(f64::NAN)
            }
        }
        Tag::String | Tag::Array => {
            let s = string(a, i, b)?;
            let n = number_units(&s, b)?;
            b.drop_text(s);
            Ok(n)
        }
    }
}
pub(super) fn array_property(key: &[u16], len: usize) -> bool {
    if eq(key, "0") {
        return len > 0;
    }
    if !key.is_empty() && key[0] != 48 && key.iter().all(|c| (48..=57).contains(c)) {
        let mut n = 0usize;
        for c in key {
            let Some(next) = n
                .checked_mul(10)
                .and_then(|n| n.checked_add((*c - 48) as usize))
            else {
                return false;
            };
            n = next;
        }
        if n < len {
            return true;
        }
    }
    // Clean Node24 / Chromium158 Array + Object prototype string properties.
    // Symbol properties cannot be selected by parsed JSON values.
    [
        "length",
        "constructor",
        "at",
        "concat",
        "copyWithin",
        "fill",
        "find",
        "findIndex",
        "findLast",
        "findLastIndex",
        "lastIndexOf",
        "pop",
        "push",
        "reverse",
        "shift",
        "unshift",
        "slice",
        "sort",
        "splice",
        "includes",
        "indexOf",
        "join",
        "keys",
        "entries",
        "values",
        "forEach",
        "filter",
        "flat",
        "flatMap",
        "map",
        "every",
        "some",
        "reduce",
        "reduceRight",
        "toReversed",
        "toSorted",
        "toSpliced",
        "with",
        "toLocaleString",
        "toString",
        "__defineGetter__",
        "__defineSetter__",
        "hasOwnProperty",
        "__lookupGetter__",
        "__lookupSetter__",
        "isPrototypeOf",
        "propertyIsEnumerable",
        "valueOf",
        "__proto__",
    ]
    .iter()
    .any(|s| eq(key, s))
}
