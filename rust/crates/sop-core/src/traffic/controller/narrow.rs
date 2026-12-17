//! narrowRuns.ts. A claim is for the whole street, including a short
//! intervening stretch on which the vehicle cannot wait.
use super::*;
type Edge = Arc<DriveEdge>;
#[derive(Debug, Clone)]
pub(in crate::traffic) struct Item {
    pub edge: Edge,
    pub at: f64,
}
pub(in crate::traffic) fn ahead(route: &Route, len: f64) -> Vec<Item> {
    let mut edges: Vec<Item> = Vec::new();
    let mut pending = Vec::new();
    let mut d = 0.;
    let mut run = 0.;
    let legs = route.legs();
    for (i, l) in legs.iter().enumerate() {
        let here = d;
        let from = if i == 0 { route.station() } else { l.start() };
        d += l.end() - from;
        let Some(e) = l.edge() else { continue };
        if e.path().length() <= from || l.end() <= 0. {
            continue;
        }
        let at = if i == 0 || i == 1 && legs[0].edge().is_none() {
            0.
        } else if legs[i - 1].edge().is_none() {
            here - (legs[i - 1].end() - legs[i - 1].start())
        } else {
            here
        };
        let item = Item {
            edge: e.clone(),
            at,
        };
        if e.meets() {
            if let Some(last) = edges.last()
                && run >= 150.
                && !Arc::ptr_eq(e, &last.edge)
                && last.edge.twin() != Some(e.serial())
            {
                break;
            }
            edges.append(&mut pending);
            edges.push(item);
            run += e.path().length() - from.max(0.);
        } else if !edges.is_empty() {
            if l.end().min(e.path().length()) - from.max(0.) >= len + 4. {
                break;
            }
            pending.push(item);
        }
    }
    edges
}
fn count(e: &DriveEdge) -> usize {
    e.stretches().len().max(1)
}
fn stretch(e: &DriveEdge, k: usize) -> Stretch {
    e.stretches()
        .get(k)
        .copied()
        .unwrap_or_else(|| e.stretch_at(0.))
}
fn room(e: &DriveEdge, k: usize, a: f64, b: f64) -> f64 {
    let t = stretch(e, k);
    let rel = e
        .twin_edge()
        .filter(|v| count(v) == count(e))
        .map_or(t.rel, |v| stretch(&v, count(e) - 1 - k).rel);
    let inner = |r: f64, w: f64| r.min(t.width / 2. - w / 2.) - w / 2.;
    inner(t.rel, a) + inner(rel, b)
}
pub(super) fn slow(e: &DriveEdge, s: f64, a: f64, b: f64) -> bool {
    let k = e
        .stretches()
        .partition_point(|t| t.a <= s)
        .saturating_sub(1);
    e.meets() && s >= 0. && s < e.path().length() && room(e, k, a, b) < 0.6
}
fn conflict(e: &DriveEdge, a: f64, b: f64) -> bool {
    (0..count(e)).any(|k| room(e, k, a, b) < 0.2)
}

#[derive(Debug)]
struct Claim {
    edge: Edge,
    out: Option<f64>,
}
#[derive(Debug)]
struct Waiting {
    edges: Vec<Edge>,
    since: u64,
    still: f64,
}
#[derive(Default, Debug)]
pub(super) struct State {
    held: Vec<Claim>,
    odo: f64,
    wait: Option<Waiting>,
    old: Option<Waiting>,
    seen: Option<(EdgeSerial, u64, bool)>,
    pub signal: bool,
    pub behind: Option<CarKey>,
    pub passing: bool,
    credit: Option<OwnedAllocation>,
}
impl State {
    pub fn claimed(&self) -> bool {
        !self.held.is_empty()
    }
    pub fn waiting(&self) -> bool {
        self.wait.is_some()
    }
    pub fn begin(&mut self, route: &Route, len: f64, allowed: bool) {
        if allowed {
            self.old = self.wait.take();
        } else {
            self.old = None;
        }
        self.held.retain_mut(|h| {
            if route.legs().iter().enumerate().any(|(i, l)| {
                l.edge().is_some_and(|e| e.raw().id == h.edge.raw().id)
                    && (i > 0 || route.station() <= h.edge.path().length())
            }) {
                h.out = None;
                true
            } else {
                self.odo - *h.out.get_or_insert(self.odo) < len + 2.
            }
        });
    }
    fn holds(&self, e: &DriveEdge) -> bool {
        self.held.iter().any(|h| h.edge.raw().id == e.raw().id)
    }
    fn reserve(&mut self, g: &DriveGraph, n: usize) -> Result<(), NetworkError> {
        // Room for both this frame's and the previous frame's waiting lists,
        // plus the transient old backing while a claim vector grows.
        let cap = (self.held.len() + n)
            .max(self.held.capacity())
            .next_power_of_two();
        let bytes = cap * 2 * size_of::<Claim>() + 2 * 64 * size_of::<Edge>();
        if let Some(credit) = &mut self.credit {
            credit.ensure_owned(0, bytes)?;
        } else {
            self.credit = Some(g.budget().reserve_owned(0, bytes)?);
        }
        if cap > self.held.capacity() {
            self.held
                .try_reserve_exact(cap - self.held.len())
                .map_err(|_| NetworkError::Limit("run claims"))?;
        }
        Ok(())
    }
    fn claim(&mut self, e: &Edge) {
        self.held.push(Claim {
            edge: e.clone(),
            out: None,
        });
    }
}
fn same_place(e: &DriveEdge, f: &DriveEdge) -> bool {
    e.raw().id == f.raw().id || e.twin() == Some(f.serial()) || f.twin() == Some(e.serial())
}
fn may_enter<'a>(
    run: &[Item],
    w: f64,
    since: u64,
    others: &'a Others<'_>,
) -> Option<(bool, &'a Agent)> {
    let mut same = false;
    let mut first: Option<(u64, &Agent)> = None;
    for r in run {
        for b in others.before.iter().chain(others.after) {
            let t = &b.controller.turns;
            for h in &t.held {
                if !same_place(&h.edge, &r.edge) {
                    continue;
                }
                if h.edge.raw().id == r.edge.raw().id {
                    same = true;
                    continue;
                }
                if conflict(&r.edge, w, b.vehicle.car.dimensions().width) {
                    return Some((true, b));
                }
            }
            for q in t.old.iter().chain(t.wait.iter()) {
                if first.is_some_and(|(tick, _)| tick <= q.since) {
                    continue;
                }
                if q.edges
                    .iter()
                    .any(|e| e.raw().id != r.edge.raw().id && same_place(e, &r.edge))
                    && conflict(&r.edge, w, b.vehicle.car.dimensions().width)
                {
                    first = Some((q.since, b));
                }
            }
        }
    }
    first
        .filter(|(tick, _)| same || *tick < since)
        .map(|(_, b)| (false, b))
}
fn explained<'a>(mut b: &'a Agent, others: &'a Others<'_>) -> bool {
    for _ in 0..8 {
        if b.speed > 0.3
            || b.controller.turns.signal
            || b.bus.as_ref().is_some_and(|v| v.dwell > 0.)
            || b.controller.taxi.is_some()
            || b.refuse.as_ref().is_some_and(|v| v.stop.is_some())
        {
            return true;
        }
        let Some(next) = b.controller.turns.behind.and_then(|k| others.agent(k)) else {
            break;
        };
        b = next;
    }
    false
}
struct Query<'a, 'b, 'c> {
    other: &'a Others<'b>,
    work: &'a mut Scratch,
    inputs: &'a mut ControllerInputs<'c>,
    g: &'a DriveGraph,
    random: &'a mut dyn FnMut() -> f64,
}
impl Query<'_, '_, '_> {
    fn occupied(&mut self, a: &mut Agent, run: &[Item]) -> Result<bool, NetworkError> {
        let key = run[0].edge.serial();
        let tick = self.work.tick;
        if let Some((id, last, blocked)) = a.controller.turns.seen
            && id == key
            && tick.saturating_sub(last) < 10
        {
            return Ok(blocked);
        }
        if self.work.run_credit.is_none() {
            let cap = self.work.run_obstacles.cap;
            let loan = self.g.budget().reserve_owned(
                0,
                cap.checked_mul(size_of::<Obstacle>())
                    .ok_or(NetworkError::Limit("run obstacles"))?,
            )?;
            self.work
                .run_obstacles
                .values
                .try_reserve_exact(cap)
                .map_err(|_| NetworkError::Limit("run obstacles"))?;
            self.work.run_credit = Some(loan);
        }
        let mut blocked = false;
        'scan: for r in run {
            let e = &r.edge;
            let width = (0..count(e))
                .map(|k| stretch(e, k).width)
                .fold(f64::INFINITY, f64::min);
            let mut s = 0.;
            let end = e.path().length();
            while s <= end + 4. {
                let p = e.path().at(s.min(end));
                let rel = e.relative_at(s.min(end));
                self.work.run_obstacles.clear();
                (self.inputs.near)([p.x, p.y], width / 2. + 4., &mut self.work.run_obstacles)?;
                for o in &self.work.run_obstacles.values {
                    if o.z
                        .zip(a.vehicle.support.height)
                        .is_some_and(|(x, y)| (x - y).abs() > 3.)
                    {
                        continue;
                    }
                    let (dx, dy) = (o.x - p.x, o.y - p.y);
                    let across = dx * p.ang.sin() - dy * p.ang.cos() + rel;
                    if dx.hypot(dy) > 6. || across.abs() > width / 2. {
                        continue;
                    }
                    let slow = o.vx.hypot(o.vy) < 0.3;
                    let towards = o.vx * p.ang.cos() + o.vy * p.ang.sin() < -1.;
                    if (o.kind == ObstacleKind::Player && o.car_key.is_some() && (slow || towards))
                        || (o.kind == ObstacleKind::Car
                            && slow
                            && across.abs() < width / 2. - 0.3
                            && o.car_key
                                .and_then(|k| self.other.car(k))
                                .is_some_and(|v| v.mode == CarMode::Loose))
                    {
                        blocked = true;
                        break 'scan;
                    }
                }
                s += 8.;
            }
        }
        a.controller.turns.seen = Some((key, tick, blocked));
        Ok(blocked)
    }

    fn aside(&mut self, a: &mut Agent, next: &Edge, w: f64) -> Result<bool, NetworkError> {
        let legs = a.route.legs();
        let Some(on) = legs[0].edge().cloned() else {
            return Ok(false);
        };
        if a.bus.is_some()
            || a.hired
            || a.controller.taxi.is_some()
            || a.refuse.is_some()
            || a.route.plan().is_some()
            || a.vehicle
                .car
                .four_wheel()
                .is_some_and(|b| b.class.heavy_road())
            || legs
                .get(2)
                .and_then(|l| l.edge())
                .is_none_or(|e| !Arc::ptr_eq(e, next))
        {
            return Ok(false);
        }
        let g = self.g;
        let onward = |e: &DriveEdge| {
            let twin = e.twin();
            g.outgoing(&e.raw().v)
                .iter()
                .filter(move |f| twin != Some(f.serial()))
        };
        let usable = |e: &&Edge| !Arc::ptr_eq(e, &on) && on.twin() != Some(e.serial());
        let mut budget = g.budget().reserve_owned(0, 4096)?;
        let mut total = 4096;
        let mut charge = |n: usize| -> Result<(), NetworkError> {
            total += 128 + 32 * n;
            budget.ensure_owned(0, total)
        };
        let mut ways = Vec::new();
        for f in onward(&on).filter(usable).filter(|e| !Arc::ptr_eq(e, next)) {
            charge(1)?;
            ways.push((vec![f.clone()], 0.));
        }
        let len = a.vehicle.car.dimensions().length;
        let mut looked = 0;
        while !ways.is_empty() && looked < 40 {
            let mut found = Vec::new();
            let mut more = Vec::new();
            for (path, d) in ways {
                looked += 1;
                let e = path.last().unwrap();
                let mut then = onward(e)
                    .filter(usable)
                    .filter(|f| !path.iter().any(|p| same_place(p, f)))
                    .peekable();
                if then.peek().is_none() {
                    continue;
                }
                let n = e.path().length();
                let narrow = e.meets();
                if !narrow && n - 2. * 7f64.min(n / 3.) >= len + 4. {
                    found.push(path);
                    continue;
                }
                let far = d + if narrow { n } else { 0. };
                if narrow
                    && (far > 150.
                        || may_enter(
                            &[Item {
                                edge: e.clone(),
                                at: 1.,
                            }],
                            w,
                            u64::MAX,
                            self.other,
                        )
                        .is_some())
                {
                    continue;
                }
                for f in then {
                    charge(path.len() + 1)?;
                    let mut p = path.clone();
                    p.push(f.clone());
                    more.push((p, far));
                }
            }
            while !found.is_empty() {
                let i = (sample(self.random)? * found.len() as f64).floor() as usize;
                let path = found.remove(i);
                let claims = path
                    .iter()
                    .filter(|e| e.meets())
                    .map(|e| Item {
                        edge: e.clone(),
                        at: 1.,
                    })
                    .collect::<Vec<_>>();
                if !claims.is_empty() && self.occupied(a, &claims)? {
                    continue;
                }
                a.controller.turns.reserve(g, claims.len())?;
                a.route.take_path(g, &path, self.random)?;
                for item in claims {
                    a.controller.turns.claim(&item.edge);
                }
                return Ok(true);
            }
            ways = more;
        }
        Ok(false)
    }
}
#[allow(clippy::too_many_arguments)]
pub(super) fn decide(
    a: &mut Agent,
    g: &DriveGraph,
    other: &Others<'_>,
    work: &mut Scratch,
    dt: f64,
    inputs: &mut ControllerInputs<'_>,
    random: &mut dyn FnMut() -> f64,
    siren: bool,
    light: f64,
) -> Result<Option<f64>, NetworkError> {
    a.controller.turns.odo += a.speed * dt;
    let d = a.vehicle.car.dimensions();
    let mut run = ahead(&a.route, d.length);
    if run.is_empty() {
        return Ok(None);
    }
    let tick = work.tick;
    let t = &mut a.controller.turns;
    t.reserve(g, run.len())?;
    for r in &run {
        if r.at == 0. && !t.holds(&r.edge) {
            t.claim(&r.edge);
        }
    }
    run.retain(|r| r.at > 0. && !t.holds(&r.edge));
    let Some(first) = run.first() else {
        return Ok(None);
    };
    let front = first.at
        - d.length / 2.
        - external_motion::heavy_reference(&a.vehicle.car).map_or(0., |h| h.centre_offset)
        - 1.;
    if front >= a.speed * a.speed / 6. + 10. || light < front + 2. {
        return Ok(None);
    }
    let since = t.old.as_ref().map_or(tick, |w| w.since);
    let mut still = t.old.as_ref().map_or(0., |w| w.still);
    let no = if siren {
        None
    } else {
        may_enter(&run, d.width, since, other)
    };
    let mut q = Query {
        other,
        work,
        inputs,
        g,
        random,
    };
    let occupied = !siren && no.is_none() && q.occupied(a, &run)?;
    if let Some((true, b)) = no
        && !explained(b, other)
    {
        still += dt;
    }
    if (no.is_none() && !occupied) || (no.is_some() && still >= 20.) {
        for r in run {
            a.controller.turns.claim(&r.edge);
        }
        return Ok(None);
    }
    if tick - since > 180
        && (tick - since).is_multiple_of(15)
        && q.aside(a, &first.edge, d.width)?
    {
        return Ok(None);
    }
    a.controller.turns.wait = Some(Waiting {
        edges: run.into_iter().map(|r| r.edge).collect(),
        since,
        still,
    });
    Ok(Some((6. * (front - 0.3).max(0.)).sqrt()))
}
