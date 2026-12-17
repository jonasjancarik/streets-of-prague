//! Source ground.ts roadPaint/strips/held, limited to actual declared decks.
use super::{
    decks::{Edge, off_others},
    *,
};
type Point = [f64; 2];
#[derive(Default)]
pub(super) struct Lines {
    pub dashed: Vec<Vec<Point>>,
    pub solid: Vec<Vec<Point>>,
}
impl Lines {
    pub fn bytes(&self) -> usize {
        [&self.dashed, &self.solid]
            .into_iter()
            .map(|ls| {
                ls.capacity() * size_of::<Vec<Point>>()
                    + ls.iter().map(|l| l.capacity() * 16).sum::<usize>()
            })
            .sum()
    }
    fn check(&self, m: &mut Meter<'_>) -> Result<()> {
        m.work((self.dashed.len() + self.solid.len()) as u64 * 2 + 1)?;
        ensure!(
            self.dashed.len() + self.solid.len() <= 4096
                && self
                    .dashed
                    .iter()
                    .chain(&self.solid)
                    .map(Vec::len)
                    .sum::<usize>()
                    <= 32768,
            "deck paint input limit"
        );
        m.phase(self.bytes() + 1024 * 1024)
    }
}
fn major(s: &str) -> bool {
    matches!(
        s,
        "motorway"
            | "trunk"
            | "primary"
            | "secondary"
            | "tertiary"
            | "motorway_link"
            | "trunk_link"
            | "primary_link"
            | "secondary_link"
            | "tertiary_link"
    )
}
fn edges(s: &str) -> bool {
    matches!(
        s,
        "motorway" | "trunk" | "primary" | "motorway_link" | "trunk_link"
    )
}
fn lane_edge(e: &Edge<'_>, width: f64) -> f64 {
    let Some(kerb) = e.source.kerb.and_then(|k| k[0]) else {
        return width / 2.;
    };
    let parking = e.source.park.and_then(|p| p[0]).map_or(0., |p| match p {
        sop_core::network::ParkingOrientation::Parallel => 2.,
        sop_core::network::ParkingOrientation::No => 0.,
        _ => 5.,
    });
    let edge = kerb - parking;
    if (edge - width / 2.).abs() <= 2.5 {
        edge
    } else {
        width / 2.
    }
}
fn edge_lines(
    out: &mut Lines,
    e: &Edge<'_>,
    all: &[Edge<'_>],
    right: f64,
    left: f64,
    m: &mut Meter<'_>,
) -> Result<()> {
    for offset in [right - 0.4, left + 0.4] {
        m.work(e.pts.len() as u64)?;
        let line = sop_core::network::offset_line(&e.pts, offset);
        out.solid.extend(off_others(line, e, all, m)?);
        out.check(m)?;
    }
    Ok(())
}
pub(super) fn lines(all: &[Edge<'_>], trams: &[&[Point]], m: &mut Meter<'_>) -> Result<Lines> {
    let mut out = Lines::default();
    for e in all {
        m.work(1)?;
        let s = e.source;
        let n = s.lanes.unwrap_or(0.);
        let w = s.width.context("deck paint width absent")?;
        ensure!(
            w.is_finite() && w > 0. && w < 100. && n.is_finite() && (0. ..=32.).contains(&n),
            "deck paint actual lane fields"
        );
        if matches!(
            s.surface.as_deref(),
            Some("sett" | "cobblestone" | "unhewn_cobblestone" | "paving_stones")
        ) || (!major(&s.hw) && n < 2.)
            || (!s.oneway && s.u > s.v)
        {
            continue;
        }
        if s.oneway {
            let lanes = n.max(1.);
            let lw = w / lanes;
            let right = lane_edge(e, w);
            let left = (right - w).max(-s.kerb.and_then(|k| k[1]).unwrap_or(f64::INFINITY));
            let mut k = 1.;
            while k < lanes {
                m.work(e.pts.len() as u64)?;
                out.dashed
                    .push(sop_core::network::offset_line(&e.pts, right - k * lw));
                out.check(m)?;
                k += 1.;
            }
            if edges(&s.hw)
                || lanes > 1.
                || s.hw.ends_with("_link")
                || (major(&s.hw)
                    && (s.maxspeed.unwrap_or(0.) >= 70.
                        || s.name.as_deref().is_none_or(str::is_empty)))
            {
                edge_lines(&mut out, e, all, right, left, m)?;
            }
            continue;
        }
        let per = (n.max(2.) / 2.).floor().max(1.);
        let lw = w / (2. * per);
        let mut near = false;
        for p in [e.pts[0], e.pts[e.pts.len() / 2], *e.pts.last().unwrap()] {
            for line in trams {
                for q in line.windows(2) {
                    m.work(1)?;
                    near |= sop_core::network::seg_dist(p[0], p[1], q[0], q[1]) < 3.;
                }
            }
        }
        if !near {
            if per >= 2. {
                for d in [0.15, -0.15] {
                    m.work(e.pts.len() as u64)?;
                    out.solid.push(sop_core::network::offset_line(&e.pts, d));
                }
            } else {
                out.dashed.push(e.pts.clone());
            }
        }
        let mut k = 1.;
        while k < per {
            for d in [k * lw, -k * lw] {
                m.work(e.pts.len() as u64)?;
                out.dashed.push(sop_core::network::offset_line(&e.pts, d));
            }
            out.check(m)?;
            k += 1.;
        }
        if edges(&s.hw) {
            edge_lines(&mut out, e, all, w / 2., -w / 2., m)?;
        }
        out.check(m)?;
    }
    out.check(m)?;
    Ok(out)
}
fn quads(
    lines: &[impl AsRef<[Point]>],
    half: f64,
    dash: bool,
    m: &mut Meter<'_>,
    mut emit: impl FnMut(Point, Point) -> Result<()>,
) -> Result<()> {
    for pts in lines {
        let pts = pts.as_ref();
        let mut drawing = true;
        let mut left = 3.;
        for (i, pair) in pts.windows(2).enumerate() {
            m.work(1)?;
            let [mut a, b] = [pair[0], pair[1]];
            if !dash {
                let len = (b[0] - a[0]).hypot(b[1] - a[1]);
                let len = if len == 0. { 1. } else { len };
                let ex = (b[0] - a[0]) / len * half;
                let ey = (b[1] - a[1]) / len * half;
                emit(
                    if i > 0 { [a[0] - ex, a[1] - ey] } else { a },
                    if i + 1 < pts.len() - 1 {
                        [b[0] + ex, b[1] + ey]
                    } else {
                        b
                    },
                )?;
                continue;
            }
            let mut seg = (b[0] - a[0]).hypot(b[1] - a[1]);
            while seg > 1e-6 {
                m.work(1)?;
                let step = seg.min(left);
                let t = step / seg;
                let c = [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t];
                if drawing {
                    emit(a, c)?;
                }
                a = c;
                seg -= step;
                left -= step;
                if left <= 1e-6 {
                    drawing = !drawing;
                    left = if drawing { 3. } else { 6. };
                }
            }
        }
    }
    Ok(())
}
pub(super) fn strips(
    lines: &[impl AsRef<[Point]>],
    half: f64,
    dash: bool,
    m: &mut Meter<'_>,
) -> Result<crate::ground_subdivision::Geometry> {
    let mut n = 0;
    quads(lines, half, dash, m, |_, _| {
        n += 1;
        ensure!(n <= 8192, "deck paint quad limit");
        Ok(())
    })?;
    m.phase(n * 144 + 1024 * 1024)?;
    let mut g = crate::ground_subdivision::Geometry::default();
    g.positions.try_reserve_exact(n * 4)?;
    g.indices.try_reserve_exact(n * 6)?;
    quads(lines, half, dash, m, |a, b| {
        let len = (b[0] - a[0]).hypot(b[1] - a[1]);
        let len = if len == 0. { 1. } else { len };
        let nx = (b[1] - a[1]) / len * half;
        let ny = -(b[0] - a[0]) / len * half;
        let i = g.positions.len();
        g.positions.extend([
            [a[0] + nx, 0., -a[1] - ny],
            [a[0] - nx, 0., -a[1] + ny],
            [b[0] - nx, 0., -b[1] + ny],
            [b[0] + nx, 0., -b[1] - ny],
        ]);
        g.indices.extend([i, i + 1, i + 2, i, i + 2, i + 3]);
        Ok(())
    })?;
    Ok(g)
}
pub(super) fn append(
    out: &mut Prepared,
    world: &World,
    lines: &[Vec<Point>],
    (dash,width): (bool,f64),
    deck: usize,
    order: i32,
    m: &mut Meter<'_>,
) -> Result<()> {
    let retained = out.retained_bytes();
    m.external_bytes += retained;
    let g = strips(lines, width/2., dash, m)?;
    m.external_bytes -= retained;
    if g.indices.is_empty() {
        return Ok(());
    }
    super::finish::append(out, world, g, Kind::Paint, Some(deck), order, m)?;
    let part = out.parts.last().context("finished deck paint absent")?;
    let mut hold = Vec::new();
    m.phase(out.retained_bytes() + part.vertices.len() * 12)?;
    hold.try_reserve_exact(part.vertices.len())?;
    for v in &part.vertices {
        let x = f64::from(v.position[0]);
        let y = -f64::from(v.position[2]);
        let mut best = f64::INFINITY;
        let mut delta = [0., 0.];
        'scan: for line in lines {
            for s in line.windows(2) {
                if best <= 1e-6 {
                    break 'scan;
                }
                m.work(1)?;
                let a = s[0];
                let b = s[1];
                let dx = b[0] - a[0];
                let dy = b[1] - a[1];
                if (x - a[0]).abs() > width + dx.abs() && (x - b[0]).abs() > width + dx.abs() {
                    continue;
                }
                let den = dx * dx + dy * dy;
                let t = ((x - a[0]) * dx + (y - a[1]) * dy) / if den == 0. { 1. } else { den };
                let t = t.clamp(0., 1.);
                let q = [x - a[0] - dx * t, y - a[1] - dy * t];
                let d = q[0] * q[0] + q[1] * q[1];
                if d < best {
                    best = d;
                    delta = q;
                }
            }
        }
        ensure!(best.is_finite(), "deck paint hold source unavailable");
        hold.push([delta[0] as f32, -delta[1] as f32, width as f32]);
    }
    m.stats.held_vertices += hold.len();
    out.parts.last_mut().unwrap().hold = Some(hold);
    m.phase(out.retained_bytes())?;
    ensure!(
        out.retained_bytes() <= m.output_limit(),
        "deck paint remaining packet"
    );
    Ok(())
}
