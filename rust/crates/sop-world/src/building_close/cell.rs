//! Source streetFacade cellShape, in wall metres. Clipping is in geometry.rs.
use super::*;
mod loggia;
pub fn is_loggia(layer: usize) -> bool {
    matches!(layer, 28 | 122 | 123 | 125)
}
pub type V = [f64; 2];
#[derive(Clone, Copy, Debug)]
pub struct P {
    pub x: f64,
    pub y: f64,
    pub z: f64,
    pub light: f64,
    pub word: Option<f64>,
    /// A place on the shop art sheet, for lettering that isn't one of the trade words.
    pub uv: Option<V>,
    /// Detail x and w for the shaders, instead of the layer and depth.
    pub code: Option<[f64; 2]>,
}
impl P {
    pub fn new(x: f64, y: f64, z: f64) -> Self {
        Self {
            x,
            y,
            z,
            light: 1.,
            word: None,
            uv: None,
            code: None,
        }
    }
    pub fn shifted(mut self, x: f64, y: f64) -> Self {
        self.x += x;
        self.y += y;
        self
    }
}
#[derive(Clone)]
pub struct Tri {
    pub p: [P; 3],
    pub ao: f64,
    pub kind: i32,
    pub flight: Option<usize>,
}
pub fn cross(a: V, b: V) -> f64 {
    a[0] * b[1] - a[1] * b[0]
}
pub fn rect(l: f64, b: f64, r: f64, t: f64) -> Vec<V> {
    vec![[l, b], [r, b], [r, t], [l, t]]
}
pub fn outline(l: f64, b: f64, r: f64, t: f64, rise: f64, oval: bool) -> Vec<V> {
    if oval {
        return (0..20)
            .map(|i| {
                let a = i as f64 * std::f64::consts::PI / 10.;
                [
                    (l + r) * 0.5 + (r - l) * 0.5 * a.cos(),
                    (b + t) * 0.5 + (t - b) * 0.5 * a.sin(),
                ]
            })
            .collect();
    }
    if rise == 0. {
        return rect(l, b, r, t);
    }
    let mut v = vec![[l, b], [r, b]];
    for i in 0..=10 {
        let a = i as f64 * std::f64::consts::PI / 10.;
        v.push([
            (l + r) * 0.5 + a.cos() * (r - l) * 0.5,
            t - rise + a.sin() * rise,
        ]);
    }
    v
}
pub fn house_door(layer: usize) -> bool {
    tables().f_door.contains(&layer) && !tables().shopfronts.contains(&layer) && layer != 19
}
#[derive(Default)]
pub struct Shape {
    pub tris: Vec<Tri>,
}
impl Shape {
    pub fn tri(&mut self, a: P, b: P, c: P, ao: f64, kind: i32) {
        self.tris.push(Tri {
            p: [a, b, c],
            ao,
            kind,
            flight: None,
        });
    }
    pub fn quad(&mut self, p: [P; 4], ao: f64, kind: i32, both: bool) {
        self.tri(p[0], p[1], p[2], ao, kind);
        self.tri(p[0], p[2], p[3], ao, kind);
        if both {
            self.tri(p[0], p[2], p[1], ao, kind);
            self.tri(p[0], p[3], p[2], ao, kind);
        }
    }
    pub fn ring(&mut self, outer: &[V], inner: &[V], a: f64, b: f64, ao: f64, kind: i32) {
        for i in 0..outer.len() {
            let j = (i + 1) % outer.len();
            self.quad(
                [
                    P::new(outer[i][0], outer[i][1], a),
                    P::new(outer[j][0], outer[j][1], a),
                    P::new(inner[j][0], inner[j][1], b),
                    P::new(inner[i][0], inner[i][1], b),
                ],
                ao,
                kind,
                false,
            );
        }
    }
    pub fn fill(
        &mut self,
        outer: &[V],
        holes: &[Vec<V>],
        depth: f64,
        ao: f64,
        kind: i32,
    ) -> Result<()> {
        let mut points = outer.to_vec();
        let mut offsets = Vec::new();
        for h in holes {
            offsets.push(points.len());
            points.extend_from_slice(h);
        }
        let flat = points.iter().flatten().copied().collect::<Vec<_>>();
        for t in earcutr::earcut(&flat, &offsets, 2)?.as_chunks::<3>().0 {
            let p = t.map(|i| P::new(points[i][0], points[i][1], depth));
            self.tri(p[0], p[1], p[2], ao, kind);
        }
        Ok(())
    }
    pub fn board(
        &mut self,
        lo: f64,
        low: f64,
        hi: f64,
        high: f64,
        depth: f64,
        sign: bool,
    ) -> Result<()> {
        let f = rect(lo, low, hi, high);
        self.ring(&f, &f, 0.001, depth, 0.94, 11);
        if sign {
            let mut p = f
                .iter()
                .map(|p| P::new(p[0], p[1], depth))
                .collect::<Vec<_>>();
            p[0].light = 0.;
            p[1].light = 0.;
            self.quad(p.try_into().unwrap(), 1., 13, false);
        } else {
            self.fill(&f, &[], depth, 1., 11)?;
        }
        Ok(())
    }
    pub fn course(
        &mut self,
        profile: &[V],
        interruptions: &[[f64; 4]],
        bay: f64,
        kind: i32,
        light: Option<&[f64]>,
    ) {
        let mut spans = vec![[0., bay]];
        for &[l, r, b, t] in interruptions {
            if profile[0][0] >= t || profile.last().unwrap()[0] <= b {
                continue;
            }
            spans = spans
                .into_iter()
                .flat_map(|[a, c]| {
                    if c <= l || a >= r {
                        vec![[a, c]]
                    } else {
                        [[a, l.min(c)], [r.max(a), c]]
                            .into_iter()
                            .filter(|[x, y]| *y > *x + 0.001)
                            .collect()
                    }
                })
                .collect();
        }
        for [a, b] in spans {
            for i in 1..profile.len() {
                let [y, z] = profile[i - 1];
                let [h, d] = profile[i];
                let mut p = [
                    P::new(a, y, z),
                    P::new(b, y, z),
                    P::new(b, h, d),
                    P::new(a, h, d),
                ];
                if let Some(l) = light {
                    p[0].light = l[i - 1];
                    p[1].light = l[i - 1];
                    p[2].light = l[i];
                    p[3].light = l[i];
                }
                self.quad(p, 1., kind, false);
            }
        }
    }
}
pub fn shape(
    layer: usize,
    bay: f64,
    storey: f64,
    mw: f64,
    upper: bool,
    style: usize,
    awning: bool,
) -> Result<Shape> {
    ensure!(style <= 4, "Source facade style domain");
    if is_loggia(layer) {
        return loggia::shape(layer, bay, storey, mw);
    }
    let data = tables();
    let regions = data.openings.get(layer).context("Source opening layer")?;
    let mut s = Shape::default();
    let mut holes = Vec::new();
    let mut interruptions = Vec::new();
    let mut shaded = Vec::<[f64; 6]>::new();
    for (opening, region) in regions.iter().enumerate() {
        ensure!(
            region.len() >= 5 && (region.len() - 5).is_multiple_of(4),
            "authored opening profile"
        );
        let [x0, y0, x1, y1, arch] = region[..5].try_into().unwrap();
        let l = (bay - mw) * 0.5 + mw * x0 / 256.;
        let r = (bay - mw) * 0.5 + mw * x1 / 256.;
        let b = (1. - y1 / 512.) * storey;
        let t = (1. - y0 / 512.) * storey;
        let doorway = !upper && t - b > storey * 0.49 && b < storey * 0.22;
        let inset = if doorway {
            if arch > 0. && style <= 1 { 0.39 } else { 0.255 }
        } else if upper {
            0.145
        } else if t - b < 1.15 {
            0.112
        } else {
            0.175
        };
        let pad = (if style <= 1 { 0.086f64 } else { 0.052 })
            .min(l * 0.75)
            .min((bay - r) * 0.75)
            .min(b * 0.72)
            .min((storey - t) * 0.72);
        if pad < 0.002 {
            continue;
        }
        let oval = layer == 26;
        let rise = arch / 512. * storey;
        let outer = outline(
            l - pad,
            b - pad,
            r + pad,
            t + pad,
            if rise != 0. { rise + pad } else { 0. },
            oval,
        );
        let bead = outline(
            l - pad * 0.77,
            b - pad * 0.77,
            r + pad * 0.77,
            t + pad * 0.77,
            if rise != 0. { rise + pad * 0.77 } else { 0. },
            oval,
        );
        let lip = outline(l, b, r, t, rise, oval);
        holes.push(outer.clone());
        interruptions.push([l - pad, r + pad, b - pad, t + pad]);
        if !doorway && !oval && b - pad > 0.12 {
            let sill = rect(l - pad, b - pad, r + pad, b - 0.006);
            let depth = if style <= 1 { 0.115 } else { 0.075 };
            let material = if style == 3 { 15 } else { 3 };
            s.ring(&sill, &sill, 0.002, depth, 0.94, material);
            s.fill(&sill, &[], depth, 1., material)?;
            shaded.push([l - pad, r + pad, b - pad, 0.5, 0.5, 0.09]);
        }
        let projection = if style <= 1 { 0.047 } else { 0.022 };
        s.ring(&outer, &bead, 0., projection * 0.88, 0.94, 0);
        s.ring(&bead, &lip, projection * 0.88, projection, 1., 0);
        let inner = outline(l + 0.014, b + 0.010, r - 0.014, t - 0.014, rise, oval);
        s.ring(
            &lip,
            &inner,
            projection,
            -inset,
            0.75,
            if style == 3 { 14 } else { 2 },
        );
        let glass = if !upper && data.shopfronts.contains(&layer) {
            9
        } else {
            1
        };
        let mut panes = Vec::<Vec<V>>::new();
        for light in region[5..].as_chunks::<4>().0 {
            let [lx, ty, rx, by] = *light;
            let x = |q: f64| (bay - mw) * 0.5 + mw * q / 256.;
            let pane = rect(
                x(lx),
                (1. - by / 512.) * storey,
                x(rx),
                (1. - ty / 512.) * storey,
            );
            if !pane.iter().all(|p| {
                inner.iter().enumerate().all(|(i, a)| {
                    let b = inner[(i + 1) % inner.len()];
                    cross([b[0] - a[0], b[1] - a[1]], [p[0] - a[0], p[1] - a[1]]) > 0.00001
                })
            }) {
                continue;
            }
            if panes.iter().any(|p| {
                pane[0][0] < p[2][0]
                    && pane[2][0] > p[0][0]
                    && pane[0][1] < p[2][1]
                    && pane[2][1] > p[0][1]
            }) {
                continue;
            }
            s.ring(&pane, &pane, -inset, -inset - 0.038, 0.80, 0);
            s.fill(
                &pane,
                &[],
                -inset - 0.038,
                0.94,
                if upper { -1 } else { glass },
            )?;
            panes.push(pane);
        }
        let timber = [
            8, 9, 18, 19, 34, 42, 44, 45, 56, 57, 67, 69, 79, 82, 90, 93, 105, 114, 117, 130, 138,
            141, 143,
        ]
        .contains(&layer);
        let barred = [10, 21, 22, 54, 55, 68, 92, 116, 140].contains(&layer) && panes.is_empty();
        if barred {
            let width = r - l;
            let center = (r + l) * 0.5;
            let bars = ((width / 0.175 + 0.5).floor() as usize).max(3);
            for j in 1..=bars {
                let x = l + j as f64 * width / (bars + 1) as f64;
                let top = t - rise
                    + rise * (1. - ((x - center) / (width * 0.5)).powi(2)).max(0.).sqrt()
                    - 0.006;
                for k in 0..6 {
                    let at =
                        |a: f64, y: f64| P::new(x + a.cos() * 0.008, y, -0.028 + a.sin() * 0.008);
                    let a = k as f64 * std::f64::consts::PI / 3.;
                    let c = (k + 1) as f64 * std::f64::consts::PI / 3.;
                    s.quad([at(a, b), at(a, top), at(c, top), at(c, b)], 1., 8, false);
                }
            }
            let rows: &[f64] = if t - b > 0.95 { &[0.27, 0.67] } else { &[0.48] };
            for y in rows {
                let f = rect(
                    l + 0.008,
                    b + y * (t - b) - 0.010,
                    r - 0.008,
                    b + y * (t - b) + 0.010,
                );
                s.ring(&f, &f, -0.032, -0.016, 1., 8);
                s.fill(&f, &[], -0.016, 1., 8)?;
            }
        }
        let back = if barred {
            7
        } else if !panes.is_empty() || timber {
            5
        } else {
            glass
        };
        s.fill(
            &inner,
            &panes,
            -inset,
            0.92,
            if panes.is_empty() && [96, 107].contains(&layer) {
                -1
            } else {
                back
            },
        )?;
        if glass == 9 && rise == 0. && !oval && r - l > 1.25 && t > 2.45 {
            let side = 0.105f64.min(l * 0.7).min((bay - r) * 0.7);
            let head = (storey - 0.32).min(t + 0.31);
            if head > t + 0.10 && side > 0.03 {
                s.board(l - side, b, l, t, 0.066, false)?;
                s.board(r, b, r + side, t, 0.066, false)?;
                s.board(l - side, t, r + side, head, 0.078, true)?;
                s.board(
                    l - side - 0.016,
                    head,
                    r + side + 0.016,
                    head + 0.034,
                    0.105,
                    false,
                )?;
                if awning && t - 0.51 > 2.24 {
                    let lo = l - side;
                    let hi = r + side;
                    let reach = 0.94f64.min((hi - lo) * 0.42);
                    for [y, z, h, d, ao] in [
                        [t, 0.09, t - 0.32, reach, 1.],
                        [t - 0.32, reach, t - 0.45, reach, 0.94],
                    ] {
                        let p = [
                            P::new(lo, y, z),
                            P::new(hi, y, z),
                            P::new(hi, h, d),
                            P::new(lo, h, d),
                        ];
                        s.tri(p[0], p[2], p[1], ao, 12);
                        s.tri(p[0], p[3], p[2], ao, 12);
                        s.tri(p[0], p[1], p[2], 0.73, 12);
                        s.tri(p[0], p[2], p[3], 0.73, 12);
                    }
                    for x in [lo + 0.09, hi - 0.09] {
                        let arm = |o: f64| {
                            [
                                P::new(x + o, t - 0.51, 0.055),
                                P::new(x + o, t - 0.35, reach - 0.025),
                                P::new(x + o, t - 0.323, reach - 0.025),
                                P::new(x + o, t - 0.48, 0.055),
                            ]
                        };
                        let a = arm(-0.014);
                        let b = arm(0.014);
                        s.quad(a, 1., 8, false);
                        s.tri(b[2], b[1], b[0], 1., 8);
                        s.tri(b[3], b[2], b[0], 1., 8);
                        for i in 0..4 {
                            let j = (i + 1) % 4;
                            s.quad([a[i], b[i], b[j], a[j]], 1., 8, false);
                        }
                    }
                }
            }
        }
        if rise > 0.12 && !oval && style <= 1 {
            let cx = (l + r) * 0.5;
            let cy = t - rise;
            let rx = (r - l) * 0.5;
            for j in 0..9 {
                let thick = ((r - l) * 0.18).min(if j == 4 { 0.238 } else { 0.16 });
                let depth = if j == 4 { 0.105 } else { 0.067 };
                let arc = |k: f64, out: bool| {
                    let a = (j as f64 + 0.025 + k * 0.95) * std::f64::consts::PI / 9.;
                    [
                        cx + a.cos() * (rx + if out { thick } else { 0.026 }),
                        cy + a.sin() * (rise + if out { thick } else { 0.026 }),
                    ]
                };
                let f = vec![
                    arc(0., false),
                    arc(0., true),
                    arc(0.5, true),
                    arc(1., true),
                    arc(1., false),
                    arc(0.5, false),
                ];
                s.ring(&f, &f, 0.002, depth, 0.94, 3);
                s.fill(&f, &[], depth, 1., 3)?;
            }
        }
        if doorway && b > 0.045 && b < 0.66 {
            let first_flight = s.tris.len();
            let lo = l - pad;
            let hi = r + pad;
            let risers = (b / 0.182).ceil() as usize;
            let rise = b / risers as f64;
            let front = 0.15 + (risers - 1) as f64 * 0.215;
            let mut section = vec![[0.003, 0.004], [0.003, front - 0.014]];
            for step in 0..risers {
                let h = (step + 1) as f64 * rise;
                let e = front - step as f64 * 0.215;
                section.extend([
                    [h - 0.025, e - 0.014],
                    [h - 0.021, e],
                    [h - 0.008, e],
                    [h, e - 0.012],
                    [
                        h,
                        if step == risers - 1 {
                            -inset + 0.003
                        } else {
                            e - 0.215 - 0.014
                        },
                    ],
                ]);
            }
            for i in 1..section.len() {
                let [y, z] = section[i - 1];
                let [h, d] = section[i];
                let ao = if h == y {
                    1.
                } else if d > z {
                    0.66
                } else {
                    0.89
                };
                s.quad(
                    [
                        P::new(lo, y, z),
                        P::new(hi, y, z),
                        P::new(hi, h, d),
                        P::new(lo, h, d),
                    ],
                    ao,
                    3,
                    false,
                );
            }
            for step in 0..risers {
                let low = step as f64 * rise;
                let high = low + rise;
                let edge = front - step as f64 * 0.215 - 0.012;
                for x in [lo, hi] {
                    let mut f = [
                        P::new(x, low, 0.002),
                        P::new(x, low, edge),
                        P::new(x, high, edge),
                        P::new(x, high, 0.002),
                    ];
                    if x == hi {
                        f.reverse();
                    }
                    s.quad(f, 0.83, 3, false);
                }
            }
            for tri in &mut s.tris[first_flight..] {
                tri.flight = Some(opening);
            }
        }
        if doorway && timber && panes.is_empty() && r - l > 1.28 {
            let middle = (l + r) * 0.5;
            let f = rect(middle - 0.027, b + 0.021, middle + 0.027, t - rise - 0.036);
            s.ring(&f, &f, -inset, -inset + 0.027, 0.84, 5);
            s.fill(&f, &[], -inset + 0.027, 0.98, 5)?;
            for [lo, hi] in [[l + 0.046, middle - 0.031], [middle + 0.031, r - 0.046]] {
                let f = rect(lo, b + 0.038, hi, b + 0.145);
                s.ring(&f, &f, -inset, -inset + 0.021, 0.82, 5);
                s.fill(&f, &[], -inset + 0.021, 0.96, 5)?;
            }
        }
        if doorway && [8, 18, 56, 57, 67, 69, 79, 82, 90, 93, 114, 138, 141, 143].contains(&layer) {
            let hx = (l + r) * 0.5 + 0.051;
            let hy = b + 1.03f64.min((t - b) * 0.42);
            let f = outline(hx - 0.027, hy - 0.081, hx + 0.027, hy + 0.081, 0.018, false);
            s.ring(&f, &f, -inset, -inset + 0.009, 1., 6);
            s.fill(&f, &[], -inset + 0.009, 1., 6)?;
            let f = rect(hx - 0.012, hy + 0.018, hx + 0.096, hy + 0.040);
            s.ring(&f, &f, -inset + 0.034, -inset + 0.050, 1., 6);
            s.fill(&f, &[], -inset + 0.050, 1., 6)?;
            let f = rect(hx - 0.011, hy + 0.014, hx + 0.014, hy + 0.043);
            s.ring(&f, &f, -inset + 0.009, -inset + 0.039, 1., 6);
        }
        if doorway && house_door(layer) {
            let reach = if rise > 0.12 && style <= 1 { 0.19 } else { pad };
            let x0 = r + reach + 0.05;
            let x1 = x0 + 0.13;
            let top = 1.17 + 0.34;
            if x1 + 0.02 < bay {
                let f = rect(x0, 1.17, x1, top);
                s.ring(&f, &f, 0.001, 0.016, 0.9, 15);
                s.fill(&f, &[], 0.016, 1., 15)?;
                s.fill(
                    &rect(x0 + 0.022, top - 0.062, x1 - 0.022, top - 0.022),
                    &[],
                    0.0165,
                    1.,
                    8,
                )?;
                let rows = ((storey * 1.6 + 0.5).floor() as usize).clamp(3, 8);
                let step = (0.34 - 0.10) / rows as f64;
                for i in 0..rows {
                    let y = 1.17 + 0.026 + i as f64 * step;
                    s.fill(
                        &rect(x0 + 0.014, y, x1 - 0.040, y + step * 0.62),
                        &[],
                        0.0165,
                        1.,
                        -2,
                    )?;
                    let f = rect(x1 - 0.032, y + step * 0.08, x1 - 0.014, y + step * 0.56);
                    s.ring(&f, &f, 0.016, 0.022, 0.85, 8);
                    s.fill(&f, &[], 0.022, 1., 8)?;
                }
            }
        }
    }
    s.fill(&rect(0., 0., bay, storey), &holes, 0., 1., 0)?;
    if upper {
        let mut cap = tables().caps[layer]
            .iter()
            .map(|[x, y]| [(bay - mw) * 0.5 + x / 256. * mw, (1. - y / 512.) * storey])
            .collect::<Vec<_>>();
        if !cap.is_empty() {
            let area = cap
                .iter()
                .enumerate()
                .map(|(i, a)| {
                    let b = cap[(i + 1) % cap.len()];
                    a[0] * b[1] - b[0] * a[1]
                })
                .sum::<f64>();
            if area < 0. {
                cap.reverse();
            }
            s.ring(&cap, &cap, 0., 0.118, 0.91, 2);
            s.fill(&cap, &[], 0.118, 1., 0)?;
        }
    }
    if !upper && style == 3 {
        s.course(
            &[[0.01, 0.002], [0.025, 0.035], [0.33, 0.035], [0.35, 0.002]],
            &interruptions,
            bay,
            4,
            None,
        );
    } else if !upper {
        s.course(
            &[
                [0.01, 0.002],
                [0.04, 0.057],
                [0.47, 0.057],
                [0.50, 0.071],
                [0.54, 0.071],
                [0.57, 0.003],
            ],
            &interruptions,
            bay,
            4,
            None,
        );
        let e = storey - 0.025;
        let profile: &[[f64; 2]] = if style < 2 {
            &[
                [e - 0.25, 0.003],
                [e - 0.23, 0.045],
                [e - 0.15, 0.050],
                [e - 0.12, 0.10],
                [e - 0.074, 0.12],
                [e - 0.052, 0.16],
                [e - 0.019, 0.16],
                [e, 0.003],
            ]
        } else {
            &[
                [e - 0.105, 0.003],
                [e - 0.096, 0.054],
                [e - 0.018, 0.054],
                [e, 0.003],
            ]
        };
        s.course(profile, &interruptions, bay, 3, None);
        s.course(
            &[
                [e - if style < 2 { 0.25 } else { 0.105 } - 0.6, 0.006],
                [e - if style < 2 { 0.25 } else { 0.105 }, 0.006],
            ],
            &interruptions,
            bay,
            0,
            Some(&[1., 0.5]),
        );
    }
    for [lo, hi, top, drop, dark, feather] in shaded {
        let mut bottom = 0f64.max(top - drop);
        for [l, r, _, t] in &interruptions {
            if *t <= top + 0.001 && *r > lo - feather && *l < hi + feather {
                bottom = bottom.max(t + 0.01);
            }
        }
        if top - bottom < 0.06 {
            continue;
        }
        let fade = 1. - (1. - dark) * ((top - bottom) / drop).min(1.);
        let xs = [lo - feather, lo, hi, hi + feather].map(|x| x.clamp(0., bay));
        for i in 0..3 {
            let a = P::new(xs[i], bottom, 0.006);
            let b = P::new(xs[i + 1], bottom, 0.006);
            let mut c = P::new(xs[i + 1], top, 0.006);
            let mut d = P::new(xs[i], top, 0.006);
            c.light = if i < 2 { fade } else { 1. };
            d.light = if i > 0 { fade } else { 1. };
            s.quad([a, b, c, d], 1., 0, false);
        }
    }
    if layer == 113 {
        // Source cast balcony, including both wall-return cheeks and the
        // genuinely open paired slots in its rounded parapet.
        let half = mw * 0.47;
        let centre = bay * 0.5;
        let reach = 0.82;
        let contour = |inset: f64| {
            let radius = 0.23 - inset;
            let edge = half - inset;
            let front = reach - inset;
            let mut points = vec![[centre - edge, 0.]];
            for side in [-1., 1.] {
                for i in 0..=4 {
                    let a =
                        (if side == -1. { i } else { 4 - i }) as f64 * std::f64::consts::PI / 8.;
                    points.push([
                        centre + side * (edge - radius + radius * a.cos()),
                        front - radius + radius * a.sin(),
                    ]);
                }
            }
            points.push([centre + edge, 0.]);
            points
        };
        let outside = contour(0.);
        let inside = contour(0.09);
        let deck = storey * 28. / 512.;
        let top = storey * 176. / 512.;
        let at = |p: V, y| P::new(p[0], y, p[1]);
        for i in 1..outside.len() {
            let (a, b, c, d) = (outside[i - 1], outside[i], inside[i], inside[i - 1]);
            s.quad(
                [
                    at(a, deck - 0.12),
                    at(b, deck - 0.12),
                    at(b, deck),
                    at(a, deck),
                ],
                1.,
                3,
                false,
            );
            if (a[1] - reach).abs() < 0.001 && (b[1] - reach).abs() < 0.001 {
                let low = deck + (top - deck) * 0.13;
                let high = deck + (top - deck) * 0.24;
                let cuts = [0.08, 0.43, 0.57, 0.92].map(|u| a[0] + (b[0] - a[0]) * u);
                let face = rect(a[0], deck, b[0], top);
                let slots = [
                    rect(cuts[0], low, cuts[1], high),
                    rect(cuts[2], low, cuts[3], high),
                ];
                s.fill(&face, &slots, reach, 1., 10)?;
                let start = s.tris.len();
                s.fill(&face, &slots, reach - 0.09, 0.84, 10)?;
                for t in &mut s.tris[start..] {
                    t.p.swap(0, 1);
                }
                for slot in slots {
                    s.ring(&slot, &slot, reach, reach - 0.09, 0.76, 10);
                }
            } else {
                s.quad(
                    [at(a, deck), at(b, deck), at(b, top), at(a, top)],
                    1.,
                    10,
                    false,
                );
                s.quad(
                    [at(c, deck), at(d, deck), at(d, top), at(c, top)],
                    1.,
                    10,
                    false,
                );
            }
            s.quad(
                [at(a, top), at(b, top), at(c, top), at(d, top)],
                1.,
                3,
                false,
            );
            s.tri(P::new(centre, deck, 0.), at(a, deck), at(b, deck), 1., 3);
            s.tri(
                P::new(centre, deck - 0.12, 0.),
                at(b, deck - 0.12),
                at(a, deck - 0.12),
                0.8,
                10,
            );
        }
    }
    ensure!(s.tris.len() <= 8192, "authored cell shape scratch bound");
    Ok(s)
}
