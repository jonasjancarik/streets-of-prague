use super::parts::{Color, Counts, Palette, Parts};
use super::*;
use crate::sign_placement::{DirectionKind, Face, PreparedWorker, Shape, Style};
struct Ring {
    pts: [[f64; 2]; 24],
    len: usize,
}
impl Ring {
    fn slice(&self) -> &[[f64; 2]] {
        &self.pts[..self.len]
    }
}
fn outline(s: Style) -> Ring {
    let (a, b) = (s.w / 2., s.h / 2.);
    let mut out = Ring {
        pts: [[0.; 2]; 24],
        len: 4,
    };
    match s.shape {
        Shape::Disc => {
            out.len = 24;
            for (k, p) in out.pts.iter_mut().enumerate() {
                let angle = k as f64 * std::f64::consts::PI / 12.;
                *p = [angle.cos() * a, angle.sin() * a];
            }
        }
        Shape::Give => {
            out.len = 3;
            out.pts[..3].copy_from_slice(&[[-a, b], [0., -b], [a, b]]);
        }
        Shape::Diamond => out.pts[..4].copy_from_slice(&[[0., -b], [a, 0.], [0., b], [-a, 0.]]),
        Shape::Octagon => {
            out.len = 8;
            let r = a / (std::f64::consts::PI / 8.).cos();
            for (k, p) in out.pts.iter_mut().enumerate().take(8) {
                let angle = std::f64::consts::PI / 8. + k as f64 * std::f64::consts::PI / 4.;
                *p = [angle.cos() * r, angle.sin() * r];
            }
        }
        _ => out.pts[..4].copy_from_slice(&[[-a, -b], [a, -b], [a, b], [-a, b]]),
    }
    out
}
fn face_outline(f: &Face, w: f64) -> Ring {
    let (a, b, p) = (w / 2., f.h / 2., f.h / 2.);
    let mut out = Ring {
        pts: [[0.; 2]; 24],
        len: if f.point == 0 { 4 } else { 5 },
    };
    if f.point > 0 {
        out.pts[..5].copy_from_slice(&[[-a, -b], [a - p, -b], [a, 0.], [a - p, b], [-a, b]])
    } else if f.point < 0 {
        out.pts[..5].copy_from_slice(&[[-a, 0.], [-a + p, -b], [a, -b], [a, b], [-a + p, b]])
    } else {
        out.pts[..4].copy_from_slice(&[[-a, -b], [a, -b], [a, b], [-a, b]])
    }
    out
}
fn style(c: &Catalogue, id: u32, b: &mut Budget) -> Result<Style, Error> {
    let name = c.names().get(id as usize).ok_or(Error::Invalid)?;
    b.take(name.len() + 1)?;
    crate::sign_placement::style(name).ok_or(Error::Invalid)
}
#[derive(Clone, Copy, Default)]
struct MeshCount {
    vertices: usize,
    parts: usize,
    mounts: usize,
}
fn part_end(
    out: &mut Option<&mut MeshArrays>,
    counts: &mut Counts,
    limits: GeometryLimits,
    first: usize,
    count: usize,
    mount: Option<[f64; 4]>,
    b: &mut Budget,
) -> Result<(), Error> {
    b.take(1)?;
    counts.parts += 1;
    if counts.parts > limits.parts {
        return Err(Error::Limit);
    }
    if mount.is_some() {
        counts.mounts += 1;
        if counts.mounts > limits.mounts {
            return Err(Error::Limit);
        }
    }
    if let Some(out) = out.as_deref_mut() {
        if out.ranges.len() >= out.ranges.capacity() {
            return Err(Error::Invalid);
        }
        out.ranges.push([first as f32, count as f32]);
        if let Some([x, y, z, a]) = mount {
            out.mounts.push([
                x as f32,
                y as f32,
                z as f32,
                a as f32,
                first as f32,
                count as f32,
            ]);
        }
    }
    Ok(())
}
fn traffic(
    worker: &PreparedWorker,
    c: Option<&Catalogue>,
    mut output: Option<&mut MeshArrays>,
    l: GeometryLimits,
    counts: &mut Counts,
    palette: &Palette,
    b: &mut Budget,
) -> Result<MeshCount, Error> {
    let base = *counts;
    let Some(posts) = worker.traffic.as_ref() else {
        return Ok(MeshCount::default());
    };
    let c = c.ok_or(Error::Invalid)?;
    for post in &posts.posts {
        b.take(1)?;
        let first = counts.vertices - base.vertices;
        let mut mids = b.reserve::<f64>(post.signs.len())?;
        mids.resize(post.signs.len(), 0.);
        let mut y = if post.signs.len()==1 && c.names()[post.signs[0] as usize]=="keep right board"{0.45}else{2.1};
        let mut widest = f64::NEG_INFINITY;
        for k in (0..post.signs.len()).rev() {
            let s = style(c, post.signs[k], b)?;
            mids[k] = y + s.h / 2.;
            y += s.h + 0.05;
            widest = widest.max(s.w);
        }
        let cx = if post.wall { -(widest / 2. + 0.1) } else { 0. };
        {
            let mut o = Parts::new(
                output.as_deref_mut(),
                b,
                l,
                counts,
                [0.5 / c.cols() as f64, 1. - 0.5 / c.cols() as f64],
                math::placed(post.x, post.y, post.z, post.angle),
                palette,
            )?;
            if post.wall {
                for (k, sign) in post.signs.iter().enumerate() {
                    let s = crate::sign_placement::style(&c.names()[*sign as usize])
                        .ok_or(Error::Invalid)?;
                    for side in [-1., 1.] {
                        let ay = mids[k] + side * s.h * 0.3;
                        o.block(
                            [cx - 0.02, 0.06],
                            [ay - 0.015, ay + 0.015],
                            [-0.015, 0.015],
                            Color::Grey,
                        )?;
                    }
                }
            } else {
                o.post(y - 0.05, 0., 0.03)?;
            }
            for (k, sign) in post.signs.iter().enumerate() {
                let s = crate::sign_placement::style(&c.names()[*sign as usize])
                    .ok_or(Error::Invalid)?;
                let scale = (128. - 2. * 3.) / s.w.max(s.h);
                let (w, h) = (s.w * scale, s.h * scale);
                let cell = (*sign as usize + 1) as f64;
                let cols = c.cols() as f64;
                let rx = (cell % cols) * 128. + (128. - w) / 2.;
                let ry = (cell / cols).floor() * 128. + (128. - h) / 2.;
                let size = cols * 128.;
                let uv = |x: f64, yy: f64| {
                    [
                        (rx + w / 2. + x * scale) / size,
                        1. - (ry + h / 2. - yy * scale) / size,
                    ]
                };
                let back = if post.wall { 0.02 } else { 0.03 + 0.025 };
                if !post.wall {
                    for side in [-1., 1.] {
                        o.block(
                            [cx - 0.035, cx + 0.035],
                            [
                                mids[k] + side * s.h * 0.28 - 0.02,
                                mids[k] + side * s.h * 0.28 + 0.02,
                            ],
                            [0., back],
                            Color::Grey,
                        )?;
                    }
                }
                o.plate(
                    outline(s).slice(),
                    [cx, mids[k]],
                    back,
                    if s.shape == Shape::Box { 0.16 } else { 0.015 },
                    uv,
                    s.shape == Shape::Box,
                )?;
            }
        }
        let count = counts.vertices - base.vertices - first;
        part_end(
            &mut output,
            counts,
            l,
            first,
            count,
            post.wall.then_some([post.x, post.y, post.z, post.angle]),
            b,
        )?;
        b.bytes -= mids.capacity() * size_of::<f64>();
    }
    Ok(MeshCount {
        vertices: counts.vertices - base.vertices,
        parts: counts.parts - base.parts,
        mounts: counts.mounts - base.mounts,
    })
}
fn directions(
    worker: &PreparedWorker,
    mut output: Option<&mut MeshArrays>,
    l: GeometryLimits,
    counts: &mut Counts,
    palette: &Palette,
    b: &mut Budget,
) -> Result<MeshCount, Error> {
    let base = *counts;
    let layout = &worker.directions.layout;
    let (mut cursor, mut accepted) = (0, 0);
    for (i, sign) in layout.signs.iter().enumerate() {
        b.take(1)?;
        let start = cursor;
        while cursor < layout.faces.len() && layout.faces[cursor].source_sign == i {
            cursor += 1;
            b.take(1)?;
        }
        let own = &layout.faces[start..cursor];
        let Some(body) = worker
            .directions
            .bodies
            .get(accepted)
            .filter(|p| p.source_sign == i)
        else {
            continue;
        };
        if body.part != accepted || own.is_empty() {
            return Err(Error::Invalid);
        }
        accepted += 1;
        let first = counts.vertices - base.vertices;
        {
            let mut o = Parts::new(
                output.as_deref_mut(),
                b,
                l,
                counts,
                [4. / layout.width as f64, 1. - 4. / layout.height as f64],
                math::placed(body.x, body.y, body.z, body.angle),
                palette,
            )?;
            if let Some(g) = &body.gantry {
                for &s in &g.legs {
                    o.post(g.top + 0.15, s, 0.17)?;
                    o.block(
                        [s - 0.4, s + 0.4],
                        [-0.3, 0.25],
                        [-0.4, 0.4],
                        Color::Footing,
                    )?;
                }
                let last = *g.legs.last().ok_or(Error::Invalid)?;
                for y in g.chords {
                    o.tube([g.from, y, 0.], [last, y, 0.], 0.08)?;
                }
                let (mut x, mut k) = (g.from, 0);
                while x < last - 0.2 {
                    let x1 = last.min(x + 1.4);
                    o.tube(
                        [x, g.chords[k % 2], 0.],
                        [x1, g.chords[(k + 1) % 2], 0.],
                        0.035,
                    )?;
                    x += 1.4;
                    k += 1;
                }
                for (j, f) in own.iter().enumerate() {
                    let p = &sign.gantry.as_ref().ok_or(Error::Invalid)?.panels
                        [f.panel.ok_or(Error::Invalid)?];
                    let span = (p.last - p.first + 1.) * g.lw - 0.3;
                    let w = f.w.min(span);
                    let stretch = w / f.w;
                    let cx = g.left + (p.first + p.last + 1.) / 2. * g.lw;
                    let my = g.bottom + f.h / 2.;
                    for side in [-1., 1.] {
                        o.block(
                            [cx + side * w * 0.35 - 0.04, cx + side * w * 0.35 + 0.04],
                            [my - f.h / 2. + 0.1, my + f.h / 2. - 0.1],
                            [0.05, 0.16],
                            Color::Grey,
                        )?;
                    }
                    let r = layout.rects[start + j];
                    o.plate(
                        face_outline(f, w).slice(),
                        [cx, my],
                        0.16,
                        0.06,
                        |x, yy| {
                            [
                                (r.x as f64 + r.w as f64 / 2. + x / stretch * f.px)
                                    / layout.width as f64,
                                1. - (r.y as f64 + r.h as f64 / 2. - yy * f.px)
                                    / layout.height as f64,
                            ]
                        },
                        false,
                    )?;
                }
            } else if sign.kind == DirectionKind::Board {
                let f = &own[0];
                let my = 2.2 + f.h / 2.;
                let legs = f.w / 2. - 0.35;
                for side in [-1., 1.] {
                    o.post(2.2 + f.h - 0.05, side * legs, 0.045)?;
                }
                for side in [-1., 1.] {
                    for t in [-0.3, 0.3] {
                        o.block(
                            [side * legs - 0.05, side * legs + 0.05],
                            [my + t * f.h - 0.03, my + t * f.h + 0.03],
                            [0., 0.06],
                            Color::Grey,
                        )?;
                    }
                }
                let r = layout.rects[start];
                o.plate(
                    face_outline(f, f.w).slice(),
                    [0., my],
                    0.06,
                    0.04,
                    |x, yy| {
                        [
                            (r.x as f64 + r.w as f64 / 2. + x * 150.) / layout.width as f64,
                            1. - (r.y as f64 + r.h as f64 / 2. - yy * 150.) / layout.height as f64,
                        ]
                    },
                    false,
                )?;
            } else {
                if body.mids.len() != own.len() {
                    return Err(Error::Invalid);
                }
                let mut y = 2.2;
                for f in own.iter().rev() {
                    y += f.h + 0.04;
                }
                let widest = own.iter().map(|f| f.w).fold(f64::NEG_INFINITY, f64::max);
                let cx = if body.wall { -(widest / 2. + 0.1) } else { 0. };
                if !body.wall {
                    o.post(y - 0.04, 0., 0.03)?;
                }
                for (j, f) in own.iter().enumerate() {
                    if body.wall {
                        for side in [-1., 1.] {
                            let ay = body.mids[j] + side * f.h * 0.28;
                            o.block(
                                [cx - 0.02, 0.06],
                                [ay - 0.015, ay + 0.015],
                                [-0.015, 0.015],
                                Color::Grey,
                            )?;
                        }
                    } else {
                        o.block(
                            [-0.035, 0.035],
                            [body.mids[j] - 0.02, body.mids[j] + 0.02],
                            [0., 0.03 + 0.025],
                            Color::Grey,
                        )?;
                    }
                    let r = layout.rects[start + j];
                    o.plate(
                        face_outline(f, f.w).slice(),
                        [cx, body.mids[j]],
                        if body.wall { 0.02 } else { 0.03 + 0.025 },
                        0.02,
                        |x, yy| {
                            [
                                (r.x as f64 + r.w as f64 / 2. + x * 150.) / layout.width as f64,
                                1. - (r.y as f64 + r.h as f64 / 2. - yy * 150.)
                                    / layout.height as f64,
                            ]
                        },
                        false,
                    )?;
                }
            }
        }
        let count = counts.vertices - base.vertices - first;
        part_end(
            &mut output,
            counts,
            l,
            first,
            count,
            body.wall.then_some([body.x, body.y, body.z, body.angle]),
            b,
        )?;
    }
    if accepted != worker.directions.bodies.len() {
        return Err(Error::Invalid);
    }
    Ok(MeshCount {
        vertices: counts.vertices - base.vertices,
        parts: counts.parts - base.parts,
        mounts: counts.mounts - base.mounts,
    })
}
fn allocate(count: MeshCount, b: &mut Budget) -> Result<Option<MeshArrays>, Error> {
    if count.parts == 0 {
        return Ok(None);
    }
    Ok(Some(MeshArrays {
        position: b.reserve(count.vertices)?,
        normal: b.reserve(count.vertices)?,
        uv: b.reserve(count.vertices)?,
        color: b.reserve(count.vertices)?,
        posts: Vec::new(),
        post_parts: Vec::new(),
        ranges: b.reserve(count.parts)?,
        mounts: b.reserve(count.mounts)?,
        sphere: Sphere {
            center: [0.; 3],
            radius: 0.,
        },
    }))
}
fn max(a: f64, b: f64) -> f64 {
    if a.is_nan() || b.is_nan() {
        f64::NAN
    } else {
        a.max(b)
    }
}
fn min(a: f64, b: f64) -> f64 {
    if a.is_nan() || b.is_nan() {
        f64::NAN
    } else {
        a.min(b)
    }
}
pub(super) fn sphere(position: &[[f32; 3]], b: &mut Budget) -> Result<Sphere, Error> {
    let (mut lo, mut hi) = ([f64::INFINITY; 3], [f64::NEG_INFINITY; 3]);
    for p in position {
        b.take(1)?;
        for k in 0..3 {
            lo[k] = min(lo[k], p[k] as f64);
            hi[k] = max(hi[k], p[k] as f64);
        }
    }
    let center = if (0..3).any(|i| hi[i] < lo[i]) {
        [0.; 3]
    } else {
        std::array::from_fn(|i| (lo[i] + hi[i]) * 0.5)
    };
    let mut radius = 0.;
    for p in position {
        b.take(1)?;
        let d = std::array::from_fn::<_, 3, _>(|i| center[i] - p[i] as f64);
        radius = max(radius, d[0] * d[0] + d[1] * d[1] + d[2] * d[2]);
    }
    Ok(Sphere {
        center,
        radius: radius.sqrt(),
    })
}
pub(super) fn prepare(
    worker: &PreparedWorker,
    catalogue: Option<&Catalogue>,
    l: GeometryLimits,
    b: &mut Budget,
) -> Result<(Option<MeshArrays>, Option<MeshArrays>), Error> {
    b.take(12)?;
    b.bytes(2048 + 2 * size_of::<MeshArrays>())?;
    let palette = Palette::new();
    let mut count = Counts::default();
    let tc = traffic(worker, catalogue, None, l, &mut count, &palette, b)?;
    let dc = directions(worker, None, l, &mut count, &palette, b)?;
    let (mut t, mut d) = (allocate(tc, b)?, allocate(dc, b)?);
    let mut emitted = Counts::default();
    traffic(worker, catalogue, t.as_mut(), l, &mut emitted, &palette, b)?;
    directions(worker, d.as_mut(), l, &mut emitted, &palette, b)?;
    if (count.vertices, count.parts, count.mounts, count.primitives)
        != (
            emitted.vertices,
            emitted.parts,
            emitted.mounts,
            emitted.primitives,
        )
    {
        return Err(Error::Invalid);
    }
    if let Some(m) = t.as_mut() {
        let posts = &worker.traffic.as_ref().ok_or(Error::Invalid)?.posts;
        m.posts = b.reserve(posts.len())?;
        m.post_parts = b.reserve(posts.len())?;
        for (i, p) in posts.iter().enumerate() {
            b.take(1)?;
            m.posts.push([
                p.x as f32,
                p.y as f32,
                if p.wall { 1. } else { 0. },
                p.signs.len() as f32,
            ]);
            m.post_parts.push(i as f32);
        }
        m.sphere = sphere(&m.position, b)?;
    }
    if let Some(m) = d.as_mut() {
        m.posts = b.reserve(worker.directions.posts.len())?;
        m.post_parts = b.reserve(worker.directions.post_parts.len())?;
        for (p, part) in worker
            .directions
            .posts
            .iter()
            .zip(&worker.directions.post_parts)
        {
            b.take(1)?;
            m.posts.push(*p);
            m.post_parts.push(*part as f32);
        }
        m.sphere = sphere(&m.position, b)?;
    }
    Ok((t, d))
}
