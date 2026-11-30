// Copyright 2006 The Android Open Source Project; Copyright 2011 Google Inc.
// Derived from pinned SkAnalyticEdge, SkEdgeBuilder, SkLineClipper and SkTSort.
// BSD license: rust/third_party/skia/LICENSE.
use super::{Error, Point, Polygon, Work};
pub(super) const ONE: i32 = 65536;
pub(super) fn mul(a: i32, b: i32) -> i32 {
    ((a as i64 * b as i64) >> 16) as i32
}
pub(super) fn ceil(a: i32) -> i32 {
    a.wrapping_add(65535) >> 16
}
pub(super) fn round(a: i32) -> i32 {
    a.wrapping_add(32768) >> 16
}
pub(super) fn ceil_fixed(a: i32) -> i32 {
    ceil(a) * ONE
}
fn inverse(x: i32) -> i32 {
    4_194_304 / x
}
fn div(a: i32, b: i32) -> i32 {
    if b.abs() >= 8 && b.abs() < 1024 && a.abs() < 4096 {
        a.wrapping_mul(inverse(b)) >> 6
    } else {
        ((a as i64 * ONE as i64) / b as i64) as i32
    }
}
#[derive(Clone, Copy, Default)]
pub(super) struct Edge {
    pub next: usize,
    pub prev: usize,
    pub x: i32,
    pub dx: i32,
    pub upper_x: i32,
    pub y: i32,
    pub upper_y: i32,
    pub lower_y: i32,
    pub dy: i32,
    pub winding: i32,
}
// Curve state is a separate optional arena; never enlarge the line kit's edge.
const _: () = assert!(std::mem::size_of::<Edge>() == 2 * std::mem::size_of::<usize>() + 32);
impl Edge {
    pub(super) fn line(a: Point, b: Point) -> Option<Self> {
        let quant = |x: f32| ((x * 4. * 64.) as i32).wrapping_shl(10) >> 2;
        let snap = |y: i32| {
            (y as u32)
                .wrapping_add(8192)
                .wrapping_shr(14)
                .wrapping_shl(14) as i32
        };
        let (mut x0, mut y0, mut x1, mut y1) = (
            quant(a[0]),
            snap(quant(a[1])),
            quant(b[0]),
            snap(quant(b[1])),
        );
        let mut winding = 1;
        if y0 > y1 {
            std::mem::swap(&mut x0, &mut x1);
            std::mem::swap(&mut y0, &mut y1);
            winding = -1;
        }
        let dy = (y1 - y0) >> 10;
        if dy == 0 {
            return None;
        }
        let dx = (x1 - x0) >> 10;
        let slope = div(dx, dy);
        Some(Self {
            x: x0,
            dx: slope,
            upper_x: x0,
            y: y0,
            upper_y: y0,
            lower_y: y1,
            dy: if dx == 0 || slope == 0 {
                i32::MAX
            } else if slope.abs() < 1024 {
                inverse(slope.abs())
            } else {
                div(dy, dx).abs()
            },
            winding,
            ..Self::default()
        })
    }
    pub fn go(&mut self, y: i32) {
        if y == self.y + ONE {
            self.x = self.x.saturating_add(self.dx);
            self.y = y;
        } else if y != self.y {
            self.x = (self.upper_x as i64 + ((self.dx as i64 * (y - self.upper_y) as i64) >> 16))
                .clamp(i32::MIN as i64, i32::MAX as i64) as i32;
            self.y = y;
        }
    }
    pub fn step(&mut self, y: i32, shift: u32) {
        self.y = y;
        self.x = self.x.saturating_add(self.dx >> shift);
    }
}
fn add(edges: &mut Vec<Edge>, a: Point, b: Point, convex: bool) {
    let Some(e) = Edge::line(a, b) else {
        return;
    };
    if e.dx == 0
        && let Some(last) = edges.last_mut()
        && last.dx == 0
        && e.x == last.x
    {
        let eq = |a: i32, b: i32| (a - b).abs() < 256;
        if e.winding == last.winding {
            if e.lower_y == last.upper_y {
                last.upper_y = e.upper_y;
                last.y = last.upper_y;
                return;
            }
            if eq(e.upper_y, last.lower_y) {
                last.lower_y = e.lower_y;
                return;
            }
        } else if !convex {
            if eq(e.upper_y, last.upper_y) {
                if eq(e.lower_y, last.lower_y) {
                    edges.pop();
                    return;
                }
                if e.lower_y < last.lower_y {
                    last.upper_y = e.lower_y;
                    last.y = last.upper_y;
                    return;
                }
                last.upper_y = last.lower_y;
                last.y = last.upper_y;
                last.lower_y = e.lower_y;
                last.winding = e.winding;
                return;
            }
            if eq(e.lower_y, last.lower_y) {
                if e.upper_y > last.upper_y {
                    last.lower_y = e.upper_y;
                    return;
                }
                last.lower_y = last.upper_y;
                last.upper_y = e.upper_y;
                last.y = last.upper_y;
                last.winding = e.winding;
                return;
            }
        }
    }
    edges.push(e);
}
fn horizontal(src: [Point; 2], y: f32) -> f32 {
    if (src[1][1] - src[0][1]).abs() <= 1. / 4096. {
        return ((src[0][0] as f64 + src[1][0] as f64) * 0.5) as f32;
    }
    let [x0, y0] = src[0].map(f64::from);
    let [x1, y1] = src[1].map(f64::from);
    (x0 + (y as f64 - y0) * (x1 - x0) / (y1 - y0)).clamp(x0.min(x1), x0.max(x1)) as f32
}
fn vertical(src: [Point; 2], x: f32) -> f32 {
    let out = if (src[1][0] - src[0][0]).abs() <= 1. / 4096. {
        ((src[0][1] as f64 + src[1][1] as f64) * 0.5) as f32
    } else {
        let [x0, y0] = src[0].map(f64::from);
        let [x1, y1] = src[1].map(f64::from);
        (y0 + (x as f64 - x0) * (y1 - y0) / (x1 - x0)) as f32
    };
    out.clamp(src[0][1].min(src[1][1]), src[0][1].max(src[1][1]))
}
fn clip(src: [Point; 2], bounds: [f32; 4], can_cull: bool) -> ([Point; 4], usize) {
    let mut out = [[0.; 2]; 4];
    let (iy0, iy1) = if src[0][1] < src[1][1] {
        (0, 1)
    } else {
        (1, 0)
    };
    if src[iy1][1] <= bounds[1] || src[iy0][1] >= bounds[3] {
        return (out, 0);
    }
    let mut tmp = src;
    if src[iy0][1] < bounds[1] {
        tmp[iy0] = [horizontal(src, bounds[1]), bounds[1]];
    }
    if tmp[iy1][1] > bounds[3] {
        tmp[iy1] = [horizontal(src, bounds[3]), bounds[3]];
    }
    let (ix0, ix1, mut reverse) = if src[0][0] < src[1][0] {
        (0, 1, false)
    } else {
        (1, 0, true)
    };
    let n;
    if tmp[ix1][0] <= bounds[0] {
        tmp[0][0] = bounds[0];
        tmp[1][0] = bounds[0];
        out[..2].copy_from_slice(&tmp);
        reverse = false;
        n = 1;
    } else if tmp[ix0][0] >= bounds[2] {
        if can_cull {
            return (out, 0);
        }
        tmp[0][0] = bounds[2];
        tmp[1][0] = bounds[2];
        out[..2].copy_from_slice(&tmp);
        reverse = false;
        n = 1;
    } else {
        let mut r = 0;
        if tmp[ix0][0] < bounds[0] {
            out[r] = [bounds[0], tmp[ix0][1]];
            r += 1;
            out[r] = [bounds[0], vertical(tmp, bounds[0])];
        } else {
            out[r] = tmp[ix0];
        }
        r += 1;
        if tmp[ix1][0] > bounds[2] {
            out[r] = [bounds[2], vertical(tmp, bounds[2])];
            r += 1;
            out[r] = [bounds[2], tmp[ix1][1]];
        } else {
            out[r] = tmp[ix1];
        }
        n = r;
    }
    if reverse {
        out[..=n].reverse();
    }
    (out, n)
}
pub(super) fn build(
    polygon: &Polygon,
    bounds: [f32; 4],
    convex: bool,
    edges: &mut Vec<Edge>,
    work: &mut Work,
) -> Result<(), Error> {
    let contained = polygon
        .iter()
        .flatten()
        .all(|p| p[0] >= bounds[0] && p[0] <= bounds[2] && p[1] >= bounds[1] && p[1] <= bounds[3]);
    for ring in polygon {
        for i in 0..ring.len() {
            work.take(1)?;
            let (a, b) = (ring[i], ring[(i + 1) % ring.len()]);
            if contained {
                add(edges, a, b, convex);
            } else {
                let (lines, n) = clip([a, b], bounds, !convex);
                for i in 0..n {
                    work.take(1)?;
                    add(edges, lines[i], lines[i + 1], convex);
                }
            }
        }
    }
    Ok(())
}
fn less(a: usize, b: usize, edges: &[Edge], work: &mut Work) -> Result<bool, Error> {
    work.take(1)?;
    let (a, b) = (edges[a], edges[b]);
    Ok((a.upper_y, a.x, a.dx) < (b.upper_y, b.x, b.dx))
}
fn heap(a: &mut [usize], edges: &[Edge], work: &mut Work) -> Result<(), Error> {
    // Pinned SkTHeapSort's two sift variants; equality keeps source tie order.
    for mut root in (1..=a.len() / 2).rev() {
        let x = a[root - 1];
        let mut child = root * 2;
        while child <= a.len() {
            if child < a.len() && less(a[child - 1], a[child], edges, work)? {
                child += 1;
            }
            if less(x, a[child - 1], edges, work)? {
                a[root - 1] = a[child - 1];
                root = child;
                child = root * 2;
            } else {
                break;
            }
        }
        a[root - 1] = x;
    }
    for bottom in (1..a.len()).rev() {
        a.swap(0, bottom);
        let mut root = 1;
        let x = a[0];
        let start = root;
        let mut j = root * 2;
        while j <= bottom {
            work.take(1)?;
            if j < bottom && less(a[j - 1], a[j], edges, work)? {
                j += 1;
            }
            a[root - 1] = a[j - 1];
            root = j;
            j = root * 2;
        }
        j = root / 2;
        while j >= start {
            if less(a[j - 1], x, edges, work)? {
                a[root - 1] = a[j - 1];
                root = j;
                j = root / 2;
            } else {
                break;
            }
        }
        a[root - 1] = x;
    }
    Ok(())
}
fn intro(
    mut a: &mut [usize],
    mut depth: u32,
    edges: &[Edge],
    work: &mut Work,
) -> Result<(), Error> {
    loop {
        work.take(1)?;
        if a.len() <= 32 {
            for next in 1..a.len() {
                if !less(a[next], a[next - 1], edges, work)? {
                    continue;
                }
                let insert = a[next];
                let mut hole = next;
                loop {
                    a[hole] = a[hole - 1];
                    hole -= 1;
                    if hole == 0 || !less(insert, a[hole - 1], edges, work)? {
                        break;
                    }
                }
                a[hole] = insert;
            }
            return Ok(());
        }
        if depth == 0 {
            return heap(a, edges, work);
        }
        depth -= 1;
        let end = a.len() - 1;
        let pivot = a[(a.len() - 1) / 2];
        a.swap((a.len() - 1) / 2, end);
        let mut p = 0;
        for i in 0..end {
            if less(a[i], pivot, edges, work)? {
                a.swap(i, p);
                p += 1;
            }
        }
        a.swap(p, end);
        let (left, right) = a.split_at_mut(p);
        intro(left, depth, edges, work)?;
        a = &mut right[1..];
    }
}
pub(super) fn sort_link(
    edges: &mut Vec<Edge>,
    order: &mut Vec<usize>,
    work: &mut Work,
) -> Result<(), Error> {
    let count = edges.len();
    order.extend(0..count);
    // The source sorter accepts a single retained clipped edge without sorting.
    // Avoid unsigned count-2 underflow; the generic walker still needs its links.
    if count >= 2 {
        let depth = 2 * (usize::BITS - (count - 2).leading_zeros());
        intro(order, depth, edges, work)?;
    }
    let head = edges.len();
    let tail = head + 1;
    edges.push(Edge {
        x: i32::MIN,
        upper_x: i32::MIN,
        upper_y: i32::MIN,
        lower_y: i32::MIN,
        dy: i32::MAX,
        next: order[0],
        prev: head,
        ..Edge::default()
    });
    edges.push(Edge {
        x: i32::MAX,
        upper_x: i32::MAX,
        upper_y: i32::MAX,
        lower_y: i32::MAX,
        dy: i32::MAX,
        next: tail,
        prev: order[count - 1],
        ..Edge::default()
    });
    for i in 0..count {
        work.take(1)?;
        edges[order[i]].prev = if i == 0 { head } else { order[i - 1] };
        edges[order[i]].next = if i + 1 == count { tail } else { order[i + 1] };
    }
    Ok(())
}
pub(super) fn remove(edges: &mut [Edge], e: usize) {
    let (p, n) = (edges[e].prev, edges[e].next);
    edges[p].next = n;
    edges[n].prev = p;
}
pub(super) fn insert_after(edges: &mut [Edge], e: usize, p: usize) {
    let n = edges[p].next;
    edges[e].prev = p;
    edges[e].next = n;
    edges[n].prev = e;
    edges[p].next = e;
}
