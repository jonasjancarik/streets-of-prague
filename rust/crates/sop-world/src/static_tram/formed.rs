//! ground.ts formedRailway. Rigid rails have actual side walls and a clean
//! running surface. Projecting these triangles as decals would flatten them.
use super::*;
use crate::{
    bounded::{Polygon, in_polygon},
    source_math::hypot2,
};
type P = [f64; 2];
type Line = Vec<P>;
const HALF_GAUGE: f64 = (1.435 + 0.072) / 2.;
const SPACING: f64 = 0.6;
pub(super) fn split(
    lines: &[Line],
    gravel: &[Polygon],
    raised: &[Polygon],
    m: &mut Meter<'_>,
) -> Result<[Vec<Line>; 2]> {
    let mut out = [Vec::new(), Vec::new()];
    for line in lines {
        let mut state: Option<usize> = None;
        let mut cur = vec![line[0]];
        for pair in line.windows(2) {
            let [x, y] = pair[0];
            let (dx, dy) = (pair[1][0] - x, pair[1][1] - y);
            let n = (hypot2(dx, dy) / 0.5).ceil().max(1.) as usize;
            m.work(n as u64)?;
            for k in 1..=n {
                let at = |s: f64| [x + dx * s / n as f64, y + dy * s / n as f64];
                let [u, v] = at(k as f64 - 0.5);
                let current =
                    usize::from(!gravel.iter().chain(raised).any(|p| in_polygon(p, u, v)));
                if let Some(old) = state
                    && old != current
                {
                    let cut = at((k - 1) as f64);
                    if cur.last() != Some(&cut) {
                        cur.push(cut)
                    }
                    if cur.len() > 1 {
                        out[old].push(cur)
                    }
                    cur = vec![cut]
                }
                state = Some(current);
            }
            cur.push(pair[1]);
        }
        if let Some(i) = state
            && cur.len() > 1
        {
            out[i].push(cur)
        }
    }
    Ok(out)
}

fn begin(kind: Kind, order: i32) -> Part {
    Part {
        vertices: Vec::new(),
        indices: Vec::new(),
        hold: None,
        bounds: [[f32::INFINITY; 3], [f32::NEG_INFINITY; 3]],
        kind,
        charles_setts: 0,
        level: 0,
        order,
        top_only: false,
    }
}
fn flush(out: &mut Prepared, part: &mut Part, m: &mut Meter<'_>) -> Result<()> {
    if part.indices.is_empty() {
        return Ok(());
    }
    m.stats.vertices += part.vertices.len();
    m.stats.indices += part.indices.len();
    let next = begin(part.kind, part.order);
    out.parts.push(std::mem::replace(part, next));
    ensure!(
        out.retained_bytes() <= m.output_limit(),
        "formed railway output"
    );
    m.phase(out.retained_bytes())
}

pub(super) fn append(
    lines: &[Line],
    world: &World,
    out: &mut Prepared,
    m: &mut Meter<'_>,
    roads: bool,
    order: i32,
) -> Result<()> {
    if lines.is_empty() {
        return Ok(());
    }
    let mut parts = [
        Kind::Tie,
        Kind::RailFoot,
        Kind::CrossingPanel,
        Kind::RailHead,
    ]
    .map(|kind| begin(kind, order + kind as i32 - Kind::Tie as i32));
    let height = crate::stations::grade(world);
    let streets = &world.tiles[0].metadata.drive;
    for line in lines {
        let mut next = SPACING / 2.;
        for p in line.windows(2) {
            let [x, y] = p[0];
            let [u, v] = p[1];
            let len = hypot2(u - x, v - y);
            if len < 0.001 {
                continue;
            }
            let (dx, dy) = ((u - x) / len, (v - y) / len);
            let h = height(x,y);
            let grade = (height(u,v) - h) / len;
            ensure!((h + grade).is_finite(), "formed rail height");
            let at = |s: f64, t: f64, z: f64| {
                [x + dx * s - dy * t, h + grade * s + z, -y - dy * s - dx * t]
            };
            let strip = |a, b, l, r, z| [at(a, l, z), at(a, r, z), at(b, r, z), at(b, l, z)];
            let mut quad = |i, ps, normal| write(&mut parts, i, ps, normal, out, m);
            let up = [0., 1., 0.];
            for t in [-HALF_GAUGE, HALF_GAUGE] {
                quad(1, strip(-0.01, len + 0.01, t - 0.08, t + 0.08, 0.047), up)?;
                for side in [-1., 1.] {
                    let o = t + side * 0.036;
                    quad(
                        1,
                        [
                            at(0., o, 0.),
                            at(len, o, 0.),
                            at(len, o, 0.125),
                            at(0., o, 0.125),
                        ],
                        [-dy * side, 0., -dx * side],
                    )?;
                }
                quad(3, strip(-0.01, len + 0.01, t - 0.036, t + 0.036, 0.125), up)?;
            }
            while next < len {
                let (a, b) = (next - 0.13, next + 0.13);
                let crossing = roads
                    && streets.iter().any(|e| {
                        !e.bridge
                            && !e.tunnel
                            && e.pts.windows(2).any(|q| {
                                sop_core::network::seg_dist(
                                    x + dx * next,
                                    y + dy * next,
                                    q[0],
                                    q[1],
                                ) < e.width.unwrap_or_default() / 2. + 0.24
                            })
                    });
                if crossing {
                    for (l, r) in [(-1.6, -0.81), (-0.65, 0.65), (0.81, 1.6)] {
                        quad(
                            2,
                            strip(next - SPACING / 2., next + SPACING / 2., l, r, 0.095),
                            up,
                        )?
                    }
                } else {
                    quad(0, strip(a, b, -1.25, 1.25, 0.04), up)?;
                    for side in [-1., 1.] {
                        let s = if side < 0. { a } else { b };
                        quad(
                            0,
                            [
                                at(s, -1.25, -0.035),
                                at(s, 1.25, -0.035),
                                at(s, 1.25, 0.04),
                                at(s, -1.25, 0.04),
                            ],
                            [dx * side, 0., -dy * side],
                        )?;
                        quad(
                            1,
                            strip(
                                a + 0.02,
                                b - 0.02,
                                side * HALF_GAUGE - 0.16,
                                side * HALF_GAUGE + 0.16,
                                0.055,
                            ),
                            up,
                        )?;
                    }
                }
                next += SPACING;
            }
            next -= len;
        }
    }
    for p in &mut parts {
        flush(out, p, m)?
    }
    Ok(())
}

fn write(
    parts: &mut [Part; 4],
    i: usize,
    ps: [[f64; 3]; 4],
    normal: [f64; 3],
    out: &mut Prepared,
    m: &mut Meter<'_>,
) -> Result<()> {
    m.work(1)?;
    if parts[i].vertices.len() >= 65536 {
        flush(out, &mut parts[i], m)?
    }
    let part = &mut parts[i];
    if part.vertices.len() == part.vertices.capacity()
        || part.indices.len() == part.indices.capacity()
    {
        part.vertices.try_reserve_exact(1024)?;
        part.indices.try_reserve_exact(1536)?;
        m.phase(out.retained_bytes() + parts.iter().map(Part::retained_bytes).sum::<usize>())?;
    }
    let part = &mut parts[i];
    let start = part.vertices.len() as u16;
    let sub = |p: [f64; 3]| [p[0] - ps[0][0], p[1] - ps[0][1], p[2] - ps[0][2]];
    let [a, b, c] = sub(ps[1]);
    let [d, e, f] = sub(ps[2]);
    let facing =
        (b * f - c * e) * normal[0] + (c * d - a * f) * normal[1] + (a * e - b * d) * normal[2];
    for p in ps {
        let position = p.map(|v| v as f32);
        for (j, &z) in position.iter().enumerate() {
            part.bounds[0][j] = part.bounds[0][j].min(z);
            part.bounds[1][j] = part.bounds[1][j].max(z)
        }
        part.vertices.push(Vertex {
            position,
            coordinate: 0.,
        });
    }
    let idx = if facing < 0. {
        [0, 2, 1, 0, 3, 2]
    } else {
        [0, 1, 2, 0, 2, 3]
    };
    part.indices.extend(idx.map(|i| start + i));
    Ok(())
}

pub(super) fn lifted(
    up: &[super::rail_profile::Carried],
    out: &mut Prepared,
    m: &mut Meter<'_>,
) -> Result<()> {
    let mut parts = [
        Kind::LiftDeck,
        Kind::LiftBed,
        Kind::LiftTies,
        Kind::LiftHead,
    ]
    .map(|kind| begin(kind, -924 + kind as i32 - Kind::LiftDeck as i32));
    for run in up {
        let mut next = 0.4;
        for (i, p) in run.pts.windows(2).enumerate() {
            let [x, y] = p[0];
            let [u, v] = p[1];
            let len = hypot2(u - x, v - y);
            if len < 1e-6 {
                continue;
            }
            let (dx, dy) = ((u - x) / len, (v - y) / len);
            let (h, k) = (run.h[i], run.h[i + 1]);
            let at = |s: f64, t: f64, z: f64| [x + dx * s - dy * t, z, -y - dy * s - dx * t];
            let ribbon = |w: f64, o: f64, z: f64| {
                [
                    at(0., o - w / 2., h + z),
                    at(0., o + w / 2., h + z),
                    at(len, o + w / 2., k + z),
                    at(len, o - w / 2., k + z),
                ]
            };
            let up = [0., 1., 0.];
            let mut quad = |i, ps, n| write(&mut parts, i, ps, n, out, m);
            quad(0, ribbon(4.4, 0., -0.35), up)?;
            for side in [-1., 1.] {
                let t = side * 2.2;
                quad(
                    0,
                    [
                        at(0., t, h - 0.35),
                        at(len, t, k - 0.35),
                        at(len, t, k - 1.4),
                        at(0., t, h - 1.4),
                    ],
                    [-dy * side, 0., -dx * side],
                )?;
            }
            quad(1, ribbon(3.2, 0., 0.), up)?;
            for t in [-HALF_GAUGE, HALF_GAUGE] {
                quad(3, ribbon(0.072, t, 0.16), up)?
            }
            while next < len {
                let z = h + (k - h) * next / len + 0.06;
                let (a, b) = (next - 0.13, next + 0.13);
                quad(
                    2,
                    [at(a, -1.2, z), at(a, 1.2, z), at(b, 1.2, z), at(b, -1.2, z)],
                    up,
                )?;
                next += SPACING;
            }
            next -= len;
        }
    }
    for p in &mut parts {
        flush(out, p, m)?
    }
    Ok(())
}

pub(super) fn kerbs(
    gravel: &[Polygon],
    green: &[Polygon],
    w: &World,
    out: &mut Prepared,
    m: &mut Meter<'_>,
) -> Result<()> {
    let bounds = w.tiles[0].metadata.r#box;
    let border = |a: P, b: P| {
        bounds
            .iter()
            .enumerate()
            .any(|(i, &v)| (a[i % 2] - v).abs() < 0.05 && (b[i % 2] - v).abs() < 0.05)
    };
    let mut runs = Vec::<Line>::new();
    let tracks = &w.tram_parts.down;
    let work = tracks.iter().map(|l| l.len() as u64).sum::<u64>();
    for ring in gravel.iter().chain(green).flatten() {
        let mut line = Vec::new();
        for (i, &a) in ring.iter().enumerate() {
            let b = ring[(i + 1) % ring.len()];
            m.work(1 + work)?;
            let across = tracks.iter().any(|l| {
                l.windows(2)
                    .any(|s| crate::tram_parts::hit(a, b, s[0], s[1]).is_some())
            });
            if border(a, b) || across || a == b {
                if line.len() > 1 {
                    runs.push(std::mem::take(&mut line))
                }
                continue;
            }
            if line.is_empty() {
                line.push(a)
            }
            line.push(b)
        }
        if line.len() > 1 {
            runs.push(line)
        }
    }
    if runs.is_empty() {
        return Ok(());
    }
    let refs = runs.iter().map(Vec::as_slice).collect::<Vec<_>>();
    let prior = m.external_bytes;
    m.external_bytes += refs.capacity() * size_of::<&[P]>()
        + runs.capacity() * size_of::<Line>()
        + runs.iter().map(|l| l.capacity() * 16).sum::<usize>();
    m.phase(out.retained_bytes())?;
    let g = geometry::ribbons(&refs, &[[-0.125, 0.125]], false, m)?;
    finish::append(out, w, g, Kind::DeckKerb, None, -926, m)?;
    m.external_bytes = prior;
    Ok(())
}

// Source deckSlab end curtain. This is purely a depth occluder. The driving
// surface and its contact owner are unchanged.
pub(super) fn curtains(
    out: &mut Prepared,
    world: &Arc<World>,
    deck: usize,
    m: &mut Meter<'_>,
) -> Result<()> {
    let Some(ends) = world.deck_ends.get(deck) else {
        return Ok(());
    };
    let level = world.tiles[0].metadata.structures[deck].level;
    let terrain = |x, y| world.deck_terrain(x, y);
    let height = |x, y| {
        let h = world.declared_level_sample(deck, x, y).unwrap_or(f64::NAN);
        if h.is_nan() { terrain(x, y) } else { h }
    };
    let mut parts = std::array::from_fn(|_| begin(Kind::EndCurtain, -600));
    let first = out.parts.len();
    for (side, treatment) in &ends.sides {
        if !matches!(treatment, crate::bridge_ends::Treatment::Flush) {
            continue;
        }
        let [ox, oy] = side.out;
        let [ax, ay] = side.a;
        let dx = side.b[0] - ax;
        let dy = side.b[1] - ay;
        let n = (hypot2(dx, dy) / 0.5).ceil().max(1.) as usize;
        ensure!(n <= 65536, "bridge curtain segment bound");
        let at = |i: usize| -> Result<_> {
            let u = i as f64 / n as f64;
            let (x, y) = (ax + dx * u, ay + dy * u);
            let h = height(x, y);
            ensure!(h.is_finite(), "bridge curtain height");
            let t = terrain(x + ox * 0.5, y + oy * 0.5);
            let offset = crate::bridge_ends::end_height(&terrain, x, y, side.out, h, t);
            let top = h + offset - 0.002;
            let (lift, off) = ends.meet(x, y, &height, &terrain);
            let low = (top - 0.01).min(h + off - 0.45 * (1. - lift) - 0.1);
            Ok(([x, low, -y], [x, top, -y], offset != 0. || t == h))
        };
        let mut a = at(0)?;
        for i in 1..=n {
            m.work(ends.flush_count() as u64 + 1)?;
            let b = at(i)?;
            if a.2 && b.2 {
                write(&mut parts, 0, [a.0, b.0, b.1, a.1], [ox, 0., -oy], out, m)?;
            }
            a = b;
        }
    }
    flush(out, &mut parts[0], m)?;
    for part in &mut out.parts[first..] {
        part.level = level;
    }
    Ok(())
}
