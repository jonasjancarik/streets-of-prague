//! Source Weather state and independent weather RNG, without shader/global mutation.
use crate::season::Season;
use serde::{Deserialize, Serialize};
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    Clear,
    Cloudy,
    Rain,
    Storm,
    Mist,
    Snow,
}
pub const KINDS: [Kind; 6] = [
    Kind::Clear,
    Kind::Cloudy,
    Kind::Rain,
    Kind::Storm,
    Kind::Mist,
    Kind::Snow,
];
impl Kind {
    pub fn parse(s: &str) -> Option<Self> {
        match s {
            "clear" => Some(Self::Clear),
            "cloudy" => Some(Self::Cloudy),
            "rain" => Some(Self::Rain),
            "storm" => Some(Self::Storm),
            "mist" => Some(Self::Mist),
            "snow" => Some(Self::Snow),
            _ => None,
        }
    }
    pub fn automatic(self) -> Self {
        if self == Self::Mist {
            Self::Cloudy
        } else {
            self
        }
    }
}
#[derive(Clone, Copy, Debug, Default, Serialize)]
pub struct Conditions {
    pub cloud: f64,
    pub rain: f64,
    pub storm: f64,
    pub snow: f64,
    pub mist: f64,
    pub wet: f64,
    pub cover: f64,
    pub cleared: f64,
    pub flash: f64,
    pub strikes: u64,
}
const LOOK: [[f64; 5]; 6] = [
    [0., 0., 0., 0., 0.],
    [0.55, 0., 0., 0., 0.],
    [1., 1., 0., 0., 0.12],
    [1., 1., 1., 0., 0.2],
    [0.6, 0., 0., 0., 1.],
    [0.95, 0., 0., 1., 0.15],
];
// SEASONS order, then KINDS order. Mist is deliberately excluded from rolls below.
const CHANCES: [[f64; 6]; 4] = [
    [4., 2., 2., 0.3, 0.5, 0.2],
    [6., 2., 1.5, 0.7, 0.2, 0.],
    [3.5, 2., 2.5, 0.1, 2., 0.2],
    [2.5, 2.5, 1., 0., 2., 3.],
];
const TRAFFIC: [f64; 24] = [
    0.05, 0.03, 0.02, 0.02, 0.05, 0.2, 0.5, 0.85, 1., 1., 1., 1., 1., 1., 1., 1., 1., 1., 0.9, 0.7,
    0.5, 0.35, 0.2, 0.1,
];
const FLICKER: [(f64, f64); 6] = [
    (0., 1.),
    (0.07, 0.15),
    (0.14, 0.85),
    (0.22, 0.3),
    (0.3, 0.5),
    (0.7, 0.),
];
pub const LIVE_LASTS: f64 = 45. * 60.;
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Error {
    Invalid,
    InvalidRandom,
    Limit,
}
impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{self:?}")
    }
}
impl std::error::Error for Error {}
type Result<T> = std::result::Result<T, Error>;
#[derive(Clone, Debug)]
pub struct Weather {
    kind: Kind,
    pub fixed: bool,
    pub live: bool,
    now: Conditions,
    live_until: f64,
    next: f64,
    flash_t: f64,
    last_t: f64,
    rng: u32,
}
fn clock_valid(t: f64) -> bool {
    t.is_finite() && (0. ..604800.).contains(&t)
}
fn toward(v: f64, target: f64, rate: f64, dt: f64) -> f64 {
    if v < target {
        target.min(v + rate * dt)
    } else {
        target.max(v - rate * dt)
    }
}
impl Weather {
    /// Seed is actual floor(Math.random()*2147483646)+1. Its stream is separate
    /// from main.ts seeded(), and lightning uses the supplied ambient draw.
    pub fn new(asked: Option<Kind>, clock: f64, season: Season, seed: u32) -> Result<Self> {
        if !clock_valid(clock) || seed == 0 || seed >= 2147483647 {
            return Err(Error::Invalid);
        }
        let mut w = Self {
            kind: Kind::Clear,
            fixed: asked.is_some(),
            live: false,
            now: Conditions::default(),
            live_until: 0.,
            next: 0.,
            flash_t: f64::INFINITY,
            last_t: clock,
            rng: seed,
        };
        w.kind = asked.unwrap_or_else(|| w.pick(clock, season));
        w.settle();
        w.next = clock + w.span();
        Ok(w)
    }
    fn random(&mut self) -> f64 {
        self.rng = ((u64::from(self.rng) * 16807) % 2147483647) as u32;
        f64::from(self.rng) / 2147483647.
    }
    fn span(&mut self) -> f64 {
        (20. + self.random() * 40.) * 60.
    }
    fn pick(&mut self, clock: f64, season: Season) -> Kind {
        let mut chances = [0.; 6];
        for (s, row) in CHANCES.iter().enumerate() {
            for (k, c) in chances.iter_mut().enumerate() {
                *c += season.shares()[s] * row[k];
            }
        }
        let hour = (clock % 86400.) / 3600.;
        if hour > 4. && hour < 10. {
            chances[4] *= 2.5;
        }
        chances[4] = 0.;
        let total = chances.iter().fold(0., |sum, c| sum + c);
        let mut x = self.random() * total;
        for (k, c) in chances.iter().enumerate() {
            x -= c;
            if x < 0. {
                return KINDS[k].automatic();
            }
        }
        Kind::Clear
    }
    pub fn kind(&self) -> Kind {
        self.kind
    }
    pub fn conditions(&self) -> Conditions {
        self.now
    }
    pub fn next_at(&self) -> f64 {
        self.next
    }
    pub fn last_at(&self) -> f64 {
        self.last_t
    }
    pub fn live_until(&self) -> f64 {
        self.live_until
    }
    pub fn flash_age(&self) -> Option<f64> {
        self.flash_t.is_finite().then_some(self.flash_t)
    }
    fn clear(&mut self, dt: f64, clock: f64) {
        let h = (clock % 86400.) / 3600.;
        let i = h.floor() as usize;
        let traffic = TRAFFIC[i] + (TRAFFIC[(i + 1) % 24] - TRAFFIC[i]) * (h - i as f64);
        let n = &mut self.now;
        n.cleared += ((1. / (3. * 3600.)) * traffic * (0.9 - n.cleared)
            - (1. / (2. * 3600.)) * n.snow * (1. - 0.85 * traffic) * n.cleared)
            * dt;
        n.cleared = n.cleared.clamp(0., 0.9);
    }
    fn clear_since(&mut self, clock: f64) {
        self.now.cleared = 0.;
        let mut t = clock - clock % 86400.;
        while t < clock {
            self.clear(60., t);
            t += 60.;
        }
    }
    fn settle(&mut self) {
        let look = LOOK[self.kind as usize];
        self.now.cloud = look[0];
        self.now.rain = look[1];
        self.now.storm = look[2];
        self.now.snow = look[3];
        self.now.mist = look[4];
        self.now.wet = if look[1] > 0.5 { 1. } else { 0. };
        self.now.cover = if look[3] > 0.5 { 1. } else { 0. };
        self.clear_since(self.last_t);
    }
    pub fn set(&mut self, kind: Kind, instantly: bool) {
        self.kind = kind;
        self.fixed = true;
        self.live = false;
        if instantly {
            self.settle();
        }
    }
    pub fn begin(&mut self, kind: Kind, clock: f64, live: bool, wall_ms: f64) -> Result<()> {
        if !clock_valid(clock) || !wall_ms.is_finite() {
            return Err(Error::Invalid);
        }
        if kind != self.kind {
            self.fixed = false;
        }
        self.live = live;
        self.live_until = if live {
            wall_ms + LIVE_LASTS * 1000.
        } else {
            0.
        };
        self.kind = kind;
        self.last_t = clock;
        self.settle();
        self.next = clock + self.span();
        Ok(())
    }
    pub fn follow(&mut self, kind: Kind, wall_ms: f64) -> Result<bool> {
        if !wall_ms.is_finite() {
            return Err(Error::Invalid);
        }
        if !self.live || self.fixed {
            return Ok(false);
        }
        self.kind = kind.automatic();
        self.live_until = wall_ms + LIVE_LASTS * 1000.;
        Ok(true)
    }
    /// A host asks to follow real weather before its first asynchronous report.
    /// No report is fresh yet: retain the ordinary forecast until follow()
    /// receives one. Do not settle surfaces, consume RNG or invent an expiry.
    pub fn request_live(&mut self) {
        self.fixed = false;
        self.live = true;
        self.live_until = 0.;
    }
    pub fn cycle(&mut self) {
        self.set(KINDS[(self.kind as usize + 1) % 6], false);
    }
    pub fn preview(&mut self, clock: f64, season: Season) -> Result<Kind> {
        if !clock_valid(clock) {
            return Err(Error::Invalid);
        }
        Ok(self.pick(clock, season))
    }
    pub fn update(
        &mut self,
        dt: f64,
        clock: f64,
        real: f64,
        wall_ms: f64,
        season: Season,
        mut lightning: impl FnMut() -> f64,
    ) -> Result<()> {
        if !clock_valid(clock)
            || !dt.is_finite()
            || dt < 0.
            || !real.is_finite()
            || real < 0.
            || !wall_ms.is_finite()
        {
            return Err(Error::Invalid);
        }
        if dt > 3600. || real > 3600. {
            return Err(Error::Limit);
        }
        let mut w = self.clone();
        w.update_inner(dt, clock, real, wall_ms, season, &mut lightning)?;
        *self = w;
        Ok(())
    }
    fn update_inner(
        &mut self,
        dt: f64,
        clock: f64,
        real: f64,
        wall_ms: f64,
        season: Season,
        lightning: &mut impl FnMut() -> f64,
    ) -> Result<()> {
        let jumped = (clock - self.last_t - dt).abs() > 120.;
        self.last_t = clock;
        if jumped && self.now.cover > 0. {
            self.clear_since(clock);
        }
        let followed = self.live && wall_ms < self.live_until;
        if !self.fixed && !followed && (clock >= self.next || clock < self.next - 7200.) {
            self.kind = self.pick(clock, season);
            self.next = clock + self.span();
        }
        if !self.fixed {
            self.kind = self.kind.automatic();
        }
        let want = LOOK[self.kind as usize];
        let n = &mut self.now;
        let change = if followed { 1. / 150. } else { 1. / 25. };
        n.cloud = toward(n.cloud, want[0], change, dt);
        n.mist = toward(n.mist, want[4], change * 0.6, dt);
        n.rain = toward(n.rain, if n.cloud > 0.8 { want[1] } else { 0. }, change, dt);
        n.storm = toward(n.storm, if n.rain > 0.8 { want[2] } else { 0. }, change, dt);
        n.snow = toward(n.snow, if n.cloud > 0.8 { want[3] } else { 0. }, change, dt);
        n.wet = if n.rain > 0.3 {
            toward(n.wet, 1., (1. / 40.) * n.rain, dt)
        } else {
            toward(n.wet, 0., (1. / 480.) * (1. - n.cloud * 0.6), dt)
        };
        n.cover = if n.snow > 0.3 {
            toward(n.cover, 1., (1. / 90.) * n.snow, dt)
        } else {
            toward(n.cover, 0., 1. / 900., dt)
        };
        if n.cover > 0. {
            self.clear(dt, clock);
        } else {
            self.now.cleared = 0.;
        }
        self.flash_t += real;
        if self.now.storm > 0.3 {
            let draw = lightning();
            if !(0. ..1.).contains(&draw) {
                return Err(Error::InvalidRandom);
            }
            if draw < real * (1. / 9.) * self.now.storm {
                self.flash_t = 0.;
                self.now.strikes = self.now.strikes.checked_add(1).ok_or(Error::Limit)?;
            }
        }
        let mut flash = 0.;
        for pair in FLICKER.windows(2) {
            let (t0, a) = pair[0];
            let (t1, b) = pair[1];
            if self.flash_t >= t0 && self.flash_t < t1 {
                flash = a + (b - a) * ((self.flash_t - t0) / (t1 - t0));
            }
        }
        self.now.flash = flash;
        Ok(())
    }
}
