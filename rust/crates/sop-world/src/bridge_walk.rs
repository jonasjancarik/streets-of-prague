//! Actual map/bridgeWalk.ts compilation and scalar wrapper. Preparation does not
//! certify effective tile selection, stream lifetime, handrail or native inputs.
use crate::{road_height::Side, source_math::hypot2};
use serde::{Deserialize, Serialize};
use sop_core::network::RawStreetEdge;

#[derive(Clone, Copy)]
pub struct Limits {
    pub edges: usize,
    pub vertices: usize,
    pub segments: usize,
    pub text: usize,
    pub bytes: usize,
    pub work: usize,
}
impl Default for Limits {
    fn default() -> Self {
        Self {
            edges: 65_536,
            vertices: 131_072,
            segments: 131_072,
            text: 4 * 1024 * 1024,
            bytes: 64 * 1024 * 1024,
            work: 4_000_000,
        }
    }
}
#[derive(Debug, PartialEq, Eq)]
pub enum PrepareError {
    Invalid,
    Limit,
    Allocation,
}
#[derive(Debug, PartialEq, Eq)]
pub enum QueryError<E> {
    Invalid,
    Base(E),
}
#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub struct Segment {
    pub rail: i8,
    pub x: f64,
    pub y: f64,
    pub dx: f64,
    pub dy: f64,
    pub d2: f64,
    pub z: f64,
    pub dz: f64,
    pub half: f64,
}
pub struct Fit {
    box_: [f64; 4],
    segments: Vec<Segment>,
}
impl Fit {
    pub fn bounds(&self) -> [f64; 4] {
        self.box_
    }
    pub fn segments(&self) -> &[Segment] {
        &self.segments
    }
    pub fn retained_bytes(&self) -> usize {
        std::mem::size_of::<Self>() + self.segments.capacity() * std::mem::size_of::<Segment>()
    }
}
fn landing(id: &str) -> Option<f64> {
    Some(match id {
        "1238413407" => 187.,
        "1548698464" => 186.7,
        "3426549812" => 191.2,
        "354686149" | "3426549811" => 191.35,
        "3426549809" => 191.7,
        "3426549808" => 192.45,
        "3426549813" => 187.15,
        "3426549810" => 192.38,
        _ => return None,
    })
}
fn rail(u: &str, v: &str) -> i8 {
    i8::from(matches!(
        (u, v),
        ("1238413407", "3426549812") | ("3426549810", "3426549811") | ("3426549811", "3426549813")
    ))
}
fn eligible(e: &RawStreetEdge) -> Option<(f64, f64)> {
    let a = landing(&e.u)?;
    let b = landing(&e.v)?;
    (!e.bridge && !e.tunnel && e.level.unwrap_or(0) == 0 && e.pts.len() >= 2).then_some((a, b))
}
fn scalar(v: f64) -> bool {
    v.is_finite() && v.abs() <= 1e6
}
fn add(total: &mut usize, n: usize, limit: usize) -> Result<(), PrepareError> {
    *total = total.checked_add(n).ok_or(PrepareError::Limit)?;
    if *total > limit {
        return Err(PrepareError::Limit);
    }
    Ok(())
}
/// The caller must supply the complete actual ordered walk array. An empty slice
/// means certified source emptiness, never an unloaded or filtered tile.
pub fn compile(ways: &[RawStreetEdge], limits: Limits) -> Result<Option<Fit>, PrepareError> {
    let maximum = Limits::default();
    if limits.edges > maximum.edges
        || limits.vertices > maximum.vertices
        || limits.segments > maximum.segments
        || limits.text > maximum.text
        || limits.bytes > maximum.bytes
        || limits.work > maximum.work
        || ways.len() > limits.edges
    {
        return Err(PrepareError::Limit);
    }
    let mut bytes = std::mem::size_of::<Fit>();
    add(&mut bytes, std::mem::size_of_val(ways), limits.bytes)?;
    let (mut vertices, mut text, mut work, mut capacity, mut scratch) = (0, 0, 0, 0, 0);
    for e in ways {
        add(&mut work, 1, limits.work)?;
        add(&mut vertices, e.pts.len(), limits.vertices)?;
        add(&mut work, e.pts.len(), limits.work)?;
        for s in [&e.id, &e.u, &e.v, &e.hw]
            .into_iter()
            .chain(e.name.iter())
            .chain(e.surface.iter())
        {
            add(&mut text, s.capacity(), limits.text)?;
        }
        add(
            &mut bytes,
            e.pts
                .capacity()
                .checked_mul(16)
                .ok_or(PrepareError::Limit)?,
            limits.bytes,
        )?;
        if let Some(v) = &e.levels {
            add(
                &mut bytes,
                v.capacity()
                    .checked_mul(std::mem::size_of::<(f64, i32)>())
                    .ok_or(PrepareError::Limit)?,
                limits.bytes,
            )?;
        }
        if let Some(v) = &e.deck {
            add(
                &mut bytes,
                v.capacity().checked_mul(32).ok_or(PrepareError::Limit)?,
                limits.bytes,
            )?;
        }
        if !scalar(e.width) || e.pts.iter().flatten().any(|v| !scalar(*v)) {
            return Err(PrepareError::Invalid);
        }
        if eligible(e).is_some() {
            add(&mut capacity, e.pts.len() - 1, limits.segments)?;
            scratch = scratch.max(e.pts.len() - 1);
        }
    }
    add(&mut bytes, text, limits.bytes)?;
    if !ways
        .iter()
        .any(|e| e.u == "1238413407" || e.v == "1238413407")
    {
        return Ok(None);
    }
    add(
        &mut bytes,
        capacity
            .checked_mul(std::mem::size_of::<Segment>())
            .ok_or(PrepareError::Limit)?,
        limits.bytes,
    )?;
    add(
        &mut bytes,
        scratch.checked_mul(8).ok_or(PrepareError::Limit)?,
        limits.bytes,
    )?;
    let mut segments = Vec::new();
    segments
        .try_reserve_exact(capacity)
        .map_err(|_| PrepareError::Allocation)?;
    let mut lengths = Vec::new();
    lengths
        .try_reserve_exact(scratch)
        .map_err(|_| PrepareError::Allocation)?;
    let mut box_ = [
        f64::INFINITY,
        f64::INFINITY,
        f64::NEG_INFINITY,
        f64::NEG_INFINITY,
    ];
    for e in ways {
        add(&mut work, 1, limits.work)?;
        let Some((z, end)) = eligible(e) else {
            continue;
        };
        let half = (e.width / 2.).clamp(1., 2.);
        lengths.clear();
        let mut total = 0.;
        for p in e.pts.windows(2) {
            add(&mut work, 1, limits.work)?;
            let d = hypot2(p[1][0] - p[0][0], p[1][1] - p[0][1]);
            lengths.push(d);
            total += d;
        }
        let mut s = 0.;
        for (p, &d) in e.pts.windows(2).zip(&lengths) {
            add(&mut work, 1, limits.work)?;
            if d < 0.001 {
                continue;
            }
            let [x, y] = p[0];
            let [bx, by] = p[1];
            let pad = half + 1.4;
            box_[0] = box_[0].min(x - pad).min(bx - pad);
            box_[1] = box_[1].min(y - pad).min(by - pad);
            box_[2] = box_[2].max(x + pad).max(bx + pad);
            box_[3] = box_[3].max(y + pad).max(by + pad);
            segments.push(Segment {
                x,
                y,
                dx: bx - x,
                dy: by - y,
                d2: d * d,
                z: z + (end - z) * s / total,
                dz: (end - z) * d / total,
                half,
                rail: if e.hw == "steps" {
                    rail(&e.u, &e.v) - rail(&e.v, &e.u)
                } else {
                    0
                },
            });
            s += d;
        }
    }
    Ok((!segments.is_empty()).then_some(Fit { box_, segments }))
}
#[expect(
    clippy::manual_clamp,
    reason = "Source Math.max(0,Math.min(1,-0)) returns positive zero; f64::clamp preserves negative zero"
)]
fn clamp01(v: f64) -> f64 {
    // JS Math.max(0, Math.min(1, -0)) returns +0.
    if v <= 0. {
        0.
    } else if v >= 1. {
        1.
    } else {
        v
    }
}
/// Exact withBridgeWalk wrapper. None is certified absent fit; it preserves the
/// original callback and omitted side. Installed fit defaults side before base.
pub fn sample<E>(
    fit: Option<&Fit>,
    x: f64,
    y: f64,
    side: Option<Side>,
    reference: f64,
    mut base: impl FnMut(f64, f64, Option<Side>) -> Result<f64, E>,
) -> Result<f64, QueryError<E>> {
    if !scalar(x) || !scalar(y) || !scalar(reference) {
        return Err(QueryError::Invalid);
    }
    let Some(fit) = fit else {
        return base(x, y, side).map_err(QueryError::Base);
    };
    let side = Some(side.unwrap_or(Side::False));
    let h = base(x, y, side).map_err(QueryError::Base)?;
    let [x0, y0, x1, y1] = fit.box_;
    if matches!(side, Some(Side::True | Side::Label(1))) || x < x0 || x > x1 || y < y0 || y > y1 {
        return Ok(h);
    }
    let mut nearest = f64::INFINITY;
    let mut target = h;
    let mut width = 0.;
    for s in &fit.segments {
        let dx = x - s.x;
        let dy = y - s.y;
        let t = clamp01((dx * s.dx + dy * s.dy) / s.d2);
        let a = dx - t * s.dx;
        let b = dy - t * s.dy;
        let d = a * a + b * b;
        if d < nearest {
            nearest = d;
            target = s.z + t * s.dz - reference;
            width = s.half;
        }
    }
    let mix = clamp01((width + 1.4 - nearest.sqrt()) / 1.4);
    Ok(h + (target - h) * mix * mix * (3. - 2. * mix))
}
