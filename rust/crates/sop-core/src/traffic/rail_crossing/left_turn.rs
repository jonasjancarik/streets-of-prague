use crate::traffic::Agent;

/// A view down the actual route at the same instant as the 21 frozen
/// circles. Include 45 m beyond the cab, sampled at 3 m intervals. A
/// stationary tram occupies only its own three sections.
pub struct Course {
    pub(super) height: Option<f64>,
    pub(super) speed: f64,
    pub(super) points: [[f64; 2]; 16],
}

impl Course {
    pub(super) const STEP: f64 = 3.;
    pub(super) const REACH: f64 = 15. * Self::STEP;

    pub fn new(height: Option<f64>, speed: f64, at: impl Fn(f64) -> [f64; 2]) -> Self {
        Self { height, speed, points: std::array::from_fn(|i| at(i as f64 * Self::STEP)) }
    }
}

/// Two drivers leaving opposite shared lanes can turn left into
/// each other. Use the crossing queue while the full front of each
/// vehicle can still wait on the straight approach.
#[derive(Clone, Copy)]
pub struct SharedTurn {
    pub clearing: bool,
    pub line: f64,
    pub zone: super::entry::Exit,
}

impl SharedTurn {
    pub fn approach(a: &Agent, world: &impl crate::play::Ground) -> Option<Self> {
        let v = a.vehicle();
        let c = &v.car;
        let route = a.route();
        let head = route.legs().front()?;
        let on_bend = head.edge().is_none() && head.turn()? > 0.45;
        // A long chassis can still be on a shallow approach connector
        // when it must brake for the next left turn.
        let preceding = head.edge().is_none() && !on_bend;
        let approach = if preceding { route.legs().get(1)? } else { head };
        let first = if on_bend { 0. } else {
            head.end() - route.station() + if preceding { approach.end() - approach.start() } else { 0. }
        };
        let dims = c.dimensions();
        let speed = a.speed();
        if first < 0. || first > dims.length * 2. + (speed * 0.5 + speed * speed / 5. + 5.).min(45.) {
            return None;
        }
        let i = usize::from(!on_bend) + usize::from(preceding);
        let bend = route.legs().get(i)?;
        if !(0.55..2.4).contains(&bend.turn()?) { return None; }
        let onward = route.legs().get(i + 1)?;
        onward.edge()?;
        let clear = dims.length + 1.5;
        // A short exit can itself lead onto another connector. The
        // passage samples through it until even the tail has cleared.
        let corner = if on_bend { head.path().at(head.start()) } else { approach.path().at(approach.end()) };
        let next = onward.path().at(onward.start());
        if (next.ang - corner.ang).sin() <= 0.5 { return None; }
        let here = head.path().at(route.station());
        let (s, f) = here.ang.sin_cos();
        let nose = dims.length * 0.5 + (c.x - here.x) * f + (c.y - here.y) * s;
        if nose < 0. || nose > dims.length + 2. {
            return None;
        }
        let level = v.support.level.or(v.support.road_level).unwrap_or(0);
        let (s, f) = corner.ang.sin_cos();
        if !world.crossing_rail(corner.x, corner.y, level, [-s, f])
            || world.crossing_rail(corner.x, corner.y, level, [f, s])
        {
            return None;
        }
        let clearing = on_bend || first < nose - 0.35;
        let remaining = bend.end() - if on_bend { route.station() } else { bend.start() };
        let line = (first - nose - dims.length * 0.5).max(0.);
        let zone = super::entry::Exit {
            first, exit: first + remaining + clear, width: dims.width, left_turn: Some([f, s]),
        };
        Some(Self { clearing, line, zone })
    }
}
