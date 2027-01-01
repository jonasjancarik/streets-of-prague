use super::*;
/// Authored maximum lateral side-measurement probe, shared with readiness.
/// Keep the Source arithmetic here; narrow paths do not scan fourteen metres.
pub(super) fn side_measure_reach(edge:&WalkEdge)->f64{14f64.min(edge.raw().width/2.+6.)}
impl Queries<'_> {
    pub(super) fn stations(&self, n: usize, mut sample: impl FnMut(usize, &Queries<'_>)) -> Option<()> {
        let Some(survey) = &self.survey else {
            for i in 0..n {
                sample(i, self);
                if self.fault.get().is_some() { return None; }
            }
            return Some(());
        };
        // At most 56 quarter-metre offsets per side. Even a thin solid
        // needs at most six extra tests per offset. A batch therefore
        // fits the usual 100k allowance independently of path length.
        const BATCH: usize = 64;
        if self.fault.get().is_some() { return None; }
        let Some(left) = survey.remaining.get().checked_sub(n) else {
            self.fault.set(Some(Error::Limit("crowd frame survey stations")));
            return None;
        };
        survey.remaining.set(left);
        for start in (0..n).step_by(BATCH) {
            let batch = Queries::new(self.env, survey.batch_limit);
            for i in start..(start + BATCH).min(n) {
                if !self.charge() { break; }
                sample(i, &batch);
                if let Some(error) = batch.fault.get() {
                    self.fault.set(Some(error));
                    break;
                }
            }
            survey.probes.set(survey.probes.get() + survey.batch_limit - batch.left.get());
            if self.fault.get().is_some() { return None; }
        }
        Some(())
    }
}

// A 3x3 neighbourhood of 16 m cells always covers 16 m in each direction.
// Keep a reference within 12 m per axis of every point so the first ring
// includes every segment within 4 m. Always project on the original line.
fn index_parts(pair: &[[f64; 2]]) -> usize {
    let dx = (pair[1][0] - pair[0][0]).abs();
    let dy = (pair[1][1] - pair[0][1]).abs();
    ((dx.max(dy) / 24.).ceil() as usize).max(1)
}

impl Segment<'_> {
    fn closest(&self, x: f64, y: f64) -> (f64, f64) {
        let dx = self.b[0] - self.a[0];
        let dy = self.b[1] - self.a[1];
        let den = dx * dx + dy * dy;
        let t = clamp(
            ((x - self.a[0]) * dx + (y - self.a[1]) * dy) / if den == 0. { 1. } else { den },
            0.,
            1.,
        );
        let d = distance(x - self.a[0] - dx * t, y - self.a[1] - dy * t);
        (d, self.start + t * distance(dx, dy))
    }
}

impl Person {
    pub(super) fn enter_edge(&mut self, edge: Arc<WalkEdge>, forward: bool) {
        let station = if forward { 0. } else { edge.path().length() };
        // Side follows the stored polyline normal. On a near-straight street
        // continuation that normal reverses when the recording direction flips.
        if self.forward != forward && self.edge.side() > 0. && edge.side() > 0. {
            let incoming = self.edge.path().at(self.station);
            let outgoing = edge.path().at(station);
            if -(incoming.ang - outgoing.ang).cos() >= 25f64.to_radians().cos() {
                self.side = -self.side;
            }
        }
        self.edge = edge;
        self.forward = forward;
        self.station = station;
        self.dodge = 0.;
        self.dodge_to = 0.;
        self.stuck = 0.;
    }
}

impl Crowd {
    /// Call only when graph residency changes, never per frame. An owned retired
    /// edge remains on its actor; only the nearest index/cache retires here.
    pub fn sync_graph(&mut self, graph: &WalkGraph) -> Result<(), Error> {
        if let Some(e) = self.fault {
            return Err(e);
        }
        if self
            .graph_anchor
            .as_ref()
            .is_some_and(|e| !graph.owns_edge(e))
        {
            return Err(Error::Invalid("foreign crowd walk graph"));
        }
        if graph.edges().len() > self.limits.edges {
            return Err(Error::Limit("crowd indexed edges"));
        }
        let count = graph
            .edges()
            .iter()
            .flat_map(|e| e.path().pts().windows(2))
            .try_fold(0usize, |n, pair| n.checked_add(index_parts(pair)))
            .ok_or(Error::Limit("crowd segments"))?;
        if count > self.limits.segments {
            return Err(Error::Limit("crowd indexed segments"));
        }
        // Reserve replacement storage while the complete old index still owns
        // its lease. Sorting is in place and never copies point geometry.
        let index_bytes = count * std::mem::size_of::<IndexedSegment>()
            + std::mem::size_of_val(graph.edges())
            + graph.edges().len() * std::mem::size_of::<f64>() + 256;
        let allocation = graph.budget().reserve_owned(0, index_bytes)?;
        let mut segments = Vec::new();
        segments.try_reserve_exact(count).map_err(|_| Error::Limit("crowd segment allocation"))?;
        let mut indexed = Vec::new();
        indexed
            .try_reserve_exact(graph.edges().len())
            .map_err(|_| Error::Limit("crowd index allocation"))?;
        let mut reach = Vec::new();
        reach
            .try_reserve_exact(graph.edges().len())
            .map_err(|_| Error::Limit("crowd length index allocation"))?;
        if segments.capacity() * std::mem::size_of::<IndexedSegment>()
            + indexed.capacity() * std::mem::size_of::<Arc<WalkEdge>>()
            + reach.capacity() * std::mem::size_of::<f64>() + 256 > index_bytes {
            return Err(Error::Limit("crowd index actual allocation"));
        }
        let mut running = 0.;
        for (edge, e) in graph.edges().iter().enumerate() {
            running += e.path().length();
            reach.push(running);
            let edge = u32::try_from(edge).map_err(|_| Error::Limit("crowd index edge ordinal"))?;
            let mut acc = 0.;
            for (point, p) in e.path().pts().windows(2).enumerate() {
                let a = p[0];
                let b = p[1];
                let length = distance(b[0] - a[0], b[1] - a[1]);
                let point = u32::try_from(point).map_err(|_| Error::Limit("crowd index point ordinal"))?;
                let parts = index_parts(p);
                let mut previous = None;
                for k in 0..parts {
                    let t = (k as f64 + 0.5) / parts as f64;
                    let cell = std::array::from_fn(|i| {
                        let mid = if parts == 1 { (a[i] + b[i]) / 2. } else { a[i] + (b[i] - a[i]) * t };
                        (mid / 16.).floor() as i32
                    });
                    if previous != Some(cell) {
                        segments.push(IndexedSegment { cell, edge, point, start: acc });
                        previous = Some(cell);
                    }
                }
                acc += length;
            }
            indexed.push(e.clone());
        }
        segments.sort_unstable_by_key(|s| (s.cell, s.edge, s.point));
        // WalkGraph appends increasing serials and retains survivors in
        // place. A retired and reloaded street has a different serial.
        debug_assert!(indexed.windows(2).all(|pair| pair[0].serial().0 < pair[1].serial().0));
        self.sides.retain(|serial, m| {
            m.at = f64::NEG_INFINITY;
            indexed.binary_search_by_key(serial, |e| e.serial().0).is_ok()
        });
        self.cache_bytes = self
            .sides
            .values()
            .map(|m| 256 + (m.wall.capacity() + m.kerb.capacity() + m.from.capacity()) * 4)
            .sum();
        // Exactly the expression Source anywhere() evaluated on every call.
        self.total_length = indexed.iter().map(|e| e.path().length()).sum::<f64>();
        self.segments = segments;
        self.indexed = indexed;
        self.reach = reach;
        if self.graph_anchor.is_none() {
            self.graph_anchor = self.indexed.first().cloned()
        }
        self.index_allocation = Some(allocation);
        Ok(())
    }
    pub(super) fn segments_in_cell(&self, cell: [i32; 2]) -> impl Iterator<Item = Segment<'_>> {
        let start = self.segments.partition_point(|s| s.cell < cell);
        self.segments[start..].iter().take_while(move |s| s.cell == cell).map(|s| {
            let edge = &self.indexed[s.edge as usize];
            let points = edge.path().pts();
            let point = s.point as usize;
            Segment { edge, a: points[point], b: points[point + 1], start: s.start }
        })
    }
    pub fn nearest(
        &mut self,
        env: &dyn Environment,
        x: f64,
        y: f64,
    ) -> Result<Option<Spot>, Error> {
        if let Some(e) = self.fault {
            return Err(e);
        }
        if ![x, y].into_iter().all(|v| v.is_finite() && v.abs() < 1e8) {
            return Err(Error::Invalid("crowd nearest"));
        }
        let q = Queries::new(env, self.limits.work);
        let out = self.nearest_inner(&q, x, y);
        self.last_work = self.limits.work - q.left.get();
        if let Some(e) = q.fault.get() {
            self.fault = Some(e);
            Err(e)
        } else {
            Ok(out)
        }
    }
    // Even the last retry on a short link can be inside the tracks.
    // Use the nearest open footway on the same deck. Retain the real
    // path and station so the next stride follows the pavement.
    pub(super) const PAVEMENT_REACH: f64 = 32.;

    pub(super) fn place_on_pavement(
        &self,
        q: &Queries<'_>,
        p: &mut Person,
        station: f64,
        domain: &[Arc<WalkEdge>],
    ) {
        let at = p.edge.path().at(station);
        let level = p.edge.raw().level.unwrap_or(0);
        let cx = (at.x / 16.).floor() as i32;
        let cy = (at.y / 16.).floor() as i32;
        let mut best = Self::PAVEMENT_REACH;
        let mut target = None;
        // Two 16 m cells plus the 12 m between a projected point and
        // its nearest index sample. Only inspect the original streets
        // when a streamed placement has yielded to load more ground.
        for i in cx - 3..=cx + 3 {
            for j in cy - 3..=cy + 3 {
                for s in self.segments_in_cell([i, j]) {
                    if !q.charge() {
                        return;
                    }
                    if s.edge.side() != 0. || s.edge.raw().level.unwrap_or(0) != level {
                        continue;
                    }
                    let (d, station) = s.closest(at.x, at.y);
                    if d >= best
                        || domain
                            .binary_search_by_key(&s.edge.serial().0, |e| e.serial().0)
                            .is_err()
                    {
                        continue;
                    }
                    let point = s.edge.path().at(station);
                    if q.standing_room(p, point.x, point.y)
                        && q.road(point.x, point.y) == Some(false)
                    {
                        best = d;
                        target = Some((s.edge, station, point));
                    }
                }
            }
        }
        if let Some((edge, station, point)) = target {
            p.edge = Arc::clone(edge);
            p.station = station.min(edge.path().length());
            p.x = point.x;
            p.y = point.y;
            p.heading = if p.forward {
                point.ang
            } else {
                point.ang + std::f64::consts::PI
            };
        }
    }

    pub(super) fn nearest_inner(&self, q: &Queries<'_>, x: f64, y: f64) -> Option<Spot> {
        let mut best = None;
        let mut best_d = f64::INFINITY;
        let cx = (x / 16.).floor() as i32;
        let cy = (y / 16.).floor() as i32;
        for radius in 1..=4 {
            if best.is_some() {
                break;
            }
            for i in -radius..=radius {
                for j in -radius..=radius {
                    for s in self.segments_in_cell([cx + i, cy + j]) {
                        if !q.charge() {
                            return best;
                        }
                        let (d, station) = s.closest(x, y);
                        if d < best_d
                            && !self
                                .sides
                                .get(&s.edge.serial().0)
                                .is_some_and(|m| s.edge.path().length() >= 2. && m.inside > 0.3)
                        {
                            best_d = d;
                            best = Some(Spot {
                                edge: Arc::clone(s.edge),
                                station,
                            });
                        }
                    }
                }
            }
        }
        best
    }
    pub(super) fn sides(&mut self, q: &Queries<'_>, e: &Arc<WalkEdge>, now: bool) -> bool {
        if self
            .sides
            .get(&e.serial().0)
            .is_some_and(|m| m.fresh(self.clock) || !now && self.budget <= 0)
        {
            return true;
        }
        if !now && self.budget <= 0 {
            return false;
        }
        self.budget -= 1;
        let Some(m) = self.measure_sides(q, e) else {
            return false;
        };
        let bytes = 256 + (m.wall.capacity() + m.kerb.capacity() + m.from.capacity()) * 4;
        if let Some(old) = self.sides.insert(e.serial().0, m) {
            self.cache_bytes -=
                256 + (old.wall.capacity() + old.kerb.capacity() + old.from.capacity()) * 4;
        }
        self.cache_bytes += bytes;
        true
    }
    /// Same Source measurements, without publishing a lazy indoor classification.
    /// The returned GraphBudget lease owns the temporary table until dropped.
    pub(super) fn measure_sides(&self, q: &Queries<'_>, e: &Arc<WalkEdge>) -> Option<Sides> {
        let n = 2usize.max((e.path().length() / 3.).round() as usize + 1);
        if n > self.limits.stations {
            q.fault.set(Some(Error::Limit("crowd side stations")));
            return None;
        }
        // Building a replacement overlaps its old cache entry until publish.
        let bytes = 256 + n * 24;
        if self
            .cache_bytes
            .checked_add(bytes)
            .is_none_or(|v| v > self.limits.cache_bytes)
        {
            q.fault.set(Some(Error::Limit("crowd side cache")));
            return None;
        }
        let allocation = match e_budget(self, e).reserve_owned(0, bytes) {
            Ok(a) => a,
            Err(err) => {
                q.fault.set(Some(err));
                return None;
            }
        };
        let mut m = Sides {
            at: self.clock,
            wall: vec![0.; 2 * n],
            kerb: vec![0.; 2 * n],
            from: vec![0.; 2 * n],
            inside: 0.,
            _allocation: allocation,
        };
        let far = side_measure_reach(e);
        let mut solid = 0;
        q.stations(n, |i, q| {
            let point = e.path().at(e.path().length() * i as f64 / (n - 1) as f64);
            let nx = point.ang.sin();
            let ny = -point.ang.cos();
            if q.cell(point.x, point.y) != 0 {
                solid += 1
            }
            let on_road = e.side() > 0. && q.road(point.x, point.y) == Some(true);
            let fenced = q.fence(point.x, point.y, 0.1, 0.);
            for k in 0..2 {
                let sx = if k == 1 { -nx } else { nx };
                let sy = if k == 1 { -ny } else { ny };
                let mut wall = far;
                let mut kerb = f64::NAN;
                let mut from = 0.;
                let mut out = !fenced;
                let mut d = 0.25;
                while d <= far {
                    let x = point.x + sx * d;
                    let y = point.y + sy * d;
                    let solid = q.cell(x, y) != 0;
                    let fence = q.fence(x, y, 0.1, 0.);
                    if !out && fence && !solid {
                        from = d;
                        d += 0.25;
                        continue;
                    }
                    out = true;
                    if solid && !fence && d + 1. <= far && Self::thin(q, x, y, sx, sy) {
                        d += 0.25;
                        continue;
                    }
                    if solid || fence {
                        wall = d;
                        break;
                    }
                    if on_road && kerb.is_nan() && q.road(x, y) == Some(false) {
                        kerb = d
                    }
                    if !kerb.is_nan() && d - kerb > 3.5 {
                        break;
                    }
                    d += 0.25;
                }
                m.wall[2 * i + k] = wall as f32;
                m.from[2 * i + k] = from as f32;
                m.kerb[2 * i + k] = if !on_road {
                    f32::NAN
                } else if !kerb.is_nan() {
                    kerb as f32
                } else if wall < far {
                    -1.
                } else {
                    f32::NAN
                };
            }
        })?;
        fill_unknown_kerbs(q, &mut m.kerb);
        m.inside = solid as f64 / n as f64;
        if solid != 0 {
            m.at = self.clock - 60. + 3.
        }
        if q.fault.get().is_some() {
            return None;
        }
        Some(m)
    }
    fn thin(q: &Queries<'_>, x: f64, y: f64, sx: f64, sy: f64) -> bool {
        if q.cell(x - sy * 0.75, y + sx * 0.75) != 0 || q.cell(x + sy * 0.75, y - sx * 0.75) != 0 {
            return false;
        }
        for d in [0.25, 0.5, 0.75, 1.] {
            if q.cell(x + sx * d, y + sy * d) == 0 {
                return true;
            }
        }
        false
    }
    pub(super) fn indoor(&mut self, q: &Queries<'_>, e: &Arc<WalkEdge>, now: bool) -> bool {
        if e.path().length() < 2. {
            return false;
        }
        if now {
            self.sides(q, e, true);
        }
        self.sides
            .get(&e.serial().0)
            .is_some_and(Sides::indoor)
    }
    pub(super) fn lane(&mut self, q: &Queries<'_>, p: &mut Person, s: f64) -> f64 {
        let e = p.edge.clone();
        self.room.sign = p.side;
        let measured=self.sides(q,&e,false);
        Self::lane_using(&mut self.room,p,s,if measured{self.sides.get(&e.serial().0)}else{None})
    }
    /// Same Source room/lane arithmetic. A preflight may evaluate a leased
    /// measurement without changing the real lazy cache or six-entry budget.
    pub(super) fn lane_using(out:&mut Room,p:&mut Person,s:f64,measured:Option<&Sides>)->f64{
        let e=p.edge.clone();out.sign=p.side;
        if measured.is_none_or(|m|e.side()!=0.&&m.inside>=1.)
        {
            out.pave = false;
            out.hi = if e.side() != 0. {
                e.side()
            } else {
                (e.raw().width / 2. - 0.4).max(0.)
            };
            out.lo = if e.side() != 0. {
                (out.hi - 0.6).max(0.)
            } else {
                0.
            };
        } else {
            let m = measured.unwrap();
            let n = m.wall.len() / 2;
            let u = clamp(
                s / if e.path().length() == 0. {
                    1.
                } else {
                    e.path().length()
                },
                0.,
                1.,
            ) * (n - 1) as f64;
            let i = (u.floor() as usize).min(n - 2);
            let f = u - i as f64;
            let k = if p.side > 0. { 0 } else { 1 };
            // Establish the same right-hand lanes as avoidance before a meeting.
            // A short footway crossing can be split on the tracks, with each
            // half recorded outwards. Waiting to share an edge is too late.
            if e.raw().hw == "footway" && ((1.2..2.).contains(&e.raw().width)
                || p.journey.passing > 0 && (2.0..=3.5).contains(&e.raw().width)) {
                room(out, &e, m, i, f, usize::from(!p.forward));
                let margin = if e.raw().width < 1.6 { 0.29 } else { 0.4 };
                if out.lo == 0. && out.hi >= margin {
                    out.sign = if p.forward { 1. } else { -1. };
                    return out.sign * (margin + p.lane * (out.hi - margin));
                }
            }
            room(out, &e, m, i, f, k);
            if e.side() != 0. && !out.pave {
                let lo = out.lo;
                let hi = out.hi;
                room(out, &e, m, i, f, 1 - k);
                if out.pave {
                    p.side = -p.side;
                    out.sign = p.side
                } else {
                    out.lo = lo;
                    out.hi = hi
                }
            }
        }
        out.sign * (out.lo + p.lane * (out.hi - out.lo))
    }
    pub(super) fn spot(&mut self, q: &Queries<'_>, p: &mut Person, ahead: f64) -> (f64, f64, f64) {
        Self::spot_using(q,p,ahead,|p,s|self.lane(q,p,s))
    }
    pub(super) fn spot_using(q:&Queries<'_>,p:&mut Person,ahead:f64,mut lane_at:impl FnMut(&mut Person,f64)->f64)->(f64,f64,f64){
        let station = p.station + if p.forward { ahead } else { -ahead };
        let point = p.edge.path().at(station);
        let mut lane = lane_at(p,station);
        let mut dodge = p.dodge;
        let nx = point.ang.sin();
        let ny = -point.ang.cos();
        let mut x = point.x + nx * (lane + dodge);
        let mut y = point.y + ny * (lane + dodge);
        for _ in 0..6 {
            if q.cell(x, y) == 0 {
                break;
            }
            if dodge.abs() > 0.05 {
                dodge *= 0.5
            } else {
                lane *= 0.6
            }
            x = point.x + nx * (lane + dodge);
            y = point.y + ny * (lane + dodge)
        }
        let [x, y] = q.walk_target(p, [x, y], [nx, ny], lane + dodge);
        (
            x,
            y,
            if p.forward {
                point.ang
            } else {
                point.ang + std::f64::consts::PI
            },
        )
    }
    /// Source anywhere(): the first edge at which the sequential `x -= length`
    /// goes negative. Remainders fall monotonically with edge order, so the
    /// retained running lengths locate that edge in O(log edges). The rounding
    /// gap between the two sums is at most edges*u*(x+3*total); a draw within
    /// the (much wider) slack below of either neighbouring boundary repeats
    /// Source's own scan, so the choice stays bit-identical, ties included.
    pub(super) fn unambiguous_edge(
        reach: &[f64],
        total_length: f64,
        x: f64,
        mut probe: impl FnMut() -> bool,
    ) -> Option<usize> {
        let n = reach.len();
        if x.is_finite() && total_length.is_finite() {
            let (mut lo, mut hi) = (0, n);
            while lo < hi {
                if !probe() {
                    return None;
                }
                let mid = (lo + hi) / 2;
                if reach[mid] > x { hi = mid } else { lo = mid + 1 }
            }
            let slack = (n as f64 + 2.) * 8. * f64::EPSILON * (x.abs() + 4. * total_length);
            if lo < n && x + slack < reach[lo] && (lo == 0 || reach[lo - 1] + slack < x) {
                return Some(lo);
            }
        }
        None
    }
    pub(super) fn anywhere(
        &self,
        q: &Queries<'_>,
        r: &mut dyn FnMut() -> f64,
    ) -> Option<Arc<WalkEdge>> {
        let mut x = q.random(r) * self.total_length;
        let n = self.indexed.len();
        if n == 0 {
            return None;
        }
        if !q.charge() {
            return None;
        }
        if let Some(i) = Self::unambiguous_edge(&self.reach, self.total_length, x, || q.charge()) {
            return Some(self.indexed[i].clone());
        }
        for e in &self.indexed {
            if !q.charge() {
                return None;
            }
            x -= e.path().length();
            if x < 0. {
                return Some(e.clone());
            }
        }
        self.indexed.first().cloned()
    }
    pub(super) fn place(
        &mut self,
        graph: &WalkGraph,
        q: &Queries<'_>,
        p: &mut Person,
        r: &mut dyn FnMut() -> f64,
    ) {
        p.journey = Default::default();
        if self.indoor(q, &p.edge, true) {
            let node = if p.station > p.edge.path().length() / 2. {
                &p.edge.raw().v
            } else {
                &p.edge.raw().u
            };
            for (e, forward) in graph.adjacent(node) {
                if !q.charge() {
                    break;
                }
                if Arc::ptr_eq(e, &p.edge) || self.indoor(q, e, true) {
                    continue;
                }
                p.edge = e.clone();
                p.forward = *forward;
                p.station = if *forward { 0. } else { e.path().length() };
                break;
            }
            for _ in 0..4 {
                if !self.indoor(q, &p.edge, true) {
                    break;
                }
                if let Some(e) = self.anywhere(q, r) {
                    p.edge = e;
                    p.station = q.random(r) * p.edge.path().length()
                } else {
                    if q.fault.get().is_none() {
                        q.fault.set(Some(Error::Invalid("no walkable edges")));
                    }
                    break;
                }
            }
        }
        p.stuck = 0.;
        p.cap = f64::INFINITY;
        p.dodge = 0.;
        p.dodge_to = 0.;
        let station = p.station;
        self.position_walker(q, p);
        if q.survey.is_none() && q.on_track(p) {
            self.place_on_pavement(q, p, station, &self.indexed);
        }
    }
    pub(super) fn past_corner(&mut self,q:&Queries<'_>,p:&mut Person,r:&mut dyn FnMut()->f64){
        p.stuck=0.;p.dodge=0.;p.dodge_to=0.;let station=p.station;
        for ahead in [1.,1.6,2.2]{p.station=clamp(station+if p.forward{ahead}else{-ahead},0.,p.edge.path().length());let point=self.spot(q,p,0.);if q.standing_room(p,point.0,point.1){p.x=point.0;p.y=point.1;return;}}
        p.station=station;p.pause=1.+q.random(r)*1.5;
    }
    pub(super) fn follow(&mut self, q: &Queries<'_>, p: &mut Person, dt: f64) {
        p.dodge += clamp(p.dodge_to - p.dodge, -1.5 * dt, 1.5 * dt);
        let point = self.spot(q, p, 1.2);
        let dx = point.0 - p.x;
        let dy = point.1 - p.y;
        let d = distance(dx, dy);
        let step = if p.pause > 0. {
            0.
        } else {
            d.min(p.speed.min(p.cap) * dt * clamp(d / 1.2, 0.7, 1.5))
        };
        let mut moved = step;
        if d > 0.01 && step > 0. {
            let mut nx = p.x + dx / d * step;
            let mut ny = p.y + dy / d * step;
            if q.blocked(nx, ny, 0.) && !q.blocked(p.x, p.y, 0.) {
                let on = self.spot(q, p, 0.);
                let bx = on.0 - p.x;
                let by = on.1 - p.y;
                let bd = distance(bx, by);
                let bd = if bd == 0. { 1. } else { bd };
                let k = (step.max(p.speed * dt * 2.) / bd).min(1.);
                nx = p.x + bx * k;
                ny = p.y + by * k;
                if q.blocked(nx, ny, 0.) {
                    nx = p.x + dx / d * step;
                    ny = p.y + dy / d * step;
                    if !q.blocked(nx, p.y, 0.) {
                        ny = p.y
                    } else if !q.blocked(p.x, ny, 0.) {
                        nx = p.x
                    } else {
                        nx = p.x;
                        ny = p.y
                    }
                }
                moved = distance(nx - p.x, ny - p.y);
            }
            p.stuck = if moved < step * 0.3 { p.stuck + dt } else { 0. };
            p.x = nx;
            p.y = ny;
        }
        p.pace = if dt > 0. { moved / dt } else { 0. };
        let want = if d > 0.05 { dy.atan2(dx) } else { point.2 };
        let off = (want - p.heading).sin().atan2((want - p.heading).cos());
        p.heading += clamp(off * (dt * 8.).min(1.), -5. * dt, 5. * dt);
    }
    pub(super) fn wait_at_crossing(&mut self, q: &Queries<'_>, p: &mut Person) -> bool {
        if self.single_file(q, p) { return true; }
        let edge = &p.edge;
        if p.station != (if p.forward { 0. } else { edge.path().length() })
            || edge.side() != 0. || edge.raw().bridge || edge.raw().tunnel
            || edge.raw().level.unwrap_or(0) != 0
            || !matches!(edge.raw().hw.as_str(), "footway" | "pedestrian" | "path")
        {
            return false;
        }
        let Some((signals, time)) = q.env.signals() else {
            return self.destinations.enabled && self.yield_to_traffic(q, p);
        };
        let point = edge.path().at(p.station);
        let direction = point.ang + if p.forward { 0. } else { std::f64::consts::PI };
        let Some(head) = signals.crossing([point.x, point.y], direction) else {
            return self.yield_to_traffic(q, p);
        };
        if q.leads_to_signal(p, head.point) {
            return self.yield_to_traffic(q, p);
        }
        let green = q.get(false, || Ok(signals.light(head.junction, head.phase, time)?
            == crate::signals::Light::Green));
        if green {
            self.walking.green_checks += 1;
        } else {
            self.walking.red_wait_steps += 1;
        }
        !green || self.yield_to_traffic(q, p)
    }

    // Re-evaluate the next two junctions on each choice. Only inspect the
    // resident graph and already measured interiors, never request more tiles.
    fn continuation(&mut self, graph: &WalkGraph, q: &Queries<'_>, origin: &str,
                    node: &str, edge: &WalkEdge, forward: bool) -> f64 {
        let end = |e: &WalkEdge, f: bool| if f { e.path().length() } else { 0. };
        let exit = if forward { &edge.raw().v } else { &edge.raw().u };
        let heading = edge.path().at(end(edge, forward)).ang;
        let mut best: f64 = 0.;
        let mut remaining = 24;
        for (next, dir) in graph.adjacent(exit) {
            if remaining == 0 || !q.charge() { break; }
            remaining -= 1;
            let far = if *dir { &next.raw().v } else { &next.raw().u };
            if far == node || far == origin || far == exit || self.indoor(q, next, false) {
                continue;
            }
            let angle = next.path().at(end(next, !dir)).ang;
            let alignment = (heading - angle).cos() * if forward == *dir { 1. } else { -1. };
            let mut score = 0.45 + 0.2 * alignment;
            for (last, f) in graph.adjacent(far) {
                if remaining == 0 || !q.charge() { break; }
                remaining -= 1;
                let to = if *f { &last.raw().v } else { &last.raw().u };
                if to != exit && to != node && to != origin && to != far && !self.indoor(q, last, false) {
                    score += 0.65;
                    break;
                }
            }
            best = best.max(score);
        }
        best
    }

    pub(super) fn turn(
        &mut self,
        graph: &WalkGraph,
        q: &Queries<'_>,
        p: &mut Person,
        r: &mut dyn FnMut() -> f64,
        pull: Option<&TurnPull<'_>>,
    ) {
        let node = if p.station > p.edge.path().length() / 2. {
            &p.edge.raw().v
        } else {
            &p.edge.raw().u
        };
        // Retained bounded candidates, exact adjacency order, no per-turn allocation.
        self.turn_opts.clear();
        // Keep offsets and weights. Evaluate pull once, in adjacency order.
        let mut total=0.;
        // Cloning the chosen edge is sufficient even with repeated endpoints.
        let adjacent = graph.adjacent(node);
        let origin = if node == &p.edge.raw().v { &p.edge.raw().u } else { &p.edge.raw().v };
        for (index, (e, forward)) in adjacent.iter().enumerate() {
            if !q.charge() {
                break;
            }
            if Arc::ptr_eq(e, &p.edge) || self.indoor(q, e, true) {
                continue;
            }
            if self.turn_opts.len() == self.limits.edges {
                q.fault.set(Some(Error::Limit("crowd turn candidates")));
                break;
            }
            let Ok(index) = u32::try_from(index) else {
                q.fault.set(Some(Error::Limit("crowd turn ordinal")));
                break;
            };
            let weight=if let Some(pull)=pull {
                match pull(e) {
                    Ok(value) if value.is_finite() && value>=0. => value.powf(1.75),
                    Ok(_) => {q.fault.set(Some(Error::Invalid("crowd turn pull")));return;}
                    Err(error) => {q.fault.set(Some(error));return;}
                }
            }else{1.};
            let weight = if adjacent.len() > 2 {
                let future = self.continuation(graph, q, origin, node, e, *forward);
                let entry = e.path().at(if *forward { 0. } else { e.path().length() });
                let straight = (p.edge.path().at(p.station).ang - entry.ang).cos()
                    * if p.forward == *forward { 1. } else { -1. };
                weight * (0.45 + future * (1. + 0.4 * straight))
            } else { weight };
            total+=weight;
            if !total.is_finite(){q.fault.set(Some(Error::Invalid("crowd turn total")));return;}
            self.turn_opts.push((index,weight));
        }
        let n = self.turn_opts.len();
        if n > 1 { self.walking.planned_turns += 1; }
        let mut x = q.random(r) * total;
        let mut k = 0;
        while k + 1 < n {
            x -= self.turn_opts[k].1;
            if x <= 0. {
                break;
            }
            k += 1;
        }
        if n > 1 && let Some(goal) = p.journey.goal
            && let Some(choice) = self.route_choice(graph, q, node, goal) {
            k = choice;
            self.walking.goal_turns += 1;
        }
        if n > 0 {
            let (e, fwd) = &adjacent[self.turn_opts[k].0 as usize];
            p.enter_edge(e.clone(), *fwd);
        } else {
            p.enter_edge(p.edge.clone(), !p.forward);
            p.pause = 0.6;
        }
        self.turn_opts.clear();
    }
}
fn room(out: &mut Room, e: &WalkEdge, m: &Sides, i: usize, f: f64, k: usize) {
    let wall = m.wall[2 * i + k] as f64 * (1. - f) + m.wall[2 * i + 2 + k] as f64 * f;
    let from = m.from[2 * i + k].max(m.from[2 * i + 2 + k]) as f64;
    let a = m.kerb[2 * i + k] as f64;
    let b = m.kerb[2 * i + 2 + k] as f64;
    let kerb = if a >= 0. && b >= 0. {
        a * (1. - f) + b * f
    } else if a.is_nan() || b.is_nan() {
        f64::NAN
    } else {
        a.max(b)
    };
    out.pave = false;
    if e.side() != 0. && kerb >= 0. && wall - kerb >= 1.1 {
        out.pave = true;
        out.lo = kerb + 0.4;
        out.hi = out.lo.max((wall - 0.35).min(kerb + 3.4));
    } else if e.side() != 0. {
        out.hi = e.side().min(wall - 0.45).max(0.);
        out.lo = (out.hi - 0.6).max(0.)
    } else {
        out.lo = 0.;
        let clearance = if e.raw().hw == "footway" && (1.2..1.6).contains(&e.raw().width) { 0.30 } else { 0.4 };
        out.hi = (e.raw().width / 2. - clearance).min(wall - clearance.min(0.35)).max(0.)
    }
    if from != 0. {
        out.lo = out.lo.max(from + 0.35);
        out.hi = out.hi.max(out.lo)
    }
}
fn e_budget<'a>(crowd: &'a Crowd, _edge: &WalkEdge) -> &'a crate::network::GraphBudget {
    &crowd.graph_budget
}

// Source fills in station order, so a newly filled nonnegative value is itself
// eligible for the following station. Keep that propagation and its left-first
// distance tie; monotone lookahead avoids rescanning an all-unknown row for
// every station. No additional storage, world queries or random draws.
fn fill_unknown_kerbs(q: &Queries<'_>, kerb: &mut [f32]) {
    let n = kerb.len() / 2;
    for side in 0..2 {
        let mut left = None;
        let mut right = 0;
        for i in 0..n {
            if !q.charge() { return; }
            let at = 2 * i + side;
            if !kerb[at].is_nan() {
                if kerb[at] >= 0. { left = Some(i); }
                continue;
            }
            if right <= i {
                right = i + 1;
                while right < n {
                    if !q.charge() { return; }
                    if kerb[2 * right + side] >= 0. { break; }
                    right += 1;
                }
            }
            let chosen = left.filter(|&j| right == n || i - j <= right - i)
                .or((right < n).then_some(right));
            kerb[at] = chosen.map_or(-1., |j| kerb[2 * j + side]);
            if kerb[at] >= 0. { left = Some(i); }
        }
    }
}

#[cfg(test)]
mod kerb_tests {
    use super::*;
    struct Unqueried;
    impl Environment for Unqueried {
        fn cell(&self, _: f64, _: f64) -> Result<u8, Error> { panic!("fill must not query geometry") }
        fn fence(&self, _: f64, _: f64, _: f64, _: f64) -> Result<bool, Error> { panic!("fill must not query fences") }
        fn road(&self, _: f64, _: f64) -> Result<Option<bool>, Error> { panic!("fill must not query roads") }
        fn obstacles(&self, _: f64, _: f64, _: f64, _: &mut dyn FnMut(Obstruction)) -> Result<(), Error> { panic!("fill must not query actors") }
    }
    fn source_fill(row: &mut [f32]) {
        let n = row.len() / 2;
        for k in 0..2 {
            for i in 0..n {
                if !row[2 * i + k].is_nan() { continue; }
                let mut value = -1.;
                for j in 1..n {
                    let a = if i >= j { row[2 * (i - j) + k] } else { f32::NAN };
                    let b = if i + j < n { row[2 * (i + j) + k] } else { f32::NAN };
                    if a >= 0. { value = a; break; }
                    if b >= 0. { value = b; break; }
                    if j > i && i + j >= n { break; }
                }
                row[2 * i + k] = value;
            }
        }
    }
    #[test]
    fn source_unknown_kerbs_keep_in_place_propagation_ties_and_linear_work() {
        let choices = [f32::NAN, -1., -0., 0.25, 2.];
        // Both independently filled sides, including Source's explicit no-pave
        // stations and the signed-zero bits of copied authored measurements.
        for code in 0usize..choices.len().pow(6) {
            let mut code = code;
            let mut actual = [0.; 12];
            for i in 0..6 {
                actual[2 * i] = choices[code % choices.len()];
                actual[2 * i + 1] = choices[(code + i) % choices.len()];
                code /= choices.len();
            }
            let mut expected = actual;
            source_fill(&mut expected);
            let q = Queries::new(&Unqueried, 100);
            fill_unknown_kerbs(&q, &mut actual);
            assert_eq!(q.fault.get(), None);
            assert!(100 - q.left.get() <= 24);
            assert_eq!(actual.map(f32::to_bits), expected.map(f32::to_bits));
        }
        let mut footway = [f32::NAN; 1024];
        let q = Queries::new(&Unqueried, 2048);
        fill_unknown_kerbs(&q, &mut footway);
        assert_eq!(q.fault.get(), None);
        assert!(footway.into_iter().all(|v| v == -1.));
        assert!(2048 - q.left.get() <= 2048);
        let q = Queries::new(&Unqueried, 0);
        fill_unknown_kerbs(&q, &mut [f32::NAN; 4]);
        assert_eq!(q.fault.get(), Some(Error::Limit("crowd step work")));
    }
}
