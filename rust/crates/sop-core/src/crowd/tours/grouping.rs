use super::*;
impl Tours {
    fn open_side(&mut self, env: &dyn Environment, at: [f64; 2]) -> Result<f64, Error> {
        let mut best = 0.;
        let mut most = -1;
        for k in 0..8 {
            let angle = f64::from(k) / 8. * std::f64::consts::TAU;
            let mut room = 0;
            for d in [1.5, 2.5, 3.5] {
                for offset in [-0.5, 0., 0.5] {
                    let x = at[0] + (angle + offset).cos() * d;
                    let y = at[1] + (angle + offset).sin() * d;
                    if !self.blocked(env, x, y)? && self.road(env, x, y)? == Some(false) {
                        room += 1;
                    }
                }
            }
            if room > most {
                most = room;
                best = angle;
            }
        }
        Ok(best)
    }
    #[allow(
        clippy::too_many_arguments,
        reason = "Same Source gather with explicit initial coincident placement"
    )]
    pub(super) fn gather(
        &mut self,
        crowd: &Crowd,
        env: &dyn Environment,
        group: &mut Group,
        toward: f64,
        guide: &Person,
        initial: bool,
        random: &mut dyn FnMut() -> f64,
    ) -> Result<(), Error> {
        let n = group.members.len();
        let front = (n as f64 * 0.55).ceil() as usize;
        let mut spots = [[0.; 2]; 16];
        let mut len = 0;
        for row in 0..2 {
            let count = if row == 1 { n - front } else { front };
            let spread = (0.42 * count as f64 + 0.4).min(2.6);
            for j in 0..count {
                let angle = toward
                    + if count > 1 {
                        (j as f64 / (count - 1) as f64 - 0.5) * spread
                    } else {
                        0.
                    }
                    + (self.random(random)? - 0.5) * 0.12;
                for radius in [
                    2.3 + row as f64 * 0.95,
                    1.8 + row as f64 * 0.8,
                    3.4 + row as f64,
                ] {
                    let point = [
                        guide.x + angle.cos() * radius,
                        guide.y + angle.sin() * radius,
                    ];
                    if !self.blocked(env, point[0], point[1])?
                        && self.road(env, point[0], point[1])? == Some(false)
                        && !spots[..len]
                            .iter()
                            .any(|s| distance(s[0] - point[0], s[1] - point[1]) < 0.6)
                    {
                        spots[len] = point;
                        len += 1;
                        break;
                    }
                }
            }
        }
        let roadside = self.road(env, guide.x, guide.y)? == Some(true);
        for k in 0..24 {
            if len == n {
                break;
            }
            let q =
                guide.edge.path().at(guide.station
                    + if k % 2 == 1 { -1. } else { 1. } * (1.3 + (k / 4) as f64 * 0.6));
            let side = if k & 2 != 0 { -0.45 } else { 0.45 };
            let point = [q.x + q.ang.sin() * side, q.y - q.ang.cos() * side];
            if !self.blocked(env, point[0], point[1])?
                && (roadside || self.road(env, point[0], point[1])? == Some(false))
                && !spots[..len]
                    .iter()
                    .any(|p| distance(p[0] - point[0], p[1] - point[1]) < 0.5)
            {
                spots[len] = point;
                len += 1;
            }
        }
        group.hold.heading = toward;
        let mut order = std::array::from_fn::<_, 16, _>(|i| i);
        if !initial {
            order[..n].sort_by(|&a, &b| {
                let a = group.members[a].actor.person(crowd).unwrap_or(guide);
                let b = group.members[b].actor.person(crowd).unwrap_or(guide);
                distance(a.x - guide.x, a.y - guide.y)
                    .total_cmp(&distance(b.x - guide.x, b.y - guide.y))
            });
        }
        for &i in &order[..n] {
            let member = &mut group.members[i];
            let p = member
                .actor
                .person(crowd)
                .ok_or(Error::Invalid("Source tour gather actor"))?;
            let point = if initial {
                [guide.x, guide.y]
            } else {
                [p.x, p.y]
            };
            let mut best = None;
            let mut closest = f64::INFINITY;
            for (k, s) in spots[..len].iter().enumerate() {
                let d = distance(s[0] - point[0], s[1] - point[1]);
                if d < closest {
                    closest = d;
                    best = Some(k);
                }
            }
            let at = if let Some(k) = best {
                let at = spots[k];
                spots.copy_within(k + 1..len, k);
                len -= 1;
                at
            } else {
                point
            };
            member.hold.x = at[0];
            member.hold.y = at[1];
            member.hold.heading = (guide.y - at[1]).atan2(guide.x - at[0])
                + (self.random(random)? - 0.5) * if member.away { 2.4 } else { 0.3 };
        }
        Ok(())
    }
    pub(super) fn start(
        &mut self,
        crowd: &mut Crowd,
        graph: &WalkGraph,
        env: &dyn Environment,
        at: [f64; 2],
        random: &mut dyn FnMut() -> f64,
        offscreen: &mut dyn FnMut(f64, f64) -> bool,
    ) -> Result<(), Error> {
        if self.groups.len() == source::CAPACITY {
            return Err(Error::Limit("Source tour authored sight capacity"));
        }
        let mut choices = [0usize; 23];
        let mut choices_len = 0;
        for i in 0..23 {
            let p = self.sights[i].point;
            if distance(p[0] - at[0], p[1] - at[1]) < source::REACH
                && offscreen(p[0], p[1])
                && !self.groups.iter().any(|g| {
                    g.guide.person(crowd).is_some_and(|p| {
                        distance(p.x - self.sights[i].point[0], p.y - self.sights[i].point[1]) < 60.
                    })
                })
            {
                choices[choices_len] = i;
                choices_len += 1;
            }
        }
        let pick = (self.random(random)? * choices_len as f64).floor() as usize;
        if pick >= choices_len {
            return Ok(());
        }
        let sight = choices[pick];
        let Some(spot) = self.nearest(
            crowd,
            env,
            self.sights[sight].point[0],
            self.sights[sight].point[1],
        )?
        else {
            return Ok(());
        };
        let n = 7 + (self.random(random)? * 10.).floor() as usize;
        let mut picked = [None; 17];
        let mut picked_len = 0;
        for _ in 0..400 {
            if picked_len > n {
                break;
            }
            let index = (self.random(random)? * crowd.people.len() as f64).floor() as usize;
            if let Some(person) = crowd.people.get(index) {
                let p = &person.data;
                let key = Actor {
                    id: person.id(),
                    serial: p.serial,
                };
                if p.state == State::Walk
                    && !p.kept
                    && p.hurt.is_none()
                    && !self.has_route(key.id, key.serial)
                    && !picked[..picked_len].contains(&Some(key))
                    && offscreen(p.x, p.y)
                {
                    picked[picked_len] = Some(key);
                    picked_len += 1;
                }
            }
        }
        if picked_len < (n + 1).min(8) {
            return Ok(());
        }
        let guide = picked[picked_len - 1].unwrap();
        picked_len -= 1;
        let memory = graph.budget().reserve_memory(
            2 * std::mem::size_of::<Group>()
                + 16 * std::mem::size_of::<Member>()
                + 121 * std::mem::size_of::<[f64; 2]>()
                + 128,
        )?;
        let mut members = Vec::new();
        members
            .try_reserve_exact(16)
            .map_err(|_| Error::Limit("Source tour members"))?;
        let mut trail = Vec::new();
        trail
            .try_reserve_exact(121)
            .map_err(|_| Error::Limit("Source tour trail"))?;
        if members.capacity() > 16 || trail.capacity() > 121 {
            return Err(Error::Limit("Source tour actual buffers"));
        }
        self.serial = self
            .serial
            .checked_add(1)
            .ok_or(Error::Limit("Source tour serial"))?;
        let q = spot.edge.path().at(spot.station);
        let hold = Hold {
            key: crowd.next_hold_key()?,
            serial: self.serial,
            x: q.x,
            y: q.y,
            heading: 0.,
        };
        for (k, key) in picked[..picked_len].iter().enumerate() {
            members.push(Member {
                actor: key.unwrap(),
                hold: Hold {
                    key: crowd.next_hold_key()?,
                    ..hold
                },
                back: 1.6
                    + (k / 2) as f64 * 0.9
                    + (k % 2) as f64 * 0.45
                    + (self.random(random)? - 0.5) * 0.4,
                side: (k % 2) as f64 * 0.9 - 0.45 + (self.random(random)? - 0.5) * 0.35,
                away: self.random(random)? < 0.25,
            });
        }
        let until = self.clock + 10. + self.random(random)? * 50.;
        let left = 2 + (self.random(random)? * 4.).floor() as usize;
        let umbrella = (self.bright)(self.random(random)? * 10_000.)?;
        let mut group = Group {
            guide,
            hold,
            speed: self.actor(crowd, guide)?.speed,
            umbrella,
            members,
            trail,
            phase: Phase::Talk,
            until,
            at: sight,
            next: None,
            target: None,
            visited: std::array::from_fn(|i| i == sight),
            left,
            check: [q.x, q.y, 0.],
            route: None,
            _memory: memory,
        };
        let mut guide_data = self.actor(crowd, guide)?.clone();
        guide_data.edge = spot.edge;
        guide_data.station = spot.station;
        guide_data.x = q.x;
        guide_data.y = q.y;
        guide_data.state = State::Hold;
        guide_data.hold = Some(hold);
        guide_data.kept = true;
        guide_data.speed = source::PACE;
        guide_data.pause = 0.;
        guide_data.stuck = 0.;
        guide_data.vx = 0.;
        guide_data.vy = 0.;
        guide_data.pace = 0.;
        let toward = self.open_side(env, [q.x, q.y])?;
        // Source initial members are all at q before the stable nearest-place
        // assignment. Their old positions must not change its ties/order.
        self.gather(crowd, env, &mut group, toward, &guide_data, true, random)?;
        guide_data.hold = Some(group.hold);
        guide_data.heading = group.hold.heading;
        let staging = graph.budget().reserve_memory(
            17 * std::mem::size_of::<Placement>() + std::mem::size_of::<Pending>() + 128,
        )?;
        let mut people = Vec::new();
        people
            .try_reserve_exact(17)
            .map_err(|_| Error::Limit("Source tour placement staging"))?;
        if people.capacity() > 17 {
            return Err(Error::Limit("Source tour placement actual staging"));
        }
        let mut candidate = self.candidate(crowd, guide)?;
        candidate.data = guide_data;
        candidate.requires_floor = true;
        people.push(candidate);
        for m in &group.members {
            let mut p = self.candidate(crowd, m.actor)?;
            p.data.state = State::Hold;
            p.data.hold = Some(m.hold);
            p.data.x = m.hold.x;
            p.data.y = m.hold.y;
            p.data.heading = m.hold.heading;
            p.data.pause = 0.;
            p.data.stuck = 0.;
            p.data.vx = 0.;
            p.data.vy = 0.;
            p.data.pace = 0.;
            p.requires_floor = true;
            people.push(p);
        }
        self.pending = Some(Pending::Start {
            group: Box::new(group),
            people,
            _memory: staging,
        });
        Ok(())
    }
}
