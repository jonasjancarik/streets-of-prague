//! Source terrain-edges.ts shared edge height profile, for worker draping.
//! Provider-owned immutable ground/revision admission is external to this cache.
use crate::road_height::Side;
#[derive(Clone, Copy)]
pub struct Limits {
    pub entries: usize,
    pub queries: u64,
    pub bytes: usize,
    pub work: u64,
}
impl Default for Limits {
    fn default() -> Self {
        Self {
            entries: 65_536,
            queries: 4_000_000,
            bytes: 64 * 1024 * 1024,
            work: 100_000_000,
        }
    }
}
#[derive(Debug, PartialEq, Eq)]
pub enum Error<E> {
    Invalid,
    Limit,
    Allocation,
    Raw(E),
}
#[derive(Clone, Copy, PartialEq, Eq)]
struct Key {
    x: u64,
    y: u64,
    side: u16,
}
#[derive(Clone, Copy)]
struct Entry {
    key: Key,
    value: f64,
}
const EMPTY: u16 = u16::MAX;
const EPS: f64 = 1e-7;
struct Edge {
    vertical: bool,
    normal: f64,
    a: f64,
    lo: f64,
    hi: f64,
}
fn bits(v: f64) -> u64 {
    if v == 0. { 0 } else { v.to_bits() }
}
fn maximum(a: f64, b: f64) -> f64 {
    if a == 0. && b == 0. {
        f64::from_bits(a.to_bits() & b.to_bits())
    } else {
        a.max(b)
    }
}
fn minimum(a: f64, b: f64) -> f64 {
    if a == 0. && b == 0. {
        f64::from_bits(a.to_bits() | b.to_bits())
    } else {
        a.min(b)
    }
}
fn classify(x: f64, y: f64, [x0, y0, x1, y1]: [f64; 4]) -> Option<Edge> {
    if x as f32 == x0 as f32 {
        Some(Edge {
            vertical: true,
            normal: x0,
            a: y,
            lo: y0,
            hi: y1,
        })
    } else if x as f32 == x1 as f32 {
        Some(Edge {
            vertical: true,
            normal: x1,
            a: y,
            lo: y0,
            hi: y1,
        })
    } else if y as f32 == y0 as f32 {
        Some(Edge {
            vertical: false,
            normal: y0,
            a: x,
            lo: x0,
            hi: x1,
        })
    } else if y as f32 == y1 as f32 {
        Some(Edge {
            vertical: false,
            normal: y1,
            a: x,
            lo: x0,
            hi: x1,
        })
    } else {
        None
    }
}
pub struct Sampler<P> {
    raw: P,
    box_: [f64; 4],
    spacing: f64,
    limits: Limits,
    cache: Vec<Entry>,
    entries: usize,
    queries: u64,
    work: u64,
    peak: usize,
}
impl<P> Sampler<P> {
    pub fn new<E>(raw: P, box_: [f64; 4], spacing: f64, limits: Limits) -> Result<Self, Error<E>>
    where
        P: FnMut(f64, f64, Option<Side>) -> Result<f64, E>,
    {
        let hard = Limits::default();
        if limits.entries > hard.entries
            || limits.queries > hard.queries
            || limits.bytes > hard.bytes
            || limits.work > hard.work
        {
            return Err(Error::Limit);
        }
        if !box_.iter().all(|v| v.is_finite() && v.abs() <= 1e6)
            || box_[0] >= box_[2]
            || box_[1] >= box_[3]
            || !spacing.is_finite()
            || !(0.125..=4096.).contains(&spacing)
        {
            return Err(Error::Invalid);
        }
        if std::mem::size_of::<Self>() > limits.bytes {
            return Err(Error::Limit);
        }
        Ok(Self {
            raw,
            box_,
            spacing,
            limits,
            cache: Vec::new(),
            entries: 0,
            queries: 0,
            work: 0,
            peak: std::mem::size_of::<Self>(),
        })
    }
    pub fn retained_bytes(&self) -> usize {
        std::mem::size_of::<Self>() + self.cache.capacity() * std::mem::size_of::<Entry>()
    }
    pub fn peak_bytes(&self) -> usize {
        self.peak
    }
    pub fn work(&self) -> u64 {
        self.work
    }
    pub fn entries(&self) -> usize {
        self.entries
    }
    fn take<E>(&mut self, n: usize) -> Result<(), Error<E>> {
        self.work = self.work.checked_add(n as u64).ok_or(Error::Limit)?;
        if self.work > self.limits.work {
            Err(Error::Limit)
        } else {
            Ok(())
        }
    }
    fn slot<E>(&mut self, key: Key) -> Result<usize, Error<E>> {
        let mix = key.x.rotate_left(17) ^ key.y.rotate_left(41) ^ u64::from(key.side);
        let mix = (mix ^ (mix >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        let mix = (mix ^ (mix >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        let mut at = ((mix ^ (mix >> 31)) as usize) & (self.cache.len() - 1);
        loop {
            self.take(1)?;
            if self.cache[at].key.side == EMPTY || self.cache[at].key == key {
                return Ok(at);
            }
            at = (at + 1) & (self.cache.len() - 1);
        }
    }
    fn grow<E>(&mut self) -> Result<(), Error<E>> {
        let n = self.cache.len().max(8) * 2;
        let peak = self
            .retained_bytes()
            .checked_add(n * std::mem::size_of::<Entry>())
            .ok_or(Error::Limit)?;
        if peak > self.limits.bytes {
            return Err(Error::Limit);
        }
        let mut cache = Vec::new();
        cache.try_reserve_exact(n).map_err(|_| Error::Allocation)?;
        let peak = self.retained_bytes() + cache.capacity() * std::mem::size_of::<Entry>();
        if peak > self.limits.bytes {
            return Err(Error::Limit);
        }
        self.peak = self.peak.max(peak);
        self.take(n)?;
        cache.resize(
            n,
            Entry {
                key: Key {
                    x: 0,
                    y: 0,
                    side: EMPTY,
                },
                value: 0.,
            },
        );
        let old = std::mem::replace(&mut self.cache, cache);
        self.take(old.len())?;
        for e in old.iter().filter(|e| e.key.side != EMPTY) {
            let at = self.slot(e.key)?;
            self.cache[at] = *e;
        }
        Ok(())
    }
    fn raw<E>(&mut self, x: f64, y: f64, side: Option<Side>) -> Result<f64, Error<E>>
    where
        P: FnMut(f64, f64, Option<Side>) -> Result<f64, E>,
    {
        self.take(1)?;
        (self.raw)(x, y, side).map_err(Error::Raw)
    }
    fn point<E>(&mut self, e: &Edge, v: f64, side: Option<Side>) -> Result<f64, Error<E>>
    where
        P: FnMut(f64, f64, Option<Side>) -> Result<f64, E>,
    {
        let (x, y) = if e.vertical {
            (e.normal, v)
        } else {
            (v, e.normal)
        };
        let tag = match side {
            None => 0,
            Some(Side::False) => 1,
            Some(Side::True) => 2,
            Some(Side::Label(v)) => 256 + u16::from(v),
        };
        let key = Key {
            x: bits(x),
            y: bits(y),
            side: tag,
        };
        if !self.cache.is_empty() {
            let at = self.slot(key)?;
            if self.cache[at].key == key {
                return Ok(self.cache[at].value as f32 as f64);
            }
        }
        if self.entries >= self.limits.entries {
            return Err(Error::Limit);
        }
        if self.entries * 2 >= self.cache.len() {
            self.grow()?;
        }
        let value = self.raw(x, y, side)?;
        let at = self.slot(key)?;
        self.cache[at] = Entry { key, value };
        self.entries += 1;
        Ok(value as f32 as f64)
    }
    /// Interior/outside calls remain uncached and unrounded. Source NaN numeric
    /// values cache normally; unavailable raw queries must return Err instead.
    pub fn sample<E>(&mut self, x: f64, y: f64, side: Option<Side>) -> Result<f64, Error<E>>
    where
        P: FnMut(f64, f64, Option<Side>) -> Result<f64, E>,
    {
        self.queries = self.queries.checked_add(1).ok_or(Error::Limit)?;
        self.take(1)?;
        if self.queries > self.limits.queries {
            return Err(Error::Limit);
        }
        if ![x, y].iter().all(|v| v.is_finite() && v.abs() <= 1e6) {
            return Err(Error::Invalid);
        }
        let Some(e) = classify(x, y, self.box_) else {
            return self.raw(x, y, side);
        };
        if e.a < e.lo - EPS || e.a > e.hi + EPS {
            return self.raw(x, y, side);
        }
        let u = e.a as f32 as f64;
        let start = (maximum(e.lo, minimum(e.hi, e.a)) / self.spacing).floor() * self.spacing;
        let lo = maximum(e.lo, start);
        let hi = minimum(e.hi, start + self.spacing);
        if (e.a - e.lo).abs() < EPS {
            return self.point(&e, e.lo, side);
        }
        if (e.a - e.hi).abs() < EPS {
            return self.point(&e, e.hi, side);
        }
        let a = lo as f32 as f64;
        let b = hi as f32 as f64;
        if b - a <= EPS {
            return self.point(&e, lo, side);
        }
        let t = maximum(0., minimum(1., (u - a) / (b - a)));
        Ok(self.point(&e, lo, side)? * (1. - t) + self.point(&e, hi, side)? * t)
    }
}
