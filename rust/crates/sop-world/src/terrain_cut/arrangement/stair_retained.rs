//! Stair-only immutable vertex reuse. Non-splitting polygons keep their spans;
//! split polygons append the original arithmetic, left then right. Compaction
//! only copies values; it never changes coordinates or part order.
use super::{Arrangement, Budget, ClipPlane, ClipVertex, EPS, Error, MAX_PARTS, Result, Span};
use std::mem::size_of;

pub(crate) fn arrange_retained_in<V: ClipVertex, S: ClipPlane>(
    triangle: [V; 3],
    planes: &[&S],
    b: &mut Budget,
) -> Result<Arrangement<V>> {
    arrange_retained_polygon_in(&triangle,planes,b)
}
/// Same splitter for one already-convex retained region. No triangulation,
/// quantization or alternative clipping arithmetic is introduced.
pub(crate) fn arrange_retained_polygon_in<V:ClipVertex,S:ClipPlane>(
    polygon:&[V],planes:&[&S],b:&mut Budget,
)->Result<Arrangement<V>>{
    arrange(polygon, planes, b, true)
}
/// The immediate emitter only reads live spans, then retires the whole
/// arena. Charge its full capacity until then, without a final dense copy.
pub(crate) fn arrange_transient_in<V: ClipVertex, S: ClipPlane>(
    triangle: [V; 3], planes: &[&S], b: &mut Budget,
) -> Result<Arrangement<V>> {
    arrange(&triangle, planes, b, false)
}
fn arrange<V: ClipVertex, S: ClipPlane>(
    polygon: &[V], planes: &[&S], b: &mut Budget, dense: bool,
) -> Result<Arrangement<V>> {
    let baseline = b.bytes;
    let result = job(polygon, planes, b, dense);
    b.bytes = baseline + result.as_ref().map_or(0, Arrangement::retained_bytes);
    result
}
fn push_span(spans: &mut Vec<Span>, span: Span, live: &mut usize, b: &mut Budget) -> Result<()> {
    *live = live
        .checked_add(span.end - span.start)
        .ok_or(Error::Limit)?;
    if *live > b.limits.vertices {
        return Err(Error::Limit);
    }
    b.reserve(spans, spans.len() + 1, MAX_PARTS)?;
    b.take(1)?;
    spans.push(span);
    Ok(())
}
fn compact<V: ClipVertex>(current: &mut Arrangement<V>, live: usize, b: &mut Budget) -> Result<()> {
    b.add(size_of::<Vec<V>>())?;
    let mut vertices = Vec::new();
    b.reserve(&mut vertices, live, b.limits.vertices)?;
    for span in &mut current.spans {
        let start = vertices.len();
        b.take(span.end - span.start)?;
        vertices.extend_from_slice(&current.vertices[span.start..span.end]);
        *span = Span {
            start,
            end: vertices.len(),
        };
    }
    let retired = std::mem::replace(&mut current.vertices, vertices);
    let bytes = retired.capacity() * size_of::<V>();
    drop(retired);
    b.release(bytes + size_of::<Vec<V>>());
    Ok(())
}
fn job<V: ClipVertex, S: ClipPlane>(
    triangle: &[V],
    planes: &[&S],
    b: &mut Budget,
    dense: bool,
) -> Result<Arrangement<V>> {
    if triangle.len()<3||planes.len() > 262_144 {
        return Err(Error::Limit);
    }
    b.take(triangle.len().checked_mul(2).ok_or(Error::Limit)?)?;
    if !triangle
        .iter()
        .all(|v| v.point().iter().all(|x| x.is_finite() && x.abs() <= 1e8))
    {
        return Err(Error::Invalid);
    }
    let mut current = Arrangement::new(b)?;
    for &v in triangle {
        current.vertex(v, b)?;
    }
    current.finish(0, b)?;
    b.add(size_of::<Vec<f64>>() + size_of::<Vec<Span>>())?;
    let mut distances = Vec::new();
    let mut next = Vec::new();
    let mut live = triangle.len();
    for plane in planes {
        b.take(1)?;
        // The arena never exceeds the original vertex cap. Dead history is
        // compacted between planes; old/new allocation overlap stays charged.
        if current.vertices.len() > live.saturating_mul(2) {
            compact(&mut current, live, b)?;
        }
        next.clear();
        let mut next_live = 0;
        for ordinal in 0..current.spans.len() {
            b.take(1)?;
            let span = current.spans[ordinal];
            let len = span.end - span.start;
            distances.clear();
            b.reserve(&mut distances, len, b.limits.vertices)?;
            let (mut positive, mut negative) = (false, false);
            for v in &current.vertices[span.start..span.end] {
                b.take(1)?;
                let d = plane.distance(v.point());
                if !d.is_finite() {
                    return Err(Error::Invalid);
                }
                positive |= d > EPS;
                negative |= d < -EPS;
                distances.push(d);
            }
            if !positive || !negative {
                push_span(&mut next, span, &mut next_live, b)?;
                continue;
            }
            // Same indices, operations, EPS and left/right order as job().
            // No slice into the arena survives a possible reserve/reallocation.
            for left in [true, false] {
                let start = current.vertices.len();
                for i in 0..len {
                    b.take(1)?;
                    let j = (i + 1) % len;
                    let (da, db) = (distances[i], distances[j]);
                    let a = current.vertices[span.start + i];
                    let c = current.vertices[span.start + j];
                    if if left { da >= -EPS } else { da <= EPS } {
                        current.vertex(a, b)?;
                    }
                    if (da > EPS && db < -EPS) || (da < -EPS && db > EPS) {
                        current.vertex(a.between(c, da / (da - db)), b)?;
                    }
                }
                let end = current.vertices.len();
                push_span(&mut next, Span { start, end }, &mut next_live, b)?;
            }
        }
        std::mem::swap(&mut current.spans, &mut next);
        live = next_live;
    }
    if dense && current.vertices.len() != live {
        compact(&mut current, live, b)?;
    }
    Ok(current)
}
