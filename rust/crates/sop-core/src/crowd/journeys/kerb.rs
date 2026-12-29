//! The ends of two consecutive crossing edges need not be a refuge.
//! Move a waiting pedestrian to the nearest clear kerb, never through
//! a stopped vehicle or from the footway into the road on a red light.
use super::*;

#[derive(Clone, Debug, Default)]
pub(in crate::crowd) struct Wait {
    check: f64,
    goal: Option<Point>,
}

impl Crowd {
    pub(in crate::crowd) fn wait_clear_of_lane(&self, q: &Queries<'_>, p: &mut Person, dt: f64) {
        let start = [p.x, p.y];
        let wait = &mut p.journey.wait;
        if wait.check == 0. {
            wait.check = self.clock + 0.75;
        }
        if wait.goal.is_none() && self.clock >= wait.check {
            wait.check = self.clock + 0.5;
            let turn = p.edge.path().at(p.station);
            let (s, c) = turn.ang.sin_cos();
            let anchor = [turn.x, turn.y];
            let goal = refuge(q, start, anchor, [c, s], p.support.height)
                .filter(|&end| gap(q, p, start, end, true));
            p.journey.wait.goal = goal;
        }
        let Some(end) = p.journey.wait.goal else { return };
        let d = dist(start, end);
        let step = d.min(p.speed.min(1.25) * dt);
        if d < 0.01 || step <= 0. {
            p.journey.wait.goal = None;
            return;
        }
        let next = mix(start, end, step / d);
        if q.blocked(next[0], next[1], 0.)
            || self.local_crowding(q, p, start, next) != Some(false)
            || !gap(q, p, start, next, false)
        {
            p.journey.wait.goal = None;
            p.journey.wait.check = self.clock + 0.5;
            return;
        }
        [p.x, p.y] = next;
        p.pace = step / dt;
        let delta = (end[1] - start[1]).atan2(end[0] - start[0]) - p.heading;
        p.heading += clamp(delta.sin().atan2(delta.cos()), -5. * dt, 5. * dt);
    }
}

fn refuge(
    q: &Queries<'_>, a: Point, anchor: Point, axis: Point, height: Option<f64>,
) -> Option<Point> {
    let road = q.road(a[0], a[1])?;
    if dist(a, anchor) > 3.5 || !q.charge() {
        return None;
    }
    let mut nearest = 2.25;
    let mut away = None;
    if let Err(e) = q.env.obstacles(a[0], a[1], 4., &mut |o| {
        if !q.charge() || o.kind != ObstructionKind::Car
            || (!road && o.radius < 1.1) || o.vx * o.vx + o.vy * o.vy > 0.2 * 0.2
            || height.zip(o.height).is_some_and(|(z, h)| (z - h).abs() > 3.)
        {
            return;
        }
        let (x, y) = (a[0] - o.x, a[1] - o.y);
        let d = x.hypot(y);
        if d > o.radius && d - o.radius < nearest {
            nearest = d - o.radius;
            away = Some([x / d, y / d]);
        }
    }) {
        q.fault.set(Some(e));
        return None;
    }
    let away = away?;
    // At a split crossing stay on the crossing axis. On the pavement
    // step away from a bus overhang while keeping both feet off the road.
    let clear = |end: Point| {
        dist(end, anchor) <= 4.
            && q.road(end[0], end[1]) == Some(false)
            && (1..=10).all(|i| {
                let [x, y] = mix(a, end, i as f64 / 10.);
                !q.blocked(x, y, 0.) && (road || q.road(x, y) == Some(false))
            })
    };
    if !road {
        let end = [a[0] + away[0], a[1] + away[1]];
        return clear(end).then_some(end);
    }
    for i in 1..=12 {
        for sign in [1., -1.] {
            let at = |d: f64| [a[0] + sign * d * axis[0], a[1] + sign * d * axis[1]];
            let d = 0.25 * i as f64;
            let [x, y] = at(d);
            let end = at(d + 0.42);
            if q.road(x, y) == Some(false) && clear(end) {
                return Some(end);
            }
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Street {
        front: Obstruction,
        kerb: f64,
        fence: bool,
    }

    impl Environment for Street {
        fn cell(&self, _: f64, _: f64) -> Result<u8, Error> { Ok(0) }
        fn road(&self, x: f64, _: f64) -> Result<Option<bool>, Error> {
            Ok(Some(x > self.kerb))
        }
        fn fence(&self, _: f64, _: f64, _: f64, _: f64) -> Result<bool, Error> {
            Ok(self.fence)
        }
        fn obstacles(
            &self, _: f64, _: f64, _: f64, visit: &mut dyn FnMut(Obstruction),
        ) -> Result<(), Error> {
            visit(self.front);
            Ok(())
        }
    }

    fn obstacle(x: f64, y: f64, radius: f64) -> Obstruction {
        Obstruction {
            x, y, radius, height: Some(72.), vx: 0., vy: 0., kind: ObstructionKind::Car,
        }
    }

    #[test]
    fn biskupcova_split_crossing_can_reach_the_near_island() {
        let start = [209.377, 3279.096];
        let anchor = [209.61, 3278.07];
        let axis = [0.953, 0.303];
        let mut street = Street {
            front: obstacle(208.51, 3281.76, 0.895),
            kerb: 207.93,
            fence: false,
        };
        let escape = |s: &Street| refuge(&Queries::new(s, 256), start, anchor, axis, Some(72.2));
        let end = escape(&street).unwrap();
        assert!(end[0] < street.kerb - 0.35);
        assert!(dist(start, end) < 2.5);
        street.fence = true;
        assert!(escape(&street).is_none());
        street.fence = false;
        street.front.vy = -2.;
        assert!(escape(&street).is_none());
        street.front.vy = 0.;
        street.front.height = Some(68.);
        assert!(escape(&street).is_none());
        street.front.height = Some(72.);
        street.kerb = 202.;
        assert!(escape(&street).is_none());
    }

    #[test]
    fn postovka_waiter_only_backs_away_on_the_pavement() {
        let p = [-8264.61, 941.36];
        let mut street = Street {
            front: obstacle(-8266.86, 942.87, 1.29),
            kerb: -8262.,
            fence: false,
        };
        let escape = |s: &Street| refuge(&Queries::new(s, 256), p, p, [1., 0.], Some(72.2));
        let end = escape(&street).unwrap();
        let nose = [street.front.x, street.front.y];
        assert!((dist(nose, end) - dist(nose, p) - 1.).abs() < 1e-8);
        street.kerb = p[0] + 0.1;
        assert!(escape(&street).is_none());
        street.kerb = -8262.;
        street.front.kind = ObstructionKind::Piece;
        assert!(escape(&street).is_none());
    }
}
