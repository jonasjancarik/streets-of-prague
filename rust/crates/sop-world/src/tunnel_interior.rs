//! Source tunnelInterior.ts: covered soffits and inward lining, fitted to the
//! actual floor/cross section. Open ramps and mouths keep daylight. UVs are kept
//! in the uploaded vertices for the later tunnel finish materials.
use crate::{Mesh, Vertex, Visibility, VisibilityRange, bounded::Polygon};
use anyhow::{Result, ensure};
#[derive(Clone, Copy)]
struct Frame {
    x: f64,
    y: f64,
    dx: f64,
    dy: f64,
    length: f64,
    before: f64,
    after: f64,
}
fn frames(lines: &[Vec<[f64; 2]>], bounds: Option<[f64; 4]>) -> Result<Vec<Frame>> {
    let mut out = Vec::new();
    let on_edge = |p: [f64; 2]| {
        bounds.is_some_and(|b| {
            (p[0] - b[0])
                .abs()
                .min((p[0] - b[2]).abs())
                .min((p[1] - b[1]).abs())
                .min((p[1] - b[3]).abs())
                < 0.1
        })
    };
    let continuation = bounds.map_or(0., |b| (b[2] - b[0]).hypot(b[3] - b[1]));
    for line in lines {
        ensure!(
            line.iter().flatten().all(|v| v.is_finite()),
            "nonfinite tunnel guide"
        );
        let length = line
            .windows(2)
            .map(|p| (p[1][0] - p[0][0]).hypot(p[1][1] - p[0][1]))
            .sum::<f64>();
        ensure!(length.is_finite(), "excessive tunnel guide");
        let mut before = 0.;
        for p in line.windows(2) {
            let a = p[0];
            let b = p[1];
            let d = (b[0] - a[0]).hypot(b[1] - a[1]);
            if d < 0.02 {
                continue;
            }
            out.push(Frame {
                x: a[0],
                y: a[1],
                dx: (b[0] - a[0]) / d,
                dy: (b[1] - a[1]) / d,
                length: d,
                before: if on_edge(line[0]) {
                    continuation
                } else {
                    before
                },
                after: if on_edge(*line.last().unwrap()) {
                    continuation
                } else {
                    length - before - d
                },
            });
            before += d;
            ensure!(out.len() <= 65_536, "too many tunnel guides");
        }
    }
    Ok(out)
}
#[derive(Clone, Copy)]
struct Slice {
    x: f64,
    y: f64,
    floor: f64,
    ceiling: f64,
    along: f64,
    across: f64,
    inside: f64,
}
fn clip(points: &[Slice]) -> Vec<Slice> {
    let mut out = Vec::new();
    for i in 0..points.len() {
        let a = points[i];
        let b = points[(i + 1) % points.len()];
        if a.inside >= 0. {
            out.push(a);
        }
        if (a.inside >= 0.) == (b.inside >= 0.) {
            continue;
        }
        let t = a.inside / (a.inside - b.inside);
        let lerp = |a, b| a + (b - a) * t;
        out.push(Slice {
            x: lerp(a.x, b.x),
            y: lerp(a.y, b.y),
            floor: lerp(a.floor, b.floor),
            ceiling: lerp(a.ceiling, b.ceiling),
            along: lerp(a.along, b.along),
            across: lerp(a.across, b.across),
            inside: 0.,
        });
    }
    out
}
struct Guide<'a, G, F> {
    polys: &'a [Polygon],
    axes: Vec<Frame>,
    fallback: Frame,
    ground: G,
    floor: F,
}
impl<G: Fn(f64, f64) -> f64, F: Fn(f64, f64) -> f64> Guide<'_, G, F> {
    fn nearest(&self, x: f64, y: f64) -> Frame {
        let mut guide = self.fallback;
        let mut best = f64::INFINITY;
        for &a in &self.axes {
            let t = ((x - a.x) * a.dx + (y - a.y) * a.dy).clamp(0., a.length);
            let d = (x - a.x - t * a.dx).powi(2) + (y - a.y - t * a.dy).powi(2);
            if d < best {
                best = d;
                guide = a;
            }
        }
        guide
    }
    fn slice(&self, x: f64, y: f64) -> Result<Slice> {
        let a = self.nearest(x, y);
        let ux = a.dx;
        let uy = a.dy;
        let nx = -uy;
        let ny = ux;
        let mut cuts = Vec::new();
        for poly in self.polys {
            for ring in poly {
                for i in 0..ring.len() {
                    let p = ring[i];
                    let q = ring[(i + 1) % ring.len()];
                    let u = (p[0] - x) * ux + (p[1] - y) * uy;
                    let v = (q[0] - x) * ux + (q[1] - y) * uy;
                    if (u > 0.) == (v > 0.) {
                        continue;
                    }
                    let t = u / (u - v);
                    cuts.push(
                        (p[0] + (q[0] - p[0]) * t - x) * nx + (p[1] + (q[1] - p[1]) * t - y) * ny,
                    );
                }
            }
        }
        cuts.sort_by(f64::total_cmp);
        let mut offset = 0.;
        let mut across = 0.5;
        let mut width = 7.;
        for pair in cuts.as_chunks::<2>().0 {
            let [lo, hi] = *pair;
            if lo <= 0.08 && hi >= -0.08 && hi - lo > 0.05 {
                width = hi - lo;
                offset = (lo + hi) / 2.;
                across = (-lo / (hi - lo)).clamp(0., 1.);
                break;
            }
        }
        let cx = x + offset * nx;
        let cy = y + offset * ny;
        let h = (self.floor)(x, y);
        let depth = (self.ground)(cx, cy) - (self.floor)(cx, cy);
        let along = (x - a.x) * ux + (y - a.y) * uy;
        let covered = if self.axes.is_empty() {
            f64::INFINITY
        } else {
            (a.before + along).min(a.after + a.length - along)
        };
        let clearance = if self.axes.is_empty() {
            (depth - 0.52).clamp(2.65, 5.05)
        } else {
            (3.3 + width * 0.105).min(4.95)
        } - 0.14 * (2. * across - 1.).powi(2);
        let cover = depth.min((self.ground)(x, y) - h);
        let out = Slice {
            x,
            y,
            floor: h,
            ceiling: h + clearance.min(cover - 0.5),
            along: along + a.x * ux + a.y * uy,
            across,
            inside: covered.min(cover - if self.axes.is_empty() { 3.18 } else { 2.9 }),
        };
        ensure!(
            [out.floor, out.ceiling, out.along, out.across, out.inside]
                .iter()
                .all(|x| x.is_finite()),
            "nonfinite tunnel section"
        );
        Ok(out)
    }
}
pub struct Shell {
    pub roof: Mesh,
    pub walls: Mesh,
}
fn vertex(p: Slice, ceiling: bool, normal: [f64; 3], color: [f32; 3]) -> Vertex {
    Vertex {
        position: [
            p.x as f32,
            if ceiling { p.ceiling } else { p.floor } as f32,
            -p.y as f32,
        ],
        normal: normal.map(|x| x as f32),
        color,
        uv: [(p.along / 6.4) as f32, p.across as f32],
    }
}
pub fn interior(
    polys: &[Polygon],
    floor_mesh: &Mesh,
    lines: &[Vec<[f64; 2]>],
    bounds: [f64; 4],
    ground: impl Fn(f64, f64) -> f64,
    floor: impl Fn(f64, f64) -> f64,
) -> Result<Shell> {
    ensure!(
        floor_mesh.vertices.len().is_multiple_of(3) && floor_mesh.vertices.len() <= 1_048_576,
        "invalid tunnel floor mesh"
    );
    let axes = frames(lines, Some(bounds))?;
    let rings = polys
        .iter()
        .flat_map(|p| p.iter())
        .filter(|r| !r.is_empty())
        .map(|r| {
            let mut r = r.clone();
            r.push(r[0]);
            r
        })
        .collect::<Vec<_>>();
    let mut fallback = frames(&rings, None)?;
    fallback.sort_by(|a, b| b.length.total_cmp(&a.length));
    let mut out = Shell {
        roof: Mesh::default(),
        walls: Mesh::default(),
    };
    let Some(&fallback) = fallback.first() else {
        return Ok(out);
    };
    let count = polys
        .iter()
        .flat_map(|p| p.iter())
        .map(Vec::len)
        .sum::<usize>();
    ensure!(
        count
            .saturating_mul(floor_mesh.vertices.len())
            .saturating_mul(axes.len().max(1))
            <= 134_217_728,
        "tunnel sections exceed preparation budget"
    );
    let guide = Guide {
        polys,
        axes,
        fallback,
        ground,
        floor,
    };
    let roof_color = [crate::linear(70), crate::linear(68), crate::linear(62)];
    let wall_color = [crate::linear(85), crate::linear(79), crate::linear(70)];
    for tri in floor_mesh.vertices.as_chunks::<3>().0 {
        let samples = tri
            .iter()
            .map(|v| guide.slice(v.position[0] as f64, -v.position[2] as f64))
            .collect::<Result<Vec<_>>>()?;
        let cut = clip(&samples);
        for j in 1..cut.len().saturating_sub(1) {
            for k in [0, j + 1, j] {
                out.roof
                    .vertices
                    .push(vertex(cut[k], true, [0., -1., 0.], roof_color));
            }
        }
    }
    let mut work = 0_usize;
    for poly in polys {
        for ring in poly {
            for i in 0..ring.len() {
                let a = ring[i];
                let b = ring[(i + 1) % ring.len()];
                let len = (b[0] - a[0]).hypot(b[1] - a[1]);
                ensure!(
                    len.is_finite() && len <= 2_097_152.,
                    "invalid tunnel wall edge"
                );
                if len < 0.05 {
                    continue;
                }
                let mx = (a[0] + b[0]) / 2.;
                let my = (a[1] + b[1]) / 2.;
                let near = guide.nearest(mx, my);
                if (mx - bounds[0])
                    .abs()
                    .min((mx - bounds[2]).abs())
                    .min((my - bounds[1]).abs())
                    .min((my - bounds[3]).abs())
                    < 0.02
                {
                    continue;
                }
                let dx = (b[0] - a[0]) / len;
                let dy = (b[1] - a[1]) / len;
                if (dx * near.dx + dy * near.dy).abs() < 0.42 {
                    continue;
                }
                let n = (len / 2.).ceil() as usize;
                work = work.saturating_add(n);
                ensure!(
                    work.saturating_mul(count)
                        .saturating_mul(guide.axes.len().max(1))
                        <= 134_217_728,
                    "tunnel walls exceed preparation budget"
                );
                let s = guide.slice(mx, my)?;
                let side = if s.across < 0.5 { 1. } else { -1. };
                let nx = -near.dy * side;
                let ny = near.dx * side;
                let mut first = guide.slice(a[0], a[1])?;
                for j in 1..=n {
                    let next = guide.slice(
                        a[0] + (b[0] - a[0]) * j as f64 / n as f64,
                        a[1] + (b[1] - a[1]) * j as f64 / n as f64,
                    )?;
                    let ends = clip(&[first, next]);
                    if let Some(&l) = ends.first()
                        && let Some(&r) = ends.iter().find(|q| (q.x - l.x).hypot(q.y - l.y) > 0.015)
                    {
                        let ps = [(l, false), (r, false), (r, true), (l, true)].map(|(p, top)| {
                            let h = if top {
                                p.ceiling + 0.025
                            } else {
                                p.floor + 0.01
                            };
                            Vertex {
                                position: [
                                    (p.x + 0.025 * nx) as f32,
                                    h as f32,
                                    (-p.y - 0.025 * ny) as f32,
                                ],
                                normal: [nx as f32, 0., -ny as f32],
                                color: wall_color,
                                uv: [
                                    (p.along / 4.8) as f32,
                                    ((h - p.floor) / 5.15).max(0.) as f32,
                                ],
                            }
                        });
                        for k in [0, 1, 2, 0, 2, 3] {
                            out.walls.vertices.push(ps[k]);
                        }
                    }
                    first = next;
                }
            }
        }
    }
    if !out.walls.vertices.is_empty() {
        out.walls.double_sided.push(0..out.walls.vertices.len());
    }
    for mesh in [&mut out.roof, &mut out.walls] {
        if !mesh.vertices.is_empty() {
            mesh.visibility.push(VisibilityRange {
                vertices: 0..mesh.vertices.len(),
                policy: Visibility {
                    street_only: true,
                    ..Default::default()
                },
            });
        }
    }
    Ok(out)
}
