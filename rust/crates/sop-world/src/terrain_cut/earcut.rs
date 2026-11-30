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
use crate::ground_subdivision::{Budget, Error, Limits};
use std::{convert::Infallible, mem::size_of};
type Result<T> = std::result::Result<T, Error<Infallible>>;
#[derive(Clone, Copy)]
struct Node {
    i: usize,
    p: [f64; 2],
    prev: usize,
    next: usize,
    steiner: bool,
}
struct Cutter<'a> {
    n: Vec<Node>,
    triangles: Vec<usize>,
    budget: &'a mut Budget,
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
impl Cutter<'_> {
    fn tick(&mut self) -> Result<()> {
        self.budget.take(1)
    }
    fn node(&mut self, i: usize, p: [f64; 2]) -> Result<usize> {
        let id = self.n.len();
        self.budget.reserve(&mut self.n, id + 1, 262_144)?;
        self.tick()?;
        self.n.push(Node {
            i,
            p,
            prev: id,
            next: id,
            steiner: false,
        });
        Ok(id)
    }
    fn insert(&mut self, i: usize, p: [f64; 2], last: Option<usize>) -> Result<usize> {
        let id = self.node(i, p)?;
        if let Some(last) = last {
            let next = self.n[last].next;
            self.n[id].prev = last;
            self.n[id].next = next;
            self.n[next].prev = id;
            self.n[last].next = id;
        }
        Ok(id)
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
    ) -> Result<Option<usize>> {
        if start >= end {
            return Ok(None);
        }
        let mut sum = 0.;
        let mut j = end - 1;
        for i in start..end {
            self.tick()?;
            sum += (data[j][0] - data[i][0]) * (data[i][1] + data[j][1]);
            j = i;
        }
        let mut last = None;
        if clockwise == (sum > 0.) {
            for (i, &p) in data.iter().enumerate().take(end).skip(start) {
                last = Some(self.insert(i, p, last)?);
            }
        } else {
            for i in (start..end).rev() {
                last = Some(self.insert(i, data[i], last)?);
            }
        }
        let mut last = last.unwrap();
        if self.n[last].p == self.n[self.n[last].next].p {
            self.remove(last);
            last = self.n[last].next;
        }
        Ok(Some(last))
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
    fn split(&mut self, a: usize, b: usize) -> Result<usize> {
        let (an, bp) = (self.n[a].next, self.n[b].prev);
        let a2 = self.node(self.n[a].i, self.n[a].p)?;
        let b2 = self.node(self.n[b].i, self.n[b].p)?;
        self.n[a].next = b;
        self.n[b].prev = a;
        self.n[a2].next = an;
        self.n[an].prev = a2;
        self.n[b2].next = a2;
        self.n[a2].prev = b2;
        self.n[bp].next = b2;
        self.n[b2].prev = bp;
        Ok(b2)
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
                self.emit([self.n[a].i, self.n[p].i, self.n[b].i])?;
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
        if depth > 128 {
            return Err(Error::Limit);
        }
        let mut stop = ear;
        while self.n[ear].prev != self.n[ear].next {
            self.tick()?;
            let prev = self.n[ear].prev;
            let next = self.n[ear].next;
            if self.ear(ear)? {
                self.emit([self.n[prev].i, self.n[ear].i, self.n[next].i])?;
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
                    self.tick()?;
                    let mut b = self.n[self.n[a].next].next;
                    while b != self.n[a].prev {
                        self.tick()?;
                        if self.n[a].i != self.n[b].i && self.diagonal(a, b)? {
                            let c = self.split(a, b)?;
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
    fn emit(&mut self, triangle: [usize; 3]) -> Result<()> {
        let needed = self.triangles.len().checked_add(3).ok_or(Error::Limit)?;
        self.budget
            .reserve(&mut self.triangles, needed, self.budget.limits.indices)?;
        self.budget.take(3)?;
        self.triangles.extend(triangle);
        Ok(())
    }
}
/// Internal adaptive-ground entry point. The caller charges its owned input
/// buffers; this function retains cumulative work/peak and leaves returned index
/// capacity charged. Scratch is retired on both success and failure.
pub(crate) fn triangulate_in(
    data: &[[f64; 2]],
    holes: &[usize],
    budget: &mut Budget,
) -> Result<Vec<usize>> {
    let baseline = budget.bytes;
    let result = triangulate_job(data, holes, budget);
    budget.bytes = baseline
        + result
            .as_ref()
            .map_or(0, |v| v.capacity() * size_of::<usize>());
    result
}
fn triangulate_job(data: &[[f64; 2]], holes: &[usize], budget: &mut Budget) -> Result<Vec<usize>> {
    if data.len() > 65_536 || holes.len() > 65_535 {
        return Err(Error::Limit);
    }
    budget.take(
        data.len()
            .checked_mul(2)
            .and_then(|n| holes.len().checked_mul(2).and_then(|h| n.checked_add(h)))
            .ok_or(Error::Limit)?,
    )?;
    if !data.iter().flatten().all(|v| v.is_finite())
        || !holes.windows(2).all(|h| h[0] < h[1])
        || !holes.iter().all(|&h| h > 0 && h < data.len())
    {
        return Err(Error::Invalid);
    }
    budget.add(size_of::<Cutter>() + size_of::<Vec<usize>>() * 2)?;
    let mut c = Cutter {
        n: Vec::new(),
        triangles: Vec::new(),
        budget,
    };
    let Some(mut outer) = c.ring(data, 0, holes.first().copied().unwrap_or(data.len()), true)?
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
            )?
            .unwrap();
        if c.n[list].next == list {
            c.n[list].steiner = true;
        }
        let mut left = list;
        let mut p = list;
        loop {
            c.tick()?;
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
        c.budget.reserve(&mut queue, i + 1, 65_535)?;
        queue.push(left);
    }
    let compare = |a: usize, b: usize| {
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
    };
    // Stable bottom-up merge preserves the original stable hole comparator,
    // including ties, without the standard sort's hidden scratch allocation.
    let mut scratch = Vec::new();
    c.budget.reserve(&mut scratch, queue.len(), 65_535)?;
    c.budget.take(queue.len())?;
    scratch.resize(queue.len(), 0usize);
    let mut width = 1usize;
    while width < queue.len() {
        for start in (0..queue.len()).step_by(width * 2) {
            let mid = (start + width).min(queue.len());
            let end = (mid + width).min(queue.len());
            let (mut a, mut b) = (start, mid);
            for output in &mut scratch[start..end] {
                c.budget.take(1)?;
                if b == end || (a < mid && compare(queue[a], queue[b]).is_le()) {
                    *output = queue[a];
                    a += 1;
                } else {
                    *output = queue[b];
                    b += 1;
                }
            }
        }
        std::mem::swap(&mut queue, &mut scratch);
        width *= 2;
    }
    for &h in &queue {
        c.tick()?;
        if let Some(bridge) = c.bridge(h, outer)? {
            let reverse = c.split(bridge, h)?;
            c.filter(reverse, Some(c.n[reverse].next))?;
            outer = c.filter(bridge, Some(c.n[bridge].next))?;
        }
    }
    c.cut(outer, 0, 0)?;
    Ok(c.triangles)
}
pub(crate) fn triangulate(data: &[[f64; 2]], holes: &[usize]) -> anyhow::Result<Vec<usize>> {
    let mut budget = Budget {
        cancel: None,
        limits: Limits {
            work: 8_000_000,
            ..Limits::default()
        },
        bytes: 0,
        peak: 0,
        work: 0,
    };
    triangulate_in(data, holes, &mut budget)
        .map_err(|e| anyhow::anyhow!("terrain triangulation: {e:?}"))
}
#[cfg(test)]
mod tests {
    use super::*;
    use serde::Deserialize;
    #[derive(Deserialize)]
    struct Fixture {
        cases: Vec<Case>,
    }
    #[derive(Deserialize)]
    struct Case {
        name: String,
        data: Vec<[f64; 2]>,
        holes: Vec<usize>,
        indices: Vec<usize>,
    }
    fn budget() -> Budget {
        Budget {
            cancel: None,
            limits: Limits::default(),
            bytes: 321,
            peak: 999,
            work: 123,
        }
    }
    #[test]
    fn actual_source_earcut_indices_and_cumulative_frontiers() {
        let f: Fixture = serde_json::from_slice(
            &crate::unpack(include_bytes!(
                "../../../../tests/fixtures/ground-triangulation.json.gz"
            ))
            .unwrap(),
        )
        .unwrap();
        let (mut maximum_peak, mut maximum_work) = (0, 0);
        for c in f.cases {
            let mut b = budget();
            let out = triangulate_in(&c.data, &c.holes, &mut b).unwrap();
            assert_eq!(out, c.indices, "{}", c.name);
            assert_eq!(b.bytes, 321 + out.capacity() * size_of::<usize>());
            assert!(b.peak >= 999 && b.work >= 123);
            maximum_peak = maximum_peak.max(b.peak);
            maximum_work = maximum_work.max(b.work);
            let (peak, work) = (b.peak, b.work);
            drop(out);
            let mut exact = budget();
            exact.limits.bytes = peak;
            exact.limits.work = work;
            assert_eq!(
                triangulate_in(&c.data, &c.holes, &mut exact).unwrap(),
                c.indices
            );
            if peak > 999 {
                let mut low = budget();
                low.limits.bytes = peak - 1;
                assert!(
                    matches!(
                        triangulate_in(&c.data, &c.holes, &mut low),
                        Err(Error::Limit)
                    ),
                    "{} byte frontier",
                    c.name
                );
                assert_eq!(low.bytes, 321);
            }
            if work > 123 {
                let mut low = budget();
                low.limits.work = work - 1;
                assert!(
                    matches!(
                        triangulate_in(&c.data, &c.holes, &mut low),
                        Err(Error::Limit)
                    ),
                    "{} work frontier",
                    c.name
                );
                assert_eq!(low.bytes, 321);
            }
        }
        eprintln!(
            "76 source Earcut cases max charged heap={maximum_peak}, max cumulative work={maximum_work}"
        );
    }
    #[test]
    fn invalid_inputs_and_retained_outputs_cannot_reset_cumulative_budget() {
        let square = [[0., 0.], [4., 0.], [4., 4.], [0., 4.]];
        let mut b = budget();
        assert!(matches!(
            triangulate_in(&square, &[2, 1], &mut b),
            Err(Error::Invalid)
        ));
        assert!(matches!(
            triangulate_in(&[[f64::NAN, 0.]], &[], &mut b),
            Err(Error::Invalid)
        ));
        assert_eq!(b.bytes, 321);
        let first = triangulate_in(&square, &[], &mut b).unwrap();
        let bytes = b.bytes;
        let work = b.work;
        let second = triangulate_in(&square, &[], &mut b).unwrap();
        assert_eq!(b.bytes, bytes + second.capacity() * size_of::<usize>());
        assert!(b.work > work);
        let peak = b.peak;
        b.limits.bytes = peak - 1;
        assert!(matches!(
            triangulate_in(&square, &[], &mut b),
            Err(Error::Limit)
        ));
        assert_eq!(
            b.bytes,
            321 + (first.capacity() + second.capacity()) * size_of::<usize>()
        );
        b.limits.bytes = Limits::default().bytes;
        b.limits.indices = 5;
        assert!(matches!(
            triangulate_in(&square, &[], &mut b),
            Err(Error::Limit)
        ));
    }
}
