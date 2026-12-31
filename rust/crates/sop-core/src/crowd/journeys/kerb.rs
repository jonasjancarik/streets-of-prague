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
    // A queue can stop a walker who already passed the light. The
    // headway controller approaches zero continuously. Require a real
    // wait on the carriageway within walking distance of our own kerb.
    pub(in crate::crowd) fn held_inside_crossing(&self, q: &Queries<'_>, p: &Person) -> bool {
        let start = if p.forward { 0. } else { p.edge.path().length() };
        p.journey.leg.is_none() && p.journey.gate == 0. &&
            (0.1..=3.5).contains(&(p.station - start).abs()) &&
            foot(&p.edge) && p.edge.raw().width >= 2.4 &&
            (p.journey.wait.goal.is_some() ||
                (p.pause <= 0. && p.cap < 0.04 && p.pace < 0.04 && q.road(p.x, p.y) == Some(true)))
    }

    pub(in crate::crowd) fn wait_clear_of_lane(
        &self, q: &Queries<'_>, p: &mut Person, dt: f64, returning: bool,
    ) -> bool {
        let entry = if p.forward { 0. } else { p.edge.path().length() };
        let start = [p.x, p.y];
        let wait = &mut p.journey.wait;
        if wait.check == 0. {
            wait.check = self.clock + 0.75;
        }
        if wait.goal.is_none() && self.clock >= wait.check {
            wait.check = self.clock + 0.5;
            let turn = p.edge.path().at(if returning { entry } else { p.station });
            let (s, c) = turn.ang.sin_cos();
            let anchor = [turn.x, turn.y];
            let into = if p.forward { [c, s] } else { [-c, -s] };
            let goal = refuge(q, start, anchor, into, p.support.height, |end| {
                (!returning || (dist(end, anchor) < dist(start, anchor)
                    && (end[0] - start[0]) * into[0] + (end[1] - start[1]) * into[1] < 0.
                    && q.road(anchor[0], anchor[1]) == Some(false)))
                    && self.local_crowding(q, p, start, end) == Some(false)
            })
            .filter(|&end| gap(q, p, start, end, true));
            p.journey.wait.goal = goal;
        }
        let Some(end) = p.journey.wait.goal else { return false };
        let d = dist(start, end);
        let step = d.min(p.speed.min(1.25) * dt);
        if step <= 0. {
            p.journey.wait.goal = None;
            return false;
        }
        let next = mix(start, end, step / d);
        if q.blocked(next[0], next[1], 0.)
            || self.local_crowding(q, p, start, next) != Some(false)
            || !gap(q, p, start, next, false)
        {
            p.journey.wait.goal = None;
            p.journey.wait.check = self.clock + 0.5;
            return false;
        }
        [p.x, p.y] = next;
        p.pace = step / dt;
        let delta = (end[1] - start[1]).atan2(end[0] - start[0]) - p.heading;
        p.heading += clamp(delta.sin().atan2(delta.cos()), -5. * dt, 5. * dt);
        if returning && step == d {
            // Only reset the route once the pedestrian reaches the
            // pavement. Give the yielding vehicle a chance to move
            // before checking signals and traffic at the gate again.
            p.station = entry;
            p.journey.traffic = self.clock + 1.;
            p.cap = f64::INFINITY;
            p.journey.wait = Wait::default();
        }
        true
    }
}

fn refuge(
    q: &Queries<'_>, a: Point, anchor: Point, axis: Point, height: Option<f64>,
    room: impl Fn(Point) -> bool,
) -> Option<Point> {
    let road = q.road(a[0], a[1])?;
    // A passing tram can displace someone sideways off a diagonal
    // crossing. Beyond the usual search radius, only retrace the way
    // to their own kerb, within one step of the normal search area.
    let offset = dist(a, anchor);
    let displaced = offset > 3.5;
    if displaced && (!road || offset > 4.5) {
        return None;
    }
    if !q.charge() {
        return None;
    }
    let mut nearest = 2.25;
    let mut away = None;
    let mut tram = false;
    let radius = if road { 7. } else { 4. };
    if let Err(e) = q.env.obstacles(a[0], a[1], radius, &mut |o| {
        if !q.charge() || !matches!(o.kind, ObstructionKind::Car | ObstructionKind::Tram)
            || (!road && o.radius < 1.1) || o.vx * o.vx + o.vy * o.vy > 0.2 * 0.2
            || height.zip(o.height).is_some_and(|(z, h)| (z - h).abs() > 3.)
        {
            return;
        }
        let (x, y) = (a[0] - o.x, a[1] - o.y);
        let d = x.hypot(y);
        if o.kind == ObstructionKind::Tram {
            tram |= d <= 7. && x * axis[0] + y * axis[1] < 0.;
            return;
        }
        if d > o.radius && d - o.radius < nearest {
            nearest = d - o.radius;
            away = Some([x / d, y / d]);
        }
    }) {
        q.fault.set(Some(e));
        return None;
    }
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
    // A tram waiting at a crossing can hold walkers in the road far
    // enough from a turning vehicle that they never see its bumper.
    // Back up to the start of this crossing, on the same side. Check
    // the whole retreat, then recheck each walking step as people move.
    if tram && road && (a[0] - anchor[0]) * axis[0] + (a[1] - anchor[1]) * axis[1] >= -0.25 {
        let [x, y] = axis;
        for back in [0.75, 1.5] {
            for side in [0., 0.8, -0.8, 1.5, -1.5] {
                let end = [anchor[0] - x * back - y * side, anchor[1] - y * back + x * side];
                let d = dist(a, end);
                if d <= 4.5 && clear(end) && room(end) {
                    return Some(end);
                }
            }
        }
    }
    let away = away?;
    let axis = if displaced {
        if q.road(anchor[0], anchor[1]) != Some(false) {
            return None;
        }
        [(anchor[0] - a[0]) / offset, (anchor[1] - a[1]) / offset]
    } else {
        axis
    };
    if !road {
        // At a crowded kerb the person immediately behind may also
        // be waiting. Only try a diagonal if the straight retreat
        // stays on the pavement and would run into another walker.
        let end = [a[0] + away[0], a[1] + away[1]];
        if !clear(end) {
            return None;
        }
        if room(end) {
            return Some(end);
        }
        for side in [0.6, -0.6] {
            let end = [
                a[0] + 0.8 * away[0] - side * away[1],
                a[1] + 0.8 * away[1] + side * away[0],
            ];
            if clear(end) && room(end) {
                return Some(end);
            }
        }
        return None;
    }
    for i in 1..=12 {
        for sign in [1., -1.] {
            if displaced && sign < 0. {
                continue;
            }
            let at = |d: f64| [a[0] + sign * d * axis[0], a[1] + sign * d * axis[1]];
            let d = 0.25 * i as f64;
            let [x, y] = at(d);
            let end = at(d + 0.42);
            if q.road(x, y) == Some(false) && clear(end) && room(end) {
                return Some(end);
            }
        }
    }
    // A queue can occupy the straight line back to the kerb. Try the
    // shoulders of the same crossing, always towards our own footway.
    // Do not widen a retreat from an island or a displaced position.
    let [x, y] = axis;
    if !displaced && offset > 0.5 && (a[0] - anchor[0]) * x + (a[1] - anchor[1]) * y > 0.
        && q.road(anchor[0], anchor[1]) == Some(false)
    {
        for side in [0.5_f64, -0.5, 1., -1., 1.3, -1.3] {
            let norm = side.hypot(1.);
            let at = |d: f64| [
                a[0] - (x + side * y) * d / norm,
                a[1] - (y - side * x) * d / norm,
            ];
            for i in 1..=12 {
                let d = 0.25 * i as f64;
                let [u, v] = at(d);
                let end = at(d + 0.42);
                let lateral = (end[1] - anchor[1]) * x - (end[0] - anchor[0]) * y;
                if lateral.abs() <= 1.5 && dist(end, anchor) < offset
                    && q.road(u, v) == Some(false) && clear(end) && room(end)
                {
                    return Some(end);
                }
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
        let escape = |s: &Street| refuge(&Queries::new(s, 256), start, anchor, axis, Some(72.2), |_| true);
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
    fn spalena_queue_steps_back_to_its_own_kerb_only_with_a_clear_path() {
        let anchor = [-3327.1, 2511.78];
        let axis = [0.9535, 0.3014];
        let mut street = Street {
            front: Obstruction {
                kind: ObstructionKind::Tram,
                ..obstacle(-3320.06, 2512.55, 1.25)
            },
            kerb: -3327.2,
            fence: false,
        };
        let escape = |s: &Street, start, dir, room| {
            refuge(&Queries::new(s, 512), start, anchor, dir, Some(72.), |_| room)
        };
        for start in [[-3323.59, 2512.51], [-3325.42, 2512.33], [-3324.33, 2511.86]] {
            let end = escape(&street, start, axis, true).unwrap();
            assert!(end[0] < street.kerb && dist(start, end) <= 4.5);
            assert!(escape(&street, start, axis, false).is_none());
        }
        let start = [-3323.59, 2512.51];
        assert!(escape(&street, start, [-axis[0], -axis[1]], true).is_none());
        street.fence = true;
        assert!(escape(&street, start, axis, true).is_none());
        street.fence = false;
        street.front.vy = 1.;
        assert!(escape(&street, start, axis, true).is_none());
        street.front.vy = 0.;
        street.front.height = Some(68.);
        assert!(escape(&street, start, axis, true).is_none());
    }

    #[test]
    fn narodni_trida_waiter_displaced_from_a_diagonal_crossing_can_return_to_the_kerb() {
        let anchor = [-3293.29, 2393.74];
        let axis = [0.819, 0.574];
        let mut street = Street {
            front: obstacle(-3290.96, 2396.15, 0.90),
            kerb: -3291.84,
            fence: false,
        };
        let escape = |s: &Street, start, room| {
            refuge(&Queries::new(s, 512), start, anchor, axis, Some(72.), |_| room)
        };
        // The same person stopped in front of the van twice, after
        // passing trams had moved them sideways off the crossing.
        let start = [-3288.926, 2393.754];
        for p in [start, [-3289.568, 2393.626]] {
            let end = escape(&street, p, true).unwrap();
            assert!(end[0] <= street.kerb - 0.35 && end[0] >= anchor[0]);
            assert!(dist(p, end) <= 3.42 + 1e-8);
            assert!(escape(&street, p, false).is_none());
        }
        street.fence = true;
        assert!(escape(&street, start, true).is_none());
        street.fence = false;
        street.front.vy = -1.;
        assert!(escape(&street, start, true).is_none());
        street.front.vy = 0.;
        street.kerb = -3294.;
        assert!(escape(&street, start, true).is_none());
    }

    #[test]
    fn spalena_crossing_has_a_clear_way_back_beside_the_queue() {
        // The cyclist at x -3305.64 waited for this person while the
        // opposing tram held the eastern half of the crossing. These
        // are the half-metre road mask rows at the western kerb.
        struct Crossing { bike_entered: bool }
        let street = Crossing { bike_entered: false };
        impl Environment for Crossing {
            fn cell(&self, _: f64, _: f64) -> Result<u8, Error> { Ok(0) }
            fn road(&self, x: f64, y: f64) -> Result<Option<bool>, Error> {
                let col = ((x + 3313.84) * 2.).floor();
                let row = ((y - 2430.67) * 2.).floor() as i32;
                let kerb = match row {
                    25..=27 => 18., 28..=31 => 17., 32..=35 => 16.,
                    36..=39 => 15., 40..=43 => 14., _ => return Ok(None),
                };
                Ok(Some(col >= kerb))
            }
            fn fence(&self, _: f64, _: f64, _: f64, _: f64) -> Result<bool, Error> {
                Ok(false)
            }
            fn obstacles(
                &self, _: f64, _: f64, _: f64, visit: &mut dyn FnMut(Obstruction),
            ) -> Result<(), Error> {
                let step = if self.bike_entered { 2. } else { 0. };
                for d in [-0.73, 0., 0.73] {
                    visit(obstacle(-3305.642 + (step + d) * 0.19,
                        2451.087 - (step + d) * 0.982, 0.42));
                }
                visit(Obstruction {
                    kind: ObstructionKind::Tram, ..obstacle(-3301.073, 2447.320, 1.25)
                });
                Ok(())
            }
        }
        let start = [-3304.46723, 2448.41952];
        let anchor = [-3306.97, 2447.56];
        let axis = [0.80274, 0.59632];
        let people = [
            [-3303.87034, 2449.12510], [-3306.90714, 2447.23605],
            [-3307.26143, 2446.81536], [-3305.22789, 2447.93419],
            [-3308.90851, 2447.04150], [-3304.07379, 2450.10414],
            [-3306.29587, 2447.86215], [-3303.73195, 2451.13717],
            [-3307.43402, 2449.93429], [-3303.84780, 2449.12162],
            [-3304.02784, 2450.38648], [-3307.27859, 2447.67580],
            [-3308.14416, 2447.36225],
        ];
        let room = |p| people.into_iter().all(|other| dist(p, other) >= 0.6);
        let path = |end| people.into_iter().all(|other| !encroaches(start, end, other));
        let query = Queries::new(&street, 8192);
        let exit = refuge(&query, start, anchor, axis, Some(72.), path).unwrap();
        assert_eq!(query.road(exit[0], exit[1]), Some(false));
        assert!(dist(exit, anchor) < dist(start, anchor));
        assert!(dist(exit, start) < 3.);
        for i in 1..=120 {
            let at = mix(start, exit, i as f64 / 120.);
            assert!(room(at), "walked into the queue at {at:?} on the way to {exit:?}");
            assert!(dist(at, [-3305.503, 2450.370]) > 0.42 + 0.4);
            assert!(dist(at, [-3301.073, 2447.320]) > 1.25 + 0.4);
        }
        assert!(refuge(&query, start, anchor, axis, Some(72.), |_| false).is_none());

        // Replay the wait with the other 13 walkers held at their
        // recorded positions. The leader on the same footway and
        // the route cursor are inferred from the 0.90 m headway.
        let mut graph = WalkGraph::default();
        let batch = graph.add_batch(serde_json::from_value(serde_json::json!([{
            "id":"1636909726>1636909732>0","u":"1636909726","v":"1636909732",
            "hw":"footway","width":3,"pts":[[-3306.97,2447.56],[-3305.57,2448.60],
                [-3303.62,2450.05],[-3302.,2451.26],[-3300.01,2452.75]]
        }])).unwrap()).unwrap();
        let edge = batch.edges()[0].clone();
        let ids = CityIds::new(graph.budget(), 16).unwrap();
        let mut crowd = Crowd::new(&graph, Limits { people: 16, ..Default::default() }).unwrap();
        crowd.set_destinations(start, std::iter::empty());
        for pos in people.into_iter().chain([start]) {
            crowd.prepare_at(&graph, &street, Spot { edge: edge.clone(), station: 2.52 },
                Wardrobe::default(), &mut || 0.4).unwrap();
            crowd.admit(&ids, &mut |_| true).unwrap().unwrap();
            let p = &mut crowd.people.last_mut().unwrap().data;
            p.edge = edge.clone();
            p.forward = pos[0] <= start[0] || pos == people[0];
            p.station = 2.52;
            [p.x, p.y] = pos;
            p.heading = if pos[0] <= start[0] { 0.585 } else { -2.836 };
            p.cap = 1.4e-11;
            p.pace = 1.4e-11;
            p.pause = 0.;
        }
        let walker = crowd.people.last().unwrap().id();
        let mut prior = start;
        for i in 0..216 {
            crowd.update(&graph, &street, 1./60., &[], None, 1., &mut || 0.6,
                &mut |c| c.id() == walker, &mut |_, _| true).unwrap();
            let p = crowd.people.last().unwrap().person();
            let now = [p.x, p.y];
            if i < 45 { assert!(dist(start, now) < 0.01); }
            assert!(dist(prior, now) <= 1.25/60. + 1e-8 && room(now), "step {i} {now:?}");
            prior = now;
        }
        let p = crowd.people.last().unwrap().person();
        assert!(query.fault.get().is_none());
        assert_eq!(query.road(p.x, p.y), Some(false));
        assert_eq!(p.station, 0.);
        assert!(p.forward && p.state == State::Walk);

        // The bicycle takes the newly vacated space. Once the brief
        // yielding interval expires the walker still checks the road.
        let entered = Crossing { bike_entered: true };
        let waits = crowd.walking_stats().traffic_waits;
        for _ in 0..90 {
            crowd.update(&graph, &entered, 1./60., &[], None, 1., &mut || 0.6,
                &mut |c| c.id() == walker, &mut |_, _| true).unwrap();
            let p = crowd.people.last().unwrap().person();
            assert_eq!(p.station, 0.);
            assert_eq!(query.road(p.x, p.y), Some(false));
        }
        assert!(crowd.walking_stats().traffic_waits > waits);
    }

    #[test]
    fn olsanske_namesti_waiter_can_step_diagonally_out_of_a_bus_corner() {
        let p = [-467.667, 2572.39];
        let street = Street {
            front: obstacle(-468.06, 2570.15, 1.275),
            kerb: -466.85,
            fence: false,
        };
        let queue = [[-468.197, 2572.539], [-467.936, 2573.086]];
        let room = |end: Point| {
            (1..=4).all(|i| {
                let next = mix(p, end, f64::from(i) * 0.25);
                queue.into_iter().all(|other| dist(next, other) >= 0.6
                    || dist(next, other) >= dist(p, other))
            })
        };
        let choose = |s: &Street, test: &dyn Fn(Point) -> bool| {
            refuge(&Queries::new(s, 512), p, p, [1., 0.], Some(72.2), test)
        };
        let straight = choose(&street, &|_| true).unwrap();
        assert!(!room(straight));
        let end = choose(&street, &room).unwrap();
        assert!(end[0] < street.kerb && end[0] > straight[0] && room(end));
        assert!(dist(p, end) <= 1.00001);
        assert!(choose(&street, &|_| false).is_none());
        let narrow = Street { kerb: p[0] + 0.45, ..street };
        assert!(choose(&narrow, &room).is_none());
    }

    #[test]
    fn postovka_waiter_only_backs_away_on_the_pavement() {
        let p = [-8264.61, 941.36];
        let mut street = Street {
            front: obstacle(-8266.86, 942.87, 1.29),
            kerb: -8262.,
            fence: false,
        };
        let escape = |s: &Street| refuge(&Queries::new(s, 256), p, p, [1., 0.], Some(72.2), |_| true);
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
