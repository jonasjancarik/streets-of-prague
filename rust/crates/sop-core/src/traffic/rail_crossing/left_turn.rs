use crate::traffic::Agent;

const COURSE_POINTS: usize = 46;

/// A view down the actual route at the same instant as the 21 frozen
/// circles. A stationary tram occupies only its three sections.
pub struct Course {
    pub(super) height: Option<f64>,
    pub(super) speed: f64,
    points: [[f64; 2]; COURSE_POINTS],
    segments: usize,
}

impl Course {
    pub(super) const STEP: f64 = 3.;

    pub fn new(height: Option<f64>, speed: f64, at: impl Fn(f64) -> [f64; 2]) -> Self {
        Self::until(height, speed, f64::INFINITY, at)
    }

    /// End the forecast at the next scheduled stop, even if it falls
    /// between two samples. The cab cannot run through a scheduled dwell.
    pub fn until(
        height: Option<f64>, speed: f64, ahead: f64, at: impl Fn(f64) -> [f64; 2],
    ) -> Self {
        // At 48 km/h a fixed 45 m forecast sees barely three seconds.
        // A bus needs to check the turn before committing its front and
        // still has a full chassis to get across at cornering speed.
        let ahead = ahead.max(0.);
        let mut points = [[0.; 2]; COURSE_POINTS];
        let distance = if speed < 0.45 {
            0.
        } else {
            (9. * speed).max(45.).min(ahead)
        };
        let segments = ((distance / Self::STEP).ceil() as usize).min(COURSE_POINTS - 1);
        for (i, p) in points[..=segments].iter_mut().enumerate() {
            *p = at((i as f64 * Self::STEP).min(ahead));
        }
        Self { height, speed, points, segments }
    }

    pub(super) fn reach(&self) -> f64 {
        self.segments as f64 * Self::STEP
    }

    pub(super) fn points(&self) -> &[[f64; 2]] {
        &self.points[..=self.segments]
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
        // The leg angle uses the mapped road. A fitted approach and
        // exit can turn farther. Apply the same bend threshold as above
        // and require the actual lane tangents to cross to the left.
        if !(0.45..2.4).contains(&bend.turn()?) { return None; }
        let onward = route.legs().get(i + 1)?;
        onward.edge()?;
        let clear = dims.length + 1.5;
        // A short exit can itself lead onto another connector. The
        // passage samples through it until even the tail has cleared.
        let corner = bend.path().at(bend.start());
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
        // A short connector can end before the opposing track.
        // Leave the same room to wait on its far side as at a crossing.
        let far = super::passage::far_side(
            &|d| super::passage::sample(route, d), world, level, first + remaining,
            dims.length, dims.width,
        );
        let zone = super::entry::Exit {
            first, exit: far + clear, width: dims.width, left_turn: Some([f, s]),
        };
        Some(Self { clearing, line, zone })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn forecast_reaches_the_fast_approach_but_stops_at_the_next_platform() {
        let path = |d: f64| [0., d];
        for (speed, reach) in [(0., 0.), (0.44, 0.), (2., 45.), (13.29, 120.), (20., 135.)] {
            let course = Course::new(None, speed, path);
            assert_eq!(course.reach(), reach);
            assert_eq!(course.points().last(), Some(&path(reach)));
        }
        let platform = Course::until(None, 13.29, 82., path);
        assert_eq!(platform.points().len(), 29);
        assert_eq!(platform.points()[27], path(81.));
        assert_eq!(platform.points().last(), Some(&path(82.)));
    }
}
