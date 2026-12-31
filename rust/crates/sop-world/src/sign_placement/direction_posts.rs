use super::{
    Budget, Environment, Error, Limits,
    directions::{self, DirectionKind, DirectionSign, Face, Layout},
    posts,
};
use serde::Serialize;
use std::mem::size_of;
#[derive(Debug, Serialize)]
pub struct GantryPlacement {
    pub left: f64,
    pub right: f64,
    pub lw: f64,
    pub arm: bool,
    pub legs: Vec<f64>,
    pub z: f64,
    pub from: f64,
    pub chords: [f64; 2],
    pub bottom: f64,
    pub top: f64,
}
#[derive(Debug, Serialize)]
pub struct BodyPlacement {
    pub source_sign: usize,
    pub part: usize,
    pub x: f64,
    pub y: f64,
    pub z: f64,
    pub angle: f64,
    pub wall: bool,
    pub mids: Vec<f64>,
    pub gantry: Option<GantryPlacement>,
}
pub struct PreparedDirections {
    pub layout: Layout,
    pub bodies: Vec<BodyPlacement>,
    pub posts: Vec<[f32; 4]>,
    pub post_parts: Vec<i32>,
    pub work: u64,
    pub queries: usize,
}
fn at(s: &DirectionSign, dx: f64, dy: f64, d: f64) -> [f64; 2] {
    [s.x + dx * d, s.y + dy * d]
}
fn edge(
    s: &DirectionSign,
    dx: f64,
    dy: f64,
    dir: f64,
    e: &mut impl Environment,
    b: &mut Budget,
) -> Result<f64, Error> {
    let [x, y] = at(s, dx, dy, 0.);
    if !posts::road(e, x, y, b)? {
        return Ok(dir * s.gantry.as_ref().ok_or(Error::Invalid)?.half);
    }
    let mut d = 0.;
    while d < 20. {
        let [x, y] = at(s, dx, dy, dir * (d + 0.25));
        if !posts::road(e, x, y, b)? {
            break;
        }
        d += 0.25;
    }
    Ok(dir * d)
}
fn minimum(a: f64, b: f64) -> f64 {
    if a == 0. && b == 0. {
        if a.is_sign_negative() || b.is_sign_negative() {
            -0.
        } else {
            0.
        }
    } else {
        a.min(b)
    }
}
fn gantry(
    s: &DirectionSign,
    own: &[Face],
    e: &mut impl Environment,
    b: &mut Budget,
) -> Result<Option<GantryPlacement>, Error> {
    let g = s.gantry.as_ref().ok_or(Error::Invalid)?;
    let dx = s.angle.cos();
    let dy = s.angle.sin();
    let (mut left, mut right) = (edge(s, dx, dy, -1., e, b)?, edge(s, dx, dy, 1., e, b)?);
    if right - left < 2.5 * g.lanes || right - left > 5. * g.lanes + 4. {
        left = -g.half;
        right = g.half;
    }
    let lw = (right - left) / g.lanes;
    let mut arm = true;
    for f in own {
        b.take(1)?;
        let p = &g.panels[f.panel.ok_or(Error::Invalid)?];
        if p.first < (g.lanes / 2.).ceil() {
            arm = false;
            break;
        }
    }
    let mut legs = b.reserve(if arm { 1 } else { 2 })?;
    if !arm {
        legs.push(left - 1.);
    }
    legs.push(right + 1.);
    let mut z = None;
    for &d in &legs {
        let [x, y] = at(s, dx, dy, d);
        if posts::on_tracks(e, x, y, b)? {
            b.bytes -= legs.capacity() * size_of::<f64>();
            return Ok(None);
        }
        let h = posts::height(e, x, y, b)?;
        if h.is_finite() {
            z = Some(z.map_or(h, |v| minimum(v, h)));
        }
    }
    let Some(z) = z else {
        let bytes = legs.capacity() * 8;
        drop(legs);
        b.bytes -= bytes;
        return Ok(None);
    };
    let mut tallest = f64::NEG_INFINITY;
    for f in own {
        b.take(1)?;
        tallest = tallest.max(f.h);
    }
    let bottom = 5.3;
    let top = bottom + tallest;
    let from = if arm {
        let mut from = f64::INFINITY;
        for f in own {
            b.take(1)?;
            let p = &g.panels[f.panel.ok_or(Error::Invalid)?];
            from = minimum(from, left + p.first * lw);
        }
        from - 0.4
    } else {
        legs[0]
    };
    Ok(Some(GantryPlacement {
        left,
        right,
        lw,
        arm,
        legs,
        z,
        from,
        chords: [bottom + 0.3, top - 0.3],
        bottom,
        top,
    }))
}
fn push_post(
    out: &mut PreparedDirections,
    x: f64,
    y: f64,
    wall: bool,
    count: usize,
    part: i32,
    b: &mut Budget,
) -> Result<(), Error> {
    b.take(1)?;
    b.grow(&mut out.posts, b.limits.posts)?;
    b.grow(&mut out.post_parts, b.limits.posts)?;
    out.posts
        .push([x as f32, y as f32, if wall { 1. } else { 0. }, count as f32]);
    out.post_parts.push(part);
    Ok(())
}
pub(super) fn place(
    layout: Layout,
    e: &mut impl Environment,
    b: &mut Budget,
) -> Result<PreparedDirections, Error> {
    let mut out = PreparedDirections {
        layout,
        bodies: Vec::new(),
        posts: Vec::new(),
        post_parts: Vec::new(),
        work: 0,
        queries: 0,
    };
    let mut cursor = 0;
    for i in 0..out.layout.signs.len() {
        b.take(1)?;
        let start = cursor;
        while cursor < out.layout.faces.len() && out.layout.faces[cursor].source_sign == i {
            b.take(1)?;
            cursor += 1;
        }
        let s = &out.layout.signs[i];
        let own = &out.layout.faces[start..cursor];
        let count = own.len();
        let part = out.bodies.len();
        let dx = s.angle.cos();
        let dy = s.angle.sin();
        if s.kind == DirectionKind::Gantry && s.gantry.is_some() && !own.is_empty() {
            let Some(g) = gantry(s, own, e, b)? else {
                continue;
            };
            let (x, y, angle) = (s.x, s.y, s.angle);
            let z = g.z;
            let mut raw = b.reserve(g.legs.len())?;
            for &d in &g.legs {
                raw.push([x + dx * d, y + dy * d]);
            }
            for &[x, y] in &raw {
                push_post(&mut out, x, y, false, count, -1, b)?;
            }
            let bytes = raw.capacity() * size_of::<[f64; 2]>();
            drop(raw);
            b.bytes -= bytes;
            b.grow(&mut out.bodies, b.limits.directions)?;
            out.bodies.push(BodyPlacement {
                source_sign: i,
                part,
                x,
                y,
                z,
                angle,
                wall: false,
                mids: Vec::new(),
                gantry: Some(g),
            });
            continue;
        }
        let Some(at) = posts::standing(s.x, s.y, s.angle, e, b)? else {
            continue;
        };
        if own.is_empty() {
            continue;
        }
        if s.kind == DirectionKind::Board {
            let f = &own[0];
            if at.wall {
                continue;
            }
            let cx = at.x + dx * f.w / 2.;
            let cy = at.y + dy * f.w / 2.;
            let mut blocked = false;
            for t in [0., 0.5, 1.] {
                let (x, y) = (at.x + dx * f.w * t, at.y + dy * f.w * t);
                if posts::inside(e, x, y, b)? || posts::on_tracks(e, x, y, b)? {
                    blocked = true;
                    break;
                }
            }
            if blocked {
                continue;
            }
            let z = posts::height(e, cx, cy, b)?;
            if !z.is_finite() {
                continue;
            }
            let legs = f.w / 2. - 0.35;
            let angle = s.angle;
            let left = [cx - dx * legs, cy - dy * legs];
            let right = [cx + dx * legs, cy + dy * legs];
            push_post(&mut out, left[0], left[1], false, 1, part as i32, b)?;
            push_post(&mut out, right[0], right[1], false, 1, part as i32, b)?;
            b.grow(&mut out.bodies, b.limits.directions)?;
            out.bodies.push(BodyPlacement {
                source_sign: i,
                part,
                x: cx,
                y: cy,
                z,
                angle,
                wall: false,
                mids: Vec::new(),
                gantry: None,
            });
            continue;
        }
        let z = posts::height(e, at.x, at.y, b)?;
        if !z.is_finite() {
            continue;
        }
        let mut mids = b.reserve::<f64>(count)?;
        b.take(count)?;
        mids.resize(count, 0.);
        let mut y = 2.2;
        for k in (0..count).rev() {
            b.take(1)?;
            mids[k] = y + own[k].h / 2.;
            y += own[k].h + 0.04;
        }
        let angle = s.angle;
        push_post(&mut out, at.x, at.y, at.wall, count, part as i32, b)?;
        b.grow(&mut out.bodies, b.limits.directions)?;
        out.bodies.push(BodyPlacement {
            source_sign: i,
            part,
            x: at.x,
            y: at.y,
            z,
            angle,
            wall: at.wall,
            mids,
            gantry: None,
        });
    }
    out.work = b.work;
    out.queries = b.queries;
    Ok(out)
}
pub fn prepare_directions(
    signs: &[DirectionSign],
    e: &mut impl Environment,
    limits: Limits,
) -> Result<PreparedDirections, Error> {
    let mut b = Budget::new(limits)?;
    b.bytes(size_of::<PreparedDirections>())?;
    directions::inspect(signs, &mut b)?;
    let layout = directions::layout_in(signs, &mut b)?;
    place(layout, e, &mut b)
}
impl PreparedDirections {
    pub fn retained_bytes(&self) -> usize {
        size_of::<Self>() - size_of::<Layout>()
            + self.layout.retained_bytes()
            + self.bodies.capacity() * size_of::<BodyPlacement>()
            + self.posts.capacity() * size_of::<[f32; 4]>()
            + self.post_parts.capacity() * size_of::<i32>()
            + self
                .bodies
                .iter()
                .map(|p| {
                    p.mids.capacity() * 8 + p.gantry.as_ref().map_or(0, |g| g.legs.capacity() * 8)
                })
                .sum::<usize>()
    }
    pub fn validate_native_data(&self) -> Result<(), Error> {
        if self.posts.len() != self.post_parts.len() {
            return Err(Error::Invalid);
        }
        for row in &self.posts {
            if row.iter().any(|v| !v.is_finite()) {
                return Err(Error::Invalid);
            }
        }
        for body in &self.bodies {
            if [body.x, body.y, body.z, body.angle]
                .into_iter()
                .any(|v| !v.is_finite() || (v as f32).is_infinite())
            {
                return Err(Error::Invalid);
            }
        }
        Ok(())
    }
}
