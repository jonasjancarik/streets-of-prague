// Copyright 2006, 2009 The Android Open Source Project; Copyright 2025 Google LLC.
// Source oval/quad edge preparation; BSD: rust/third_party/skia/LICENSE.
// Blink scalar dispatch: Apple et al.; chromium/canvas-path-LICENSE.
use super::super::{
    Work,
    edge::Edge,
    scan::{CurveOps, LineOnly},
};
use super::{
    Error, Point, clip, conic,
    quadratic::{QuadState, Segment},
};

#[derive(Clone, Copy, Debug)]
pub(super) struct Circle {
    pub center: [f64; 2],
    pub radius: f64,
}
#[derive(Clone, Copy)]
pub(super) struct Oval {
    pub bounds: [f32; 4],
    pub points: [Point; 9],
}
pub(super) fn oval(circle: Circle, coordinate: f32) -> Result<Oval, Error> {
    if circle
        .center
        .iter()
        .chain([&circle.radius])
        .any(|v| !v.is_finite())
    {
        return Err(Error::Invalid);
    }
    if circle
        .center
        .iter()
        .chain([&circle.radius])
        .any(|v| v.abs() > f64::from(coordinate))
    {
        return Err(Error::Limit);
    }
    let [x, y] = circle.center.map(|v| v as f32);
    let r = circle.radius as f32;
    if r < 0.0 {
        return Err(Error::Invalid);
    }
    if r < 1.0 {
        return Err(Error::Unsupported);
    }
    let [l, t, right, b] = [x - r, y - r, x + r, y + r];
    let cx = (0.5 * (f64::from(l) + f64::from(right))) as f32;
    let cy = (0.5 * (f64::from(t) + f64::from(b))) as f32;
    Ok(Oval {
        bounds: [l, t, right, b],
        points: [
            [right, cy],
            [right, b],
            [cx, b],
            [l, b],
            [l, cy],
            [l, t],
            [cx, t],
            [right, t],
            [right, cy],
        ],
    })
}
fn segment(edge: &Edge) -> Segment {
    Segment {
        x: edge.x,
        dx: edge.dx,
        upper_x: edge.upper_x,
        y: edge.y,
        upper_y: edge.upper_y,
        lower_y: edge.lower_y,
        dy: edge.dy,
        winding: edge.winding,
    }
}
fn store(edge: &mut Edge, s: Segment) {
    edge.x = s.x;
    edge.dx = s.dx;
    edge.upper_x = s.upper_x;
    edge.y = s.y;
    edge.upper_y = s.upper_y;
    edge.lower_y = s.lower_y;
    edge.dy = s.dy;
    edge.winding = s.winding;
}
fn base(s: Segment) -> Edge {
    let mut edge = Edge::default();
    store(&mut edge, s);
    edge
}

/// Convex source-circle vertical line merging. Opposite winding is NOT
/// combined, and the previous edge's ORIGINAL source type is authoritative.
fn combine(last: &mut Edge, original_quad: bool, new: Edge) -> bool {
    if original_quad
        || new.dx != 0
        || last.dx != 0
        || new.x != last.x
        || new.winding != last.winding
    {
        return false;
    }
    if new.lower_y == last.upper_y {
        last.upper_y = new.upper_y;
        last.y = last.upper_y;
        return true;
    }
    if (new.upper_y - last.lower_y).abs() < 256 {
        last.lower_y = new.lower_y;
        return true;
    }
    false
}
pub(super) trait Sink {
    fn line(&mut self, edge: Edge) -> Result<(), Error>;
    fn quad(&mut self, edge: Edge, state: QuadState) -> Result<(), Error>;
    fn controls(&mut self, quads: usize, points: usize) -> Result<(), Error>;
}
#[derive(Default)]
pub(super) struct Count {
    pub edges: usize,
    pub quads: usize,
    pub controls: usize,
    last: Option<(Edge, bool)>,
}
impl Sink for Count {
    fn line(&mut self, edge: Edge) -> Result<(), Error> {
        if let Some((last, quad)) = &mut self.last
            && combine(last, *quad, edge)
        {
            return Ok(());
        }
        self.edges = self.edges.checked_add(1).ok_or(Error::Limit)?;
        self.last = Some((edge, false));
        Ok(())
    }
    fn quad(&mut self, edge: Edge, _state: QuadState) -> Result<(), Error> {
        self.edges = self.edges.checked_add(1).ok_or(Error::Limit)?;
        self.last = Some((edge, true));
        Ok(())
    }
    fn controls(&mut self, quads: usize, points: usize) -> Result<(), Error> {
        self.quads = self.quads.checked_add(quads).ok_or(Error::Limit)?;
        self.controls = self.controls.checked_add(points).ok_or(Error::Limit)?;
        Ok(())
    }
}
pub(super) struct Arena {
    pub states: Vec<QuadState>,
}
impl CurveOps for Arena {
    fn update(
        &mut self,
        edges: &mut [Edge],
        index: usize,
        continuous: bool,
        work: &mut Work,
    ) -> Result<bool, Error> {
        let state = self.states.get_mut(index).ok_or(Error::Invalid)?;
        if state.count == 0 {
            return Ok(false);
        }
        let mut seg = segment(&edges[index]);
        if continuous {
            state.keep_continuous(&seg);
        }
        let updated = state.update(&mut seg, &mut |n| work.take(n))?;
        store(&mut edges[index], seg);
        Ok(updated)
    }
    fn smooth(&self, edges: &[Edge], e: usize, n: usize) -> bool {
        if self.states[e].count > 0 {
            self.states[e].smooth()
        } else {
            LineOnly.smooth(edges, e, n)
        }
    }
}
pub(super) struct Build<'a> {
    pub edges: &'a mut Vec<Edge>,
    pub arena: &'a mut Arena,
    pub capacity: usize,
}
impl Sink for Build<'_> {
    fn line(&mut self, edge: Edge) -> Result<(), Error> {
        if let Some(last) = self.edges.last_mut()
            && combine(
                last,
                self.arena
                    .states
                    .last()
                    .ok_or(Error::Invalid)?
                    .original_quad,
                edge,
            )
        {
            return Ok(());
        }
        if self.edges.len() >= self.capacity
            || self.arena.states.len() >= self.arena.states.capacity()
        {
            return Err(Error::Limit);
        }
        self.edges.push(edge);
        self.arena.states.push(QuadState::default());
        Ok(())
    }
    fn quad(&mut self, edge: Edge, state: QuadState) -> Result<(), Error> {
        if self.edges.len() >= self.capacity
            || self.arena.states.len() >= self.arena.states.capacity()
        {
            return Err(Error::Limit);
        }
        self.edges.push(edge);
        self.arena.states.push(state);
        Ok(())
    }
    fn controls(&mut self, _quads: usize, _points: usize) -> Result<(), Error> {
        Ok(())
    }
}

pub(super) fn build(
    oval: Oval,
    bounds: [f32; 4],
    sink: &mut impl Sink,
    work: &mut Work,
) -> Result<(), Error> {
    sink.controls(0, 9)?;
    work.take(9)?;
    let contained = oval.bounds[0] >= bounds[0]
        && oval.bounds[1] >= bounds[1]
        && oval.bounds[2] <= bounds[2]
        && oval.bounds[3] <= bounds[3];
    let mut points = [[0.0; 2]; conic::MAX_POINTS];
    let mut clipped = clip::Clipped::default();
    for i in 0..4 {
        let count = conic::quads(
            conic::Conic {
                points: [
                    oval.points[i * 2],
                    oval.points[i * 2 + 1],
                    oval.points[i * 2 + 2],
                ],
                weight: f32::from_bits(0x3f3504f3),
            },
            &mut points,
            conic::MAX_QUADS,
            &mut |n| work.take(n),
        )?;
        sink.controls(count, count * 2 + 1)?;
        for q in 0..count {
            let p = [points[q * 2], points[q * 2 + 1], points[q * 2 + 2]];
            if contained {
                let (ys, n) = clip::extrema(p, 1);
                for j in 0..=n {
                    if let Some((segment, state)) =
                        QuadState::setup([ys[j * 2], ys[j * 2 + 1], ys[j * 2 + 2]], &mut |n| {
                            work.take(n)
                        })?
                    {
                        sink.quad(base(segment), state)?;
                    }
                }
            } else {
                clip::quad(p, bounds, false, &mut clipped, 18, &mut |n| work.take(n))?;
                let mut k = 0;
                for verb in &clipped.verbs[..clipped.verb_count] {
                    match verb {
                        clip::Verb::Line => {
                            work.take(1)?;
                            if let Some(edge) = Edge::line(clipped.points[k], clipped.points[k + 1])
                            {
                                sink.line(edge)?;
                            }
                            k += 2;
                        }
                        clip::Verb::Quad => {
                            if let Some((segment, state)) = QuadState::setup(
                                [
                                    clipped.points[k],
                                    clipped.points[k + 1],
                                    clipped.points[k + 2],
                                ],
                                &mut |n| work.take(n),
                            )? {
                                sink.quad(base(segment), state)?;
                            }
                            k += 3;
                        }
                    }
                }
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn final_quad_segment_never_combines_as_an_original_line() {
        let (mut seg, mut q) =
            QuadState::setup([[4.0, 4.0], [4.0, 12.0], [4.0, 20.0]], &mut |_| Ok(()))
                .unwrap()
                .unwrap();
        while q.count > 0 {
            seg.go(seg.lower_y);
            q.keep_continuous(&seg);
            q.update(&mut seg, &mut |_| Ok(())).unwrap();
        }
        assert_eq!(q.count, 0);
        assert!(q.original_quad);
        let mut last = base(seg);
        let next = Edge::line([4.0, 20.0], [4.0, 24.0]).unwrap();
        assert!(!combine(&mut last, q.original_quad, next));
        assert!(combine(&mut last, false, next));
        assert_eq!(std::mem::size_of::<QuadState>(), 44);
        assert_eq!(
            std::mem::size_of::<Edge>(),
            2 * std::mem::size_of::<usize>() + 32
        );
    }
}
