//! Source traffic-sign catalogue and placement. Complete decoded worker arrays
//! and actual ready collider/height providers are required; native admission,
//! raw asset decoding, atlas creation and paid parking producers are separate.
use serde::{Deserialize, Serialize};
use std::mem::size_of;
mod direction_posts;
mod directions;
pub mod geometry;
pub mod raw;
mod worker;
pub use direction_posts::{BodyPlacement, GantryPlacement, PreparedDirections, prepare_directions};
pub use worker::{
    POST_OWNER, PostGroup, PreparedWorker, WorkerInput, WorkerPost, prepare_worker,
    source_ground_absent,
};
pub mod parking;
mod posts;
pub use directions::{
    Branch, DirectionKind, DirectionSign, Face, FaceKind, Gantry, Layout, Panel, PlateColour, Rect,
    prepare_layout,
};
pub use posts::{
    Environment, Post, PreparedPosts, ProviderError, Standing, prepare_posts, prepare_tile_posts,
    select_points, stand,
};
pub type Point = [f32; 4];
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Shape {
    Disc,
    Square,
    Give,
    Octagon,
    Diamond,
    Rect,
    Plate,
    Box,
}
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq)]
pub struct Style {
    pub shape: Shape,
    pub w: f64,
    pub h: f64,
    pub rank: u8,
}
fn appearance(shape: Shape, w: f64, h: f64, rank: u8) -> Option<Style> {
    Some(Style { shape, w, h, rank })
}
fn decimal_digits(s: &str) -> bool {
    !s.is_empty() && s.bytes().all(|c| c.is_ascii_digit())
}
fn digits_or_dots(s: &str) -> bool {
    !s.is_empty() && s.bytes().all(|c| c.is_ascii_digit() || c == b'.')
}
pub(crate) fn ecma_space(c: char) -> bool {
    matches!(c,'\u{9}'..='\u{d}'|'\u{20}'|'\u{a0}'|'\u{1680}'|'\u{2000}'..='\u{200a}'|'\u{2028}'|'\u{2029}'|'\u{202f}'|'\u{205f}'|'\u{3000}'|'\u{feff}')
}
/// Actual signStyle, including its lexical numeric patterns, not validation of
/// legal sign values. Callers preparing assets bound input text before this call.
pub fn style(name: &str) -> Option<Style> {
    use Shape::*;
    match name {
        "give way" => return appearance(Give, 0.75, 0.65, 0),
        "stop" => return appearance(Octagon, 0.6, 0.6, 0),
        "main road" => return appearance(Diamond, 0.6, 0.6, 0),
        "keep right board" => return appearance(Rect, 0.25, 1., 2),
        "crossing lit" => return appearance(Box, 0.7, 0.7, 3),
        "except access" => return appearance(Plate, 0.55, 0.25, 9),
        "one way" | "crossing" | "speed bump" => return appearance(Square, 0.5, 0.5, 3),
        "roundabout" | "ahead only" | "left only" | "right only" => {
            return appearance(Disc, 0.6, 0.6, 2);
        }
        "no entry" | "no lorries" | "no motor vehicles" | "no left turn" | "no right turn" => {
            return appearance(Disc, 0.6, 0.6, 1);
        }
        _ => {}
    }
    if name
        .strip_prefix("speed ")
        .is_some_and(|s| decimal_digits(s.strip_suffix(" end").unwrap_or(s)))
        || name.strip_prefix("weight ").is_some_and(digits_or_dots)
        || name.strip_prefix("height ").is_some_and(digits_or_dots)
    {
        return appearance(Disc, 0.6, 0.6, 1);
    }
    if matches!(name, "living street" | "living street end") {
        return appearance(Rect, 0.75, 0.5, 1);
    }
    if matches!(name, "pedestrian zone" | "pedestrian zone end")
        || name
            .strip_prefix("zone ")
            .is_some_and(|s| decimal_digits(s.strip_suffix(" end").unwrap_or(s)))
    {
        return appearance(Rect, 0.5, 0.7, 1);
    }
    if matches!(name, "parking RES" | "parking MIX" | "parking VIS") {
        return appearance(Rect, 0.5, 0.7, 3);
    }
    if name == "parking plate VIS" {
        return appearance(Plate, 0.5, 0.36, 9);
    }
    if let Some(s) = name.strip_prefix("parking plate ")
        && let Some(zone) = s.strip_prefix("RES ").or_else(|| s.strip_prefix("MIX "))
        && !zone.is_empty()
        && !zone.chars().any(ecma_space)
    {
        return appearance(Plate, 0.5, 0.5, 9);
    }
    None
}
#[derive(Clone, Copy)]
pub struct Limits {
    pub names: usize,
    pub points: usize,
    pub posts: usize,
    pub slots: usize,
    pub text: usize,
    pub bytes: usize,
    pub work: u64,
    pub queries: usize,
    pub directions: usize,
    pub faces: usize,
    pub branches: usize,
    pub labels: usize,
}
impl Default for Limits {
    fn default() -> Self {
        Self {
            names: 4096,
            points: 65536,
            posts: 131072,
            slots: 65536,
            text: 16 * 1024 * 1024,
            bytes: 128 * 1024 * 1024,
            work: 100_000_000,
            queries: 4_000_000,
            directions: 16384,
            faces: 131072,
            branches: 131072,
            labels: 262144,
        }
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Error {
    Invalid,
    Limit,
    Allocation,
    Provider(ProviderError),
}
fn text_valid(s: &str) -> bool {
    s.len() <= 4096 * 4 && s.encode_utf16().take(4097).count() <= 4096
}
pub struct Catalogue {
    names: Vec<String>,
    cols: usize,
    limits: Limits,
}
impl Catalogue {
    /// Takes a complete actual worker name snapshot and its fixed source cols.
    /// No reader, missing-file fallback or automatic atlas growth is invented.
    pub fn new(names: Vec<String>, cols: usize, limits: Limits) -> Result<Self, Error> {
        let mut b = Budget::new(limits)?;
        if cols == 0 || cols > 256 || names.len() >= cols * cols {
            return Err(Error::Invalid);
        }
        if names.len() > limits.names {
            return Err(Error::Limit);
        }
        b.bytes(size_of::<Self>() + names.capacity() * size_of::<String>())?;
        let mut text = 0usize;
        for s in &names {
            b.take(1 + s.len())?;
            b.bytes(s.capacity())?;
            text = text.checked_add(s.len()).ok_or(Error::Limit)?;
            if text > limits.text || !text_valid(s) {
                return Err(Error::Limit);
            }
        }
        Ok(Self {
            names,
            cols,
            limits,
        })
    }
    pub fn names(&self) -> &[String] {
        &self.names
    }
    pub fn cols(&self) -> usize {
        self.cols
    }
    pub fn retained_bytes(&self) -> usize {
        size_of::<Self>()
            + self.names.capacity() * size_of::<String>()
            + self.names.iter().map(String::capacity).sum::<usize>()
    }
    /// Source signIndex: Some(index), or None for its -1 (no style/free cell).
    /// Append is atomic; all temporary old/new allocation overlap is precharged.
    pub fn index(&mut self, name: &str) -> Result<Option<u32>, Error> {
        let mut b = Budget::new(self.limits)?;
        b.bytes(self.retained_bytes())?;
        self.index_in(name, &mut b)
    }
    /// Caller has charged the retained catalogue; all requests in a preparation
    /// job share this budget. Public index remains the same standalone wrapper.
    fn index_in(&mut self, name: &str, b: &mut Budget) -> Result<Option<u32>, Error> {
        b.take(self.names.len())?;
        if !text_valid(name) {
            return Err(Error::Limit);
        }
        for (i, s) in self.names.iter().enumerate() {
            b.take(1 + s.len().min(name.len()))?;
            if s == name {
                return Ok(Some(i as u32));
            }
        }
        b.take(name.len())?;
        if self.names.len() + 1 >= self.cols * self.cols || style(name).is_none() {
            return Ok(None);
        }
        if self.names.len() >= self.limits.names {
            return Err(Error::Limit);
        }
        b.take(self.names.len())?;
        let text = self
            .names
            .iter()
            .try_fold(name.len(), |n, s| n.checked_add(s.len()))
            .ok_or(Error::Limit)?;
        if text > self.limits.text {
            return Err(Error::Limit);
        }
        b.text = b.text.checked_add(name.len()).ok_or(Error::Limit)?;
        if b.text > b.limits.text {
            return Err(Error::Limit);
        }
        b.bytes(name.len())?;
        b.take(name.len())?;
        let mut new = String::new();
        new.try_reserve_exact(name.len())
            .map_err(|_| Error::Allocation)?;
        new.push_str(name);
        if self.names.len() == self.names.capacity() {
            let old = self.names.capacity() * size_of::<String>();
            b.bytes(
                (self.names.len() + 1)
                    .checked_mul(size_of::<String>())
                    .ok_or(Error::Limit)?,
            )?;
            self.names
                .try_reserve_exact(1)
                .map_err(|_| Error::Allocation)?;
            b.bytes -= old;
        }
        let index = self.names.len();
        self.names.push(new);
        Ok(Some(index as u32))
    }
}
pub(super) struct Budget<'a> {
    limits: Limits,
    bytes: usize,
    work: u64,
    queries: usize,
    slots: usize,
    text: usize,
    branches: usize,
    labels: usize,
    cancel: Option<&'a dyn geometry::Control>,
    cancelled: bool,
}
impl<'a> Budget<'a> {
    fn new(limits: Limits) -> Result<Self, Error> {
        let m = Limits::default();
        if limits.names > m.names
            || limits.points > m.points
            || limits.posts > m.posts
            || limits.slots > m.slots
            || limits.text > m.text
            || limits.bytes > m.bytes
            || limits.work > m.work
            || limits.queries > m.queries
            || limits.directions > m.directions
            || limits.faces > m.faces
            || limits.branches > m.branches
            || limits.labels > m.labels
        {
            return Err(Error::Limit);
        }
        let mut b = Self {
            limits,
            bytes: 0,
            work: 0,
            queries: 0,
            slots: 0,
            text: 0,
            branches: 0,
            labels: 0,
            cancel: None,
            cancelled: false,
        };
        b.bytes(size_of::<PreparedPosts>() + 8 * size_of::<Vec<u8>>())?;
        Ok(b)
    }
    fn take(&mut self, n: usize) -> Result<(), Error> {
        self.check_cancel()?;
        self.work = self.work.checked_add(n as u64).ok_or(Error::Limit)?;
        if self.work > self.limits.work {
            return Err(Error::Limit);
        }
        Ok(())
    }
    fn bytes(&mut self, n: usize) -> Result<(), Error> {
        self.check_cancel()?;
        self.bytes = self.bytes.checked_add(n).ok_or(Error::Limit)?;
        if self.bytes > self.limits.bytes {
            return Err(Error::Limit);
        }
        Ok(())
    }
    fn reserve<T>(&mut self, n: usize) -> Result<Vec<T>, Error> {
        self.bytes(n.checked_mul(size_of::<T>()).ok_or(Error::Limit)?)?;
        let mut v = Vec::new();
        v.try_reserve_exact(n).map_err(|_| Error::Allocation)?;
        Ok(v)
    }
    fn grow<T>(&mut self, v: &mut Vec<T>, maximum: usize) -> Result<(), Error> {
        self.check_cancel()?;
        if v.len() >= maximum {
            return Err(Error::Limit);
        }
        if v.len() == v.capacity() {
            let old = v.capacity();
            self.take(v.len())?;
            let next = old.saturating_mul(2).max(4).min(maximum);
            self.bytes(next.checked_mul(size_of::<T>()).ok_or(Error::Limit)?)?;
            v.try_reserve_exact(next - v.len())
                .map_err(|_| Error::Allocation)?;
            self.bytes -= old * size_of::<T>();
        }
        Ok(())
    }
    fn sort(&mut self, n: usize) -> Result<(), Error> {
        let log = usize::BITS - n.max(1).leading_zeros();
        self.take(
            n.checked_mul(log as usize)
                .and_then(|v| v.checked_mul(2))
                .ok_or(Error::Limit)?,
        )
    }
    fn check_cancel(&mut self) -> Result<(), Error> {
        if self.cancel.is_some_and(geometry::Control::cancelled) {
            self.cancelled = true;
            return Err(Error::Limit);
        }
        Ok(())
    }
    fn controlled(limits: Limits, control: &'a dyn geometry::Control) -> Result<Self, Error> {
        let mut b = Self::new(limits)?;
        b.cancel = Some(control);
        b.check_cancel()?;
        Ok(b)
    }
}
