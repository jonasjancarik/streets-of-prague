use super::*;
impl Crowd {
    fn span(&mut self, a: f64, b: f64, beside: bool, oncoming: bool) {
        // Source's fixed 48-span algorithm, not a population/resource cut.
        if self.span_n == 48 {
            return;
        }
        self.spans[self.span_n] = [
            a,
            b,
            if beside { 1. } else { 0. },
            if oncoming { 1. } else { 0. },
        ];
        self.span_n += 1;
    }
    fn clear(&self, v: f64, now: f64) -> bool {
        let lo = v.min(now);
        let hi = v.max(now);
        for s in &self.spans[..self.span_n] {
            if v > s[0] && v < s[1] || s[2] != 0. && s[1] > lo && s[0] < hi {
                return false;
            }
        }
        true
    }
    fn fits(&self, q: &Queries<'_>, p: &Person, v: f64) -> bool {
        let w = self.way;
        if !self.clear(v, w.now) {
            return false;
        }
        if w.ahead < f64::INFINITY {
            if p.edge.side() != 0. {
                if w.room.sign * v < w.room.lo - 0.25
                    || w.room.sign * v > w.room.hi + if w.room.pave { 0.3 } else { 1.3 }
                {
                    return false;
                }
            } else if v.abs() > (w.room.hi + 0.18).max(0.4) {
                return false;
            }
        }
        !q.blocked(w.bx + w.ux + w.nx * v, w.by + w.uy + w.ny * v, 0.)
            && !q.blocked(
                w.bx + w.ux * 2.5 + w.nx * v,
                w.by + w.uy * 2.5 + w.ny * v,
                0.,
            )
    }
    pub(super) fn avoid(
        &mut self,
        q: &Queries<'_>,
        p: &mut Person,
        index: usize,
        player: Option<PlayerFoot>,
        tours: Option<&tours::Tours>,
        independent: bool,
    ) {
        let dir = if p.forward { 1. } else { -1. };
        let point = p.edge.path().at(p.station + dir * 1.5);
        let base = p.edge.path().at(p.station);
        let ux = point.ang.cos() * dir;
        let uy = point.ang.sin() * dir;
        let nx = point.ang.sin();
        let ny = -point.ang.cos();
        let lane = self.lane(q, p, p.station);
        let now = lane + p.dodge;
        let room = self.room;
        self.span_n = 0;
        p.cap = f64::INFINITY;
        if q.charge() {
            let result = q.env.obstacles(p.x, p.y, 5., &mut |o| {
                if !q.charge() {
                    return;
                }
                if ![o.x, o.y, o.radius, o.vx, o.vy]
                    .into_iter()
                    .all(f64::is_finite)
                    || o.radius < 0.
                    || o.height.is_some_and(|v| !v.is_finite())
                {
                    q.fault.set(Some(Error::Invalid("crowd obstacle")));
                    return;
                }
                if (o.kind != ObstructionKind::Car && o.kind != ObstructionKind::Piece)
                    || o.vx.abs() + o.vy.abs() > 0.5
                {
                    return;
                }
                if o.height
                    .zip(p.support.height)
                    .is_some_and(|(a, b)| (a - b).abs() > 3.)
                {
                    return;
                }
                let ax = o.x - base.x;
                let ay = o.y - base.y;
                let along = ax * ux + ay * uy;
                if along < -o.radius - 0.5 || along > 4.5 {
                    return;
                }
                let lat = ax * nx + ay * ny;
                let w = o.radius + 0.6;
                self.span(lat - w, lat + w, along < o.radius + 1., false);
            });
            if let Err(e) = result {
                q.fault.set(Some(e));
            }
        }
        let mut person_ahead = f64::INFINITY;
        let share_lane = independent && (2.0..=3.5).contains(&p.edge.raw().width)
            && p.edge.raw().hw == "footway";
        let mut meeting = false;
        p.journey.passing = p.journey.passing.saturating_sub(1);
        let mut block_at = f64::INFINITY;
        let mut block_pace = 0.;
        let mut blocker = None;
        if let Some(player) = player.filter(|a| {
            (a.x - p.x).abs() < 6.
                && (a.y - p.y).abs() < 6.
                && (a.height - p.support.height.unwrap_or(0.)).abs() < 1.5
        }) {
            let dx = player.x - base.x;
            let dy = player.y - base.y;
            let along = dx * ux + dy * uy;
            let closing = p.speed - player.vx * ux - player.vy * uy;
            if closing > 0.1 && along > -0.45 && along < 5.5f64.min(1.4 + closing * 1.65) {
                let time = clamp(along / closing, 0., 0.65);
                let side = dx * nx + dy * ny + time * (player.vx * nx + player.vy * ny);
                if (side - lane).abs().min((side - now).abs()) < 1.05 {
                    self.span(side - 0.98, side + 0.98, false, false);
                    person_ahead = along
                }
            }
        }
        let gz = p.support.height.unwrap_or(0.);
        let mut push_x = 0.;
        let mut push_y = 0.;
        let mut held = false;
        let i0 = ((p.x - 5.) / 3.).floor() as i32;
        let i1 = ((p.x + 5.) / 3.).floor() as i32;
        let j0 = ((p.y - 5.) / 3.).floor() as i32;
        let j1 = ((p.y + 5.) / 3.).floor() as i32;
        // Tours cannot change during this query. The walker's membership
        // is the same in every bucket, even when a hash bucket repeats.
        let group = tours.and_then(|t| t.group_of(self.people[index].id(), p.serial).map(|g| (t, g)));
        for i in i0..=i1 {
            for j in j0..=j1 {
                let mut n = self.heads[bucket_cell(i, j)];
                while n >= 0 {
                    if !q.charge() {
                        return;
                    }
                    let other_index = n as usize;
                    n = self.links[other_index];
                    if other_index == index {
                        continue;
                    }
                    let o = &self.people[other_index].data;
                    if group.is_some_and(|(t, g)| t.group_of(self.people[other_index].id(), o.serial) == Some(g)) {
                        continue;
                    }
                    if (o.support.height.unwrap_or(0.) - gz).abs() > 1.5 {
                        continue;
                    }
                    let dx = o.x - base.x;
                    let dy = o.y - base.y;
                    let along = (o.x - p.x) * ux + (o.y - p.y) * uy;
                    let ox = p.x - o.x;
                    let oy = p.y - o.y;
                    // A point outside the push box cannot contribute a
                    // push. Keep the original distance calculation at both
                    // thresholds, including the case of coincident people.
                    let close = ox.abs() < 0.55 && oy.abs() < 0.55;
                    let od = if close { distance(ox, oy) } else { f64::INFINITY };
                    if od < 0.55 {
                        let k = (0.55 - od) * 0.5;
                        let angle = if od > 0.01 { 0. } else { p.serial as f64 * 2.4 };
                        push_x += if od > 0.01 {
                            ox / od * k
                        } else {
                            angle.cos() * k
                        };
                        push_y += if od > 0.01 {
                            oy / od * k
                        } else {
                            angle.sin() * k
                        };
                        if p.serial > o.serial
                            && along > -0.1
                            && o.state == State::Walk
                            && o.pace > 0.2
                        {
                            held = true
                        }
                    }
                    if !(-0.3..=5.5).contains(&along) {
                        continue;
                    }
                    let walking = o.state == State::Walk;
                    let opposite = walking && o.forward != p.forward && Arc::ptr_eq(&o.edge, &p.edge);
                    let footway = share_lane && walking && o.edge.raw().hw == "footway";
                    let within_five = (footway || (opposite && along >= 0.))
                        && (close || distance(ox, oy) < 5.);
                    let stream = footway && within_five;
                    let shared = stream && Arc::ptr_eq(&o.edge, &p.edge);
                    // Parallel, unconnected paths must never queue behind one another.
                    let heading = if stream && !shared {
                        let next = if p.forward { &p.edge.raw().v } else { &p.edge.raw().u };
                        let other = o.edge.raw();
                        if next == &other.u || next == &other.v {
                            ux * o.heading.cos() + uy * o.heading.sin()
                        } else { 0. }
                    } else { 0. };
                    if shared || heading < -0.85 {
                        // Three seconds at the 15 Hz neighbour check carry a stream
                        // across a short connector even as the edge normal flips.
                        p.journey.passing = 45;
                    }
                    if opposite && along >= 0. && within_five {
                        meeting = true;
                    }
                    let ovx = if walking {
                        o.heading.cos() * o.pace
                    } else if o.state == State::Down {
                        0.
                    } else {
                        o.vx
                    };
                    let ovy = if walking {
                        o.heading.sin() * o.pace
                    } else if o.state == State::Down {
                        0.
                    } else {
                        o.vy
                    };
                    let toward = ovx * ux + ovy * uy;
                    // Keep the queue on its half of a two-way footway while a
                    // leader slows down at the next vertex. Treating the leader
                    // as a parked object sends the following line into oncomers.
                    let following = if shared { p.forward == o.forward } else { heading > 0.85 };
                    if following && p.journey.passing > 0 && (0.25..1.7).contains(&along)
                        && (ox * nx + oy * ny).abs() < 0.9
                        && !tours.is_some_and(|t| t.grouped(self.people[other_index].id(), o.serial))
                    {
                        let headway = (toward.max(0.) + (along - 0.9) * 2.).max(0.);
                        p.cap = p.cap.min(headway).min(((along - 0.68) * 6.).max(0.));
                        continue;
                    }
                    let closing = p.speed - toward;
                    let beside = along < 0.6;
                    if !beside && (closing < 0.1 || along > 5.5f64.min(1.2 + closing * 1.4)) {
                        continue;
                    }
                    let time = if beside {
                        0.
                    } else {
                        1.2f64.min(along / closing)
                    };
                    let side = dx * nx
                        + dy * ny
                        + if toward < -0.3 {
                            0.
                        } else {
                            time * (ovx * nx + ovy * ny)
                        };
                    if (side - lane).abs() > 1.4 && (side - now).abs() > 1.4 {
                        continue;
                    }
                    let pass = if opposite
                        && p.edge.raw().hw == "footway" && (1.2..1.6).contains(&p.edge.raw().width) {
                        p.cap = p.cap.min(1.);
                        0.56
                    } else if toward < -0.3 { 0.8 } else { 0.62 };
                    let serial = o.serial;
                    let paused_ahead = walking && (o.pause > 0. || o.cap == 0.) && o.stuck == 0.
                        && p.forward == o.forward && Arc::ptr_eq(&p.edge, &o.edge);
                    let grouped=tours.is_some_and(|t|t.grouped(self.people[other_index].id(),o.serial))||o.state==State::Hold;
                    self.span(side - pass, side + pass, beside, toward < -0.3);
                    if along < 0.3 {
                        continue;
                    }
                    person_ahead = person_ahead.min(along);
                    if (side - now).abs() < pass.min(0.62) && along < block_at {
                        block_at = along;
                        block_pace = toward;
                        blocker = Some((serial, grouped, paused_ahead))
                    }
                }
            }
        }
        if push_x != 0. || push_y != 0. {
            let x = p.x + push_x;
            let y = p.y + push_y;
            if !q.blocked(x, y, 0.) {
                p.x = x;
                p.y = y
            }
        }
        if held {
            p.pause = p.pause.max(0.3)
        }
        self.way = Way {
            now,
            ahead: person_ahead,
            room,
            bx: base.x,
            by: base.y,
            ux,
            uy,
            nx,
            ny,
        };
        // Establish opposing lanes before the two walkers are close enough
        // to block each other. Keep the existing kerb and obstacle constraints.
        if meeting && p.edge.side() == 0. && room.hi >= 0.4 && room.lo == 0.
            && p.edge.raw().width <= 3.5 {
            let right = dir * (0.4 + p.lane * (room.hi - 0.4));
            if self.fits(q, p, right) {
                self.walking.keep_right += 1;
                p.dodge_to = right - lane;
                if block_at < 1. { p.cap = block_pace.max(0.); }
                return;
            }
        }
        if self.fits(q, p, lane) {
            p.dodge_to = 0.;
            return;
        }
        let kerbside = q.road(base.x + ux + nx * lane, base.y + uy + ny * lane) == Some(false);
        let mut best = f64::NAN;
        let mut cost = f64::INFINITY;
        let mut in_road = false;
        for k in 0..self.span_n {
            let span = self.spans[k];
            for e in 0..2 {
                let v = if e == 1 {
                    span[1] + 0.01
                } else {
                    span[0] - 0.01
                };
                let mut c = (v - now).abs();
                if span[3] != 0. && if e == 1 { dir } else { -dir } < 0. {
                    c += 0.8
                }
                let off =
                    kerbside && q.road(base.x + ux + nx * v, base.y + uy + ny * v) == Some(true);
                if off {
                    c += 2.
                }
                if c < cost && self.fits(q, p, v) {
                    cost = c;
                    best = v;
                    in_road = off
                }
            }
        }
        for d in [0.5, 1., 1.5, 2.] {
            if !best.is_nan() {
                break;
            }
            if self.fits(q, p, now + dir * d) {
                best = now + dir * d
            } else if self.fits(q, p, now - dir * d) {
                best = now - dir * d
            }
        }
        if in_road && blocker.is_some() && block_at < 1.6 {
            best = f64::NAN
        }
        if !best.is_nan() {
            p.dodge_to = best - lane;
            if block_at < 1. {
                p.cap = block_pace.max(0.)
            }
        } else if let Some((serial, theirs, paused_ahead)) = blocker.filter(|_| block_at < 1.6) {
            let mine=tours.is_some_and(|t|t.grouped(self.people[index].id(),p.serial));
            if block_pace > 0.2 {
                p.cap = block_pace * 0.95
            } else if paused_ahead {
                // A short stop in our own queue is not a head-on deadlock.
                p.cap = 0.;
            } else if if tours.is_some(){if mine==theirs{p.serial>serial}else{!mine&&theirs}}else{p.serial>serial} {
                p.pause = p.pause.max(0.25);
                p.stuck += 0.1
            } else if block_at < 0.8 {
                p.cap = 0.
            }
        } else if person_ahead < 1.8 && blocker.is_none() {
            p.pause = p.pause.max(0.25)
        }
    }
}
