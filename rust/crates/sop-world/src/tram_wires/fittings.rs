//! Native traction fittings. The dark ribbons share the breakable span range.
//! Only masonry anchors carry lamps, so no static lamp depends on a movable post.
use super::*;

const ROD: usize = 12;
const BARE: usize = SPAN_SEGMENTS * 12;
const ARM: usize = 9 * ROD;
const LEAD: usize = 6 * ROD;
pub(crate) const MAX_SPAN_VERTICES: usize = BARE + 2 * ARM + LEAD;
pub(crate) fn valid_span(range: &Range<u32>) -> bool {
    // Suspended lamps and their leads are never on breakable spans.
    range.start <= range.end && [BARE, BARE + ARM, BARE + 2 * ARM].contains(&range.len())
}

// Crossed tapered strips use the existing two-sided dark wire material.
// A local frame keeps the visible gauge independent of the street heading.
fn rod(out: &mut Vec<[f32; 3]>, p: [f64; 3], q: [f64; 3], r: f64, end: f64) {
    let v = normalize(std::array::from_fn(|i| q[i] - p[i]));
    let t = if v[1].abs() > 0.95 {
        normalize([v[1], -v[0], 0.])
    } else {
        normalize([-v[2], 0., v[0]])
    };
    let side = [
        v[1] * t[2] - v[2] * t[1],
        v[2] * t[0] - v[0] * t[2],
        v[0] * t[1] - v[1] * t[0],
    ];
    for axis in [t, side] {
        let edge = |x: [f64; 3], delta: f64| -> [f32; 3] {
            std::array::from_fn(|i| (x[i] + axis[i] * delta) as f32)
        };
        let (l, h, j, k) = (edge(p, -r), edge(p, r), edge(q, -end), edge(q, end));
        out.extend([l, h, j, j, h, k]);
    }
}

impl<T: Fn(f64, f64) -> f64, G: Fn(f64, f64) -> f64, C: Fn() -> bool> Builder<'_, T, G, C> {
    fn reserve_fittings(&mut self, n: usize) -> Result<(), Error> {
        self.charge(n as u64)?;
        if self.out.wires.len() + n > MAX_WIRE_VERTICES {
            return Err(Error::Limit("wire vertices"));
        }
        self.out.wires.try_reserve(n).map_err(|_| Error::Allocation)
    }

    pub(super) fn fittings(&mut self, span: &Span, [nx, ny]: Point) -> Result<(), Error> {
        let [a, b] = span.ends;
        let length = hypot(b.x - a.x, b.y - a.y);
        if length < 1. {
            return Ok(());
        }
        let start = (span.origin[0] - a.x) * nx + (span.origin[1] - a.y) * ny;
        // Interpolate the actual six straight segments, including their sag.
        let height = |d: f64| {
            let u = d / length;
            let f = (u * SPAN_SEGMENTS as f64).fract();
            a.z + (b.z - a.z) * u
                - 4. * SAG * (u * (1. - u) - f * (1. - f) / (SPAN_SEGMENTS * SPAN_SEGMENTS) as f64)
        };
        let point = |d: f64, h: f64| [a.x + nx * d, h, -a.y - ny * d];
        let paired = span.at[1..span.count]
            .iter()
            .copied()
            .filter(|v| v.abs() > 1.8)
            .min_by(|u, v| u.abs().total_cmp(&v.abs()));
        for offset in [Some(0.), paired].into_iter().flatten() {
            let d = start + offset;
            if d < 1. || d > length - 1. {
                continue;
            }
            let dir = if d < length * 0.5 { 1. } else { -1. };
            let foot = d - dir * 0.86;
            let bottom = self.ground(a.x + nx * d, a.y + ny * d)? + WIRE;
            let top = height(foot);
            if !(0.3..3.).contains(&(top - bottom)) {
                continue;
            }
            self.reserve_fittings(ARM)?;
            let wires = &mut self.out.wires;
            // Span clamp, thin dropper, flared insulating sleeve.
            let clamp = |x: f64| point(x, height(x));
            rod(
                wires,
                clamp(foot - 0.085),
                clamp(foot + 0.085),
                0.032,
                0.032,
            );
            let pivot = point(foot, bottom + 0.20);
            rod(wires, clamp(foot), pivot, 0.009, 0.009);
            rod(wires, point(foot, bottom + 0.30), pivot, 0.028, 0.046);
            // Triangular heel and tapering steady arm. The contact shoe lies
            // along the rail, with a clear running surface beneath the clamp.
            let heel = point(foot - dir * 0.12, bottom + 0.12);
            let knee = point(foot + dir * 0.15, bottom + 0.12);
            rod(wires, pivot, heel, 0.014, 0.018);
            rod(wires, heel, knee, 0.019, 0.019);
            rod(wires, pivot, knee, 0.016, 0.025);
            let toe = point(d, bottom + 0.08);
            rod(wires, knee, toe, 0.029, 0.016);
            let shoe = point(d, bottom + 0.022);
            rod(wires, toe, shoe, 0.026, 0.019);
            let along = |a: f64| [shoe[0] + ny * a, shoe[1], shoe[2] + nx * a];
            rod(wires, along(-0.09), along(0.09), 0.023, 0.023);
        }
        let mid = length * 0.5;
        if a.pole || b.pole || length <= 5. {
            return Ok(());
        }
        // Prefer the centre of a pair of tracks. On a single track, slide
        // the fixture off the live wire, leaving room for the dropper as well.
        let Some(at) = [mid, mid + 1.65, mid - 1.65].into_iter().find(|&at| {
            at >= 1.5
                && length - at >= 1.5
                && span.at[..span.count]
                    .iter()
                    .all(|d| (start + d - at).abs() > 1.32)
        }) else {
            return Ok(());
        };
        let h = height(at);
        if h <= self.ground(a.x + nx * at, a.y + ny * at)? + WIRE + 0.75 {
            return Ok(());
        }
        self.span_lamp(point(at, h), [nx, ny])?;
        // A slack feed peels off the taut support and enters the canopy.
        self.reserve_fittings(LEAD)?;
        let feed = |u: f64| {
            let d = at - 0.95 + 0.78 * u;
            let sag = 4. * u * (1. - u);
            let mut p = point(d, height(d) * (1. - u) + (h - 0.105) * u - 0.145 * sag);
            p[0] += ny * 0.055 * sag;
            p[2] += nx * 0.055 * sag;
            p
        };
        for i in 0..5 {
            rod(
                &mut self.out.wires,
                feed(i as f64 / 5.),
                feed((i + 1) as f64 / 5.),
                0.009,
                0.009,
            );
        }
        rod(&mut self.out.wires, feed(0.), feed(0.085), 0.025, 0.019);
        Ok(())
    }

    fn span_lamp(&mut self, centre: [f64; 3], [nx, ny]: Point) -> Result<(), Error> {
        // The narrow mounting rail sits above a pressed metal canopy.
        // Each ring carries the finish of the band immediately below it.
        let rings = [
            (0.012, 0.32, 0.021, -2.),
            (-0.044, 0.32, 0.021, -2.),
            (-0.044, 0.16, 0.015, -2.),
            (-0.085, 0.16, 0.015, -1.),
            (-0.085, 0.23, 0.15, -1.),
            (-0.113, 0.268, 0.188, -1.),
            (-0.14, 0.28, 0.20, -1.),
            (-0.215, 0.28, 0.20, -2.),
            (-0.232, 0.28, 0.20, -2.),
            (-0.232, 0.257, 0.177, -3.),
            (-0.271, 0.243, 0.163, -3.),
            (-0.306, 0.208, 0.128, -3.),
            (-0.321, 0.158, 0.078, -3.),
        ];
        let local = |[u, h, v]: [f64; 3]| {
            [
                centre[0] + nx * u + ny * v,
                centre[1] + h,
                centre[2] - ny * u + nx * v,
            ]
        };
        let contours = rings.map(|(h, x, y, _): (f64, f64, f64, f32)| {
            let r = (y * 0.65).min(0.059);
            [
                [x - r, y],
                [-x + r, y],
                [-x, y - r],
                [-x, -y + r],
                [-x + r, -y],
                [x - r, -y],
                [x, -y + r],
                [x, y - r],
            ]
            .map(|[u, v]| local([u, h, v]))
        });
        let count = 8 * 6 * rings.len() + 6 * 36;
        self.charge(count as u64)?;
        self.reserve_poles(count)?;
        let mut tri = |a: [f64; 3], b: [f64; 3], c: [f64; 3], tag: f32| {
            let u: [f64; 3] = std::array::from_fn(|i| b[i] - a[i]);
            let v: [f64; 3] = std::array::from_fn(|i| c[i] - a[i]);
            let [x, y, z] = normalize([
                u[1] * v[2] - u[2] * v[1],
                u[2] * v[0] - u[0] * v[2],
                u[0] * v[1] - u[1] * v[0],
            ])
            .map(|n| n as f32);
            for p in [a, b, c] {
                self.out
                    .poles
                    .push([p[0] as f32, p[1] as f32, p[2] as f32, x, y, z, tag]);
            }
        };
        for i in 0..8 {
            let j = (i + 1) % 8;
            for (pair, &(_, _, _, tag)) in contours.windows(2).zip(&rings) {
                let (a, b) = (&pair[0], &pair[1]);
                tri(a[i], a[j], b[i], tag);
                tri(a[j], b[j], b[i], tag);
            }
            for (k, tag, l, r) in [(0, -2., j, i), (rings.len() - 1, -3., i, j)] {
                tri(
                    [centre[0], contours[k][0][1], centre[2]],
                    contours[k][l],
                    contours[k][r],
                    tag,
                );
            }
        }
        // Two suspension clamps and four spring clips over the lens seal.
        let mut clip = |x: f64, y: f64, z: f64, dx: f64, dy: f64, dz: f64, tag: f32| {
            let corners: [[f64; 3]; 8] = std::array::from_fn(|i| {
                local([
                    x + if i & 1 == 0 { -dx } else { dx },
                    y + if i & 2 == 0 { -dy } else { dy },
                    z + if i & 4 == 0 { -dz } else { dz },
                ])
            });
            for [a, b, c, d] in [
                [0, 2, 3, 1],
                [4, 5, 7, 6],
                [0, 4, 6, 2],
                [1, 3, 7, 5],
                [0, 1, 5, 4],
                [2, 6, 7, 3],
            ] {
                tri(corners[a], corners[b], corners[c], tag);
                tri(corners[a], corners[c], corners[d], tag);
            }
        };
        for side in [-1., 1.] {
            clip(side * 0.263, -0.01, 0., 0.023, 0.049, 0.034, -1.);
            for end in [-1., 1.] {
                clip(end * 0.155, -0.209, side * 0.2, 0.021, 0.037, 0.009, -1.);
            }
        }
        self.out.lamp_heads.try_reserve(1).map_err(|_| Error::Allocation)?;
        self.out.lamp_heads.push([centre[0], -centre[2], contours.last().unwrap()[0][1]]);
        Ok(())
    }
}

#[test]
fn paired_contacts_share_breakable_arms_and_only_fixed_spans_carry_lamps() {
    let mut source = Source {
        bounds: [0., 0., 250., 250.],
        tram: vec![
            vec![[50., 100.], [150., 100.]],
            vec![[50., 104.], [150., 104.]],
        ],
        deck_rails: None,
        outlines: vec![],
        roads: vec![],
    };
    let build = |s: &Source| {
        prepare_surveyed(
            s,
            |_, _| 200.,
            |_, _| 200.,
            || false,
            MAX_WORK,
            &[],
            &NoDecks,
            true,
        )
        .unwrap()
        .0
    };
    let poles = build(&source);
    assert!(!poles.standing.is_empty());
    assert!(
        poles
            .standing
            .iter()
            .all(|p| valid_span(&p.span) && p.span.len() == BARE + 2 * ARM)
    );
    assert!(poles.poles.iter().all(|v| v[6] >= 0.));
    assert!(poles.lamp_heads.is_empty());
    assert!(!valid_span(&(0..MAX_SPAN_VERTICES as u32)));
    assert!(
        poles
            .wires
            .chunks_exact(3)
            .all(|t| t[0] != t[1] && t[1] != t[2] && t[0] != t[2])
    );
    source.outlines = vec![
        vec![[40., 94.], [160., 94.]],
        vec![[40., 110.], [160., 110.]],
    ];
    let fixed = build(&source);
    assert!(fixed.standing.is_empty());
    let lens: Vec<_> = fixed.poles.iter().filter(|v| v[6] == -3.).collect();
    assert!(!lens.is_empty());
    assert_eq!(fixed.lamp_heads.len(), fixed.counts.spans as usize);
    for &[x,y,z] in &fixed.lamp_heads {
        assert!(lens.iter().any(|v| v[..3] == [x as f32,z as f32,-y as f32]));
    }
    assert!(
        lens.iter()
            .all(|v| v[1] > 206. && v[4] <= 0. && v.iter().all(|x| x.is_finite()))
    );
    assert!(
        fixed
            .poles
            .iter()
            .filter(|v| v[6] < 0.)
            .all(|v| (v[3] * v[3] + v[4] * v[4] + v[5] * v[5] - 1.).abs() < 1e-5)
    );
    // A centred single track must displace the lamp and its lead.
    source.tram = vec![vec![[50., 102.], [150., 102.]]];
    let single = build(&source);
    let lamps = single
        .poles
        .iter()
        .filter(|v| v[6] < 0.)
        .collect::<Vec<_>>();
    assert!(!lamps.is_empty());
    assert!(lamps.iter().all(|v| (v[2] + 102.).abs() > 1.2));
    assert_eq!(
        single.wires.len(),
        single.counts.contact_segments as usize * 12
            + single.counts.spans as usize * (BARE + ARM + LEAD)
    );
}
