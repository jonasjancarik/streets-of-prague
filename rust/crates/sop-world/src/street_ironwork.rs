//! Exact Source streetIronwork.ts close castings. No collision/ground emission.
//! Every authored vertex/index, UV gutter and indexed normal is preserved.
use anyhow::{Result, ensure};
pub const LIMIT: usize = 48;
pub const KEEP: f64 = 1.2;
pub const VERTICES: usize = 479;
pub const INDICES: usize = 1098;
pub const GEOMETRY_BYTES: usize = VERTICES * 32 + INDICES * 4;
const _: () = assert!(INDICES.is_multiple_of(3));
pub struct Geometry {
    pub vertices: [[f32; 8]; VERTICES],
    pub indices: [u32; INDICES],
    pub ranges: [[u32; 2]; 4],
}
struct Builder {
    out: Geometry,
    v: usize,
    i: usize,
    kind: usize,
}
impl Builder {
    fn point(&mut self, x: f64, y: f64, z: f64, dark: bool) -> u32 {
        let width = if self.kind == 3 {
            0.35
        } else if self.kind == 2 {
            0.54
        } else {
            0.71
        };
        let depth = if self.kind == 3 { 0.25 } else { width };
        let u = if dark {
            0.46
        } else {
            (0.5 + x / width).clamp(0.006, 0.994)
        };
        let v = if dark {
            0.54
        } else {
            (0.5 - z / depth).clamp(0.006, 0.994)
        };
        let id = self.v;
        self.out.vertices[id] = [
            x as f32,
            y as f32,
            z as f32,
            0.,
            0.,
            0.,
            ((self.kind % 2) as f64 + u) as f32 * 0.5,
            ((1 - self.kind / 2) as f64 + v) as f32 * 0.5,
        ];
        self.v += 1;
        id as u32
    }
    fn tri(&mut self, a: u32, b: u32, c: u32) {
        self.out.indices[self.i..self.i + 3].copy_from_slice(&[a, b, c]);
        self.i += 3;
    }
    fn quad(&mut self, a: u32, b: u32, c: u32, d: u32) {
        self.tri(a, b, c);
        self.tri(a, c, d);
    }
    fn rib(&mut self, x0: f64, x1: f64, z0: f64, z1: f64) {
        let top = [
            [x0 + 0.003, z0 + 0.003],
            [x1 - 0.003, z0 + 0.003],
            [x1 - 0.003, z1 - 0.003],
            [x0 + 0.003, z1 - 0.003],
        ];
        let base = [[x0, z0], [x1, z0], [x1, z1], [x0, z1]];
        let ids = top.map(|[x, z]| self.point(x, 0.022, z, false));
        self.quad(ids[3], ids[2], ids[1], ids[0]);
        for k in 0..4 {
            let j = (k + 1) % 4;
            let a = self.point(base[j][0], 0.002, base[j][1], false);
            let b = self.point(base[k][0], 0.002, base[k][1], false);
            self.quad(a, b, ids[k], ids[j]);
        }
    }
}
pub fn geometry() -> Geometry {
    let mut b = Builder {
        out: Geometry {
            vertices: [[0.; 8]; VERTICES],
            indices: [0; INDICES],
            ranges: [[0; 2]; 4],
        },
        v: 0,
        i: 0,
        kind: 0,
    };
    for kind in 0..4 {
        b.kind = kind;
        let first = b.i;
        if kind != 2 {
            let sides = if kind == 3 { 24 } else { 32 };
            let width = if kind == 3 { 0.35 } else { 0.71 };
            let depth = if kind == 3 { 0.25 } else { width };
            let disc = b.point(0., 0.013, 0., false);
            for k in 0..sides {
                let a = k as f64 * 2. * std::f64::consts::PI / sides as f64;
                let z = (k + 1) as f64 * 2. * std::f64::consts::PI / sides as f64;
                let a1 = b.point(
                    a.cos() * width * 0.5 * 0.986,
                    0.013,
                    a.sin() * depth * 0.5 * 0.986,
                    false,
                );
                let b1 = b.point(
                    z.cos() * width * 0.5 * 0.986,
                    0.013,
                    z.sin() * depth * 0.5 * 0.986,
                    false,
                );
                let a0 = b.point(a.cos() * width * 0.5, 0.003, a.sin() * depth * 0.5, false);
                let b0 = b.point(z.cos() * width * 0.5, 0.003, z.sin() * depth * 0.5, false);
                b.tri(disc, b1, a1);
                b.tri(a1, b1, b0);
                b.tri(a1, b0, a0);
            }
        } else {
            let a = b.point(-0.27, 0.001, 0.27, true);
            let c = b.point(0.27, 0.001, 0.27, true);
            let d = b.point(0.27, 0.001, -0.27, true);
            let e = b.point(-0.27, 0.001, -0.27, true);
            b.quad(a, c, d, e);
            b.rib(-0.27, 0.27, -0.27, -0.229);
            b.rib(-0.27, 0.27, 0.229, 0.27);
            b.rib(-0.27, -0.229, -0.229, 0.229);
            b.rib(0.229, 0.27, -0.229, 0.229);
            for k in 0..5 {
                let z = (k as f64 - 2.) * 0.085;
                b.rib(-0.229, 0.229, z - 0.020, z + 0.020);
            }
            b.rib(-0.013, 0.013, -0.229, 0.229);
        }
        b.out.ranges[kind] = [first as u32, b.i as u32];
    }
    assert_eq!((b.v, b.i), (VERTICES, INDICES));
    // Three BufferGeometry.computeVertexNormals: double cross products added to
    // the Float32 normal attribute after each triangle, then normalized once.
    for ids in b.out.indices.as_chunks::<3>().0 {
        let [a, c, d] = [ids[0] as usize, ids[1] as usize, ids[2] as usize];
        let p = |i: usize| std::array::from_fn::<_, 3, _>(|k| f64::from(b.out.vertices[i][k]));
        let (pa, pb, pc) = (p(a), p(c), p(d));
        let cb = std::array::from_fn::<_, 3, _>(|k| pc[k] - pb[k]);
        let ab = std::array::from_fn::<_, 3, _>(|k| pa[k] - pb[k]);
        let n = [
            cb[1] * ab[2] - cb[2] * ab[1],
            cb[2] * ab[0] - cb[0] * ab[2],
            cb[0] * ab[1] - cb[1] * ab[0],
        ];
        for i in [a, c, d] {
            for (k, v) in n.into_iter().enumerate() {
                b.out.vertices[i][k + 3] = (f64::from(b.out.vertices[i][k + 3]) + v) as f32;
            }
        }
    }
    for row in &mut b.out.vertices {
        let n = [row[3], row[4], row[5]].map(f64::from);
        let length = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt();
        for k in 0..3 {
            row[k + 3] = (n[k] / if length == 0. { 1. } else { length }) as f32;
        }
    }
    b.out
}
/// JavaScript Math.round ties toward +infinity, then imul's signed32 wrap.
pub fn spot(x: f64, y: f64) -> u32 {
    let word = |v: f64| (v * 10. + 0.5).floor().rem_euclid(4294967296.) as u32;
    word(x).wrapping_mul(73856093) ^ word(y).wrapping_mul(19349663)
}
pub fn street_angle(segments: &[[f64; 4]], x: f64, y: f64) -> f64 {
    crate::utility_covers::geometry::angle(segments, x, y)
}
/// Genuine post-kerb terrain, not a highest-floor or body-origin substitute.
impl crate::bounded::World {
    pub fn street_casting_height(&self, x: f64, y: f64) -> Option<f64> {
        if !self.source_ground
            || ![x, y].into_iter().all(f64::is_finite)
            || !self.tiles.iter().any(|t| {
                let b = t.metadata.r#box;
                x >= b[0] && y >= b[1] && x < b[2] && y < b[3]
            })
        {
            return None;
        }
        let h = self.capture_height(x, y);
        h.is_finite().then_some(h)
    }
}
/// The exact Source normal/slope/axis basis. None is a real Source rejection.
pub fn placement(
    point: [f64; 2],
    eye_height: f64,
    height: [f64; 5],
    angle: f64,
) -> Result<Option<[[f32; 4]; 4]>> {
    ensure!(
        point
            .into_iter()
            .chain(height)
            .chain([eye_height, angle])
            .all(f64::is_finite),
        "ironwork actual finite Source floor"
    );
    let h = height[0];
    if (eye_height - h).abs() > 8. {
        return Ok(None);
    }
    let dx = (height[1] - height[2]) / 0.5;
    let dy = (height[3] - height[4]) / 0.5;
    if dx.hypot(dy) > 0.48 {
        return Ok(None);
    }
    let unit = |v: [f64; 3]| {
        let l = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt();
        v.map(|n| n / l)
    };
    let n = unit([-dx, 1., dy]);
    let (c, s) = (angle.cos(), angle.sin());
    let a = unit([c, c * dx + s * dy, -s]);
    let z = unit([
        a[1] * n[2] - a[2] * n[1],
        a[2] * n[0] - a[0] * n[2],
        a[0] * n[1] - a[1] * n[0],
    ]);
    let out = [
        [a[0] as f32, a[1] as f32, a[2] as f32, 0.],
        [n[0] as f32, n[1] as f32, n[2] as f32, 0.],
        [z[0] as f32, z[1] as f32, z[2] as f32, 0.],
        [point[0] as f32, (h + 0.006) as f32, -point[1] as f32, 1.],
    ];
    Ok(Some(out))
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn authentic_casting_templates_keep_counts_slots_normals_and_source_floor_rules() -> Result<()>
    {
        let g = geometry();
        assert_eq!(g.ranges, [[0, 288], [288, 576], [576, 882], [882, 1098]]);
        assert_eq!(GEOMETRY_BYTES, 19720);
        assert!(g.indices.iter().all(|i| (*i as usize) < VERTICES));
        assert!(g.vertices.iter().flatten().all(|v| v.is_finite()));
        for v in g.vertices {
            let l = f64::from(v[3])
                .hypot(f64::from(v[4]))
                .hypot(f64::from(v[5]));
            assert!((l - 1.).abs() < 1e-6);
            assert!((0. ..=1.).contains(&v[6]) && (0. ..=1.).contains(&v[7]));
        }
        assert!(placement([1., 2.], 0., [0., 1., 0., 0., 0.], 0.)?.is_none());
        assert!(placement([1., 2.], 9., [0.; 5], 0.)?.is_none());
        let p = placement([1., 2.], 0., [0.; 5], 0.)?.unwrap();
        assert_eq!(p[3], [1., 0.006, -2., 1.]);
        assert!(placement([1., 2.], 0., [f64::NAN; 5], 0.).is_err());
        Ok(())
    }
}
