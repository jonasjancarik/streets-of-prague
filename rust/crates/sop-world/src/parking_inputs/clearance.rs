//! Source parkingClearance.ts lane, bend and junction swept-body corridors.
//! Query data only; never moves a car, installs a body or advances a clock.
use super::offers::segment_distance;
use crate::source_math::hypot2;
use anyhow::{Context, Result, ensure};
use sop_core::{
    network::{DriveGraph, PathPoint, junction_curve, junction_trim},
    vehicle::{self, FourWheelClass},
};
use std::mem::size_of;
mod packed;
#[derive(Clone, Copy)]
struct Segment {
    a: [f64; 2],
    b: [f64; 2],
    clearance: f64,
}
#[derive(Clone, Copy)]
struct Cell {
    at: [i64; 2],
    segment: u32,
}
pub struct Clearance {
    segments: Vec<Segment>,
    cells: Vec<Cell>,
    packed: Option<packed::Grid>,
    pub work: usize,
}
fn charge(work: &mut usize, n: usize) -> Result<()> {
    *work = work
        .checked_add(n)
        .context("parking clearance work overflow")?;
    ensure!(
        *work <= crate::tile_grid::MAX_WORK,
        "parking clearance work bound"
    );
    Ok(())
}
fn near(p: [f64; 2], b: [f64; 4], pad: f64) -> bool {
    p[0] >= b[0] - pad && p[0] <= b[2] + pad && p[1] >= b[1] - pad && p[1] <= b[3] + pad
}
fn cell_span(s: Segment) -> [[i64; 2]; 2] {
    [
        [
            ((s.a[0].min(s.b[0]) - 4.) / 10.).floor() as i64,
            ((s.a[1].min(s.b[1]) - 4.) / 10.).floor() as i64,
        ],
        [
            ((s.a[0].max(s.b[0]) + 4.) / 10.).floor() as i64,
            ((s.a[1].max(s.b[1]) + 4.) / 10.).floor() as i64,
        ],
    ]
}
fn offset(point: [f64; 2], heading: f64, along: f64) -> [f64; 2] {
    [
        point[0] + heading.cos() * along,
        point[1] + heading.sin() * along,
    ]
}
fn rotated(
    point: [f64; 2],
    lag: f64,
    heading: f64,
    offsets: &[f64],
    emit: &mut impl FnMut(Segment) -> Result<()>,
    radius: f64,
) -> Result<[[f64; 2]; 16]> {
    ensure!(
        offsets.len() * 2 <= 16,
        "parking actual canonical sweep circles"
    );
    let delta = (heading - lag).sin().atan2((heading - lag).cos());
    let rotations = (delta.abs() / 0.3).ceil().max(1.) as usize;
    for &o in offsets {
        for j in 1..=rotations {
            emit(Segment {
                a: offset(point, lag + delta * (j - 1) as f64 / rotations as f64, o),
                b: offset(point, lag + delta * j as f64 / rotations as f64, o),
                clearance: radius + 0.4,
            })?;
        }
    }
    let mut circles = [[0.; 2]; 16];
    let mut i = 0;
    for h in [lag, heading] {
        for &o in offsets {
            circles[i] = offset(point, h, o);
            i += 1;
        }
    }
    Ok(circles)
}
fn visit(
    graph: &DriveGraph,
    bounds: [f64; 4],
    work: &mut usize,
    each: &mut impl FnMut(Segment) -> Result<()>,
) -> Result<()> {
    // Actual canonical base TYPES, not selected engines or physical axle spans.
    let pickup =
        vehicle::profile(FourWheelClass::Pickup, None).context("parking actual Pickup base")?;
    let bus = vehicle::profile(FourWheelClass::Bus, None).context("parking actual Bus base")?;
    let fire = vehicle::profile(FourWheelClass::Fire, None).context("parking actual Fire base")?;
    let mut emit = |s: Segment| -> Result<()> {
        charge(work, 1)?;
        ensure!(
            s.a.into_iter()
                .chain(s.b)
                .chain([s.clearance])
                .all(f64::is_finite),
            "parking finite corridor"
        );
        if s.a[0].max(s.b[0]) < bounds[0] - 8.
            || s.a[0].min(s.b[0]) > bounds[2] + 8.
            || s.a[1].max(s.b[1]) < bounds[1] - 8.
            || s.a[1].min(s.b[1]) > bounds[3] + 8.
        {
            return Ok(());
        }
        each(s)
    };
    for e in graph
        .edges()
        .iter()
        .filter(|e| !e.raw().bridge && !e.raw().tunnel)
    {
        let points = e.path().pts();
        let lane = e.raw().source_lane.as_ref().and_then(|l|l.width).map_or(1.25,|w|(w/2.-(e.lane_offset()-e.middle()).abs()-0.1).clamp(0.95,1.25));
        for p in points.windows(2) {
            emit(Segment {
                a: p[0],
                b: p[1],
                clearance: lane,
            })?;
        }
        let radius = pickup.geometry.width / 2. + 0.02;
        let end = pickup.geometry.length / 2. - radius;
        let offsets = [-end, 0., end];
        let lag_distance = ((pickup.spec.vmax * 0.75).min(e.speed() * 1.2) * 0.3).max(1.);
        for k in 1..points.len() - 1 {
            let point = points[k];
            let same = |p: [f64; 2]| hypot2(p[0] - point[0], p[1] - point[1]) < 1e-6;
            if k > 1 && same(points[k - 1]) {
                continue;
            }
            let mut before = k as isize - 1;
            let mut after = k + 1;
            while before >= 0 && same(points[before as usize]) {
                before -= 1;
            }
            while after < points.len() && same(points[after]) {
                after += 1;
            }
            if before < 0 || after == points.len() || !near(point, bounds, 22.) {
                continue;
            }
            let a = points[before as usize];
            let b = points[after];
            let from = (point[1] - a[1]).atan2(point[0] - a[0]);
            let to = (b[1] - point[1]).atan2(b[0] - point[0]);
            let turn = (to - from).sin().atan2((to - from).cos()).abs();
            if end * turn.min(std::f64::consts::FRAC_PI_2).sin() <= 1.25 - radius {
                continue;
            }
            let steps = ((8. + lag_distance) / 0.75).ceil() as usize;
            let mut previous: Option<[[f64; 2]; 16]> = None;
            for i in 0..=steps {
                let s = e.path().cum()[k] - 4. + (8. + lag_distance) * i as f64 / steps as f64;
                let at = e.path().at(s);
                let lag = e.path().at(s - lag_distance).ang;
                let circles = rotated([at.x, at.y], lag, at.ang, &offsets, &mut emit, radius)?;
                if let Some(old) = previous {
                    for j in 0..6 {
                        emit(Segment {
                            a: old[j],
                            b: circles[j],
                            clearance: radius + 0.4,
                        })?;
                    }
                }
                previous = Some(circles);
            }
        }
        for p in e.raw().pts.windows(2) {
            emit(Segment {
                a: p[0],
                b: p[1],
                clearance: fire.geometry.width / 2. + 0.02,
            })?;
        }
    }
    for e in graph
        .edges()
        .iter()
        .filter(|e| !e.raw().bridge && !e.raw().tunnel)
    {
        let all = graph.outgoing(&e.raw().v);
        let ground =
            |f: &&std::sync::Arc<sop_core::network::DriveEdge>| !f.raw().bridge && !f.raw().tunnel;
        let forward = all
            .iter()
            .filter(ground)
            .any(|f| Some(f.serial()) != e.twin());
        for f in all
            .iter()
            .filter(ground)
            .filter(|f| !forward || Some(f.serial()) != e.twin())
        {
            for main in [false, true] {
                let trim = junction_trim(e, f, main);
                let path =
                    junction_curve(e.path().at(e.path().length() - trim), f.path().at(trim))?;
                if path.pts().iter().all(|p| p[0] < bounds[0] - 22.)
                    || path.pts().iter().all(|p| p[0] > bounds[2] + 22.)
                    || path.pts().iter().all(|p| p[1] < bounds[1] - 22.)
                    || path.pts().iter().all(|p| p[1] > bounds[3] + 22.)
                {
                    continue;
                }
                let spec = if main { &bus } else { &pickup };
                let radius = spec.geometry.width / 2. + 0.02;
                let n = 3usize.max(
                    ((spec.geometry.length - 2. * radius) / (2. * radius)).ceil() as usize + 1,
                );
                ensure!(n <= 8, "parking complete Source sweep circle count");
                let end = spec.geometry.length / 2. - radius;
                let mut offsets = [0.; 8];
                for (i, o) in offsets[..n].iter_mut().enumerate() {
                    *o = -end + 2. * end * i as f64 / (n - 1) as f64;
                }
                let at = |s: f64| -> PathPoint {
                    if s < 0. {
                        e.path().at(e.path().length() - trim + s)
                    } else if s > path.length() {
                        f.path().at(trim + s - path.length())
                    } else {
                        path.at(s)
                    }
                };
                // Source TYPES.bus has no wheelbase: its deliberate6m fallback,
                // independent of canonical physical axle span, as in Traffic.
                let wb = if main { 6. } else { 0. };
                let approach = if main { 8. } else { 4. };
                let total = path.length() + 2. * approach;
                let steps = (total / 0.75).ceil() as usize;
                let mut previous = None;
                for i in 0..=steps {
                    let s = -approach + total * i as f64 / steps as f64;
                    let p = at(s);
                    let front = at(s + wb);
                    let heading = if wb != 0. && hypot2(front.x - p.x, front.y - p.y) > wb / 2. {
                        (front.y - p.y).atan2(front.x - p.x)
                    } else {
                        p.ang
                    };
                    let point = [
                        p.x + heading.cos() * wb * 0.42,
                        p.y + heading.sin() * wb * 0.42,
                    ];
                    let lag = at(s - 1.).ang;
                    let circles = rotated(point, lag, heading, &offsets[..n], &mut emit, radius)?;
                    if let Some(old) = previous {
                        let old: [[f64; 2]; 16] = old;
                        for j in 0..2 * n {
                            emit(Segment {
                                a: old[j],
                                b: circles[j],
                                clearance: radius + 0.4,
                            })?;
                        }
                    }
                    previous = Some(circles);
                }
            }
        }
    }
    Ok(())
}
impl Clearance {
    pub fn prepare(graph: &DriveGraph, bounds: [f64; 4], available: usize) -> Result<Self> {
        Self::build(graph, bounds, available, true)
    }
    fn build(graph: &DriveGraph, bounds: [f64; 4], available: usize, pack: bool) -> Result<Self> {
        ensure!(
            bounds.into_iter().all(f64::is_finite)
                && bounds[0] < bounds[2]
                && bounds[1] < bounds[3],
            "parking actual corridor bounds"
        );
        // Canonical profiles and one junction curve (at most 29 points) are the only temporary
        // geometry owners; this prepaid scratch also covers stable-sort work.
        const SCRATCH: usize = 8192;
        ensure!(available >= SCRATCH, "parking corridor scratch preparing");
        let (mut segments, mut cells, mut work) = (0usize, 0usize, 0usize);
        let mut staging = pack.then(packed::Staging::default);
        let budget = available.saturating_sub(SCRATCH + size_of::<Self>());
        visit(graph, bounds, &mut work, &mut |s| {
            segments = segments
                .checked_add(1)
                .context("parking segment count overflow")?;
            let [lo, hi] = cell_span(s);
            let count = hi[0]
                .checked_sub(lo[0])
                .and_then(|n| n.checked_add(1))
                .and_then(|width| width.checked_mul(hi[1].checked_sub(lo[1])?.checked_add(1)?))
                .and_then(|n| usize::try_from(n).ok())
                .context("parking corridor cells overflow")?;
            cells = cells
                .checked_add(count)
                .context("parking cell count overflow")?;
            if let Some(bank) = &mut staging
                && !bank.push(s, lo, hi, budget)
            {
                staging = None;
            }
            Ok(())
        })?;
        if let Some(bank) = staging
            && let Some((segments, grid)) = bank.finish(cells, budget)
        {
            // Charge the same two traversals as the sparse path. A faster
            // index must not admit geometry beyond the original work limit.
            let first = work;
            charge(&mut work, first)?;
            return Ok(Self {
                segments,
                cells: Vec::new(),
                packed: Some(grid),
                work,
            });
        }
        let bytes = segments
            .checked_mul(size_of::<Segment>())
            .and_then(|n| n.checked_add(cells.checked_mul(2 * size_of::<Cell>())?))
            .and_then(|n| n.checked_add(SCRATCH + size_of::<Self>()))
            .context("parking corridor bytes overflow")?;
        ensure!(
            bytes <= available && u32::try_from(segments).is_ok(),
            "parking prepaid complete corridor"
        );
        let mut out = Self {
            segments: Vec::new(),
            cells: Vec::new(),
            packed: None,
            work,
        };
        out.segments.try_reserve_exact(segments)?;
        out.cells.try_reserve_exact(cells)?;
        visit(graph, bounds, &mut work, &mut |s| {
            let index = u32::try_from(out.segments.len())?;
            ensure!(
                out.segments.len() < out.segments.capacity(),
                "parking exact segment capacity"
            );
            out.segments.push(s);
            let [lo, hi] = cell_span(s);
            for i in lo[0]..=hi[0] {
                for j in lo[1]..=hi[1] {
                    ensure!(
                        out.cells.len() < out.cells.capacity(),
                        "parking exact cell capacity"
                    );
                    out.cells.push(Cell {
                        at: [i, j],
                        segment: index,
                    });
                }
            }
            Ok(())
        })?;
        out.cells.sort_by_key(|c| c.at);
        out.work = work;
        ensure!(
            out.segments.len() == segments
                && out.cells.len() == cells
                && out.retained_bytes() <= available,
            "parking actual complete corridor capacities"
        );
        Ok(out)
    }
    pub fn retained_bytes(&self) -> usize {
        size_of::<Self>()
            + self.segments.capacity() * size_of::<Segment>()
            + self.cells.capacity() * size_of::<Cell>()
            + self.packed.as_ref().map_or(0, packed::Grid::bytes)
    }
    pub fn clear(&self, point: [f64; 2], radius: f64) -> Result<bool> {
        ensure!(
            point.into_iter().chain([radius]).all(f64::is_finite) && radius >= 0.,
            "parking actual corridor query"
        );
        let key = point.map(|v| (v / 10.).floor() as i64);
        if let Some(grid) = &self.packed {
            for &id in grid.at(key) {
                let s = self.segments[id as usize];
                if segment_distance(point, s.a, s.b) < radius + s.clearance {
                    return Ok(false);
                }
            }
            return Ok(true);
        }
        let start = self.cells.partition_point(|c| c.at < key);
        for entry in self.cells[start..].iter().take_while(|c| c.at == key) {
            let s = self.segments[entry.segment as usize];
            if segment_distance(point, s.a, s.b) < radius + s.clearance {
                return Ok(false);
            }
        }
        Ok(true)
    }
}
