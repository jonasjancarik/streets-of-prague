//! Source soundmix.ts ambienceGains/ambienceMuffle and the Ambience update
//! targets (gain, muffle, shelter, aloft), with the seven recording names.
//! Pure and allocation-free; shared unchanged by the browser host (#[path]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(usize)]
pub enum Name {
    Crowd,
    Crowd2,
    Traffic,
    Night,
    Blackbird,
    Garden,
    Morning,
}
pub const NAMES: [Name; 7] = [
    Name::Crowd,
    Name::Crowd2,
    Name::Traffic,
    Name::Night,
    Name::Blackbird,
    Name::Garden,
    Name::Morning,
];
impl Name {
    pub fn tag(self) -> &'static str {
        match self {
            Self::Crowd => "crowd",
            Self::Crowd2 => "crowd2",
            Self::Traffic => "traffic",
            Self::Night => "night",
            Self::Blackbird => "blackbird",
            Self::Garden => "garden",
            Self::Morning => "morning",
        }
    }
    pub(super) fn source_frames(self) -> usize {
        match self {
            Self::Crowd | Self::Night => 2205000,
            Self::Crowd2 => 1764000,
            Self::Traffic | Self::Morning => 1984500,
            Self::Blackbird => 2646000,
            Self::Garden => 1124550,
        }
    }
}
#[derive(Clone, Copy, Debug)]
pub struct BirdSeason {
    pub fresh: f64,
    pub dry: f64,
    pub cold: f64,
}
#[derive(Clone, Copy, Debug)]
pub struct Frame {
    pub busy: f64,
    pub hour: f64,
    pub rain: f64,
    pub snow: f64,
    pub road: f64,
    pub aloft: f64,
    pub shelter: f64,
    pub season: Option<BirdSeason>,
}
#[derive(Clone, Copy, Debug)]
pub struct Targets {
    pub gains: [f64; 7],
    pub cutoffs: [f64; 7],
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Error {
    Invalid,
}
fn span(h: f64, a: f64, b: f64, c: f64, d: f64) -> f64 {
    let wrap = |v: f64| ((v % 24.0) + 24.0) % 24.0;
    let x = wrap(h - a);
    let len = wrap(d - a);
    let b1 = wrap(b - a);
    let c1 = wrap(c - a);
    if x > len {
        return 0.0;
    }
    let up = if b1 > 0.0 {
        (x / b1).clamp(0.0, 1.0)
    } else {
        1.0
    };
    let down = if len > c1 {
        ((len - x) / (len - c1)).clamp(0.0, 1.0)
    } else {
        1.0
    };
    let e = up.min(down);
    e * e * (3.0 - 2.0 * e)
}
pub fn targets(f: Frame) -> Result<Targets, Error> {
    if !f.hour.is_finite()
        || !f.shelter.is_finite()
        || ![f.busy, f.rain, f.snow, f.road, f.aloft]
            .into_iter()
            .all(|v| v.is_finite() && (0.0..=1.0).contains(&v))
        || f.season.is_some_and(|s| {
            ![s.fresh, s.dry, s.cold]
                .into_iter()
                .all(|v| v.is_finite() && (0.0..=1.0).contains(&v))
        })
    {
        return Err(Error::Invalid);
    }
    let far = ((-1.0 - f.busy.max(1e-4).log10()) / 1.2).clamp(0.0, 1.0);
    let quiet = far * far * (3.0 - 2.0 * far) * (1.0 - f.road);
    let activity = f.season.map_or(1.0, |s| {
        let late = ((s.dry - 0.2) / 0.8).clamp(0.0, 1.0);
        let spring = s.fresh * span(f.hour, 4.0, 5.0, 8.0, 10.0);
        (1.0 + 0.4 * spring) * (1.0 - 0.65 * late) * (1.0 - 0.97 * s.cold)
    });
    let birds = quiet * (1.0 - f.rain.max(f.snow)) * activity;
    let awake = 0.15 + 0.85 * span(f.hour, 5.5, 8.0, 21.0, 24.0);
    let night = 1.0 - span(f.hour, 5.0, 6.5, 22.0, 23.5);
    let level = [
        f.busy.powf(1.3) * awake,
        f.busy.powf(1.3) * awake,
        (0.35 + 0.65 * f.busy) * (1.0 - night),
        (0.5 + 0.5 * f.busy) * night,
        birds
            * span(f.hour, 3.5, 4.5, 7.0, 9.0)
                .max(0.8 * span(f.hour, 18.0, 19.5, 21.0, 22.0))
                .max(0.25 * span(f.hour, 9.0, 10.0, 17.0, 18.0)),
        birds * span(f.hour, 6.0, 8.0, 17.0, 19.5).max(0.5 * span(f.hour, 4.5, 5.5, 6.0, 8.0)),
        birds * span(f.hour, 4.0, 5.0, 8.0, 10.0),
    ];
    let shelter = f.shelter.clamp(0.0, 1.0);
    let outside = 1.0 - shelter * (1.0 - 0.68);
    let gains = std::array::from_fn(|i| {
        level[i] * [0.25, 0.25, 0.3, 0.3, 0.07, 0.07, 0.06][i] * (1.0 - 0.93 * f.aloft) * outside
    });
    let crowd = (700.0 * (f.busy / 0.05).max(1.0).powf(1.26)).min(20000.0);
    let cutoff = 20000.0 * (2300.0f64 / 20000.0).powf(shelter);
    let cutoffs = std::array::from_fn(|i| {
        let muffle = if i < 2 { crowd } else { 20000.0 };
        muffle.min(20000.0 - 18500.0 * f.aloft).min(cutoff)
    });
    Ok(Targets { gains, cutoffs })
}
