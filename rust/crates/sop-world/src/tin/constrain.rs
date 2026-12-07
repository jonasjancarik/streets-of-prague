// Rust adaptation of @kninnug/constrainautor 4.1.0, preserving edge/flip order.
// ISC License
// Copyright 2020, Marco Gunnink
// Permission to use, copy, modify, and/or distribute this software for any purpose
// with or without fee is hereby granted, provided that the above copyright notice
// and this permission notice appear in all copies.
// THE SOFTWARE IS PROVIDED "AS IS" AND THE AUTHOR DISCLAIMS ALL WARRANTIES WITH
// REGARD TO THIS SOFTWARE INCLUDING ALL IMPLIED WARRANTIES OF MERCHANTABILITY AND
// FITNESS. IN NO EVENT SHALL THE AUTHOR BE LIABLE FOR ANY SPECIAL, DIRECT,
// INDIRECT, OR CONSEQUENTIAL DAMAGES OR ANY DAMAGES WHATSOEVER RESULTING FROM LOSS
// OF USE, DATA OR PROFITS, WHETHER IN AN ACTION OF CONTRACT, NEGLIGENCE OR OTHER
// TORTIOUS ACTION, ARISING OUT OF OR IN CONNECTION WITH THE USE OR PERFORMANCE OF
// THIS SOFTWARE.
use super::delaunay::{EMPTY, Triangulation, next_halfedge as next, prev_halfedge as prev};
use anyhow::{Result, ensure};
pub struct Constraints {
    pub mesh: Triangulation,
    points: Vec<[f64; 2]>,
    vertex: Vec<usize>,
    flips: Vec<bool>,
    constrained: Vec<bool>,
    remaining: Option<u64>,
    work: u64,
    exhausted: bool,
}
impl Constraints {
    pub(super) fn completed_point_scratch_bytes(&self)->usize{self.points.capacity()*16+self.vertex.capacity()*std::mem::size_of::<usize>()+self.mesh.halfedges.capacity()*std::mem::size_of::<usize>()}

    pub fn new(mesh: Triangulation, points: Vec<[f64; 2]>) -> Result<Self> {
        let n = mesh.triangles.len();
        ensure!(
            n >= 3 && n == mesh.halfedges.len() && n.is_multiple_of(3),
            "invalid initial TIN triangulation"
        );
        let mut out = Self {
            vertex: vec![EMPTY; points.len()],
            flips: vec![false; n],
            constrained: vec![false; n],
            remaining: None,
            work: 0,
            exhausted: false,
            points,
            mesh,
        };
        for e in 0..n {
            if out.vertex[out.mesh.triangles[e]] == EMPTY {
                out.update_vertex(e)?;
            }
        }
        Ok(out)
    }
    pub fn limit_work(&mut self, remaining: u64) {
        self.remaining = Some(remaining);
    }
    pub fn work(&self) -> u64 {
        self.work
    }
    pub fn exhausted(&self) -> bool {
        self.exhausted
    }
    fn take(&mut self) -> Result<()> {
        if let Some(remaining) = &mut self.remaining {
            if *remaining == 0 {
                self.exhausted = true;
                anyhow::bail!("TIN constraint work exhausted");
            }
            *remaining -= 1;
            self.work += 1;
        }
        Ok(())
    }
    fn coord(&self, i: usize) -> robust::Coord<f64> {
        let p = self.points[i];
        robust::Coord { x: p[0], y: p[1] }
    }
    fn orient(&self, a: usize, b: usize, c: usize) -> f64 {
        robust::orient2d(self.coord(a), self.coord(b), self.coord(c))
    }
    fn intersects(&self, a: usize, b: usize, c: usize, d: usize) -> bool {
        if a == c || a == d || b == c || b == d {
            return false;
        }
        let x0 = self.orient(a, c, d);
        let y0 = self.orient(b, c, d);
        if (x0 > 0. && y0 > 0.) || (x0 < 0. && y0 < 0.) {
            return false;
        }
        let x1 = self.orient(c, a, b);
        let y1 = self.orient(d, a, b);
        if (x1 > 0. && y1 > 0.) || (x1 < 0. && y1 < 0.) {
            return false;
        }
        if x0 == 0. && y0 == 0. && x1 == 0. && y1 == 0. {
            let [a, b, c, d] = [a, b, c, d].map(|i| self.points[i]);
            return !(c[0].max(d[0]) < a[0].min(b[0])
                || a[0].max(b[0]) < c[0].min(d[0])
                || c[1].max(d[1]) < a[1].min(b[1])
                || a[1].max(b[1]) < c[1].min(d[1]));
        }
        true
    }
    fn update_vertex(&mut self, start: usize) -> Result<()> {
        let v = self.mesh.triangles[start];
        let mut incoming = prev(start);
        let mut adjacent = self.mesh.halfedges[incoming];
        let mut guard = 0;
        while adjacent != EMPTY && adjacent != start {
            self.take()?;
            guard += 1;
            ensure!(
                guard <= self.mesh.triangles.len(),
                "TIN vertex ring did not converge"
            );
            incoming = prev(adjacent);
            adjacent = self.mesh.halfedges[incoming];
        }
        self.vertex[v] = incoming;
        Ok(())
    }
    fn protect(&mut self, e: usize) {
        self.flips[e] = false;
        self.constrained[e] = true;
        let adjacent = self.mesh.halfedges[e];
        if adjacent != EMPTY {
            self.flips[adjacent] = false;
            self.constrained[adjacent] = true;
        }
    }
    fn mark_flip(&mut self, e: usize) {
        if !self.constrained[e] {
            let adj = self.mesh.halfedges[e];
            if adj != EMPTY {
                self.flips[e] = true;
                self.flips[adj] = true;
            }
        }
    }
    fn flip(&mut self, e: usize) -> Result<()> {
        ensure!(!self.constrained[e], "cannot flip constrained TIN edge");
        let adj = self.mesh.halfedges[e];
        ensure!(adj != EMPTY, "cannot flip TIN hull edge");
        let bot = prev(e);
        let left = next(e);
        let top = prev(adj);
        let right = next(adj);
        let adj_bot = self.mesh.halfedges[bot];
        let adj_top = self.mesh.halfedges[top];
        self.mesh.triangles[e] = self.mesh.triangles[top];
        self.mesh.halfedges[e] = adj_top;
        self.flips[e] = self.flips[top];
        if !self.flips[e] {
            self.constrained[e] = self.constrained[top];
        }
        if adj_top != EMPTY {
            self.mesh.halfedges[adj_top] = e;
        }
        self.mesh.halfedges[bot] = top;
        self.mesh.triangles[adj] = self.mesh.triangles[bot];
        self.mesh.halfedges[adj] = adj_bot;
        self.flips[adj] = self.flips[bot];
        if !self.flips[adj] {
            self.constrained[adj] = self.constrained[bot];
        }
        if adj_bot != EMPTY {
            self.mesh.halfedges[adj_bot] = adj;
        }
        self.mesh.halfedges[top] = bot;
        for e in [e, left, adj, right] {
            self.mark_flip(e);
        }
        for e in [bot, top] {
            self.flips[e] = true;
            self.constrained[e] = false;
        }
        for e in [e, left, adj, right] {
            self.update_vertex(e)?;
        }
        Ok(())
    }
    fn delaunay(&self, e: usize) -> bool {
        let adj = self.mesh.halfedges[e];
        if adj == EMPTY {
            return true;
        }
        let t = &self.mesh.triangles;
        robust::incircle(
            self.coord(t[prev(e)]),
            self.coord(t[e]),
            self.coord(t[next(e)]),
            self.coord(t[prev(adj)]),
        ) >= 0.
    }
    pub fn constrain(&mut self, a: usize, b: usize) -> Result<()> {
        let start = self.vertex[a];
        ensure!(
            start != EMPTY && self.vertex[b] != EMPTY,
            "constraint endpoint was not triangulated"
        );
        let mut e = start;
        let mut guard = 0;
        loop {
            self.take()?;
            guard += 1;
            ensure!(
                guard <= self.mesh.triangles.len(),
                "TIN edge search did not converge"
            );
            let p4 = self.mesh.triangles[e];
            let nxt = next(e);
            if p4 == b {
                self.protect(e);
                return Ok(());
            }
            let opposite = prev(e);
            let p3 = self.mesh.triangles[opposite];
            if p3 == b {
                self.protect(nxt);
                return Ok(());
            }
            if self.intersects(a, b, p3, p4) {
                e = opposite;
                break;
            }
            e = self.mesh.halfedges[nxt];
            if e == EMPTY || e == start {
                break;
            }
        }
        let mut constraint = e;
        let mut rescan = EMPTY;
        guard = 0;
        while e != EMPTY {
            self.take()?;
            guard += 1;
            ensure!(
                guard <= self.mesh.triangles.len() * 64,
                "TIN constraint exceeded bounded rescans"
            );
            let adj = self.mesh.halfedges[e];
            ensure!(adj != EMPTY, "constraint exited TIN hull");
            let bot = prev(e);
            let top = prev(adj);
            let right = next(adj);
            ensure!(
                !self.constrained[e],
                "constraint intersects constrained edge"
            );
            ensure!(
                self.orient(a, b, self.mesh.triangles[e]) != 0.
                    && self.orient(a, b, self.mesh.triangles[adj]) != 0.,
                "constraint intersects point"
            );
            let convex = self.intersects(
                self.mesh.triangles[e],
                self.mesh.triangles[adj],
                self.mesh.triangles[bot],
                self.mesh.triangles[top],
            );
            if !convex {
                if rescan == EMPTY {
                    rescan = e;
                }
                if self.mesh.triangles[top] == b {
                    ensure!(e != rescan, "non-convex constraint did not converge");
                    e = rescan;
                    rescan = EMPTY;
                    continue;
                }
                if self.intersects(a, b, self.mesh.triangles[top], self.mesh.triangles[adj]) {
                    e = top;
                } else if self.intersects(
                    a,
                    b,
                    self.mesh.triangles[right],
                    self.mesh.triangles[top],
                ) {
                    e = right;
                } else {
                    ensure!(rescan != e, "no further constraint intersection");
                }
                continue;
            }
            self.flip(e)?;
            if self.intersects(a, b, self.mesh.triangles[bot], self.mesh.triangles[top]) {
                if rescan == EMPTY {
                    rescan = bot;
                }
                ensure!(
                    rescan != bot,
                    "flipped diagonal still intersects constraint"
                );
            }
            if self.mesh.triangles[top] == b {
                constraint = top;
                e = rescan;
                rescan = EMPTY;
            } else if self.intersects(a, b, self.mesh.triangles[right], self.mesh.triangles[top]) {
                e = right;
            }
        }
        ensure!(constraint != EMPTY, "constraint has no TIN edge");
        self.protect(constraint);
        let mut rounds = 0;
        loop {
            let mut flipped = 0;
            for e in 0..self.flips.len() {
                self.take()?;
                if self.flips[e] {
                    self.flips[e] = false;
                    let adj = self.mesh.halfedges[e];
                    if adj == EMPTY {
                        continue;
                    }
                    self.flips[adj] = false;
                    if !self.delaunay(e) {
                        self.flip(e)?;
                        flipped += 1;
                    }
                }
            }
            if flipped == 0 {
                break;
            }
            rounds += 1;
            ensure!(
                rounds <= self.mesh.triangles.len(),
                "TIN legalization did not converge"
            );
        }
        Ok(())
    }
}
