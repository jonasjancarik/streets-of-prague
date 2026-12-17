//! Source main.ts CUTAWAY/DIG and tunnelView.ts. Presentation only: no support
//! selection, simulation clock, geometry or collision mutation.
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Mode {
    #[default]
    Normal,
    Wide,
    Full,
}
impl Mode {
    pub const ALL: [Self; 3] = [Self::Normal, Self::Wide, Self::Full];
    pub fn from_source(value: Option<&str>) -> Self {
        match value {
            Some("wide") => Self::Wide,
            Some("full") => Self::Full,
            _ => Self::Normal,
        }
    }
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Normal => "normal",
            Self::Wide => "wide",
            Self::Full => "full",
        }
    }
    pub fn hole(self, depth: f64) -> f64 {
        let (maximum, base, k): (f64, f64, f64) = match self {
            Self::Normal => (45., 14., 0.35),
            Self::Wide => (90., 30., 1.),
            Self::Full => (160., 30., 1.),
        };
        maximum.min(base + k * depth.max(0.))
    }
}
/// Authenticated current body/passage or Metro picture, supplied by the host.
#[derive(Clone, Copy, Debug)]
pub struct Observation {
    pub centre: [f64; 2],
    pub floor: f64,
    pub depth: f64,
    pub covered: bool,
    pub buried: bool,
    pub metro_radius: Option<f64>,
}
impl Observation {
    /// Read the already-selected Source support. Host authenticates its current
    /// map/tile and genuine passage provider; this never calls Support::track.
    pub fn tracked(
        world: &impl crate::play::Ground,
        point: [f64; 2],
        support: &crate::support::Support,
        passage: bool,
        air: bool,
    ) -> Option<Self> {
        use crate::play::Ground;
        let [x, y] = point;
        if !world.ready(x, y) {
            return None;
        }
        let level = support.level?;
        let z = support.height.filter(|z| z.is_finite())?;
        let raw = if level == crate::support::ROOFTOP {
            world.rooftop_at(x, y)
        } else {
            world.raw_level_height(x, y, level)
        };
        if !raw.is_finite() {
            return None;
        }
        let floor = support.view(world).height(x, y);
        let terrain = world.terrain_height(x, y);
        if !floor.is_finite() || !terrain.is_finite() {
            return None;
        }
        let buried = level < 0 && terrain - z > crate::support::CLIMB;
        let mut covered = buried;
        let mut valid = true;
        world.each_level(x, y, &mut |upper, height| {
            if upper > level {
                valid &= height.is_finite();
                covered |= height - z > crate::support::CLIMB;
            }
        });
        if !valid {
            return None;
        }
        Some(Self {
            centre: point,
            floor,
            depth: terrain - z,
            covered: !air && (passage || covered),
            buried: !air && buried,
            metro_radius: None,
        })
    }
    fn valid(self) -> bool {
        self.centre
            .into_iter()
            .chain([self.floor, self.depth])
            .all(|x| x.is_finite() && (x as f32).is_finite())
            && self
                .metro_radius
                .is_none_or(|r| r.is_finite() && r > 0. && (r as f32).is_finite())
    }
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize)]
pub struct Picture {
    pub cut: [f32; 4],
    pub dig: [f32; 4],
}
impl Picture {
    pub fn valid(self) -> bool {
        self.cut.into_iter().chain(self.dig).all(f32::is_finite)
            && self.cut[3] >= 0.
            && self.dig[2] >= 0.
            && self.dig[3] == 0.
    }
    pub fn cut_option(self) -> Option<[f32; 4]> {
        (self.cut[3] > 0.).then_some(self.cut)
    }
}
#[derive(Clone, Copy, Debug, Default)]
pub struct State {
    radius: f64,
    accepted: Option<Observation>,
    pending: bool,
}
impl State {
    /// Missing proof holds the same accepted recipe, including its radius.
    /// The caller passes zero dt while paused/held; no private clock is read.
    pub fn advance(&mut self, observation: Option<Observation>, mode: Mode, dt: f64) -> bool {
        let Some(o) = observation.filter(|o| o.valid()) else {
            self.pending = true;
            return false;
        };
        if !dt.is_finite() || dt < 0. {
            self.pending = true;
            return false;
        }
        let target = if o.covered || o.metro_radius.is_some() {
            o.metro_radius
                .unwrap_or_else(|| if o.buried { mode.hole(o.depth) } else { 9. })
        } else {
            0.
        };
        self.radius += (target - self.radius) * (dt * 6.).min(1.);
        self.accepted = Some(o);
        self.pending = false;
        true
    }
    pub fn picture(self, eye: bool) -> Picture {
        let Some(o) = self.accepted else {
            return Picture::default();
        };
        let visible = self.radius > 0.3;
        Picture {
            cut: [
                o.centre[0] as f32,
                (o.floor + 2.5) as f32,
                -o.centre[1] as f32,
                if visible && (!eye || o.metro_radius.is_some()) {
                    self.radius as f32
                } else {
                    0.
                },
            ],
            dig: [
                o.centre[0] as f32,
                -o.centre[1] as f32,
                if visible && (o.metro_radius.is_some() || (o.buried && !eye)) {
                    self.radius as f32
                } else {
                    0.
                },
                0.,
            ],
        }
    }
    pub fn pending(self) -> bool {
        self.pending
    }
    pub fn cut_through_deck(self)->bool {
        self.radius>0.3 && self.accepted.is_some_and(|o|!o.buried && o.metro_radius.is_none())
    }
    pub fn radius(self) -> f64 {
        self.radius
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn source_tunnel_modes_and_held_picture_keep_distinct_cut_and_dig() {
        assert_eq!(Mode::Normal.hole(10.), 17.5);
        assert_eq!(Mode::Wide.hole(10.), 40.);
        assert_eq!(Mode::Full.hole(1000.), 160.);
        let o = Observation {
            centre: [12., -8.],
            floor: -4.,
            depth: 10.,
            covered: true,
            buried: true,
            metro_radius: None,
        };
        let mut s = State::default();
        assert!(s.advance(Some(o), Mode::Normal, 0.05));
        assert_eq!(s.radius(), 5.250000000000001);
        let p = s.picture(false);
        assert_eq!(p.cut, [12., -1.5, 8., 5.25]);
        assert_eq!(p.dig, [12., 8., 5.25, 0.]);
        assert_eq!(s.picture(true).cut[3], 0.);
        assert_eq!(s.picture(true).dig[2], 0.);
        assert!(!s.advance(None, Mode::Full, 0.05));
        assert!(s.pending());
        assert_eq!(s.picture(false), p);
        assert!(s.advance(Some(o), Mode::Wide, 0.));
        assert_eq!(s.picture(false), p);
        assert!(s.advance(
            Some(Observation {
                metro_radius: Some(45.),
                ..o
            }),
            Mode::Wide,
            0.05
        ));
        assert!(s.picture(true).cut[3] > 0.);
        assert!(s.picture(true).dig[2] > 0.);
    }
}
