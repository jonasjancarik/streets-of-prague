//! One advertised working in the normal line 9 population. The frequency table
//! has no GTFS trip IDs. The departure and first platform identify a *game*
//! working. The actual tram ID is assigned once, before the fleet is published.
use super::{
    manual::{Drive, Duty, Timing, TrackNet},
    *,
};
use serde::Serialize;

#[cfg(test)]
mod tests;

pub const COUNT: usize = 38;
/// Leave the driver time to exchange passengers and check the platform.
const PREPARATION: f64 = 30.;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Direction {
    ToSpojovaci,
    ToRepy,
}

impl Direction {
    pub fn first(self) -> usize {
        match self {
            Self::ToSpojovaci => 0,
            Self::ToRepy => COUNT,
        }
    }
    pub fn last(self) -> usize {
        self.first() + COUNT - 1
    }
    pub fn origin(self) -> &'static str {
        match self {
            Self::ToSpojovaci => "Sídliště Řepy",
            Self::ToRepy => "Spojovací",
        }
    }
    pub fn destination(self) -> &'static str {
        self.reverse().origin()
    }
    pub fn reverse(self) -> Self {
        match self {
            Self::ToSpojovaci => Self::ToRepy,
            Self::ToRepy => Self::ToSpojovaci,
        }
    }
    pub fn platforms(self) -> (&'static str, &'static str) {
        match self {
            Self::ToSpojovaci => ("C", "B"),
            Self::ToRepy => ("A", "L"),
        }
    }
    // Timing checks the ordered names. Nákladové nádraží Žižkov has
    // two consecutive calls with the same name on each working.
    fn key_platforms(self) -> [(usize, &'static str); 4] {
        let (start, end) = self.platforms();
        let (index, a, b) = match self {
            Self::ToSpojovaci => (29, "D", "B"),
            Self::ToRepy => (7, "A", "C"),
        };
        let pair = self.first() + index;
        [
            (self.first(), start),
            (pair, a),
            (pair + 1, b),
            (self.last(), end),
        ]
    }
    fn platforms_match(self, line: &Line) -> bool {
        self.key_platforms()
            .into_iter()
            .all(|(i, label)| line.halts.get(i).and_then(|h| h.platform.as_deref()) == Some(label))
    }
    pub fn minutes(self) -> u16 {
        Timing::duration(self.first())
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize)]
pub struct Departure {
    pub direction: Direction,
    pub minute: u16,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Unavailable {
    Diagram,
    NoService,
}

/// Selected calls on the menu's printed timetable. Letters are shown
/// for platforms the dispatcher checks before offering the working.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Preview {
    pub number: u8,
    pub name: &'static str,
    pub platform: Option<&'static str>,
    pub minute: u16,
}

impl Departure {
    pub fn preview(self) -> [Preview; 11] {
        let stops = [0, 6, 11, 14, 17, 19, 22, 24, 29, 30, 37];
        let dir = self.direction;
        std::array::from_fn(|i| {
            let at = match dir {
                Direction::ToSpojovaci => stops[i],
                Direction::ToRepy => COUNT - 1 - stops[stops.len() - 1 - i],
            };
            let index = dir.first() + at;
            let (name, offset) = Timing::timetable_row(index);
            let platform = dir
                .key_platforms()
                .into_iter()
                .find(|&(key, _)| key == index)
                .map(|(_, letter)| letter);
            Preview {
                name,
                platform,
                number: (at + 1) as u8,
                minute: (self.minute % 1440 + u16::from(offset)) % 1440,
            }
        })
    }

    pub fn clock_start(self) -> f64 {
        (f64::from(self.minute) * 60. - PREPARATION).rem_euclid(86400.)
    }
    /// Validate the complete diagram before releasing the start screen.
    /// Two raw routes can share a public number. Never guess which is meant.
    fn route(self, lines: &[Arc<Line>], clock: &Clock) -> Result<usize, Unavailable> {
        let dir = self.direction;
        let mut matches = lines.iter().enumerate().filter(|(_, l)| {
            l.reference == "9"
                && Timing::for_relief(&l.halts, dir.first(), clock.t, PREPARATION, 0.).is_some()
                && dir.platforms_match(l)
        });
        let (i, line) = matches.next().ok_or(Unavailable::Diagram)?;
        if matches.next().is_some() {
            return Err(Unavailable::Diagram);
        }
        let mut departure = *clock;
        departure.set_time(f64::from(self.minute) * 60.);
        if self.minute >= 1440
            || !line.target(clock).is_ok_and(|n| n > 0)
            || !line.target(&departure).is_ok_and(|n| n > 0)
        {
            return Err(Unavailable::NoService);
        }
        Ok(i)
    }
    pub fn origin(self, lines: &[Arc<Line>], clock: &Clock) -> Result<Point, Unavailable> {
        let line = &lines[self.route(lines, clock)?];
        let p = line.at(line.halts[self.direction.first()].station);
        Ok([p.x, p.y])
    }
}

/// A single bounded history per service pool, never one per AI actor.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize)]
pub struct Call {
    pub halt: u8,
    pub minute: u16,
    pub arrival_s: Option<i32>,
    pub departure_s: Option<i32>,
    /// Verified delay still outstanding on this leg. The arrival and
    /// departure fields always contain the original timetable deltas.
    pub excused_s: u16,
    pub served: bool,
    pub missed: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Phase {
    Boarding,
    Driving,
    Terminus,
    Ready,
    Overrun,
    Complete,
    WithErrors,
    Early,
}
impl Phase {
    pub fn finished(self) -> bool {
        matches!(self, Self::Complete | Self::WithErrors | Self::Early)
    }
}

/// Sampled on simulation steps, then frozen before the AI recovers the car.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize)]
pub struct Meters {
    pub elapsed_s: f64,
    pub distance_m: f64,
    pub drawn_kwh: f64,
    pub returned_kwh: f64,
    pub boarded: u16,
    pub peak: u8,
    pub aboard: u8,
}

impl Meters {
    pub(super) fn step(&mut self, car: &t15::Controller, dt: f64, speed: f64) {
        self.elapsed_s += dt;
        // The dashboard trip counter can be reset from the desk.
        self.distance_m += speed * dt;
        self.drawn_kwh = car.panel.electrical.drawn_kwh;
        self.returned_kwh = car.panel.electrical.returned_kwh;
        (self.boarded, self.peak, self.aboard) = car.load.totals();
    }
}

/// Dispatch confirms only time spent stationary behind a verified
/// obstruction. Reporting and a completed tow are separate events.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize)]
pub struct Assistance {
    pub reports: u16,
    pub tows: u16,
    pub waiting_s: u32,
    #[serde(skip)]
    pending: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Intervention {
    Report { waited_s: u16 },
    Resolved { further_s: u16, towed: bool },
}

#[derive(Debug, Serialize)]
pub struct Trip {
    pub tram: TramId,
    pub line: usize,
    pub departure: Departure,
    pub first: usize,
    pub last: usize,
    pub halt: usize,
    pub phase: Phase,
    pub served: u32,
    pub missed: u32,
    pub overspeed_s: f64,
    pub incidents: u32,
    pub assistance: Assistance,
    pub meters: Meters,
    pub last_delta_s: Option<i32>,
    #[serde(serialize_with = "serialize_calls")]
    pub calls: [Call; COUNT],
}

fn serialize_calls<S: serde::Serializer>(calls: &[Call; COUNT], s: S) -> Result<S::Ok, S::Error> {
    calls.as_slice().serialize(s)
}

impl Trip {
    fn new(departure: Departure, tram: TramId, line: usize, mut t: Timing) -> Self {
        let first = departure.direction.first();
        let calls = std::array::from_fn(|_| {
            let call = Call {
                halt: t.call,
                minute: t.departure_minute,
                ..Call::default()
            };
            t.leave();
            call
        });
        Self {
            tram,
            line,
            departure,
            first,
            last: departure.direction.last(),
            halt: first,
            phase: Phase::Boarding,
            served: 0,
            missed: 0,
            overspeed_s: 0.,
            incidents: 0,
            assistance: Assistance::default(),
            meters: Meters::default(),
            last_delta_s: None,
            calls,
        }
    }
    pub fn position(&self) -> usize {
        self.halt - self.first + 1
    }
    pub fn delta(&self, clock: f64) -> i32 {
        Timing::delta_s(self.calls[self.halt - self.first].minute, clock)
    }
    /// Departure at each intermediate platform and arrival at the terminus.
    pub fn service_delta(&self, c: &Call) -> Option<i32> {
        if !c.served {
            None
        } else if usize::from(c.halt) == self.last {
            c.arrival_s
        } else {
            c.departure_s
        }
    }
    /// Keep early departures and unexcused late seconds in the score.
    pub fn scored_delta(&self, c: &Call) -> Option<i32> {
        self.service_delta(c).map(|d| d - d.max(0).min(i32::from(c.excused_s)))
    }
    /// Game scoring tolerance, in seconds against the booked minute.
    pub fn on_time(seconds: i32) -> bool {
        (-30..=60).contains(&seconds)
    }
    pub fn punctuality(&self) -> (usize, usize) {
        let mut on_time = 0;
        let mut measured = 0;
        for c in &self.calls {
            if let Some(delta) = self.scored_delta(c) {
                measured += 1;
                if Self::on_time(delta) {
                    on_time += 1;
                }
            }
        }
        (on_time, measured)
    }
    pub fn active_for(&self, tram: TramId) -> bool {
        self.tram == tram && !self.phase.finished() && self.phase != Phase::Overrun
    }
    pub(super) fn observe(&mut self, run: &Duty, clock: f64, stopped: bool, closed: bool) {
        if self.phase.finished() {
            return;
        }
        let c = &mut self.calls[self.halt - self.first];
        if stopped && c.arrival_s.is_none() {
            c.arrival_s = Some(Timing::delta_s(c.minute, clock));
        }
        if run.exchanged && !c.served {
            c.served = true;
            self.served += 1;
        }
        self.overspeed_s = run.overspeed_s;
        if self.halt == self.last {
            self.phase = if c.served && stopped && closed {
                Phase::Ready
            } else {
                Phase::Terminus
            };
        } else if !stopped || self.halt != self.first {
            self.phase = Phase::Driving;
        }
    }
    pub(super) fn leave(&mut self, delta: Option<i32>) {
        if self.phase.finished() {
            return;
        }
        let c = &mut self.calls[self.halt - self.first];
        if !c.served {
            c.missed = true;
            self.missed += 1;
        }
        if self.halt == self.last {
            // An unserved terminal overrun ends the assessment at this edge.
            // The public service may continue to the loop after handover.
            self.phase = Phase::Overrun;
            return;
        }
        if c.served {
            c.departure_s = delta;
            self.last_delta_s = delta;
        }
        // Once the timetable catches up, later delays belong to the
        // driver again. An early departure never earns a credit.
        let carried = c.departure_s.unwrap_or(0).clamp(0, i32::from(c.excused_s)) as u16;
        self.assistance.pending = false;
        self.halt += 1;
        self.calls[self.halt - self.first].excused_s = carried;
        self.phase = if self.halt == self.last {
            Phase::Terminus
        } else {
            Phase::Driving
        };
    }
    fn finish(&mut self, proper: bool) {
        if self.phase.finished() {
            return;
        }
        self.phase = if !proper || self.phase != Phase::Ready {
            Phase::Early
        } else if self.missed != 0 || self.incidents != 0 || self.overspeed_s > 0. {
            Phase::WithErrors
        } else {
            Phase::Complete
        };
        if self.phase != Phase::Early {
            self.last_delta_s = self.calls[COUNT - 1].arrival_s;
        }
    }
}

impl Service {
    pub fn trip(&self) -> Option<&Trip> {
        self.trip.as_ref()
    }

    /// Phase the existing frequency slots around the advertised departure at
    /// cold construction. This is never legal on a live or restored fleet.
    /// No extra car, extra RNG draws or doubled frequency for the chosen line.
    pub fn dispatch_line9(
        &mut self,
        departure: Departure,
        ride: &mut Ride,
        net: &TrackNet,
        budget: &GraphBudget,
    ) -> Result<(), NetworkError> {
        let clock = Clock {
            t: self.schedule.clock_t,
            linked_time: false,
        };
        let route = departure
            .route(&self.lines, &clock)
            .map_err(|_| NetworkError::Invalid("line 9 working not in timetable"))?;
        if self.trip.is_some()
            || ride.vehicle.is_some()
            || (clock.t.rem_euclid(86400.) - departure.clock_start()).abs() > 0.001
            || self.actors.iter().any(|v| {
                v.cell_nodes != [usize::MAX; 3]
                    || v.pictured
                    || v.rider
                    || v.manual.is_some()
                    || v.for_player
                    || v.held > 0.
                    || v.speed != 0.
                    || v.dwell != 0.
            })
        {
            return Err(NetworkError::Invalid(
                "line 9 requires an unpublished fleet",
            ));
        }
        let line = &self.lines[route];
        let first = departure.direction.first();
        let station = line.wrap(line.halts[first].station - HALF);
        let n = self.actors.iter().filter(|v| v.line == route).count();
        if n == 0 || n != line.target(&clock)? {
            return Err(NetworkError::Invalid("no line 9 slot"));
        }
        let (drive, _) = Drive::lay(line, station, net, budget)?;
        let mut slot = None;
        for (i, v) in self
            .actors
            .iter_mut()
            .filter(|v| v.line == route)
            .enumerate()
        {
            v.station = line.wrap(station + i as f64 * line.length / n as f64);
            next_halt_on(line, v);
            place_on(line, v);
            if i == 0 {
                // Specify the stock on the depot card, before bodies, livery,
                // seats or any external identity have been published.
                v.kind = Kind::T15;
                v.halt = first;
                v.dwell = PREPARATION;
                v.pending = 0.;
                slot = Some(v.id);
            }
        }
        let id = slot.ok_or(NetworkError::Invalid("no line 9 car"))?;
        if !self.actor(id).is_some_and(|v| {
            self.offers_duty(v) && v.halt == first && line.stop_gap(v).abs() <= 0.01
        }) {
            return Err(NetworkError::Invalid("line 9 departure platform"));
        }
        // The rostered driver takes the actual seat at publication. A normal
        // passenger boarding on the street still requires a pictured body.
        ride.take_seat(self, id)?;
        self.start_duty(id, drive)?;
        let controller = self
            .actor_mut(id)
            .and_then(|v| v.manual.as_mut()?.t15.as_mut())
            .ok_or(NetworkError::Invalid("line 9 controller"))?;
        controller.load = t15::Load::empty();
        let run = self
            .actor(id)
            .and_then(|v| v.manual.as_ref())
            .and_then(|d| d.duty.as_ref())
            .ok_or(NetworkError::Invalid("line 9 driver"))?;
        let timing = run
            .timing
            .filter(|t| t.departure_minute == departure.minute && usize::from(t.call) == first)
            .ok_or(NetworkError::Invalid("line 9 departure diagram"))?;
        let mut trip = Trip::new(departure, id, route, timing);
        trip.observe(run, clock.t, true, true);
        self.trip = Some(trip);
        Ok(())
    }

    /// Called only by the dispatcher for a continuous, measured wait.
    /// Waits in the ordinary queue never reach the score sheet.
    pub fn line9_intervention(&mut self, id: TramId, halt: usize, event: Intervention) {
        let Some(t) = self.trip.as_mut().filter(|t| {
            t.active_for(id) && t.halt == halt && matches!(t.phase, Phase::Driving | Phase::Terminus)
        }) else { return };
        let c = &mut t.calls[halt - t.first];
        if c.arrival_s.is_some() {
            return;
        }
        let a = &mut t.assistance;
        let wait = match event {
            Intervention::Report { waited_s } if !a.pending && t.incidents == 0 => {
                a.pending = true;
                a.reports = a.reports.saturating_add(1);
                waited_s
            }
            Intervention::Resolved { further_s, towed } if a.pending => {
                a.pending = false;
                if towed {
                    a.tows = a.tows.saturating_add(1);
                }
                further_s
            }
            _ => return,
        };
        c.excused_s = c.excused_s.saturating_add(wait);
        a.waiting_s = a.waiting_s.saturating_add(u32::from(wait));
    }

    pub fn line9_incident(&mut self, id: TramId) {
        if let Some(t) = self.trip.as_mut().filter(|t| t.active_for(id)) {
            t.incidents = t.incidents.saturating_add(1);
        }
    }

    pub(super) fn finish_line9(&mut self, id: TramId, proper: bool) {
        let Some(t) = self
            .trip
            .as_mut()
            .filter(|t| t.tram == id && !t.phase.finished())
        else {
            return;
        };
        if let Some(v) = self.actors.iter().find(|v| v.id == id)
            && let Some(d) = v.manual.as_ref()
            && let Some(run) = &d.duty
            && t.active_for(id)
            && t.halt == v.halt
        {
            if let Some(car) = &d.t15 {
                t.meters.step(car, 0., 0.);
            }
            t.observe(
                run,
                self.schedule.clock_t,
                v.speed == 0. && self.lines[v.line].stop_gap(v).abs() <= 9.,
                !d.locked && !d.doors,
            );
        }
        t.finish(proper);
    }
}
