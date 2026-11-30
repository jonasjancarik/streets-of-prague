//! The final source finish() height/depth evaluation and Float32 array handoff.
use super::{Budget, Conformed, Error, Limits};
use crate::road_height::Side;
use std::mem::size_of;

pub trait DrapeSource {
    type Error;
    fn height(&mut self, x: f64, y: f64, side: Side) -> Result<f64, Self::Error>;
    /// The actual layer's kerbDepth(x,y), after its height call. The source lies
    /// policy belongs to this complete provider, never to a guessed mesh kind.
    fn depth(&mut self, x: f64, y: f64) -> Result<f64, Self::Error>;
}
pub struct Arrays {
    pub positions: Vec<[f32; 3]>,
    pub normals: Vec<[f32; 3]>,
    pub indices: Vec<u32>,
    pub alpha: Option<Vec<f32>>,
    pub work: u64,
    pub peak_bytes: usize,
}
/// Completes only the source height-present tail after actual cuts/conformity.
/// Certified nonfinite numeric results remain present in the CPU arrays. A
/// native GPU admission must validate them without silently dropping vertices.
pub fn pack_draped<P: DrapeSource>(
    previous: Conformed,
    afloat: bool,
    source: &mut P,
    limits: Limits,
) -> Result<Arrays, Error<P::Error>> {
    let hard = Limits::default();
    if limits.vertices > hard.vertices
        || limits.indices > hard.indices
        || limits.bytes > hard.bytes
        || limits.work > hard.work
        || previous.prepared.work > limits.work
        || previous.prepared.peak_bytes > limits.bytes
    {
        return Err(Error::Limit);
    }
    let mut g = previous.prepared.geometry;
    let sides = previous.sides;
    if g.positions.len() > limits.vertices || g.indices.len() > limits.indices {
        return Err(Error::Limit);
    }
    if !g.indices.len().is_multiple_of(3)
        || g.extra
            .as_ref()
            .is_some_and(|v| v.len() != g.positions.len())
        || sides.as_ref().is_some_and(|v| v.len() != g.positions.len())
    {
        return Err(Error::Invalid);
    }
    let mut b = Budget {
        cancel: None,
        limits,
        bytes: 0,
        peak: previous.prepared.peak_bytes,
        work: previous.prepared.work,
    };
    b.add(
        g.retained_bytes()
            + sides.as_ref().map_or(0, Vec::capacity)
            + size_of::<Arrays>()
            + size_of::<Budget>(),
    )?;
    b.take(g.positions.len() + g.indices.len())?;
    if !g
        .positions
        .iter()
        .flatten()
        .all(|v| v.is_finite() && v.abs() <= 1e6)
        || !g.indices.iter().all(|&i| i < g.positions.len())
    {
        return Err(Error::Invalid);
    }
    for (i, p) in g.positions.iter_mut().enumerate() {
        let (x, y) = (p[0], -p[2]);
        let side = if afloat {
            Side::Label(1)
        } else {
            sides.as_ref().map_or(Side::False, |v| Side::Label(v[i]))
        };
        b.take(1)?;
        let h = source.height(x, y, side).map_err(Error::Refine)?;
        b.take(1)?;
        let depth = source.depth(x, y).map_err(Error::Refine)?;
        p[1] = h - depth;
    }
    let mut out = Arrays {
        positions: Vec::new(),
        normals: Vec::new(),
        indices: Vec::new(),
        alpha: g.extra.as_ref().map(|_| Vec::new()),
        work: 0,
        peak_bytes: 0,
    };
    b.reserve(&mut out.positions, g.positions.len(), limits.vertices)?;
    b.reserve(&mut out.normals, g.positions.len(), limits.vertices)?;
    b.take(g.positions.len())?;
    out.positions
        .extend(g.positions.iter().map(|p| p.map(|v| v as f32)));
    out.normals.resize(g.positions.len(), [0., 1., 0.]);
    b.reserve(&mut out.indices, g.indices.len(), limits.indices)?;
    b.take(g.indices.len())?;
    out.indices.extend(g.indices.iter().map(|&i| i as u32));
    if let (Some(input), Some(alpha)) = (&g.extra, &mut out.alpha) {
        b.reserve(alpha, input.len(), limits.vertices)?;
        b.take(input.len())?;
        alpha.extend(input.iter().map(|&v| v as f32));
    }
    out.work = b.work;
    out.peak_bytes = b.peak;
    Ok(out)
}
