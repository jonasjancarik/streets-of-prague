use super::*;
impl Tours {
    #[allow(
        clippy::too_many_arguments,
        reason = "Source group step with existing world/query/RNG owners"
    )]
    pub(super) fn step(
        &mut self,
        crowd: &mut Crowd,
        graph: &WalkGraph,
        env: &dyn Environment,
        index: usize,
        _dt: f64,
        at: [f64; 2],
        far: f64,
        random: &mut dyn FnMut() -> f64,
    ) -> Result<Option<EndReason>, Error> {
        // Move the existing owner out temporarily, never clone a roster/route.
        let mut group = self.groups.remove(index);
        let result = self.step_group(crowd, graph, env, &mut group, at, far, random);
        self.groups.insert(index, group);
        result
    }
    fn plan(
        &mut self,
        crowd: &mut Crowd,
        graph: &WalkGraph,
        env: &dyn Environment,
        g: &mut Group,
        to: &Spot,
    ) -> Result<bool, Error> {
        let p = self.actor(crowd, g.guide)?;
        let from = Spot {
            edge: p.edge.clone(),
            station: p.station,
        };
        let Some(route) = route::find(
            crowd,
            graph,
            env,
            &from,
            to,
            &mut self.frame.as_mut().unwrap().work,
            self.work_limit,
        )?
        else {
            return Ok(false);
        };
        let i = g
            .guide
            .index(crowd)
            .ok_or(Error::Invalid("Source tour plan owner"))?;
        crowd.people[i].data.forward = route.forward;
        g.route = Some(route);
        Ok(true)
    }
    fn onward(
        &mut self,
        crowd: &mut Crowd,
        graph: &WalkGraph,
        env: &dyn Environment,
        g: &mut Group,
        random: &mut dyn FnMut() -> f64,
    ) -> Result<bool, Error> {
        let here = self.actor(crowd, g.guide)?;
        let point = [here.x, here.y];
        let mut near = [0usize; 23];
        let mut len = 0;
        if let Some(next) = g.next.filter(|&n| !g.visited[n]) {
            near[0] = next;
            len = 1;
        } else {
            for i in 0..23 {
                let p = self.sights[i].point;
                let d = distance(p[0] - point[0], p[1] - point[1]);
                if !g.visited[i] && d > source::LEG[0] && d < source::LEG[1] {
                    near[len] = i;
                    len += 1;
                }
            }
            near[..len].sort_by(|&a, &b| {
                let a = self.sights[a].point;
                let b = self.sights[b].point;
                distance(a[0] - point[0], a[1] - point[1])
                    .total_cmp(&distance(b[0] - point[0], b[1] - point[1]))
            });
            len = len.min(3);
        }
        while len > 0 {
            let pick = (self.random(random)? * len as f64).floor() as usize;
            let sight = near[pick];
            near.copy_within(pick + 1..len, pick);
            len -= 1;
            let Some(spot) = self.nearest(
                crowd,
                env,
                self.sights[sight].point[0],
                self.sights[sight].point[1],
            )?
            else {
                continue;
            };
            let mut cx = 0.;
            let mut cy = 0.;
            for m in &g.members {
                let p = self.actor(crowd, m.actor)?;
                cx += p.x - point[0];
                cy += p.y - point[1];
            }
            let u = cy.atan2(cx);
            let pause = 1. + self.random(random)?;
            let i = g.guide.index(crowd).unwrap();
            let p = &mut crowd.people[i].data;
            p.state = State::Walk;
            p.hold = None;
            p.pause = pause;
            if !self.plan(crowd, graph, env, g, &spot)? {
                let p = &mut crowd.people[i].data;
                p.state = State::Hold;
                p.hold = Some(g.hold);
                continue;
            }
            g.next = Some(sight);
            g.target = Some(spot);
            g.phase = Phase::Walk;
            g.trail.clear();
            g.trail
                .push([point[0] + u.cos() * 10., point[1] + u.sin() * 10.]);
            g.trail.push(point);
            g.check = [point[0], point[1], self.clock];
            return Ok(true);
        }
        Ok(false)
    }
    fn on_trail(
        &mut self,
        env: &dyn Environment,
        g: &Group,
        guide: &Person,
        back: f64,
        side: f64,
        hold: &mut Hold,
    ) -> Result<(), Error> {
        let mut x = guide.x;
        let mut y = guide.y;
        let mut left = back;
        let mut ux = 1.;
        let mut uy = 0.;
        for at in g.trail.iter().rev() {
            let dx = x - at[0];
            let dy = y - at[1];
            let d = distance(dx, dy);
            if d > 1e-3 {
                ux = dx / d;
                uy = dy / d;
            }
            if d >= left {
                x -= ux * left;
                y -= uy * left;
                break;
            }
            x = at[0];
            y = at[1];
            left -= d;
        }
        let on_road = self.road(env, x, y)? == Some(true);
        for k in [1., 0.5, 0.] {
            let px = x + uy * side * k;
            let py = y - ux * side * k;
            if k != 0.
                && (self.blocked(env, px, py)? || !on_road && self.road(env, px, py)? != Some(false))
            {
                continue;
            }
            hold.x = px;
            hold.y = py;
            hold.heading = uy.atan2(ux);
            break;
        }
        Ok(())
    }
    #[allow(
        clippy::too_many_arguments,
        reason = "Exact Source group policy over independently owned callbacks"
    )]
    fn step_group(
        &mut self,
        crowd: &mut Crowd,
        graph: &WalkGraph,
        env: &dyn Environment,
        g: &mut Group,
        at: [f64; 2],
        far: f64,
        random: &mut dyn FnMut() -> f64,
    ) -> Result<Option<EndReason>, Error> {
        let Some(guide) = g.guide.person(crowd) else {
            return Ok(Some(EndReason::GuideGone));
        };
        if !guide.kept {
            return Ok(Some(EndReason::GuideGone));
        }
        if distance(guide.x - at[0], guide.y - at[1]) > far {
            return Ok(Some(EndReason::Far));
        }
        g.members.retain(|m| {
            m.actor.person(crowd).is_some_and(|p| {
                p.state == State::Hold
                    && p.hold
                        .is_some_and(|h| h.key == m.hold.key && h.serial == m.hold.serial)
            })
        });
        if g.members.is_empty() {
            return Ok(Some(EndReason::NobodyLeft));
        }
        if g.phase == Phase::Talk {
            if guide.state != State::Hold
                || guide
                    .hold
                    .is_none_or(|h| h.key != g.hold.key || h.serial != g.hold.serial)
            {
                g.phase = Phase::Lost;
                return Ok(None);
            }
            if self.clock < g.until {
                return Ok(None);
            }
            if g.left == 0 {
                return Ok(Some(EndReason::Done));
            }
            if !self.onward(crowd, graph, env, g, random)? {
                return Ok(Some(EndReason::NowhereToGo));
            }
        }
        if g.phase == Phase::Lost {
            if self.actor(crowd, g.guide)?.state != State::Walk {
                return Ok(None);
            }
            if let Some(target) = g.target.clone() {
                if self.plan(crowd, graph, env, g, &target)? {
                    g.phase = Phase::Walk;
                } else {
                    return Ok(Some(EndReason::Lost));
                }
            } else {
                let i = g.guide.index(crowd).unwrap();
                crowd.people[i].data.state = State::Hold;
                crowd.people[i].data.hold = Some(g.hold);
                g.phase = Phase::Talk;
            }
            return Ok(None);
        }
        let guide = self.actor(crowd, g.guide)?;
        if guide.state != State::Walk {
            g.phase = Phase::Lost;
            return Ok(None);
        }
        if g.trail
            .last()
            .is_some_and(|p| distance(guide.x - p[0], guide.y - p[1]) > 0.4)
        {
            g.trail.push([guide.x, guide.y]);
            if g.trail.len() > 120 {
                g.trail.drain(..g.trail.len() - 100);
            }
        }
        let mut behind: f64 = 0.;
        for i in 0..g.members.len() {
            let mut m = g.members[i];
            self.on_trail(env, g, guide, m.back, m.side, &mut m.hold)?;
            let p = self.actor(crowd, m.actor)?;
            behind = behind.max(distance(p.x - m.hold.x, p.y - m.hold.y));
            g.members[i] = m;
        }
        let point = [guide.x, guide.y];
        let heading = guide.heading;
        let edge = guide.edge.clone();
        let station = guide.station;
        let forward = guide.forward;
        if distance(point[0] - g.check[0], point[1] - g.check[1]) > 5. {
            g.check = [point[0], point[1], self.clock];
        } else if self.clock - g.check[2] > source::STALL {
            return Ok(Some(EndReason::HeldUp));
        }
        let i = g.guide.index(crowd).unwrap();
        if behind > source::STRAGGLE {
            crowd.people[i].data.pause = crowd.people[i].data.pause.max(0.4);
        }
        for m in &g.members {
            crowd.move_hold(m.actor.id, m.hold)?;
        }
        let goal = g
            .target
            .clone()
            .ok_or(Error::Invalid("Source tour walking target"))?;
        let q = goal.edge.path().at(goal.station);
        let there = Arc::ptr_eq(&edge, &goal.edge)
            && g.route.as_ref().is_none_or(|r| r.remaining() == 0)
            && if forward {
                station >= goal.station - 0.3
            } else {
                station <= goal.station + 0.3
            };
        if there || distance(point[0] - q.x, point[1] - q.y) < 1.2 {
            g.at = g.next.ok_or(Error::Invalid("Source tour next sight"))?;
            g.visited[g.at] = true;
            g.left -= 1;
            g.phase = Phase::Talk;
            g.until = self.clock
                + source::TALK[0]
                + self.random(random)? * (source::TALK[1] - source::TALK[0]);
            g.hold.x = point[0];
            g.hold.y = point[1];
            g.route = None;
            let p = &mut crowd.people[i].data;
            p.state = State::Hold;
            p.hold = Some(g.hold);
            p.vx = 0.;
            p.vy = 0.;
            let mut cx = 0.;
            let mut cy = 0.;
            for m in &g.members {
                let p = self.actor(crowd, m.actor)?;
                cx += p.x;
                cy += p.y;
            }
            cx = cx / g.members.len() as f64 - point[0];
            cy = cy / g.members.len() as f64 - point[1];
            let toward = if distance(cx, cy) > 0.5 {
                cy.atan2(cx)
            } else {
                heading + std::f64::consts::PI
            };
            // Only the guide snapshot is cloned, under the same fixed per-step
            // data quote as Crowd's existing one-person update temporary.
            let _memory = graph
                .budget()
                .reserve_memory(std::mem::size_of::<Person>() + 64)?;
            let guide = crowd.people[i].data.clone();
            self.gather(crowd, env, g, toward, &guide, false, random)?;
            crowd.people[i].data.hold = Some(g.hold);
            for m in &g.members {
                crowd.move_hold(m.actor.id, m.hold)?;
            }
        } else if g.route.is_none() && !self.plan(crowd, graph, env, g, &goal)? {
            return Ok(Some(EndReason::Lost));
        }
        Ok(None)
    }
}
