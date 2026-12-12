//! A tunnel cut interpolates already cast road vertices. Two adjacent rays
//! can separate on the first cast and again on the final upload. Require
//! both complete cut triangles to trace to a unique native render parent.
use super::super::{AREA_EPS, GroundIndex};
use super::{Cell, GroundTriangle, Meter, Result, contains, side, station};

type Point = [f64; 3];
type Face = [Point; 3];

fn cast(p: Point) -> Point {
    p.map(|x| f64::from(x as f32))
}

// Ordered as common anchor, boundary endpoint, opposite corner.
fn matches_cut(parent: Face, cut: Face) -> bool {
    let [a, b, c] = parent.map(cast);
    cut[0] == a
        && station(a, b, cut[1]).is_some_and(|t| t > 0.)
        && station(a, c, cut[2]).is_some_and(|t| t > 0.)
}

fn joined([a, b, c]: Face, [d, e, f]: Face) -> bool {
    a == d
        && side(a, b, c) * side(a, b, f) < 0.
        && (station(a, b, e).is_some_and(|t| t > 0.) || station(a, e, b).is_some_and(|t| t > 0.))
}

fn prove(
    index: &GroundIndex<'_>,
    owner: usize,
    cuts: [Face; 2],
    meter: &mut Meter<'_>,
) -> Result<bool> {
    let Some(layers) = index.bore_layers(owner) else {
        return Ok(false);
    };
    let mut parents = [None; 2];
    for layer in layers {
        meter.tick(3)?;
        if layer.level() != 0 || layer.kind() != crate::physics_source::Kind::Road {
            continue;
        }
        let o = layer.origin();
        for ids in layer.triangles() {
            meter.tick(13)?;
            let point = |i: usize| {
                let p = layer.positions()[ids[i] as usize];
                [o[0] + p[0], o[2] + p[2], -(o[1] + p[1])]
            };
            for i in 0..3 {
                if cast(point(i)) != cuts[0][0] {
                    continue;
                }
                meter.tick(500)?;
                for j in [1, 2] {
                    let tri = [point(i), point((i + j) % 3), point((i + 3 - j) % 3)];
                    for (slot, cut) in parents.iter_mut().zip(cuts) {
                        if matches_cut(tri, cut) && slot.replace(tri).is_some() {
                            return Ok(false);
                        }
                    }
                }
            }
        }
    }
    Ok(matches!(parents,[Some(a),Some(b)] if joined(a,b)))
}

pub(in crate::facade_shade::geometry) fn repair(
    current: &mut [Cell],
    candidates: &[GroundTriangle],
    index: &GroundIndex<'_>,
    last_cut: &mut Option<[u32; 6]>,
    meter: &mut Meter<'_>,
) -> Result<(usize, f64)> {
    let mut count = 0;
    let mut area = 0.;
    for cell in current.iter_mut().filter(|c| c.winner.is_none()) {
        meter.tick(cell.len as u64 * 2 + 2)?;
        let centre = [0, 1]
            .map(|i| cell.points[..cell.len].iter().map(|p| p[i]).sum::<f64>() / cell.len as f64);
        'pair: for (i, a) in candidates.iter().enumerate() {
            meter.tick(1)?;
            if !a.has_bore_source() {
                continue;
            }
            for b in &candidates[i + 1..] {
                meter.tick(12)?;
                if b.source_code != a.source_code {
                    continue;
                }
                for ai in 0..3 {
                    for bi in 0..3 {
                        let anchor = a.points[ai];
                        if anchor != b.points[bi] {
                            continue;
                        }
                        meter.tick(160)?;
                        let (Some(left), Some(right)) =
                            (index.bore_source(a)?, index.bore_source(b)?)
                        else {
                            continue;
                        };
                        if left[ai] != anchor || right[bi] != anchor {
                            continue;
                        }
                        for j in [1, 2] {
                            for k in [1, 2] {
                                if certified(
                                    index,
                                    [a, b],
                                    [ai, bi],
                                    [left, right],
                                    [j, k],
                                    cell,
                                    centre,
                                    last_cut,
                                    meter,
                                )? {
                                    cell.winner = Some(i);
                                    count += 1;
                                    area += cell.area().abs();
                                    break 'pair;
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

#[allow(clippy::too_many_arguments)]
fn certified(
    index: &GroundIndex<'_>,
    [a, b]: [&GroundTriangle; 2],
    [ai, bi]: [usize; 2],
    [left, right]: [Face; 2],
    [j, k]: [usize; 2],
    cell: &Cell,
    centre: [f64; 2],
    last_cut: &mut Option<[u32; 6]>,
    meter: &mut Meter<'_>,
) -> Result<bool> {
    let anchor = a.points[ai];
    meter.tick(100 + cell.len as u64 * 24)?;
    let l = (ai + j) % 3;
    let r = (bi + k) % 3;
    let lo = (ai + 3 - j) % 3;
    let ro = (bi + 3 - k) % 3;
    // Reject unrelated sectors before the finite wedge and parent scan.
    if !super::edge(a, if j == 1 { ai } else { l }).near(centre)
        || !super::edge(b, if k == 1 { bi } else { r }).near(centre)
    {
        return Ok(false);
    }
    let x = a.points[l];
    let y = b.points[r];
    if side(anchor, x, a.points[lo]) * side(anchor, x, y) >= 0.
        || side(anchor, y, b.points[ro]) * side(anchor, y, x) >= 0.
    {
        return Ok(false);
    }
    // Only the finite triangle between the actual two
    // cast edges. Never extend either edge past its cut.
    let mut wedge = Cell::empty(None);
    for p in [anchor, x, y] {
        wedge.push([p[0], p[2], 0.])?;
    }
    if wedge.len != 3 || wedge.area().abs() <= AREA_EPS || !contains(&wedge, cell) {
        return Ok(false);
    }
    let cuts = [[anchor, left[l], left[lo]], [anchor, right[r], right[ro]]];

    let key = [a.order, b.order, ai as u32, bi as u32, l as u32, r as u32];
    if *last_cut != Some(key) {
        if !prove(index, (a.source_code >> 28) as usize, cuts, meter)? {
            return Ok(false);
        }
        *last_cut = Some(key);
    }
    Ok(true)
}

#[cfg(test)]
#[test]
fn raw_road_and_cut_edges_both_require_xyz_agreement() {
    let a = [0., 1., 0.];
    let b = [8., 5., 8.];
    let c = [0., 2., 8.];
    let d = [4., 3., 4.];
    let e = [8., 2., 0.];
    let road = [a, b, c];
    assert!(joined(road, [a, d, e]));
    assert!(!joined(road, [a, d, c]));
    assert!(!joined(road, [a, [-4., -1., -4.], e]));
    let mut cut = [a, d, [0., 1.5, 4.]];
    assert!(matches_cut(road, cut));
    for axis in 0..3 {
        let mut shifted = d;
        shifted[axis] += 1e-10;
        assert_eq!(cast(shifted), cast(d));
        assert!(!joined(road, [a, shifted, e]));
        cut[1] = shifted;
        assert!(!matches_cut(road, cut));
    }
    cut[1] = d;
    cut[2] = [0., 3., 16.];
    assert!(!matches_cut(road, cut));
}
