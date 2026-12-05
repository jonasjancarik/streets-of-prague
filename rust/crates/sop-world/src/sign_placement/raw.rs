//! Actual JSON-reader results, before native data admission. Text is UTF16 and
//! numeric fields may be nonfinite. A receipt is immutable and retains every
//! source-accepted row; projection never repairs or deletes malformed rows.
use super::{DirectionKind, PlateColour};
use std::mem::size_of;
mod coerce;
mod json;
mod native;
pub use native::{AdmissionError, AdmissionLimits, Asset, NativeTurns, admit_native};
pub type Text = Vec<u16>;
#[derive(Clone, Copy)]
pub struct ReaderLimits {
    pub raw_bytes: usize,
    pub depth: usize,
    pub nodes: usize,
    pub names: usize,
    pub points: usize,
    pub turn_rows: usize,
    pub directions: usize,
    pub branches: usize,
    pub text_units: usize,
    pub bytes: usize,
    pub work: u64,
}
impl Default for ReaderLimits {
    fn default() -> Self {
        Self {
            raw_bytes: 64 * 1024 * 1024,
            depth: 64,
            nodes: 2_000_000,
            names: 262144,
            points: 262144,
            turn_rows: 262144,
            directions: 65536,
            branches: 262144,
            text_units: 16 * 1024 * 1024,
            bytes: 128 * 1024 * 1024,
            work: 100_000_000,
        }
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DecodeError {
    Limit,
    Allocation,
}
#[derive(Debug)]
pub struct Turn {
    pub angle: f64,
    pub text: Text,
}
#[derive(Debug)]
pub struct JunctionTurns {
    pub key: Text,
    pub rows: Vec<Turn>,
}
/// Source retains the original JSON colour when String(value) is recognised.
/// Parsed JSON can produce that string only directly or through single-element
/// array nesting. This compact representation preserves that exact structure.
#[derive(Debug)]
pub struct Colour {
    pub name: PlateColour,
    pub array_depth: usize,
}
#[derive(Debug)]
pub struct RawBranch {
    pub turn: f64,
    pub places: Vec<Text>,
    pub refs: Vec<Text>,
    pub symbol: Text,
    pub colour: Colour,
}
#[derive(Debug)]
pub struct RawPanel {
    pub first: f64,
    pub last: f64,
    pub places: Vec<Text>,
    pub refs: Vec<Text>,
    pub symbol: Text,
    pub colour: Colour,
    pub turns: Vec<Text>,
}
#[derive(Debug)]
pub struct RawGantry {
    pub panels: Vec<RawPanel>,
    pub lanes: f64,
    pub half: f64,
}
#[derive(Debug)]
pub struct RawDirection {
    pub x: f64,
    pub y: f64,
    pub angle: f64,
    pub kind: DirectionKind,
    pub branches: Vec<RawBranch>,
    pub gantry: Option<RawGantry>,
}
#[derive(Debug)]
pub struct DecodedSource {
    names: Vec<Text>,
    cols: usize,
    points: Vec<super::Point>,
    turns: Vec<JunctionTurns>,
    directions: Vec<RawDirection>,
    /// Conservative live capacity charge, including caller bytes and scratch.
    peak_bytes: usize,
    work: u64,
}
impl DecodedSource {
    pub fn names(&self) -> &[Text] {
        &self.names
    }
    pub fn cols(&self) -> usize {
        self.cols
    }
    pub fn points(&self) -> &[super::Point] {
        &self.points
    }
    /// Transfer only the original ordered turn rows; all other decoded owners drop.
    pub(crate) fn into_paint_turns(self) -> Vec<JunctionTurns> { self.turns }
    pub fn turns(&self) -> &[JunctionTurns] {
        &self.turns
    }
    pub fn directions(&self) -> &[RawDirection] {
        &self.directions
    }
    pub fn peak_bytes(&self) -> usize {
        self.peak_bytes
    }
    pub fn work(&self) -> u64 {
        self.work
    }
}
struct Budget {
    limits: ReaderLimits,
    live: usize,
    peak: usize,
    work: u64,
    text: usize,
    branches: usize,
}
impl Budget {
    fn new(limits: ReaderLimits) -> Self {
        Self {
            limits,
            live: 0,
            peak: 0,
            work: 0,
            text: 0,
            branches: 0,
        }
    }
    fn take(&mut self, n: usize) -> Result<(), DecodeError> {
        self.work = self.work.checked_add(n as u64).ok_or(DecodeError::Limit)?;
        if self.work > self.limits.work {
            return Err(DecodeError::Limit);
        }
        Ok(())
    }
    fn charge(&mut self, n: usize) -> Result<(), DecodeError> {
        self.live = self.live.checked_add(n).ok_or(DecodeError::Limit)?;
        if self.live > self.limits.bytes {
            return Err(DecodeError::Limit);
        }
        self.peak = self.peak.max(self.live);
        Ok(())
    }
    fn release(&mut self, n: usize) {
        self.live -= n;
    }
    fn grow<T>(&mut self, v: &mut Vec<T>, need: usize) -> Result<(), DecodeError> {
        if need <= v.capacity() {
            return Ok(());
        }
        self.take(v.len())?;
        let cap = need
            .max(v.capacity().checked_mul(2).ok_or(DecodeError::Limit)?)
            .max(4);
        let old = v.capacity() * size_of::<T>();
        let requested = cap.checked_mul(size_of::<T>()).ok_or(DecodeError::Limit)?;
        self.charge(requested)?;
        v.try_reserve_exact(cap - v.len())
            .map_err(|_| DecodeError::Allocation)?;
        if v.capacity() != cap {
            self.charge((v.capacity() - cap) * size_of::<T>())?;
        }
        self.release(old);
        Ok(())
    }
    fn push<T>(&mut self, v: &mut Vec<T>, value: T) -> Result<(), DecodeError> {
        self.grow(v, v.len() + 1)?;
        v.push(value);
        Ok(())
    }
    fn units(&mut self, units: &[u16]) -> Result<Text, DecodeError> {
        self.take(units.len())?;
        self.text = self
            .text
            .checked_add(units.len())
            .ok_or(DecodeError::Limit)?;
        if self.text > self.limits.text_units {
            return Err(DecodeError::Limit);
        }
        let mut v = Vec::new();
        self.grow(&mut v, units.len())?;
        v.extend_from_slice(units);
        Ok(v)
    }
    fn drop_text(&mut self, v: Text) {
        self.release(v.capacity() * 2);
    }
}
#[derive(Debug)]
enum Failure {
    Source,
    Resource(DecodeError),
}
impl From<DecodeError> for Failure {
    fn from(e: DecodeError) -> Self {
        Self::Resource(e)
    }
}
type Fallible<T> = Result<T, Failure>;
fn native_colour(name: &[u16]) -> Option<PlateColour> {
    if coerce::eq(name, "green") {
        Some(PlateColour::Green)
    } else if coerce::eq(name, "blue") {
        Some(PlateColour::Blue)
    } else if coerce::eq(name, "white") {
        Some(PlateColour::White)
    } else if coerce::eq(name, "brown") {
        Some(PlateColour::Brown)
    } else {
        None
    }
}
fn colour(a: &json::Arena<'_>, at: usize, b: &mut Budget) -> Fallible<Colour> {
    let s = coerce::string(a, at, b)?;
    let matched = native_colour(&s);
    b.drop_text(s);
    let Some(name) = matched else {
        return Ok(Colour {
            name: PlateColour::Blue,
            array_depth: 0,
        });
    };
    let mut depth = 0;
    let mut i = at;
    while a.tag(i) == json::Tag::Array {
        depth += 1;
        i = a.first(i);
    }
    Ok(Colour {
        name,
        array_depth: depth,
    })
}
fn labels(
    a: &json::Arena<'_>,
    at: usize,
    trim: bool,
    separator: u16,
    b: &mut Budget,
) -> Fallible<Vec<Text>> {
    let s = if a.nullish(at) {
        b.units(&[])?
    } else {
        coerce::string(a, at, b)?
    };
    let mut out = Vec::new();
    for part in s.split(|c| *c == separator) {
        b.take(1 + part.len())?;
        let part = if trim { coerce::trim(part) } else { part };
        if !trim || !part.is_empty() {
            let p = b.units(part)?;
            b.push(&mut out, p)?;
        }
    }
    b.drop_text(s);
    Ok(out)
}
fn symbol(a: &json::Arena<'_>, at: usize, b: &mut Budget) -> Fallible<Text> {
    let s = if a.nullish(at) {
        b.units(&[])?
    } else {
        coerce::string(a, at, b)?
    };
    let end = s.iter().position(|c| *c == 59).unwrap_or(s.len());
    let out = b.units(&s[..end])?;
    b.drop_text(s);
    Ok(out)
}
fn number_or_zero(a: &json::Arena<'_>, at: usize, b: &mut Budget) -> Fallible<f64> {
    let n = coerce::number(a, at, b)?;
    Ok(if n == 0.0 || n.is_nan() { 0.0 } else { n })
}
fn directions(a: &json::Arena<'_>, rows: usize, b: &mut Budget) -> Fallible<Vec<RawDirection>> {
    let mut out = Vec::new();
    if a.tag(rows) != json::Tag::Array {
        return Ok(out);
    }
    for row in a.children(rows) {
        b.take(1)?;
        if a.tag(row) != json::Tag::Array {
            continue;
        }
        let fields = a.fields::<8>(row);
        if a.tag(fields[4]) != json::Tag::Array {
            continue;
        }
        let (Some(x), Some(y)) = (a.finite_number(fields[0]), a.finite_number(fields[1])) else {
            continue;
        };
        let kind = if a.string_eq(fields[3], "plates", b)? {
            DirectionKind::Plates
        } else if a.string_eq(fields[3], "board", b)? {
            DirectionKind::Board
        } else if a.string_eq(fields[3], "gantry", b)? {
            DirectionKind::Gantry
        } else {
            continue;
        };
        let mut branches = Vec::new();
        let mut gantry = None;
        if kind == DirectionKind::Gantry {
            let lanes = number_or_zero(a, fields[5], b)?;
            let half = number_or_zero(a, fields[7], b)?;
            let mut panels = Vec::new();
            for p in a.children(fields[4]) {
                b.take(1)?;
                if a.tag(p) != json::Tag::Array {
                    continue;
                }
                b.branches += 1;
                if b.branches > b.limits.branches {
                    return Err(DecodeError::Limit.into());
                }
                let f = a.fields::<7>(p);
                let panel = RawPanel {
                    first: number_or_zero(a, f[0], b)?,
                    last: number_or_zero(a, f[1], b)?,
                    places: labels(a, f[2], true, 59, b)?,
                    refs: labels(a, f[3], true, 59, b)?,
                    symbol: symbol(a, f[4], b)?,
                    colour: colour(a, f[5], b)?,
                    turns: labels(a, f[6], false, 124, b)?,
                };
                // The source maps every panel before filtering it. Conservative
                // accounting deliberately retains rejected temporary capacity.
                if panel.first >= 0.0 && panel.last >= panel.first && panel.last < lanes {
                    b.push(&mut panels, panel)?;
                }
            }
            if panels.is_empty() || lanes <= 0.0 || half <= 0.0 {
                continue;
            }
            gantry = Some(RawGantry {
                panels,
                lanes,
                half,
            });
        } else {
            for p in a.children(fields[4]) {
                b.take(1)?;
                if a.tag(p) != json::Tag::Array {
                    continue;
                }
                b.branches += 1;
                if b.branches > b.limits.branches {
                    return Err(DecodeError::Limit.into());
                }
                let f = a.fields::<5>(p);
                let branch = RawBranch {
                    turn: number_or_zero(a, f[0], b)?,
                    places: labels(a, f[1], true, 59, b)?,
                    refs: labels(a, f[2], true, 59, b)?,
                    symbol: symbol(a, f[3], b)?,
                    colour: colour(a, f[4], b)?,
                };
                b.push(&mut branches, branch)?;
            }
            if branches.is_empty() {
                continue;
            }
        }
        if out.len() >= b.limits.directions {
            return Err(DecodeError::Limit.into());
        }
        let angle = coerce::number(a, fields[2], b)? * std::f64::consts::PI / 180.0;
        b.push(
            &mut out,
            RawDirection {
                x,
                y,
                angle,
                kind,
                branches,
                gantry,
            },
        )?;
    }
    Ok(out)
}
fn read(a: &json::Arena<'_>, b: &mut Budget) -> Fallible<DecodedSource> {
    let signs = a.property(0, "signs", b)?;
    let points = a.property(0, "points", b)?;
    if a.tag(signs) != json::Tag::Array || a.tag(points) != json::Tag::Array {
        return Err(Failure::Source);
    }
    let mut names = Vec::new();
    for i in a.children(signs) {
        b.take(1)?;
        if names.len() >= b.limits.names {
            return Err(DecodeError::Limit.into());
        }
        let name = coerce::string(a, i, b)?;
        b.push(&mut names, name)?;
    }
    let cols = ((names.len() + 81) as f64).sqrt().ceil() as usize;
    let mut packed = Vec::new();
    for row in a.children(points) {
        b.take(1)?;
        if a.tag(row) != json::Tag::Array {
            continue;
        }
        let f = a.fields::<4>(row);
        // Property lookup occurs before the finite-coordinate guards.
        let key = coerce::string(a, f[2], b)?;
        let exists = coerce::array_property(&key, names.len());
        b.drop_text(key);
        if !exists {
            continue;
        }
        let (Some(x), Some(y)) = (a.finite_number(f[0]), a.finite_number(f[1])) else {
            continue;
        };
        if packed.len() >= b.limits.points {
            return Err(DecodeError::Limit.into());
        }
        // Source Float32Array construction follows ALL turns; conversion is
        // delayed below, because ToNumber(sign) may throw after turn coercions.
        let angle = if coerce::truthy(a, f[3]) {
            coerce::number(a, f[3], b)?
        } else {
            0.0
        } * std::f64::consts::PI
            / 180.0;
        b.push(&mut packed, (f[2], x, y, angle))?;
    }
    let turns = a.property(0, "turns", b)?;
    let mut by_node: Vec<JunctionTurns> = Vec::new();
    let mut count = 0;
    // Bounded owned index for actual JS Map lookup. Rows remain in first-key
    // insertion order. Fixed slots avoid per-key allocator nodes and preserve
    // fallible allocation; probes/comparisons are explicitly work-metered.
    let mut valid = 0usize;
    if a.tag(turns) == json::Tag::Array {
        for row in a.children(turns) {
            b.take(1)?;
            if a.tag(row) == json::Tag::Array && a.tag(a.fields::<3>(row)[2]) == json::Tag::String {
                valid += 1;
                if valid > b.limits.turn_rows {
                    return Err(DecodeError::Limit.into());
                }
            }
        }
    }
    let capacity = if valid == 0 {
        0
    } else {
        (valid * 2).next_power_of_two()
    };
    let mut index = Vec::new();
    b.grow(&mut index, capacity)?;
    index.resize(capacity, usize::MAX);
    b.take(capacity)?;
    if a.tag(turns) == json::Tag::Array {
        for row in a.children(turns) {
            b.take(1)?;
            if a.tag(row) != json::Tag::Array {
                continue;
            }
            let f = a.fields::<3>(row);
            if a.tag(f[2]) != json::Tag::String {
                continue;
            }
            count += 1;
            if count > b.limits.turn_rows {
                return Err(DecodeError::Limit.into());
            }
            let key = coerce::string(a, f[0], b)?;
            b.take(key.len())?;
            let mut hash = 0xcbf29ce484222325u64;
            for c in &key {
                hash = (hash ^ (*c as u64)).wrapping_mul(0x100000001b3)
            }
            let mut slot = hash as usize & (capacity - 1);
            let found = loop {
                b.take(1)?;
                let i = index[slot];
                if i == usize::MAX {
                    break None;
                }
                b.take(1 + by_node[i].key.len().max(key.len()))?;
                if by_node[i].key == key {
                    break Some(i);
                }
                slot = (slot + 1) & (capacity - 1);
            };
            let angle = coerce::number(a, f[1], b)? * std::f64::consts::PI / 180.0;
            let text = a.text(f[2], b)?;
            let turn = Turn { angle, text };
            if let Some(i) = found {
                b.drop_text(key);
                b.push(&mut by_node[i].rows, turn)?;
            } else {
                let mut rows = Vec::new();
                b.push(&mut rows, turn)?;
                index[slot] = by_node.len();
                b.push(&mut by_node, JunctionTurns { key, rows })?;
            }
        }
    }
    b.release(index.capacity() * size_of::<usize>());
    drop(index);
    let mut out_points = Vec::new();
    b.grow(&mut out_points, packed.len())?;
    for &(id, x, y, angle) in &packed {
        b.take(1)?;
        out_points.push([
            coerce::number(a, id, b)? as f32,
            x as f32,
            y as f32,
            angle as f32,
        ]);
    }
    b.release(packed.capacity() * size_of::<(usize, f64, f64, f64)>());
    drop(packed);
    let directions = directions(a, a.property(0, "directions", b)?, b)?;
    Ok(DecodedSource {
        names,
        cols,
        points: out_points,
        turns: by_node,
        directions,
        peak_bytes: b.peak,
        work: b.work,
    })
}
/// None is the actual source JSON/schema/coercion refusal. Resource failures are
/// explicit and publish no receipt. Networking, aborts and timers remain host
/// responsibilities. Vanilla parsed-JSON builtins are pinned by the oracle.
pub fn decode_source(
    bytes: &[u8],
    limits: ReaderLimits,
) -> Result<Option<DecodedSource>, DecodeError> {
    let max = ReaderLimits::default();
    if limits.raw_bytes > max.raw_bytes
        || limits.depth > max.depth
        || limits.nodes > max.nodes
        || limits.names > max.names
        || limits.points > max.points
        || limits.turn_rows > max.turn_rows
        || limits.directions > max.directions
        || limits.branches > max.branches
        || limits.text_units > max.text_units
        || limits.bytes > max.bytes
        || limits.work > max.work
    {
        return Err(DecodeError::Limit);
    }
    if bytes.len() > limits.raw_bytes {
        return Err(DecodeError::Limit);
    }
    let mut b = Budget::new(limits);
    b.charge(bytes.len() + size_of::<DecodedSource>())?;
    let text = json::utf8(bytes, &mut b)?;
    let Some(arena) = json::Arena::parse(&text, &mut b)? else {
        return Ok(None);
    };
    match read(&arena, &mut b) {
        Ok(out) => Ok(Some(out)),
        Err(Failure::Source) => Ok(None),
        Err(Failure::Resource(e)) => Err(e),
    }
}
