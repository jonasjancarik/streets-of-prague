//! Worker-only tunnel bore splitting, from map/tunnelEarth.ts. Intersections stay
//! double precision until upload, including values created by earlier prisms.
//! A retained visibility range hides bore earth only from an underground street
//! camera; the overhead surface stays whole without rebuilding or uploading it.
use crate::{Mesh, Vertex, Visibility, VisibilityRange, bounded::Polygon};
use anyhow::{Result, ensure};
use std::collections::{BTreeMap, BTreeSet};
const EPS: f64 = 1e-7;
const MAX_VERTICES: usize = 1_048_576;
const MAX_FACES: usize = 2_097_152;
const MAX_WORK: usize = 16_777_216;

enum Plane {
    Edge {
        p: [f64; 2],
        q: [f64; 2],
        sign: f64,
    },
    Floor {
        a: [f64; 3],
        dx: f64,
        dy: f64,
        top: bool,
    },
}
impl Plane {
    fn at(&self, x: f64, h: f64, y: f64) -> f64 {
        match *self {
            Self::Edge { p, q, sign } => {
                ((q[0] - p[0]) * (y - p[1]) - (q[1] - p[1]) * (x - p[0])) * sign
            }
            Self::Floor { a, dx, dy, top } => {
                let delta = h - a[2] - (x - a[0]) * dx - (y - a[1]) * dy;
                if top { 6. - delta } else { delta + 1. }
            }
        }
    }
}
pub struct Prism {
    bounds: [f64; 4],
    bottom: f64,
    top: f64,
    sides: Vec<Plane>,
}
pub fn prisms(polys: &[Polygon], floor: impl Fn(f64, f64) -> f64) -> Result<Vec<Prism>> {
    let mut out = Vec::new();
    for rings in polys {
        if rings.first().is_none_or(Vec::is_empty) {
            continue;
        }
        let mut points = Vec::new();
        let mut holes = Vec::new();
        for (k, r) in rings.iter().enumerate() {
            ensure!(r.len() >= 3, "invalid tunnel ring");
            if k > 0 {
                holes.push(points.len());
            }
            let end = r.len() - usize::from(r.len() > 2 && r.first() == r.last());
            points.extend_from_slice(&r[..end]);
        }
        let ids = crate::terrain_cut::earcut::triangulate(&points, &holes)?;
        for tri in ids.as_chunks::<3>().0 {
            let [a, b, c] = tri.map(|i| points[i]);
            let cross = (b[0] - a[0]) * (c[1] - a[1]) - (c[0] - a[0]) * (b[1] - a[1]);
            if cross.abs() < EPS {
                continue;
            }
            let corners = [a, b, c];
            let h = corners.map(|p| floor(p[0], p[1]));
            ensure!(
                h.iter().all(|x| x.is_finite()),
                "nonfinite tunnel prism floor"
            );
            let dx = ((h[1] - h[0]) * (c[1] - a[1]) - (h[2] - h[0]) * (b[1] - a[1])) / cross;
            let dy = ((h[2] - h[0]) * (b[0] - a[0]) - (h[1] - h[0]) * (c[0] - a[0])) / cross;
            let mut sides = (0..3)
                .map(|i| Plane::Edge {
                    p: corners[i],
                    q: corners[(i + 1) % 3],
                    sign: cross.signum(),
                })
                .collect::<Vec<_>>();
            for top in [false, true] {
                sides.push(Plane::Floor {
                    a: [a[0], a[1], h[0]],
                    dx,
                    dy,
                    top,
                });
            }
            out.push(Prism {
                bounds: [
                    a[0].min(b[0]).min(c[0]),
                    a[1].min(b[1]).min(c[1]),
                    a[0].max(b[0]).max(c[0]),
                    a[1].max(b[1]).max(c[1]),
                ],
                bottom: h.into_iter().fold(f64::INFINITY, f64::min) - 1.,
                top: h.into_iter().fold(f64::NEG_INFINITY, f64::max) + 6.,
                sides,
            });
            ensure!(out.len() <= 65_536, "too many tunnel prisms");
        }
    }
    Ok(out)
}
pub struct Index {
    prisms: Vec<Prism>,
    cells: BTreeMap<(i32, i32), Vec<usize>>,
    lo: [i32; 2],
    hi: [i32; 2],
}
fn cell(x: f64) -> i32 {
    (x / 16.).floor() as i32
}
impl Index {
    pub fn new(prisms: Vec<Prism>) -> Result<Self> {
        ensure!(prisms.len() <= 65_536, "too many tunnel prisms");
        let mut out = Self {
            prisms,
            cells: BTreeMap::new(),
            lo: [i32::MAX; 2],
            hi: [i32::MIN; 2],
        };
        let mut work = 0_usize;
        for (k, p) in out.prisms.iter().enumerate() {
            ensure!(
                p.bounds.iter().all(|x| x.is_finite() && x.abs() <= 1e9),
                "invalid tunnel prism bounds"
            );
            let [x0, y0, x1, y1] = p.bounds;
            let left = cell(x0);
            let right = cell(x1);
            let bottom = cell(y0);
            let top = cell(y1);
            let count = (right as i64 - left as i64 + 1) * (top as i64 - bottom as i64 + 1);
            ensure!(
                count <= MAX_WORK as i64,
                "tunnel prism exceeds index budget"
            );
            work = work.saturating_add(count as usize);
            ensure!(work <= MAX_WORK, "tunnel index exceeds preparation budget");
            out.lo = [out.lo[0].min(left), out.lo[1].min(bottom)];
            out.hi = [out.hi[0].max(right), out.hi[1].max(top)];
            for j in bottom..=top {
                for i in left..=right {
                    let x = i as f64 * 16.;
                    let y = j as f64 * 16.;
                    if p.sides[..3].iter().any(|s| {
                        s.at(x, 0., y)
                            .max(s.at(x + 16., 0., y))
                            .max(s.at(x, 0., y + 16.))
                            .max(s.at(x + 16., 0., y + 16.))
                            < -EPS
                    }) {
                        continue;
                    }
                    out.cells.entry((i, j)).or_default().push(k);
                }
            }
        }
        Ok(out)
    }
    fn near(&self, b: [f64; 4]) -> Result<Vec<usize>> {
        if self.prisms.is_empty() {
            return Ok(Vec::new());
        }
        let left = cell(b[0]).max(self.lo[0]);
        let right = cell(b[2]).min(self.hi[0]);
        let bottom = cell(b[1]).max(self.lo[1]);
        let top = cell(b[3]).min(self.hi[1]);
        if left > right || bottom > top {
            return Ok(Vec::new());
        }
        ensure!(
            (right as i64 - left as i64 + 1) * (top as i64 - bottom as i64 + 1) <= MAX_WORK as i64,
            "tunnel lookup exceeds preparation budget"
        );
        let mut seen = BTreeSet::new();
        let mut hits = Vec::new();
        // Source order is row-major cells, followed by first-seen prism order.
        for j in bottom..=top {
            for i in left..=right {
                if let Some(ids) = self.cells.get(&(i, j)) {
                    for &k in ids {
                        if seen.insert(k) {
                            hits.push(k);
                        }
                    }
                }
            }
        }
        Ok(hits)
    }
}
#[derive(Clone, Copy)]
struct Face {
    ids: [usize; 3],
    sided: bool,
    policy: Visibility,
    material: crate::MaterialFamily,
    role: crate::render_roles::Role,
}
fn fan(
    r: &[usize],
    to: &mut Vec<Face>,
    sided: bool,
    policy: Visibility,
    material: crate::MaterialFamily,
    role: crate::render_roles::Role,
) -> Result<()> {
    ensure!(
        to.len().saturating_add(r.len().saturating_sub(2)) <= MAX_FACES,
        "tunnel cuts exceed face budget"
    );
    for i in 1..r.len().saturating_sub(1) {
        to.push(Face {
            ids: [r[0], r[i], r[i + 1]],
            sided,
            policy,
            material,
            role,
        });
    }
    Ok(())
}
pub fn split(mesh: Mesh, index: &Index) -> Result<Mesh> {
    mesh.validate_materials()?;
    crate::render_roles::validate(&mesh.render_roles, mesh.vertices.len())?;
    if index.prisms.is_empty() {
        return Ok(mesh);
    }
    ensure!(
        mesh.vertices.len().is_multiple_of(3) && mesh.vertices.len() <= MAX_VERTICES,
        "invalid or excessive tunnel cut input"
    );
    let mut points = mesh
        .vertices
        .iter()
        .map(|v| {
            [
                v.position[0] as f64,
                v.position[1] as f64,
                v.position[2] as f64,
                v.normal[0] as f64,
                v.normal[1] as f64,
                v.normal[2] as f64,
                v.color[0] as f64,
                v.color[1] as f64,
                v.color[2] as f64,
                v.uv[0] as f64,
                v.uv[1] as f64,
            ]
        })
        .collect::<Vec<_>>();
    ensure!(
        points.iter().flatten().all(|x| x.is_finite()),
        "nonfinite tunnel cut input"
    );
    let mut outside = Vec::new();
    let mut inside = Vec::new();
    let mut work = 0_usize;
    let mut sided = mesh.double_sided.iter().peekable();
    let mut policies = mesh.visibility.iter().peekable();
    let mut materials = mesh.materials.iter().peekable();
    let mut roles = mesh.render_roles.iter().peekable();
    for start in (0..mesh.vertices.len()).step_by(3) {
        while sided.peek().is_some_and(|r| r.end <= start) {
            sided.next();
        }
        let sided = sided.peek().is_some_and(|r| r.start <= start);
        while policies.peek().is_some_and(|r| r.vertices.end <= start) {
            policies.next();
        }
        let policy = policies
            .peek()
            .filter(|r| r.vertices.start <= start)
            .map_or(Visibility::default(), |r| r.policy);
        while materials.peek().is_some_and(|r| r.vertices.end <= start) {
            materials.next();
        }
        let material = materials
            .peek()
            .filter(|r| r.vertices.start <= start)
            .map_or(crate::MaterialFamily::default(), |r| r.family);
        while roles.peek().is_some_and(|r| r.vertices.end <= start) {
            roles.next();
        }
        let role = roles
            .peek()
            .filter(|r| r.vertices.start <= start)
            .map_or(crate::render_roles::Role::default(), |r| r.role);
        let ids = [start, start + 1, start + 2];
        let [a, b, c] = ids.map(|i| points[i]);
        let bounds = [
            a[0].min(b[0]).min(c[0]),
            -a[2].max(b[2]).max(c[2]),
            a[0].max(b[0]).max(c[0]),
            -a[2].min(b[2]).min(c[2]),
        ];
        let lo = a[1].min(b[1]).min(c[1]);
        let hi = a[1].max(b[1]).max(c[1]);
        let mut parts = None;
        for k in index.near(bounds)? {
            let prism = &index.prisms[k];
            let [x0, y0, x1, y1] = bounds;
            let p = prism.bounds;
            if x0 > p[2]
                || x1 < p[0]
                || y0 > p[3]
                || y1 < p[1]
                || lo > prism.top
                || hi < prism.bottom
            {
                continue;
            }
            let mut rest = Vec::new();
            for part in parts.take().unwrap_or_else(|| vec![ids.to_vec()]) {
                let mut saved = Vec::new();
                let mut kept = part.clone();
                for plane in &prism.sides {
                    work = work.saturating_add(kept.len());
                    ensure!(work <= MAX_WORK, "tunnel split exceeds preparation budget");
                    let d = kept
                        .iter()
                        .map(|&i| {
                            let p = points[i];
                            plane.at(p[0], p[1], -p[2])
                        })
                        .collect::<Vec<_>>();
                    if d.iter().all(|v| *v >= -EPS) {
                        continue;
                    }
                    if d.iter().all(|v| *v <= EPS) {
                        kept.clear();
                        break;
                    }
                    let mut yes = Vec::new();
                    let mut no = Vec::new();
                    for i in 0..kept.len() {
                        let j = (i + 1) % kept.len();
                        let v = d[i];
                        let w = d[j];
                        if v >= -EPS {
                            yes.push(kept[i]);
                        }
                        if v <= EPS {
                            no.push(kept[i]);
                        }
                        if (v > EPS && w < -EPS) || (v < -EPS && w > EPS) {
                            ensure!(
                                points.len() < MAX_VERTICES,
                                "tunnel intersections exceed preparation budget"
                            );
                            let a = points[kept[i]];
                            let b = points[kept[j]];
                            let t = v / (v - w);
                            let id = points.len();
                            points.push(std::array::from_fn(|k| a[k] + t * (b[k] - a[k])));
                            yes.push(id);
                            no.push(id);
                        }
                    }
                    saved.push(no);
                    kept = yes;
                }
                if kept.len() < 3 {
                    rest.push(part);
                } else {
                    fan(
                        &kept,
                        &mut inside,
                        sided,
                        Visibility {
                            earth_bore: true,
                            ..policy
                        },
                        material,
                        role,
                    )?;
                    rest.extend(saved);
                }
                ensure!(rest.len() <= 65_536, "too many tunnel split parts");
            }
            parts = Some(rest);
            if parts.as_ref().is_some_and(Vec::is_empty) {
                break;
            }
        }
        for part in parts.unwrap_or_else(|| vec![ids.to_vec()]) {
            fan(&part, &mut outside, sided, policy, material, role)?;
        }
    }
    if inside.is_empty() {
        return Ok(mesh);
    }
    let mut out = Mesh::default();
    for face in outside.into_iter().chain(inside) {
        let start = out.vertices.len();
        for id in face.ids {
            let p = points[id];
            out.vertices.push(Vertex {
                position: [p[0] as f32, p[1] as f32, p[2] as f32],
                normal: [p[3] as f32, p[4] as f32, p[5] as f32],
                color: [p[6] as f32, p[7] as f32, p[8] as f32],
                uv: [p[9] as f32, p[10] as f32],
            });
        }
        if face.sided {
            if let Some(last) = out.double_sided.last_mut().filter(|r| r.end == start) {
                last.end = start + 3;
            } else {
                out.double_sided.push(start..start + 3);
            }
        }
        if face.policy != Visibility::default() {
            if let Some(last) = out
                .visibility
                .last_mut()
                .filter(|r| r.vertices.end == start && r.policy == face.policy)
            {
                last.vertices.end = start + 3;
            } else {
                out.visibility.push(VisibilityRange {
                    vertices: start..start + 3,
                    policy: face.policy,
                });
            }
        }
        if face.role != crate::render_roles::Role::Opaque {
            if let Some(last) = out
                .render_roles
                .last_mut()
                .filter(|r| r.vertices.end == start && r.role == face.role)
            {
                last.vertices.end = start + 3;
            } else {
                out.render_roles.push(crate::render_roles::Range {
                    vertices: start..start + 3,
                    role: face.role,
                });
            }
        }
        if face.material != crate::MaterialFamily::default() {
            if let Some(last) = out
                .materials
                .last_mut()
                .filter(|r| r.vertices.end == start && r.family == face.material)
            {
                last.vertices.end = start + 3;
            } else {
                out.materials.push(crate::MaterialRange {
                    vertices: start..start + 3,
                    family: face.material,
                });
            }
        }
    }
    Ok(out)
}
