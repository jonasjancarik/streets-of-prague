//! Source streetPlates.ts panel, bands, corner folds, bolts and whole caption.
use super::*;
fn clip(p: Vec<[f64; 2]>, axis: usize, edge: f64, upper: bool) -> Vec<[f64; 2]> {
    half(p, |p| {
        if upper {
            edge - p[axis]
        } else {
            p[axis] - edge
        }
    })
}
fn half(p: Vec<[f64; 2]>, d: impl Fn([f64; 2]) -> f64) -> Vec<[f64; 2]> {
    if p.is_empty() {
        return p;
    }
    let mut last = *p.last().unwrap();
    let mut a = d(last);
    let mut out = Vec::new();
    for q in p {
        let b = d(q);
        if (a >= 0.) != (b >= 0.) {
            let t = a / (a - b);
            out.push(std::array::from_fn(|k| last[k] + (q[k] - last[k]) * t));
        }
        if b >= 0. {
            out.push(q);
        }
        last = q;
        a = b;
    }
    out
}
fn height(x: f64, y: f64) -> f64 {
    let fx = (x * 12. / 512.).clamp(0., 12.);
    let fy = (y * 6. / 256.).clamp(0., 6.);
    let ix = (fx.floor() as usize).min(11);
    let iy = (fy.floor() as usize).min(5);
    let u = fx - ix as f64;
    let v = fy - iy as f64;
    let z = |x: usize, y: usize| {
        let a = x as f64 / 6. - 1.;
        let b = 1. - y as f64 / 3.;
        0.007 + 0.014 * (1. - a.powi(4)) * (1. - b.powi(4))
    };
    if u + v <= 1. {
        z(ix, iy) + u * (z(ix + 1, iy) - z(ix, iy)) + v * (z(ix, iy + 1) - z(ix, iy))
    } else {
        z(ix + 1, iy + 1)
            + (1. - u) * (z(ix, iy + 1) - z(ix + 1, iy + 1))
            + (1. - v) * (z(ix + 1, iy) - z(ix + 1, iy + 1))
    }
}
impl Draw {
    fn street_tri(
        &mut self,
        mut tri: [[f64; 2]; 3],
        at: DVec3,
        n: DVec3,
        right: DVec3,
        layer: f64,
        paint: u32,
    ) -> Result<()> {
        if (tri[1][0] - tri[0][0]) * (tri[2][1] - tri[0][1])
            - (tri[1][1] - tri[0][1]) * (tri[2][0] - tri[0][0])
            > 0.
        {
            tri.swap(1, 2);
        }
        ensure!(
            self.vertices.len() - self.panel_start + 3 <= 32768,
            "complete painted street vertex cap"
        );
        for [x, y] in tri {
            let u = (x - 256.) / 256.;
            let v = (128. - y) / 128.;
            let z = height(x, y);
            let dx = -0.14 * u.powi(3) * (1. - v.powi(4));
            let dy = -0.28 * v.powi(3) * (1. - u.powi(4));
            let normal = (n - right * dx - DVec3::Y * dy).normalize();
            self.vertices.push(PaintVertex {
                position: (at
                    + right * ((x / 512. - 0.5) * 0.8)
                    + DVec3::Y * ((0.5 - y / 256.) * 0.4)
                    + n * (z + layer))
                    .to_array()
                    .map(|v| v as f32),
                normal: normal.to_array().map(|v| v as f32),
                color: color(paint),
            });
        }
        self.work += 3;
        Ok(())
    }
    fn street_poly(
        &mut self,
        p: &[[f64; 2]],
        at: DVec3,
        n: DVec3,
        right: DVec3,
        layer: f64,
        paint: u32,
    ) -> Result<()> {
        // The actual Source12x6 bowed panel grid also bounds colored surface cuts.
        // Most letter triangles occupy a single cell. Reject only cells
        // strictly outside the polygon bounds. Keep shared edges and the
        // original x/y order, including both halves of every surviving cell.
        let cells = |axis: usize, n: usize, extent: f64| {
            #[cfg(test)]
            if self.scan_all_cells { return 0..n; }
            let mut lo = f64::INFINITY;
            let mut hi = f64::NEG_INFINITY;
            for v in p {
                lo = lo.min(v[axis]);
                hi = hi.max(v[axis]);
            }
            let edge = |i: usize| i as f64 * extent / n as f64;
            let start = (0..n).find(|&i| edge(i + 1) >= lo).unwrap_or(n);
            let end = (start..n).find(|&i| edge(i) > hi).unwrap_or(n);
            start..end
        };
        let xs = cells(0,12,512.);
        let ys = cells(1,6,256.);
        self.work += 2*p.len() + 18;
        for x in xs {
            for y in ys.clone() {
                let mut q = p.to_vec();
                for (axis, edge, upper) in [
                    (0, x as f64 * 512. / 12., false),
                    (0, (x + 1) as f64 * 512. / 12., true),
                    (1, y as f64 * 256. / 6., false),
                    (1, (y + 1) as f64 * 256. / 6., true),
                ] {
                    self.work += q.len();
                    q = clip(q, axis, edge, upper);
                }
                if q.len() < 3 {
                    continue;
                }
                for upper in [false, true] {
                    let q = half(q.clone(), |p| {
                        let d = (p[0] * 12. / 512. - x as f64) + (p[1] * 6. / 256. - y as f64) - 1.;
                        if upper { d } else { -d }
                    });
                    if q.len() < 3 {
                        continue;
                    }
                    let flat = q.iter().flatten().copied().collect::<Vec<_>>();
                    for t in earcutr::earcut(&flat, &[], 2)?.as_chunks::<3>().0 {
                        self.street_tri(t.map(|i| q[i]), at, n, right, layer, paint)?;
                    }
                }
            }
        }
        Ok(())
    }
    fn street_rect(
        &mut self,
        box_: [f64; 4],
        at: DVec3,
        n: DVec3,
        right: DVec3,
        layer: f64,
        paint: u32,
    ) -> Result<()> {
        let [x, y, r, b] = box_;
        self.street_poly(
            &[[x, y], [r, y], [r, b], [x, b]],
            at,
            n,
            right,
            layer,
            paint,
        )
    }
    pub(super) fn street_panel(
        &mut self,
        at: DVec3,
        n: DVec3,
        right: DVec3,
        art: &Artwork,
    ) -> Result<()> {
        // Pay the existing per-panel input guard separately. All offers
        // together still pass the wall vertex, work and peak byte gates.
        self.panel_start = self.vertices.len();
        let layer = paint_layer_step(at, n, 0.00005);
        self.street_rect([0., 0., 512., 256.], at, n, right, 0., 0x172549)?;
        self.street_rect([5., 5., 507., 251.], at, n, right, layer, 0xeee9de)?;
        self.street_rect([21., 21., 491., 235.], at, n, right, 2. * layer, 0xa52b24)?;
        for b in [
            [10., 10., 502., 14.],
            [10., 242., 502., 246.],
            [10., 14., 14., 242.],
            [498., 14., 502., 242.],
        ] {
            self.street_rect(b, at, n, right, 3. * layer, 0x24345a)?;
        }
        for flipx in [false, true] {
            for flipy in [false, true] {
                let point = |[x, y]: [f64; 2]| {
                    [
                        if flipx { 512. - x } else { x },
                        if flipy { 256. - y } else { y },
                    ]
                };
                let p = [
                    [0., 0.],
                    [64., 16.],
                    [54., 27.],
                    [27., 27.],
                    [27., 54.],
                    [16., 64.],
                ]
                .map(point);
                self.street_poly(&p, at, n, right, 4. * layer, 0xeee9de)?;
                for b in [[7., 17., 53., 21.], [17., 7., 21., 53.]] {
                    let [x, y, r, b] = b;
                    let p = [[x, y], [r, y], [r, b], [x, b]].map(point);
                    self.street_poly(&p, at, n, right, 5. * layer, 0x24345a)?;
                }
            }
        }
        for tri in art.triangulate()? {
            self.street_poly(&tri, at, n, right, 6. * layer, 0xfff5e7)?;
        }
        for x in [14., 498.] {
            for y in [15., 241.] {
                let points = (0..16)
                    .map(|i| {
                        let a = i as f64 * std::f64::consts::TAU / 16.;
                        [x + 4. * a.cos(), y + 4. * a.sin()]
                    })
                    .collect::<Vec<_>>();
                self.street_poly(&points, at, n, right, 7. * layer, 0x483d39)?;
                self.street_rect(
                    [x - 2., y - 2., x + 1., y - 1.],
                    at,
                    n,
                    right,
                    8. * layer,
                    0xad9b86,
                )?;
            }
        }
        self.work += art.contours.iter().map(Vec::len).sum::<usize>() * art.contours.len();
        ensure!(self.work <= WORK, "whole Source street panel work");
        Ok(())
    }
}
