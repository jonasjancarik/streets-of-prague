//! Source parking.ts pavementSlots. It constructs the WHOLE offer array before
//! any occupancy or Car constructor draw; do not interleave those phases.
use super::offers::{self, Slot};
use anyhow::{Result, ensure};
use sop_core::network::DriveEdge;
use std::{mem::size_of, sync::Arc};
#[derive(Clone, Copy, Debug)]
pub struct Pavement {
    pub slot: Slot,
    pub corner: bool,
    pub only: bool,
    /// Index into the same authenticated own-tile DriveEdge cohort.
    pub edge: usize,
    pub station: f64,
}
fn eligible(e: &DriveEdge) -> bool {
    let r = e.raw();
    !r.bridge
        && !r.tunnel
        && matches!(
            r.hw.as_str(),
            "residential" | "unclassified" | "tertiary" | "secondary" | "service"
        )
        && e.path().length() >= 16.
}
fn samples(e: &DriveEdge, side: usize) -> Option<(f64, bool, usize)> {
    let raw = e.raw();
    let kerb = raw.kerb.and_then(|v| v[side])?;
    let sign = if side == 0 { 1. } else { -1. };
    let only = raw.hw=="residential" && raw.park.is_none_or(|p| p[side].is_none())
        && (sign * (kerb - 1.05) - e.lane_offset()).abs() < 2.3;
    let mut count = 2usize;
    let mut s = 16.;
    let step = if only { 6. } else { 12. };
    let length = offers::line_length(&raw.pts);
    while s < length - 16. {
        count += 1;
        s += step;
    }
    Some((kerb, only, count))
}
fn sample(random: &mut dyn FnMut() -> f64) -> Result<f64> {
    let value = random();
    ensure!(
        value.is_finite() && (0. ..1.).contains(&value),
        "parking pavement random sample"
    );
    Ok(value)
}
pub fn count(edges: &[Arc<DriveEdge>]) -> Result<usize> {
    let mut count = 0usize;
    for e in edges.iter().filter(|e| eligible(e)) {
        for side in 0..if e.raw().oneway { 2 } else { 1 } {
            if let Some((_, _, n)) = samples(e, side) {
                count = count
                    .checked_add(n)
                    .ok_or_else(|| anyhow::anyhow!("parking pavement count overflow"))?;
            }
        }
    }
    Ok(count)
}
pub fn prepare(
    edges: &[Arc<DriveEdge>],
    random: &mut dyn FnMut() -> f64,
    available: usize,
) -> Result<Vec<Pavement>> {
    let (mut count, mut largest, mut work) = (0usize, 0usize, 0usize);
    for e in edges.iter().filter(|e| eligible(e)) {
        for side in 0..if e.raw().oneway { 2 } else { 1 } {
            if let Some((_, _, n)) = samples(e, side) {
                count = count
                    .checked_add(n)
                    .ok_or_else(|| anyhow::anyhow!("parking pavement count overflow"))?;
                largest = largest.max(n);
                work = work
                    .checked_add(
                        n.checked_mul(e.raw().pts.len())
                            .ok_or_else(|| anyhow::anyhow!("parking pavement work overflow"))?,
                    )
                    .ok_or_else(|| anyhow::anyhow!("parking pavement work overflow"))?;
            }
        }
    }
    ensure!(
        work <= crate::tile_grid::MAX_WORK,
        "parking pavement actual work bound"
    );
    let bytes = count
        .checked_mul(size_of::<Pavement>())
        .and_then(|n| n.checked_add(largest * size_of::<f64>()))
        .ok_or_else(|| anyhow::anyhow!("parking pavement bytes overflow"))?;
    ensure!(
        bytes + size_of::<Vec<Pavement>>() + size_of::<Vec<f64>>() <= available,
        "parking prepaid pavement offers"
    );
    let mut out = Vec::new();
    out.try_reserve_exact(count)?;
    let mut along = Vec::new();
    along.try_reserve_exact(largest)?;
    ensure!(
        out.capacity() * size_of::<Pavement>()
            + along.capacity() * size_of::<f64>()
            + 2 * size_of::<Vec<f64>>()
            <= available,
        "parking actual pavement capacities"
    );
    for (index, e) in edges.iter().enumerate() {
        if !eligible(e) {
            continue;
        }
        for side in 0..if e.raw().oneway { 2 } else { 1 } {
            let Some((kerb, only, n)) = samples(e, side) else {
                continue;
            };
            let sign = if side == 0 { 1. } else { -1. };
            let length = offers::line_length(&e.raw().pts);
            along.clear();
            along.push(4. + sample(random)? * 2.);
            along.push(length - 6. - sample(random)? * 2.);
            let mut s = 16.;
            while s < length - 16. {
                along.push(s + (sample(random)? - 0.5) * if only { 1. } else { 4. });
                s += if only { 6. } else { 12. };
            }
            ensure!(along.len() == n, "parking exact pavement station count");
            for (i, &station) in along.iter().enumerate() {
                let up = if sample(random)? < 0.5 { 0.15 } else { 1.15 };
                let [x, y, heading] = offers::line_at(&e.raw().pts, station);
                let offset = kerb + if only { 1.45 } else { up };
                let point = [
                    x + heading.sin() * offset * sign,
                    y - heading.cos() * offset * sign,
                ];
                let skew = (if i < 2 {
                    0.05 + sample(random)? * 0.2
                } else {
                    (sample(random)? - 0.5) * 0.1
                }) * sign;
                out.push(Pavement {
                    slot: Slot {
                        point,
                        heading: heading - skew,
                        lot: false,
                        bay: false,
                        angled: false,
                        with_traffic: false,
                        perpendicular: false,
                        forward: true,
                    },
                    corner: i < 2,
                    only,
                    edge: index,
                    station,
                });
            }
        }
    }
    ensure!(out.len() == count, "parking exact pavement offer count");
    Ok(out)
}

// A narrow one-way lane alongside a tram island also gets tagged residential.
// There is no reason to infer a row on the footway just because the lane is
// narrow. Measure from its centre line, before the guessed parking offset.
pub(super) fn alongside_tram(rails: &[super::Rail], [x, y, heading]: [f64; 3]) -> bool {
    let (sin, cos) = heading.sin_cos();
    rails.iter().filter(|r| r.kind.as_deref() == Some("tram")).any(|r| {
        r.pts.windows(2).any(|p| {
            let dx = p[1][0] - p[0][0];
            let dy = p[1][1] - p[0][1];
            let length_sq = dx * dx + dy * dy;
            let along = dx * cos + dy * sin;
            // Within about 20 degrees in either direction and no farther
            // than a traffic lane plus a narrow boarding island.
            length_sq > 1e-6
                && along * along >= 0.94 * 0.94 * length_sq
                && offers::segment_distance([x, y], p[0], p[1]) < 4.75
        })
    })
}

#[cfg(test)]
mod tests {
    use super::{alongside_tram, offers};
    use crate::parking_inputs::Rail;

    #[test]
    fn melnicka_side_lane_follows_the_tracks() {
        let mut track = Rail {
            kind: Some("tram".into()),
            pts: vec![[-4355.03, 2241.63], [-4364.32, 2322.43]],
        };
        let lane = [[-4353.22, 2264.78], [-4359.11, 2317.74], [-4359.86, 2325.21]];
        for station in [5., 16., 22., 28., 34., 40., 54.] {
            let point = offers::line_at(&lane, station);
            assert!(alongside_tram(std::slice::from_ref(&track), point));
            track.pts.reverse();
        }
    }

    #[test]
    fn crossing_distant_and_non_tram_rails_leave_the_lane_alone() {
        let rail = |kind: &str, a, b| Rail {
            kind: Some(kind.into()),
            pts: vec![a, b],
        };
        let tracks = [
            rail("tram", [0., -5.], [0., 5.]),
            rail("tram", [-6., 5.], [6., 5.]),
            rail("tram", [8., 0.], [20., 0.]),
            rail("tram", [0., 0.], [0., 0.]),
            rail("rail", [-2., 1.], [2., 1.]),
        ];
        assert!(!alongside_tram(&tracks, [0., 0., 0.]));
    }
}
