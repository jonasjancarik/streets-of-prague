//! Source map/bridgeWalk.ts compilation and ground sampling.
use crate::{road_height::Side, source_math::hypot2};
use serde::{Deserialize, Serialize};
use sop_core::network::RawStreetEdge;
pub(crate) mod rails;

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
#[derive(Clone, Copy)]
struct Join {
    x: f64,
    y: f64,
    ux: f64,
    uy: f64,
    width: f64,
    level: i32,
    square: bool,
}
impl Join {
    fn height(self, s: f64) -> f64 {
        if self.square {
            193.43 + 0.061 * s
        } else {
            192.94 + 0.046 * s
        }
    }
    fn blend(self, x: f64, y: f64, h: f64, reference: f64) -> f64 {
        let (dx, dy) = (x - self.x, y - self.y);
        let s = dx * self.ux + dy * self.uy;
        let across = (dx * self.uy - dy * self.ux).abs();
        let (outside, inside) = if self.square {
            ((s + 27.) / 5., (16. - s) / 3.)
        } else {
            (s + 13., 1.8 - s)
        };
        let mix = clamp01(outside.min(inside).min(self.width / 2. + 1. - across));
        h + (self.height(s) - reference - h) * mix * mix * (3. - 2. * mix)
    }
}
#[derive(Clone, Copy)]
struct Path<'a> {
    u: &'a str,
    v: &'a str,
    bridge: bool,
    level: i32,
    width: f64,
    pts: &'a [[f64; 2]],
}
fn charles<'a>(paths: impl Iterator<Item = Path<'a>> + Clone) -> Result<Option<Fit>, PrepareError> {
    let stub = paths
        .clone()
        .find(|p| p.u == "2455467935" && p.v == "5070400055" && p.bridge);
    let square = paths
        .clone()
        .find(|p| p.u == "295173688" && p.v == "5010098613");
    let east = paths
        .clone()
        .find(|p| p.u == "1083674658" && p.v == "2596760291" && p.bridge);
    for (p, level, square) in [
        stub.map(|p| {
            let l = p.level;
            (p, l, false)
        }),
        square.zip(east).map(|(p, b)| (p, b.level, true)),
    ]
    .into_iter()
    .flatten()
    {
        if level == 0 || p.pts.len() < if square { 3 } else { 2 } {
            continue;
        }
        let [x, y] = p.pts[if square { 1 } else { p.pts.len() - 1 }];
        let [ex, ey] = p.pts[0];
        if ![x, y, ex, ey, p.width].into_iter().all(scalar) || p.width <= 0. {
            return Err(PrepareError::Invalid);
        }
        let length = hypot2(ex - x, ey - y);
        if length > 0.01 {
            let r = if square { 34. } else { 19. };
            return Ok(Some(Fit {
                box_: [x - r, y - r, x + r, y + r],
                segments: Vec::new(),
                join: Some(Join {
                    x,
                    y,
                    ux: (ex - x) / length,
                    uy: (ey - y) / length,
                    width: p.width,
                    level,
                    square,
                }),
            }));
        }
    }
    Ok(None)
}
impl Fit {
    pub(crate) fn deck_ramp(
        &self,
        level: i32,
        grid: &crate::levels::Grid,
        reference: f64,
    ) -> Option<crate::levels::Ramp> {
        let j = self.join.filter(|j| j.level == level)?;
        let at = |s: f64| [j.x + s * j.ux, j.y + s * j.uy, j.height(s)];
        let mut inside = at(if j.square { 22. } else { 16. });
        inside[2] = grid.sample(inside[0], inside[1]) + reference;
        inside[2].is_finite().then(|| crate::levels::Ramp {
            fallback: false,
            feather: None,
            bounds: None,
            w: j.width + 0.6,
            pts: vec![at(-1.5), at(0.), inside],
        })
    }
}
pub(crate) fn deck_for_tile(tile: &crate::TileMetadata) -> Result<Option<Fit>, PrepareError> {
    if tile.walk.len() > Limits::default().edges {
        return Err(PrepareError::Limit);
    }
    charles(tile.walk.iter().filter_map(|e| {
        Some(Path {
            u: e.u.as_deref()?,
            v: e.v.as_deref()?,
            bridge: e.bridge,
            level: e.level.unwrap_or(0),
            width: e.width.unwrap_or(f64::NAN),
            pts: &e.pts,
        })
    }))
}
pub struct Fit {
    join: Option<Join>,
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
/// Source tiles.ts selects the lower walk only on a bridge page. Borrow
/// the decoded paths directly, without copying the complete graph per tile.
pub(crate) fn for_tile(tile: &crate::TileMetadata) -> Result<Option<Box<Fit>>, PrepareError> {
    if !tile
        .structures
        .iter()
        .any(|s| s.kind == crate::levels::Kind::Bridge)
    {
        return Ok(None);
    }
    if tile.walk.len() > Limits::default().edges {
        return Err(PrepareError::Limit);
    }
    if crate::rokytka::active(tile) {
        let (box_,segment)=crate::rokytka::walk(tile.r#box);
        return Ok(Some(Box::new(Fit{box_,segments:vec![segment],join:None})))
    }
    if let Some(join) = deck_for_tile(tile)? {
        return Ok(Some(Box::new(join)));
    }
    if !tile
        .walk
        .iter()
        .any(|e| [e.u.as_deref(), e.v.as_deref()].contains(&Some("1238413407")))
    {
        return Ok(None);
    }
    let limits = Limits::default();
    let mut work = 0;
    let mut capacity = 0;
    let mut scratch = 0;
    add(&mut work, tile.walk.len(), limits.edges)?;
    let ways = tile.walk.iter().map(|e| {
        let u = e.u.as_deref()?;
        let v = e.v.as_deref()?;
        if e.bridge || e.tunnel || e.level.unwrap_or(0) != 0 || e.pts.len() < 2 {
            return None;
        }
        Some(Way {
            u,
            v,
            hw: &e.hw,
            pts: &e.pts,
            width: e.width.unwrap_or(f64::NAN),
            z: landing(u)?,
            end: landing(v)?,
        })
    });
    for e in ways.clone().flatten() {
        add(&mut work, e.pts.len(), limits.work)?;
        add(&mut capacity, e.pts.len() - 1, limits.segments)?;
        scratch = scratch.max(e.pts.len() - 1);
        if !scalar(e.width) || e.pts.iter().flatten().any(|v| !scalar(*v)) {
            return Err(PrepareError::Invalid);
        }
    }
    build(
        ways,
        limits,
        std::mem::size_of::<Fit>(),
        work,
        capacity,
        scratch,
    )
    .map(|p| p.map(Box::new))
}
struct Way<'a> {
    u: &'a str,
    v: &'a str,
    hw: &'a str,
    pts: &'a [[f64; 2]],
    width: f64,
    z: f64,
    end: f64,
}
/// After road grades, before the carriageway drop. The native sampler's
/// omitted side already denotes Source false. Keep water on its own bank.
#[inline]
pub(crate) fn after_grade(
    fit: Option<&Fit>,
    point: [f64; 2],
    side: Option<u8>,
    reference: f64,
    h: f64,
) -> f64 {
    let Some(fit) = fit else { return h };
    sample(
        Some(fit),
        point[0],
        point[1],
        side.map(Side::Label),
        reference,
        |_, _, _| Ok::<_, ()>(h),
    )
    .unwrap_or(f64::NAN)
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
    if let Some(join) = charles(ways.iter().map(|e| Path {
        u: &e.u,
        v: &e.v,
        bridge: e.bridge,
        level: e.level.unwrap_or(0),
        width: e.width,
        pts: &e.pts,
    }))? {
        return Ok(Some(join));
    }
    if !ways
        .iter()
        .any(|e| e.u == "1238413407" || e.v == "1238413407")
    {
        return Ok(None);
    }
    let rows = ways.iter().map(|e| {
        eligible(e).map(|(z, end)| Way {
            u: &e.u,
            v: &e.v,
            hw: &e.hw,
            pts: &e.pts,
            width: e.width,
            z,
            end,
        })
    });
    build(rows, limits, bytes, work, capacity, scratch)
}
fn build<'a>(
    ways: impl Iterator<Item = Option<Way<'a>>>,
    limits: Limits,
    mut bytes: usize,
    mut work: usize,
    capacity: usize,
    scratch: usize,
) -> Result<Option<Fit>, PrepareError> {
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
        let Some(e) = e else {
            continue;
        };
        let (z, end) = (e.z, e.end);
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
                    rail(e.u, e.v) - rail(e.v, e.u)
                } else {
                    0
                },
            });
            s += d;
        }
    }
    Ok((!segments.is_empty()).then_some(Fit {
        box_,
        segments,
        join: None,
    }))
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
    if let Some(j) = fit.join {
        return Ok(j.blend(x, y, h, reference));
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

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn west_abutment_uses_survey_at_zero_and_real_deck_interior() {
        let fit = charles(std::iter::once(Path {
            u: "2455467935",
            v: "5070400055",
            bridge: true,
            level: 2,
            width: 4.,
            pts: &[[4., 0.], [0., 0.]],
        }))
        .unwrap()
        .unwrap();
        let g = crate::levels::Grid {
            heights: vec![14.; 4],
            n: 2,
            step: 16.,
            corner: [0.; 2],
        };
        let ramp = fit.deck_ramp(2, &g, 180.).unwrap();
        assert_eq!(ramp.pts[1], [0., 0., 192.94]);
        assert_eq!(ramp.pts[2], [16., 0., 194.]);
        assert_eq!(
            after_grade(Some(&fit), [0., 0.], None, 180., 5.),
            192.94 - 180.
        );
        assert_eq!(after_grade(Some(&fit), [0., 0.], Some(1), 180., 5.), 5.);
    }
}
