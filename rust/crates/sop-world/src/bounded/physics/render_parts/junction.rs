//! A clipped road polygon can leave one long edge against several shorter
//! edges. Projection rounds each endpoint independently. Give both sides
//! identical stations in the picture, after the physical collector and raw
//! ground witnesses have consumed the original f64 faces.
use crate::{Mesh, Vertex};
use anyhow::{Context, Result, ensure};
use std::mem::size_of;

type Point = [f32; 3];
const MAX_LINKS: usize = 32;
const MAX_BUCKET: usize = 96;
const NONE: u32 = u32::MAX;

fn area(a: Point, b: Point, c: Point) -> f64 {
    let v = |p: Point| {
        [
            f64::from(p[0]) - f64::from(a[0]),
            f64::from(p[2]) - f64::from(a[2]),
        ]
    };
    let [x, z] = v(b);
    let [u, w] = v(c);
    x * w - z * u
}

// A common station must exist on all three original coordinate intervals.
// The uncertainty is just the final f32 conversion, never a world-space gap.
fn interior(a: Point, b: Point, p: Point) -> bool {
    let (mut lo, mut hi) = (0.0_f64, 1.0_f64);
    for i in [0, 2, 1] {
        let ulp = |x: f32| f64::from(x.abs().next_up()) - f64::from(x.abs());
        let delta = f64::from(b[i]) - f64::from(a[i]);
        let at = f64::from(p[i]) - f64::from(a[i]);
        let rounding = (ulp(a[i]).max(ulp(b[i])) + ulp(p[i])) * 0.5;
        if delta == 0. {
            if at != 0. {
                return false;
            }
        } else {
            let t = at / delta;
            let radius = rounding / delta.abs();
            lo = lo.max(t - radius);
            hi = hi.min(t + radius);
            if hi < lo {
                return false;
            }
        }
    }
    hi > 0. && lo < 1.
}

fn bucket(p: Point, mask: usize) -> usize {
    let [x, y, z] = p.map(|v| if v == 0. { 0 } else { v.to_bits() });
    let h = x ^ y.rotate_left(11) ^ z.rotate_left(21);
    (h.wrapping_mul(0x9e3779b9).reverse_bits() as usize) & mask
}

struct Edges<'a> {
    vertices: &'a [Vertex],
    head: &'a [u32],
    next: &'a [u32],
}
impl Edges<'_> {
    fn corner(&self, i: usize, offset: usize) -> Point {
        self.vertices[i / 3 * 3 + (i % 3 + offset) % 3].position
    }

    /// Follow exactly one reversed path back to the original endpoint.
    /// Ambiguous, same-side, open, excessively dense or non-monotone
    /// boundaries keep the original triangles.
    fn stations(&self, edge: usize, out: &mut [Point; MAX_LINKS]) -> Option<usize> {
        let a = self.corner(edge, 0);
        let b = self.corner(edge, 1);
        let c = self.corner(edge, 2);
        let side = area(a, b, c);
        if side == 0. {
            return None;
        }
        let axis = if (a[0] - b[0]).abs() > (a[2] - b[2]).abs() {
            0
        } else {
            2
        };
        let mut from = b;
        for (n, slot) in out.iter_mut().enumerate() {
            let mut j = self.head[bucket(from, self.head.len() - 1)];
            let mut found = None;
            let mut scanned = 0;
            while j != NONE {
                scanned += 1;
                if scanned > MAX_BUCKET {
                    return None;
                }
                let i = j as usize;
                j = self.next[i];
                if self.corner(i, 0) != from {
                    continue;
                }
                let to = self.corner(i, 1);
                if n == 0 && to == a {
                    return None;
                }
                if (to[axis] - from[axis]) * (a[axis] - from[axis]) <= 0. {
                    continue;
                }
                if to != a
                    && ((to[axis] - a[axis]) * (from[axis] - a[axis]) <= 0. || !interior(a, b, to))
                {
                    continue;
                }
                if area(a, b, self.corner(i, 2)) * side >= 0. || area(to, from, c) * side <= 0. {
                    continue;
                }
                if found.replace(to).is_some() {
                    return None;
                }
            }
            from = found?;
            if from == a {
                return Some(n);
            }
            *slot = from;
        }
        None
    }
}

// Subdivide only inside one road material span after laying angles are
// determined. The support, clipping and contact producers never see this.
pub(super) fn conform(
    mesh: &mut Mesh,
    available: usize,
    cancel: Option<&dyn Fn() -> bool>,
) -> Result<()> {
    use crate::MaterialFamily::{Asphalt, BedLawn, Dirt, LegacyBridge, PathMosaic, Pavement, Setts, TramBallast};
    let eligible = |r: &&crate::MaterialRange| {
        matches!(r.family, Setts | Pavement | Asphalt | Dirt | LegacyBridge | PathMosaic | TramBallast | BedLawn) && r.vertices.len() >= 9
    };
    let Some(max) = mesh
        .materials
        .iter()
        .filter(eligible)
        .map(|r| r.vertices.len())
        .max()
    else {
        return Ok(());
    };
    mesh.validate_materials()?;
    let len = mesh.vertices.len();
    let total: usize = mesh
        .materials
        .iter()
        .filter(eligible)
        .map(|r| r.vertices.len())
        .sum();
    ensure!(len < NONE as usize, "road junction index width");
    let buckets = max.next_power_of_two();
    let mut head = Vec::new();
    let mut next = Vec::new();
    let mut cuts: Vec<(u32, Point)> = Vec::new();
    let scratch = |h, n, c| (h + n) * size_of::<u32>() + c * size_of::<(u32, Point)>();
    ensure!(
        scratch(buckets, max, total) <= available,
        "road junction index credit"
    );
    head.try_reserve_exact(buckets)?;
    next.try_reserve_exact(max)?;
    cuts.try_reserve_exact(total)?;
    ensure!(
        scratch(head.capacity(), next.capacity(), cuts.capacity()) <= available,
        "road junction retained credit"
    );
    let mut row = [[0.; 3]; MAX_LINKS];
    for range in mesh.materials.iter().filter(eligible) {
        let start = range.vertices.start;
        let source = &mesh.vertices[range.vertices.clone()];
        let buckets = source.len().next_power_of_two();
        head.clear();
        head.resize(buckets, NONE);
        next.clear();
        for (i, p) in source.iter().enumerate() {
            if i % 1024 == 0 {
                ensure!(!cancel.is_some_and(|f| f()), "road junction cancelled");
            }
            let entry = &mut head[bucket(p.position, buckets - 1)];
            next.push(*entry);
            *entry = i as u32;
        }
        let links = Edges {
            vertices: source,
            head: &head,
            next: &next,
        };
        for i in (0..source.len()).step_by(3) {
            if i % 768 == 0 {
                ensure!(!cancel.is_some_and(|f| f()), "road junction cancelled");
            }
            for e in i..i + 3 {
                let Some(n) = links.stations(e, &mut row) else {
                    continue;
                };
                ensure!(n + cuts.len() <= total, "road junction split count");
                cuts.extend(row[..n].iter().map(|p| ((start + e) as u32, *p)));
                break;
            }
        }
    }
    if cuts.is_empty() {
        return Ok(());
    }
    drop(next);
    drop(head);
    let final_len = len + 3 * cuts.len();
    if mesh.vertices.capacity() < final_len {
        let paid = scratch(0, 0, cuts.capacity());
        ensure!(
            paid + final_len * size_of::<Vertex>() <= available,
            "road junction old and new storage"
        );
        let mut larger = Vec::new();
        larger.try_reserve_exact(final_len)?;
        ensure!(
            paid + larger.capacity() * size_of::<Vertex>() <= available,
            "road junction storage credit"
        );
        larger.append(&mut mesh.vertices);
        mesh.vertices = larger;
    }
    let shift = |r: &mut std::ops::Range<usize>| {
        for bound in [&mut r.start, &mut r.end] {
            *bound += 3 * cuts.partition_point(|(i, _)| (*i as usize) < *bound);
        }
    };
    mesh.materials
        .iter_mut()
        .for_each(|r| shift(&mut r.vertices));
    mesh.visibility
        .iter_mut()
        .for_each(|r| shift(&mut r.vertices));
    mesh.render_roles
        .iter_mut()
        .for_each(|r| shift(&mut r.vertices));
    mesh.double_sided.iter_mut().for_each(shift);
    // Expand backwards to preserve the original order of all other faces.
    let verts = &mut mesh.vertices;
    verts.resize(final_len, verts[0]);
    let mut end = final_len;
    for first in (0..len).step_by(3).rev() {
        if cuts.is_empty() {
            break;
        }
        if first % 3072 == 0 {
            ensure!(
                !cancel.is_some_and(|f| f()),
                "road junction expansion cancelled"
            );
        }
        let e = cuts.last().context("junction plan")?.0 as usize;
        if e < first {
            end -= 3;
            verts.copy_within(first..first + 3, end);
            continue;
        }
        let a = verts[e];
        let b = verts[first + (e + 1) % 3];
        let c = verts[first + (e + 2) % 3];
        let mut last = a;
        while cuts.last().is_some_and(|x| x.0 as usize == e) {
            let middle = station(a, b, cuts.pop().context("junction station")?.1);
            end -= 3;
            verts[end..end + 3].copy_from_slice(&[last, middle, c]);
            last = middle;
        }
        end -= 3;
        verts[end..end + 3].copy_from_slice(&[last, b, c]);
    }
    ensure!(cuts.is_empty(), "unconsumed road split");
    Ok(())
}

fn station(a: Vertex, b: Vertex, position: Point) -> Vertex {
    let [x, _, z] = std::array::from_fn(|i| b.position[i] - a.position[i]);
    let axis = if x.abs() > z.abs() { 0 } else { 2 };
    let t = (position[axis] - a.position[axis]) / (b.position[axis] - a.position[axis]);
    let mix = |u, v| u + (v - u) * t;
    Vertex {
        position,
        normal: std::array::from_fn(|i| mix(a.normal[i], b.normal[i])),
        color: std::array::from_fn(|i| mix(a.color[i], b.color[i])),
        uv: std::array::from_fn(|i| mix(a.uv[i], b.uv[i])),
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use crate::{MaterialFamily, MaterialRange, Visibility, VisibilityRange, render_roles};

    fn patch(lift: f32, reverse: bool) -> Mesh {
        let mut m = Mesh::default();
        let a = [0., 1., 0.];
        let b = [4., 1., 0.];
        let c = [0., 1., -1.];
        let d = [2., 1., 1.];
        let p = [1., 1. + lift, 0.];
        let q = [3., 1., 0.];
        for t in [
            [a, b, c],
            [b, q, d],
            if reverse { [p, q, d] } else { [q, p, d] },
            [p, a, d],
            [b, [5., 1., 0.], c],
        ] {
            m.triangle(t, [0.3; 3]);
        }
        m.vertices[1].uv = [1., 1.];
        m.materials.push(MaterialRange {
            vertices: 0..12,
            family: MaterialFamily::Setts,
        });
        m.materials.push(MaterialRange {
            vertices: 12..15,
            family: MaterialFamily::Asphalt,
        });
        m.visibility.push(VisibilityRange {
            vertices: 3..12,
            policy: Visibility::default(),
        });
        m.double_sided.push(3..6);
        render_roles::mark(&mut m, render_roles::Role::GroundOverlay).unwrap();
        m
    }

    #[test]
    fn stations_preserve_material_order_uv_and_winding() -> Result<()> {
        let mut m = patch(0., false);
        let suffix = m.vertices[12..].to_vec();
        conform(&mut m, 16384, None)?;
        assert_eq!(m.vertices.len(), 21);
        assert_eq!(m.materials[0].vertices, 0..18);
        assert_eq!(m.materials[1].vertices, 18..21);
        assert_eq!(m.visibility[0].vertices, 9..18);
        assert_eq!(m.double_sided[0], 9..12);
        assert_eq!(m.render_roles[0].vertices, 0..21);
        assert_eq!(m.vertices[0].uv, [0.75; 2]);
        assert_eq!(m.vertices[3].uv, [0.25; 2]);
        assert_eq!(m.vertices[6].position, [0., 1., 0.]);
        assert!(m.vertices[..9].as_chunks::<3>().0.iter().all(|v| area(
            v[0].position,
            v[1].position,
            v[2].position
        ) < 0.));
        assert_eq!(
            bytemuck::cast_slice::<_, u8>(&m.vertices[18..]),
            bytemuck::cast_slice::<_, u8>(&suffix)
        );
        conform(&mut m, 16384, None)?;
        assert_eq!(m.vertices.len(), 21);
        Ok(())
    }

    #[test]
    fn gaps_overpasses_separate_materials_and_work_limits() {
        for mut m in [patch(0.001, false), patch(0., true), {
            let mut m = patch(0., false);
            m.materials[0].vertices.end = 9;
            m
        }] {
            conform(&mut m, 16384, None).unwrap();
            assert_eq!(m.vertices.len(), 15);
        }
        let mut m = patch(0., false);
        assert!(conform(&mut m, 1, None).is_err());
        assert!(conform(&mut m, 16384, Some(&|| true)).is_err());
        assert_eq!(m.vertices.len(), 15);
    }
}
