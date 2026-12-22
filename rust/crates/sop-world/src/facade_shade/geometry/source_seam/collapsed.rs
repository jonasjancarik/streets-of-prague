//! A terrain, road or kerb fan can lose one face to an exact final XZ collapse. Its original
//! outer edge can still certify a cast band. Never emit the collapsed plane.
use super::super::GroundIndex;
use super::{
    Cell, GroundTriangle, Meter, Result, bands, cast_matches, edge, keep_fragment, side, subtract,
};

type Face = [[f64; 3]; 3];
// A collapsed RoadDrape triangle may sit between two live fan faces in
// the same producer. Require both exact XYZ spokes, the common apex and
// the actual intervening triangle. A shared rounded endpoint alone proves
// nothing. The collapsed triangle supplies stations, never a render plane.
pub(super) fn road_join(
    cells: &mut Vec<Cell>,
    pending: &mut Vec<Cell>,
    candidates: &[GroundTriangle],
    index: &GroundIndex<'_>,
    meter: &mut Meter<'_>,
) -> Result<()> {
    use crate::physics_source::Kind;
    for (i, t) in candidates.iter().enumerate() {
        meter.tick(4)?;
        let Some((owner, layer)) = index.road_drape(t) else {
            continue;
        };
        for u in &candidates[i + 1..] {
            meter.tick(4)?;
            if index.road_drape(u) != Some((owner, layer)) {
                continue;
            }
            for (ti, p) in t.points.iter().enumerate() {
                for (ui, q) in u.points.iter().enumerate() {
                    meter.tick(2)?;
                    if super::flat(*p) != super::flat(*q) {
                        continue;
                    }
                    meter.tick(18)?;
                    let (Some(a), Some(b)) = (index.source(t)?, index.source(u)?) else {
                        continue;
                    };
                    if super::flat(a[ti]) == super::flat(b[ui]) {
                        continue;
                    }
                    meter.tick(9)?;
                    let Some(&apex) = a
                        .iter()
                        .find(|v| b.contains(v) && **v != a[ti] && **v != b[ui])
                    else {
                        continue;
                    };
                    let raw = [a[ti], b[ui], apex];
                    if !index.road_between(t, u, raw, meter)? {
                        continue;
                    }
                    let flat = raw.map(super::flat);
                    let projected = GroundTriangle {
                        points: flat.map(|p| p.map(|v| f64::from(v as f32))),
                        ..*t
                    };
                    for (ki, k) in candidates.iter().enumerate() {
                        meter.tick(4)?;
                        let kerb = matches!(index.refined_curb_partition(k),Some((o,_,Kind::Kerb)) if o==owner);
                        if !kerb && index.road_drape(k) != Some((owner, layer)) {
                            continue;
                        }
                        meter.tick(9)?;
                        let Some(top) = index.source(k)? else {
                            continue;
                        };
                        for e in 0..3 {
                            let proof = if kerb {
                                meter.tick(112)?;
                                let edge = GroundTriangle {
                                    points: k.points.map(super::flat),
                                    ..*k
                                };
                                super::bands_overlapping(
                                    &edge,
                                    e,
                                    top.map(super::flat),
                                    &projected,
                                    0,
                                    flat,
                                )
                            } else {
                                // A draped walkway and lane can share the same layer.
                                // The missing interval must be one full street step
                                // above the actual lane. Keep both live planes.
                                meter.tick(156)?;
                                let upper = GroundTriangle {
                                    points: raw.map(|p| p.map(|v| f64::from(v as f32))),
                                    ..*t
                                };
                                super::full_street_step(k, e, top, &upper, 0, raw)
                            };
                            let Some(wedges) = proof else {
                                continue;
                            };
                            for w in wedges.iter().filter(|w| w.len >= 3) {
                                let start = cells.len();
                                subtract::<true>(pending, cells, w, ki, meter)?;
                                for at in start..cells.len() {
                                    super::partition(cells, at, ki, i, top, e, meter)?;
                                }
                                if cells.len() + pending.len() - 1 > super::super::MAX_CELLS {
                                    return Err(super::super::capacity_limit(
                                        "seam step union partition",
                                    ));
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
    }
    Ok(())
}

// A draped road can split the opposite edge of a collapsed spoke across
// multiple triangles. Their published order need not follow the fan. Look
// up the actual intervening face by all three *uncast* XYZ vertices, then
// use the same station and opposite-interior proof on each live interval.
pub(super) fn split_road(
    cells: &mut Vec<Cell>,
    pending: &mut Vec<Cell>,
    candidates: &[GroundTriangle],
    index: &GroundIndex<'_>,
    meter: &mut Meter<'_>,
) -> Result<()> {
    for fan in candidates {
        meter.tick(4)?;
        let Some(owner) = index.road_drape(fan) else {
            continue;
        };
        for opposite in candidates {
            meter.tick(4)?;
            if fan.order == opposite.order || index.road_drape(opposite) != Some(owner) {
                continue;
            }
            for (ri, r) in fan.points.iter().enumerate() {
                for (qi, q) in opposite.points.iter().enumerate() {
                    meter.tick(2)?;
                    if super::flat(*r) != super::flat(*q) {
                        continue;
                    }
                    meter.tick(36)?;
                    let (Some(a), Some(b)) = (index.source(fan)?, index.source(opposite)?) else {
                        continue;
                    };
                    if super::flat(a[ri]) == super::flat(b[qi]) {
                        continue;
                    }
                    for (pi, si) in [((ri + 1) % 3, (ri + 2) % 3), ((ri + 2) % 3, (ri + 1) % 3)] {
                        meter.tick(128)?;
                        let raw = [a[pi], b[qi], a[ri]];
                        let Some(face) = witness([a[pi], a[ri], a[si]], raw) else {
                            continue;
                        };
                        let cast = GroundTriangle {
                            points: face.map(|p| p.map(|x| f64::from(x as f32))),
                            ..*fan
                        };
                        if side(cast.points[0], cast.points[1], fan.points[si])
                            * side(face[0], face[1], face[2])
                            <= 0.
                        {
                            continue;
                        }
                        // Demand a live sub-edge at Q before searching the
                        // producer. A rounded endpoint alone earns no credit.
                        if ![(qi + 1) % 3, (qi + 2) % 3].into_iter().any(|i| {
                            super::station(face[0], face[1], b[i]).is_some_and(|t| t > 0. && t < 1.)
                        }) || !index.road_between(fan, opposite, face, meter)?
                        {
                            continue;
                        }
                        for (ci, t) in candidates.iter().enumerate() {
                            meter.tick(14)?;
                            if t.order == fan.order || index.road_drape(t) != Some(owner) {
                                continue;
                            }
                            let Some(source) = index.source(t)? else {
                                continue;
                            };
                            for e in 0..3 {
                                meter.tick(112)?;
                                let Some(wedges) =
                                    super::bands_overlapping(&cast, 0, face, t, e, source)
                                else {
                                    continue;
                                };
                                for w in wedges.iter().filter(|w| w.len >= 3) {
                                    subtract::<true>(pending, cells, w, ci, meter)?;
                                    if pending.is_empty() {
                                        return Ok(());
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
    }
    Ok(())
}

#[cfg(test)]
#[test]
fn split_road_requires_exact_stations_including_height() {
    let p = [-3637.88, 44.50124534905313, -4350.39];
    let q = [-3637.8816005300946, 44.50120774631678, -4350.389842201259];
    let r = [-3637.8815634863668, 44.50121251238554, -4350.389652285869];
    let s = [-3637.880927648389, 44.501294319689784, -4350.386392478487];
    let mut at = [-3637.8807871165627, 44.50122685659447, -4350.389922396959];
    assert_eq!(witness([p, r, s], [r, p, q]), Some([p, q, r]));
    let t = super::station(p, q, at).unwrap();
    assert!(t > 0. && t < 1.);
    assert!(super::station(p, r, at).is_none());
    at[1] += 1e-8;
    assert!(super::station(p, q, at).is_none());
}

// The witness requires different original vertices q,r with bit-identical
// final XZ. A noncollapsed neighbour cannot witness either orientation.
fn collapsed_xz(face: Face) -> bool {
    let [a, b, c] = face.map(|p| [0, 2].map(|i| (p[i] as f32).to_bits()));
    a == b || b == c || c == a
}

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

struct Band {
    plane: usize,
    step: Option<(usize, Face, usize)>,
    wedges: [Cell; 2],
}

fn visit<const UNION: bool, const KERB: bool>(
    c: Cell,
    candidates: &[GroundTriangle],
    index: &GroundIndex<'_>,
    meter: &mut Meter<'_>,
    mut apply: impl FnMut(Band, &mut Meter<'_>) -> Result<bool>,
) -> Result<()> {
    use crate::physics_source::Kind;
    meter.tick(2 * c.len as u64)?;
    let centre = [0, 1].map(|k| c.points[..c.len].iter().map(|p| p[k]).sum::<f64>() / c.len as f64);
    // A very short spoke may lie between two other certified intervals
    // without approaching the centre or any vertex of the whole gap.
    meter.tick(4 * c.len as u64)?;
    let bounds = [0, 1].map(|i| {
        c.points[..c.len]
            .iter()
            .fold([f64::INFINITY, f64::NEG_INFINITY], |[lo, hi], p| {
                [lo.min(p[i]), hi.max(p[i])]
            })
    });
    let near = |e: super::Edge, meter: &mut Meter<'_>| -> Result<bool> {
        meter.tick(16)?;
        Ok(if UNION {
            (0..2).all(|k| bounds[k][0] <= e.bounds[k + 2] && bounds[k][1] >= e.bounds[k])
        } else {
            e.near(centre)
        })
    };
    for (fi, fan) in candidates.iter().enumerate() {
        meter.tick(4)?;
        let producer = if KERB {
            index
                .refined_curb_partition(fan)
                .filter(|p| p.2 == Kind::Kerb)
        } else {
            index.source_partition(fan)
        };
        let Some((owner, _, kind)) = producer else {
            continue;
        };
        for fe in 0..3 {
            meter.tick(16)?;
            if !near(edge(fan, fe), meter)? {
                continue;
            }
            meter.tick(64)?;
            let Some(b) = index.source(fan)? else {
                continue;
            };
            if !cast_matches(fan, b) {
                continue;
            }
            // Unlike road fans, adjacent kerb faces can be far apart in
            // emission order. Stop at the first feature boundary on each side.
            let neighbours = [false, true].into_iter().flat_map(|next| {
                (1..).map_while(move |distance| {
                    if KERB {
                        index
                            .curb_neighbour(fan, next, distance)
                            .map(|p| p.map(|p| (next, distance, p)))
                            .transpose()
                    } else if distance == 1 || UNION && kind == Kind::Road && distance <= 8 {
                        index
                            .partition_neighbour(fan, next, distance)
                            .map(|p| p.map(|p| (next, distance, p)))
                            .transpose()
                    } else {
                        None
                    }
                })
            });
            meter.tick(64)?;
            for raw in neighbours {
                if KERB || UNION && kind == Kind::Road {
                    meter.tick(32)?;
                }
                let (next, distance, raw) = raw?;
                meter.tick(9)?;
                if !collapsed_xz(raw) {
                    continue;
                }
                for (i, j) in [(fe, (fe + 1) % 3), ((fe + 1) % 3, fe)] {
                    meter.tick(96)?;
                    let Some(face) = witness([b[i], b[j], b[(fe + 2) % 3]], raw) else {
                        continue;
                    };
                    // Successive clipped triangles can collapse to the
                    // same spoke. Trace their shared XYZ edges, retaining
                    // the first witness for its own interval too.
                    let mut outer = face;
                    if UNION && !KERB && kind == Kind::Road {
                        for distance in distance + 1..=8 {
                            meter.tick(128)?;
                            let Some(other) = index.partition_neighbour(fan, next, distance)?
                            else {
                                break;
                            };
                            if let Some(joined) = witness(outer, other) {
                                outer = joined;
                            }
                        }
                    }
                    for face in std::iter::once(face).chain((outer != face).then_some(outer)) {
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
                            let Some((other_owner, _, other_kind)) =
                                index.refined_curb_partition(other)
                            else {
                                continue;
                            };
                            if other.order == fan.order
                                || other_owner != owner
                                || (KERB && other_kind != Kind::Road)
                            {
                                continue;
                            }
                            for ce in 0..3 {
                                meter.tick(16)?;
                                if !near(edge(other, ce), meter)? {
                                    continue;
                                }
                                meter.tick(64)?;
                                let Some(a) = index.source(other)? else {
                                    continue;
                                };
                                meter.tick(16)?;
                                if !cast_matches(other, a) {
                                    continue;
                                }
                                // Same typed Source steps as the refined union. Prove
                                // the XZ partition only for these pairs, then split
                                // each piece back onto the two live XYZ planes.
                                let stepped = UNION
                                    && matches!(
                                        (kind, other_kind),
                                        (Kind::Road, Kind::Kerb | Kind::Terrain)
                                            | (Kind::Terrain | Kind::Kerb, Kind::Road)
                                    );
                                let (other_cast, outer, a0, b0) = if stepped {
                                    let mut t = *other;
                                    t.points = t.points.map(super::flat);
                                    let mut f = cast;
                                    f.points = f.points.map(super::flat);
                                    (t, f, a.map(super::flat), face.map(super::flat))
                                } else {
                                    (*other, cast, a, face)
                                };
                                let certify = if UNION {
                                    super::bands_overlapping
                                } else {
                                    bands
                                };
                                meter.tick(if UNION { 224 } else { 128 })?;
                                let Some(wedges) = certify(&other_cast, ce, a0, &outer, 0, b0)
                                    .or_else(|| certify(&outer, 0, b0, &other_cast, ce, a0))
                                else {
                                    continue;
                                };
                                let band = Band {
                                    plane: ci,
                                    step: stepped.then_some((fi, a, ce)),
                                    wedges,
                                };
                                if apply(band, meter)? {
                                    return Ok(());
                                }
                            }
                        }
                    }
                }
            }
        }
    }
    Ok(())
}

// The terrain cutter and road draper can compute a shared tip by different
// intersections. It must still be a station on BOTH lifted spokes at the
// same uploaded XYZ. Match the other two endpoints one-to-one, even when
// the two distinct raw positions collapse to one render vertex.
fn lifted_join([tip, b, c]: Face, top: Face) -> bool {
    let same_cast = |p: [f64; 3], q: [f64; 3]| {
        p.map(|x| (x as f32).to_bits()) == q.map(|x| (x as f32).to_bits())
    };
    let endpoint = |p: [f64; 3], q: [f64; 3]| {
        same_cast(p, q) && (0..3).all(|k| (p[k] - q[k]).abs() <= super::round_bound(p[k], q[k], 0.))
    };
    for (i, p) in top.into_iter().enumerate() {
        if !same_cast(p, tip)
            || super::station(tip, b, p).is_none()
            || super::station(tip, c, p).is_none()
        {
            continue;
        }
        let (u, v) = (top[(i + 1) % 3], top[(i + 2) % 3]);
        if (endpoint(u, b) && endpoint(v, c)) || (endpoint(u, c) && endpoint(v, b)) {
            return true;
        }
    }
    false
}

#[test]
fn lifted_tip_must_belong_to_both_road_edges() {
    let roads = [
        [-5185.784000001004, 39.87109470559865, -4537.405999999921],
        [-5183.575554638583, 39.81901648971463, -4537.580383869595],
        [-5183.575585111576, 39.81901643897861, -4537.580332088706],
    ];
    let lifted = roads.map(|[x, y, z]| [x, y + crate::kerb_height::KERB_HEIGHT, z]);
    let raw = [
        [-5185.7839999982725, 39.991094705534216, -4537.406000000136],
        [-5183.575585111577, 39.93901643897862, -4537.580332088706],
        [-5183.575554638583, 39.93901648971461, -4537.580383869595],
    ];
    assert!(lifted_join(lifted, raw));
    assert!(!lifted_join(lifted, [raw[0], raw[1], raw[1]]));
    for i in 0..3 {
        let mut bad = raw;
        bad[0][i] += 1e-8;
        assert!(!lifted_join(lifted, bad));
    }
    let mut along_one = raw;
    along_one[0] = std::array::from_fn(|k| lifted[0][k] + (lifted[1][k] - lifted[0][k]) * 1e-5);
    assert!(!lifted_join(lifted, along_one));
}

// A narrow TIN wedge between road receivers can collapse on upload.
// The roads have the same Source step down from all three TIN corners.
// Verify the actual lifted XYZ triangle and the exact station on the
// opposite road before partitioning. Only the two live roads can win.
pub(super) fn road_cut(
    cells: &mut Vec<Cell>,
    pending: &mut Vec<Cell>,
    candidates: &[GroundTriangle],
    index: &GroundIndex<'_>,
    meter: &mut Meter<'_>,
) -> Result<()> {
    for fine in candidates {
        meter.tick(4)?;
        let Some(owner) = index.road_drape(fine) else {
            continue;
        };
        for (ci, coarse) in candidates.iter().enumerate() {
            meter.tick(6)?;
            if fine.order == coarse.order || index.road_drape(coarse) != Some(owner) {
                continue;
            }
            for (ri, r) in fine.points.iter().enumerate() {
                for (qi, q) in coarse.points.iter().enumerate() {
                    meter.tick(3)?;
                    if r != q {
                        continue;
                    }
                    meter.tick(32)?;
                    let (Some(a), Some(b)) = (index.source(fine)?, index.source(coarse)?) else {
                        continue;
                    };
                    if super::flat(a[ri]) == super::flat(b[qi]) {
                        continue;
                    }
                    for (pi, si) in [((ri + 1) % 3, (ri + 2) % 3), ((ri + 2) % 3, (ri + 1) % 3)] {
                        meter.tick(120)?;
                        let raw = [a[pi], b[qi], a[ri]];
                        let Some(face) = witness([a[pi], a[ri], a[si]], raw) else {
                            continue;
                        };
                        let cast = GroundTriangle {
                            points: face.map(|p| p.map(|v| f64::from(v as f32))),
                            ..*fine
                        };
                        if side(cast.points[0], cast.points[1], fine.points[si])
                            * side(face[0], face[1], face[2])
                            <= 0.
                        {
                            continue;
                        }
                        for e in [qi, (qi + 2) % 3] {
                            meter.tick(128)?;
                            let Some(wedges) = bands(coarse, e, b, &cast, 0, face) else {
                                continue;
                            };
                            if !index.lifted_terrain_face(owner.0, face, lifted_join, meter)? {
                                continue;
                            }
                            for w in wedges.iter().filter(|w| w.len >= 3) {
                                subtract::<true>(pending, cells, w, ci, meter)?;
                                if pending.is_empty() {
                                    return Ok(());
                                }
                            }
                        }
                    }
                }
            }
        }
    }
    Ok(())
}

// Feed the existing transactional union. Never commit partial coverage here.
pub(super) fn join<const KERB: bool>(
    c: Cell,
    cells: &mut Vec<Cell>,
    pending: &mut Vec<Cell>,
    candidates: &[GroundTriangle],
    index: &GroundIndex<'_>,
    meter: &mut Meter<'_>,
) -> Result<()> {
    visit::<true, KERB>(c, candidates, index, meter, |band, meter| {
        for w in band.wedges.iter().filter(|w| w.len >= 3) {
            let start = cells.len();
            subtract::<true>(pending, cells, w, band.plane, meter)?;
            if let Some((fi, a, ce)) = band.step {
                for at in start..cells.len() {
                    super::partition(cells, at, band.plane, fi, a, ce, meter)?;
                }
                if cells.len() + pending.len() - 1 > super::super::MAX_CELLS {
                    return Err(super::super::capacity_limit("seam step union partition"));
                }
            }
        }
        Ok(pending.is_empty())
    })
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
        if c.winner.is_some() || super::zero_extent(&c, meter)? {
            continue;
        }
        visit::<false, false>(c, candidates, index, meter, |band, meter| {
            if let Some((n, covered)) = cover(cells, pending, at, band.plane, &band.wedges, meter)?
            {
                count += n;
                area += covered;
                return Ok(true);
            }
            Ok(false)
        })?;
    }
    Ok((count, area))
}

#[cfg(test)]
#[test]
fn hradcanska_kerb_spoke_requires_both_live_endpoints_and_the_outer_edge() {
    let p = [-4341.223127583369, 48.99859667806591, -4198.858253022331];
    let q = [-4341.2304020668735, 48.99872391854696, -4198.85615517708];
    let r = [-4341.2303915397915, 48.99872485305231, -4198.85612162463];
    let s = [-4341.207435131802, 49.000124224949836, -4198.803837912344];
    let road = [-4341.22999703678, 48.973869728481155, -4198.856271981312];
    assert_eq!(witness([p, r, s], [q, r, p]), Some([p, q, r]));
    let flat = super::flat;
    assert!(super::station(flat(p), flat(q), flat(road)).is_some());
    assert!(super::station(flat(p), flat(r), flat(road)).is_none());
    let mut broken = r;
    broken[1] += 1e-8;
    assert!(witness([p, r, s], [q, broken, p]).is_none());
    assert!(witness([p, r, q], [q, r, p]).is_none());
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

#[cfg(test)]
#[test]
fn successive_spokes_require_the_middle_xyz_even_when_cast_xz_matches() {
    let p = [-5020.554413481348, 38.250922287376056, -4595.469391737263];
    let r = [-5020.646518698813, 38.23425826400664, -4596.646084996211];
    let s = [-5020.286936751354, 38.299998168945315, -4591.992194247348];
    let q = [-5020.646274988364, 38.2342670904135, -4596.646071683257];
    let end = [-5020.646273246656, 38.23426715349253, -4596.646071588115];
    let first = witness([p, r, s], [p, r, q]).unwrap();
    assert_eq!(witness(first, [q, p, end]), Some([p, end, q]));
    assert!(witness([p, r, s], [q, p, end]).is_none());
    let mut broken = q;
    broken[1] += 1e-8;
    assert!(witness(first, [broken, p, end]).is_none());
}

#[cfg(test)]
#[test]
fn independently_clipped_endpoint_requires_one_parameter_for_all_axes() {
    let a = [-3356.5514082589852, 47.920080287917095, -4405.585952494455];
    let b = [-3356.619068286908, 47.937576313108195, -4405.871941041554];
    let p = [
        -3356.61906828698,
        47.817576313107864 + crate::kerb_height::KERB_HEIGHT,
        -4405.871941041537,
    ];
    let t = super::endpoint_station(a, b, p).unwrap();
    for k in 0..3 {
        assert!(
            ((b[k] - a[k]).mul_add(t, a[k]) - p[k]).abs() <= super::round_bound(a[k], b[k], p[k])
        );
        let mut shifted = p;
        shifted[k] += 1e-8;
        assert!(super::endpoint_station(a, b, shifted).is_none());
    }
    assert!(super::endpoint_station(a, a, a).is_none());
}

// A narrow draped triangle can disappear along its short side while
// BOTH remaining edges are subsegments of live triangles. Authenticate
// those XYZ segments independently, with opposite interiors. Only the
// exact recorded triangle may contribute to the coverage certificate.
// One of the two may be the edge of a pavement, exactly one full street
// step above the carriageway. The carriageway's own plane then wins.
fn flank(face: Face, apex: usize, end: usize, live: Face) -> Option<[f64;2]> {
    let a = face[apex];
    let b = face[end];
    let c = face[3 - apex - end];
    (0..3).find_map(|i| {
        let p = live[i];
        let q = live[(i + 1) % 3];
        let r = live[(i + 2) % 3];
        if side(a,b,c) * side(a,b,r) >= 0. {return None;}
        if super::station(p,q,a).is_some() && super::station(p,q,b).is_some() {
            return Some([0.,1.]);
        }
        // A T junction can subdivide either spoke. Retain only the
        // interval actually shared in XYZ, never extend the live edge.
        let u=super::line_station(a,b,p)?;
        let v=super::line_station(a,b,q)?;
        let l=u.min(v).max(0.);
        let h=u.max(v).min(1.);
        (l<h).then_some([l,h])
    })
}

fn lowered(face: Face) -> Face {
    face.map(|[x,y,z]|[x,y-crate::kerb_height::KERB_HEIGHT,z])
}

#[cfg(test)]
#[test]
fn sliver_beside_a_pavement_needs_the_exact_street_step() {
    // The carriageway of Vitezne namesti, map tile 49_70.
    let near = [-5062.3817398942065, 38.18886727829421, -4547.969978716891];
    let far = [-5062.382058089932, 38.18885940616877, -4547.9699748245885];
    let tip = [-5063.062387978102, 38.17418049973578, -4553.719859685894];
    let face = [near, tip, far];
    assert!(collapsed_xz(face));
    let road = [near, [-5063.062363364233, 38.1741812541997, -4553.720249292596], tip];
    let pavement = [
        [-5062.498946430437, 38.30632449219204, -4548.923325412576],
        [-5062.494965648493, 38.30642329463447, -4548.924225803397],
        [-5062.831003326129, 38.29917289197874, -4551.764286175665],
    ];
    assert_eq!(flank(face, 1, 0, road), Some([0., 1.]));
    let [lo, hi] = flank(face, 1, 2, lowered(pavement)).unwrap();
    assert!(lo > 0.3 && hi < 0.9 && lo < hi);
    assert!(flank(face, 1, 2, pavement).is_none());
    let mut off = pavement;
    off[1][1] += 1e-6;
    assert!(flank(face, 1, 2, lowered(off)).is_none());
}

pub(in super::super) fn draped_slivers(
    cells: &mut Vec<Cell>, pending: &mut Vec<Cell>, candidates: &[GroundTriangle],
    index: &GroundIndex<'_>, meter: &mut Meter<'_>,
) -> Result<(usize,f64)> {
    let mut repaired = (0,0.);
    for (i,t) in candidates.iter().enumerate() {
        meter.tick(4)?;
        let Some(key @ (owner,layer)) = index.road_drape(t) else { continue; };
        meter.tick(4*i as u64)?;
        if candidates[..i].iter().any(|v|index.road_drape(v)==Some(key)) { continue; }
        let source = &index.bore_layers(owner).ok_or(super::super::Error::Invalid)?[layer];
        let o=source.origin();
        for ids in source.triangles() {
            meter.tick(24)?;
            let face=ids.map(|j| {
                let p=source.positions()[j as usize];
                [o[0]+p[0],o[2]+p[2],-(o[1]+p[1])]
            });
            if !collapsed_xz(face) || side(face[0],face[1],face[2]).abs() <= super::super::AREA_EPS {continue;}
            let flat=face.map(|p|[p[0] as f32,p[2] as f32]);
            let Some(apex)=(0..3).find(|&j|flat[(j+1)%3]==flat[(j+2)%3] && flat[j]!=flat[(j+1)%3]) else {continue;};
            let mut wedge=Cell::empty(None);
            for [x,_,z] in face {wedge.push([x,z,0.])?;}
            let mut touches=false;
            for c in cells.iter() {
                meter.tick(1)?;
                if c.winner.is_none() && super::overlap(*c,&wedge,meter)?.len>=3 {touches=true;break;}
            }
            if !touches {continue;}
            let mut planes=[None;2];
            for (j,u) in candidates.iter().enumerate(){
                meter.tick(4)?;
                // Pavement and carriageway faces share one road drape layer.
                if index.road_drape(u)!=Some(key){continue;}
                meter.tick(192)?;
                let Some(live)=index.source(u)? else {continue;};
                for step in [false,true] {
                    if step {meter.tick(192)?;}
                    let live=if step {lowered(live)} else {live};
                    for (k,slot) in planes.iter_mut().enumerate(){
                        if let Some(span)=flank(face,apex,(apex+k+1)%3,live)
                            && slot.as_ref().is_none_or(|(_,old,was): &(usize,[f64;2],bool)|
                                if step==*was {span[1]-span[0]>old[1]-old[0]} else {*was}) {
                            *slot=Some((j,span,step));
                        }
                    }
                }
            }
            let [Some((mut a,u,raised)),Some((b,v,other_raised))]=planes else {continue;};
            if raised && other_raised {continue;}
            if raised {a=b;}
            let lo=u[0].max(v[0]);
            let hi=u[1].min(v[1]);
            if planes[0].map(|p|p.0)==planes[1].map(|p|p.0) || lo>=hi {continue;}
            if lo>0. || hi<1. {
                meter.tick(32)?;
                let origin=face[apex];
                wedge=Cell::empty(None);
                for (j,t) in [(1,lo),(1,hi),(2,hi),(2,lo)] {
                    let end=face[(apex+j)%3];
                    let at=|k:usize| (end[k]-origin[k]).mul_add(t,origin[k]);
                    wedge.push([at(0),at(2),0.])?;
                }
                if wedge.len<3 || wedge.area().abs()<=super::super::AREA_EPS {continue;}
            }
            for at in (0..cells.len()).rev(){
                meter.tick(1)?;
                if cells[at].winner.is_some(){continue;}
                pending.clear();
                keep_fragment(pending,cells[at],meter)?;
                let start=cells.len();
                if !subtract::<true>(pending,cells,&wedge,a,meter)? {cells.truncate(start);continue;}
                meter.tick((cells.len()-start) as u64)?;
                repaired.0+=cells.len()-start;
                repaired.1+=cells[start..].iter().map(|c|c.area().abs()).sum::<f64>();
                cells.swap_remove(at);
                for c in pending.drain(..){keep_fragment(cells,c,meter)?;}
            }
        }
    }
    Ok(repaired)
}
