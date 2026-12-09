use super::*;
impl Tours {
    /// Validate every selected person and every real floor before publishing an
    /// initial group. A missing floor retains this exact operation/RNG cursor.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn finish_pending(
        &mut self,
        crowd: &mut Crowd,
        graph: &WalkGraph,
        env: &dyn Environment,
        random: &mut dyn FnMut() -> f64,
        offscreen: &mut dyn FnMut(f64, f64) -> bool,
        admit: &mut dyn FnMut(&Placement) -> Result<Option<Support>, Error>,
    ) -> Result<bool, Error> {
        let pending = self
            .pending
            .take()
            .ok_or(Error::Invalid("Source tour pending absent"))?;
        match pending {
            Pending::Start {
                group,
                people,
                _memory,
            } => {
                if people.iter().any(|p| {
                    p.actor
                        .index(crowd)
                        .is_none_or(|i| crowd.people[i].revision != p.revision)
                }) {
                    // Replacement/cancellation retires the selected operation;
                    // no old actor data or keys can be installed into its reuse.
                    return Ok(true);
                }
                let mut floors: [Support; 17] = std::array::from_fn(|_| Support::default());
                for (i, p) in people.iter().enumerate() {
                    let Some(floor) = admit(p)? else {
                        self.pending = Some(Pending::Start {
                            group,
                            people,
                            _memory,
                        });
                        return Ok(false);
                    };
                    floors[i] = floor;
                    let old = &crowd.people[p.actor.index(crowd).unwrap()];
                    if [old.data.x, old.data.y, old.data.heading]
                        != [p.data.x, p.data.y, p.data.heading]
                        && old.revision.0 == u64::MAX
                    {
                        return Err(Error::Limit("Source tour pose revision"));
                    }
                }
                for (p, floor) in people.into_iter().zip(floors) {
                    Self::commit(crowd, p, floor)?;
                }
                self.groups.push(*group);
                let published = self.groups.last_mut().unwrap();
                // Destination Group slots are already paid by Tours' capacity.
                // Release only the now-finished local/Box header overlap.
                published._memory.retain_bytes(
                    published.members.capacity() * std::mem::size_of::<Member>()
                        + published.trail.capacity() * std::mem::size_of::<[f64; 2]>()
                        + 128,
                )?;
                self.started = self
                    .started
                    .checked_add(1)
                    .ok_or(Error::Limit("Source tour starts"))?;
                Ok(true)
            }
            Pending::Release {
                group,
                mut member,
                reason,
                mut person,
            } => loop {
                if let Some(p) = person.take() {
                    if let Some(i) = p
                        .actor
                        .index(crowd)
                        .filter(|&i| crowd.people[i].revision == p.revision)
                    {
                        let Some(floor) = admit(&p)? else {
                            self.pending = Some(Pending::Release {
                                group,
                                member,
                                reason,
                                person: Some(p),
                            });
                            return Ok(false);
                        };
                        let _ = i;
                        Self::commit(crowd, p, floor)?;
                    }
                    member += 1;
                }
                let g = &self.groups[group];
                if member > g.members.len() {
                    self.groups.remove(group);
                    self.ended[reason.index()] = self.ended[reason.index()]
                        .checked_add(1)
                        .ok_or(Error::Limit("Source tour ends"))?;
                    self.frame.as_mut().unwrap().group -= 1;
                    return Ok(true);
                }
                let guide = member == g.members.len();
                let (actor, hold) = if guide {
                    (g.guide, g.hold)
                } else {
                    let m = g.members[member];
                    (m.actor, m.hold)
                };
                let Some(current) = actor.person(crowd) else {
                    member += 1;
                    continue;
                };
                // Source reuse clears group/kept while preserving its visible
                // identity/serial. An old tour must not restore the new role's
                // speed or release an unrelated person's new Hold.
                if guide && !current.kept {
                    member += 1;
                    continue;
                }
                let releases = current.state == State::Hold
                    && current
                        .hold
                        .is_some_and(|h| h.key == hold.key && h.serial == hold.serial);
                if !releases && !guide {
                    member += 1;
                    continue;
                }
                let old_speed = g.speed;
                let mut p = self.candidate(crowd, actor)?;
                if guide {
                    p.data.kept = false;
                    p.data.speed = old_speed;
                }
                if releases {
                    let point = [p.data.x, p.data.y];
                    let target = self.nearest(crowd, env, point[0], point[1])?;
                    p.data.hold = None;
                    if let Some(target) = target {
                        if offscreen(point[0], point[1]) {
                            p.data.state = State::Walk;
                            p.data.edge = target.edge;
                            p.data.station = target.station;
                            let remaining = self.work_limit - self.frame.unwrap().work;
                            let q = Queries::new(env, remaining);
                            crowd.place(graph, &q, &mut p.data, random);
                            self.frame.as_mut().unwrap().work += remaining - q.left.get();
                            if let Some(error) = q.fault.get() {
                                return Err(error);
                            }
                            p.requires_floor = true;
                        } else {
                            p.data.target = Some(target);
                            p.data.state = State::Rejoin;
                            p.data.time = 0.;
                        }
                    } else {
                        p.data.state = State::Walk;
                    }
                }
                person = Some(p);
            },
        }
    }
    /// Reset is a Source owner drop, not key reuse: keys are issued by Crowd,
    /// whose generation survives this coordinator and all subsequent resets.
    pub fn cancel_pending(&mut self, crowd: &Crowd) -> Result<(), Error> {
        if self.scope != crowd.hold_scope {
            return Err(Error::Invalid("foreign Source Tours cancellation owner"));
        }
        self.pending = None;
        self.frame = None;
        self.corners.fill_with(|| None);
        self.corner_stamp = None;
        self.corner_cursor = 0;
        // A release can have committed a prefix before its next real floor
        // holds. Those people stay released; remove their old membership now.
        // No person/guide, pose, clock, random draw or issued key is rewritten.
        for g in &mut self.groups {
            g.members.retain(|m| {
                m.actor.person(crowd).is_some_and(|p| {
                    p.state == State::Hold
                        && p.hold
                            .is_some_and(|h| h.key == m.hold.key && h.serial == m.hold.serial)
                })
            });
        }
        Ok(())
    }
    pub fn pending_points(&self, visit: &mut dyn FnMut(CityActorId, [f64; 2])) {
        match &self.pending {
            Some(Pending::Start { people, .. }) => {
                for p in people {
                    if p.requires_floor {
                        visit(p.actor.id, [p.data.x, p.data.y]);
                    }
                }
            }
            Some(Pending::Release {
                person: Some(p), ..
            }) if p.requires_floor => visit(p.actor.id, [p.data.x, p.data.y]),
            _ => {}
        }
    }
}
