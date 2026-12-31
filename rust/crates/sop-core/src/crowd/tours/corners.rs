use super::*;
pub(super) struct Corner {
    actor: Actor,
    revision: PoseRevision,
    edge: Arc<WalkEdge>,
    station: f64,
    point: [f64; 2],
    pub(super) floor: Option<Support>,
}
impl Tours {
    /// Source turn/place resets stuck; station advance stops already at .3s.
    /// Thus a >1.5s pastCorner uses the same edge/station. lane may switch side,
    /// so both starting sides and both possible lazy side-table outcomes use
    /// the actual producer. No real cache, room or six-measurement budget is
    /// changed by this preflight.
    pub(super) fn prepare_corners(
        &mut self,
        crowd: &mut Crowd,
        env: &dyn Environment,
        admit: &mut dyn FnMut(&Placement) -> Result<Option<Support>, Error>,
    ) -> Result<bool, Error> {
        let stamp = self.frame.unwrap().input.geometry;
        if self.corner_stamp != Some(stamp) {
            self.build_corners(crowd, env)?;
            self.corner_stamp = Some(stamp);
            self.corner_cursor = 0;
        }
        while let Some(Some(c)) = self.corners.get(self.corner_cursor) {
            let mut candidate = self.candidate(crowd, c.actor)?;
            if candidate.revision != c.revision {
                return Err(Error::Invalid(
                    "Source tour corner owner changed while held",
                ));
            }
            candidate.data.edge = c.edge.clone();
            candidate.data.station = c.station;
            candidate.data.x = c.point[0];
            candidate.data.y = c.point[1];
            candidate.requires_floor = true;
            let Some(floor) = admit(&candidate)? else {
                return Ok(false);
            };
            self.corners[self.corner_cursor].as_mut().unwrap().floor = Some(floor);
            self.corner_cursor += 1;
        }
        Ok(true)
    }
    fn build_corners(&mut self, crowd: &Crowd, env: &dyn Environment) -> Result<(), Error> {
        self.corners.fill_with(|| None);
        let mut len = 0;
        for i in 0..self.groups.len() {
            let g = &self.groups[i];
            let key = g.guide;
            let Some(p) = key.person(crowd) else {
                continue;
            };
            if p.state != State::Walk
                || g.route.is_none()
                || p.stuck + self.frame.unwrap().input.dt <= 1.5
            {
                continue;
            }
            let sides = [p.side, -p.side];
            let edge = p.edge.clone();
            let old = crowd.sides.get(&edge.serial().0);
            let may_refresh =
                old.is_none_or(|m| crowd.clock + self.frame.unwrap().input.dt - m.at >= 60.);
            let fresh = if may_refresh {
                let remaining = self.work_limit - self.frame.unwrap().work;
                let q = Queries::new(env, remaining);
                let measured = crowd.measure_sides(&q, &edge);
                self.frame.as_mut().unwrap().work += remaining - q.left.get();
                if let Some(e) = q.fault.get() {
                    return Err(e);
                }
                measured
            } else {
                None
            };
            let tables = [old, fresh.as_ref()];
            for table in &tables[..if may_refresh { 2 } else { 1 }] {
                for side in sides {
                    let mut candidate = self.candidate(crowd, key)?;
                    let station = candidate.data.station;
                    candidate.data.side = side;
                    candidate.data.stuck = 0.;
                    candidate.data.dodge = 0.;
                    candidate.data.dodge_to = 0.;
                    let remaining = self.work_limit - self.frame.unwrap().work;
                    let q = Queries::new(env, remaining);
                    let mut point = None;
                    for ahead in [1., 1.6, 2.2] {
                        candidate.data.station = clamp(
                            station
                                + if candidate.data.forward {
                                    ahead
                                } else {
                                    -ahead
                                },
                            0.,
                            candidate.data.edge.path().length(),
                        );
                        let mut room = Room::default();
                        let p = Crowd::spot_using(&q, &mut candidate.data, 0., |p, s| {
                            Crowd::lane_using(&mut room, p, s, *table)
                        });
                        if q.standing_room(&candidate.data, p.0, p.1) {
                            point = Some([p.0, p.1]);
                            break;
                        }
                    }
                    self.frame.as_mut().unwrap().work += remaining - q.left.get();
                    if let Some(e) = q.fault.get() {
                        return Err(e);
                    }
                    if let Some(point) = point {
                        candidate.data.x = point[0];
                        candidate.data.y = point[1];
                        candidate.requires_floor = true;
                        if len == self.corners.len() {
                            return Err(Error::Limit("Source tour corner tokens"));
                        }
                        self.corners[len] = Some(Corner {
                            actor: key,
                            revision: candidate.revision,
                            edge: candidate.data.edge.clone(),
                            station: candidate.data.station,
                            point,
                            floor: None,
                        });
                        len += 1;
                    }
                }
            }
        }
        Ok(())
    }
    pub(in crate::crowd) fn corner_floor(
        &self,
        id: CityActorId,
        revision: PoseRevision,
        p: &Person,
    ) -> Option<Support> {
        self.corners
            .iter()
            .flatten()
            .find(|c| {
                c.actor
                    == Actor {
                        id,
                        serial: p.serial,
                    }
                    && c.revision == revision
                    && Arc::ptr_eq(&c.edge, &p.edge)
                    && c.station == p.station
                    && c.point == [p.x, p.y]
            })
            .and_then(|c| c.floor.clone())
    }
}
