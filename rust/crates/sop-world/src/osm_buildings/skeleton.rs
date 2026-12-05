//! Source map/skeleton.ts wavefront, with indexed corners instead of cyclic JS
//! objects. Event order, tie rules, source flat-roof fallback and covered-area
//! validation stay unchanged. Allocation/work refusal is distinct from fallback.
use super::Work;
use anyhow::{Context, Result, ensure};
use std::{collections::BTreeMap, mem::size_of};
const EPS: f64 = 1e-6;
const RATE: f64 = 1e-9;
const ANTI: f64 = 1e-14;
const JOIN: f64 = 1e-5;
const MOST: usize = 1200;
#[derive(Clone, Copy)]
struct Edge {
    d: [f64; 2],
    n: [f64; 2],
    c: f64,
    ends: [usize; 2],
}
#[derive(Clone, Copy)]
struct Corner {
    left: usize,
    right: usize,
    p: [f64; 2],
    time: f64,
    velocity: [f64; 2],
    prev: usize,
    next: usize,
    from: usize,
    alive: bool,
    reflex: bool,
    fast: bool,
}
pub(super) struct Skeleton {
    pub vertices: Vec<[f64; 3]>,
    pub polygons: Vec<Vec<usize>>,
}
struct Wave {
    edges: Vec<Edge>,
    nodes: Vec<[f64; 3]>,
    corners: Vec<Corner>,
    live: Vec<usize>,
    arcs: Vec<[usize; 4]>,
}
fn reserve<T>(n: usize) -> Result<Vec<T>> {
    let mut v = Vec::new();
    v.try_reserve_exact(n)?;
    Ok(v)
}
fn push<T>(v: &mut Vec<T>, x: T) -> Result<usize> {
    ensure!(v.len() < v.capacity(), "OSM source skeleton paid storage");
    let i = v.len();
    v.push(x);
    Ok(i)
}
impl Wave {
    fn node(&mut self, p: [f64; 2], t: f64) -> Result<usize> {
        push(&mut self.nodes, [p[0], p[1], t])
    }
    fn corner(
        &mut self,
        left: usize,
        right: usize,
        p: [f64; 2],
        time: f64,
        from: usize,
    ) -> Result<usize> {
        let a = self.edges[left];
        let b = self.edges[right];
        let s = [a.n[0] + b.n[0], a.n[1] + b.n[1]];
        let s2 = s[0] * s[0] + s[1] * s[1];
        let fast = s2 < ANTI;
        let i = push(
            &mut self.corners,
            Corner {
                left,
                right,
                p,
                time,
                from,
                fast,
                alive: true,
                velocity: if fast {
                    [0., 0.]
                } else {
                    [2. * s[0] / s2, 2. * s[1] / s2]
                },
                reflex: !fast && a.d[0] * b.d[1] - a.d[1] * b.d[0] < -RATE,
                prev: usize::MAX,
                next: usize::MAX,
            },
        )?;
        push(&mut self.live, i)?;
        Ok(i)
    }
    fn link(&mut self, a: usize, b: usize) {
        self.corners[a].next = b;
        self.corners[b].prev = a;
    }
    fn arc(&mut self, a: usize, b: usize, left: usize, right: usize) -> Result<()> {
        if a != b {
            push(&mut self.arcs, [a, b, left, right])?;
        }
        Ok(())
    }
    fn end(&mut self, i: usize, at: usize) -> Result<()> {
        let c = self.corners[i];
        self.arc(c.from, at, c.left, c.right)?;
        self.corners[i].alive = false;
        Ok(())
    }
    fn at(&self, i: usize, t: f64) -> [f64; 2] {
        let c = self.corners[i];
        [
            c.p[0] + (t - c.time) * c.velocity[0],
            c.p[1] + (t - c.time) * c.velocity[1],
        ]
    }
    fn collapse(&mut self, u: usize, t: f64) -> Result<()> {
        let a = self.corners[u];
        let w = a.next;
        let b = self.corners[w];
        let p = self.at(u, t);
        let q = self.at(w, t);
        let p = [(p[0] + q[0]) / 2., (p[1] + q[1]) / 2.];
        let at = self.node(p, t)?;
        self.end(u, at)?;
        self.end(w, at)?;
        let c = self.corner(a.left, b.right, p, t, at)?;
        self.link(a.prev, c);
        self.link(c, b.next);
        Ok(())
    }
    fn tidy(&mut self, t: f64, work: &mut Work<'_>) -> Result<bool> {
        let limit = 20 * self.edges.len() + 100;
        for guard in 0..=limit + 1 {
            if guard > limit {
                return Ok(false);
            }
            let mut changed = false;
            let mut index = 0;
            // JS for-of visits corners appended by collapse in this same pass.
            while index < self.live.len() {
                work.take(1)?;
                let u = self.live[index];
                index += 1;
                let a = self.corners[u];
                if !a.alive {
                    continue;
                }
                let w = a.next;
                let b = self.corners[w];
                if w == u {
                    let at = self.node(self.at(u, t), t)?;
                    self.end(u, at)?;
                    changed = true;
                    continue;
                }
                if b.next == u {
                    let at = self.node(self.at(u, t), t)?;
                    let bt = self.node(self.at(w, t), t)?;
                    self.end(u, at)?;
                    self.end(w, bt)?;
                    self.arc(at, bt, a.left, a.right)?;
                    changed = true;
                    continue;
                }
                let p = self.at(u, t);
                let q = self.at(w, t);
                if (q[0] - p[0]).hypot(q[1] - p[1]) <= EPS {
                    self.collapse(u, t)?;
                    changed = true;
                }
            }
            if changed {
                self.live.retain(|i| self.corners[*i].alive);
                continue;
            }
            let Some(m) = self.live.iter().copied().find(|i| {
                let c = self.corners[*i];
                c.alive && c.fast
            }) else {
                return Ok(true);
            };
            let a = self.corners[m];
            let p = a.prev;
            let q = a.next;
            let px = self.at(p, t);
            let qx = self.at(q, t);
            if (px[0] - a.p[0]).hypot(px[1] - a.p[1]) <= (qx[0] - a.p[0]).hypot(qx[1] - a.p[1]) {
                let before = self.corners[p];
                let at = self.node(px, t)?;
                self.end(m, at)?;
                self.end(p, at)?;
                let c = self.corner(before.left, a.right, px, t, at)?;
                self.link(before.prev, c);
                self.link(c, q);
            } else {
                let after = self.corners[q];
                let at = self.node(qx, t)?;
                self.end(m, at)?;
                self.end(q, at)?;
                let c = self.corner(a.left, after.right, qx, t, at)?;
                self.link(c, after.next);
                self.link(p, c);
            }
            self.live.retain(|i| self.corners[*i].alive);
        }
        unreachable!()
    }
}
fn find(same: &mut [usize], mut i: usize) -> usize {
    while same[i] != i {
        same[i] = same[same[i]];
        i = same[i];
    }
    i
}
/// Source rings are normalized outer CCW and holes CW by the building builder.
pub(super) fn build(rings: &[Vec<[f64; 2]>], work: &mut Work<'_>) -> Result<Option<Skeleton>> {
    let Some(first) = rings.first().and_then(|r| r.first()).copied() else {
        return Ok(None);
    };
    let offered = rings.iter().map(Vec::len).sum::<usize>();
    // Source MOST is tested after duplicate-corner removal. Reserve the offered
    // normalization first; no count clipping or substitute polygon is introduced.
    work.phase(
        offered
            .checked_mul(32)
            .context("OSM skeleton rings overflow")?,
    )?;
    let mut normalized = reserve::<Vec<[f64; 2]>>(rings.len())?;
    let mut n = 0usize;
    for (r, ring) in rings.iter().enumerate() {
        let mut pts: Vec<[f64; 2]> = reserve(ring.len())?;
        for [px, py] in ring {
            work.take(1)?;
            let p = [px - first[0], py - first[1]];
            if !p.into_iter().all(f64::is_finite) {
                return Ok(None);
            }
            if pts
                .last()
                .is_some_and(|q| (p[0] - q[0]).hypot(p[1] - q[1]) <= EPS)
            {
                continue;
            }
            pts.push(p);
        }
        while pts.len() > 1
            && (pts[0][0] - pts[pts.len() - 1][0]).hypot(pts[0][1] - pts[pts.len() - 1][1]) <= EPS
        {
            pts.pop();
        }
        if pts.len() < 3 {
            if r == 0 {
                return Ok(None);
            }
            continue;
        }
        n = n
            .checked_add(pts.len())
            .context("OSM skeleton corner count")?;
        normalized.push(pts);
    }
    if n > MOST {
        return Ok(None);
    }
    let steps = 20 * n + 100;
    let corner_cap = 2 * n + 3 * steps + 16;
    let node_cap = 6 * n + 4 * steps + 32;
    let arc_cap = 2 * corner_cap;
    let phase = offered * 32
        + n * (size_of::<Edge>() + size_of::<Vec<[usize; 2]>>() + 32)
        + corner_cap * (size_of::<Corner>() + 8)
        + node_cap * (24 + 24 + 8 * 4 + 132)
        + arc_cap * (32 + 16 * 2 + 1)
        + 4096;
    work.phase(phase)?;
    let mut wave = Wave {
        edges: reserve(n)?,
        nodes: reserve(node_cap)?,
        corners: reserve(corner_cap)?,
        live: reserve(corner_cap)?,
        arcs: reserve(arc_cap)?,
    };
    let mut order = reserve(n)?;
    let mut area = 0.;
    for pts in &normalized {
        let e0 = wave.edges.len();
        let n0 = wave.nodes.len();
        let m = pts.len();
        for i in 0..m {
            let p = pts[i];
            let q = pts[(i + 1) % m];
            let len = (q[0] - p[0]).hypot(q[1] - p[1]);
            let d = [(q[0] - p[0]) / len, (q[1] - p[1]) / len];
            let normal = [-d[1], d[0]];
            wave.edges.push(Edge {
                d,
                n: normal,
                c: (-(q[1] - p[1]) * p[0] + (q[0] - p[0]) * p[1]) / len,
                ends: [n0 + i, n0 + (i + 1) % m],
            });
            wave.node(p, 0.)?;
            order.push(e0 + (i + m - 1) % m);
            area += (p[0] * q[1] - q[0] * p[1]) / 2.;
        }
        let c0 = wave.corners.len();
        for (i, p) in pts.iter().enumerate() {
            wave.corner(e0 + (i + m - 1) % m, e0 + i, *p, 0., n0 + i)?;
        }
        for i in 0..m {
            wave.link(c0 + i, c0 + (i + 1) % m);
        }
    }
    drop(normalized);
    if area <= EPS {
        return Ok(None);
    }
    let own = wave.nodes.len();
    let mut t = 0.;
    if !wave.tidy(t, work)? {
        return Ok(None);
    }
    let mut step = 0;
    while !wave.live.is_empty() {
        if step > steps {
            return Ok(None);
        }
        step += 1;
        let mut best = f64::INFINITY;
        let mut hit = None;
        let mut onto = None;
        for &u in &wave.live {
            work.take(1)?;
            let a = wave.corners[u];
            let w = a.next;
            let b = wave.corners[w];
            let e = wave.edges[a.right];
            let rate =
                e.d[0] * (b.velocity[0] - a.velocity[0]) + e.d[1] * (b.velocity[1] - a.velocity[1]);
            if rate > -RATE {
                continue;
            }
            let p = wave.at(u, t);
            let q = wave.at(w, t);
            let len = e.d[0] * (q[0] - p[0]) + e.d[1] * (q[1] - p[1]);
            let at = t + len.max(0.) / -rate;
            if at < best {
                best = at;
                hit = Some(u);
            }
        }
        for &v in &wave.live {
            let c = wave.corners[v];
            if !c.reflex {
                continue;
            }
            let vp = wave.at(v, t);
            for &a in &wave.live {
                work.take(1)?;
                let ac = wave.corners[a];
                let b = ac.next;
                let e = wave.edges[ac.right];
                if a == v || b == v || ac.right == c.left || ac.right == c.right {
                    continue;
                }
                let rate = e.n[0] * c.velocity[0] + e.n[1] * c.velocity[1] - 1.;
                if rate > -RATE {
                    continue;
                }
                let gap = e.n[0] * vp[0] + e.n[1] * vp[1] - e.c - t;
                if gap < -EPS {
                    continue;
                }
                let at = t + gap.max(0.) / -rate;
                if at >= best {
                    continue;
                }
                let ap = wave.at(a, at);
                let bp = wave.at(b, at);
                let p = wave.at(v, at);
                let s = e.d[0] * (p[0] - ap[0]) + e.d[1] * (p[1] - ap[1]);
                let len = e.d[0] * (bp[0] - ap[0]) + e.d[1] * (bp[1] - ap[1]);
                if s < -EPS || s > len + EPS {
                    continue;
                }
                let there = if s <= EPS {
                    Some(a)
                } else if s >= len - EPS {
                    Some(b)
                } else {
                    None
                };
                if there.is_some_and(|i| {
                    let d = wave.corners[i];
                    c.time >= at - EPS && d.time >= at - EPS && c.from >= own && d.from >= own
                }) {
                    continue;
                }
                best = at;
                hit = Some(v);
                onto = Some(a);
            }
        }
        let Some(v) = hit else {
            return Ok(None);
        };
        t = t.max(best);
        if let Some(a) = onto {
            let c = wave.corners[v];
            let ac = wave.corners[a];
            let p = wave.at(v, t);
            let at = wave.node(p, t)?;
            wave.end(v, at)?;
            let c1 = wave.corner(c.left, ac.right, p, t, at)?;
            let c2 = wave.corner(ac.right, c.right, p, t, at)?;
            wave.link(c.prev, c1);
            wave.link(c1, ac.next);
            wave.link(a, c2);
            wave.link(c2, c.next);
        } else {
            wave.collapse(v, t)?;
        }
        wave.live.retain(|i| wave.corners[*i].alive);
        if !wave.tidy(t, work)? {
            return Ok(None);
        }
    }
    let count = wave.nodes.len();
    let mut same = reserve(count)?;
    same.extend(0..count);
    let mut sorted = reserve(count)?;
    sorted.extend(0..count);
    sorted.sort_by(|a, b| wave.nodes[*a][0].total_cmp(&wave.nodes[*b][0]));
    for i in 0..count {
        let a = sorted[i];
        let mut j = i + 1;
        while j < count && wave.nodes[sorted[j]][0] - wave.nodes[a][0] <= JOIN {
            work.take(1)?;
            let b = sorted[j];
            if (wave.nodes[b][1] - wave.nodes[a][1]).abs() <= JOIN
                && (wave.nodes[b][2] - wave.nodes[a][2]).abs() <= 1e-3
            {
                let fa = find(&mut same, a);
                let fb = find(&mut same, b);
                same[fb] = fa;
            }
            j += 1;
        }
    }
    let mut counts = vec![0usize; n];
    for &[a, b, left, right] in &wave.arcs {
        let fa = find(&mut same, a);
        let fb = find(&mut same, b);
        if fa != fb {
            counts[left] += 1;
            if right != left {
                counts[right] += 1;
            }
        }
    }
    let mut beside = reserve::<Vec<[usize; 2]>>(n)?;
    for count in counts {
        beside.push(reserve(count)?);
    }
    for &[a, b, left, right] in &wave.arcs {
        let fa = find(&mut same, a);
        let fb = find(&mut same, b);
        if fa != fb {
            beside[left].push([fa, fb]);
            if right != left {
                beside[right].push([fa, fb]);
            }
        }
    }
    let mut index = BTreeMap::new();
    let mut vertices = reserve(count)?;
    let mut polygons = reserve(n)?;
    fn vertex(
        node: usize,
        index: &mut BTreeMap<usize, usize>,
        vertices: &mut Vec<[f64; 3]>,
        nodes: &[[f64; 3]],
        origin: [f64; 2],
    ) -> usize {
        if let Some(&v) = index.get(&node) {
            v
        } else {
            let i = vertices.len();
            index.insert(node, i);
            let p = nodes[node];
            vertices.push([p[0] + origin[0], p[1] + origin[1], p[2]]);
            i
        }
    }
    for e in &wave.edges {
        vertex(
            find(&mut same, e.ends[0]),
            &mut index,
            &mut vertices,
            &wave.nodes,
            first,
        );
    }
    let mut covered = 0.;
    for e in order {
        let edge = wave.edges[e];
        let start = find(&mut same, edge.ends[0]);
        let finish = find(&mut same, edge.ends[1]);
        let sides = &beside[e];
        let mut used = vec![false; sides.len()];
        let mut ring = reserve(sides.len() + 2)?;
        ring.push(finish);
        let mut at = finish;
        let mut before = start;
        while at != start {
            work.take(1)?;
            let mut pick = None;
            let mut to = usize::MAX;
            let mut turn = f64::NEG_INFINITY;
            for (i, [a, b]) in sides.iter().copied().enumerate() {
                work.take(1)?;
                if used[i] || (a != at && b != at) {
                    continue;
                }
                let other = if a == at { b } else { a };
                let p = wave.nodes[at];
                let q = wave.nodes[before];
                let r = wave.nodes[other];
                let u = [p[0] - q[0], p[1] - q[1]];
                let v = [r[0] - p[0], r[1] - p[1]];
                let angle = (u[0] * v[1] - u[1] * v[0]).atan2(u[0] * v[0] + u[1] * v[1]);
                if angle > turn {
                    turn = angle;
                    pick = Some(i);
                    to = other;
                }
            }
            let Some(pick) = pick else {
                return Ok(None);
            };
            used[pick] = true;
            before = at;
            at = to;
            ensure!(
                ring.len() < ring.capacity(),
                "OSM skeleton slope paid chain"
            );
            ring.push(at);
        }
        if ring.len() < 3 {
            return Ok(None);
        }
        let mut a2 = 0.;
        for i in 0..ring.len() {
            let p = wave.nodes[ring[i]];
            let q = wave.nodes[ring[(i + 1) % ring.len()]];
            a2 += p[0] * q[1] - q[0] * p[1];
        }
        if a2 < -EPS {
            return Ok(None);
        }
        covered += a2 / 2.;
        let mut polygon = reserve(ring.len())?;
        for node in ring {
            polygon.push(vertex(node, &mut index, &mut vertices, &wave.nodes, first));
        }
        polygons.push(polygon);
    }
    if (covered - area).abs() > 1e-6 * area + 1e-6 {
        return Ok(None);
    }
    Ok(Some(Skeleton { vertices, polygons }))
}
