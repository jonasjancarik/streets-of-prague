//! Source Three primitive topology used by streetWheels/passengerCabin.
use glam::{DMat3, DMat4, DVec3};
use std::{collections::HashMap, f64::consts::TAU};
#[derive(Clone, Default)]
pub(super) struct Geometry {
    pub positions: Vec<[f32; 3]>,
    pub normals: Vec<[f32; 3]>,
    pub indices: Vec<u32>,
}
#[derive(Clone)]
pub(super) struct Piece {
    pub geometry: Geometry,
    pub colors: Vec<[f32; 3]>,
    pub hinges: Vec<[f32; 3]>,
    pub painted: Vec<f32>,
}
impl Piece {
    pub fn new(geometry: Geometry, color: [f32; 3]) -> Self {
        let n = geometry.positions.len();
        Self {
            geometry,
            colors: vec![color; n],
            hinges: vec![[0.; 3]; n],
            painted: vec![0.; n],
        }
    }
    pub fn append(&mut self, mut other: Self) {
        let base = self.geometry.positions.len() as u32;
        self.geometry
            .indices
            .extend(other.geometry.indices.into_iter().map(|i| i + base));
        self.geometry
            .positions
            .append(&mut other.geometry.positions);
        self.geometry.normals.append(&mut other.geometry.normals);
        self.colors.append(&mut other.colors);
        self.hinges.append(&mut other.hinges);
        self.painted.append(&mut other.painted);
    }
}
pub(super) fn rgb(value: u32) -> [f32; 3] {
    [(value >> 16) as u8, (value >> 8) as u8, value as u8].map(crate::linear)
}
impl Geometry {
    pub fn vertex(&mut self, p: DVec3, n: DVec3) {
        self.positions.push(p.as_vec3().to_array());
        self.normals.push(n.as_vec3().to_array());
    }
    pub fn transform(&mut self, m: DMat4) {
        let normal = DMat3::from_mat4(m).inverse().transpose();
        for (p, n) in self.positions.iter_mut().zip(&mut self.normals) {
            *p = m
                .transform_point3(DVec3::from_array(p.map(f64::from)))
                .as_vec3()
                .to_array();
            *n = (normal * DVec3::from_array(n.map(f64::from)))
                .normalize_or_zero()
                .as_vec3()
                .to_array();
        }
    }
    pub fn merge_vertices(&mut self) {
        let mut map = HashMap::new();
        let mut result = Self::default();
        for &index in &self.indices {
            let p = self.positions[index as usize];
            let n = self.normals[index as usize];
            let key: [i64; 6] = std::array::from_fn(|i| {
                ((if i < 3 { p[i] } else { n[i - 3] }) as f64 * 10000. + 0.5).trunc() as i64
            });
            let index = *map.entry(key).or_insert_with(|| {
                let index = result.positions.len() as u32;
                result.positions.push(p);
                result.normals.push(n);
                index
            });
            result.indices.push(index);
        }
        *self = result;
    }
    pub fn compute_normals(&mut self) {
        self.normals = vec![[0.; 3]; self.positions.len()];
        for tri in self.indices.as_chunks::<3>().0 {
            let [a, b, c] =
                tri.map(|i| DVec3::from_array(self.positions[i as usize].map(f64::from)));
            let normal = (c - b).cross(a - b);
            for &i in tri {
                self.normals[i as usize] =
                    (DVec3::from_array(self.normals[i as usize].map(f64::from)) + normal)
                        .as_vec3()
                        .to_array();
            }
        }
        for n in &mut self.normals {
            *n = DVec3::from_array(n.map(f64::from))
                .normalize_or_zero()
                .as_vec3()
                .to_array();
        }
    }
}
pub(super) fn box_geometry(width: f64, height: f64, depth: f64, segments: usize) -> Geometry {
    let mut g = Geometry::default();
    for (u, v, w, udir, vdir, a, b, c) in [
        (2, 1, 0, -1., -1., depth, height, width),
        (2, 1, 0, 1., -1., depth, height, -width),
        (0, 2, 1, 1., 1., width, depth, height),
        (0, 2, 1, 1., -1., width, depth, -height),
        (0, 1, 2, 1., -1., width, height, depth),
        (0, 1, 2, -1., -1., width, height, -depth),
    ] {
        let base = g.positions.len() as u32;
        for y in 0..=segments {
            for x in 0..=segments {
                let mut p = [0.; 3];
                p[u] = (x as f64 * (a / segments as f64) - a / 2.) * udir;
                p[v] = (y as f64 * (b / segments as f64) - b / 2.) * vdir;
                p[w] = c / 2.;
                let mut n = [0.; 3];
                n[w] = if c > 0. { 1. } else { -1. };
                g.vertex(p.into(), n.into());
            }
        }
        for y in 0..segments {
            for x in 0..segments {
                let a = base + (x + (segments + 1) * y) as u32;
                let b = a + (segments + 1) as u32;
                let c = b + 1;
                let d = a + 1;
                g.indices.extend([a, b, d, b, c, d]);
            }
        }
    }
    g
}
pub(super) fn rounded_box(width: f64, height: f64, depth: f64, radius: f64) -> Geometry {
    let source = box_geometry(1., 1., 1., 3);
    let mut g = Geometry::default();
    let radius = radius.min(width / 2.).min(height / 2.).min(depth / 2.);
    let half = DVec3::new(width, height, depth) / 2. - DVec3::splat(radius);
    for &index in &source.indices {
        let p = DVec3::from_array(source.positions[index as usize].map(f64::from));
        let sign = p.signum();
        let n = (p - sign * (0.5 / 3.)).normalize();
        g.vertex(half * sign + n * radius, n);
        g.indices.push(g.indices.len() as u32);
    }
    g
}
pub(super) fn circle(radius: f64, segments: usize) -> Geometry {
    let mut g = Geometry::default();
    g.vertex(DVec3::ZERO, DVec3::Z);
    for i in 0..=segments {
        let a = i as f64 / segments as f64 * TAU;
        g.vertex(DVec3::new(radius * a.cos(), radius * a.sin(), 0.), DVec3::Z);
    }
    for i in 1..=segments {
        g.indices.extend([i as u32, i as u32 + 1, 0]);
    }
    g
}
pub(super) fn lathe(profile: &[[f64; 2]], segments: usize) -> Geometry {
    let mut init = Vec::new();
    let mut previous = DVec3::ZERO;
    for j in 0..profile.len() {
        let n = if j == profile.len() - 1 {
            previous.normalize()
        } else {
            let current = DVec3::new(
                profile[j + 1][1] - profile[j][1],
                profile[j][0] - profile[j + 1][0],
                0.,
            );
            let n = if j == 0 {
                current.normalize()
            } else {
                (current + previous).normalize()
            };
            previous = current;
            n
        };
        init.push(n);
    }
    let mut g = Geometry::default();
    for i in 0..=segments {
        let a = i as f64 * (1. / segments as f64) * TAU;
        let (sin, cos) = a.sin_cos();
        for (j, &[r, y]) in profile.iter().enumerate() {
            g.vertex(
                DVec3::new(r * sin, y, r * cos),
                DVec3::new(init[j].x * sin, init[j].y, init[j].x * cos),
            );
        }
    }
    for i in 0..segments {
        for j in 0..profile.len() - 1 {
            let a = (j + i * profile.len()) as u32;
            let b = a + profile.len() as u32;
            let c = b + 1;
            let d = a + 1;
            g.indices.extend([a, b, d, c, d, b]);
        }
    }
    g
}
pub(super) fn cylinder(top: f64, bottom: f64, height: f64, segments: usize) -> Geometry {
    let mut g = Geometry::default();
    let slope = (bottom - top) / height;
    for y in 0..=1 {
        let v = y as f64;
        let radius = v * (bottom - top) + top;
        for x in 0..=segments {
            let a = x as f64 / segments as f64 * TAU;
            let (sin, cos) = a.sin_cos();
            g.vertex(
                DVec3::new(radius * sin, -v * height + height / 2., radius * cos),
                DVec3::new(sin, slope, cos).normalize(),
            );
        }
    }
    for x in 0..segments {
        let a = x as u32;
        let b = a + segments as u32 + 1;
        let c = b + 1;
        let d = a + 1;
        g.indices.extend([a, b, d, b, c, d]);
    }
    for (radius, sign) in [(top, 1.), (bottom, -1.)] {
        let start = g.positions.len() as u32;
        for _ in 0..segments {
            g.vertex(DVec3::new(0., height / 2. * sign, 0.), DVec3::Y * sign);
        }
        let end = g.positions.len() as u32;
        for x in 0..=segments {
            let a = x as f64 / segments as f64 * TAU;
            g.vertex(
                DVec3::new(radius * a.sin(), height / 2. * sign, radius * a.cos()),
                DVec3::Y * sign,
            );
        }
        for x in 0..segments as u32 {
            if sign > 0. {
                g.indices.extend([end + x, end + x + 1, start + x]);
            } else {
                g.indices.extend([end + x + 1, end + x, start + x]);
            }
        }
    }
    g
}
pub(super) fn torus(radius: f64, tube: f64, radial: usize, tubular: usize) -> Geometry {
    let mut g = Geometry::default();
    for j in 0..=radial {
        let v = j as f64 / radial as f64 * TAU;
        for i in 0..=tubular {
            let u = i as f64 / tubular as f64 * TAU;
            let p = DVec3::new(
                (radius + tube * v.cos()) * u.cos(),
                (radius + tube * v.cos()) * u.sin(),
                tube * v.sin(),
            );
            let center = DVec3::new(radius * u.cos(), radius * u.sin(), 0.);
            g.vertex(p, (p - center).normalize());
        }
    }
    for j in 1..=radial {
        for i in 1..=tubular {
            let a = ((tubular + 1) * j + i - 1) as u32;
            let b = ((tubular + 1) * (j - 1) + i - 1) as u32;
            g.indices.extend([a, b, a + 1, b, b + 1, a + 1]);
        }
    }
    g
}
pub(super) fn steel_vent() -> Geometry {
    let delta = std::f64::consts::PI / 10.;
    let x = delta.cos();
    let y = delta.sin();
    let mut outer = vec![[0.27 * x, -0.27 * y], [0.62 * x, -0.62 * y]];
    for i in 1..=8 {
        let a = -delta + i as f64 / 8. * (2. * delta);
        outer.push([0.62 * a.cos(), 0.62 * a.sin()]);
    }
    outer.push([0.27 * x, 0.27 * y]);
    outer.reverse();
    // closePath's repeated starting point becomes first after winding reversal;
    // ShapeUtils then removes the duplicate endpoint, preserving this order.
    outer.insert(0, [0.27 * x, -0.27 * y]);
    outer.pop();
    let mut hole = Vec::new();
    for i in 0..=8 {
        let a = -(i as f64 / 8.) * TAU;
        hole.push([0.477 + 0.085 * a.cos(), 0.088 * a.sin()]);
    }
    hole.reverse();
    let hole_start = outer.len();
    outer.extend(hole);
    let flat: Vec<_> = outer.iter().flatten().copied().collect();
    let indices =
        earcutr::earcut(&flat, &[hole_start], 2).expect("source fixed wheel vent polygon");
    let mut g = Geometry::default();
    for p in outer {
        // ShapeGeometry stores positions in Float32 before the radial pressing.
        let x = p[0] as f32;
        let y = p[1] as f32;
        let r = (x as f64).hypot(y as f64);
        g.positions
            .push([x, y, (0.24 + 0.12 * ((r - 0.46) / 0.23).powi(2)) as f32]);
    }
    g.indices = indices.into_iter().map(|i| i as u32).collect();
    g.compute_normals();
    g
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde::Deserialize;
    #[derive(Deserialize)]
    struct Case {
        name: String,
        positions: Vec<f32>,
        normals: Vec<f32>,
        indices: Vec<u32>,
    }
    #[derive(Deserialize)]
    struct Golden {
        cases: Vec<Case>,
    }
    #[test]
    fn source_three_primitives_match_positions_normals_and_topology() {
        let golden: Golden = serde_json::from_slice(
            &crate::unpack(include_bytes!(
                "../../../../tests/fixtures/formed-hatch.json.gz"
            ))
            .unwrap(),
        )
        .unwrap();
        let mut merged = rounded_box(0.49, 0.15, 0.42, 0.064);
        merged.transform(DMat4::from_rotation_z(0.145));
        merged.merge_vertices();
        merged.transform(DMat4::from_translation(DVec3::new(0.25, -0.09, 0.33)));
        let mut recomputed = circle(0.527, 24);
        for p in &mut recomputed.positions {
            let r = (p[0] as f64).hypot(p[1] as f64);
            p[2] = (0.24 + 0.12 * ((r - 0.46) / 0.23).powi(2)) as f32;
        }
        recomputed.compute_normals();
        for (name, g) in [
            ("steel-vent", steel_vent()),
            ("rounded-merged", merged),
            ("recomputed", recomputed),
            ("box", box_geometry(0.49, 0.15, 0.42, 1)),
            ("rounded", rounded_box(0.49, 0.15, 0.42, 0.064)),
            ("circle", circle(0.527, 24)),
            (
                "lathe",
                lathe(
                    &[[0.65, -0.42], [0.79, -0.5], [0.89, -0.48], [0.956, -0.39]],
                    32,
                ),
            ),
            ("cylinder", cylinder(0.033, 0.049, 0.311, 10)),
            ("torus", torus(0.157, 0.018, 7, 28)),
        ] {
            let want = golden.cases.iter().find(|c| c.name == name).unwrap();
            assert_eq!(g.indices, want.indices, "{name} indices");
            for (kind, got, want) in [
                ("position", g.positions, &want.positions),
                ("normal", g.normals, &want.normals),
            ] {
                assert_eq!(got.len() * 3, want.len(), "{name} {kind} count");
                for (i, (a, b)) in got.into_iter().flatten().zip(want).enumerate() {
                    assert!((a - b).abs() < 2e-6, "{name} {kind} {i}: {a} != {b}");
                }
            }
        }
    }
}
