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
    current: &mut Vec<Cell>,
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
    let (n, covered) = terrain_repair(current, candidates, index, meter)?;
    Ok((count + n, area + covered))
}

// A tunnel can cut a terrain T junction on two different spokes. Each
// surviving edge has its own uncut anchor. Prove the complete parent
// triangles before using the common XZ boundary to split the footprint.
fn terrain_parent(parent: Face, cut: Face) -> bool {
    let [a, b, c] = parent.map(cast);
    side(a, b, c) * side(parent[0], parent[1], parent[2]) > 0.
        && side(a, b, c) * side(cut[0], cast(cut[1]), cast(cut[2])) > 0.
        && cut[0] == a
        && station(a, b, cut[1]).is_some_and(|t| t > 0.)
        && (station(a, c, cut[2]).is_some_and(|t| t > 0.)
            || station(b, c, cut[2]).is_some_and(|t| t > 0.))
}

fn terrain_pair(
    index: &GroundIndex<'_>,
    owner: usize,
    cuts: [Face; 2],
    meter: &mut Meter<'_>,
) -> Result<Option<Face>> {
    let Some(layers) = index.bore_layers(owner) else {
        return Ok(None);
    };
    let mut parents = [None; 2];
    for (li, layer) in layers.iter().enumerate() {
        meter.tick(3)?;
        if layer.level() != 0 || layer.kind() != crate::physics_source::Kind::Terrain {
            continue;
        }
        let o = layer.origin();
        for ids in layer.triangles() {
            meter.tick(24)?;
            let point = |i: usize| {
                let p = layer.positions()[ids[i] as usize];
                [o[0] + p[0], o[2] + p[2], -(o[1] + p[1])]
            };
            for i in 0..3 {
                let p = point(i);
                for (slot, cut) in parents.iter_mut().zip(cuts) {
                    if cast(p) != cut[0] {
                        continue;
                    }
                    for j in [1, 2] {
                        meter.tick(192)?;
                        let tri = [p, point((i + j) % 3), point((i + 3 - j) % 3)];
                        if terrain_parent(tri, cut) && slot.replace((li, tri)).is_some() {
                            return Ok(None);
                        }
                    }
                }
            }
        }
    }
    let [Some((li, a)), Some((lj, b))] = parents else {
        return Ok(None);
    };
    meter.tick(128)?;
    Ok((li == lj && terrain_boundary(a, b)).then_some(a))
}

fn terrain_boundary(a: Face, b: Face) -> bool {
    let [p, q, r] = a.map(super::flat);
    let [u, v, w] = b.map(super::flat);
    let (Some(t), Some(s)) = (super::line_station(p, q, u), super::line_station(p, q, v)) else {
        return false;
    };
    side(p, q, r) * side(p, q, w) < 0. && t.min(s).max(0.) < t.max(s).min(1.)
}

#[test]
fn cut_terrain_requires_unique_finite_opposite_support() {
    let a = [[0., 1., 0.], [8., 3., 8.], [0., 2., 8.]];
    let cut = [[0., 1., 0.], [4., 2., 4.], [4., 2.5, 8.]];
    assert!(terrain_parent(a, cut));
    let mut changed = cut;
    changed[1][1] += 0.01;
    assert!(!terrain_parent(a, changed));
    let mut b = [[6., 5., 6.], [2., 4., 2.], [8., 1., 0.]];
    assert!(terrain_boundary(a, b));
    b[0][2] += 0.00001;
    assert!(!terrain_boundary(a, b));
    assert!(!terrain_boundary(a, a));
    assert!(!terrain_boundary(
        a,
        [[8., 3., 8.], [9., 3., 9.], [8., 1., 0.]]
    ));
    let mut cell = Cell::empty(None);
    for p in [[2., 1., 0.], [3., 1., 0.], [3., 2., 0.]] {
        cell.push(p).unwrap();
    }
    assert!(outside_edge(&cell, a));
    // Beyond both finite endpoints, still on the outside of the line.
    cell.points[1] = [10., 9., 0.];
    assert!(!outside_edge(&cell, a));
}

fn outside_edge(c: &Cell, [a, b, d]: Face) -> bool {
    let k = if (a[0] - b[0]).abs() > (a[2] - b[2]).abs() {
        0
    } else {
        2
    };
    let sign = side(a, b, d);
    sign != 0.
        && c.points[..c.len].iter().all(|p| {
            let v = p[k / 2];
            v >= a[k].min(b[k]) && v <= a[k].max(b[k]) && side(a, b, [p[0], 0., p[1]]) * sign <= 0.
        })
}

// A tunnel clip can keep an entire triangle edge while moving the
// opposite corner. Recover that edge only if both endpoints survived
// exactly and the remaining XYZ point lies on one of the parent's legs.
fn surviving_edge(parent: Face, cut: Face) -> bool {
    let [a, b, c] = parent.map(cast);
    cut[0] == a
        && cut[1] == b
        && side(a, b, c) * side(parent[0], parent[1], parent[2]) > 0.
        && side(a, b, c) * side(a, b, cast(cut[2])) > 0.
        && (station(a, c, cut[2]).is_some() || station(b, c, cut[2]).is_some())
}

fn uncut_road_edge(
    index: &GroundIndex<'_>,
    owner: usize,
    cut: Face,
    meter: &mut Meter<'_>,
) -> Result<Option<Face>> {
    use crate::physics_source::{Kind, Provenance};
    let Some(layers) = index.bore_layers(owner) else {
        return Ok(None);
    };
    let mut found = None;
    for layer in layers {
        meter.tick(3)?;
        if layer.level() != 0
            || layer.kind() != Kind::Road
            || layer.provenance() != Provenance::RoadDrape
        {
            continue;
        }
        let o = layer.origin();
        for ids in layer.triangles() {
            meter.tick(24)?;
            let point = |i: usize| {
                let p = layer.positions()[ids[i] as usize];
                [o[0] + p[0], o[2] + p[2], -(o[1] + p[1])]
            };
            for i in 0..3 {
                let p = point(i);
                if cast(p) != cut[0] {
                    continue;
                }
                for j in [1, 2] {
                    meter.tick(192)?;
                    let tri = [p, point((i + j) % 3), point((i + 3 - j) % 3)];
                    if surviving_edge(tri, cut) && found.replace([tri[0], tri[1], cut[2]]).is_some()
                    {
                        return Ok(None);
                    }
                }
            }
        }
    }
    Ok(found)
}

// The road render pass can insert an existing station from the opposite
// chain after the f64 witness is sealed. A split child loses its triangle
// tag. Require both unchanged boundary endpoints, and authenticate the
// third corner on the OTHER parent leg in the same drape layer.
fn junction_child(parent: Face, neighbour: Face, draw: Face) -> bool {
    if cast(parent[0]) != draw[0]
        || cast(parent[1]) != draw[1]
        || cast(neighbour[0]) != draw[2]
        || side(parent[0], parent[1], parent[2]) * side(draw[0], draw[1], draw[2]) <= 0.
    {
        return false;
    }
    for i in [0, 1] {
        let start = parent[i];
        let end = parent[2];
        if cast(neighbour[1]) == draw[i]
            && station(start, end, neighbour[1]) == Some(0.)
            && station(start, end, neighbour[0]).is_some_and(|t| t > 0. && t < 1.)
            && side(start, end, neighbour[2]) * side(start, end, parent[1 - i]) < 0.
        {
            return true;
        }
    }
    false
}

fn junction_edge(
    index: &GroundIndex<'_>,
    owner: usize,
    draw: Face,
    meter: &mut Meter<'_>,
) -> Result<Option<Face>> {
    use crate::physics_source::{Kind, Provenance};
    let Some(layers) = index.bore_layers(owner) else {
        return Ok(None);
    };
    let mut found = None;
    for layer in layers {
        meter.tick(3)?;
        if layer.level() != 0
            || layer.kind() != Kind::Road
            || layer.provenance() != Provenance::RoadDrape
        {
            continue;
        }
        let o = layer.origin();
        let mut parent = None;
        let mut neighbours = [None; 2];
        for ids in layer.triangles() {
            meter.tick(36)?;
            let raw = ids.map(|id| {
                let p = layer.positions()[id as usize];
                [o[0] + p[0], o[2] + p[2], -(o[1] + p[1])]
            });
            let pts = raw.map(cast);
            for i in 0..3 {
                if pts[i] != draw[0] && pts[i] != draw[2] {
                    continue;
                }
                meter.tick(32)?;
                for j in [1, 2] {
                    let k = (i + j) % 3;
                    let face = [raw[i], raw[k], raw[(i + 3 - j) % 3]];
                    if pts[i] == draw[0] && pts[k] == draw[1] {
                        if side(pts[i], pts[k], cast(face[2])) * side(draw[0], draw[1], draw[2])
                            > 0.
                            && parent.replace(face).is_some()
                        {
                            return Ok(None);
                        }
                    } else if pts[i] == draw[2]
                        && draw[..2].contains(&pts[k])
                        && side(pts[i], pts[k], cast(face[2]))
                            * side(
                                pts[i],
                                pts[k],
                                if pts[k] == draw[0] { draw[1] } else { draw[0] },
                            )
                            < 0.
                        && neighbours[usize::from(pts[k] == draw[1])]
                            .replace(face)
                            .is_some()
                    {
                        return Ok(None);
                    }
                }
            }
        }
        let Some(a) = parent else { continue };
        for b in neighbours.into_iter().flatten() {
            meter.tick(180)?;
            if junction_child(a, b, draw) && found.replace([a[0], a[1], b[0]]).is_some() {
                return Ok(None);
            }
        }
    }
    Ok(found)
}

#[test]
fn divadlo_split_preserves_only_the_untouched_road_edge() {
    let a = [-3310.8922022860957, 18.292734230906174, -2067.6695471090125];
    let b = [-3310.87, 18.257142762145467, -2069.64];
    let c = [-3312.08198009077, 18.29367907986868, -2067.3770721382134];
    let m = [-3312.078653625139, 18.293676438192573, -2067.3778898605938];
    let d = [-3312.081667393972, 18.293765961782693, -2067.372336185951];
    let parent = [a, b, c];
    let neighbour = [m, a, d];
    let draw = [a, b, m].map(cast);
    assert!(junction_child(parent, neighbour, draw));
    assert!(junction_child([b, a, c], neighbour, [b, a, m].map(cast)));
    for k in 0..3 {
        let mut wrong = neighbour;
        wrong[0][k] += 1e-8;
        assert_eq!(cast(wrong[0]), draw[2]);
        assert!(!junction_child(parent, wrong, draw));
        let mut displaced = draw;
        displaced[0][k] = f64::from((draw[0][k] as f32).next_up());
        assert!(!junction_child(parent, neighbour, displaced));
    }
    assert!(!junction_child(parent, [m, a, b], draw));
    assert!(!junction_child(parent, [m, c, d], draw));
    assert!(!junction_child(parent, [c, a, d], parent.map(cast)));
}

// The exact RoadDrape/terrain step may span several shorter terrain
// edges. Keep the original drawn planes, splitting each fragment at
// the common pre-cast XZ edge inside the existing union transaction.
pub(super) fn join(
    current: &mut Vec<Cell>,
    pending: &mut Vec<Cell>,
    candidates: &[GroundTriangle],
    index: &GroundIndex<'_>,
    edges: &mut super::Cache,
    meter: &mut Meter<'_>,
) -> Result<()> {
    use super::{flat, near_pending};
    let mut mask = None;
    for (i, t) in candidates.iter().enumerate() {
        meter.tick(1)?;
        let split = !t.has_source();
        if !split && !t.has_bore_source() {
            continue;
        }
        let owner = (t.source_code >> 28) as usize;
        'edge: for e in 0..3 {
            let cut = if split {
                let mut near = false;
                for c in pending.iter() {
                    meter.tick(2 * c.len as u64 + 2)?;
                    let centre = [0, 1].map(|k| {
                        c.points[..c.len].iter().map(|p| p[k]).sum::<f64>() / c.len as f64
                    });
                    if edges.near(centre, t, i, e, meter)? {
                        near = true;
                        break;
                    }
                }
                if !near {
                    continue;
                }
                t.points
            } else {
                if !near_pending(pending, candidates, i, e, &mut mask, edges, meter)? {
                    continue;
                }
                meter.tick(96)?;
                let Some(cut) = index.bore_source(t)? else {
                    continue;
                };
                cut
            };
            let rotate = |p: Face| [p[e], p[(e + 1) % 3], p[(e + 2) % 3]];
            let draw = rotate(t.points);
            let cut = rotate(cut);
            if cut[..2] != draw[..2] {
                continue;
            }
            let mut proof = None;
            for (j, u) in candidates.iter().enumerate() {
                meter.tick(4)?;
                // An unchanged edge of a junction child can face either
                // terrain or another draped road. Only the terrain step may
                // use the projected XZ proof. Road pairs must agree in XYZ.
                let road_pair = split && index.source_partition(u).is_some_and(|(o, _, kind)| {
                    o == owner && kind == crate::physics_source::Kind::Road
                });
                if !road_pair && !index.cut_terrain(u, owner) {
                    continue;
                }
                for f in 0..3 {
                    if !near_pending(pending, candidates, j, f, &mut mask, edges, meter)? {
                        continue;
                    }
                    let Some(b) = edges.source(u, j, &|x| index.source(x), meter)? else {
                        continue;
                    };
                    if proof.is_none() {
                        proof = if split {
                            junction_edge(index, owner, cut, meter)?
                        } else {
                            uncut_road_edge(index, owner, cut, meter)?
                        };
                    }
                    let Some(a) = proof else { continue 'edge };
                    meter.tick(160)?;
                    let mut road = *t;
                    road.points = draw;
                    let wedges = if road_pair {
                        // A millimetre child can border a multi-metre drape.
                        // Test its endpoints on the longer original segment
                        // instead of extrapolating the short line hundreds of
                        // times beyond its own f64 rounding interval.
                        let span = |p: Face, e: usize| {
                            let q = p[(e + 1) % 3];
                            (p[e][0] - q[0]).abs().max((p[e][2] - q[2]).abs())
                        };
                        meter.tick(12)?;
                        if span(b, f) > span(a, 0) {
                            super::bands_overlapping(u, f, b, &road, 0, a)
                        } else {
                            super::bands_overlapping(&road, 0, a, u, f, b)
                        }
                    } else {
                        road.points = draw.map(flat);
                        let mut terrain = *u;
                        terrain.points = u.points.map(flat);
                        super::bands_overlapping(&road, 0, a.map(flat), &terrain, f, b.map(flat))
                    };
                    let Some(wedges) = wedges
                    else {
                        continue;
                    };
                    for w in wedges.iter().filter(|w| w.len >= 3) {
                        let start = current.len();
                        if super::subtract::<true>(pending, current, w, i, meter)? {
                            mask = None;
                            for k in start..current.len() {
                                super::partition(current, k, i, j, a, 0, meter)?;
                            }
                            if pending.len() + current.len() - 1 > super::super::MAX_CELLS {
                                return Err(super::super::capacity_limit("cut step union"));
                            }
                            if pending.is_empty() {
                                return Ok(());
                            }
                        }
                    }
                }
            }
        }
    }
    Ok(())
}

#[test]
fn cut_step_needs_two_original_endpoints_and_the_real_third_leg() {
    let a = [[0., 1., 0.], [8., 3., 8.], [0., 2., 8.]];
    let mut cut = [a[0], a[1], [4., 2.5, 8.]];
    assert!(surviving_edge(a, cut));
    cut[2][1] += 0.01;
    assert!(!surviving_edge(a, cut));
    cut[2] = [0., 1.5, 4.];
    assert!(surviving_edge(a, cut));
    cut[0][0] = f64::EPSILON;
    assert!(!surviving_edge(a, cut));
    cut[0] = a[0];
    cut[2] = [0., 2.5, 12.];
    assert!(!surviving_edge(a, cut));
}

fn terrain_repair(
    cells: &mut Vec<Cell>,
    candidates: &[GroundTriangle],
    index: &GroundIndex<'_>,
    meter: &mut Meter<'_>,
) -> Result<(usize, f64)> {
    let mut result = (0, 0.);
    'cell: for ci in 0..cells.len() {
        meter.tick(1)?;
        let c = cells[ci];
        if c.winner.is_some() || c.len < 3 || c.area().abs() <= AREA_EPS {
            continue;
        }
        let centre =
            [0, 1].map(|i| c.points[..c.len].iter().map(|p| p[i]).sum::<f64>() / c.len as f64);
        for (i, t) in candidates.iter().enumerate() {
            meter.tick(1)?;
            if !t.has_bore_source() {
                continue;
            }
            for e in 0..3 {
                meter.tick(32 + c.len as u64 * 8)?;
                let edge = |f: Face, n: usize| [f[n], f[(n + 1) % 3], f[(n + 2) % 3]];
                let a = edge(t.points, e);
                if !super::edge(t, e).near(centre) || !outside_edge(&c, a) {
                    continue;
                }
                for (j, u) in candidates.iter().enumerate().skip(i + 1) {
                    meter.tick(2)?;
                    if t.source_code != u.source_code {
                        continue;
                    }
                    for f in 0..3 {
                        meter.tick(32 + c.len as u64 * 8)?;
                        let b = edge(u.points, f);
                        if !super::edge(u, f).near(centre) || !outside_edge(&c, b) {
                            continue;
                        }
                        meter.tick(160)?;
                        let (Some(x), Some(y)) = (index.bore_source(t)?, index.bore_source(u)?)
                        else {
                            continue;
                        };
                        let orient = |face: Face, n, draw: Face| {
                            let [a, b, d] = edge(face, n);
                            if a == draw[0] {
                                Some([a, b, d])
                            } else if b == draw[1] {
                                Some([b, a, d])
                            } else {
                                None
                            }
                        };
                        let (Some(l), Some(r)) = (orient(x, e, a), orient(y, f, b)) else {
                            continue;
                        };
                        if let Some(parent) =
                            terrain_pair(index, (t.source_code >> 28) as usize, [l, r], meter)?
                        {
                            super::partition(cells, ci, i, j, parent, 0, meter)?;
                            result.0 += 1;
                            result.1 += c.area().abs();
                            continue 'cell;
                        }
                    }
                }
            }
        }
    }
    Ok(result)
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

// A cut may keep two recorded RoadDrape corners and subdivide one of
// the two other edges. Prove a single station can generate all three
// uploaded coordinates. The rounding intervals only locate a witness,
// never enlarge the footprint. Return the innermost matching station.
fn cut_station(a: Point, b: Point, p: Point) -> Option<f64> {
    let (mut lo,mut hi)=(0_f64,1_f64);
    for k in 0..3 {
        let v=p[k] as f32;
        let delta=b[k]-a[k];
        if delta==0. {
            if a[k] as f32!=v {return None;}
            continue;
        }
        let edge=|q:f32| ((f64::from(q)+p[k])*0.5-a[k])/delta;
        let l=edge(v.next_down());
        let h=edge(v.next_up());
        lo=lo.max(l.min(h));
        hi=hi.min(l.max(h));
    }
    let at=|t:f64|cast(std::array::from_fn(|k|(b[k]-a[k]).mul_add(t,a[k])));
    (lo>0. && hi>lo && at((lo+hi)*0.5)==p).then_some(lo)
}

pub(in super::super) fn retained_edge(
    index:&GroundIndex<'_>, t:&GroundTriangle, meter:&mut Meter<'_>,
)->Result<Option<Face>> {
    use crate::physics_source::{Kind,Provenance};
    if t.has_source(){return Ok(None);}
    let Some(layers)=index.bore_layers((t.source_code>>28) as usize) else{return Ok(None);};
    let mut found=None;
    for layer in layers {
        meter.tick(3)?;
        if layer.level()!=0 || layer.kind()!=Kind::Road || layer.provenance()!=Provenance::RoadDrape {continue;}
        let o=layer.origin();
        for ids in layer.triangles() {
            meter.tick(36)?;
            let raw=ids.map(|j|{
                let p=layer.positions()[j as usize];
                [p[0]+o[0],p[2]+o[2],-(p[1]+o[1])]
            });
            let uploaded=raw.map(cast);
            for i in 0..3 {
                let Some(j)=t.points.iter().position(|&p|p==uploaded[i]) else{continue;};
                meter.tick(6)?;
                for d in [1,2] {
                    let k=(i+d)%3;
                    let Some(l)=t.points.iter().position(|&p|p==uploaded[k]) else{continue;};
                    if j==l {continue;}
                    meter.tick(96)?;
                    let (a,b,c)=(raw[i],raw[k],raw[3-i-k]);
                    let p=t.points[3-j-l];
                    if side(a,b,c)*side(uploaded[i],uploaded[k],p)<=0. {continue;}
                    let Some(u)=cut_station(a,c,p) else{continue;};
                    let inside=std::array::from_fn(|axis|(c[axis]-a[axis]).mul_add(u,a[axis]));
                    if found.replace([a,b,inside]).is_some(){return Ok(None);}
                }
            }
        }
    }
    Ok(found)
}

#[test]
fn cut_station_requires_the_same_interpolation_in_xyz() {
    let a=[-4219.842537914829,14.618700567099133,-931.6452043368927];
    let b=[-4221.234729349041,14.60938861227917,-933.5777279712348];
    let mut p=[-4219.91943359375,14.618185997009277,-931.7520751953125];
    assert!(cut_station(a,b,p).is_some());
    p[1]+=0.01;
    assert!(cut_station(a,b,p).is_none());
}
