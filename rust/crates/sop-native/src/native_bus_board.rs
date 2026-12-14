//! Source BusStops.due/at board. Route/actor identities remain the genuine
//! complete feed and Traffic owners; numeric retained rows do not clone labels.
use anyhow::{Context, Result, ensure};
use sop_core::{buses::Line, city_identity::CityActorId, traffic::Traffic};
use sop_world::timetables::buses::{StopLine, Stops};
use std::sync::Arc;
#[derive(Clone, Copy, Debug)]
pub struct Due {
    pub id: CityActorId,
    pub route: usize,
    pub eta: f64,
    pub here: bool,
    pub mine: bool,
    pub scheduled: Option<(usize, f64)>,
    pub late: Option<f64>,
    order: usize,
}
pub struct Board {
    pub selected: Option<usize>,
    pub due: Vec<Due>,
    pub ways: Vec<StopLine>,
    elapsed: f64,
    send_left: f64,
    spots: Vec<usize>,
}
impl Board {
    pub fn new() -> Self {
        Self {
            selected: None,
            due: Vec::with_capacity(1024),
            ways: Vec::with_capacity(8192),
            elapsed: 0.,
            send_left: 0.,
            spots: Vec::with_capacity(8192),
        }
    }
    /// Returns the actual Source send opportunity. Caller performs at most four
    /// ordinary selections from ways; pending input preparation retains that exact
    /// request without another selection or fabricated timetable/ETA.
    #[allow(
        clippy::too_many_arguments,
        reason = "Actual Source board frame and genuine stop/Traffic owners"
    )]
    pub fn update<'a>(
        &mut self,
        dt: f64,
        me: [f64; 2],
        eligible: bool,
        stops: &Stops,
        lines: &[Arc<Line>],
        traffic: &Traffic,
        route_of: &impl Fn(CityActorId) -> Option<usize>,
        now: f64,
        scheduled: &impl Fn(
            CityActorId,
        ) -> Option<(
            sop_world::timetables::buses::pilot::Schedule,
            &'a sop_world::timetables::buses::pilot::Trip,
        )>,
    ) -> Result<bool> {
        ensure!(
            dt.is_finite() && (0. ..=0.25).contains(&dt) && me.into_iter().all(f64::is_finite),
            "bus board actual frame"
        );
        self.elapsed += dt;
        if self.elapsed < 0.25 {
            return Ok(false);
        }
        let elapsed = self.elapsed;
        self.elapsed = 0.;
        self.ways.clear();
        self.selected = if eligible {
            stops.at(me[0], me[1], self.selected)
        } else {
            None
        };
        self.due.clear();
        let Some(selected) = self.selected else {
            return Ok(false);
        };
        let sign = stops
            .stops
            .get(selected)
            .context("actual selected bus sign")?;
        self.collect_due(selected, stops, lines, traffic, route_of, now, scheduled)?;
        self.send_left -= elapsed;
        if !self.due.iter().any(|d| d.mine) && self.send_left <= 0. {
            self.send_left = 3.;
            for c in &sign.lines {
                let line = lines.get(c.line).context("actual bus waiting line")?;
                if line
                    .stops
                    .get(c.halt)
                    .context("actual bus waiting stop")?
                    .along
                    > 270.
                {
                    ensure!(self.ways.len() < 8192, "bus waiting source ways");
                    self.ways.push(*c);
                }
            }
            return Ok(!self.ways.is_empty());
        }
        Ok(false)
    }

    #[allow(
        clippy::too_many_arguments,
        reason = "Source BusStops.due after selection, on existing catalogue and Traffic owners"
    )]
    pub fn collect_due<'a>(
        &mut self,
        selected: usize,
        stops: &Stops,
        lines: &[Arc<Line>],
        traffic: &Traffic,
        route_of: &impl Fn(CityActorId) -> Option<usize>,
        now: f64,
        scheduled: &impl Fn(
            CityActorId,
        ) -> Option<(
            sop_world::timetables::buses::pilot::Schedule,
            &'a sop_world::timetables::buses::pilot::Trip,
        )>,
    ) -> Result<()> {
        self.due.clear();
        let sign = stops.stops.get(selected).context("actual departure sign")?;
        self.spots.clear();
        stops.near(sign.x, sign.y, 150., |id, s| {
            if s.name == sign.name {
                self.spots.push(id);
            }
        });
        ensure!(self.spots.len() <= 8192, "bus same-name stop bound");
        for (order, a) in traffic.agents().iter().enumerate() {
            let Some(run) = a.bus().filter(|r| !r.lost) else {
                continue;
            };
            let route = route_of(a.vehicle().id()).context("actual bus line record absent")?;
            ensure!(
                lines.get(route).is_some_and(|l| Arc::ptr_eq(l, &run.line)),
                "same actual Source BusLine owner"
            );
            let schedule = scheduled(a.vehicle().id());
            let mut best = None;
            for id in &self.spots {
                let other = &stops.stops[*id];
                let mut consider = |halt: usize| -> Result<()> {
                    if halt < run.stop {
                        return Ok(());
                    }
                    let at = run
                        .line
                        .stops
                        .get(halt)
                        .context("actual source bus stop contributor")?
                        .along;
                    let here = run.dwell > 0. && run.stop == halt;
                    let eta = if here {
                        0.
                    } else {
                        (at - run.along).max(0.) / 6.5
                    };
                    if eta < 1200. && best.as_ref().is_none_or(|b: &Due| eta < b.eta) {
                        let time = schedule
                            .filter(|(s, _)| s.follow_clock)
                            .map(|(s, trip)| (s, &trip.calls[halt]));
                        best = Some(Due {
                            id: a.vehicle().id(),
                            route,
                            eta,
                            here,
                            mine: *id == selected,
                            scheduled: time.map(|(s, call)| (s.key.trip, s.start + call.departure)),
                            late: time
                                .map(|(s, call)| (now + eta - (s.start + call.arrival)).max(0.)),
                            order,
                        });
                    }
                    Ok(())
                };
                if schedule.is_some() {
                    // A pilot line is not a contributor to the base stop catalogue.
                    // Even after a clock seek it still calls at its own platforms.
                    for (i, call) in run.line.stops.iter().enumerate() {
                        if call.platform == other.platform {
                            consider(i)?;
                        }
                    }
                } else {
                    for call in other.lines.iter().filter(|c| c.line == route) {
                        consider(call.halt)?;
                    }
                }
            }
            if let Some(row) = best {
                ensure!(self.due.len() < 1024, "actual bus board actor bound");
                self.due.push(row);
            }
        }
        self.due
            .sort_unstable_by(|a, b| a.eta.total_cmp(&b.eta).then(a.order.cmp(&b.order)));
        Ok(())
    }
}
