//! map/railingPlaces.ts. Classify once in the tile worker, before either
//! collision capture or the standing/fallen section owners see the lines.
use crate::{MapIndex, bounded::Barrier, source_math::hypot2};
use anyhow::{Result, ensure};
use std::mem::size_of;

type Point = [f64; 2];
struct Core([Point; 3]);
impl Core {
    fn new(index: &MapIndex) -> Result<Self> {
        let projection = index.projection()?;
        Ok(Self([
            projection.to_local(14.4213, 50.0875)?,
            projection.to_local(14.4034, 50.0880)?,
            projection.to_local(14.3975, 50.0890)?,
        ]))
    }
    fn contains(&self, [x, y]: Point) -> bool {
        self.0
            .iter()
            .zip([750., 550., 450.])
            .any(|([cx, cy], r)| hypot2(x - cx, y - cy) < r)
    }
    fn look(&self, p: Point) -> f64 {
        if self.contains(p) || hash((p[0] / 40.).floor(), (p[1] / 40.).floor(), 3.) < 0.35 {
            1.
        } else {
            0.
        }
    }
}

fn hash(x: f64, y: f64, salt: f64) -> f64 {
    let h = (x * 127.1 + y * 311.7 + salt * 74.7).sin() * 43758.5453;
    h - h.floor()
}

fn surveyed(row: &Barrier) -> bool {
    row.kind == "railing" || (row.kind == "fence" && row.s == Some(1.) && row.h == Some(1.))
}
#[derive(Default, Clone, Copy)]
struct Group {
    parent: usize,
    lines: usize,
    all: f64,
    spans: f64,
    long: bool,
    chain: bool,
}
fn root(groups: &mut [Group], mut i: usize) -> usize {
    while groups[i].parent != i {
        groups[i].parent = groups[groups[i].parent].parent;
        i = groups[i].parent;
    }
    i
}

struct End {
    p: Point,
    row: usize,
}
fn round(x: f64) -> f64 {
    let floor = x.floor();
    if x - floor < 0.5 { floor } else { floor + 1. }
}
impl End {
    fn key(&self) -> [i64; 2] {
        self.p.map(|v| round(v * 10.) as i64)
    }
}

pub(crate) fn classify(
    index: &MapIndex,
    rows: &mut [Barrier],
    available: usize,
    cancel: &dyn Fn() -> bool,
) -> Result<()> {
    if !rows
        .iter()
        .any(|r| r.kind == "railing" || r.kind == "fence")
    {
        return Ok(());
    }
    classify_in(&Core::new(index)?, rows, available, cancel)
}

fn classify_in(
    core: &Core,
    rows: &mut [Barrier],
    available: usize,
    cancel: &dyn Fn() -> bool,
) -> Result<()> {
    let n = rows.len();
    ensure!(
        n <= 4096 && n * (size_of::<Group>() + 2 * size_of::<End>() + 8) <= available,
        "surveyed fence worker credit"
    );
    let mut groups = Vec::new();
    let mut ends = Vec::new();
    groups.try_reserve_exact(n)?;
    ends.try_reserve_exact(n * 2)?;
    ensure!(
        groups.capacity() == n && ends.capacity() == n * 2,
        "surveyed fence capacity"
    );
    let mut points = 0;
    for (row, line) in rows.iter().enumerate() {
        ensure!(!cancel(), "fence classification cancelled");
        points += line.pts.len();
        ensure!(
            points <= 32768
                && line
                    .pts
                    .iter()
                    .flatten()
                    .all(|x| x.is_finite() && x.abs() <= 1e7),
            "surveyed fence points"
        );
        groups.push(Group {
            parent: row,
            ..Default::default()
        });
        if surveyed(line)
            && let (Some(&a), Some(&b)) = (line.pts.first(), line.pts.last())
        {
            ends.push(End { p: a, row });
            ends.push(End { p: b, row });
        }
    }
    ends.sort_unstable_by_key(End::key);
    for pair in ends.windows(2) {
        if pair[0].key() == pair[1].key() {
            let a = root(&mut groups, pair[0].row);
            let b = root(&mut groups, pair[1].row);
            groups[a].parent = b;
        }
    }
    // Preserve row and segment addition order even at the 50% and 30% ties.
    for (i, row) in rows.iter().enumerate().filter(|(_, r)| surveyed(r)) {
        let id = root(&mut groups, i);
        let g = &mut groups[id];
        g.lines += 1;
        for pair in row.pts.windows(2) {
            let l = hypot2(pair[1][0] - pair[0][0], pair[1][1] - pair[0][1]);
            g.all += l;
            if (1. ..=2.8).contains(&l) {
                g.spans += l;
            }
            g.long |= l > 2.8;
        }
    }
    for g in &mut groups {
        g.chain = g.lines >= 2 && g.spans >= 0.5 * g.all;
    }
    // Source repeatedly grows from seeded chains across gaps. Its fixed point
    // is every eligible component connected to a seed by strict <4m hops.
    ends.retain(|e| {
        let i = root(&mut groups, e.row);
        let g = groups[i];
        !g.long || g.spans >= 0.3 * g.all
    });
    ends.sort_unstable_by(|a, b| a.p[0].total_cmp(&b.p[0]));
    let mut work = 0;
    for (i, end) in ends.iter().enumerate() {
        ensure!(!cancel(), "chain classification cancelled");
        for next in &ends[i + 1..] {
            let dx = next.p[0] - end.p[0];
            if dx >= 4. {
                break;
            }
            work += 1;
            ensure!(work <= 34_000_000, "chain endpoint work");
            if hypot2(dx, next.p[1] - end.p[1]) < 4. {
                let a = root(&mut groups, end.row);
                let b = root(&mut groups, next.row);
                groups[a].parent = b;
                groups[b].chain |= groups[a].chain;
            }
        }
    }
    for (i, row) in rows.iter_mut().enumerate() {
        let Some(&p) = row.pts.first() else { continue };
        if surveyed(row) {
            let id = root(&mut groups, i);
            if groups[id].chain {
                row.kind = "chain".into();
                row.look = None;
                row.h = None;
            } else {
                row.kind = "railing".into();
                row.h = Some(row.h.unwrap_or(1.));
                row.look = Some(core.look(p));
            }
            row.s = None;
        } else if row.kind == "fence" && core.contains(p) {
            row.look = Some(2.);
        }
    }
    Ok(())
}

use crate::{
    TileMetadata,
    ground_footprints::{self, Block},
    road_markings::{self, zebra},
    tile_sources::TileSources,
};
use anyhow::Context;

struct Rail {
    pts: [Point; 2],
    look: f64,
}

#[derive(Clone, Copy)]
struct Path {
    a: Point,
    b: Point,
    gap: f64,
}
fn near([x, y]: Point, [ax, ay]: Point, b: Point) -> f64 {
    let (dx, dy) = (b[0] - ax, b[1] - ay);
    let len2 = dx * dx + dy * dy;
    let u = if len2 == 0. {
        0.
    } else {
        (((x - ax) * dx + (y - ay) * dy) / len2).clamp(0., 1.)
    };
    hypot2(ax + dx * u - x, ay + dy * u - y)
}
fn approaches(
    tile: &TileMetadata,
    available: usize,
    spend: &mut impl FnMut(usize) -> Result<()>,
) -> Result<Vec<Path>> {
    let n = tile
        .walk
        .iter()
        .map(|e| e.pts.len().saturating_sub(1))
        .sum::<usize>();
    ensure!(
        n <= available / size_of::<Path>(),
        "railing walk approach phase"
    );
    let mut list = Vec::new();
    list.try_reserve_exact(n)?;
    ensure!(
        list.capacity() <= available / size_of::<Path>(),
        "railing walk capacity"
    );
    let mut on_zebra = |p: Point| -> Result<bool> {
        for crossing in &tile.crossings {
            spend(crossing.len() + 1)?;
            if crossing.windows(2).any(|s| near(p, s[0], s[1]) < 1.) {
                return Ok(true);
            }
        }
        Ok(false)
    };
    for edge in &tile.walk {
        let gap = 1_f64.max(edge.width.unwrap_or_default() / 2.);
        for s in edge.pts.windows(2) {
            let (a, b) = (s[0], s[1]);
            if !on_zebra(a)? || !on_zebra(b)? {
                list.push(Path { a, b, gap });
            }
        }
    }
    Ok(list)
}

pub(crate) fn crossings(
    index: &MapIndex,
    tile: &mut TileMetadata,
    sources: Option<&TileSources>,
    available: usize,
    cancel: &dyn Fn() -> bool,
) -> Result<usize> {
    if tile.crossings.is_empty() || tile.drive.is_empty() {
        return Ok(0);
    }
    let inputs = road_markings::approaches(tile, false, available, cancel)?;
    let out = zebra::crossings(
        zebra::Input {
            crossings: &tile.crossings,
            edges: &inputs.edges,
            road: &inputs.road,
            box_: tile.r#box,
        },
        20_000_000 - inputs.points as u64 * 8,
        cancel,
    )?;
    if out.ends.is_empty() {
        return Ok(0);
    }
    let n = 2 * out.ends.len();
    let remaining = (available - inputs.base)
        .checked_sub(n * size_of::<Rail>())
        .context("crossing rail candidates")?;
    let sources = sources.context("crossing rails require landmark manifest")?;
    let surveyed = tile.ipr.is_some() && tile.source_solid_present;
    let polygons = inputs
        .road
        .iter()
        .copied()
        .chain(tile.areas.get("parking").into_iter().flatten())
        .chain(tile.roads.get("trambed").into_iter().flatten())
        .chain(tile.areas.get("water").into_iter().flatten())
        .chain(
            tile.buildings
                .iter()
                .filter(|b| b.minh < 3. && (!surveyed || b.no_ipr))
                .map(|b| &b.rings),
        )
        .chain(surveyed.then_some(&tile.solid).into_iter().flatten())
        .chain(sources.wire_solids(crate::streaming::TileId(tile.i, tile.j))?);
    let mut work = 0usize;
    let mut spend = |count: usize| {
        ensure!(!cancel(), "crossing rail cancellation");
        work = work
            .checked_add(count)
            .context("crossing rail work overflow")?;
        ensure!(work <= 100_000_000, "crossing rail work bound");
        Ok(())
    };
    let paths = approaches(tile, remaining, &mut spend)?;
    let blocks = ground_footprints::prepare_polygons(
        polygons,
        remaining - paths.capacity() * size_of::<Path>(),
        &mut spend,
    )?;
    let rails = place(
        &Core::new(index)?,
        tile.r#box,
        &out.ends,
        &paths,
        &blocks,
        &mut spend,
    )?;
    drop(blocks);
    drop(paths);
    drop(out);
    drop(inputs);
    if rails.is_empty() {
        return Ok(0);
    }
    let rows = &mut tile.fences;
    ensure!(
        rows.len() + rails.len() <= 4096
            && rows.iter().map(|r| r.pts.len()).sum::<usize>() + rails.len() * 2 <= 32768,
        "crossing rail geometry envelope"
    );
    let bytes = (rows.len() + rails.len()) * size_of::<Barrier>()
        + rails.len() * (2 * size_of::<Point>() + 7);
    ensure!(
        bytes + rails.capacity() * size_of::<Rail>() <= available,
        "crossing rail output credit"
    );
    // Reserve the entire new table alongside the original metadata allowance.
    // The points and strings on existing rows stay in their original buffers.
    let original_capacity = rows.capacity();
    rows.try_reserve_exact(rails.len())?;
    ensure!(
        rows.capacity() <= (rows.len() + rails.len()).max(original_capacity),
        "crossing rail table allocation"
    );
    for rail in rails {
        rows.push(Barrier {
            level: None,
            pts: Vec::from(rail.pts),
            kind: "railing".into(),
            look: Some(rail.look),
            h: Some(1.),
            s: None,
        });
    }
    Ok(bytes)
}

fn place(
    core: &Core,
    [x0, y0, x1, y1]: [f64; 4],
    ends: &[zebra::End<'_>],
    paths: &[Path],
    blocks: &[Block<'_>],
    mut spend: impl FnMut(usize) -> Result<()>,
) -> Result<Vec<Rail>> {
    let mut rails = Vec::new();
    rails.try_reserve_exact(2 * ends.len())?;
    ensure!(
        rails.capacity() == 2 * ends.len(),
        "crossing rail allocation"
    );
    for (i, end) in ends.iter().enumerate() {
        spend(1)?;
        let [kx, ky] = end.at;
        if !["trunk", "primary", "secondary", "tertiary"]
            .iter()
            .any(|hw| end.hw.starts_with(hw))
            || hash(round(kx / 3.), round(ky / 3.), 1.) > 0.8
        {
            continue;
        }
        let at = |b: f64, s: f64| {
            [
                kx + end.out[0] * b + end.along[0] * s,
                ky + end.out[1] * b + end.along[1] * s,
            ]
        };
        let mut kerb = 0.;
        while kerb < 3. && ground_footprints::blocked(blocks, at(kerb + 0.05, 0.), &mut spend)? {
            kerb += 0.1;
        }
        if kerb >= 3. {
            continue;
        }
        let b = kerb + 0.45;
        let mut open = |s: f64| -> Result<bool> {
            let [x, y] = at(b, s);
            if !(x > x0 + 0.5 && x < x1 - 0.5 && y > y0 + 0.5 && y < y1 - 0.5)
                || ground_footprints::blocked(blocks, at(b - 0.25, s), &mut spend)?
                || ground_footprints::blocked(blocks, [x, y], &mut spend)?
                || ground_footprints::blocked(blocks, at(b + 0.3, s), &mut spend)?
            {
                return Ok(false);
            }
            spend(ends.len() + paths.len())?;
            if paths.iter().any(|path| {
                let [rx, ry] = end.along;
                let dx = path.b[0] - path.a[0];
                let dy = path.b[1] - path.a[1];
                let len = hypot2(dx, dy);
                ((dx * rx + dy * ry) / if len == 0. { 1. } else { len }).abs() < 0.7
                    && near([x, y], path.a, path.b) <= path.gap
            }) {
                return Ok(false);
            }
            Ok(ends
                .iter()
                .enumerate()
                .all(|(j, e)| i == j || hypot2(e.at[0] - x, e.at[1] - y) > 2.1 + 0.5))
        };
        for side in [-1., 1.] {
            let mut s = 2.1;
            if !open(s * side)? {
                continue;
            }
            while s + 0.25 <= 2.1 + 7. && open((s + 0.25) * side)? {
                s += 0.25;
            }
            if s - 2.1 >= 2.5 {
                rails.push(Rail {
                    pts: [at(b, 2.1 * side), at(b, s * side)],
                    look: core.look(end.at),
                });
            }
        }
    }
    Ok(rails)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn crossing_uses_busy_road_and_stops_before_another_mouth() -> Result<()> {
        let core = Core([[0.; 2]; 3]);
        let x = (-10..=10)
            .map(f64::from)
            .find(|&x| hash(round(x / 3.), 0., 1.) <= 0.8)
            .unwrap();
        let end = |at, hw| zebra::End {
            at,
            hw,
            out: [0., 1.],
            along: [1., 0.],
            width: 3.,
        };
        let ends = [
            end([x, 0.], "primary_link"),
            end([x + 4., 0.], "residential"),
        ];
        let rails = place(&core, [-30., -30., 30., 30.], &ends, &[], &[], |_| Ok(()))?;
        assert_eq!(rails.len(), 1);
        assert_eq!(rails[0].pts[0], [x - 2.1, 0.45]);
        assert!(rails[0].pts[1][0] < x - 8.8);
        assert_eq!(rails[0].look, 1.);
        let path = Path {
            a: [x - 3., -1.],
            b: [x - 3., 2.],
            gap: 1.,
        };
        assert!(
            place(&core, [-30., -30., 30., 30.], &ends, &[path], &[], |_| Ok(
                ()
            ))?
            .is_empty()
        );
        Ok(())
    }
    #[test]
    fn joins_old_survey_and_propagates_only_across_eligible_gaps() -> Result<()> {
        let line = |x, y| Barrier {
            level: None,
            kind: "fence".into(),
            pts: vec![[x, 0.], [y, 0.]],
            h: Some(1.),
            s: Some(1.),
            look: None,
        };
        let mut rows = [
            line(11., 13.),
            line(7.5, 8.),
            line(0., 2.),
            line(2.04, 4.),
            line(17., 19.),
            line(20., 27.),
            line(30., 31.),
        ];
        rows[6].s = None;
        let core = Core([[0.; 2]; 3]);
        classify_in(&core, &mut rows, 4096, &|| false)?;
        assert!(rows[..4].iter().all(|r| r.kind == "chain" && r.h.is_none()));
        assert!(
            rows[4..6]
                .iter()
                .all(|r| r.kind == "railing" && r.look == Some(1.))
        );
        assert_eq!(rows[6].kind, "fence");
        assert_eq!(rows[6].look, Some(2.));
        Ok(())
    }
}
