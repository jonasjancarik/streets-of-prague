//! Source tunnelInterior.ts: covered soffits and inward lining, fitted to the
//! actual floor/cross section. Open ramps and mouths keep daylight. UVs are kept
//! in the uploaded vertices for the later tunnel finish materials.
use crate::{Mesh, Vertex, Visibility, VisibilityRange, bounded::Polygon};
use anyhow::{Result, ensure};

const MAX_WORK: usize = 134_217_728;
const MAX_OUTPUT_BYTES: usize = crate::MAX_ASSET_BYTES * 4;

struct Work {
    left: usize,
}
impl Work {
    fn charge(&mut self, amount: usize) -> Result<()> {
        ensure!(
            amount <= self.left,
            "tunnel preparation exceeds work budget"
        );
        self.left -= amount;
        Ok(())
    }
}

// Bound both retained vertex capacities, including Vec growth, before allocating.
// The shell is local until the whole operation succeeds.
fn append(mesh: &mut Mesh, other_capacity: usize, vertices: &[Vertex]) -> Result<()> {
    let max = MAX_OUTPUT_BYTES / std::mem::size_of::<Vertex>();
    let required = mesh.vertices.len().saturating_add(vertices.len());
    let available = max.saturating_sub(other_capacity);
    ensure!(required <= available, "tunnel mesh exceeds byte budget");
    if required > mesh.vertices.capacity() {
        let capacity = required
            .max(mesh.vertices.capacity().saturating_mul(2))
            .min(available);
        mesh.vertices
            .try_reserve_exact(capacity - mesh.vertices.len())?;
        ensure!(
            mesh.vertices.capacity() <= available,
            "tunnel mesh exceeds byte budget"
        );
    }
    mesh.vertices.extend_from_slice(vertices);
    Ok(())
}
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
pub(crate) fn clearance(width: f64, across: f64) -> f64 {
    (3.3 + width * 0.105).min(4.95) - 0.14 * (2. * across - 1.).powi(2)
}
fn clip(points: &[Slice], ground: &impl Fn(f64, f64) -> f64, min_cover: f64) -> Result<Vec<Slice>> {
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
        let covered = if a.inside >= 0. { a } else { b };
        let (x, y, floor) = (lerp(a.x, b.x), lerp(a.y, b.y), lerp(a.floor, b.floor));
        let cover = ground(x, y) - floor;
        ensure!(cover.is_finite(), "tunnel cut height");
        let clearance = covered.ceiling - covered.floor;
        out.push(Slice {
            x,
            y,
            floor,
            ceiling: floor
                + if cover >= min_cover - 0.001 {
                    clearance.min(cover - 0.5)
                } else {
                    clearance
                },
            along: lerp(a.along, b.along),
            across: lerp(a.across, b.across),
            inside: 0.,
        });
    }
    Ok(out)
}
struct Guide<'a, G, F> {
    polys: &'a [Polygon],
    edges: usize,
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
    fn slice(&self, x: f64, y: f64, work: &mut Work) -> Result<Slice> {
        // nearest and the cross-section walk are independent scans, not nested.
        // Four actual height calls follow the cut/width search below.
        work.charge(self.axes.len().saturating_add(self.edges).saturating_add(4))?;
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
        // A deliberately conservative local sort allowance uses the ACTUAL
        // intersections, not every polygon edge. Charge before sorting; preserve
        // the existing stable total ordering and all source math/callback order.
        work.charge(
            cuts.len()
                .saturating_mul(cuts.len())
                .saturating_add(cuts.len() / 2),
        )?;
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
            (depth - 0.52).clamp(2.65, 5.05) - 0.14 * (2. * across - 1.).powi(2)
        } else {
            clearance(width, across)
        };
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
#[derive(Clone, Copy)]
pub(crate) enum Part {
    Roof,
    Wall,
}
pub(crate) type Source<'a> = dyn FnMut(Part, [[f64; 3]; 3]) -> Result<()> + 'a;
struct Floor<I> {
    vertices: usize,
    triangles: I,
}
pub fn interior(
    polys: &[Polygon],
    floor_mesh: &Mesh,
    lines: &[Vec<[f64; 2]>],
    bounds: [f64; 4],
    ground: impl Fn(f64, f64) -> f64,
    floor: impl Fn(f64, f64) -> f64,
) -> Result<Shell> {
    interior_joined(polys, floor_mesh, lines, bounds, ground, floor, &|_, _| {
        Ok(false)
    })
}
pub(crate) type Shared<'a> = dyn Fn(f64, f64) -> Result<bool> + 'a;
pub(crate) fn interior_joined(
    polys: &[Polygon],
    floor_mesh: &Mesh,
    lines: &[Vec<[f64; 2]>],
    bounds: [f64; 4],
    ground: impl Fn(f64, f64) -> f64,
    floor: impl Fn(f64, f64) -> f64,
    shared: &Shared<'_>,
) -> Result<Shell> {
    interior_inner(
        polys,
        Floor {
            vertices: floor_mesh.vertices.len(),
            triangles: floor_mesh
                .vertices
                .as_chunks::<3>()
                .0
                .iter()
                .map(|tri| tri.map(|v| [v.position[0] as f64, -v.position[2] as f64])),
        },
        lines,
        bounds,
        ground,
        floor,
        shared,
        None,
    )
}

/// Observe the actual producer geometry, not an uploaded/recovered World Mesh.
/// Source tunnelInterior reads ground.finish Float32 floor XY. Keep that authored
/// intermediate explicitly while the independent floor physics face stays f64.
#[allow(clippy::too_many_arguments)]
pub(crate) fn interior_with_source(
    polys: &[Polygon],
    geometry: &crate::drape::Geometry,
    lines: &[Vec<[f64; 2]>],
    bounds: [f64; 4],
    ground: impl Fn(f64, f64) -> f64,
    floor: impl Fn(f64, f64) -> f64,
    shared: &Shared<'_>,
    source: &mut Source<'_>,
) -> Result<Shell> {
    ensure!(
        geometry.indices.iter().all(|i| *i < geometry.points.len()),
        "invalid tunnel source floor index"
    );
    let invalid = std::cell::Cell::new(false);
    let checked_ground = |x, y| {
        let h = ground(x, y);
        invalid.set(invalid.get() || !h.is_finite());
        h
    };
    let checked_floor = |x, y| {
        let h = floor(x, y);
        invalid.set(invalid.get() || !h.is_finite());
        h
    };
    let shell = interior_inner(
        polys,
        Floor {
            vertices: geometry.indices.len(),
            triangles: geometry.indices.as_chunks::<3>().0.iter().map(|tri| {
                tri.map(|i| {
                    let [x, y] = geometry.points[i];
                    [x as f32 as f64, -((-y) as f32) as f64]
                })
            }),
        },
        lines,
        bounds,
        checked_ground,
        checked_floor,
        shared,
        Some(source),
    );
    ensure!(!invalid.get(), "unready declared tunnel source height");
    shell
}

#[allow(clippy::too_many_arguments)]
fn interior_inner(
    polys: &[Polygon],
    floor_input: Floor<impl Iterator<Item = [[f64; 2]; 3]>>,
    lines: &[Vec<[f64; 2]>],
    bounds: [f64; 4],
    ground: impl Fn(f64, f64) -> f64,
    floor: impl Fn(f64, f64) -> f64,
    shared: &Shared<'_>,
    mut source: Option<&mut Source<'_>>,
) -> Result<Shell> {
    ensure!(
        floor_input.vertices.is_multiple_of(3) && floor_input.vertices <= 1_048_576,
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
    // Refuse the minimum roof work before allocating any shell output. The
    // cumulative meter also covers actual sorts and the later wall pass.
    ensure!(
        count
            .saturating_add(axes.len())
            .saturating_add(4)
            .saturating_mul(floor_input.vertices)
            <= MAX_WORK,
        "tunnel sections exceed preparation budget"
    );
    let mut work = Work { left: MAX_WORK };
    let min_cover = if axes.is_empty() { 3.18 } else { 2.9 };
    let guide = Guide {
        polys,
        edges: count,
        axes,
        fallback,
        ground,
        floor,
    };
    let roof_color = [crate::linear(70), crate::linear(68), crate::linear(62)];
    let wall_color = [crate::linear(85), crate::linear(79), crate::linear(70)];
    for tri in floor_input.triangles {
        let samples = tri
            .iter()
            .map(|v| guide.slice(v[0], v[1], &mut work))
            .collect::<Result<Vec<_>>>()?;
        let cut = clip(&samples, &guide.ground, min_cover)?;
        for j in 1..cut.len().saturating_sub(1) {
            work.charge(3)?;
            if let Some(emit) = source.as_deref_mut() {
                emit(
                    Part::Roof,
                    [0, j + 1, j].map(|k| [cut[k].x, cut[k].y, cut[k].ceiling]),
                )?;
            }
            append(
                &mut out.roof,
                out.walls.vertices.capacity(),
                &[0, j + 1, j].map(|k| vertex(cut[k], true, [0., -1., 0.], roof_color)),
            )?;
        }
    }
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
                work.charge(guide.axes.len().saturating_add(1))?;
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
                let off = |p: [f64; 2]| (p[0] - near.x) * -near.dy + (p[1] - near.y) * near.dx;
                let centre = off(a) * off(b) <= 0. || off(a).abs().min(off(b).abs()) < 1.;
                if (dx * near.dx + dy * near.dy).abs() < 0.42 && centre {
                    continue;
                }
                let n = (len / 2.).ceil() as usize;
                let s = guide.slice(mx, my, &mut work)?;
                let side = if s.across < 0.5 { 1. } else { -1. };
                let nx = -near.dy * side;
                let ny = near.dx * side;
                let mut first = guide.slice(a[0], a[1], &mut work)?;
                for j in 1..=n {
                    let next = guide.slice(
                        a[0] + (b[0] - a[0]) * j as f64 / n as f64,
                        a[1] + (b[1] - a[1]) * j as f64 / n as f64,
                        &mut work,
                    )?;
                    let ends = clip(&[first, next], &guide.ground, min_cover)?;
                    if ends.len() >= 2
                        && !shared((first.x + next.x) / 2., (first.y + next.y) / 2.)?
                        && let Some(&l) = ends.first()
                        && let Some(&r) = ends.iter().find(|q| (q.x - l.x).hypot(q.y - l.y) > 0.015)
                    {
                        let corners = [(l, false), (r, false), (r, true), (l, true)];
                        if let Some(emit) = source.as_deref_mut() {
                            let ps = corners.map(|(p, top)| {
                                [
                                    p.x + 0.025 * nx,
                                    p.y + 0.025 * ny,
                                    if top {
                                        p.ceiling + 0.025
                                    } else {
                                        p.floor + 0.01
                                    },
                                ]
                            });
                            for ids in [[0, 1, 2], [0, 2, 3]] {
                                emit(Part::Wall, ids.map(|i| ps[i]))?;
                            }
                        }
                        let ps = corners.map(|(p, top)| {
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
                        work.charge(6)?;
                        append(
                            &mut out.walls,
                            out.roof.vertices.capacity(),
                            &[0, 1, 2, 0, 2, 3].map(|k| ps[k]),
                        )?;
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

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::Cell;

    #[test]
    fn cut_clearance_tracks_ramp_cover_but_keeps_vertical_exits_open() -> Result<()> {
        let a = Slice {
            x: 0.,
            y: 0.,
            floor: 0.,
            ceiling: 4.,
            along: 0.,
            across: 0.5,
            inside: 1.,
        };
        let b = Slice {
            x: 2.,
            floor: 2.,
            ceiling: 2.,
            inside: -1.,
            ..a
        };
        for (ground, expected) in [(4., 3.5), (1., 5.)] {
            let cut = clip(&[a, b], &|_, _| ground, 2.9)?;
            assert_eq!(cut.len(), 3);
            for p in &cut[1..] {
                assert_eq!((p.x, p.floor, p.ceiling), (1., 1., expected));
            }
        }
        Ok(())
    }
    #[test]
    fn producer_floor_observation_preserves_shell_and_refuses_failed_capture() {
        let polys = vec![vec![vec![
            [1000.123, 2000.456],
            [1006.789, 2000.456],
            [1006.789, 2020.123],
            [1000.123, 2020.123],
        ]]];
        let bounds = [990., 1990., 1020., 2030.];
        let floor = |x: f64, y: f64| x * 0.013 + y * 0.019;
        let ground = |x: f64, y: f64| floor(x, y) + 8.;
        let mut geometry = crate::drape::Geometry::polygons(&polys).unwrap();
        geometry.subdivide(2.).unwrap();
        let uploaded = geometry.mesh(floor, [0.; 3]).unwrap();
        let ordinary = interior(&polys, &uploaded, &[], bounds, ground, floor).unwrap();
        let mut roof = Vec::new();
        let mut walls = Vec::new();
        let source = interior_with_source(
            &polys,
            &geometry,
            &[],
            bounds,
            ground,
            floor,
            &|_, _| Ok(false),
            &mut |part, t| {
                match part {
                    Part::Roof => roof.push(t),
                    Part::Wall => walls.push(t),
                };
                Ok(())
            },
        )
        .unwrap();
        for (old, new, faces) in [
            (&ordinary.roof, &source.roof, roof),
            (&ordinary.walls, &source.walls, walls),
        ] {
            assert_eq!(
                bytemuck::cast_slice::<_, u8>(&old.vertices),
                bytemuck::cast_slice::<_, u8>(&new.vertices)
            );
            assert_eq!(faces.len() * 3, new.vertices.len());
            assert!(faces.iter().flatten().any(|p| p[2] != p[2] as f32 as f64));
            for (p, v) in faces.iter().flatten().zip(&new.vertices) {
                assert_eq!(sop_core::render_position(p[0], p[1], p[2]), v.position);
            }
        }
        assert!(
            interior_with_source(
                &polys,
                &geometry,
                &[],
                bounds,
                ground,
                floor,
                &|_, _| Ok(false),
                &mut |_, _| anyhow::bail!("cancelled actual source owner")
            )
            .err()
            .unwrap()
            .to_string()
            .contains("cancelled actual source owner")
        );
        assert!(
            interior_with_source(
                &polys,
                &geometry,
                &[],
                bounds,
                ground,
                |_, _| f64::NAN,
                &|_, _| Ok(false),
                &mut |_, _| Ok(())
            )
            .err()
            .unwrap()
            .to_string()
            .contains("source height")
        );
    }

    #[test]
    fn independent_scans_and_actual_cut_sort_share_one_budget_before_callbacks() {
        let polys = vec![vec![vec![[0., 0.], [10., 0.], [10., 10.], [0., 10.]]]];
        let axes = frames(&[vec![[0., 5.], [10., 5.]]], None).unwrap();
        let calls = Cell::new(0);
        let guide = Guide {
            polys: &polys,
            edges: 4,
            fallback: axes[0],
            axes,
            ground: |_, _| {
                calls.set(calls.get() + 1);
                10.
            },
            floor: |_, _| {
                calls.set(calls.get() + 1);
                0.
            },
        };
        // One axis + four edges + four height calls + two cuts squared +
        // one pair. Another slice cannot reset the shared allowance.
        let mut work = Work { left: 14 };
        guide.slice(5., 5., &mut work).unwrap();
        assert_eq!(work.left, 0);
        assert_eq!(calls.get(), 4);
        assert!(guide.slice(5., 5., &mut work).is_err());
        assert_eq!(calls.get(), 4);

        let mut before_sort = Work { left: 13 };
        assert!(guide.slice(5., 5., &mut before_sort).is_err());
        assert_eq!(calls.get(), 4, "sort refusal precedes all height calls");
    }

    #[test]
    fn real_scan_budget_still_refuses_dense_input_before_height_or_shell_output() {
        let ring = (0..50_000)
            .map(|i| {
                let a = std::f64::consts::TAU * i as f64 / 50_000.;
                [1000. * a.cos(), 1000. * a.sin()]
            })
            .collect();
        let floor = Mesh {
            vertices: vec![
                Vertex {
                    position: [0.; 3],
                    normal: [0.; 3],
                    color: [0.; 3],
                    uv: [0.; 2]
                };
                3000
            ],
            ..Default::default()
        };
        let error = interior(
            &[vec![ring]],
            &floor,
            &[],
            [-1000., -1000., 1000., 1000.],
            |_, _| panic!("budget refusal must precede heights"),
            |_, _| panic!("budget refusal must precede heights"),
        )
        .err()
        .unwrap();
        assert_eq!(
            error.to_string(),
            "tunnel sections exceed preparation budget"
        );
    }

    #[test]
    fn output_capacity_refusal_does_not_append_or_allocate() {
        let mut mesh = Mesh::default();
        let vertex = Vertex {
            position: [0.; 3],
            normal: [0.; 3],
            color: [0.; 3],
            uv: [0.; 2],
        };
        let cap = MAX_OUTPUT_BYTES / std::mem::size_of::<Vertex>();
        assert!(append(&mut mesh, cap, &[vertex]).is_err());
        assert_eq!(mesh.vertices.capacity(), 0);
        assert!(mesh.vertices.is_empty());
        append(&mut mesh, 0, &[vertex; 3]).unwrap();
        let before = mesh.vertices.capacity();
        assert!(append(&mut mesh, cap - before, &[vertex]).is_err());
        assert_eq!(mesh.vertices.len(), 3);
        assert_eq!(mesh.vertices.capacity(), before);
    }
}
