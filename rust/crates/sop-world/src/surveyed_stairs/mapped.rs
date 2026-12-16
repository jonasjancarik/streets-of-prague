//! Source map/stairs.ts groundStairs, notSurveyed and stairGeometry.
//! Inferred treads sit over the continuous walking surface. They don't
//! participate in the surveyed R1 cut or replace any physical support.
use super::{Arrays, Prepared, SOURCE_PREPARATION_BYTES, WORK};
use crate::{
    TileMetadata,
    bounded::{Polygon, World, in_polygon},
    source_math::hypot2,
};
use anyhow::{Result, ensure};
type Point = [f64; 2];

fn middle(pts: &[Point]) -> Point {
    let len = |p: &[Point]| hypot2(p[1][0] - p[0][0], p[1][1] - p[0][1]);
    let mut left = pts.windows(2).map(len).sum::<f64>() / 2.;
    for p in pts.windows(2) {
        let l = len(p);
        if l >= left {
            let f = if l == 0. { 0. } else { left / l };
            return std::array::from_fn(|i| p[0][i] + (p[1][i] - p[0][i]) * f);
        }
        left -= l;
    }
    pts[0]
}

#[derive(Clone, Copy)]
struct Section {
    s: f64,
    left: Point,
    right: Point,
    lo: f64,
    hi: f64,
    ok: bool,
}
struct Block<'a> {
    rings: &'a Polygon,
    b: [f64; 4],
    cost: usize,
}
struct Budget<'a> {
    work: usize,
    cancel: Option<&'a dyn Fn() -> bool>,
    held: usize,
}
impl Budget<'_> {
    fn spend(&mut self, cost: usize) -> Result<()> {
        ensure!(cost <= WORK - self.work, "mapped stair work limit");
        self.work += cost;
        ensure!(!self.cancel.is_some_and(|c| c()), "mapped stairs cancelled");
        Ok(())
    }
    fn room(&self, n: usize) -> Result<()> {
        ensure!(
            self.held + n <= SOURCE_PREPARATION_BYTES,
            "mapped and surveyed stairs overlap"
        );
        Ok(())
    }
}
fn blocks<'a>(m: &'a TileMetadata, budget: &mut Budget<'_>) -> Result<Vec<Block<'a>>> {
    let polygons = m
        .roads
        .get("road")
        .into_iter()
        .chain(m.roads.get("sett"))
        .chain(m.areas.get("water"))
        .flatten()
        .chain(
            m.buildings
                .iter()
                .filter(|b| b.own && b.minh < 3.)
                .map(|b| &b.rings),
        );
    let count = polygons.clone().count();
    let bytes = count * size_of::<Block>();
    budget.room(bytes)?;
    let mut out = super::vector(count)?;
    for rings in polygons {
        let Some(outer) = rings.first() else { continue };
        let cost = 1 + rings.len() + rings.iter().map(Vec::len).sum::<usize>();
        budget.spend(cost)?;
        let mut b = [
            f64::INFINITY,
            f64::INFINITY,
            f64::NEG_INFINITY,
            f64::NEG_INFINITY,
        ];
        for &[x, y] in outer {
            b = [b[0].min(x), b[1].min(y), b[2].max(x), b[3].max(y)];
        }
        out.push(Block { rings, b, cost });
    }
    budget.held += out.capacity() * size_of::<Block>();
    Ok(out)
}

pub(crate) fn prepare(
    world: &World,
    surveyed: &Prepared,
    cancel: Option<&dyn Fn() -> bool>,
) -> Result<Prepared> {
    let m = &world.tiles[0].metadata;
    let mut out = Prepared::default();
    let mut obstacles = None;
    let mut budget = Budget {
        work: 0,
        cancel,
        held: expanded(surveyed) + size_of::<Prepared>() + 151 * size_of::<Section>(),
    };
    for edge in &m.walk {
        if edge.hw != "steps"
            || edge.bridge
            || edge.tunnel
            || edge.level.is_some_and(|l| l != 0)
            || edge.levels.is_some()
            || edge.pts.len() < 2
        {
            continue;
        }
        let Some(width) = edge.width.filter(|w| *w > 0.) else {
            continue;
        };
        let pts = &edge.pts;
        budget.spend(pts.len() * 3)?;
        ensure!(
            width.is_finite()
                && pts
                    .iter()
                    .flatten()
                    .all(|v| v.is_finite() && v.abs() <= 1e6),
            "mapped stairs invalid points"
        );
        if !m.flights.is_empty() {
            let mid = middle(pts);
            let mut covered = false;
            for ring in m.flights.iter().flat_map(|f| &f.t) {
                budget.spend(ring.len())?;
                if crate::parking_inputs::obstacles::near_ring(mid, ring) {
                    covered = true;
                    break;
                }
            }
            if covered {
                continue;
            }
        }
        if obstacles.is_none() {
            obstacles = Some(blocks(m, &mut budget)?)
        }
        let blocked = obstacles.as_deref().unwrap();
        flight(
            pts,
            width,
            world.bounds,
            |[x, y]| world.tram_ground(x, y, None),
            blocked,
            &mut out,
            &mut budget,
        )?;
    }
    Ok(out)
}
fn expanded(p: &Prepared) -> usize {
    p.retained_bytes()
        + (p.body.index.len() + p.edges.index.len()) * size_of::<crate::Vertex>()
        + size_of::<crate::MaterialRange>()
}
fn flight(
    pts: &[Point],
    width: f64,
    b: [f64; 4],
    height: impl Fn(Point) -> f64,
    blocks: &[Block<'_>],
    out: &mut Prepared,
    budget: &mut Budget<'_>,
) -> Result<()> {
    let (mut a, mut z) = (pts[0], pts[pts.len() - 1]);
    if height(a) > height(z) {
        std::mem::swap(&mut a, &mut z)
    }
    let length = hypot2(z[0] - a[0], z[1] - a[1]);
    if !(1.5..=30.).contains(&length) {
        return Ok(());
    }
    let (ux, uy) = ((z[0] - a[0]) / length, (z[1] - a[1]) / length);
    if pts
        .iter()
        .any(|[x, y]| ((y - a[1]) * ux - (x - a[0]) * uy).abs() > 0.2)
    {
        return Ok(());
    }
    let samples = (length * 5.).ceil() as usize;
    let station = |i: usize| i as f64 * length / samples as f64;
    let line = |s: f64, w: f64| [a[0] + ux * s - uy * w, a[1] + uy * s + ux * w];
    let mut left = (width / 2.).min(2.5);
    let mut right = left;
    for i in 0..=samples {
        budget.spend(21)?;
        let s = station(i);
        let mid = height(line(s, 0.));
        for (side, reach) in [(1., &mut left), (-1., &mut right)] {
            let mut w = 0.25;
            while w <= *reach + 1e-6 {
                if (height(line(s, side * w)) - mid).abs() > 1. {
                    *reach = w - 0.25;
                    break;
                }
                w += 0.25;
            }
        }
    }
    if left + right < 1. {
        return Ok(());
    }
    let (shift, half) = ((left - right) / 2., (left + right) / 2.);
    let (ax, ay) = (a[0] - uy * shift, a[1] + ux * shift);
    let point = |s: f64, w: f64| [ax + ux * s - uy * w, ay + uy * s + ux * w];
    budget.room(expanded(out))?;
    let mut raw = super::vector(samples + 1)?;
    for i in 0..=samples {
        let s = station(i);
        let points = [point(s, half), point(s, -half), point(s, 0.)];
        if points
            .iter()
            .any(|&[x, y]| x <= b[0] || x >= b[2] || y <= b[1] || y >= b[3])
        {
            return Ok(());
        }
        let [left, right, middle] = points;
        let h = [height(left), height(middle), height(right)];
        let lo = h.into_iter().fold(f64::INFINITY, f64::min);
        let hi = h.into_iter().fold(f64::NEG_INFINITY, f64::max);
        let mut ok = h.iter().all(|v| v.is_finite()) && hi - lo <= 0.22;
        if ok {
            'points: for [x, y] in points {
                budget.spend(3 + blocks.len())?;
                for Block { rings, b, cost } in blocks {
                    if x >= b[0] && x <= b[2] && y >= b[1] && y <= b[3] {
                        budget.spend(*cost)?;
                        if in_polygon(rings, x, y) {
                            ok = false;
                            break 'points;
                        }
                    }
                }
            }
        }
        raw.push(Section {
            s,
            left,
            right,
            lo,
            hi,
            ok,
        });
    }
    let mid = raw.len() / 2;
    let (mut i, mut j) = (mid, mid);
    while i > 0 && raw[i - 1].ok {
        i -= 1
    }
    while j < samples && raw[j + 1].ok {
        j += 1
    }
    let landing = 3.5f64.min(length / 3.);
    if !raw[mid].ok || raw[i].s > landing || raw[j].s < length - landing {
        return Ok(());
    }
    let sections = &mut raw[i..=j];
    let mut last = sections[0].hi;
    for p in sections.iter_mut() {
        if p.hi < last - 0.08 {
            return Ok(());
        }
        p.hi = p.hi.max(last);
        last = p.hi;
    }
    let (start, end) = (sections[0], sections[j - i]);
    let (rise, run) = (end.hi - start.hi, end.s - start.s);
    if rise < 0.3 || rise / run > 0.8 {
        return Ok(());
    }
    let count = ((rise / 0.17).round() as usize).max(2);
    if count > 60 || !(0.2..=0.85).contains(&(run / count as f64)) {
        return Ok(());
    }
    budget.spend(count * (sections.len() + 30))?;
    // Both old and grown buffers plus the eventual expanded meshes.
    budget.room(2 * expanded(out) + count * (20 * 28 + 30 * (4 + size_of::<crate::Vertex>())))?;
    for (a, n) in [(&mut out.body, 4 * count), (&mut out.edges, count)] {
        a.position.try_reserve_exact(n * 4)?;
        a.normal.try_reserve_exact(n * 4)?;
        a.index.try_reserve_exact(n * 6)?;
    }
    out.body.track_coord.try_reserve_exact(count * 16)?;
    let mut p = start;
    let mut top = p.hi;
    for k in 1..=count {
        let target = start.hi + rise * k as f64 / count as f64;
        let q = if k == count {
            end
        } else if let Some(q) = sections.iter().find(|q| q.s > p.s && q.hi >= target) {
            *q
        } else {
            continue;
        };
        if q.s == p.s {
            continue;
        }
        let h = q.hi + 0.025;
        let mut body = |v, n, w| quad(&mut out.body, v, n, Some((k, w)));
        body(
            [(p.left, h), (p.right, h), (q.right, h), (q.left, h)],
            [0., 1., 0.],
            [half, -half, -half, half],
        );
        body(
            [(p.right, top), (p.right, h), (p.left, h), (p.left, top)],
            [-ux, 0., -uy],
            [-half, -half, half, half],
        );
        body(
            [(p.left, p.lo), (p.left, h), (q.left, h), (q.left, q.lo)],
            [-uy, 0., ux],
            [half; 4],
        );
        body(
            [(q.right, q.lo), (q.right, h), (p.right, h), (p.right, p.lo)],
            [uy, 0., -ux],
            [-half; 4],
        );
        let e = (p.s + 0.055).min(q.s);
        let l = h + 0.003;
        quad(
            &mut out.edges,
            [
                (p.left, l),
                (p.right, l),
                (point(e, -half), l),
                (point(e, half), l),
            ],
            [0., 1., 0.],
            None,
        );
        p = q;
        top = h;
    }
    budget.room(expanded(out))
}
fn quad(
    a: &mut Arrays,
    v: [(Point, f64); 4],
    [nx, h, ny]: [f64; 3],
    stone: Option<(usize, [f64; 4])>,
) {
    let i = a.position.len() as u32;
    for ([x, y], z) in v {
        a.position.push([x as f32, z as f32, -y as f32]);
        a.normal.push([nx as f32, h as f32, -ny as f32]);
    }
    a.index.extend([i, i + 1, i + 2, i, i + 2, i + 3]);
    if let Some((step, w)) = stone {
        a.track_coord
            .extend(w.map(|x| (step as f64 * 16. + 8. + x) as f32));
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    pub(crate) fn fingerprint(p: &Prepared) -> u32 {
        let mut hash = 2166136261u32;
        let mut word = |v: u32| {
            for b in v.to_le_bytes() {
                hash = (hash ^ u32::from(b)).wrapping_mul(16777619)
            }
        };
        for a in [&p.body, &p.edges] {
            for v in a
                .position
                .iter()
                .chain(&a.normal)
                .flatten()
                .chain(&a.track_coord)
            {
                word(v.to_bits())
            }
            for &i in &a.index {
                word(i)
            }
        }
        hash
    }
    fn budget() -> Budget<'static> {
        Budget {
            work: 0,
            cancel: None,
            held: 0,
        }
    }
    #[test]
    fn source_arrays_wall_narrowing_landings_reversed_and_rejected() -> Result<()> {
        // FNV-1a over Source stairGeometry Float32/Uint32 arrays, including signed zeros.
        let line = [[1., 4.], [6., 4.]];
        let box_ = [0., 0., 10., 10.];
        let rect = |a, b| vec![vec![[a, 0.], [b, 0.], [b, 10.], [a, 10.]]];
        let polygons = [rect(0., 2.), rect(5.01, 10.), rect(3.39, 3.41)];
        let obstacles = polygons.each_ref().map(|rings| Block {
            rings,
            b: box_,
            cost: 4,
        });
        for (case, expected) in [
            2721819681, 2721819681, 3818291729, 326297313, 2166136261, 2166136261, 2166136261,
            2166136261, 2166136261, 2166136261, 1026019099, 2166136261,
        ]
        .into_iter()
        .enumerate()
        {
            let mut p = Prepared::default();
            let rev = [line[1], line[0]];
            let turn = [line[0], [3., 5.], line[1]];
            let pts: &[Point] = match case {
                1 => &rev,
                6 => &turn,
                _ => &line,
            };
            let width = if case == 2 { 4. } else { 2. };
            let h = |[x, y]: Point| match case {
                2 if y >= 5. => x * 0.34 + 2.,
                5 => x * 0.34 + y * 0.15,
                7 if x > 3. => x * 0.34 - 1.,
                8 => x * 0.04,
                9 => x * 0.9,
                10 if x > 3. => x * 0.34 + 0.5,
                11 if x == 3.4 => f64::NAN,
                _ => x * 0.34,
            };
            let blocks = match case {
                3 => &obstacles[..2],
                4 => &obstacles[2..],
                _ => &[][..],
            };
            flight(pts, width, box_, h, blocks, &mut p, &mut budget())?;
            assert_eq!(fingerprint(&p), expected, "Source case {case}");
        }
        Ok(())
    }
    #[test]
    fn seam_midline_and_worker_limits() -> Result<()> {
        assert_eq!(middle(&[[0., 0.], [0., 3.], [1., 3.]]), [0., 2.]);
        let mut p = Prepared::default();
        let run = |p: &mut Prepared, b: &mut Budget<'_>, left| {
            flight(
                &[[1., 4.], [6., 4.]],
                2.,
                [left, 0., 10., 10.],
                |[x, _]| x * 0.34,
                &[],
                p,
                b,
            )
        };
        run(&mut p, &mut budget(), 1.)?;
        assert!(p.body.position.is_empty());
        for mut b in [
            Budget {
                work: WORK,
                ..budget()
            },
            Budget {
                cancel: Some(&|| true),
                ..budget()
            },
            Budget {
                held: SOURCE_PREPARATION_BYTES,
                ..budget()
            },
        ] {
            assert!(run(&mut p, &mut b, 0.).is_err());
            assert!(p.body.position.is_empty());
        }
        Ok(())
    }
}
