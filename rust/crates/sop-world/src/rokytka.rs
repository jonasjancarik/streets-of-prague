//! A26, the former railway crossing of Podebradska (map/rokytkaBridge.ts).
use crate::{TileMetadata, bounded::Polygon, bridge_walk::Segment, source_math::hypot2};
const X: f64 = 4516.4;
const Y: f64 = 5005.59;
const HALF: f64 = 2.25;
#[derive(Clone, Copy)]
struct Axis {
    dx: f64,
    dy: f64,
    len: f64,
}
impl Axis {
    fn new() -> Self {
        let dx = 4557.08 - X;
        let dy = 4891.04 - Y;
        let len = hypot2(dx, dy);
        Self {
            dx: dx / len,
            dy: dy / len,
            len,
        }
    }
    fn at(self, s: f64, d: f64) -> [f64; 2] {
        [X + self.dx * s - self.dy * d, Y + self.dy * s + self.dx * d]
    }
    fn along(self, [x, y]: [f64; 2]) -> f64 {
        (x - X) * self.dx + (y - Y) * self.dy
    }
    fn across(self, [x, y]: [f64; 2]) -> f64 {
        ((y - Y) * self.dx - (x - X) * self.dy).abs()
    }
}
pub(crate) fn span(p: &Polygon) -> bool {
    let Some(r) = p.first() else { return false };
    if r.len() < 4 {
        return false;
    }
    let axis = Axis::new();
    let (mut lo, mut hi, mut tip) = (f64::INFINITY, f64::NEG_INFINITY, false);
    for &p in r {
        if axis.across(p) >= 2.4 {
            return false;
        }
        let s = axis.along(p);
        lo = lo.min(s);
        hi = hi.max(s);
        tip |= s.abs() < 0.1 || (s - axis.len).abs() < 0.1;
    }
    tip && hi - lo > 20.
}
pub(crate) fn active(tile: &TileMetadata) -> bool {
    let [x, y, u, v] = tile.r#box;
    u >= X - 3.
        && x <= 4561.
        && y <= Y
        && v >= 4891.
        && tile
            .structures
            .iter()
            .any(|s| s.kind == crate::levels::Kind::Bridge && s.polys.iter().any(span))
}
fn stations(bounds: [f64; 4]) -> (f64, f64) {
    if bounds[3] >= Y {
        (-6., 0.)
    } else {
        let l = Axis::new().len;
        (l, l + 5.)
    }
}
pub(crate) fn fit(t: &mut TileMetadata) {
    if !active(t) {
        return;
    }
    let a = Axis::new();
    let north = t.r#box[3] >= Y;
    let start = |d| {
        if north {
            a.at(0., d)
        } else {
            a.at((t.r#box[3] - Y - a.dx * d) / a.dy, d)
        }
    };
    let end = |d| {
        if north {
            a.at((t.r#box[1] - Y - a.dx * d) / a.dy, d)
        } else {
            a.at(a.len, d)
        }
    };
    let ring = |d: f64| vec![vec![start(-d), start(d), end(d), end(-d)]];
    for l in &mut t.structures {
        if l.kind == crate::levels::Kind::Bridge && l.polys.iter().any(span) {
            for p in &mut l.polys {
                if span(p) {
                    *p = ring(HALF)
                }
            }
            break;
        }
    }
    let (s, e) = stations(t.r#box);
    t.roads
        .entry("pavement_asphalt".into())
        .or_default()
        .push(vec![vec![
            a.at(s, -HALF),
            a.at(e, -HALF),
            a.at(e, HALF),
            a.at(s, HALF),
        ]]);
    t.areas
        .entry("no_trees".into())
        .or_default()
        .push(ring(7.5));
    if north {
        t.fences.retain(|f| {
            f.kind != "railing"
                || !f
                    .pts
                    .iter()
                    .all(|&p| a.along(p).abs() < 6.1 && (a.across(p) - 2.4).abs() < 0.6)
        })
    }
}
pub(crate) fn walk(bounds: [f64; 4]) -> ([f64; 4], Segment) {
    let a = Axis::new();
    let (s, e) = stations(bounds);
    let [x, y] = a.at(s, 0.);
    let [u, v] = a.at(e, 0.);
    let (z, dz) = if bounds[3] >= Y {
        (208.94, 0.06)
    } else {
        (208.9, -0.16)
    };
    (
        [x.min(u) - 4., y.min(v) - 4., x.max(u) + 4., y.max(v) + 4.],
        Segment {
            rail: 0,
            x,
            y,
            dx: u - x,
            dy: v - y,
            d2: (e - s).powi(2),
            z,
            dz,
            half: HALF,
        },
    )
}
pub(crate) fn crossers(bounds: [f64; 4]) -> [crate::roads::Crosser; 3] {
    let (s, e) = stations(bounds);
    let a = Axis::new();
    [-1.85, 0., 1.85].map(|d| crate::roads::Crosser {
        pts: vec![a.at(s - 3., d), a.at(e + 4., d)],
        half: Some(1.25),
        hw: "cycleway".into(),
    })
}
pub(crate) fn trim(trees: &mut [Vec<f64>]) {
    let a = Axis::new();
    for p in trees {
        if p.len() < 5 || p[4] == 0. {
            continue;
        }
        let xy = [p[0], p[1]];
        let s = a.along(xy);
        let d = a.across(xy);
        if s >= -6. && s <= a.len + 6. && d <= 12. {
            p[4] = p[4].min(((d - HALF) * 0.75).max(1.5))
        }
    }
}
use crate::{MaterialFamily, MaterialRange, Mesh, Vertex, bounded::BridgeSource, bridges::Part};
use anyhow::{Result, ensure};
use glam::DVec3;
type P = [f64; 3];
const STEEL: usize = 0;
const CONCRETE: usize = 1;
const GREEN: usize = 2;
const ROAD: usize = 3;
const JOINT: usize = 4;
const PAINT: usize = 5;
struct Layers<'a, 'b> {
    meshes: [Mesh; 6],
    point: &'a dyn Fn(f64, f64, f64) -> P,
    emit: Option<&'a mut BridgeSource<'b>>,
    level: i32,
}
impl Layers<'_, '_> {
    fn face(&mut self, layer: usize, p: [P; 4]) -> Result<()> {
        let color = [
            [65, 73, 74],
            [163, 152, 143],
            [71, 123, 107],
            [170, 130, 118],
            [81, 78, 74],
            [238, 233, 217],
        ][layer]
            .map(crate::linear);
        let [a, b, c, _] = p.map(DVec3::from);
        let normal = (b - a)
            .cross(c - a)
            .normalize_or_zero()
            .as_vec3()
            .to_array();
        ensure!(
            p.iter().flatten().all(|v| v.is_finite()),
            "A26 height absent"
        );
        let m = &mut self.meshes[layer];
        for ix in [[0, 1, 2], [0, 2, 3]] {
            let tri = ix.map(|i| p[i]);
            if layer <= ROAD
                && let Some(f) = self.emit.as_deref_mut()
            {
                f(
                    self.level,
                    if layer == ROAD {
                        Part::Deck
                    } else {
                        Part::Wall
                    },
                    tri.map(|[x, y, z]| [x, -z, y]),
                )?;
            }
            m.vertices.extend(tri.map(|p| Vertex {
                position: p.map(|v| v as f32),
                normal,
                color,
                uv: [0.; 2],
            }));
        }
        Ok(())
    }
    fn beam(
        &mut self,
        k: usize,
        [a, b]: [f64; 2],
        [l, r]: [f64; 2],
        [z, h]: [f64; 2],
    ) -> Result<()> {
        let p = self.point;
        let [a, b, c, d, e, f, g, h] = [
            p(a, l, z),
            p(b, l, z),
            p(b, r, z),
            p(a, r, z),
            p(a, l, h),
            p(b, l, h),
            p(b, r, h),
            p(a, r, h),
        ];
        for q in [
            [e, f, g, h],
            [d, c, b, a],
            [a, b, f, e],
            [c, d, h, g],
            [d, a, e, h],
            [b, c, g, f],
        ] {
            self.face(k, q)?
        }
        Ok(())
    }
    fn stroke(&mut self, s: f64, d: f64, ds: f64, dd: f64, w: f64) -> Result<()> {
        let scale = w / 2. / hypot2(ds, dd);
        let (x, y) = (-dd * scale, ds * scale);
        let p = self.point;
        self.face(
            PAINT,
            [
                p(s - x, d - y, 0.04),
                p(s + ds - x, d + dd - y, 0.04),
                p(s + ds + x, d + dd + y, 0.04),
                p(s + x, d + y, 0.04),
            ],
        )
    }
    fn symbols(&mut self, s: f64) -> Result<()> {
        for dir in [-1., 1.] {
            let d = -dir * 0.94;
            self.stroke(s - dir * 0.55, d, dir * 1.1, 0., 0.115)?;
            for side in [-1., 1.] {
                self.stroke(s + dir * 0.54, d, -dir * 0.44, side * 0.26, 0.12)?
            }
            let m = s - dir * 1.6;
            for offset in [-0.35, 0.35] {
                for j in 0..16 {
                    let angle = |j: i32| j as f64 * std::f64::consts::PI / 8.;
                    let (a, b) = (angle(j), angle(j + 1));
                    self.stroke(
                        m + offset + 0.22 * a.cos(),
                        d + 0.22 * a.sin(),
                        0.22 * (b.cos() - a.cos()),
                        0.22 * (b.sin() - a.sin()),
                        0.045,
                    )?;
                }
            }
            for [a, b, c, e] in [
                [-0.35, 0., 0., 0.],
                [-0.35, 0., -0.15, 0.28],
                [-0.15, 0.28, 0., 0.],
                [0., 0., 0.23, 0.27],
                [-0.15, 0.28, 0.23, 0.27],
                [0.35, 0., 0.19, 0.36],
                [0.19, 0.36, 0.33, 0.36],
                [-0.26, 0.32, -0.08, 0.32],
            ] {
                self.stroke(m + a * dir, d + b * dir, (c - a) * dir, (e - b) * dir, 0.05)?;
            }
        }
        Ok(())
    }
}
pub(crate) fn layers(
    bounds: [f64; 4],
    level: i32,
    height: impl Fn(f64, f64) -> f64,
    emit: Option<&mut BridgeSource<'_>>,
) -> Result<Mesh> {
    let axis = Axis::new();
    let north = bounds[3] >= Y;
    let seam = (if north { bounds[1] } else { bounds[3] } - Y) / axis.dy;
    ensure!(seam > 0. && seam < axis.len, "A26 tile seam");
    let (lo, hi) = if north { (0., seam) } else { (seam, axis.len) };
    let point = |s: f64, d: f64, z: f64| {
        let [u, v] = axis.at(s.clamp(lo, hi), 0.);
        let base = height(u, v)
            + if s < 0. {
                s * 0.01
            } else if s > axis.len {
                (axis.len - s) * 0.032
            } else {
                0.
            };
        let [x, y] = axis.at(s, d);
        [x, base + z, -y]
    };
    let mut l = Layers {
        meshes: std::array::from_fn(|_| Mesh::default()),
        point: &point,
        emit,
        level,
    };
    let (a, b, z0, z1) = if north {
        (-5.8, 0., -0.015, 0.018)
    } else {
        (axis.len, axis.len + 4.8, 0.018, -0.015)
    };
    l.face(
        ROAD,
        [
            point(a, -HALF, z0),
            point(b, -HALF, z1),
            point(b, HALF, z1),
            point(a, HALF, z0),
        ],
    )?;
    for d in [-2.08, 2.08] {
        let (a, b) = if north {
            (-5., 0.)
        } else {
            (axis.len, axis.len + 4.)
        };
        l.beam(CONCRETE, [a, b], [d - 0.14, d + 0.14], [-0.25, 0.09])?;
        for z in [0.57, 1.10] {
            l.beam(GREEN, [a, b], [d - 0.034, d + 0.034], [z, z + 0.065])?
        }
        for i in 0..=3 {
            let s = a + (b - a) * i as f64 / 3.;
            l.beam(GREEN, [s, s + 0.065], [d - 0.04, d + 0.04], [0.08, 1.13])?;
        }
    }
    let mut a = lo;
    while a < hi {
        let b = hi.min(a + 2.);
        for d in [-HALF, HALF] {
            l.face(
                STEEL,
                [
                    point(a, d, -0.65),
                    point(b, d, -0.65),
                    point(b, d, 0.018),
                    point(a, d, 0.018),
                ],
            )?
        }
        for (k, b, d, z) in [
            (STEEL, b, HALF, -0.65),
            (ROAD, b, HALF, 0.018),
            (JOINT, b, 0.045, 0.026),
            (PAINT, b.min(a + 0.24), 0.035, 0.038),
        ] {
            l.face(
                k,
                [
                    point(a, -d, z),
                    point(b, -d, z),
                    point(b, d, z),
                    point(a, d, z),
                ],
            )?;
        }
        for d in [-2.08, 2.08] {
            for (k, w, z, h) in [
                (CONCRETE, 0.17, -0.05, 0.155),
                (GREEN, 0.025, 0.28, 0.96),
                (GREEN, 0.045, 0.94, 1.),
                (STEEL, 0.04, 1.10, 1.17),
            ] {
                l.beam(k, [a, b], [d - w, d + w], [z, h])?;
            }
        }
        a += 2.;
    }
    let mut s = (lo / 1.8).ceil() * 1.8;
    while s < hi {
        for d in [-2.08, 2.08] {
            l.beam(GREEN, [s, s + 0.065], [d - 0.066, d + 0.066], [0.15, 1.13])?
        }
        s += 1.8;
    }
    l.symbols(if north { 3. } else { axis.len - 3. })?;
    let mut out = Mesh::default();
    for (i, mut m) in l.meshes.into_iter().enumerate() {
        let family = match i {
            ROAD => MaterialFamily::Asphalt,
            PAINT => MaterialFamily::LanePaint,
            _ => MaterialFamily::FlatLit,
        };
        m.materials.push(MaterialRange {
            vertices: 0..m.vertices.len(),
            family,
        });
        out.append(m);
    }
    out.double_sided.push(0..out.vertices.len());
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn both_halves_match_source_layer_counts() -> Result<()> {
        for (y, counts) in [
            (4680.67, [1980, 1656, 5256, 138, 132, 648]),
            (4930.67, [3600, 2952, 9432, 246, 240, 756]),
        ] {
            let bounds = [4436.16, y, 4686.16, y + 250.];
            let mut deck = 0;
            let mut walls = 0;
            let mesh = layers(
                bounds,
                1,
                |_, _| 29.,
                Some(&mut |level, part, _| {
                    assert_eq!(level, 1);
                    match part {
                        Part::Deck => deck += 3,
                        Part::Wall => walls += 3,
                    }
                    Ok(())
                }),
            )?;
            assert_eq!(deck, counts[ROAD]);
            assert_eq!(walls, counts[..ROAD].iter().sum::<usize>());
            assert_eq!(
                mesh.materials
                    .iter()
                    .map(|m| m.vertices.len())
                    .collect::<Vec<_>>(),
                counts
            );
            mesh.validate_materials()?;
        }
        Ok(())
    }
}
