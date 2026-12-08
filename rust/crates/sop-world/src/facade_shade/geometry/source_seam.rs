//! Close only a final-cast crack between proven adjacent Source edges. The
//! original receiver plane and every Source XY/alpha fragment remain present.
use super::{Cell, GroundTriangle, Meter, Result, cross};

fn round_bound(a: f64, b: f64, c: f64) -> f64 {
    // Error in restoring a captured local coordinate and affine f64 arithmetic;
    // this is not a world-space/f32 coverage tolerance.
    32. * f64::EPSILON * (a.abs() + b.abs() + c.abs() + 1.)
}
fn station(a: [f64; 3], b: [f64; 3], p: [f64; 3]) -> Option<f64> {
    // Independent Source clipping and local capture restoration can differ by
    // the last f64 arithmetic bit at an otherwise identical endpoint.
    for (end, t) in [(a, 0.), (b, 1.)] {
        if (0..3).all(|k| {
            (p[k] as f32).to_bits() == (end[k] as f32).to_bits()
                && (p[k] - end[k]).abs() <= round_bound(p[k], end[k], 0.)
        }) {
            return Some(t);
        }
    }
    let k = if (b[0] - a[0]).abs() > (b[2] - a[2]).abs() {
        0
    } else {
        2
    };
    let t = (p[k] - a[k]) / (b[k] - a[k]);
    if !t.is_finite() || !(0. ..=1.).contains(&t) {
        return None;
    }
    (0..3)
        .all(|k| ((b[k] - a[k]).mul_add(t, a[k]) - p[k]).abs() <= round_bound(a[k], b[k], p[k]))
        .then_some(t)
}
fn cast_matches(t: &GroundTriangle, s: [[f64; 3]; 3]) -> bool {
    s.iter()
        .zip(t.points)
        .all(|(s, p)| (0..3).all(|k| (s[k] as f32).to_bits() == (p[k] as f32).to_bits()))
}
fn side(a: [f64; 3], b: [f64; 3], c: [f64; 3]) -> f64 {
    cross([b[0] - a[0], b[2] - a[2]], [c[0] - a[0], c[2] - a[2]])
}
fn wedge(
    coarse: &GroundTriangle,
    ce: usize,
    a: [[f64; 3]; 3],
    fine: &GroundTriangle,
    fe: usize,
    b: [[f64; 3]; 3],
) -> Option<Cell> {
    if !cast_matches(coarse, a) || !cast_matches(fine, b) {
        return None;
    }
    let (a0, a1) = (a[ce], a[(ce + 1) % 3]);
    let (mut b0, mut b1) = (fine.points[fe], fine.points[(fe + 1) % 3]);
    let mut t0 = station(a0, a1, b[fe])?;
    let mut t1 = station(a0, a1, b[(fe + 1) % 3])?;
    // Once source collinearity is proved, an exactly shared final XYZ endpoint
    // is the same receiver vertex. Do not construct an artificial tiny end
    // edge from its independent pre-cast source interpolation station.
    for (t, p) in [(&mut t0, b0), (&mut t1, b1)] {
        if p == coarse.points[ce] {
            *t = 0.;
        } else if p == coarse.points[(ce + 1) % 3] {
            *t = 1.;
        }
    }
    if t0 == t1 || (t0 == 0. && t1 == 1.) || (t1 == 0. && t0 == 1.) {
        return None;
    }
    // Both genuine interiors must be on opposite sides of this SAME source
    // edge. Two nearby surfaces, a hole or an unequal-height join cannot pass.
    if side(a0, a1, a[(ce + 2) % 3]) * side(a0, a1, b[(fe + 2) % 3]) >= 0. {
        return None;
    }
    if t1 < t0 {
        std::mem::swap(&mut t0, &mut t1);
        std::mem::swap(&mut b0, &mut b1);
    }
    let p0 = coarse.points[ce];
    let p1 = coarse.points[(ce + 1) % 3];
    let at = |t: f64| std::array::from_fn(|k| (p1[k] - p0[k]).mul_add(t, p0[k]));
    let c0: [f64; 3] = at(t0);
    let c1: [f64; 3] = at(t1);
    // The wedge is bounded individually by the actual final-f32 rounding
    // intervals of its source endpoints and coarse endpoints, in XYZ.
    for (t, p, c) in [(t0, b0, c0), (t1, b1, c1)] {
        for k in 0..3 {
            let radius = |v: f64| {
                let f = v as f32;
                f64::from((f.next_up() - f).abs().max((f - f.next_down()).abs())) * 0.5
            };
            let bound = radius(p[k]) + (1. - t) * radius(p0[k]) + t * radius(p1[k]);
            if (p[k] - c[k]).abs() > bound + round_bound(p[k], c[k], 0.) {
                return None;
            }
        }
    }
    let mut out = Cell::empty(None);
    for p in [b0, b1, c1, c0] {
        out.push([p[0], p[2], 0.]).ok()?;
    }
    if out.len > 1 && out.points[0] == out.points[out.len - 1] {
        out.len -= 1;
    }
    if out.len < 3 || out.area().abs() <= super::AREA_EPS {
        return None;
    }
    let sign = out.area().signum();
    for i in 0..out.len {
        let a = out.points[i];
        let b = out.points[(i + 1) % out.len];
        let c = out.points[(i + 2) % out.len];
        if cross([b[0] - a[0], b[1] - a[1]], [c[0] - b[0], c[1] - b[1]]) * sign < 0. {
            return None;
        }
    }
    Some(out)
}
fn contains(w: &Cell, c: &Cell) -> bool {
    let sign = w.area().signum();
    (0..w.len).all(|i| {
        let a = w.points[i];
        let b = w.points[(i + 1) % w.len];
        c.points[..c.len].iter().all(|p| {
            let d = cross([b[0] - a[0], b[1] - a[1]], [p[0] - a[0], p[1] - a[1]]) * sign;
            let arithmetic = round_bound(a[0], b[0], p[0]) * (b[1] - a[1]).abs()
                + round_bound(a[1], b[1], p[1]) * (b[0] - a[0]).abs();
            d >= -arithmetic
        })
    })
}
pub(super) fn repair(
    current: &mut [Cell],
    candidates: &[GroundTriangle],
    source: &super::SourceProof<'_>,
    meter: &mut Meter<'_>,
) -> Result<(usize, f64)> {
    let mut count = 0;
    let mut area = 0.;
    for c in current.iter_mut().filter(|c| c.winner.is_none()) {
        let centre = [
            c.points[..c.len].iter().map(|p| p[0]).sum::<f64>() / c.len as f64,
            c.points[..c.len].iter().map(|p| p[1]).sum::<f64>() / c.len as f64,
        ];
        // A rejecting broad phase only. A cast wedge cannot be farther from
        // either authentic edge than their combined coordinate-rounding band.
        let near = |t: &GroundTriangle, e: usize| {
            let a = t.points[e];
            let b = t.points[(e + 1) % 3];
            let radius = [a[0], a[2], b[0], b[2]]
                .into_iter()
                .map(|v| super::ulp(v as f32))
                .fold(0., f64::max)
                * 2.;
            let dx = b[0] - a[0];
            let dz = b[2] - a[2];
            cross([dx, dz], [centre[0] - a[0], centre[1] - a[2]]).abs()
                <= radius * (dx.abs() + dz.abs())
                && (0..2).all(|k| {
                    let j = k * 2;
                    centre[k] >= a[j].min(b[j]) - radius && centre[k] <= a[j].max(b[j]) + radius
                })
        };
        'owned: for (ci, coarse) in candidates
            .iter()
            .enumerate()
            .filter(|(_, t)| t.has_source())
        {
            for ce in 0..3 {
                meter.tick(12)?;
                if !near(coarse, ce) {
                    continue;
                }
                meter.tick(9)?;
                let Some(a) = source(coarse)? else {
                    continue;
                };
                for fine in candidates
                    .iter()
                    .filter(|t| t.has_source() && t.order != coarse.order)
                {
                    for fe in 0..3 {
                        meter.tick(12)?;
                        if !near(fine, fe) {
                            continue;
                        }
                        meter.tick(9)?;
                        let Some(b) = source(fine)? else {
                            continue;
                        };
                        meter.tick(64)?;
                        if let Some(w) = wedge(coarse, ce, a, fine, fe, b) {
                            meter.tick((w.len * c.len) as u64)?;
                            if contains(&w, c) {
                                c.winner = Some(ci);
                                count += 1;
                                area += c.area().abs();
                                break 'owned;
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
mod tests {
    use super::*;
    #[derive(Clone, Copy)]
    struct Receiver {
        tri: GroundTriangle,
        source: Option<[[f64; 3]; 3]>,
    }
    fn receiver(points: [[f64; 3]; 3], order: u32) -> Receiver {
        Receiver {
            tri: GroundTriangle {
                points: points.map(|p| p.map(|v| f64::from(v as f32))),
                source_code: order + 1,
                order,
            },
            source: Some(points),
        }
    }
    fn check(
        cells: &mut [Cell],
        pair: &[Receiver; 2],
        meter: &mut Meter<'_>,
    ) -> Result<(usize, f64)> {
        repair(
            cells,
            &pair.map(|r| r.tri),
            &|t| Ok(pair[t.order as usize].source),
            meter,
        )
    }
    #[test]
    fn captured_source_adjacency_preserves_every_fragment_and_refuses_unowned_gaps() {
        // Actual53_61 first failed footprint, with both fine endpoints inside
        // the coarse edge. The original XYZ segments coincide before f32.
        let coarse = receiver(
            [
                [-3973.5208628613473, 8.877656656219798, -2416.323633507661],
                [-3968.392542158083, 8.790873792765746, -2405.2784826972256],
                [-3968.5228127671658, 8.749286700113588, -2410.632604730548],
            ],
            0,
        );
        let fine = receiver(
            [
                [-3970.6712813891027, 8.829435249229872, -2410.186330688918],
                [-3972.4108054609956, 8.858871957411951, -2413.932840867232],
                [-3974.4611293761614, 8.851102306948496, -2414.7531883210677],
            ],
            1,
        );
        let mut cell = Cell::empty(None);
        for p in [
            [-3971.0420927596183, -2410.984715072758, 0.],
            [-3971.0418975734688, -2410.9847230424216, 0.],
            [-3971.050153286929, -2411.0025043674705, 0.1260026385164211],
            [-3971.050347783213, -2411.0024949453314, 0.125992341536023],
        ] {
            cell.push(p).unwrap();
        }
        let mut meter = Meter {
            limits: super::super::Limits::default(),
            work: 0,
            bytes: 0,
            cancelled: &|| false,
        };
        let mut cells = [cell];
        let result = check(&mut cells, &[coarse, fine], &mut meter).unwrap();
        assert_eq!(result, (1, cell.area().abs()));
        assert_eq!(cells[0].winner, Some(0));
        assert_eq!(cells[0].points, cell.points);
        assert_eq!(cells[0].len, cell.len);
        let mut missing = coarse;
        missing.source = None;
        let mut gap = fine;
        gap.source.as_mut().unwrap()[0][0] += 1e-5;
        // This real source gap fits inside the SAME final-f32 coordinate cell.
        assert!(cast_matches(&gap.tri, gap.source.unwrap()));
        let mut height = fine;
        height.source.as_mut().unwrap()[0][1] += 0.01;
        height.tri.points = height
            .source
            .unwrap()
            .map(|p| p.map(|v| f64::from(v as f32)));
        for pair in [[missing, fine], [coarse, gap], [coarse, height]] {
            let mut cells = [cell];
            assert_eq!(check(&mut cells, &pair, &mut meter).unwrap(), (0, 0.));
            assert!(matches!(
                super::super::finish_cells(&mut cells.to_vec(), 0., false, 0, cell.area().abs()),
                Err(super::super::Error::Uncovered { .. })
            ));
        }
        let mut cells = [cell];
        meter.limits.work = meter.work;
        assert_eq!(
            check(&mut cells, &[coarse, fine], &mut meter),
            Err(super::super::Error::Limit)
        );
    }
    #[test]
    fn shared_source_endpoint_retains_independent_clip_arithmetic() {
        let coarse = receiver(
            [
                [-4114.887352289877, 13.533609657497566, -2406.2236013746638],
                [-4114.802672553291, 13.181936367045475, -2404.74952271258],
                [-4114.859527965365, 13.52963636127943, -2406.239732986929],
            ],
            0,
        );
        let fine = receiver(
            [
                [-4114.797503624018, 13.17950439453125, -2404.7449217975127],
                [-4114.822829664833, 13.305207438545976, -2405.2778512151003],
                [-4114.802672553291, 13.181936367045598, -2404.7495227125805],
            ],
            1,
        );
        let mut cell = Cell::empty(None);
        for p in [
            [-4114.821530991389, -2405.245559009809, 1.],
            [-4114.8215879841755, -2405.2455566774006, 1.],
            [-4114.821306381475, -2405.2381476132327, 0.9480706761870256],
            [-4114.8212502343, -2405.238149761753, 0.948069631512515],
        ] {
            cell.push(p).unwrap();
        }
        let mut meter = Meter {
            limits: super::super::Limits::default(),
            work: 0,
            bytes: 0,
            cancelled: &|| false,
        };
        let mut cells = [cell];
        assert_eq!(
            check(&mut cells, &[coarse, fine], &mut meter).unwrap(),
            (1, cell.area().abs())
        );
        assert_eq!(cells[0].points, cell.points);
        let cancel = || true;
        meter.cancelled = &cancel;
        assert_eq!(
            check(&mut [cell], &[coarse, fine], &mut meter),
            Err(super::super::Error::Cancelled)
        );
    }
    #[test]
    fn shared_final_endpoint_does_not_create_a_tiny_reversed_wedge_end() {
        let coarse = receiver(
            [
                [-3773.4455542839705, 13.389999389648438, -2418.13089875639],
                [-3773.523638566135, 13.35998096924179, -2420.071331751932],
                [-3773.4641963943714, 13.383018469685018, -2418.5827480037296],
            ],
            0,
        );
        let fine = receiver(
            [
                [-3773.493241373725, 13.372141982428847, -2419.286742979487],
                [-3773.464196394374, 13.383018469684028, -2418.582748003794],
                [-3773.4923114059975, 13.37212217209724, -2419.286819677856],
            ],
            1,
        );
        let mut cell = Cell::empty(None);
        for p in [
            [-3773.4816006377278, -2419.017584093382, 0.],
            [-3773.4815128202463, -2419.0175870221333, 0.],
            [-3773.4826608785565, -2419.046274364416, 0.19932341058343248],
            [-3773.482754849976, -2419.0462801978924, 0.1993856346485581],
        ] {
            cell.push(p).unwrap();
        }
        let mut meter = Meter {
            limits: super::super::Limits::default(),
            work: 0,
            bytes: 0,
            cancelled: &|| false,
        };
        let mut cells = [cell];
        assert_eq!(
            check(&mut cells, &[coarse, fine], &mut meter).unwrap(),
            (1, cell.area().abs())
        );
        assert_eq!(cells[0].points, cell.points);
    }
}
