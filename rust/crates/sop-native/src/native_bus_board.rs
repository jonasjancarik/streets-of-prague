//! Source BusStops.due/at board. Route/actor identities remain the genuine
//! complete feed and Traffic owners; numeric retained rows do not clone labels.
use anyhow::{Context, Result, ensure};
use sop_core::{buses::Line, city_identity::CityActorId, traffic::Traffic};
use sop_world::timetables::buses::{StopLine, Stops};
use std::sync::Arc;
use sop_core::trams::board::BoardClock;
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
/// main.ts send uses edgesNear at the proposed line position, even
/// when busAt later finds the first suitable street farther along.
#[cfg(not(target_arch = "wasm32"))]
pub(crate) fn waiting_roads(line: &Line, halt: usize, back: f64) -> (f64, [f64; 2], f64) {
    let along = (line.stops[halt].along - back).max(0.);
    let p = line.path.at(along);
    (along, [p.x, p.y], 60.)
}

pub struct Board {
    pub selected: Option<usize>,
    pub due: Vec<Due>,
    pub ways: Vec<StopLine>,
    clock: BoardClock,
    pub sampled: bool,
    keep: Option<usize>,
    send_left: f64,
    spots: Vec<usize>,
}
impl Board {
    pub fn new() -> Self {
        Self {
            selected: None,
            due: Vec::with_capacity(1024),
            ways: Vec::with_capacity(8192),
            clock: BoardClock::default(),
            sampled: false,
            keep: None,
            send_left: 0.,
            spots: Vec::with_capacity(8192),
        }
    }
    // Source main.ts lifeT reads busStop, not the HUD's currently visible
    // board. Tram priority suppresses BusStops.at without losing the sign.
    // The host withholds stops immediately in a car or aircraft.
    #[cfg(not(target_arch = "wasm32"))]
    pub(crate) fn pilot_platform<'a>(
        &self,
        stops: Option<&Stops>,
        lines: &'a [Arc<Line>],
    ) -> Option<&'a str> {
        let call = stops?.stops.get(self.keep?)?.lines.first()?;
        lines.get(call.line)?.stops.get(call.halt)?.platform.as_deref()
    }
    fn send_due(&mut self) -> bool {
        self.send_left -= BoardClock::PERIOD;
        if self.send_left > 0. || self.due.iter().any(|d| d.mine) {
            return false;
        }
        self.send_left = 3.;
        true
    }
    pub fn clear_arrival(&mut self) {
        self.sampled = false;
        self.selected = None;
        self.keep = None;
        self.due.clear();
        self.ways.clear();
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
        self.sampled = self.clock.sample(dt);
        if !self.sampled {
            return Ok(false);
        }
        self.ways.clear();
        // main.ts retains busStop while a tram platform or another mode
        // owns the board. Only a new BusStops.at lookup changes that sign.
        if eligible {
            self.keep = stops.at(me[0], me[1], self.keep);
        }
        self.selected = if eligible { self.keep } else { None };
        self.due.clear();
        let Some(selected) = self.selected else {
            return Ok(false);
        };
        let sign = stops
            .stops
            .get(selected)
            .context("actual selected bus sign")?;
        self.collect_due(selected, stops, lines, traffic, route_of, now, scheduled)?;
        if self.send_due() {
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

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn first_sample_and_retry_frames_match_stop_board_and_bus_stops() {
        for (dt, every) in [(1./60., 16), (1./30., 8), (0.1, 3), (0.25, 1)] {
            let mut board = Board::new();
            for frame in 0..=every * 24 {
                let sample = board.clock.sample(dt);
                assert_eq!(sample, frame % every == 0);
                if sample {
                    assert_eq!(board.send_due(), frame % (12 * every) == 0);
                }
            }
        }
    }

    #[test]
    fn only_a_bus_to_this_side_prevents_another_dispatch() {
        use sop_core::{city_identity::CityIds, network::DriveGraph};
        let graph = DriveGraph::default();
        let ids = CityIds::new(graph.budget(), 1).unwrap();
        let lease = ids.allocate().unwrap();
        let mut board = Board::new();
        board.due.push(Due { id: lease.id(), route: 0, eta: 25., here: false,
            mine: true, scheduled: None, late: None, order: 0 });
        assert!(!board.send_due());
        board.due[0].mine = false;
        assert!(board.send_due());
        assert!(!board.send_due());
        board.keep = Some(3);
        board.clear_arrival();
        assert_eq!(board.keep, None);
        assert!(board.due.is_empty());
    }
}
