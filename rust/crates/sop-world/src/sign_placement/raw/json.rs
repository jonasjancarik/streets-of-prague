use super::{Budget, DecodeError, Fallible, Text};
use std::borrow::Cow;
const NONE: usize = usize::MAX;
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Tag {
    Undefined,
    Null,
    False,
    True,
    Number,
    String,
    Array,
    Object,
}
#[derive(Clone, Copy)]
struct Node {
    tag: Tag,
    start: u32,
    end: u32,
    first: usize,
    next: usize,
    number: f64,
}
pub(super) struct Arena<'a> {
    raw: &'a str,
    nodes: Vec<Node>,
}
pub(super) struct Children<'a> {
    a: &'a Arena<'a>,
    next: usize,
}
impl Iterator for Children<'_> {
    type Item = usize;
    fn next(&mut self) -> Option<usize> {
        if self.next == NONE {
            None
        } else {
            let i = self.next;
            self.next = self.a.nodes[i].next;
            Some(i)
        }
    }
}
fn space(s: &[u8], mut i: usize) -> usize {
    while s.get(i).is_some_and(u8::is_ascii_whitespace) {
        i += 1
    }
    i
}
fn string_end(s: &[u8], mut i: usize) -> usize {
    i += 1;
    loop {
        match s[i] {
            b'"' => return i + 1,
            b'\\' => i += 2,
            _ => i += 1,
        }
    }
}
pub(super) fn utf8<'a>(bytes: &'a [u8], b: &mut Budget) -> Result<Cow<'a, str>, DecodeError> {
    let bytes = bytes.strip_prefix(&[0xef, 0xbb, 0xbf]).unwrap_or(bytes);
    b.take(bytes.len())?;
    if let Ok(s) = std::str::from_utf8(bytes) {
        return Ok(Cow::Borrowed(s));
    }
    let capacity = bytes.len().checked_mul(3).ok_or(DecodeError::Limit)?;
    b.charge(capacity)?;
    let mut out = String::new();
    out.try_reserve_exact(capacity)
        .map_err(|_| DecodeError::Allocation)?;
    let mut rest = bytes;
    while !rest.is_empty() {
        match std::str::from_utf8(rest) {
            Ok(s) => {
                out.push_str(s);
                break;
            }
            Err(e) => {
                let at = e.valid_up_to();
                out.push_str(std::str::from_utf8(&rest[..at]).expect("certified UTF8 prefix"));
                out.push('\u{fffd}');
                rest = &rest[at + e.error_len().unwrap_or(rest.len() - at)..];
            }
        }
    }
    Ok(Cow::Owned(out))
}
impl<'a> Arena<'a> {
    pub fn parse(raw: &'a str, b: &mut Budget) -> Result<Option<Self>, DecodeError> {
        // Bound depth/token count BEFORE serde's lexical validator allocates its
        // bounded container scratch. RawValue accepts lone surrogates/overflow.
        let s = raw.as_bytes();
        let mut i = 0;
        let mut depth = 0usize;
        let mut tokens = 0usize;
        while i < s.len() {
            b.take(1)?;
            match s[i] {
                b'"' => {
                    tokens += 1;
                    i += 1;
                    while i < s.len() {
                        b.take(1)?;
                        if s[i] == b'"' {
                            break;
                        }
                        if s[i] == b'\\' {
                            i += 1
                        }
                        i += 1
                    }
                }
                b'[' | b'{' => {
                    depth += 1;
                    tokens += 1;
                    if depth > b.limits.depth {
                        return Err(DecodeError::Limit);
                    }
                }
                b']' | b'}' => depth = depth.saturating_sub(1),
                b':' | b',' | b' ' | b'\r' | b'\n' | b'\t' => {}
                _ => {
                    tokens += 1;
                    while i + 1 < s.len()
                        && !matches!(s[i + 1], b',' | b'}' | b']' | b' ' | b'\n' | b'\r' | b'\t')
                    {
                        b.take(1)?;
                        i += 1
                    }
                }
            }
            if tokens > b.limits.nodes {
                return Err(DecodeError::Limit);
            }
            i += 1;
        }
        b.take(raw.len())?;
        b.charge(512)?;
        let valid = serde_json::from_str::<&serde_json::value::RawValue>(raw).is_ok();
        b.release(512);
        if !valid {
            return Ok(None);
        }
        let mut a = Self {
            raw,
            nodes: Vec::new(),
        };
        let mut pos = space(s, 0);
        a.node(&mut pos, b)?;
        Ok(Some(a))
    }
    fn node(&mut self, pos: &mut usize, b: &mut Budget) -> Result<usize, DecodeError> {
        if self.nodes.len() >= b.limits.nodes {
            return Err(DecodeError::Limit);
        }
        b.take(1)?;
        let s = self.raw.as_bytes();
        *pos = space(s, *pos);
        let start = *pos;
        let tag = match s[start] {
            b'n' => Tag::Null,
            b'f' => Tag::False,
            b't' => Tag::True,
            b'"' => Tag::String,
            b'[' => Tag::Array,
            b'{' => Tag::Object,
            _ => Tag::Number,
        };
        let at = self.nodes.len();
        b.push(
            &mut self.nodes,
            Node {
                tag,
                start: start as u32,
                end: 0,
                first: NONE,
                next: NONE,
                number: 0.0,
            },
        )?;
        if matches!(tag, Tag::Array | Tag::Object) {
            *pos += 1;
            *pos = space(s, *pos);
            let end = if tag == Tag::Array { b']' } else { b'}' };
            let mut prev = NONE;
            while s[*pos] != end {
                let child = self.node(pos, b)?;
                if prev == NONE {
                    self.nodes[at].first = child
                } else {
                    self.nodes[prev].next = child
                }
                prev = child;
                *pos = space(s, *pos);
                if s[*pos] == end {
                    break;
                }
                *pos += 1;
                *pos = space(s, *pos);
            }
            *pos += 1;
        } else if tag == Tag::String {
            *pos = string_end(s, start)
        } else {
            while *pos < s.len()
                && !matches!(s[*pos], b',' | b'}' | b']' | b' ' | b'\n' | b'\r' | b'\t')
            {
                *pos += 1
            }
        }
        self.nodes[at].end = *pos as u32;
        if tag == Tag::Number {
            b.take(*pos - start)?;
            self.nodes[at].number = self.raw[start..*pos]
                .parse()
                .expect("validated JSON number");
        }
        Ok(at)
    }
    pub fn tag(&self, i: usize) -> Tag {
        self.nodes.get(i).map_or(Tag::Undefined, |n| n.tag)
    }
    pub fn first(&self, i: usize) -> usize {
        self.nodes.get(i).map_or(NONE, |n| n.first)
    }
    pub fn children(&self, i: usize) -> Children<'_> {
        Children {
            a: self,
            next: self.first(i),
        }
    }
    pub fn fields<const N: usize>(&self, i: usize) -> [usize; N] {
        let mut out = [NONE; N];
        for (o, v) in out.iter_mut().zip(self.children(i)) {
            *o = v
        }
        out
    }
    pub fn nullish(&self, i: usize) -> bool {
        matches!(self.tag(i), Tag::Null | Tag::Undefined)
    }
    pub fn number(&self, i: usize) -> f64 {
        self.nodes[i].number
    }
    pub fn empty_string(&self, i: usize) -> bool {
        let n = &self.nodes[i];
        n.end - n.start == 2
    }
    pub fn finite_number(&self, i: usize) -> Option<f64> {
        (self.tag(i) == Tag::Number)
            .then(|| self.number(i))
            .filter(|n| n.is_finite())
    }
    pub fn property(&self, i: usize, key: &str, b: &mut Budget) -> Fallible<usize> {
        if self.tag(i) != Tag::Object {
            return Ok(NONE);
        }
        let mut out = NONE;
        let mut children = self.children(i);
        while let Some(k) = children.next() {
            b.take(1)?;
            let value = children.next().expect("validated object pair");
            if self.string_eq(k, key, b)? {
                out = value
            }
        }
        Ok(out)
    }
    pub fn own_to_string(&self, i: usize, b: &mut Budget) -> Fallible<bool> {
        Ok(self.property(i, "toString", b)? != NONE)
    }
    pub fn string_eq(&self, i: usize, value: &str, b: &mut Budget) -> Fallible<bool> {
        if self.tag(i) != Tag::String {
            return Ok(false);
        }
        let s = self.text(i, b)?;
        let yes = super::coerce::eq(&s, value);
        b.drop_text(s);
        Ok(yes)
    }
    pub fn text(&self, i: usize, b: &mut Budget) -> Result<Text, DecodeError> {
        let n = &self.nodes[i];
        let s = &self.raw[n.start as usize + 1..n.end as usize - 1];
        b.take(s.len())?;
        let mut out = Vec::new();
        b.grow(&mut out, s.len())?;
        let mut chars = s.chars();
        while let Some(c) = chars.next() {
            if c == '\\' {
                let escape = chars.next().expect("validated escape");
                let unit = match escape {
                    '"' => 34,
                    '\\' => 92,
                    '/' => 47,
                    'b' => 8,
                    'f' => 12,
                    'n' => 10,
                    'r' => 13,
                    't' => 9,
                    'u' => {
                        let mut n = 0;
                        for _ in 0..4 {
                            n = n * 16 + chars.next().expect("hex").to_digit(16).expect("hex")
                        }
                        n as u16
                    }
                    _ => unreachable!(),
                };
                out.push(unit)
            } else {
                let mut units = [0; 2];
                out.extend_from_slice(c.encode_utf16(&mut units));
            }
        }
        b.text = b.text.checked_add(out.len()).ok_or(DecodeError::Limit)?;
        if b.text > b.limits.text_units {
            return Err(DecodeError::Limit);
        }
        Ok(out)
    }
}
