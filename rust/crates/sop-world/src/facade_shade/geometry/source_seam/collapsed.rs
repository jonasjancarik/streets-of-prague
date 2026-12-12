//! A terrain or road fan can lose one face to an exact final XZ collapse. Its original
//! outer edge can still certify a cast band. Never emit the collapsed plane.
use super::super::GroundIndex;
use super::{
    Cell, GroundTriangle, Meter, Result, bands, cast_matches, edge, keep_fragment, side, subtract,
};

type Face = [[f64; 3]; 3];

fn witness([p, r, s]: Face, neighbour: Face) -> Option<Face> {
    // Both endpoints must agree in all XYZ within the same independent
    // clipping arithmetic as station(), with bit-identical final vertices.
    let same = |a: [f64; 3], b: [f64; 3]| {
        (0..3).all(|k| {
            (a[k] as f32).to_bits() == (b[k] as f32).to_bits()
                && (a[k] - b[k]).abs() <= super::round_bound(a[k], b[k], 0.)
        })
    };
    let p = neighbour.into_iter().find(|&v| same(v, p))?;
    let r = neighbour.into_iter().find(|&v| same(v, r))?;
    let q = neighbour.into_iter().find(|&v| v != p && v != r)?;
    if ![0, 2]
        .into_iter()
        .all(|k| (q[k] as f32).to_bits() == (r[k] as f32).to_bits())
        || side(p, r, q) * side(p, r, s) >= 0.
        || side(p, q, r) * side(p, q, s) <= 0.
    {
        return None;
    }
    Some([p, q, r])
}

fn cover(
    cells: &mut Vec<Cell>,
    pending: &mut Vec<Cell>,
    at: usize,
    ci: usize,
    wedges: &[Cell; 2],
    meter: &mut Meter<'_>,
) -> Result<Option<(usize, f64)>> {
    let c = cells[at];
    let checkpoint = cells.len();
    pending.clear();
    keep_fragment(pending, c, meter)?;
    for w in wedges.iter().filter(|w| w.len >= 3) {
        subtract::<true>(pending, cells, w, ci, meter)?;
    }
    // A station cut may leave an end fragment. Retain
    // every such piece for the normal area audit and
    // require zero final raster footprint independently.
    let mut collapsed = true;
    for part in pending.iter() {
        meter.tick(4 * part.len as u64)?;
        let xy = |i: usize| [0, 1].map(|k| f64::from(part.points[i][k] as f32));
        collapsed &=
            (1..part.len - 1).all(|i| super::super::super::area(&[xy(0), xy(i), xy(i + 1)]) == 0.);
    }
    if collapsed && cells.len() > checkpoint {
        meter.tick((cells.len() - at) as u64)?;
        let count = cells.len() - checkpoint;
        let area = cells[checkpoint..]
            .iter()
            .map(|p| p.area().abs())
            .sum::<f64>();
        cells.remove(at);
        for rest in pending.drain(..) {
            keep_fragment(cells, rest, meter)?;
        }
        return Ok(Some((count, area)));
    }
    meter.tick((cells.len() - checkpoint) as u64)?;
    cells.truncate(checkpoint);
    pending.clear();
    Ok(None)
}

pub(in super::super) fn repair(
    cells: &mut Vec<Cell>,
    pending: &mut Vec<Cell>,
    candidates: &[GroundTriangle],
    index: &GroundIndex<'_>,
    meter: &mut Meter<'_>,
) -> Result<(usize, f64)> {
    let mut count = 0;
    let mut area = 0.;
    for at in (0..cells.len()).rev() {
        meter.tick(1)?;
        let c = cells[at];
        if c.winner.is_some() {
            continue;
        }
        meter.tick(2 * c.len as u64)?;
        let centre =
            [0, 1].map(|k| c.points[..c.len].iter().map(|p| p[k]).sum::<f64>() / c.len as f64);
        'owned: for fan in candidates {
            meter.tick(4)?;
            let Some((owner, _, _)) = index.source_partition(fan) else {
                continue;
            };
            for fe in 0..3 {
                meter.tick(16)?;
                if !edge(fan, fe).near(centre) {
                    continue;
                }
                meter.tick(64)?;
                let Some(b) = index.source(fan)? else {
                    continue;
                };
                if !cast_matches(fan, b) {
                    continue;
                }
                for next in [false, true] {
                    meter.tick(32)?;
                    let Some(raw) = index.partition_neighbour(fan, next)? else {
                        continue;
                    };
                    for (i, j) in [(fe, (fe + 1) % 3), ((fe + 1) % 3, fe)] {
                        meter.tick(96)?;
                        let Some(face) = witness([b[i], b[j], b[(fe + 2) % 3]], raw) else {
                            continue;
                        };
                        // Only the witness participates in the station and rounding
                        // proof. Its PQ footprint is exactly the live PR footprint.
                        let cast = GroundTriangle {
                            points: face.map(|p| p.map(|v| f64::from(v as f32))),
                            ..*fan
                        };
                        if side(cast.points[0], cast.points[1], fan.points[(fe + 2) % 3])
                            * side(face[0], face[1], face[2])
                            <= 0.
                        {
                            continue;
                        }
                        for (ci, other) in candidates.iter().enumerate() {
                            meter.tick(4)?;
                            if other.order == fan.order
                                || index
                                    .refined_curb_partition(other)
                                    .is_none_or(|p| p.0 != owner)
                            {
                                continue;
                            }
                            for ce in 0..3 {
                                meter.tick(16)?;
                                if !edge(other, ce).near(centre) {
                                    continue;
                                }
                                meter.tick(64)?;
                                let Some(a) = index.source(other)? else {
                                    continue;
                                };
                                meter.tick(64)?;
                                // Either fan can carry the longer edge. The live
                                // counterpart supplies the real plane in both cases.
                                let wedges = match bands(other, ce, a, &cast, 0, face) {
                                    Some(w) => w,
                                    None => {
                                        meter.tick(64)?;
                                        let Some(w) = bands(&cast, 0, face, other, ce, a) else {
                                            continue;
                                        };
                                        w
                                    }
                                };
                                if let Some((n, covered)) =
                                    cover(cells, pending, at, ci, &wedges, meter)?
                                {
                                    count += n;
                                    area += covered;
                                    break 'owned;
                                }
                            }
                        }
                    }
                }
            }
        }
    }
    Ok((count, area))
}

#[cfg(test)]
#[test]
fn road_fan_52_67_requires_exact_shared_xyz_and_collapsed_footprint() {
    let p = [-4277.186014436572, 60.20829277601938, -3867.362905391127];
    let q = [-4277.153721376231, 60.1381668878982, -3868.0907412895717];
    let r = [-4277.153901565117, 60.138177614515506, -3868.090701712304];
    let s = [-4277.1870482159275, 60.20915836862798, -3867.3541814796527];
    assert_eq!(witness([p, r, s], [p, q, r]), Some([p, q, r]));
    let mut moved = r;
    moved[1] += 1e-9;
    assert!(witness([p, r, s], [p, q, moved]).is_none());
    let mut open = q;
    open[0] += 0.001;
    assert!(witness([p, r, s], [p, open, r]).is_none());
    assert!(witness([p, r, q], [p, q, r]).is_none());
}
