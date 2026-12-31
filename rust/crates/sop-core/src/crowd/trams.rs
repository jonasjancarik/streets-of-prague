//! A pedestrian waiting at a crossing can already be on the tracks. The
//! ordinary crossing check would then wait forever for the stopped tram to
//! pass. Clear the track on foot, hurrying for a close moving tram.
//! No changes to the tram's obstacle tests, collisions or departure rules.
use super::{Error, ObstructionKind, Person, Queries};
use crate::trams::{MAX_TRAMS, Part};

#[derive(Clone, Copy, Default)]
struct Approach {
    points: [[f64; 2]; 4],
    forward: [f64; 2],
    reach: f64,
    level: i32,
    speed: f64,
}
impl Approach {
    // Do not extrapolate the long, rigid front section. On Anděl's curve
    // the first clearance check can lie 40 cm away from that tangent.
    fn crossing(&self, x: f64, y: f64, level: i32) -> Option<(f64, f64, [f64; 2])> {
        let [a, b] = self.points[0];
        let dx = x - a;
        let dy = y - b;
        if level != self.level || dx.abs() > self.reach + 3. || dy.abs() > self.reach + 3. {
            return None;
        }
        let [ux, uy] = self.forward;
        let before = dx * ux + dy * uy;
        let mut nearest = 2.65 * 2.65;
        let mut result = None;
        if before < 0. && before >= -1.8 {
            let side = dx * uy - dy * ux;
            if side * side < nearest {
                nearest = side * side;
                result = Some((1. + before, side, self.forward));
            }
        }
        for (n, pair) in self.points.windows(2).enumerate() {
            let start = 1. + n as f64 * 3.5;
            if start > self.reach {
                break;
            }
            let [x0, y0] = pair[0];
            let tx = pair[1][0] - x0;
            let ty = pair[1][1] - y0;
            let length = tx * tx + ty * ty;
            if length < 0.01 {
                continue;
            }
            let (ax, ay) = (x - x0, y - y0);
            let u = (ax * tx + ay * ty) / length;
            let t = u.clamp(0., 1.);
            let d = start + 3.5 * t;
            if (n == 0 && before < -1.8) || d > self.reach || u > 1. {
                continue;
            }
            let d2 = (ax - tx * t).powi(2) + (ay - ty * t).powi(2);
            if d2 >= nearest {
                continue;
            }
            nearest = d2;
            let inv = length.sqrt().recip();
            result = Some((d, (ax * ty - ay * tx) * inv, [tx * inv, ty * inv]));
        }
        result
    }
}

/// A bounded local list built once per update. No rail owner is cloned
/// and no path or nearest-station lookup is done in the walker loop.
pub(super) struct Approaches {
    rows: [Approach; MAX_TRAMS],
    count: usize,
    doors: Option<ClosingDoors>,
}

struct ClosingDoors {
    gates: [Part; 6],
    mask: u8,
    level: i32,
}
impl ClosingDoors {
    // An independent walker waiting at a red crossing can otherwise
    // stand in a light curtain forever. Step out on the platform normal,
    // a little beyond the beam, and stay clear until this stroke finishes.
    fn step(
        &self,
        q: &Queries<'_>,
        [x, y]: [f64; 2],
        level: i32,
        height: Option<f64>,
        stride: f64,
    ) -> Option<[f64; 2]> {
        if level != self.level || (x - self.gates[2].x).abs() > 19.
            || (y - self.gates[2].y).abs() > 19. || !q.charge_many(6)
        {
            return None;
        }
        for (i, p) in self.gates.iter().enumerate() {
            if self.mask & (1 << i) == 0 {
                continue;
            }
            let (dx, dy) = (x - p.x, y - p.y);
            if dx.abs() > 1.3 || dy.abs() > 1.3 {
                continue;
            }
            let (s, c) = p.angle.sin_cos();
            let out = dx * s - dy * c;
            if (dx * c + dy * s).abs() >= 0.94 || !(-0.49..=0.76).contains(&out) {
                continue;
            }
            let d = (0.66 - out).clamp(0., stride);
            let step = [d * s, -d * c];
            if d == 0. || step_blocker(q, [x, y], [x + step[0], y + step[1]], height).is_none() {
                return Some(step);
            }
            // Normal walking, walls, other traffic and the original
            // door interlock remain authoritative if there is no space.
            return None;
        }
        None
    }
}
impl Approaches {
    pub(super) fn new(q: &Queries<'_>) -> Result<Self, Error> {
        let mut out = Self {
            rows: [Approach::default(); MAX_TRAMS],
            count: 0,
            doors: q.env.rail_doors().map(|(gates, mask)| ClosingDoors {
                level: q.get(None, || Ok(q.env.rail_level(gates[2].x, gates[2].y))).unwrap_or(0),
                gates,
                mask,
            }),
        };
        let mut overflow = false;
        q.env.rail_paths(&mut |path: [Part; 4], speed| {
            if out.count == MAX_TRAMS {
                overflow = true;
                return;
            }
            let p = path[0];
            let level = q.get(None, || Ok(q.env.rail_level(p.x, p.y))).unwrap_or(0);
            out.rows[out.count] = Approach {
                points: path.map(|p| [p.x, p.y]),
                forward: [p.angle.cos(), p.angle.sin()],
                reach: (4.6 + speed * 1.35).min(11.5),
                level,
                speed,
            };
            out.count += 1;
        });
        if overflow {
            return Err(Error::Limit("crowd tram bodies"));
        }
        Ok(out)
    }
    pub(super) fn make_way(&self, q: &Queries<'_>, p: &mut Person, dt: f64) -> bool {
        let step = self.doors.as_ref().and_then(|doors| {
            doors.step(q, [p.x, p.y], p.support.level.unwrap_or(0), p.support.height, p.speed * dt)
        }).or_else(|| {
            if self.count == 0 || !q.charge_many(self.count) {
                p.journey.rail_exit = [0; 2];
                return None;
            }
            self.displacement(
                q,
                [p.x, p.y],
                p.support.level.unwrap_or(0),
                p.support.height,
                p.serial,
                p.speed,
                dt,
                &mut p.journey.rail_exit,
            )
        });
        let Some([dx, dy]) = step else {
            return false;
        };
        let moved = dx.hypot(dy);
        if moved > 0. {
            p.x += dx;
            p.y += dy;
            let angle = dy.atan2(dx) - p.heading;
            p.heading += angle.sin().atan2(angle.cos()).clamp(-8. * dt, 8. * dt);
        }
        p.pace = if dt > 0. { moved / dt } else { 0. };
        p.stuck = 0.;
        p.cap = f64::INFINITY;
        true
    }
    #[allow(clippy::too_many_arguments)]
    fn displacement(
        &self,
        q: &Queries<'_>,
        [x, y]: [f64; 2],
        level: i32,
        height: Option<f64>,
        serial: u64,
        speed: f64,
        dt: f64,
        exit: &mut [i8; 2],
    ) -> Option<[f64; 2]> {
        // Use the nearest two centre lines, not just the nearer nose.
        // On a two-way crossing two stopped trams used to send the same
        // walker back and forth every time their relative positions changed.
        let spread = (serial.wrapping_mul(2654435761) % 997) as f64 / 997.;
        let mut holds_probe = false;
        let mut hurry = false;
        let mut nearest = [(f64::INFINITY, [0.; 2], 0., false, [0.; 2]); 2];
        for row in &self.rows[..self.count] {
            let Some((ahead, side, [fx, fy])) = row.crossing(x, y, level) else {
                continue;
            };
            if side.abs() >= nearest[1].0 {
                continue;
            }
            let sign = if side.abs() < 0.03 {
                if spread > 0.5 { 1. } else { -1. }
            } else {
                side.signum()
            };
            let entry = (
                side.abs(),
                [fy * sign, -fx * sign],
                ahead,
                row.speed == 0.,
                row.forward,
            );
            if entry.0 < nearest[0].0 {
                // Match Service::clear's first circle exactly. Along a curve
                // the chord projection alone is not the distance to the probe.
                let [px, py] = row.points[0];
                holds_probe = row.speed == 0. && (x - px).hypot(y - py) < 1.3 + 0.4;
                // Jog only while actually in the path of a closing tram.
                hurry = row.speed > 1. && ahead > 0. && ahead < row.speed * 2.5
                    && side.abs() <= 1.65;
                nearest[1] = nearest[0];
                nearest[0] = entry;
            } else {
                nearest[1] = entry;
            }
        }
        let [
            (distance, mut right, ahead, stopped, a),
            (other, second, beyond, still, b),
        ] = nearest;
        let heading = std::mem::take(exit);
        let pace = if hurry {
            (speed * 2.2).clamp(2.9, 3.3)
        } else {
            (speed * 1.45).clamp(1.45, 2.4)
        };
        let stride = (dt * pace).clamp(0., 0.18);
        let dot = |a: [f64; 2], b: [f64; 2]| a[0] * b[0] + a[1] * b[1];
        // At some crossings the centres are only three metres apart.
        // There is no waiting spot between the two clearance envelopes.
        // Cross in front of one of the stopped noses we are blocking.
        // Remember the chosen side until across the centre line, even
        // if the opposing vehicle has since pulled away.
        let mut cross_nose = |dir: [f64; 2]| {
            let [dx, dy] = dir.map(|v| v * stride);
            if step_blocker(q, [x, y], [x + dx, y + dy], height).is_none() {
                *exit = dir.map(|v| (v * 127.).round() as i8);
                Some([dx, dy])
            } else {
                None
            }
        };
        if heading != [0; 2] && stopped && ahead >= 0.85 && distance < 1.78 {
            let dir = heading.map(|v| f64::from(v) / 127.);
            if dot(dir, right) < -0.8 || distance < 0.05 {
                return Some(cross_nose(dir).unwrap_or([0.; 2]));
            }
        }
        if !distance.is_finite() {
            return None;
        }
        let mut room = 1.99 + 0.52 * spread - distance;
        if dot(right, second) < -0.5 {
            if stopped
                && still
                && dot(a, b) < -0.92
                && (2.65..3.49).contains(&(distance + other))
                && other - distance < 0.12
            {
                // Commit only if this person is holding that nose in
                // place and there is room in front of the actual body.
                let mut options = [(ahead, distance, right), (beyond, other, second)];
                if ahead < beyond {
                    options.swap(0, 1);
                }
                for (d, gap, away) in options {
                    if d >= 0.95
                        && (d - 1.).hypot(gap) < 1.675
                        && let Some(step) = cross_nose(away.map(|v| -v))
                    {
                        return Some(step);
                    }
                }
            }
            // Moving along n1 - n2 changes the difference in clearances
            // by |n1 - n2| metres per metre. Do not stride past the local
            // bisector into the opposing path. This also handles curves.
            let nx = right[0] - second[0];
            let ny = right[1] - second[1];
            let len = nx.hypot(ny);
            right = [nx / len, ny / len];
            room = room.min((other - distance) / len);
        }
        let [fx, fy] = [-right[1], right[0]];
        // Clipping the stride keeps a slow frame from jumping a barrier.
        let travel = room.min(stride);
        if travel < 1e-6 || dt <= 0. {
            return Some([0.; 2]);
        }
        // Fan out slightly along the platform. Try the other shoulder of
        // the escape path if a fence, parked vehicle or adjacent tram blocks it.
        let mut barrier = None;
        let following =
            ahead > 0.5 && distance < 1.7 && dot(a, heading.map(|v| f64::from(v) / 127.)) > 0.96;
        for along in [spread * 0.68 - 0.34, 0., 0.9, -0.9] {
            let stride = travel / (1. + along * along).sqrt();
            let dx = (right[0] + fx * along) * stride;
            let dy = (right[1] + fy * along) * stride;
            match step_blocker(q, [x, y], [x + dx, y + dy], height) {
                None => {
                    if following {
                        *exit = heading;
                    }
                    return Some([dx, dy]);
                }
                obstacle if along == 0. => barrier = obstacle,
                _ => {}
            }
        }
        // A stopped car can close the nearer exit while the opposite
        // track is occupied. Follow the side of that car away from the
        // halted nose. Start only while holding its first probe and try a
        // normal side step again at every stride, including at the bumper.
        if barrier == Some(Block::StillCar)
            && (following || (holds_probe && ahead > 0.5))
            && dot(right, second) >= -0.5
        {
            for inward in [0_f64, 0.15, 0.38, 0.72, 1.2] {
                let step = stride / inward.hypot(1.);
                let dx = (a[0] - right[0] * inward) * step;
                let dy = (a[1] - right[1] * inward) * step;
                if step_blocker(q, [x, y], [x + dx, y + dy], height).is_none() {
                    *exit = a.map(|v| (v * 127.).round() as i8);
                    return Some([dx, dy]);
                }
            }
        }
        // Once two trams have passed nose to nose the other *flank* can
        // close the entire gap. It has no forward probes here any more.
        // Return across the stationary nose only from clear space in front
        // of it, while we ourselves hold its 1 m probe. Check every stride.
        if barrier == Some(Block::Tram) && holds_probe && dot(right, second) >= -0.5 {
            if ahead >= 0.95 {
                return Some(cross_nose(right.map(|v| -v)).unwrap_or([0.; 2]));
            }
            // Near the corner, first walk *forwards* beside the halted
            // vehicle. A slight inward bias can clear the next circle of
            // the opposite flank. Never cut the corner into our own car.
            for inward in [0_f64, 0.38, 0.72, 1.2] {
                let step = stride / inward.hypot(1.);
                let dx = (a[0] - right[0] * inward) * step;
                let dy = (a[1] - right[1] * inward) * step;
                if step_blocker(q, [x, y], [x + dx, y + dy], height).is_none() {
                    return Some([dx, dy]);
                }
            }
        }
        Some([0.; 2])
    }
}
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Block {
    Tram,
    StillCar,
    Other,
}
pub(super) fn step_free(q: &Queries<'_>, start: [f64; 2], end: [f64; 2], height: Option<f64>) -> bool {
    step_blocker(q, start, end, height).is_none()
}

pub(super) fn step_blocker(
    q: &Queries<'_>,
    [x, y]: [f64; 2],
    [nx, ny]: [f64; 2],
    height: Option<f64>,
) -> Option<Block> {
    if q.blocked(nx, ny, 0.) || !q.charge() {
        return Some(Block::Other);
    }
    let mut blocked = None;
    let mut near_tram = false;
    let mut block = |obstacle| {
        blocked = Some(if blocked.is_none_or(|b| b == obstacle) {
            obstacle
        } else {
            Block::Other
        });
    };
    if let Err(e) = q.env.obstacles(nx, ny, 3., &mut |o| {
        if !q.charge() {
            block(Block::Other);
            return;
        }
        if o.height
            .zip(height)
            .is_some_and(|(z, h)| (z - h).abs() > 3.)
        {
            return;
        }
        let d = (o.x - nx).hypot(o.y - ny);
        // At a joint the nearest circle can be 1.375 m along the
        // body from a walker already touching the side.
        near_tram |= o.kind == ObstructionKind::Tram && d < o.radius + 1.;
        if d < o.radius + 0.42 && d < (o.x - x).hypot(o.y - y) {
            // A detour needs a single kind of obstruction. Never steer
            // around live traffic, into overlapping bodies or on a fault.
            let obstacle = match o.kind {
                ObstructionKind::Tram => Block::Tram,
                ObstructionKind::Car if o.vx.hypot(o.vy) < 0.1 && d > o.radius + 0.18 => {
                    Block::StillCar
                }
                _ => Block::Other,
            };
            block(obstacle);
        }
    }) {
        q.fault.set(Some(e));
        return Some(Block::Other);
    }
    // The seven circles per section leave gaps at the bellows and
    // corners. Reject the same inward stride that contact resolution
    // would undo. A person already touching the car can still walk out.
    if near_tram {
        q.env.rail_bodies(&mut |parts, heights| {
            let mid = parts[1];
            if (mid.x - nx).abs() > 18. || (mid.y - ny).abs() > 18. {
                return;
            }
            if let Some(hit) = q.get(None, || {
                crate::trams::person_hit(parts, heights, [nx, ny], height, 0.3)
            }) && (nx - x) * hit.normal[0] + (ny - y) * hit.normal[1] < -1e-10 {
                block(Block::Tram);
            }
        });
    }
    if q.fault.get().is_some() { Some(Block::Other) } else { blocked }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::crowd::{Environment, Obstruction};
    // Two pairs of passing trams around Václavské náměstí. The
    // opposing flank is alongside the first 1 m brake probe in each case.
    #[derive(Clone, Copy)]
    struct Passing {
        parts: [Part; 3],
        path: [Part; 4],
    }

    const CAR_18: Passing = Passing {
        parts: [
            Part { x: -2870.2655069772463, y: 2468.4361515342853, angle: -2.1745874224302386 },
            Part { x: -2876.240055245045, y: 2459.862646207599, angle: -2.183738570718128 },
            Part { x: -2882.2516955209157, y: 2451.3149751099563, angle: -2.1837385707181807 },
        ],
        path: [
            Part { x: -2885.7608826676046, y: 2446.325425474001, angle: -2.1837385707181562 },
            Part { x: -2887.7806683160793, y: 2443.4670993238287, angle: -2.202041188140526 },
            Part { x: -2889.846193957984, y: 2440.6415721477697, angle: -2.202041188140526 },
            Part { x: -2891.911719599887, y: 2437.8160449717125, angle: -2.202041188140526 },
        ],
    };

    const CAR_41: Passing = Passing {
        parts: [
            Part { x: -2893.326733324826, y: 2430.7784335877313, angle: 0.9393986020816875 },
            Part { x: -2887.158374391828, y: 2439.213707624396, angle: 0.939398602081635 },
            Part { x: -2881.09403441735, y: 2447.723537884582, angle: 0.9584273025323546 },
        ],
        path: [
            Part { x: -2877.587707954955, y: 2452.7150982357934, angle: 0.9584273025323431 },
            Part { x: -2875.575881296222, y: 2455.5791082733476, angle: 0.9584273025323431 },
            Part { x: -2873.564054637488, y: 2458.443118310903, angle: 0.9584273025323431 },
            Part { x: -2871.552227978755, y: 2461.307128348458, angle: 0.9584273025323431 },
        ],
    };

    const CAR_50: Passing = Passing {
        parts: [
            Part { x: -2818.2895547673497, y: 2543.3344055848993, angle: -2.2083217243626634 },
            Part { x: -2824.424361948531, y: 2534.8762317825704, angle: -2.17842265852235 },
            Part { x: -2830.368451314583, y: 2526.2817132026553, angle: -2.1745874224302386 },
        ],
        path: [
            Part { x: -2833.831832055126, y: 2521.2602598427375, angle: -2.1745874224302497 },
            Part { x: -2835.819017725935, y: 2518.379098078842, angle: -2.1745874224302497 },
            Part { x: -2837.8062033967435, y: 2515.497936314947, angle: -2.1745874224302497 },
            Part { x: -2839.793389067552, y: 2512.6167745510515, angle: -2.1745874224302497 },
        ],
    };

    const CAR_55: Passing = Passing {
        parts: [
            Part { x: -2834.7373599914945, y: 2514.70462480708, angle: 0.9674086742111299 },
            Part { x: -2828.8076623771467, y: 2523.3093436405115, angle: 0.9674086742111299 },
            Part { x: -2822.8166065779806, y: 2531.8712525532683, angle: 0.9558157272907725 },
        ],
        path: [
            Part { x: -2819.2474504550514, y: 2536.817272330238, angle: 0.9244041242256058 },
            Part { x: -2817.1393641800937, y: 2539.611189339982, angle: 0.9244041242256058 },
            Part { x: -2815.0312779051364, y: 2542.405106349726, angle: 0.9244041242256058 },
            Part { x: -2812.922881527721, y: 2545.1987807897226, angle: 0.8895727934028227 },
        ],
    };

    #[derive(Default)]
    struct Street {
        joints: Option<[Passing; 2]>,
        wall: bool,
        car: bool,
        curve: bool,
        crossing: bool,
        pinch: Option<f64>,
        passing: Option<f64>,
        hatch: Option<f64>,
    }
    // Front sections of lines 6 and 9 at Václavské náměstí. Their noses
    // are already 18 m apart and the axes are just under 3 m apart.
    const CARS: [(f64, f64, f64); 2] = [
        (-2834.795716, 2514.619943, 0.967408674),
        (-2841.656675, 2509.915251, -2.174587422),
    ];
    // Two passing nines on Spálená before Lazarská. A pushed hatchback
    // has stopped alongside the leading section, just off the rail axis.
    const LAZARSKA: [(f64, f64, f64); 2] = [
        (-3286.854780, 2391.879419, 1.817624359),
        (-3291.572292, 2397.355424, -1.319716555),
    ];
    impl Street {
        fn sections(&self) -> [(f64, f64, f64); 2] {
            if self.hatch.is_some() { LAZARSKA } else { CARS }
        }
        fn hatch_circles() -> [(f64, f64, f64); 3] {
            let [length, width] = crate::vehicle::saved_body_dimensions("mini").unwrap();
            let radius = width / 2. + 0.02;
            let (s, c) = 1.835809106_f64.sin_cos();
            let end = length / 2. - radius;
            [-end, 0., end].map(|d| (-3287.251380 + d * c, 2398.964294 + d * s, radius))
        }
    }
    impl Environment for Street {
        fn rail_bodies(&self, visit: &mut crate::crowd::RailBodyVisitor<'_>) {
            if let Some(pair) = &self.joints {
                for car in pair {
                    visit(&car.parts, &[Some(17.); 3]);
                }
            }
        }
        fn rail_paths(&self, visit: &mut dyn FnMut([Part; 4], f64)) {
            if let Some(pair) = self.joints {
                for car in pair {
                    visit(car.path, 0.);
                }
            } else if let Some(speed) = self.passing {
                for (x, y, angle) in self.sections() {
                    visit(
                        std::array::from_fn(|i| {
                            let d = 6.1 + 3.5 * i as f64;
                            Part {
                                x: x + d * angle.cos(),
                                y: y + d * angle.sin(),
                                angle,
                            }
                        }),
                        speed,
                    );
                }
            } else if let Some(speed) = self.pinch {
                // Opposing cars 357 and 394 west of Anděl. Positions
                // reconstructed from the two lead sections and tangents.
                for (x, y, angle) in [
                    (-4517.32, 1361.29, 0.10635_f64),
                    (-4516.74, 1364.42, -3.03293),
                ] {
                    visit(
                        std::array::from_fn(|i| Part {
                            x: x + 3.5 * i as f64 * angle.cos(),
                            y: y + 3.5 * i as f64 * angle.sin(),
                            angle,
                        }),
                        speed,
                    );
                }
            } else if self.crossing {
                // Lines 7, 9 and 10 observed at the Anděl scissors.
                for (angle, pts) in [
                    (
                        0.183,
                        [
                            [-4422.314, 1372.205],
                            [-4418.873, 1372.841],
                            [-4415.500, 1373.743],
                            [-4412.181, 1374.856],
                        ],
                    ),
                    (
                        -2.615,
                        [
                            [-4421.566, 1378.420],
                            [-4424.707, 1376.898],
                            [-4428.005, 1375.731],
                            [-4431.402, 1374.907],
                        ],
                    ),
                    (
                        -2.882,
                        [
                            [-4421.798, 1375.969],
                            [-4425.243, 1375.396],
                            [-4428.717, 1374.968],
                            [-4432.191, 1374.541],
                        ],
                    ),
                ] {
                    visit(pts.map(|[x, y]| Part { x, y, angle }), 0.);
                }
            } else if self.curve {
                let pts = [
                    [-4422.168, 1373.173],
                    [-4419.081, 1374.854],
                    [-4416.21, 1376.86],
                    [-4413.7, 1379.27],
                ];
                visit(pts.map(|[x, y]| Part { x, y, angle: 0.427 }), 0.);
            } else {
                visit(
                    std::array::from_fn(|i| Part {
                        x: 1. + 3.5 * i as f64,
                        y: 0.,
                        angle: 0.,
                    }),
                    0.,
                );
            }
        }
        fn cell(&self, _: f64, _: f64) -> Result<u8, Error> {
            Ok(0)
        }
        fn road(&self, _: f64, _: f64) -> Result<Option<bool>, Error> {
            Ok(Some(true))
        }
        fn fence(&self, _: f64, _: f64, _: f64, _: f64) -> Result<bool, Error> {
            Ok(self.wall)
        }
        fn obstacles(
            &self,
            _: f64,
            _: f64,
            _: f64,
            visit: &mut dyn FnMut(Obstruction),
        ) -> Result<(), Error> {
            if let Some(pair) = self.joints {
                for car in pair {
                    for p in car.parts {
                        for d in [-3.85, -2.57, -1.28, 0., 1.28, 2.57, 3.85] {
                            visit(Obstruction {
                                x: p.x + d * p.angle.cos(),
                                y: p.y + d * p.angle.sin(),
                                vx: 0.,
                                vy: 0.,
                                height: Some(17.),
                                radius: 1.25,
                                kind: ObstructionKind::Tram,
                            });
                        }
                    }
                }
            }
            if let Some(speed) = self.passing {
                for (x, y, angle) in self.sections() {
                    for section in [0., -10.45, -20.90] {
                        for i in [-3.85, -2.57, -1.28, 0., 1.28, 2.57, 3.85] {
                            let d = section + i;
                            visit(Obstruction {
                                x: x + d * angle.cos(),
                                y: y + d * angle.sin(),
                                vx: speed * angle.cos(),
                                vy: speed * angle.sin(),
                                height: None,
                                radius: 1.25,
                                kind: ObstructionKind::Tram,
                            });
                        }
                    }
                }
            }
            if let Some(v) = self.hatch {
                for (x, y, radius) in Self::hatch_circles() {
                    visit(Obstruction {
                        x,
                        y,
                        radius,
                        vx: 0.,
                        vy: v,
                        height: None,
                        kind: ObstructionKind::Car,
                    });
                }
            }
            if self.car {
                visit(Obstruction {
                    x: 1.,
                    y: 1.,
                    vx: 0.,
                    vy: 0.,
                    height: None,
                    radius: 1.,
                    kind: ObstructionKind::Car,
                });
            }
            Ok(())
        }
    }
    #[test]
    fn walkers_clear_stopped_noses_beside_the_other_trams_joints() {
        for (pair, slot, start, pace) in [
            ([CAR_55, CAR_50], 1179, [-2820.552905083468, 2537.728621980494], 1.3914317722858078),
            ([CAR_18, CAR_41], 1689, [-2884.9886948982517, 2444.875704705069], 1.3686757883376799),
            ([CAR_50, CAR_55], 2127, [-2832.6685678266435, 2520.4382856300344], 1.3992141539692948),
        ] {
            let street = Street { joints: Some(pair), ..Street::default() };
            for serial in [slot, 0, 1, 2, 3, 4, 5, 6, 7] {
                let q = Queries::new(&street, 100_000);
                let rail = Approaches::new(&q).unwrap();
                let probe = pair[0].path[0];
                let gap = |[x, y]: [f64; 2]| (x - probe.x).hypot(y - probe.y);
                assert!(gap(start) < 1.7);
                let mut at = start;
                let mut dir = [0; 2];
                for _ in 0..180 {
                    let [dx, dy] = rail
                        .displacement(&q, at, 0, Some(17.), serial, pace, 1. / 60., &mut dir)
                        .unwrap_or_default();
                    assert!(dx.hypot(dy) < 0.04);
                    at[0] += dx;
                    at[1] += dy;
                    for car in pair {
                        let hit = crate::trams::person_hit(
                            &car.parts, &[Some(17.); 3], at, Some(17.), 0.3,
                        ).unwrap();
                        assert!(hit.is_none(), "walked into the flank at {at:?}");
                    }
                }
                assert!(gap(at) > 1.9, "walker {slot}/{serial} stuck at {at:?}");
                assert!(q.fault.get().is_none());
            }
        }
    }

    #[test]
    fn bellows_block_only_inward_steps_on_the_same_deck() {
        let street = Street { joints: Some([CAR_50, CAR_55]), ..Street::default() };
        let q = Queries::new(&street, 1000);
        let at = [-2820.552905083468, 2537.728621980494];
        let inside = [at[0] - 0.0268, at[1] + 0.0202];
        assert!(step_blocker(&q, at, inside, Some(17.)) == Some(Block::Tram));
        assert!(step_blocker(&q, inside, at, Some(17.)).is_none());
        assert!(step_blocker(&q, at, inside, Some(21.)).is_none());
    }

    #[test]
    fn vaclavske_walker_leaves_the_first_beam_during_the_closing_warning() {
        // First right-hand threshold and a walker waiting by the crossing.
        let angle = -2.1745874224302386_f64;
        let (s, c) = angle.sin_cos();
        let gate = Part {
            x: -2869.567974 + (13.175 - 10.45) * c + 1.6 * s,
            y: 2469.447484 + (13.175 - 10.45) * s - 1.6 * c,
            angle,
        };
        check_beam_exit(gate, 0, [-2872.472877, 2468.383496]);
    }

    #[test]
    fn biskupcova_walkers_can_leave_the_rear_beam_during_reversal() {
        let rear = Part { x: 220.761249, y: 3239.063105, angle: -1.25133559 };
        for at in [[220.322792, 3239.082496], [220.306427, 3239.082135]] {
            check_beam_exit(rear, 5, at);
        }
    }

    fn check_beam_exit(gate: Part, portal: usize, mut at: [f64; 2]) {
        let (s, c) = gate.angle.sin_cos();
        let mut doors = ClosingDoors { gates: [gate; 6], mask: 1 << portal, level: 0 };
        let lateral = |[x, y]: [f64; 2]| (x - gate.x) * s - (y - gate.y) * c;
        assert!(lateral(at).abs() < 0.48);
        let street = Street::default();
        let q = Queries::new(&street, 10000);
        let wall = Street { wall: true, ..Default::default() };
        let blocked = Queries::new(&wall, 10000);
        let stride = 1.2 / 60.;
        assert_eq!(doors.step(&blocked, at, 0, None, stride), None);
        assert_eq!(doors.step(&q, at, 1, None, stride), None);
        doors.mask = 0;
        assert_eq!(doors.step(&q, at, 0, None, stride), None);
        doors.mask = 1 << portal;
        for _ in 0..90 {
            let [dx, dy] = doors.step(&q, at, 0, None, stride).unwrap();
            assert!(dx.hypot(dy) <= stride + 1e-10);
            assert!((dx * c + dy * s).abs() < 1e-10);
            at[0] += dx;
            at[1] += dy;
        }
        assert!((lateral(at) - 0.66).abs() < 1e-9);
        let outside = [gate.x + 0.9 * s, gate.y - 0.9 * c];
        assert_eq!(doors.step(&q, outside, 0, None, stride), None);
    }

    #[test]
    fn stopped_nose_clears_a_blocked_crossing_at_walking_speed() {
        let street = Street::default();
        let q = Queries::new(&street, 10000);
        let rail = Approaches::new(&q).unwrap();
        for start in [-1.22, -0.23, 0., 0.12, 1.08] {
            let mut at = [1., start];
            for _ in 0..180 {
                let [x, y] = rail
                    .displacement(&q, at, 0, None, 234, 1.3, 1. / 60., &mut [0; 2])
                    .unwrap();
                assert!(x.hypot(y) < 0.04);
                at[0] += x;
                at[1] += y;
            }
            assert!(at[1].abs() > 1.9);
            assert!(start == 0. || at[1].signum() == start.signum());
            assert_eq!(
                rail.displacement(&q, at, 0, None, 234, 1.3, 1. / 60., &mut [0; 2]),
                Some([0., 0.])
            );
        }
        for (at, level) in [([-1., 0.], 0), ([7., 0.], 0), ([1., 0.], 1), ([1., -3.], 0)] {
            assert_eq!(
                rail.displacement(&q, at, level, None, 1, 1.3, 1. / 60., &mut [0; 2]),
                None
            );
        }
    }
    #[test]
    fn run_off_the_rails_only_in_front_of_a_close_moving_tram() {
        let street = Street::default();
        let q = Queries::new(&street, 10000);
        let mut rail = Approaches::new(&q).unwrap();
        for (tram, at, running) in [
            (0., [1., 0.5], false),
            (0.5, [1., 0.5], false),
            (1.5, [4., 0.5], false),
            (4., [4., 0.5], true),
            (4., [4., -1.6], true),
            (4., [4., -1.8], false),
            (4., [-0.5, 0.5], false),
        ] {
            rail.rows[0].speed = tram;
            let [x, y] = rail
                .displacement(&q, at, 0, None, 234, 1.3, 1. / 60., &mut [0; 2])
                .unwrap();
            let pace = x.hypot(y) * 60.;
            assert_eq!(pace > 2.8, running, "{tram} {at:?} {pace}");
            assert!(pace <= 3.31 && y * at[1] > 0.);
        }
    }
    #[test]
    fn andel_curve_leaves_the_first_rail_probe_unobstructed() {
        let street = Street {
            curve: true,
            ..Street::default()
        };
        let q = Queries::new(&street, 10000);
        let rail = Approaches::new(&q).unwrap();
        let mut at = [-4422.58, 1374.76];
        let distance = |at: [f64; 2]| (at[0] + 4422.168).hypot(at[1] - 1373.173);
        assert!(distance(at) < 1.70);
        for _ in 0..60 {
            let [x, y] = rail
                .displacement(&q, at, 0, None, 1, 1.3, 1. / 60., &mut [0; 2])
                .unwrap();
            at[0] += x;
            at[1] += y;
        }
        assert!(distance(at) > 1.95);
    }
    #[test]
    fn walkers_between_two_approaching_trams_clear_both_near_probes() {
        let street = Street {
            crossing: true,
            ..Street::default()
        };
        let q = Queries::new(&street, 100_000);
        let rail = Approaches::new(&q).unwrap();
        for (i, start) in [
            [-4421.55, 1373.66],
            [-4421.90, 1373.64],
            [-4421.80, 1373.71],
            [-4421.78, 1373.61],
            [-4422.51, 1374.31],
            [-4422.85, 1374.78],
        ]
        .into_iter()
        .enumerate()
        {
            for serial in [1, 24, 1062, 1807, 1959] {
                let mut at = start;
                for _ in 0..90 {
                    let [dx, dy] = rail
                        .displacement(&q, at, 0, None, serial, 1.3, 1. / 60., &mut [0; 2])
                        .unwrap();
                    assert!(dx.hypot(dy) < 0.04);
                    at[0] += dx;
                    at[1] += dy;
                }
                for row in &rail.rows[..rail.count] {
                    let [x, y] = row.points[0];
                    assert!(
                        (at[0] - x).hypot(at[1] - y) > 1.70,
                        "walker {i} {serial} at {at:?} remains on {x} {y}"
                    );
                }
                assert_eq!(
                    rail.displacement(&q, at, 0, None, serial, 1.3, 1. / 60., &mut [0; 2]),
                    Some([0.; 2])
                );
            }
        }
    }
    #[test]
    fn narrow_pair_has_no_safe_midpoint() {
        for (i, start) in [
            [-4516.97, 1362.86],
            [-4516.74, 1362.88],
            [-4517.28, 1362.83],
        ]
        .into_iter()
        .enumerate()
        {
            for serial in [1, 24, 1062, 1807, 1959] {
                let street = Street {
                    pinch: Some(0.),
                    ..Street::default()
                };
                let q = Queries::new(&street, 100_000);
                let mut rail = Approaches::new(&q).unwrap();
                let mut at = start;
                let mut dir = [0; 2];
                for frame in 0..180 {
                    if frame == 14 {
                        // The other tram can now advance, so a change in
                        // the second nearest path must not reverse the step.
                        let other = if at[1] < start[1] { 1 } else { 0 };
                        rail.rows[other].speed = 0.5;
                    }
                    let [dx, dy] = rail
                        .displacement(&q, at, 0, None, serial, 1.3, 1. / 60., &mut dir)
                        .unwrap();
                    assert!(dx.hypot(dy) < 0.04);
                    at[0] += dx;
                    at[1] += dy;
                }
                for row in &rail.rows[..rail.count] {
                    let [x, y] = row.points[0];
                    assert!(
                        (at[0] - x).hypot(at[1] - y) > 1.70,
                        "walker {i}/{serial} stuck at {at:?}"
                    );
                }
                assert_eq!(dir, [0; 2]);
            }
        }
    }

    #[test]
    fn stopped_exit_never_starts_towards_moving_noses_or_through_a_wall() {
        for (speed, wall) in [(0.8, false), (0., true)] {
            let street = Street {
                pinch: Some(speed),
                wall,
                ..Street::default()
            };
            let q = Queries::new(&street, 100_000);
            let rail = Approaches::new(&q).unwrap();
            let mut dir = [0; 2];
            let mut at = [-4516.97, 1362.86];
            for _ in 0..120 {
                let [dx, dy] = rail
                    .displacement(&q, at, 0, None, 1, 1.3, 1. / 60., &mut dir)
                    .unwrap();
                at[0] += dx;
                at[1] += dy;
                assert_eq!(dir, [0; 2]);
            }
            assert!((at[1] - 1362.86).abs() < 0.1);
        }
    }

    #[test]
    fn walkers_clear_both_stopped_noses_after_the_front_sections_have_passed() {
        for (i, (start, slot)) in [
            ([-2832.041305, 2520.937196], 1205),
            ([-2844.005380, 2503.987180], 1044),
        ]
        .into_iter()
        .enumerate()
        {
            let (x, y, a) = CARS[i];
            let projection = |[px, py]: [f64; 2]| {
                (
                    (px - x) * a.cos() + (py - y) * a.sin() - 5.1,
                    (px - x) * a.sin() - (py - y) * a.cos(),
                )
            };
            let (f, side) = projection(start);
            assert!((f - 1.).hypot(side) < 1.70 && side < -1.3);
            for (speed, wall) in [(0., false), (0.5, false), (0., true)] {
                let street = Street {
                    passing: Some(speed),
                    wall,
                    ..Street::default()
                };
                let q = Queries::new(&street, 100_000);
                let rail = Approaches::new(&q).unwrap();
                let mut at = start;
                let mut dir = [0; 2];
                for _ in 0..180 {
                    let [dx, dy] = rail
                        .displacement(&q, at, 0, None, slot, 1.3, 1. / 60., &mut dir)
                        .unwrap();
                    assert!(dx.hypot(dy) <= 1.89 / 60.);
                    at[0] += dx;
                    at[1] += dy;
                    let (forward, lateral) = projection(at);
                    assert!(forward >= 0.95, "walked through the front");
                    if speed > 0. || wall {
                        assert!(lateral < -1.2 && dir == [0; 2]);
                    }
                }
                if speed == 0. && !wall {
                    assert!(projection(at).1 > 1.90, "walker {slot} stuck at {at:?}");
                    assert_eq!(dir, [0; 2]);
                }
            }
        }
    }

    #[test]
    fn corner_exit_clears_the_whole_blocking_arc_one_stride_at_a_time() {
        let street = Street {
            passing: Some(0.),
            ..Default::default()
        };
        for (x, y, a) in CARS {
            let (s, c) = a.sin_cos();
            for i in 0..=40 {
                let f = i as f64 * 0.05;
                for side in [0.35_f64, 0.67, 1.18, 1.42] {
                    if (f - 1.).hypot(side) >= 1.7 || (f + 1.25).hypot(side) < 1.55 {
                        continue;
                    }
                    for slot in 0..6 {
                        let q = Queries::new(&street, 100_000);
                        let rail = Approaches::new(&q).unwrap();
                        let mut at = [x + (5.1 + f) * c - side * s, y + (5.1 + f) * s + side * c];
                        let mut exit = [0; 2];
                        let mut clear = false;
                        for _ in 0..180 {
                            let [dx, dy] = rail
                                .displacement(&q, at, 0, None, slot, 1.3, 1. / 60., &mut exit)
                                .unwrap();
                            assert!(dx.hypot(dy) <= 1.89 / 60.);
                            at[0] += dx;
                            at[1] += dy;
                            let forward = (at[0] - x) * c + (at[1] - y) * s - 5.1;
                            let across = (at[1] - y) * c - (at[0] - x) * s;
                            assert!(
                                (forward + 1.25).hypot(across) >= 1.55,
                                "entered stopped nose"
                            );
                            if (forward - 1.).hypot(across) >= 1.7 {
                                clear = true;
                                break;
                            }
                        }
                        assert!(
                            clear,
                            "walker {slot} held probe from {f:.2} m at {side:.2}, car {a:.3}, now {at:?}"
                        );
                    }
                }
            }
        }
    }

    #[test]
    fn lazarska_walkers_go_around_the_stalled_hatchback_to_the_free_side() {
        let (x, y, a) = LAZARSKA[0];
        let (s, c) = a.sin_cos();
        let street = Street {
            passing: Some(0.),
            hatch: Some(0.005),
            ..Street::default()
        };
        for start in [[-3288.147577, 2397.731019], [-3288.057251, 2397.582466]] {
            for hz in [30., 60.] {
                for serial in 0..6 {
                    let q = Queries::new(&street, 500_000);
                    let rail = Approaches::new(&q).unwrap();
                    let mut at = start;
                    let mut exit = [0; 2];
                    let side = |[px, py]: [f64; 2]| (px - x) * s - (py - y) * c;
                    let along = |[px, py]: [f64; 2]| (px - x) * c + (py - y) * s - 5.1;
                    for _ in 0..(5. * hz) as usize {
                        let [dx, dy] = rail
                            .displacement(&q, at, 0, Some(15.29), serial, 1.3, 1. / hz, &mut exit)
                            .unwrap();
                        let next = [at[0] + dx, at[1] + dy];
                        assert!(dx.hypot(dy) <= 1.89 / hz);
                        assert!(
                            along(next) > 0.5 && side(next) > -0.1,
                            "moved into the gap between two trains {next:?}"
                        );
                        for (px, py, r) in Street::hatch_circles() {
                            let d = |[a, b]: [f64; 2]| (a - px).hypot(b - py);
                            assert!(d(next) >= d(at).min(r + 0.42) - 1e-10, "cut into hatch");
                        }
                        at = next;
                        if side(at) >= 1.78 {
                            break;
                        }
                    }
                    assert!(
                        side(at) >= 1.78,
                        "walker {serial} at {hz} Hz from {start:?} stuck {:.3} m ahead, {:.3} m aside",
                        along(at),
                        side(at)
                    );
                }
            }
        }
    }

    #[test]
    fn lazarska_detour_needs_a_stationary_nose_and_a_stationary_car_and_free_ground() {
        for (tram, car, wall) in [(0.01, 0., false), (0., 0.3, false), (0., 0., true)] {
            let street = Street {
                passing: Some(tram),
                hatch: Some(car),
                wall,
                ..Street::default()
            };
            let q = Queries::new(&street, 1000);
            let rail = Approaches::new(&q).unwrap();
            let mut exit = [0; 2];
            assert_eq!(
                rail.displacement(
                    &q,
                    [-3288.147577, 2397.731019],
                    0,
                    Some(15.29),
                    0,
                    1.3,
                    1. / 60.,
                    &mut exit
                ),
                Some([0., 0.])
            );
            assert_eq!(exit, [0; 2]);
        }
    }

    #[test]
    fn fence_and_adjacent_car_still_block_a_side_step() {
        for car in [false, true] {
            let street = Street {
                wall: !car,
                car,
                ..Street::default()
            };
            let q = Queries::new(&street, 1000);
            let rail = Approaches::new(&q).unwrap();
            assert_eq!(
                rail.displacement(&q, [1., 0.5], 0, None, 1, 1.4, 1. / 60., &mut [0; 2]),
                Some([0., 0.])
            );
        }
    }
}
