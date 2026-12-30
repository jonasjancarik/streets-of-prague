//! Arbitration before two road users commit to intersecting movements
//! over a tram track. Occupancy, signals and actual braking take precedence.
use crate::{
    network::{Point, seg_dist},
    traffic::CarKey,
};

/// Samples of a driver's own connector from the first rail to the place
/// at which the whole vehicle could wait clear on the far side.
pub type Path = [Point; 9];

pub enum Entry {
    Occupied(f64),
    Open { line: f64, level: i32, path: Path },
}

#[derive(Clone, Copy, Debug)]
struct Request {
    key: CarKey,
    since: u64,
    committed: bool,
    radius: f64,
    level: i32,
    path: Path,
}

impl Request {
    fn order(&self) -> (bool, u64, u64) {
        (!self.committed, self.since, self.key.0)
    }

    fn conflicts(&self, b: &Self) -> bool {
        if self.level != b.level {
            return false;
        }
        let clearance = self.radius + b.radius;
        let [x, y] = self.path[0];
        let [u, v] = b.path[0];
        if (x - u).abs() > 64. || (y - v).abs() > 64. {
            return false;
        }
        // Keep ordinary following in one lane. A faster driver arriving
        // from behind must never win the right to go through the leader.
        if (x - u).hypot(y - v) < clearance
            && (self.path[1][0] - x) * (b.path[1][0] - u)
                + (self.path[1][1] - y) * (b.path[1][1] - v)
                > 0.
        {
            return false;
        }
        self.path.windows(2).any(|p| {
            b.path
                .windows(2)
                .any(|q| overlap(p[0], p[1], q[0], q[1], clearance))
        })
    }
}

fn overlap(a: Point, b: Point, c: Point, d: Point, r: f64) -> bool {
    for k in 0..2 {
        if a[k].min(b[k]) > c[k].max(d[k]) + r || c[k].min(d[k]) > a[k].max(b[k]) + r {
            return false;
        }
    }
    // Long samples across a turnout can cross between both pairs of
    // endpoints, even if neither endpoint is close to the other segment.
    let side = |a: Point, b: Point, c: Point| {
        (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0])
    };
    (side(a, b, c) * side(a, b, d) < 0. && side(c, d, a) * side(c, d, b) < 0.)
        || seg_dist(a[0], a[1], c, d) < r
        || seg_dist(b[0], b[1], c, d) < r
        || seg_dist(c[0], c[1], a, b) < r
        || seg_dist(d[0], d[1], a, b) < r
}

// All drivers see the same previous frame. No iteration order, draw or
// timeout can override who was ready first. A blocked or skipped driver
// stops bidding immediately, so no stale claim needs a release timer.
#[derive(Debug, Default)]
pub(crate) struct State {
    previous: Option<Request>,
    current: Option<Request>,
}

impl State {
    pub(crate) fn begin(&mut self, allowed: bool) {
        self.previous = self.current.take().filter(|_| allowed);
    }

    pub(crate) fn wait<'a>(
        &mut self,
        entry: Entry,
        key: CarKey,
        tick: u64,
        speed: f64,
        width: f64,
        others: impl Iterator<Item = &'a Self>,
    ) -> Option<f64> {
        let (line, level, path) = match entry {
            Entry::Occupied(line) => return Some(line),
            Entry::Open { line, level, path } => (line, level, path),
        };
        let [x, y] = path[0];
        let since = self
            .previous
            .as_ref()
            .filter(|q| q.level == level && (x - q.path[0][0]).hypot(y - q.path[0][1]) < 3.)
            .map_or(tick, |q| q.since);
        let request = Request {
            key,
            since,
            // Never add a new courtesy stop if it would require emergency
            // braking. This exception cannot override an occupied exit.
            committed: speed > 0.3 && line < speed * speed / 9.,
            radius: width * 0.5,
            level,
            path,
        };
        self.current = Some(request);
        (!request.committed
            && others
                .filter_map(|s| s.previous.as_ref())
                .any(|q| q.order() < request.order() && q.conflicts(&request)))
        .then_some(line)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lane(y: f64, reverse: bool) -> Path {
        std::array::from_fn(|i| {
            [
                if reverse {
                    16. - i as f64 * 2.
                } else {
                    i as f64 * 2.
                },
                y,
            ]
        })
    }

    fn crossing() -> Path {
        std::array::from_fn(|i| [7., i as f64 * 2. - 7.])
    }

    fn clear(path: Path) -> Entry {
        Entry::Open {
            line: 5.,
            level: 0,
            path,
        }
    }

    #[test]
    fn earlier_ready_driver_then_stable_key_even_in_reverse_update_order() {
        for reverse in [false, true] {
            let mut a = State::default();
            let mut b = State::default();
            let mut c = State::default();
            for tick in 1..=4 {
                a.begin(true);
                b.begin(true);
                c.begin(true);
                let run = |a: &mut State, b: &mut State, key| {
                    let path = if key == 11 {
                        lane(0., false)
                    } else {
                        crossing()
                    };
                    a.wait(
                        clear(path),
                        CarKey(key),
                        tick,
                        2.,
                        1.8,
                        [&*b, &c].into_iter(),
                    )
                };
                let (x, y) = if reverse {
                    let y = run(&mut b, &mut a, 17);
                    (run(&mut a, &mut b, 11), y)
                } else {
                    (run(&mut a, &mut b, 11), run(&mut b, &mut a, 17))
                };
                assert_eq!(x, None);
                assert_eq!(y, (tick > 1).then_some(5.));
                if tick > 1 {
                    // A lower key arriving later has to wait as well.
                    assert_eq!(
                        c.wait(
                            clear(crossing()),
                            CarKey(3),
                            tick,
                            2.,
                            1.,
                            [&a, &b].into_iter()
                        ),
                        Some(5.)
                    );
                }
            }
        }
    }

    #[test]
    fn occupied_exit_and_skipped_driver_release_their_place_in_the_order() {
        let (mut a, mut b) = (State::default(), State::default());
        let next = |a: &mut State, b: &State, tick| {
            a.wait(
                clear(lane(0., false)),
                CarKey(9),
                tick,
                0.,
                1.8,
                [b].into_iter(),
            )
        };
        b.wait(clear(crossing()), CarKey(10), 1, 0., 1., [&a].into_iter());
        b.begin(true);
        assert_eq!(next(&mut a, &b, 2), Some(5.));
        assert_eq!(
            b.wait(
                Entry::Occupied(3.),
                CarKey(10),
                2,
                10.,
                1.,
                [&a].into_iter()
            ),
            Some(3.)
        );
        a.begin(true);
        b.begin(true);
        assert_eq!(next(&mut a, &b, 3), None);
        assert_eq!(
            b.wait(clear(crossing()), CarKey(10), 3, 10., 1., [&a].into_iter()),
            None
        );
        a.begin(true);
        b.begin(true);
        assert_eq!(next(&mut a, &b, 4), Some(5.));
        b.wait(clear(crossing()), CarKey(10), 4, 10., 1., [&a].into_iter());
        a.begin(true);
        b.begin(false);
        assert_eq!(next(&mut a, &b, 5), None);
    }

    #[test]
    fn same_deck_and_swept_width_without_bidding_against_a_leader() {
        let mut a = State::default();
        a.wait(
            clear(lane(0., false)),
            CarKey(1),
            1,
            3.,
            1.8,
            std::iter::empty(),
        );
        a.begin(true);
        let stops = |path, level, width| {
            State::default()
                .wait(
                    Entry::Open {
                        line: 4.,
                        level,
                        path,
                    },
                    CarKey(2),
                    2,
                    3.,
                    width,
                    [&a].into_iter(),
                )
                .is_some()
        };
        assert!(!stops(lane(0., false), 0, 1.8));
        assert!(!stops(crossing(), 1, 2.6));
        assert!(!stops(lane(2., true), 0, 0.9));
        assert!(stops(lane(2., true), 0, 2.6));
        assert!(stops(crossing(), 0, 0.9));
        assert!(overlap([-3., 0.], [3., 0.], [0., -3.], [0., 3.], 0.5));
        assert!(!overlap([0., 0.], [3., 0.], [4., 0.], [5., 0.], 0.5));
    }
}
