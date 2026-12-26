//! Source parking.ts mapped-lot and kerb offers, before any constructor/RNG or
//! placement acceptance. Cold output is prepaid by the calling cache worker.
use super::Inputs;
use crate::{bounded::in_polygon, source_math::hypot2};
use anyhow::{Context, Result, ensure};
use sop_core::network::{DriveEdge, ParkingOrientation};
use std::{mem::size_of, sync::Arc};
const ANGLE: f64 = 0.9;
const ROW_END: f64 = 10.;

#[derive(Clone, Copy, Debug)]
pub struct Slot {
    pub point: [f64; 2],
    pub heading: f64,
    pub lot: bool,
    pub bay: bool,
    pub angled: bool,
    pub with_traffic: bool,
    pub perpendicular: bool,
    pub forward: bool,
}
pub struct Prepared {
    pub slots: Vec<Slot>,
    pub lot_count: usize,
    pub work: usize,
}
impl Prepared {
    pub fn retained_bytes(&self) -> usize {
        size_of::<Self>() + self.slots.capacity() * size_of::<Slot>()
    }
}
#[derive(Clone, Copy)]
struct Frame {
    ux: f64,
    uy: f64,
    vx: f64,
    vy: f64,
    origin: [f64; 2],
    lo: f64,
    hi: f64,
    across: f64,
}
impl Frame {
    fn new(ring: &[[f64; 2]], angle: f64) -> Self {
        let ux = angle.cos();
        let uy = angle.sin();
        let vx = -uy;
        let vy = ux;
        let origin = ring[0];
        let (mut lo, mut hi, mut v0, mut v1) = (
            f64::INFINITY,
            f64::NEG_INFINITY,
            f64::INFINITY,
            f64::NEG_INFINITY,
        );
        for p in ring {
            let u = (p[0] - origin[0]) * ux + (p[1] - origin[1]) * uy;
            let v = (p[0] - origin[0]) * vx + (p[1] - origin[1]) * vy;
            lo = lo.min(u);
            hi = hi.max(u);
            v0 = v0.min(v);
            v1 = v1.max(v);
        }
        Self {
            ux,
            uy,
            vx,
            vy,
            origin,
            lo,
            hi,
            across: v1 - v0,
        }
    }
    fn uv(self, p: [f64; 2]) -> [f64; 2] {
        let x = p[0] - self.origin[0];
        let y = p[1] - self.origin[1];
        [x * self.ux + y * self.uy, x * self.vx + y * self.vy]
    }
    fn point(self, u: f64, v: f64) -> [f64; 2] {
        [
            self.origin[0] + self.ux * u + self.vx * v,
            self.origin[1] + self.uy * u + self.vy * v,
        ]
    }
}
fn charge(work: &mut usize, n: usize) -> Result<()> {
    *work = work.checked_add(n).context("parking offer work overflow")?;
    ensure!(
        *work <= crate::tile_grid::MAX_WORK,
        "parking offer work bound"
    );
    Ok(())
}
pub(super) fn segment_distance(p: [f64; 2], a: [f64; 2], b: [f64; 2]) -> f64 {
    let dx = b[0] - a[0];
    let dy = b[1] - a[1];
    let d = dx * dx + dy * dy;
    let t =
        (((p[0] - a[0]) * dx + (p[1] - a[1]) * dy) / if d == 0. { 1. } else { d }).clamp(0., 1.);
    hypot2(p[0] - a[0] - t * dx, p[1] - a[1] - t * dy)
}
fn strip_width(ring: &[[f64; 2]]) -> f64 {
    let (mut area, mut perimeter) = (0., 0.);
    let mut j = ring.len() - 1;
    for (i, p) in ring.iter().enumerate() {
        let q = ring[j];
        area += q[0] * p[1] - p[0] * q[1];
        perimeter += hypot2(p[0] - q[0], p[1] - q[1]);
        j = i;
    }
    let area = area.abs() / 2.;
    (perimeter - (perimeter * perimeter - 16. * area).max(0.).sqrt()) / 4.
}
fn kerb_at(ring: &[[f64; 2]], point: [f64; 2], angle: f64) -> f64 {
    let (mut best, mut heading) = (f64::INFINITY, angle);
    let mut j = ring.len() - 1;
    for (i, &b) in ring.iter().enumerate() {
        let a = ring[j];
        j = i;
        let h = (b[1] - a[1]).atan2(b[0] - a[0]);
        if (h - angle).sin().abs() > 0.5 {
            continue;
        }
        let d = segment_distance(point, a, b);
        if d < best {
            best = d;
            heading = if (h - angle).cos() < 0. {
                h + std::f64::consts::PI
            } else {
                h
            };
        }
    }
    heading
}
fn lane_beside(
    ring: &[[f64; 2]],
    angle: f64,
    edges: &[Arc<DriveEdge>],
    work: &mut usize,
) -> Result<Option<(f64, bool)>> {
    let (mut x, mut y) = (0., 0.);
    for p in ring {
        x += p[0];
        y += p[1];
    }
    x /= ring.len() as f64;
    y /= ring.len() as f64;
    let mut best: Option<(f64, f64, bool)> = None;
    for edge in edges {
        for pair in edge.path().pts().windows(2) {
            charge(work, 1)?;
            let a = pair[0];
            let b = pair[1];
            let dx = b[0] - a[0];
            let dy = b[1] - a[1];
            let den = dx * dx + dy * dy;
            let t = (((x - a[0]) * dx + (y - a[1]) * dy) / if den == 0. { 1. } else { den })
                .clamp(0., 1.);
            let d = hypot2(x - a[0] - dx * t, y - a[1] - dy * t);
            if d > 15. {
                continue;
            }
            let h = dy.atan2(dx);
            if (h - angle).sin().abs() > 0.5 {
                continue;
            }
            let right = (x - a[0]) * dy - (y - a[1]) * dx > 0.;
            let score = d + if right || edge.raw().oneway { 0. } else { 100. };
            if best.is_none_or(|b| score < b.0) {
                best = Some((score, h, right));
            }
        }
    }
    Ok(best.map(|(_, h, right)| (h, right)))
}
fn kind(value: Option<&str>, width: f64) -> Result<ParkingOrientation> {
    Ok(match value {
        Some("parallel") => ParkingOrientation::Parallel,
        Some("diagonal") => ParkingOrientation::Diagonal,
        Some("perpendicular") => ParkingOrientation::Perpendicular,
        None => {
            if width < 4.5 {
                ParkingOrientation::Parallel
            } else if width < 5.6 {
                ParkingOrientation::Diagonal
            } else {
                ParkingOrientation::Perpendicular
            }
        }
        _ => anyhow::bail!("invalid actual parking lot orientation"),
    })
}
fn lot_slots(
    input: &Inputs,
    edges: &[Arc<DriveEdge>],
    crossings: &mut Vec<f64>,
    work: &mut usize,
    each: &mut impl FnMut(Slot) -> Result<()>,
) -> Result<()> {
    for recipe in input.effective_lots() {
        let rings = recipe.rings;
        let ring = &rings[0];
        let (mut angle, mut best) = (0., 0.);
        for (i, &p) in ring.iter().enumerate() {
            let q = ring[(i + 1) % ring.len()];
            let length = hypot2(q[0] - p[0], q[1] - p[1]);
            if length > best {
                best = length;
                angle = (q[1] - p[1]).atan2(q[0] - p[0]);
            }
        }
        let mut frame = Frame::new(ring, angle);
        let orientation = kind(recipe.orientation, frame.across.min(strip_width(ring)))?;
        let (mut slant, mut nose) = (ANGLE, std::f64::consts::FRAC_PI_2);
        let lane = lane_beside(ring, angle, edges, work)?;
        if let Some((heading, right)) = lane {
            if (heading - angle).cos() < 0. {
                angle += std::f64::consts::PI;
                frame = Frame::new(ring, angle);
            }
            if orientation == ParkingOrientation::Diagonal {
                slant = if right { -ANGLE } else { ANGLE };
            }
            nose = if right {
                -std::f64::consts::FRAC_PI_2
            } else {
                std::f64::consts::FRAC_PI_2
            };
        }
        let (depth, gap, step, end, turn) = match orientation {
            ParkingOrientation::Parallel => (2., 0.6, 6., 2.8, 0.),
            ParkingOrientation::Diagonal => (4.8, 0.7, 3., 1.8, slant),
            ParkingOrientation::Perpendicular => (5., 0.6, 2.6, 1.3, nose),
            ParkingOrientation::No => unreachable!(),
        };
        let mut u = frame.lo + end;
        while u < frame.hi - end + 0.5 {
            charge(work, ring.len())?;
            crossings.clear();
            let mut j = ring.len() - 1;
            for (i, &p) in ring.iter().enumerate() {
                let [ua, va] = frame.uv(ring[j]);
                let [ub, vb] = frame.uv(p);
                j = i;
                if (ua > u) != (ub > u) {
                    ensure!(
                        crossings.len() < crossings.capacity(),
                        "parking prepaid crossing capacity"
                    );
                    crossings.push(va + (u - ua) * (vb - va) / (ub - ua));
                }
            }
            crossings.sort_unstable_by(f64::total_cmp);
            for pair in crossings.as_chunks::<2>().0 {
                let (v0, v1) = (pair[0], pair[1]);
                if v1 - v0 < 1.2 {
                    continue;
                }
                let mut offer = |v: f64, heading: f64, perpendicular: bool| -> Result<()> {
                    charge(work, 1)?;
                    let point = frame.point(u, v);
                    if in_polygon(rings, point[0], point[1]) {
                        each(Slot {
                            point,
                            heading: kerb_at(ring, point, angle) + heading,
                            lot: true,
                            bay: orientation != ParkingOrientation::Parallel,
                            angled: orientation == ParkingOrientation::Diagonal,
                            with_traffic: orientation == ParkingOrientation::Parallel
                                && lane.is_some(),
                            perpendicular,
                            forward: false,
                        })?;
                    }
                    Ok(())
                };
                if recipe.inner.is_some_and(|v| v != 0.)
                    && orientation == ParkingOrientation::Perpendicular
                    && v1 - v0 >= 16.
                {
                    let mut v = v0;
                    if v1 - v < 5. {
                        continue;
                    }
                    offer(v + 2.5, -std::f64::consts::FRAC_PI_2, false)?;
                    v += 5.;
                    while v + 11. <= v1 + 1e-6 {
                        v += 6.;
                        offer(v + 2.5, -std::f64::consts::FRAC_PI_2, false)?;
                        v += 5.;
                        if v + 5. <= v1 + 1e-6 {
                            offer(v + 2.5, std::f64::consts::FRAC_PI_2, false)?;
                            v += 5.;
                        }
                    }
                } else {
                    let mut v = v0 + depth / 2.;
                    let mut any = false;
                    while v <= v1 - depth / 2. + 1e-6 {
                        offer(
                            v,
                            turn,
                            orientation == ParkingOrientation::Perpendicular && lane.is_some(),
                        )?;
                        any = true;
                        v += depth + gap;
                    }
                    if !any {
                        offer(
                            (v0 + v1) / 2.,
                            turn,
                            orientation == ParkingOrientation::Perpendicular && lane.is_some(),
                        )?;
                    }
                }
            }
            u += step;
        }
    }
    Ok(())
}
pub(super) fn line_length(points: &[[f64; 2]]) -> f64 {
    points.windows(2).fold(0., |sum, p| {
        sum + hypot2(p[1][0] - p[0][0], p[1][1] - p[0][1])
    })
}
pub(super) fn line_at(points: &[[f64; 2]], station: f64) -> [f64; 3] {
    let length = line_length(points);
    let station = station.clamp(0., length);
    let mut previous = 0.;
    for (i, p) in points.windows(2).enumerate() {
        let dx = p[1][0] - p[0][0];
        let dy = p[1][1] - p[0][1];
        let next = previous + hypot2(dx, dy);
        if next >= station || i + 2 == points.len() {
            let den = next - previous;
            let t = (station - previous) / if den == 0. { 1. } else { den };
            return [p[0][0] + dx * t, p[0][1] + dy * t, dy.atan2(dx)];
        }
        previous = next;
    }
    unreachable!("qualified DriveEdge has two points")
}
pub(crate) fn clear_of_crossings_and_rails(tile: &crate::TileMetadata, point: [f64; 2]) -> bool {
    let near = |line: &[[f64; 2]], radius| {
        line.windows(2).any(|p| segment_distance(point, p[0], p[1]) < radius)
    };
    // Sampled at both bumpers and the centre. Allow for the width of
    // the car plus the crossing or a passing tram on a parallel track.
    !tile.crossings.iter().any(|line| near(line, 3.))
        && !tile.rails.iter().flatten().any(|rail| near(&rail.pts, 2.6))
}

/// Visit mapped parallel bays without constructing parked actors. Reuse the
/// centreline offsets, lane clearance and junction margins of ordinary parking.
pub fn starter_bays(edge: &Arc<DriveEdge>, visit: &mut impl FnMut(Slot, f64)) -> Result<()> {
    if edge.raw().park.and_then(|p| p[0]) != Some(ParkingOrientation::Parallel) {
        return Ok(());
    }
    let mut work = 0;
    kerb_slots(std::slice::from_ref(edge), &[], &mut work, &mut |slot, side, station| {
        if side > 0. { visit(slot, station); }
        Ok(())
    })
}

fn kerb_slots(
    edges: &[Arc<DriveEdge>],
    lots: &[Slot],
    work: &mut usize,
    each: &mut impl FnMut(Slot, f64, f64) -> Result<()>,
) -> Result<()> {
    for edge in edges {
        let raw = edge.raw();
        if raw.bridge || raw.tunnel || edge.path().length() < 30. {
            continue;
        }
        for side in [1., -1.].into_iter().take(if raw.oneway { 2 } else { 1 }) {
            let n = usize::from(side < 0.);
            let tagged = raw.park.and_then(|p| p[n]);
            let orientation = tagged.unwrap_or(
                if matches!(
                    raw.hw.as_str(),
                    "motorway"
                        | "motorway_link"
                        | "trunk"
                        | "trunk_link"
                        | "primary_link"
                        | "secondary_link"
                        | "tertiary_link"
                ) {
                    ParkingOrientation::No
                } else {
                    ParkingOrientation::Parallel
                },
            );
            if orientation == ParkingOrientation::No {
                continue;
            }
            let mapped = raw.kerb.and_then(|v| v[n]);
            if tagged.is_none()
                && mapped.is_some()
                && raw.oneway
                && raw.lanes.unwrap_or(0.) >= 2.
                && matches!(raw.hw.as_str(), "primary" | "secondary")
                && mapped.unwrap() - raw.lanes.unwrap() * 3. / 2. < 1.9
            {
                continue;
            }
            let kerb = if let Some(value) = mapped {
                if orientation == ParkingOrientation::Parallel {
                    value - 1.05
                } else {
                    (value - 2.45).max(raw.width / 2. + 2.55)
                }
            } else {
                raw.width / 2.
                    + match orientation {
                        ParkingOrientation::Parallel => -1.05,
                        ParkingOrientation::Diagonal => 2.55,
                        ParkingOrientation::Perpendicular => 2.5,
                        ParkingOrientation::No => unreachable!(),
                    }
            };
            if orientation == ParkingOrientation::Parallel
                && (side * kerb - edge.lane_offset()).abs() < 2.3
            {
                continue;
            }
            let (step, turn) = match orientation {
                ParkingOrientation::Parallel => (6., 0.),
                ParkingOrientation::Diagonal => (3., -ANGLE * side),
                ParkingOrientation::Perpendicular => (2.6, -std::f64::consts::FRAC_PI_2 * side),
                ParkingOrientation::No => unreachable!(),
            };
            let length = line_length(&raw.pts);
            let mut station = ROW_END;
            while station < length - ROW_END {
                charge(work, raw.pts.len() + lots.len() + 1)?;
                let [x, y, heading] = line_at(&raw.pts, station);
                let point = [
                    x + heading.sin() * kerb * side,
                    y - heading.cos() * kerb * side,
                ];
                if !lots.iter().any(|s| {
                    (s.point[0] - point[0]).abs() < 4.5 && (s.point[1] - point[1]).abs() < 4.5
                }) {
                    each(Slot {
                        point,
                        heading: heading + turn,
                        lot: false,
                        bay: orientation != ParkingOrientation::Parallel,
                        angled: orientation == ParkingOrientation::Diagonal,
                        with_traffic: orientation == ParkingOrientation::Parallel,
                        perpendicular: orientation == ParkingOrientation::Perpendicular,
                        forward: false,
                    }, side, station)?;
                }
                station += step;
            }
        }
    }
    Ok(())
}
/// No random numbers/constructors are consumed. Count the authentic offers,
/// then reserve exact output capacity; no arbitrary spot count clips a tile.
/// `available` is the caller's already-held cold CPU envelope, not extra credit.
pub fn prepare(input: &Inputs, edges: &[Arc<DriveEdge>], available: usize) -> Result<Prepared> {
    let max_ring = input
        .effective_lots()
        .map(|l| l.rings[0].len())
        .max()
        .unwrap_or(0);
    let scratch_bytes = max_ring
        .checked_mul(size_of::<f64>())
        .context("parking scratch overflow")?;
    ensure!(
        scratch_bytes + size_of::<Prepared>() <= available,
        "parking prepaid offer scratch"
    );
    let mut crossings = Vec::new();
    crossings.try_reserve_exact(max_ring)?;
    let mut work = 0;
    let mut lot_count = 0usize;
    lot_slots(input, edges, &mut crossings, &mut work, &mut |_| {
        lot_count = lot_count
            .checked_add(1)
            .context("parking offer count overflow")?;
        Ok(())
    })?;
    let lot_bytes = lot_count
        .checked_mul(size_of::<Slot>())
        .context("parking lot bytes overflow")?;
    ensure!(
        scratch_bytes + lot_bytes + size_of::<Prepared>() <= available,
        "parking prepaid lot output"
    );
    let mut slots = Vec::new();
    slots.try_reserve_exact(lot_count)?;
    lot_slots(input, edges, &mut crossings, &mut work, &mut |slot| {
        ensure!(slots.len() < slots.capacity(), "parking exact lot capacity");
        slots.push(slot);
        Ok(())
    })?;
    let mut kerb_count = 0usize;
    kerb_slots(edges, &slots, &mut work, &mut |_, _, _| {
        kerb_count = kerb_count
            .checked_add(1)
            .context("parking kerb count overflow")?;
        Ok(())
    })?;
    let total = lot_count
        .checked_add(kerb_count)
        .context("parking offer count overflow")?;
    let output_bytes = total
        .checked_mul(size_of::<Slot>())
        .context("parking offer bytes overflow")?;
    let kerb_bytes = kerb_count
        .checked_mul(size_of::<Slot>())
        .context("parking kerb bytes overflow")?;
    ensure!(
        scratch_bytes
            + lot_bytes.max(kerb_bytes)
            + output_bytes
            + size_of::<Prepared>()
            + 2 * size_of::<Vec<Slot>>()
            <= available,
        "parking exact output/growth overlap"
    );
    slots.try_reserve_exact(kerb_count)?;
    // Keep the original lot prefix immutable while kerb offers are appended.
    let mut next = Vec::new();
    next.try_reserve_exact(kerb_count)?;
    ensure!(
        scratch_bytes
            + slots.capacity() * size_of::<Slot>()
            + next.capacity() * size_of::<Slot>()
            + size_of::<Prepared>()
            <= available,
        "parking actual output capacities"
    );
    kerb_slots(edges, &slots[..lot_count], &mut work, &mut |slot, _, _| {
        ensure!(next.len() < next.capacity(), "parking exact kerb capacity");
        next.push(slot);
        Ok(())
    })?;
    slots.extend(next);
    ensure!(slots.len() == total, "parking exact Source offer count");
    Ok(Prepared {
        slots,
        lot_count,
        work,
    })
}
