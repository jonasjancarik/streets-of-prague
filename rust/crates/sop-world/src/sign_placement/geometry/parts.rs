// Source SignParts and fixed Three.js r187 primitive stages. Three-derived
// arithmetic/topology is MIT, copyright 2010-2026 Three.js Authors; retained
// notice: rust/third_party/three/LICENSE. No generic renderer is introduced.
use super::{Budget, Error, GeometryLimits, MeshArrays, math};
#[derive(Clone, Copy)]
pub(super) enum Color {
    Grey,
    Back,
    White,
    Footing,
}
pub(super) struct Palette([[f64; 3]; 4]);
impl Palette {
    pub fn new() -> Self {
        Self([
            math::linear(0x8e9394),
            math::linear(0x9b9e9d),
            math::linear(0xffffff),
            math::linear(0x9b9a94),
        ])
    }
    fn get(&self, c: Color) -> [f64; 3] {
        self.0[c as usize]
    }
}
#[derive(Default, Clone, Copy, Debug)]
pub(super) struct Counts {
    pub vertices: usize,
    pub parts: usize,
    pub mounts: usize,
    pub primitives: usize,
}
pub(super) struct Parts<'a, 'b, 'c> {
    out: Option<&'a mut MeshArrays>,
    b: &'a mut Budget<'c>,
    limits: GeometryLimits,
    counts: &'a mut Counts,
    white: [f64; 2],
    matrix: math::Matrix,
    normal: [f64; 9],
    palette: &'b Palette,
}
impl<'a, 'b, 'c> Parts<'a, 'b, 'c> {
    pub fn new(
        out: Option<&'a mut MeshArrays>,
        b: &'a mut Budget<'c>,
        limits: GeometryLimits,
        counts: &'a mut Counts,
        white: [f64; 2],
        matrix: math::Matrix,
        palette: &'b Palette,
    ) -> Result<Self, Error> {
        b.take(0)?;
        let normal = math::normal_matrix(&matrix);
        Ok(Self {
            out,
            b,
            limits,
            counts,
            white,
            matrix,
            normal,
            palette,
        })
    }
    fn primitive(&mut self, n: usize) -> Result<bool, Error> {
        self.b.take(n + 1)?;
        self.counts.vertices = self.counts.vertices.checked_add(n).ok_or(Error::Limit)?;
        self.counts.primitives = self.counts.primitives.checked_add(1).ok_or(Error::Limit)?;
        if self.counts.vertices > self.limits.vertices
            || self.counts.primitives > self.limits.primitives
        {
            return Err(Error::Limit);
        }
        Ok(self.out.is_some())
    }
    fn vertex(
        &mut self,
        p: [f64; 3],
        n: [f64; 3],
        uv: [f64; 2],
        color: [f64; 3],
    ) -> Result<(), Error> {
        self.b.take(0)?;
        let Some(out) = self.out.as_deref_mut() else {
            return Ok(());
        };
        if out.position.len() >= out.position.capacity() {
            return Err(Error::Invalid);
        }
        out.position
            .push(math::point(math::rounded(p), &self.matrix).map(|n| n as f32));
        out.normal
            .push(math::normal(math::rounded(n), &self.normal).map(|n| n as f32));
        out.uv.push(uv.map(|n| n as f32));
        out.color.push(color.map(|n| n as f32));
        Ok(())
    }
    fn tri(
        &mut self,
        p: [[f64; 3]; 3],
        n: [f64; 3],
        uv: Option<[[f64; 2]; 3]>,
        c: Color,
    ) -> Result<(), Error> {
        let color = self.palette.get(c);
        for k in 0..3 {
            self.vertex(p[k], n, uv.map_or(self.white, |uv| uv[k]), color)?;
        }
        Ok(())
    }
    fn quad(&mut self, p: [[f64; 3]; 4], n: [f64; 3], c: Color) -> Result<(), Error> {
        self.tri([p[0], p[1], p[2]], n, None, c)?;
        self.tri([p[0], p[2], p[3]], n, None, c)
    }
    pub fn block(
        &mut self,
        x: [f64; 2],
        y: [f64; 2],
        z: [f64; 2],
        color: Color,
    ) -> Result<(), Error> {
        if !self.primitive(36)? {
            return Ok(());
        }
        let (width, height, depth) = (x[1] - x[0], y[1] - y[0], z[1] - z[0]);
        let translate =
            math::translation((x[0] + x[1]) / 2., (y[0] + y[1]) / 2., (z[0] + z[1]) / 2.);
        let normal = math::normal_matrix(&translate);
        for (u, v, w, udir, vdir, a, b, c) in [
            (2, 1, 0, -1., -1., depth, height, width),
            (2, 1, 0, 1., -1., depth, height, -width),
            (0, 2, 1, 1., 1., width, depth, height),
            (0, 2, 1, 1., -1., width, depth, -height),
            (0, 1, 2, 1., -1., width, height, depth),
            (0, 1, 2, -1., -1., width, height, -depth),
        ] {
            let mut p = [[0.; 3]; 4];
            for iy in 0..2 {
                for ix in 0..2 {
                    let mut value = [0.; 3];
                    value[u] = (ix as f64 * a - a / 2.) * udir;
                    value[v] = (iy as f64 * b - b / 2.) * vdir;
                    value[w] = c / 2.;
                    p[iy * 2 + ix] = math::rounded(math::point(math::rounded(value), &translate));
                }
            }
            let mut n = [0.; 3];
            n[w] = if c > 0. { 1. } else { -1. };
            let n = math::rounded(math::normal(n, &normal));
            for indices in [[0, 2, 1], [2, 3, 1]] {
                self.tri(indices.map(|i| p[i]), n, None, color)?;
            }
        }
        Ok(())
    }
    pub fn tube(&mut self, a: [f64; 3], b: [f64; 3], r: f64) -> Result<(), Error> {
        if !self.primitive(36)? {
            return Ok(());
        }
        let delta = [b[0] - a[0], b[1] - a[1], b[2] - a[2]];
        let height = math::length(delta);
        let rot = math::rotation_to(delta);
        let rn = math::normal_matrix(&rot);
        let translate = math::translation(
            a[0] + delta[0] / 2.,
            a[1] + delta[1] / 2.,
            a[2] + delta[2] / 2.,
        );
        let tn = math::normal_matrix(&translate);
        let mut positions = [[0.; 3]; 14];
        let mut normals = [[0.; 3]; 14];
        let radius_top = r;
        let radius_bottom = r;
        for y in 0..2 {
            let v = y as f64;
            let radius = v * (radius_bottom - radius_top) + radius_top;
            for x in 0..=6 {
                let theta = (x as f64 / 6.) * (std::f64::consts::PI * 2.);
                let sin = theta.sin();
                let cos = theta.cos();
                let p = math::rounded([radius * sin, -v * height + height / 2., radius * cos]);
                let n = math::rounded(math::normalize([
                    sin,
                    (radius_bottom - radius_top) / height,
                    cos,
                ]));
                let p = math::rounded(math::point(p, &rot));
                let n = math::rounded(math::normal(n, &rn));
                positions[y * 7 + x] = math::rounded(math::point(p, &translate));
                normals[y * 7 + x] = math::rounded(math::normal(n, &tn));
            }
        }
        for x in 0..6 {
            for indices in [[x, x + 7, x + 1], [x + 7, x + 8, x + 1]] {
                self.tri(
                    indices.map(|i| positions[i]),
                    normals[indices[0]],
                    None,
                    Color::Grey,
                )?;
            }
        }
        Ok(())
    }
    pub fn post(&mut self, top: f64, x: f64, r: f64) -> Result<(), Error> {
        if !self.primitive(72)? {
            return Ok(());
        }
        for k in 0..8 {
            let a0 = k as f64 / 8. * std::f64::consts::PI * 2.;
            let a1 = (k + 1) as f64 / 8. * std::f64::consts::PI * 2.;
            let p0 = [x + a0.cos() * r, a0.sin() * r];
            let p1 = [x + a1.cos() * r, a1.sin() * r];
            let n = [((a0 + a1) / 2.).cos(), 0., ((a0 + a1) / 2.).sin()];
            self.quad(
                [
                    [p0[0], 0., p0[1]],
                    [p0[0], top + 0.04, p0[1]],
                    [p1[0], top + 0.04, p1[1]],
                    [p1[0], 0., p1[1]],
                ],
                n,
                Color::Grey,
            )?;
            self.tri(
                [
                    [p0[0], top + 0.04, p0[1]],
                    [x, top + 0.07, 0.],
                    [p1[0], top + 0.04, p1[1]],
                ],
                [0., 1., 0.],
                None,
                Color::Grey,
            )?;
        }
        Ok(())
    }
    pub fn plate(
        &mut self,
        ring: &[[f64; 2]],
        center: [f64; 2],
        back: f64,
        depth: f64,
        uv: impl Fn(f64, f64) -> [f64; 2],
        both: bool,
    ) -> Result<(), Error> {
        if !self.primitive(ring.len() * 12)? {
            return Ok(());
        }
        let front = back + depth;
        for (z, facing, textured) in [(front, 1., true), (back, -1., both)] {
            for i in 0..ring.len() {
                let a = ring[i];
                let b = ring[(i + 1) % ring.len()];
                let p = if facing > 0. {
                    [[0., 0.], a, b]
                } else {
                    [[0., 0.], b, a]
                };
                let tex = if textured {
                    Some(p.map(|[x, y]| uv(x * facing, y)))
                } else {
                    None
                };
                self.tri(
                    p.map(|[x, y]| [center[0] + x, center[1] + y, z]),
                    [0., 0., facing],
                    tex,
                    if textured { Color::White } else { Color::Back },
                )?;
            }
        }
        for i in 0..ring.len() {
            let a = ring[i];
            let b = ring[(i + 1) % ring.len()];
            let len = sop_core::interaction::distance(b[0] - a[0], b[1] - a[1]);
            let len = if len == 0. { 1. } else { len };
            let n = [(b[1] - a[1]) / len, -(b[0] - a[0]) / len, 0.];
            self.quad(
                [
                    [center[0] + a[0], center[1] + a[1], front],
                    [center[0] + a[0], center[1] + a[1], back],
                    [center[0] + b[0], center[1] + b[1], back],
                    [center[0] + b[0], center[1] + b[1], front],
                ],
                n,
                Color::Back,
            )?;
        }
        Ok(())
    }
}
