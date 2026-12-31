use crate::{network::PathPoint, routing::Route, traffic::{Agent, Obstacle}};

const INTO_TURN: f64 = 10.;

/// A view down the actual route at the same instant as the 21 frozen
/// circles. Include 45 m beyond the cab, sampled at 3 m intervals. A
/// stationary tram occupies only its own three sections.
pub struct Course {
    height: Option<f64>,
    speed: f64,
    points: [[f64; 2]; 16],
}

impl Course {
    pub fn new(height: Option<f64>, speed: f64, at: impl Fn(f64) -> [f64; 2]) -> Self {
        Self { height, speed, points: std::array::from_fn(|i| at(i as f64 * 3.)) }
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
        let on_bend = head.edge().is_none();
        let first = if on_bend { 0. } else { head.end() - route.station() };
        let dims = c.dimensions();
        let speed = a.speed();
        if first < 0. || first > dims.length * 2. + (speed * 0.5 + speed * speed / 5. + 5.).min(45.) {
            return None;
        }
        let i = usize::from(!on_bend);
        let bend = route.legs().get(i)?;
        if !(0.55..2.4).contains(&bend.turn()?) { return None; }
        let onward = route.legs().get(i + 1)?;
        onward.edge()?;
        let clear = dims.length + 1.5;
        if onward.end() - onward.start() < clear { return None; }
        let corner = if on_bend { head.path().at(head.start()) } else { head.path().at(head.end()) };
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

/// A driver turning left out of a shared street needs room to wait on
/// the right before the nose begins to swing. A crossing-only gate would
/// reject the approach because the driver already shares the other track.
pub fn before_left(
    a: &Agent, courses: &[Course], circles: &[Obstacle],
) -> Option<f64> {
    if courses.is_empty() { return None; }
    let car = &a.vehicle().car;
    let route = a.route();
    let first = &route.legs()[0];
    let dims = car.dimensions();
    let remaining = first.end() - route.station();
    // A long chassis can still have its rear axle on a shallow
    // connector when braking for the following left turn must begin.
    let (leg, turn) = if first.edge().is_some() {
        (first, remaining)
    } else {
        if first.turn()? > 0.45 { return None; }
        let next = route.legs().get(1)?;
        next.edge()?;
        (next, remaining + next.end() - next.start())
    };
    let speed = a.speed();
    let look = (speed * 0.5 + speed * speed / 5. + 4.).min(45.);
    if turn < 0. || turn > 2. * dims.length + look || route.legs().len() < 3 { return None; }
    let here = first.path().at(route.station());
    let (s, c) = here.ang.sin_cos();
    let nose = dims.length * 0.5 + (car.x - here.x) * c + (car.y - here.y) * s;
    if nose < 0. || nose > dims.length + 2. || turn < nose - 0.5 { return None; }
    let bend = left_exit(route, turn, here.ang)?;
    // Include the rear clearing the exit. Estimate the slower speed
    // through the bend and allow a driver at rest time to move off.
    let leave = turn + INTO_TURN - nose + dims.length;
    let wait = (leave / (0.65 * speed).max(2.4) + 0.6).min(10.);
    let height = a.vehicle().support.height;
    for (tram, body) in courses.iter().zip(circles.chunks_exact(21)) {
        let front = tram.points[0];
        if (front[0] - car.x).abs() > 85. || (front[1] - car.y).abs() > 85.
            || height.zip(tram.height).is_some_and(|(z, h)| (z - h).abs() > 1.7)
        {
            continue;
        }
        let limit = if tram.speed >= 0.45 { wait * tram.speed } else { 0. };
        let corner = leg.path().at(leg.end());
        let (sy, cx) = corner.ang.sin_cos();
        // A rail beside the junction must run towards this driver
        // and lie between its approach lane and the intended exit.
        // Allow five metres on either side of the connector for the
        // width of the crossing and the swing of the first section.
        let approach = |p: [f64; 2], q: [f64; 2]| {
            let (dx, dy) = (q[0] - p[0], q[1] - p[1]);
            let len = dx.hypot(dy);
            if len < 0.1 || dx * cx + dy * sy > -0.8 * len { return false; }
            let (dx, dy) = (dx / len, dy / len);
            let across = |x, y| (y - p[1]) * dx - (x - p[0]) * dy;
            let distance = (corner.x - p[0]) * dx + (corner.y - p[1]) * dy;
            let at = across(corner.x, corner.y);
            let out = across(bend.x, bend.y);
            distance >= -5. && distance <= len + 5. && (-0.5..=6.).contains(&at)
                && out <= at - 1. && out < 1.25 + 0.5 * dims.width
        };
        let occupied = body.chunks_exact(7).any(|p| {
            approach([p[0].x, p[0].y], [p[6].x, p[6].y])
        });
        if occupied || tram.points.windows(2).enumerate()
            .take_while(|(i, _)| 3. * (*i as f64) < limit)
            .any(|(_, p)| approach(p[0], p[1]))
        {
            // Wait one vehicle length before the connector. On a
            // bend the two lanes can converge before steering begins.
            return Some((turn - nose - dims.length).max(0.));
        }
    }
    None
}

fn left_exit(route: &Route, turn: f64, heading: f64) -> Option<PathPoint> {
    let bend = route.lookahead(turn + INTO_TURN).p;
    ((bend.ang - heading).sin() > 0.42).then_some(bend)
}
