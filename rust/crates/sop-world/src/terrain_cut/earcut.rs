// Earcut 3.0.2 (the reference three.js version), with an arena instead of object
// links. Small terrain arrangements use the ordinary ear predicate; the optional
// z-order search only accelerates that predicate and does not change ear choices.
/*
ISC License

Copyright (c) 2024, Mapbox
Copyright (c) 2026, Mapbox (bundled reference)

Permission to use, copy, modify, and/or distribute this software for any purpose
with or without fee is hereby granted, provided that the above copyright notice
and this permission notice appear in all copies.

THE SOFTWARE IS PROVIDED "AS IS" AND THE AUTHOR DISCLAIMS ALL WARRANTIES WITH
REGARD TO THIS SOFTWARE INCLUDING ALL IMPLIED WARRANTIES OF MERCHANTABILITY AND
FITNESS. IN NO EVENT SHALL THE AUTHOR BE LIABLE FOR ANY SPECIAL, DIRECT,
INDIRECT, OR CONSEQUENTIAL DAMAGES OR ANY DAMAGES WHATSOEVER RESULTING FROM LOSS
OF USE, DATA OR PROFITS, WHETHER IN AN ACTION OF CONTRACT, NEGLIGENCE OR OTHER
TORTIOUS ACTION, ARISING OUT OF OR IN CONNECTION WITH THE USE OR PERFORMANCE OF
THIS SOFTWARE.
*/
use anyhow::{Result, ensure};
#[derive(Clone, Copy)]
struct Node {
    i: usize,
    p: [f64; 2],
    prev: usize,
    next: usize,
    steiner: bool,
}
struct Cutter {
    n: Vec<Node>,
    triangles: Vec<usize>,
    budget: usize,
}
fn area(p: [f64; 2], q: [f64; 2], r: [f64; 2]) -> f64 {
    (q[1] - p[1]) * (r[0] - q[0]) - (q[0] - p[0]) * (r[1] - q[1])
}
fn point_in(a: [f64; 2], b: [f64; 2], c: [f64; 2], p: [f64; 2]) -> bool {
    (c[0] - p[0]) * (a[1] - p[1]) >= (a[0] - p[0]) * (c[1] - p[1])
        && (a[0] - p[0]) * (b[1] - p[1]) >= (b[0] - p[0]) * (a[1] - p[1])
        && (b[0] - p[0]) * (c[1] - p[1]) >= (c[0] - p[0]) * (b[1] - p[1])
}
fn on(p: [f64; 2], q: [f64; 2], r: [f64; 2]) -> bool {
    q[0] <= p[0].max(r[0])
        && q[0] >= p[0].min(r[0])
        && q[1] <= p[1].max(r[1])
        && q[1] >= p[1].min(r[1])
}
fn sign(x: f64) -> i8 {
    if x > 0. {
        1
    } else if x < 0. {
        -1
    } else {
        0
    }
}
fn intersects(p: [f64; 2], q: [f64; 2], r: [f64; 2], s: [f64; 2]) -> bool {
    let (o1, o2, o3, o4) = (
        sign(area(p, q, r)),
        sign(area(p, q, s)),
        sign(area(r, s, p)),
        sign(area(r, s, q)),
    );
    (o1 != o2 && o3 != o4)
        || (o1 == 0 && on(p, r, q))
        || (o2 == 0 && on(p, s, q))
        || (o3 == 0 && on(r, p, s))
        || (o4 == 0 && on(r, q, s))
}
impl Cutter {
    fn tick(&mut self) -> Result<()> {
        ensure!(self.budget > 0, "terrain triangulation exceeds work budget");
        self.budget -= 1;
        Ok(())
    }
    fn node(&mut self, i: usize, p: [f64; 2]) -> usize {
        let id = self.n.len();
        self.n.push(Node {
            i,
            p,
            prev: id,
            next: id,
            steiner: false,
        });
        id
    }
    fn insert(&mut self, i: usize, p: [f64; 2], last: Option<usize>) -> usize {
        let id = self.node(i, p);
        if let Some(last) = last {
            let next = self.n[last].next;
            self.n[id].prev = last;
            self.n[id].next = next;
            self.n[next].prev = id;
            self.n[last].next = id;
        }
        id
    }
    fn remove(&mut self, p: usize) {
        let n = self.n[p];
        self.n[n.next].prev = n.prev;
        self.n[n.prev].next = n.next;
    }
    fn ring(
        &mut self,
        data: &[[f64; 2]],
        start: usize,
        end: usize,
        clockwise: bool,
    ) -> Option<usize> {
        if start >= end {
            return None;
        }
        let mut sum = 0.;
        let mut j = end - 1;
        for i in start..end {
            sum += (data[j][0] - data[i][0]) * (data[i][1] + data[j][1]);
            j = i;
        }
        let mut last = None;
        if clockwise == (sum > 0.) {
            for (i, &p) in data.iter().enumerate().take(end).skip(start) {
                last = Some(self.insert(i, p, last));
            }
        } else {
            for i in (start..end).rev() {
                last = Some(self.insert(i, data[i], last));
            }
        }
        let mut last = last.unwrap();
        if self.n[last].p == self.n[self.n[last].next].p {
            self.remove(last);
            last = self.n[last].next;
        }
        Some(last)
    }
    fn a(&self, p: usize, q: usize, r: usize) -> f64 {
        area(self.n[p].p, self.n[q].p, self.n[r].p)
    }
    fn filter(&mut self, start: usize, end: Option<usize>) -> Result<usize> {
        let mut end = end.unwrap_or(start);
        let mut p = start;
        loop {
            self.tick()?;
            let n = self.n[p];
            let again = !n.steiner && (n.p == self.n[n.next].p || self.a(n.prev, p, n.next) == 0.);
            if again {
                self.remove(p);
                p = n.prev;
                end = p;
                if p == self.n[p].next {
                    break;
                }
            } else {
                p = n.next;
            }
            if !again && p == end {
                break;
            }
        }
        Ok(end)
    }
    fn ear(&mut self, b: usize) -> Result<bool> {
        let a = self.n[b].prev;
        let c = self.n[b].next;
        if self.a(a, b, c) >= 0. {
            return Ok(false);
        }
        let (ap, bp, cp) = (self.n[a].p, self.n[b].p, self.n[c].p);
        let lo = [ap[0].min(bp[0]).min(cp[0]), ap[1].min(bp[1]).min(cp[1])];
        let hi = [ap[0].max(bp[0]).max(cp[0]), ap[1].max(bp[1]).max(cp[1])];
        let mut p = self.n[c].next;
        while p != a {
            self.tick()?;
            let n = self.n[p];
            let q = n.p;
            if q[0] >= lo[0]
                && q[0] <= hi[0]
                && q[1] >= lo[1]
                && q[1] <= hi[1]
                && q != ap
                && point_in(ap, bp, cp, q)
                && self.a(n.prev, p, n.next) >= 0.
            {
                return Ok(false);
            }
            p = n.next;
        }
        Ok(true)
    }
    fn local(&self, a: usize, b: usize) -> bool {
        let n = self.n[a];
        if self.a(n.prev, a, n.next) < 0. {
            self.a(a, b, n.next) >= 0. && self.a(a, n.prev, b) >= 0.
        } else {
            self.a(a, b, n.prev) < 0. || self.a(a, n.next, b) < 0.
        }
    }
    fn split(&mut self, a: usize, b: usize) -> usize {
        let (an, bp) = (self.n[a].next, self.n[b].prev);
        let a2 = self.node(self.n[a].i, self.n[a].p);
        let b2 = self.node(self.n[b].i, self.n[b].p);
        self.n[a].next = b;
        self.n[b].prev = a;
        self.n[a2].next = an;
        self.n[an].prev = a2;
        self.n[b2].next = a2;
        self.n[a2].prev = b2;
        self.n[bp].next = b2;
        self.n[b2].prev = bp;
        b2
    }
    fn bridge(&mut self, hole: usize, outer: usize) -> Result<Option<usize>> {
        let [hx, hy] = self.n[hole].p;
        let mut qx = f64::NEG_INFINITY;
        let mut m = None;
        let mut p = outer;
        if self.n[hole].p == self.n[p].p {
            return Ok(Some(p));
        }
        loop {
            self.tick()?;
            let a = self.n[p];
            let b = self.n[a.next];
            if self.n[hole].p == b.p {
                return Ok(Some(a.next));
            }
            if hy <= a.p[1] && hy >= b.p[1] && a.p[1] != b.p[1] {
                let x = a.p[0] + (hy - a.p[1]) * (b.p[0] - a.p[0]) / (b.p[1] - a.p[1]);
                if x <= hx && x > qx {
                    qx = x;
                    m = Some(if a.p[0] < b.p[0] { p } else { a.next });
                    if x == hx {
                        return Ok(m);
                    }
                }
            }
            p = a.next;
            if p == outer {
                break;
            }
        }
        let Some(mut m) = m else {
            return Ok(None);
        };
        let stop = m;
        let [mx, my] = self.n[m].p;
        let mut tan_min = f64::INFINITY;
        p = m;
        loop {
            self.tick()?;
            let [px, py] = self.n[p].p;
            if hx >= px
                && px >= mx
                && hx != px
                && point_in(
                    [if hy < my { hx } else { qx }, hy],
                    [mx, my],
                    [if hy < my { qx } else { hx }, hy],
                    [px, py],
                )
            {
                let tan = (hy - py).abs() / (hx - px);
                let sector = self.a(self.n[m].prev, m, self.n[p].prev) < 0.
                    && self.a(self.n[p].next, m, self.n[m].next) < 0.;
                if self.local(p, hole)
                    && (tan < tan_min
                        || (tan == tan_min
                            && (px > self.n[m].p[0] || (px == self.n[m].p[0] && sector))))
                {
                    m = p;
                    tan_min = tan;
                }
            }
            p = self.n[p].next;
            if p == stop {
                break;
            }
        }
        Ok(Some(m))
    }
    fn diagonal(&mut self, a: usize, b: usize) -> Result<bool> {
        if self.n[self.n[a].next].i == self.n[b].i || self.n[self.n[a].prev].i == self.n[b].i {
            return Ok(false);
        }
        let (ap, bp) = (self.n[a].p, self.n[b].p);
        let centre = [(ap[0] + bp[0]) / 2., (ap[1] + bp[1]) / 2.];
        let mut inside = false;
        let mut p = a;
        loop {
            self.tick()?;
            let n = self.n[p];
            let q = self.n[n.next];
            if n.i != self.n[a].i
                && q.i != self.n[a].i
                && n.i != self.n[b].i
                && q.i != self.n[b].i
                && intersects(n.p, q.p, ap, bp)
            {
                return Ok(false);
            }
            if (n.p[1] > centre[1]) != (q.p[1] > centre[1])
                && q.p[1] != n.p[1]
                && centre[0] < (q.p[0] - n.p[0]) * (centre[1] - n.p[1]) / (q.p[1] - n.p[1]) + n.p[0]
            {
                inside = !inside;
            }
            p = n.next;
            if p == a {
                break;
            }
        }
        Ok((self.local(a, b)
            && self.local(b, a)
            && inside
            && (self.a(self.n[a].prev, a, self.n[b].prev) != 0.
                || self.a(a, self.n[b].prev, b) != 0.))
            || (ap == bp
                && self.a(self.n[a].prev, a, self.n[a].next) > 0.
                && self.a(self.n[b].prev, b, self.n[b].next) > 0.))
    }
    fn cure(&mut self, mut start: usize) -> Result<usize> {
        let mut p = start;
        loop {
            self.tick()?;
            let a = self.n[p].prev;
            let pn = self.n[p].next;
            let b = self.n[pn].next;
            if self.n[a].p != self.n[b].p
                && intersects(self.n[a].p, self.n[p].p, self.n[pn].p, self.n[b].p)
                && self.local(a, b)
                && self.local(b, a)
            {
                self.triangles
                    .extend([self.n[a].i, self.n[p].i, self.n[b].i]);
                self.remove(p);
                self.remove(pn);
                p = b;
                start = b;
            }
            p = self.n[p].next;
            if p == start {
                break;
            }
        }
        self.filter(p, None)
    }
    fn cut(&mut self, mut ear: usize, pass: u8, depth: usize) -> Result<()> {
        ensure!(
            depth <= 128,
            "terrain triangulation recursion exceeds budget"
        );
        let mut stop = ear;
        while self.n[ear].prev != self.n[ear].next {
            self.tick()?;
            let prev = self.n[ear].prev;
            let next = self.n[ear].next;
            if self.ear(ear)? {
                self.triangles
                    .extend([self.n[prev].i, self.n[ear].i, self.n[next].i]);
                self.remove(ear);
                ear = self.n[next].next;
                stop = ear;
                continue;
            }
            ear = next;
            if ear != stop {
                continue;
            }
            if pass == 0 {
                let start = self.filter(ear, None)?;
                self.cut(start, 1, depth + 1)?;
            } else if pass == 1 {
                let start = self.filter(ear, None)?;
                let start = self.cure(start)?;
                self.cut(start, 2, depth + 1)?;
            } else {
                let mut a = ear;
                'split: loop {
                    let mut b = self.n[self.n[a].next].next;
                    while b != self.n[a].prev {
                        self.tick()?;
                        if self.n[a].i != self.n[b].i && self.diagonal(a, b)? {
                            let c = self.split(a, b);
                            let a = self.filter(a, Some(self.n[a].next))?;
                            let c = self.filter(c, Some(self.n[c].next))?;
                            self.cut(a, 0, depth + 1)?;
                            self.cut(c, 0, depth + 1)?;
                            break 'split;
                        }
                        b = self.n[b].next;
                    }
                    a = self.n[a].next;
                    if a == ear {
                        break;
                    }
                }
            }
            break;
        }
        Ok(())
    }
}
pub(crate) fn triangulate(data: &[[f64; 2]], holes: &[usize]) -> Result<Vec<usize>> {
    ensure!(
        data.len() <= 65_536 && data.iter().flatten().all(|v| v.is_finite()),
        "invalid terrain triangulation vertices"
    );
    ensure!(
        holes.windows(2).all(|h| h[0] < h[1]) && holes.iter().all(|&h| h > 0 && h < data.len()),
        "invalid terrain triangulation holes"
    );
    let mut c = Cutter {
        n: Vec::with_capacity(data.len() + holes.len() * 2),
        triangles: Vec::new(),
        budget: 8_000_000,
    };
    let Some(mut outer) = c.ring(data, 0, holes.first().copied().unwrap_or(data.len()), true)
    else {
        return Ok(Vec::new());
    };
    if c.n[outer].next == c.n[outer].prev {
        return Ok(Vec::new());
    }
    let mut queue = Vec::new();
    for (i, &start) in holes.iter().enumerate() {
        let list = c
            .ring(
                data,
                start,
                holes.get(i + 1).copied().unwrap_or(data.len()),
                false,
            )
            .unwrap();
        if c.n[list].next == list {
            c.n[list].steiner = true;
        }
        let mut left = list;
        let mut p = list;
        loop {
            let a = c.n[p].p;
            let b = c.n[left].p;
            if a[0] < b[0] || (a[0] == b[0] && a[1] < b[1]) {
                left = p;
            }
            p = c.n[p].next;
            if p == list {
                break;
            }
        }
        queue.push(left);
    }
    queue.sort_by(|&a, &b| {
        let x = c.n[a].p;
        let y = c.n[b].p;
        let xn = c.n[c.n[a].next].p;
        let yn = c.n[c.n[b].next].p;
        x[0].total_cmp(&y[0])
            .then(x[1].total_cmp(&y[1]))
            .then_with(|| {
                ((xn[1] - x[1]) / (xn[0] - x[0]))
                    .partial_cmp(&((yn[1] - y[1]) / (yn[0] - y[0])))
                    .unwrap_or(std::cmp::Ordering::Equal)
            })
    });
    for h in queue {
        if let Some(bridge) = c.bridge(h, outer)? {
            let reverse = c.split(bridge, h);
            c.filter(reverse, Some(c.n[reverse].next))?;
            outer = c.filter(bridge, Some(c.n[bridge].next))?;
        }
    }
    c.cut(outer, 0, 0)?;
    Ok(c.triangles)
}
