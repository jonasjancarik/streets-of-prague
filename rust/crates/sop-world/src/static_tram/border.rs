//! ground.ts pathBorder. Test the surface beyond the path edge before laying
//! stone on the path side and a worn strip on the grass side.
use super::*;
use crate::bounded::{Polygon, in_polygon};
type Point = [f64; 2];
struct Area<'a> {
    poly: &'a Polygon,
    lo: Point,
    hi: Point,
    n: u64,
}
fn areas<'a>(polys: impl Iterator<Item = &'a Polygon>, m: &mut Meter<'_>) -> Result<Vec<Area<'a>>> {
    let mut list = Vec::new();
    for poly in polys {
        let mut lo = [f64::INFINITY; 2];
        let mut hi = [f64::NEG_INFINITY; 2];
        let n = poly.iter().map(Vec::len).sum::<usize>() as u64;
        m.work(n + 1)?;
        for p in poly.iter().flatten() {
            for i in 0..2 {
                lo[i] = lo[i].min(p[i]);
                hi[i] = hi[i].max(p[i]);
            }
        }
        if list.len() == list.capacity() {
            m.phase((list.capacity() * 3 + 8) * size_of::<Area>())?;
            list.try_reserve_exact(list.capacity().max(8))?;
        }
        list.push(Area { poly, lo, hi, n });
    }
    m.external_bytes += list.capacity() * size_of::<Area>();
    Ok(list)
}
fn contains(areas: &[Area<'_>], x: f64, y: f64, m: &mut Meter<'_>) -> Result<bool> {
    m.work(areas.len() as u64)?;
    for a in areas {
        if x >= a.lo[0] && x <= a.hi[0] && y >= a.lo[1] && y <= a.hi[1] {
            m.work(a.n)?;
            if in_polygon(a.poly, x, y) {
                return Ok(true);
            }
        }
    }
    Ok(false)
}
struct Lines {
    pts: Vec<Point>,
    starts: Vec<usize>,
}
impl Lines {
    fn push(&mut self, p: Point, first: bool, m: &mut Meter<'_>) -> Result<()> {
        if self.pts.len() == self.pts.capacity() {
            let grow = self.pts.capacity().max(128);
            m.phase(grow * 3 * 24)?;
            self.pts.try_reserve_exact(grow)?;
            self.starts
                .try_reserve_exact(self.pts.capacity() - self.starts.len())?;
        }
        if first {
            self.starts.push(self.pts.len());
        }
        self.pts.push(p);
        Ok(())
    }
    fn iter(&self) -> impl Iterator<Item = &[Point]> {
        self.starts
            .iter()
            .enumerate()
            .map(|(i, &a)| &self.pts[a..self.starts.get(i + 1).copied().unwrap_or(self.pts.len())])
    }
}
fn trace(
    paths: &[Polygon],
    green: &[Area<'_>],
    hard: &[Area<'_>],
    bounds: [f64; 4],
    m: &mut Meter<'_>,
) -> Result<Lines> {
    let mut lines = Lines {
        pts: Vec::new(),
        starts: Vec::new(),
    };
    for poly in paths {
        for (k, ring) in poly.iter().enumerate() {
            let n = ring.len();
            let ccw = ring
                .iter()
                .enumerate()
                .map(|(i, a)| {
                    let b = ring[(i + 1) % n];
                    a[0] * b[1] - a[1] * b[0]
                })
                .sum::<f64>()
                > 0.;
            let at = |i: usize| {
                ring[if ccw == (k == 0) {
                    i % n
                } else {
                    n - 1 - i % n
                }]
            };
            let mut first = true;
            for i in 0..n {
                let (a, b) = (at(i), at(i + 1));
                let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
                let len = dx.hypot(dy);
                if len < 0.001 {
                    continue;
                }
                if bounds
                    .iter()
                    .enumerate()
                    .any(|(j, &v)| (a[j % 2] - v).abs() < 0.05 && (b[j % 2] - v).abs() < 0.05)
                {
                    first = true;
                    continue;
                }
                let count = (len / 1.5).ceil();
                m.work(count as u64)?;
                let pt = |t: f64| [a[0] + dx * t / count, a[1] + dy * t / count];
                for j in 0..count as usize {
                    let j = j as f64;
                    let p = pt(j + 0.5);
                    let x = p[0] + 0.14 * dy / len;
                    let y = p[1] - 0.14 * dx / len;
                    if !contains(green, x, y, m)? || contains(hard, x, y, m)? {
                        first = true;
                        continue;
                    }
                    if first {
                        lines.push(pt(j), true, m)?;
                        first = false;
                    }
                    lines.push(pt(j + 1.), false, m)?;
                }
            }
        }
    }
    Ok(lines)
}

type Cell = (i32, i32);
fn cell(x: f64, y: f64) -> Cell {
    ((x / 2.).floor() as i32, (y / 2.).floor() as i32)
}
struct Segment {
    key: Cell,
    a: Point,
    d: Point,
}
fn grid(lines: &Lines, m: &mut Meter<'_>) -> Result<Vec<Segment>> {
    // Segments are no longer than 1.5 m, expanded on either side by .3.
    m.phase(lines.pts.len() * 9 * size_of::<Segment>())?;
    let mut list = Vec::new();
    list.try_reserve_exact(lines.pts.len() * 9)?;
    for line in lines.iter() {
        for pair in line.windows(2) {
            let (a, b) = (pair[0], pair[1]);
            let (x0, y0) = cell(a[0].min(b[0]) - 0.3, a[1].min(b[1]) - 0.3);
            let (x1, y1) = cell(a[0].max(b[0]) + 0.3, a[1].max(b[1]) + 0.3);
            ensure!(x1 - x0 <= 2 && y1 - y0 <= 2, "path border segment extent");
            for x in x0..=x1 {
                for y in y0..=y1 {
                    list.push(Segment {
                        key: (x, y),
                        a,
                        d: [b[0] - a[0], b[1] - a[1]],
                    });
                }
            }
        }
    }
    m.work(list.len() as u64 * 24)?;
    list.sort_unstable_by_key(|s| s.key);
    Ok(list)
}
fn distance(grid: &[Segment], p: [f32; 3], m: &mut Meter<'_>) -> Result<f32> {
    let x = f64::from(p[0]);
    let y = -f64::from(p[2]);
    let key = cell(x, y);
    let at = grid.partition_point(|s| s.key < key);
    let mut best = 0.09_f64;
    let mut steps = 0;
    for s in grid[at..].iter().take_while(|s| s.key == key) {
        let [dx, dy] = s.d;
        let (u, v) = (x - s.a[0], y - s.a[1]);
        let den = dx * dx + dy * dy;
        let t = if den == 0. {
            0.
        } else {
            ((u * dx + v * dy) / den).clamp(0., 1.)
        };
        best = best.min((u - dx * t).powi(2) + (v - dy * t).powi(2));
        steps += 1;
    }
    m.work(24 + steps)?;
    Ok(best.sqrt() as f32)
}
pub(super) fn append(world: &World, out: &mut Prepared, m: &mut Meter<'_>) -> Result<()> {
    let tile = &world.tiles[0].metadata;
    let Some(paths) = tile.roads.get("path").filter(|p| !p.is_empty()) else {
        return Ok(());
    };
    let prev = m.external_bytes;
    m.external_bytes += out.retained_bytes();
    let green = areas(
        [
            "park",
            "meadow",
            "lawn",
            "dtm_green",
            "cover_grass",
            "ipr_lawn",
            "ipr_grove",
            "ipr_meadow",
            "verge",
        ]
        .iter()
        .filter_map(|&k| tile.areas.get(k))
        .flatten(),
        m,
    )?;
    if green.is_empty() {
        m.external_bytes = prev;
        return Ok(());
    }
    let hard = areas(
        [
            "path",
            "road",
            "sett",
            "pavement",
            "pavement_asphalt",
            "dirt",
        ]
        .iter()
        .filter_map(|&k| tile.roads.get(k))
        .flatten(),
        m,
    )?;
    let lines = trace(paths, &green, &hard, tile.r#box, m)?;
    drop((green, hard));
    let bytes = lines.pts.capacity() * 16 + lines.starts.capacity() * size_of::<usize>();
    m.external_bytes = prev + out.retained_bytes() + bytes;
    let index = grid(&lines, m)?;
    let scratch = bytes
        + index.capacity() * size_of::<Segment>()
        + lines.starts.len() * size_of::<&[Point]>();
    m.external_bytes = prev + scratch;
    m.phase(out.retained_bytes())?;
    let refs = lines.iter().collect::<Vec<_>>();
    for (band, sign) in [([-0.13, 0.], 1.), ([0., 0.16], -1.)] {
        let mut start = 0;
        while start < refs.len() {
            let mut end = start;
            let mut points = 0;
            while end < refs.len() && points + refs[end].len() <= 4096 {
                points += refs[end].len();
                end += 1;
            }
            ensure!(end > start, "path border continuous line length");
            let g = geometry::ribbons(&refs[start..end], &[band], false, m)?;
            start = end;
            let first = out.parts.len();
            finish::append(out, world, g, Kind::PathBorder, None, -932, m)?;
            for i in first..out.parts.len() {
                let n = out.parts[i].vertices.len();
                m.phase(out.retained_bytes() + n * 12)?;
                let mut values = Vec::new();
                values.try_reserve_exact(n)?;
                for v in &out.parts[i].vertices {
                    values.push([distance(&index, v.position, m)? * sign, 0., 0.]);
                }
                out.parts[i].hold = Some(values);
                ensure!(
                    out.retained_bytes() <= m.output_limit(),
                    "path border retained budget"
                );
            }
        }
    }
    m.external_bytes = prev;
    Ok(())
}

#[test]
fn reverse_ring_skips_tile_cuts_and_stops_at_paving() -> Result<()> {
    let mut m = Meter {
        budget: Budget {
            preparation_bytes: PREPARATION_BYTES,
            retained_bytes: OUTPUT_BYTES,
        },
        stats: Stats::default(),
        profile: Default::default(),
        cancel: &|| false,
        external_bytes: 0,
    };
    let rect = |x, y, u, v| vec![vec![[x, y], [x, v], [u, v], [u, y]]];
    let paths = [rect(0., 0., 6., 2.)];
    let lawn = rect(-1., -1., 7., 3.);
    let paving = rect(3., 2., 6., 3.);
    let grass = areas([&lawn].into_iter(), &mut m)?;
    let blocked = areas([&paths[0], &paving].into_iter(), &mut m)?;
    let lines = trace(&paths, &grass, &blocked, [0., 0., 6., 6.], &mut m)?;
    assert_eq!(lines.starts.len(), 1);
    assert_eq!(lines.pts, [[3., 2.], [1.5, 2.], [0., 2.]]);
    let index = grid(&lines, &mut m)?;
    assert!((distance(&index, [1., 0., -2.13], &mut m)? - 0.13).abs() < 1e-6);
    Ok(())
}
