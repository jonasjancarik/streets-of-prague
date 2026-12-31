//! A tram lane is a crossing, even when there is no tram in sight.
//! Apply the same track geometry to placements, walking targets and
//! actual strides (a turn or a dodge can cut across two good targets).
use super::{Crowd, Person, Queries, journeys, trams};
use crate::{network::Point, play::TramTrack};

fn floor(p: &Person) -> i32 {
    p.support.level.or(p.edge.raw().level).unwrap_or(0)
}

fn across(track: TramTrack, dx: f64, dy: f64) -> bool {
    let [x, y] = track.along;
    (x * dy - y * dx).abs() >= (x * dx + y * dy).abs()
}

impl Queries<'_> {
    fn track(&self, x: f64, y: f64, level: i32) -> Option<TramTrack> {
        self.env.tram_track(x, y, level).filter(|_| self.charge())
    }

    pub(super) fn on_track(&self, p: &Person) -> bool {
        self.track(p.x, p.y, p.edge.raw().level.unwrap_or(0))
            .is_some()
    }

    pub(super) fn standing_room(&self, p: &Person, x: f64, y: f64) -> bool {
        !self.blocked(x, y, 0.) && self.track(x, y, p.edge.raw().level.unwrap_or(0)).is_none()
    }

    // A crossing can be split exactly at the outer rails. Even the
    // endpoints then fail the usual placement retries. Continue out
    // towards the approach within the existing 2 m query margin.
    pub(super) fn approach_spot(
        &self,
        p: &Person,
        point @ (x, y, h): (f64, f64, f64),
    ) -> (f64, f64, f64) {
        let path = p.edge.path();
        let level = p.edge.raw().level.unwrap_or(0);
        if p.station != 0. && p.station != path.length() {
            return point;
        }
        let Some(track) = self.track(x, y, level) else {
            return point;
        };
        let (s, c) = path.at(p.station).ang.sin_cos();
        if !across(track, c, s) {
            return point;
        }
        let out = if p.station == 0. { -1. } else { 1. };
        for i in 1..=4 {
            let d = 0.4 * i as f64 * out;
            let (u, v) = (x + c * d, y + s * d);
            if self.blocked(u, v, 0.) {
                break;
            }
            if self.track(u, v, level).is_none() && self.road(u, v) == Some(false) {
                return (u, v, h);
            }
        }
        point
    }

    // Some approach footways start on the track and end at a light
    // for the next road. Stop at that light, before the next crossing.
    pub(super) fn leads_to_signal(&self, p: &Person, head: Point) -> bool {
        let path = p.edge.path();
        if path.length() > 2.5 {
            return false;
        }
        let far = if p.forward { path.length() } else { 0. };
        let (a, b) = (path.at(p.station), path.at(far));
        if (b.x - head[0]).hypot(b.y - head[1]) > 0.6
            || (a.x - head[0]).hypot(a.y - head[1]) < 0.8
            || self.track(a.x, a.y, 0).is_none()
            || self.track(b.x, b.y, 0).is_some()
        {
            return false;
        }
        (0..=8).all(|i| {
            let at = path.at(path.length() * i as f64 / 8.);
            self.road(at.x, at.y) == Some(false)
        })
    }

    // The carriageway mask can end on the tram bed. When a measured
    // kerb would put a walker along a rail, look for actual pavement
    // nearby. Keep transverse footways and their passing lanes intact.
    pub(super) fn walk_target(&self, p: &Person, at: Point, normal: Point, offset: f64) -> Point {
        let [x, y] = at;
        let level = p.edge.raw().level.unwrap_or(0);
        let Some(track) = self.track(x, y, level) else {
            return at;
        };
        let [nx, ny] = normal;
        if across(track, -ny, nx) {
            return at;
        }
        let [tx, ty] = track.along;
        let side = (track.side * (nx * ty - ny * tx)).signum();
        let reach = super::paths::side_measure_reach(&p.edge);
        for sign in [side, -side] {
            for i in 1..=12 {
                let d = 0.4 * i as f64 * sign;
                if (offset + d).abs() > reach {
                    break;
                }
                let (u, v) = (x + nx * d, y + ny * d);
                if self.blocked(u, v, 0.) {
                    break;
                }
                if self.track(u, v, level).is_none() && self.road(u, v) == Some(false) {
                    return [u, v];
                }
            }
        }
        at
    }
}

impl Crowd {
    // Look past both tracks to an available landing. A crossing
    // can be diagonal or split into several unrelated walk edges.
    fn rail_gap(&self, q: &Queries<'_>, p: &Person, from: Point, dir: Point) -> bool {
        let at = |d: f64| [from[0] + dir[0] * d, from[1] + dir[1] * d];
        // A wall or fence partway across would stop a walker on the
        // tracks. Check the same cells as a stride, through two clear
        // samples beyond the last track. Allow for diagonal crossings.
        let mut outside = false;
        for i in 1..=40 {
            let d = 0.4 * i as f64;
            let [x, y] = at(d);
            if q.blocked(x, y, 0.) {
                return false;
            }
            let clear = q.track(x, y, floor(p)).is_none();
            if outside && clear {
                if !journeys::gap(q, p, from, [x, y], true) {
                    return false;
                }
                // Two walkers can reach the same crossing from opposite
                // sides. Look for an open landing to our right before
                // deciding that the other walker blocks the whole path.
                if self.local_crowding(q, p, at(d - 0.8), [x, y]) == Some(false) {
                    return true;
                }
                let right = |a: f64| {
                    let [u, v] = at(a);
                    [u + dir[1] * 0.7, v - dir[0] * 0.7]
                };
                let beside = right(d);
                return [right(d - 0.4), beside]
                    .into_iter()
                    .all(|[u, v]| !q.blocked(u, v, 0.) && q.track(u, v, floor(p)).is_none())
                    && self.local_crowding(q, p, right(d - 0.8), beside) == Some(false)
                    && journeys::gap(q, p, from, beside, true);
            }
            outside = clear;
        }
        false
    }

    pub(super) fn cross_tracks(
        &self,
        q: &Queries<'_>,
        before: &Person,
        p: &mut Person,
        red: bool,
        dt: f64,
    ) {
        let level = floor(p);
        let start = [before.x, before.y];
        // The last stride can end beyond the band but still run into
        // someone waiting there. Steer from the current position then.
        if before.journey.across != [0; 2]
            && self.local_crowding(q, p, start, [p.x, p.y]) != Some(false)
        {
            [p.x, p.y] = start;
        }
        let Some(track) = q.track(p.x, p.y, level) else {
            p.journey.across = [0; 2];
            p.journey.sidestep_cm = 0;
            return;
        };
        let (dx, dy) = (p.x - before.x, p.y - before.y);
        let step = dx.hypot(dy);
        let [tx, ty] = track.along;
        let mut sign = (dx * ty - dy * tx).signum();
        let entering = q.track(before.x, before.y, level).is_none();
        let onward = if entering {
            [0; 2]
        } else {
            before.journey.across
        };
        p.journey.sidestep_cm = if entering {
            0
        } else {
            before.journey.sidestep_cm
        };
        let remembered = (ty * f64::from(onward[0]) - tx * f64::from(onward[1])) / 127.;
        // A dodge or a push from the crowd can move someone sideways
        // or backwards onto the first rail. Start a crossing only when
        // both the walking route and the stride lead across it.
        let crossing = step > 1e-6
            && across(track, dx, dy)
            && (!entering
                || p.pace > 0.
                    && (p.journey.crossing() || {
                        let (s, c) = p.edge.path().at(p.station).ang.sin_cos();
                        let forward = if p.forward { 1. } else { -1. };
                        across(track, c, s) && (dx * c + dy * s) * forward > 0.
                    }));
        if entering && crossing && !red {
            // Check traffic before the first step, including on gravel
            // and at a crossing which has no separate road polygon.
            if p.journey.traffic > self.clock || !self.rail_gap(q, p, start, [dx / step, dy / step])
            {
                [p.x, p.y] = start;
                p.pace = 0.;
                if p.edge.serial() == before.edge.serial() {
                    p.station = before.station;
                }
                if p.journey.traffic <= self.clock {
                    p.journey.traffic = self.clock + 0.25;
                }
                return;
            }
        }
        let normal = |sign: f64| [ty * sign, -tx * sign].map(|v| (v * 127.).round() as i8);
        if crossing
            && (!entering || !red)
            && sign * remembered >= -0.5
            && (entering || trams::step_free(q, start, [p.x, p.y], p.support.height))
        {
            p.journey.across = normal(sign);
            return;
        }
        if !entering {
            p.pause = 0.;
        }
        let clear = |next: Point| {
            (!red
                || q.road(start[0], start[1]) != Some(false)
                || q.road(next[0], next[1]) == Some(false))
                && trams::step_free(q, start, next, p.support.height)
                && self.local_crowding(q, p, start, next) == Some(false)
        };
        let mut next = start;
        if entering {
            // Stay on the same side. A diagonal shortcut or a dodge
            // cannot turn the track itself into a longitudinal footway.
            let along = dx * tx + dy * ty;
            if !red {
                let side = track.side.signum();
                for out in [0_f64, 0.25, 0.6] {
                    let k = along / out.hypot(1.);
                    let d = k.abs() * side * out;
                    let follow = [start[0] + tx * k + ty * d, start[1] + ty * k - tx * d];
                    if q.track(follow[0], follow[1], level).is_none() && clear(follow) {
                        next = follow;
                        break;
                    }
                }
            }
        } else {
            // Cross in one direction through a split footway. A pause
            // or a new turn at the intermediate node is not a refuge.
            sign = if remembered.abs() > 0.5 {
                remembered.signum()
            } else {
                track.side.signum()
            };
            let d = (dt * p.speed).min(0.18);
            // A tram can arrive on the second track after entry. Its
            // flank would cancel the transverse part of each stride,
            // leaving the walker sliding along the car. Turn back only
            // with room behind, then remember the retreat across both
            // tracks just like the original crossing.
            let across_at = |s: f64| [start[0] + ty * s, start[1] - tx * s];
            if trams::step_blocker(q, start, across_at(sign * 0.18), p.support.height)
                == Some(trams::Block::Tram)
                && clear(across_at(-sign * 0.35))
            {
                sign = -sign;
            }
            // Pass a waiting neighbour or a post diagonally, still
            // making more progress across the rails than along them.
            for slope in [0_f64, -0.6, 0.6, -0.95, 0.95] {
                let k = sign * d / slope.hypot(1.);
                let out = [
                    start[0] + (ty + slope * tx) * k,
                    start[1] + (-tx + slope * ty) * k,
                ];
                if !clear(out) {
                    continue;
                }
                if next == start {
                    next = out;
                }
                let s = sign * 0.65 / slope.hypot(1.);
                let ahead = [
                    start[0] + (ty + slope * tx) * s,
                    start[1] + (-tx + slope * ty) * s,
                ];
                if self.local_crowding(q, p, start, ahead) == Some(false) {
                    next = out;
                    break;
                }
            }
            // Two people can meet head on or reach a new queue. If
            // neither shoulder clears diagonally, step to the right
            // relative to the crossing, whichever way the rail was
            // drawn. Bound sideways travel to one person's width.
            let ahead = [start[0] + ty * sign * 0.35, start[1] - tx * sign * 0.35];
            if next == start
                && p.journey.sidestep_cm < 60
                && self.local_crowding(q, p, start, ahead) == Some(true)
            {
                let room = f64::from(60 - p.journey.sidestep_cm) * 0.01;
                let step = d.min(room);
                for side in [-sign, sign] {
                    let shift = |s: f64| [start[0] + tx * side * s, start[1] + ty * side * s];
                    let out = shift(step);
                    if self.local_crowding(q, p, start, shift(room.min(0.25))) == Some(false)
                        && clear(out)
                    {
                        next = out;
                        p.journey.sidestep_cm += (step * 100.).ceil() as u8;
                        break;
                    }
                }
            }
            if next != start {
                p.journey.across = normal(sign);
            }
        }
        [p.x, p.y] = next;
        let (dx, dy) = (p.x - start[0], p.y - start[1]);
        p.pace = dx.hypot(dy) / dt.max(1e-5);
        if p.pace > 0. {
            let turn = dy.atan2(dx) - before.heading;
            p.heading = before.heading + turn.sin().atan2(turn.cos()).clamp(-5. * dt, 5. * dt);
        } else if entering && !red {
            p.stuck = before.stuck + dt;
        }
    }
}
