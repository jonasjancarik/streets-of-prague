//! Source metro.ts/underground.ts tracked-trip arithmetic. A virtual train is not
//! a Car, actor lease, boarding controller or independent street clock.
use crate::{
    clock::Clock,
    network::{GraphBudget, GraphMemory, NetworkError},
    timetables::HourlySchedule,
};
use std::{mem::size_of, sync::Arc};
pub type Error = NetworkError;
pub const MAX_LINES: usize = 32;
pub const MAX_STOPS: usize = 512;
pub const MAX_POINTS: usize = 16_384;
pub const MAX_STEPS: usize = 128;
pub const DEPTH: f64 = 18.;
pub const HOLE: f64 = 62.;
pub const TRAIN: usize = 5;
pub const CAR: f64 = 19.3;
pub const TUBE: f64 = 6.5;
#[derive(Clone, Copy, Debug, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Key {
    Up,
    Down,
    Left,
    Right,
    Confirm,
    Back,
    Ticket1,
    Ticket2,
    Ticket3,
    Ticket4,
    Without,
}
#[derive(Clone, Copy, Debug)]
pub struct Point {
    pub x: f64,
    pub y: f64,
    pub angle: f64,
}
#[derive(Debug)]
pub struct Track {
    points: Vec<[f64; 2]>,
    at: Vec<f64>,
    length: f64,
}
impl Track {
    pub fn new(points: Vec<[f64; 2]>) -> Result<Self, Error> {
        if points.len() < 2
            || points.len() > MAX_POINTS
            || points.capacity() > MAX_POINTS
            || points
                .iter()
                .flatten()
                .any(|v| !v.is_finite() || v.abs() > 1e7)
        {
            return Err(Error::Invalid("Metro track points"));
        }
        let mut at = Vec::new();
        at.try_reserve_exact(points.len())
            .map_err(|_| Error::Limit("Metro track stations"))?;
        at.push(0.);
        for p in points.windows(2) {
            at.push(at.last().unwrap() + (p[1][0] - p[0][0]).hypot(p[1][1] - p[0][1]));
        }
        let length = *at.last().unwrap();
        if !length.is_finite() || length <= 0. {
            return Err(Error::Invalid("Metro track length"));
        }
        Ok(Self { points, at, length })
    }
    pub fn points(&self) -> &[[f64; 2]] {
        &self.points
    }
    pub fn stations(&self) -> &[f64] {
        &self.at
    }
    pub fn length(&self) -> f64 {
        self.length
    }
    /// Source carries straight past either endpoint (including approaching train).
    pub fn point(&self, d: f64, side: f64) -> Result<Point, Error> {
        if ![d, side]
            .into_iter()
            .all(|n| n.is_finite() && n.abs() <= 1e7)
        {
            return Err(Error::Invalid("Metro track query"));
        }
        let mut lo = 0;
        let mut hi = self.points.len() - 2;
        while lo < hi {
            let mid = (lo + hi).div_ceil(2);
            if self.at[mid] <= d {
                lo = mid
            } else {
                hi = mid - 1
            }
        }
        let [x0, y0] = self.points[lo];
        let [x1, y1] = self.points[lo + 1];
        let len = self.at[lo + 1] - self.at[lo];
        let len = if len == 0. { 1. } else { len };
        let f = (d - self.at[lo]) / len;
        let angle = (y1 - y0).atan2(x1 - x0);
        Ok(Point {
            x: x0 + (x1 - x0) * f - angle.sin() * side,
            y: y0 + (y1 - y0) * f + angle.cos() * side,
            angle,
        })
    }
    fn bytes(&self) -> usize {
        self.points.capacity() * size_of::<[f64; 2]>() + self.at.capacity() * size_of::<f64>()
    }
}
#[derive(Debug)]
pub struct Stop {
    pub name: String,
    pub at: [f64; 2],
    pub time: f64,
    pub distance: f64,
}
#[derive(Debug)]
pub struct Rail {
    pub tunnels: Vec<[f64; 2]>,
    pub refs: Vec<String>,
    pub towards: [String; 2],
}
#[derive(Debug)]
pub struct Line {
    pub rail: Option<Rail>,
    pub reference: String,
    pub colour: u32,
    pub stops: Vec<Stop>,
    pub track: Track,
    pub schedule: HourlySchedule,
}
#[derive(Clone, Copy, Debug)]
pub struct Route {
    pub line: usize,
    pub stop: usize,
}
#[derive(Debug)]
pub struct Station {
    pub name: String,
    pub routes: Vec<Route>,
    pub walks: Vec<(usize, f64)>,
}
pub struct Tab {
    pub line: Option<usize>,
    pub stations: Vec<usize>,
}
pub struct Network {
    // A closed journey returns its line samples to this map alone. The
    // graph memory credit moves with the samples, including while idle.
    rail_profiles: std::sync::Mutex<Option<crate::rail_ride::Ride>>,
    tabs: Vec<Tab>,
    lines: Vec<Line>,
    stations: Vec<Station>,
    budget: GraphBudget,
    bytes: usize,
    _memory: GraphMemory,
}
#[derive(Clone, Copy, Debug, serde::Serialize)]
pub struct Leg {
    pub line: usize,
    pub from: usize,
    pub to: usize,
    pub walk: f64,
    pub then: f64,
}
pub struct Plan {
    legs: [Option<Leg>; MAX_STEPS],
}
impl Plan {
    pub fn legs(&self) -> impl Iterator<Item = Leg> + '_ {
        self.legs.iter().flatten().copied()
    }
}
impl Network {
    /// Cold caller reserves its encoded/typed staging before constructing Lines.
    /// This takes ownership and charges actual retained capacities before publish.
    pub fn prepare(budget: &GraphBudget, lines: Vec<Line>) -> Result<Self, Error> {
        Self::with_transfers(budget, lines, &[])
    }
    pub fn with_transfers(budget: &GraphBudget, lines: Vec<Line>, transfers: &[(&str, &str, f64)]) -> Result<Self, Error> {
        if transfers.len() > MAX_STOPS { return Err(Error::Limit("rail interchanges")); }
        if lines.is_empty() || lines.len() > MAX_LINES || lines.capacity() > MAX_LINES {
            return Err(Error::Limit("Metro lines"));
        }
        let mut count = 0usize;
        let mut points = 0usize;
        for l in &lines {
            count = count
                .checked_add(l.stops.len())
                .ok_or(Error::Limit("Metro stops"))?;
            points += l.track.points.len();
            if let Some(rail) = &l.rail
                && (rail.tunnels.len() > crate::rail_ride::TUNNELS || rail.tunnels.capacity() > MAX_STOPS || rail.refs.capacity() > MAX_LINES
                    || rail.towards.iter().chain(&rail.refs).any(|s| s.capacity() > 256 || s.chars().any(char::is_control))
                    || rail.tunnels.iter().any(|&[a,b]| !a.is_finite() || !b.is_finite() || b < a)) {
                return Err(Error::Invalid("rail service profile"));
            }
            if count > MAX_STOPS
                || points > MAX_POINTS
                || l.stops.is_empty()
                || l.stops.capacity() > MAX_STOPS
                || l.reference.capacity() > 256
                || l.reference.len() > 64
                || l.colour > 0xffffff
            {
                return Err(Error::Limit("Metro network profile"));
            }
            for s in &l.stops {
                if s.name.is_empty()
                    || s.name.len() > 256
                    || s.name.capacity() > 256
                    || s.name.chars().any(char::is_control)
                    || ![s.at[0], s.at[1], s.time, s.distance]
                        .into_iter()
                        .all(|n| n.is_finite() && n.abs() <= 1e7)
                    || s.time < 0.
                    || s.distance < 0.
                {
                    return Err(Error::Invalid("Metro stop profile"));
                }
            }
        }
        // Upper bound canonical name/route staging BEFORE allocation. Same budget;
        // the retained receipt below replaces it only after exact sizing succeeds.
        let staging = budget.reserve_memory(
            count * (size_of::<Station>() + 256 + size_of::<Route>() * MAX_LINES),
        )?;
        let mut stations: Vec<Station> = Vec::new();
        stations
            .try_reserve_exact(count)
            .map_err(|_| Error::Limit("Metro station allocation"))?;
        for (line, l) in lines.iter().enumerate() {
            for (stop, s) in l.stops.iter().enumerate() {
                let i = if let Some(i) = stations.iter().position(|v| v.name == s.name) {
                    i
                } else {
                    stations.push(Station {
                        name: s.name.clone(),
                        routes: Vec::new(),
                        walks: Vec::new(),
                    });
                    stations.len() - 1
                };
                stations[i]
                    .routes
                    .try_reserve_exact(1)
                    .map_err(|_| Error::Limit("Metro route allocation"))?;
                stations[i].routes.push(Route { line, stop });
            }
        }
        for &(train, metro, seconds) in transfers {
            if !seconds.is_finite() || seconds <= 0. || seconds > 86400. { return Err(Error::Invalid("rail walk")); }
            let find = |name| stations.iter().position(|v| v.name == name);
            if let (Some(a), Some(b)) = (find(train), find(metro)) {
                for (i,j) in [(a,b),(b,a)] {
                    stations[i].walks.try_reserve_exact(1).map_err(|_|Error::Limit("rail walk"))?;
                    stations[i].walks.push((j,seconds));
                }
            }
        }
        let mut tabs = Vec::with_capacity(lines.len());
        let mut train = Vec::new();
        for (i, l) in lines.iter().enumerate() {
            if l.rail.is_none() {
                let mut ids = Vec::with_capacity(l.stops.len());
                for stop in &l.stops {
                    ids.push(stations.iter().position(|s| s.name == stop.name).ok_or(Error::Invalid("Metro tab"))?);
                }
                tabs.push(Tab {line: Some(i), stations: ids});
            }
        }
        for (i,s) in stations.iter().enumerate() {
            if lines[s.routes[0].line].rail.is_some() { train.push(i); }
        }
        if !train.is_empty() {
            // Primary Czech order for the surveyed inner-ring station names.
            train.sort_by_cached_key(|&id| {
                let name = &stations[id].name;
                name.strip_prefix("Praha-").or_else(|| name.strip_prefix("Praha ")).unwrap_or(name)
                    .to_lowercase().replace('ý',"y").replace('á',"a").replace('í',"i").replace('ě',"e")
            });
            tabs.push(Tab { line: None, stations: train });
        }
        let bytes = size_of::<Self>()
            + tabs.capacity() * size_of::<Tab>()
            + tabs.iter().map(|t| t.stations.capacity() * size_of::<usize>()).sum::<usize>()
            + 2 * size_of::<usize>()
            + lines.capacity() * size_of::<Line>()
            + lines
                .iter()
                .map(|l| {
                    l.reference.capacity()
                        + l.rail.as_ref().map_or(0, |rail| rail.tunnels.capacity() * size_of::<[f64;2]>()
                            + rail.refs.capacity() * size_of::<String>()
                            + rail.refs.iter().chain(&rail.towards).map(String::capacity).sum::<usize>())
                        + l.track.bytes()
                        + l.stops.capacity() * size_of::<Stop>()
                        + l.stops.iter().map(|s| s.name.capacity()).sum::<usize>()
                })
                .sum::<usize>()
            + stations.capacity() * size_of::<Station>()
            + stations
                .iter()
                .map(|s| s.name.capacity() + s.walks.capacity() * size_of::<(usize, f64)>() + s.routes.capacity() * size_of::<Route>())
                .sum::<usize>();
        let memory = budget.reserve_memory(bytes)?;
        drop(staging);
        Ok(Self {
            rail_profiles: Default::default(),
            tabs,
            lines,
            stations,
            budget: budget.clone(),
            bytes,
            _memory: memory,
        })
    }
    pub fn tabs(&self) -> &[Tab] { &self.tabs }
    pub fn tab_label(&self, index: usize, cs: bool) -> &str {
        match self.tabs[index].line {
            Some(line) => &self.lines[line].reference,
            None if cs => "Vlaky",
            None => "Trains",
        }
    }
    pub fn train_note(&self, id: usize) -> String {
        let station = &self.stations[id];
        let mut refs = Vec::new();
        for route in &station.routes {
            if let Some(rail) = &self.lines[route.line].rail {
                for r in &rail.refs {
                    if !refs.contains(&r.as_str()) { refs.push(r.as_str()); }
                }
            }
        }
        let mut metro = Vec::new();
        for &(to,_) in &station.walks {
            for route in &self.stations[to].routes {
                let r = self.lines[route.line].reference.as_str();
                if !metro.contains(&r) { metro.push(r); }
            }
        }
        let mut text = refs.join(" · ");
        if !metro.is_empty() { text.push_str(" — Metro "); text.push_str(&metro.join(", ")); }
        text
    }
    pub fn lines(&self) -> &[Line] {
        &self.lines
    }
    pub fn budget(&self) -> &GraphBudget {
        &self.budget
    }
    pub fn stations(&self) -> &[Station] {
        &self.stations
    }
    pub fn retained_bytes(&self) -> usize {
        self.bytes + self.rail_profiles.lock().unwrap_or_else(|e| e.into_inner())
            .as_ref().map_or(0, |rail| rail.retained_bytes())
    }
    /// Compatibility entry for cold catalogue callers without a live clock.
    pub fn plan(&self, from: usize, to: usize) -> Result<Option<Plan>, Error> {
        self.plan_at(from, to, &Clock { t: 43200., linked_time: false }, false)
    }

    /// Source metro.ts. Keep the first enqueue for ties, including adjacent
    /// stops in reverse/forward order and walks in feed order.
    pub fn plan_at(&self, from: usize, to: usize, clock: &Clock, open: bool) -> Result<Option<Plan>, Error> {
        if from == to || from >= self.stations.len() || to >= self.stations.len() {
            return Ok(None);
        }
        #[derive(Clone, Copy)]
        struct Node {
            station: usize,
            route: Option<Route>,
            cost: f64,
            order: usize,
            previous: Option<usize>,
            walk: f64,
            done: bool,
        }
        let count = self.stations.len() + self.lines.iter().map(|l| l.stops.len()).sum::<usize>();
        let _scratch = self.budget.reserve_memory(count * (size_of::<Node>() + size_of::<usize>()))?;
        let mut nodes = Vec::with_capacity(count);
        let mut offsets = [0; MAX_LINES];
        for station in 0..self.stations.len() {
            nodes.push(Node { station, route: None, cost: f64::INFINITY, order: 0, previous: None, walk: 0., done: false });
        }
        for (line, l) in self.lines.iter().enumerate() {
            offsets[line] = nodes.len();
            for (stop, s) in l.stops.iter().enumerate() {
                let station = self.stations.iter().position(|v| v.name == s.name).ok_or(Error::Invalid("unknown stop"))?;
                nodes.push(Node { route: Some(Route { line, stop }), ..nodes[station] });
            }
        }
        nodes[from].cost = 0.;
        let mut order = 0;
        loop {
            let Some((id, &node)) = nodes.iter().enumerate()
                .filter(|(_, n)| !n.done && n.cost.is_finite())
                .min_by(|(_, a), (_, b)| a.cost.total_cmp(&b.cost).then(a.order.cmp(&b.order)))
            else { return Ok(None); };
            if id == to { break; }
            nodes[id].done = true;
            let mut push = |index: usize, cost: f64, walk: f64| {
                let target = &mut nodes[index];
                if !target.done && cost < target.cost {
                    order += 1;
                    target.cost = cost;
                    target.previous = Some(id);
                    target.order = order;
                    target.walk = walk;
                }
            };
            if let Some(Route {line,stop}) = node.route {
                push(node.station, node.cost, 0.);
                let stops = &self.lines[line].stops;
                for j in [stop.wrapping_sub(1), stop+1] {
                    if let Some(next) = stops.get(j) {
                        push(offsets[line]+j, node.cost + (next.time-stops[stop].time).abs(), 0.);
                    }
                }
            } else {
                for &Route {line,stop} in &self.stations[id].routes {
                    let rate = self.lines[line].schedule.per_hour(clock).ok_or(Error::Invalid("Metro clock"))?;
                    if !open || rate != 0. {
                        push(offsets[line]+stop, node.cost + 1800./rate.max(0.5) + if node.previous.is_some() {180.} else {0.}, 0.);
                    }
                }
                if node.walk == 0. {
                    for &(dest, seconds) in &self.stations[id].walks {
                        if dest != to || node.previous.is_some() {
                            push(dest, node.cost + seconds, seconds);
                        }
                    }
                }
            }
        }
        let mut chain = Vec::with_capacity(count);
        let mut cursor = Some(to);
        while let Some(i) = cursor {
            chain.push(i);
            cursor = nodes[i].previous;
        }
        let mut plan = Plan { legs: [None; MAX_STEPS] };
        let mut n: usize = 0;
        let mut walk = 0.;
        let mut previous = None;
        for i in chain.into_iter().rev() {
            let node = nodes[i];
            if node.walk > 0. { walk = node.walk; }
            if let Some(Route {line,stop}) = node.route {
                if previous == Some(line) {
                    plan.legs[n-1].as_mut().unwrap().to = stop;
                } else {
                    if n == MAX_STEPS { return Err(Error::Limit("Metro legs")); }
                    plan.legs[n] = Some(Leg {line, from: stop, to: stop, walk, then: 0.});
                    n += 1;
                    walk = 0.;
                }
            }
            previous = node.route.map(|r| r.line);
        }
        if n == 0 { return Ok(None); }
        plan.legs[n-1].as_mut().unwrap().then = walk;
        Ok(Some(plan))
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    Change,
    Wait,
    Ride,
}
#[derive(Clone, Copy, Debug, serde::Serialize)]
pub struct Step {
    pub kind: Kind,
    pub leg: Leg,
    pub from: f64,
    pub to: f64,
    pub real: f64,
    pub a: usize,
    pub b: usize,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Phase {
    Ride,
    Arriving,
}
#[derive(Clone, Copy, Debug, serde::Serialize)]
pub struct Picture {
    pub line: usize,
    pub kind: Kind,
    pub distance: f64,
    pub x: f64,
    pub y: f64,
    pub angle: f64,
    pub velocity: f64,
    pub train: Option<f64>,
    pub direction: f64,
    pub cruise: f64,
}
impl Picture {
    pub fn view_height(self) -> f64 {
        130. + self.cruise * 0.6
    }
    pub fn car(self, track: &Track, index: usize) -> Result<Point, Error> {
        if index >= TRAIN {
            return Err(Error::Invalid("Metro car index"));
        }
        track.point(
            self.train.ok_or(Error::Invalid("Metro train absent"))?
                + self.direction * CAR * ((TRAIN - 1) as f64 / 2. - index as f64),
            -self.direction * TUBE,
        )
    }
}
pub struct Trip {
    rail: Option<crate::rail_ride::Ride>,
    network: Arc<Network>,
    steps: Vec<Step>,
    total: f64,
    t: f64,
    k: usize,
    r: f64,
    pace: f64,
    announced: Option<usize>,
    phase: Phase,
    from: usize,
    to: usize,
    _memory: GraphMemory,
}
#[derive(Clone, Copy, Debug, Default)]
pub struct Update {
    pub clock_delta: f64,
    pub announcement: Option<Route>,
    pub arrived: bool,
}
impl Drop for Trip {
    fn drop(&mut self) {
        if let Some(mut rail) = self.rail.take() {
            rail.reset_trip();
            let mut slot = self.network.rail_profiles.lock().unwrap_or_else(|e| e.into_inner());
            *slot = Some(rail);
        }
    }
}
impl Trip {
    /// All graph bytes and schedule/step limits are checked BEFORE Math.random's
    /// first wait draw. This RNG is intentionally separate from shared city RNG.
    pub fn begin(
        network: Arc<Network>,
        from: usize,
        to: usize,
        clock: &Clock,
        random: &mut dyn FnMut() -> f64,
    ) -> Result<Option<Self>, Error> {
        let Some(plan) = network.plan_at(from, to, clock, true)? else {
            return Ok(None);
        };
        let mut rates = [0.; MAX_STEPS];
        let mut len = 0;
        for (n, leg) in plan.legs().enumerate() {
            let rate = network.lines[leg.line]
                .schedule
                .per_hour(clock)
                .ok_or(Error::Invalid("Metro clock"))?;
            if rate <= 0. {
                return Err(Error::Invalid("Metro line closed"));
            }
            rates[n] = rate;
            len += leg.to.abs_diff(leg.from) + 1 + usize::from(n > 0 || leg.walk > 0.) + usize::from(leg.then > 0.);
        }
        if len > MAX_STEPS {
            return Err(Error::Limit("Metro trip steps"));
        }
        let memory = network
            .budget
            .reserve_memory(size_of::<Self>() + len * size_of::<Step>())?;
        let mut steps = Vec::new();
        steps
            .try_reserve_exact(len)
            .map_err(|_| Error::Limit("Metro trip allocation"))?;
        let rail = if plan.legs().any(|leg| network.lines[leg.line].rail.is_some()) {
            let saved = network.rail_profiles.lock().unwrap_or_else(|e| e.into_inner()).take();
            Some(match saved {
                Some(rail) => rail,
                None => crate::rail_ride::Ride::new(&network)?,
            })
        } else {
            None
        };
        let mut t = 0.;
        for (n, leg) in plan.legs().enumerate() {
            let line = &network.lines[leg.line];
            if n > 0 || leg.walk > 0. {
                let start = t;
                t += (if n > 0 { 180. } else { 0. }) + leg.walk;
                steps.push(Step {
                    kind: Kind::Change,
                    leg,
                    from: start,
                    to: t,
                    real: 1.6 * if leg.walk > 0. { 1.5 } else { 1. },
                    a: leg.from,
                    b: leg.from,
                });
            }
            let r = random();
            if !r.is_finite() || !(0. ..1.).contains(&r) {
                return Err(Error::Invalid("Metro wait random"));
            }
            let start = t;
            t += r * (3600. / rates[n]);
            steps.push(Step {
                kind: Kind::Wait,
                leg,
                from: start,
                to: t,
                real: 3.,
                a: leg.from,
                b: leg.from,
            });
            let speed = ((line.stops[leg.to].distance - line.stops[leg.from].distance).abs() / 25.)
                .clamp(70., 140.);
            let dir = if leg.to > leg.from { 1isize } else { -1 };
            let mut a = leg.from;
            while a != leg.to {
                let b = (a as isize + dir) as usize;
                let start = t;
                t += (line.stops[b].time - line.stops[a].time).abs();
                steps.push(Step {
                    kind: Kind::Ride,
                    leg,
                    from: start,
                    to: t,
                    real: 3f64.max((line.stops[b].distance - line.stops[a].distance).abs() / speed)
                        + 0.8,
                    a,
                    b,
                });
                a = b;
            }
            if leg.then > 0. {
                let start = t;
                t += leg.then;
                steps.push(Step {kind: Kind::Change, leg, from: start, to: t, real: 1.6 * 1.5, a: leg.to, b: leg.to});
            }
        }
        Ok(Some(Self {
            rail,
            network,
            steps,
            total: t,
            t: 0.,
            k: 0,
            r: 0.,
            pace: 1.,
            announced: None,
            phase: Phase::Ride,
            from,
            to,
            _memory: memory,
        }))
    }
    pub fn by_train(&self) -> bool {
        self.rail.is_some()
    }
    pub fn sample_rail(&mut self, world: &impl crate::play::Ground, ground: f64, dt: f64) -> Result<(),Error> {
        if self.rail.is_some() {
            let picture=self.picture()?;
            if let Some(ride)=self.rail.as_mut(){
                ride.sample(&self.network.lines[picture.line],picture,world,ground,dt)?;
            }
        }
        Ok(())
    }
    pub fn rail_view(&self) -> Option<crate::rail_ride::View> {
        self.rail.as_ref().and_then(|r|r.view)
    }
    pub fn phase(&self) -> Phase {
        self.phase
    }
    pub fn steps(&self) -> &[Step] {
        &self.steps
    }
    pub fn network(&self) -> &Arc<Network> {
        &self.network
    }
    pub fn total(&self) -> f64 {
        self.total
    }
    pub fn elapsed(&self) -> f64 {
        self.t
    }
    pub fn watched_step(&self) -> usize {
        self.k
    }
    pub fn watched_seconds(&self) -> f64 {
        self.r
    }
    pub fn pace(&self) -> f64 {
        self.pace
    }
    pub fn from(&self) -> usize {
        self.from
    }
    pub fn destination(&self) -> usize {
        self.to
    }
    pub fn retained_bytes(&self) -> usize {
        size_of::<Self>() + self.steps.capacity() * size_of::<Step>() + self.rail.as_ref().map_or(0, |r|r.retained_bytes())
    }
    pub fn picture(&self) -> Result<Picture, Error> {
        let s = &self.steps[self.k.min(self.steps.len() - 1)];
        let l = &self.network.lines[s.leg.line];
        let da = l.stops[s.a].distance;
        let db = l.stops[s.b].distance;
        let raw = l.stops[s.leg.to].distance - l.stops[s.leg.from].distance;
        let dir = if raw == 0. { 1. } else { raw.signum() };
        let f = (self.r / s.real).min(1.);
        let mut d = da;
        let mut v = 0.;
        let train;
        if self.phase == Phase::Arriving {
            d = if s.kind == Kind::Ride { db } else { da };
            train = Some(d);
        } else {
            match s.kind {
                Kind::Change => train = None,
                Kind::Wait => {
                    let u = (f - 0.35) / 0.65;
                    train = if u < 0. {
                        None
                    } else {
                        Some(da - dir * 120. * (1. - u).powi(2))
                    };
                }
                Kind::Ride => {
                    let g = (self.r / (s.real - 0.8)).min(1.);
                    d = da + (db - da) * (1. - (std::f64::consts::PI * g).cos()) / 2.;
                    train = Some(d);
                    if g < 1. {
                        v = (db - da) * std::f64::consts::PI / 2.
                            * (std::f64::consts::PI * g).sin()
                            / (s.real - 0.8)
                            * self.pace;
                    }
                }
            }
        }
        let p = l.track.point(d, 0.)?;
        Ok(Picture {
            line: s.leg.line,
            kind: s.kind,
            distance: d,
            x: p.x,
            y: p.y,
            angle: p.angle,
            velocity: v,
            train,
            direction: dir,
            cruise: if s.kind == Kind::Ride {
                (db - da).abs() / (s.real - 0.8)
            } else {
                70.
            },
        })
    }
    /// The exact Source readiness probes, borrowed for the same host's demand
    /// publication. Enumerating interest does not certify any point as ready.
    pub fn support_points(&self)->Result<impl Iterator<Item=Result<[f64;2],Error>>+'_,Error>{
        let s = self.picture()?;
        let track = &self.network.lines[s.line].track;
        let mut k = 0.;
        Ok(std::iter::from_fn(move||{
            if k>200f64.max(s.cruise*2.5){return None;}
            let point=track.point(s.distance+s.direction*k,0.).map(|p|[p.x,p.y]);k+=100.;Some(point)
        }))
    }
    pub fn loaded_ahead(&self, ready: &mut dyn FnMut([f64; 2]) -> bool) -> Result<bool, Error> {
        for point in self.support_points()?{
            if !ready(point?) {
                return Ok(false);
            }
        }
        Ok(true)
    }
    fn move_to(&mut self, clock: &mut Clock, t: f64) -> f64 {
        let delta = (t - self.t).max(0.);
        clock.advance(delta);
        self.t = self.t.max(t);
        delta
    }
    pub fn tick(
        &mut self,
        clock: &mut Clock,
        dt: f64,
        ready: &mut dyn FnMut([f64; 2]) -> bool,
    ) -> Result<Update, Error> {
        if !dt.is_finite() || !(0. ..=0.05).contains(&dt) {
            return Err(Error::Invalid("Metro dt"));
        }
        if self.phase != Phase::Ride {
            return Ok(Update::default());
        }
        let ahead = self.loaded_ahead(ready)?;
        self.pace += ((if ahead { 1. } else { 0.15 }) - self.pace)
            * (dt * (if ahead { 2. } else { 6. })).min(1.);
        self.r += dt * self.pace;
        while self.k < self.steps.len() && self.r >= self.steps[self.k].real {
            self.r -= self.steps[self.k].real;
            self.k += 1;
        }
        let time = self
            .steps
            .get(self.k)
            .map_or(self.total, |s| s.from + (s.to - s.from) * (self.r / s.real));
        let mut out = Update {
            clock_delta: self.move_to(clock, time),
            ..Default::default()
        };
        if let Some(s) = self.steps.get(self.k) {
            if s.kind == Kind::Ride && self.r >= s.real - 0.8 && self.announced != Some(self.k) {
                self.announced = Some(self.k);
                out.announcement = Some(Route {
                    line: s.leg.line,
                    stop: s.b,
                });
            }
        } else {
            self.phase = Phase::Arriving;
            out.arrived = true;
        }
        Ok(out)
    }
    pub fn skip(&mut self, clock: &mut Clock) -> Update {
        if self.phase != Phase::Ride {
            return Update::default();
        }
        self.k = self.steps.len();
        self.r = 0.;
        let delta = self.move_to(clock, self.total);
        self.phase = Phase::Arriving;
        Update {
            clock_delta: delta,
            announcement: None,
            arrived: true,
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use crate::network::GraphLimits;
    fn network() -> Arc<Network> {
        fixture(None)
    }
    #[test]
    fn repeat_train_trip_reuses_the_line_allocation() {
        let net = fixture(Some(Rail {
            tunnels: vec![[25., 70.]],
            refs: vec!["S1".into()],
            towards: ["start".into(), "end".into()],
        }));
        let clock = Clock { t: 200., linked_time: false };
        let begin = || Trip::begin(net.clone(), 0, 1, &clock, &mut || 0.5).unwrap().unwrap();
        let base = net.retained_bytes();
        drop(begin());
        let retained = net.retained_bytes();
        assert!(retained > base);
        let idle = net.budget.usage().bytes;
        let trip = begin();
        assert_eq!(net.retained_bytes(), base);
        assert!(trip.rail_view().is_none());
        drop(trip);
        assert_eq!(net.budget.usage().bytes, idle);
        assert_eq!(net.retained_bytes(), retained);
    }
    fn fixture(rail: Option<Rail>) -> Arc<Network> {
        let b = GraphBudget::new(GraphLimits::default());
        Arc::new(
            Network::prepare(
                &b,
                vec![Line {
                    rail,
                    reference: "A".into(),
                    colour: 0x00a650,
                    track: Track::new(vec![[0., 0.], [100., 0.]]).unwrap(),
                    schedule: HourlySchedule::new([12.; 24], [8.; 24], [8.; 24]).unwrap(),
                    stops: vec![
                        Stop {
                            name: "start".into(),
                            at: [0., 0.],
                            time: 0.,
                            distance: 0.,
                        },
                        Stop {
                            name: "end".into(),
                            at: [100., 0.],
                            time: 85.,
                            distance: 100.,
                        },
                    ],
                }],
            )
            .unwrap(),
        )
    }
    #[test]
    fn tracked_source_wait_watch_skip_and_week_clock_are_one_owned_timeline() {
        let net = network();
        let mut clock = Clock {
            t: 604_790.,
            linked_time: false,
        };
        let mut draws = 0;
        let mut t = Trip::begin(net.clone(), 0, 1, &clock, &mut || {
            draws += 1;
            0.5
        })
        .unwrap()
        .unwrap();
        assert_eq!(draws, 1);
        assert_eq!(t.steps()[0].to, 225.); // Sunday 8/h.
        assert_eq!(t.steps()[1].real, 3.8);
        assert_eq!(t.total(), 310.);
        assert!(t.picture().unwrap().train.is_none());
        let start = clock.t;
        let mut sum = 0.;
        for _ in 0..120 {
            sum += t
                .tick(&mut clock, 1. / 60., &mut |_| true)
                .unwrap()
                .clock_delta;
        }
        assert!((sum - 150.).abs() < 1e-10);
        assert!((clock.t - (start + sum) % crate::clock::WEEK).abs() < 1e-8);
        assert!(t.picture().unwrap().train.is_some());
        let skip = t.skip(&mut clock);
        assert!(skip.arrived);
        assert_eq!(t.phase(), Phase::Arriving);
        assert!((sum + skip.clock_delta - 310.).abs() < 1e-10);
        assert_eq!(t.skip(&mut clock).clock_delta, 0.);
        assert_eq!(t.picture().unwrap().x, 100.);
    }
    #[test]
    fn real_track_extrapolation_late_readiness_and_pre_rng_budget_refusal() {
        let net = network();
        let track = &net.lines()[0].track;
        let p = track.point(-120., -6.5).unwrap();
        assert_eq!((p.x, p.y), (-120., -6.5));
        let mut clock = Clock {
            t: 43_200.,
            linked_time: false,
        };
        let mut t = Trip::begin(net.clone(), 0, 1, &clock, &mut || 0.)
            .unwrap()
            .unwrap();
        let mut probes=[[0.;2];6];let mut count=0;
        for point in t.support_points().unwrap(){assert!(count<probes.len());probes[count]=point.unwrap();count+=1;}
        let before=(t.elapsed(),t.watched_step(),clock.t,net.budget.usage().bytes);
        let mut visited=0;
        assert!(t.loaded_ahead(&mut|p|{assert_eq!(p,probes[visited]);visited+=1;true}).unwrap());
        assert_eq!(visited,count);
        let mut refused=0;assert!(!t.loaded_ahead(&mut|p|{assert_eq!(p,probes[refused]);refused+=1;false}).unwrap());
        assert_eq!(refused,1);
        assert_eq!(before,(t.elapsed(),t.watched_step(),clock.t,net.budget.usage().bytes));
        t.tick(&mut clock, 1. / 60., &mut |_| false).unwrap();
        assert!(t.pace() < 1. && t.pace() > 0.15);
        assert_eq!(clock.t, 43_200.);
        assert!(
            t.tick(&mut clock, 0.1, &mut |_| panic!(
                "invalid dt must not probe"
            ))
            .is_err()
        );
        drop(t);
        let used = net.budget.usage().bytes;
        let full = net
            .budget
            .reserve_memory(net.budget.limits().bytes - used)
            .unwrap();
        assert!(
            Trip::begin(net, 0, 1, &clock, &mut || panic!(
                "budget refusal before wait RNG"
            ))
            .is_err()
        );
        drop(full);
    }
}
