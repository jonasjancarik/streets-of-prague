//! Authentic Source map/sheds.ts: one bounded vertex-coloured mesh per tile.
//! Pre-Float32 triangles feed rendering and the solid source receipt together.
use crate::{Mesh, Vertex, bounded::World};
use anyhow::{Context, Result, ensure};
#[derive(Clone, Copy, Debug, Default, serde::Serialize)]
pub struct Stats {
    pub requested: bool,
    pub captured: bool,
    pub bounds: Option<[[f64; 3]; 2]>,
    pub rows: usize,
    pub triangles: usize,
    pub vertices: usize,
    pub bytes: usize,
    pub phase_bytes: usize,
    pub work: u64,
    /// Cells first exceeding the wall threshold at shed paint, before passages.
    pub mask_cells: usize,
    pub mask_phase: usize,
}
const WALLS: [[f64; 3]; 5] = [
    [0.36, 0.25, 0.17],
    [0.3, 0.38, 0.27],
    [0.55, 0.53, 0.48],
    [0.62, 0.5, 0.34],
    [0.45, 0.3, 0.2],
];
const ROOFS: [[f64; 3]; 3] = [[0.2, 0.2, 0.21], [0.33, 0.3, 0.28], [0.42, 0.25, 0.2]];
const MAX_ROWS: usize = 4096;
fn corners(s: &[f64], grow: f64) -> [[f64; 2]; 4] {
    let c = s[2].cos();
    let sn = s[2].sin();
    let l = s[3] / 2. + grow;
    let w = s[4] / 2. + grow;
    [[-l, -w], [l, -w], [l, w], [-l, w]]
        .map(|[u, v]| [s[0] + u * c - v * sn, s[1] + u * sn + v * c])
}
fn validate(rows: &[Vec<f64>]) -> Result<()> {
    ensure!(rows.len() <= MAX_ROWS, "shed source row count");
    for s in rows {
        ensure!(
            s.len() >= 6 && s.len() <= 32 && s.iter().all(|v| v.is_finite()),
            "shed finite source descriptor"
        );
        ensure!(
            s[0].abs() <= 1e7
                && s[1].abs() <= 1e7
                && s[2].abs() <= 1e6
                && s[3] > 0.
                && s[3] <= 100.
                && s[4] > 0.
                && s[4] <= 100.
                && s[5] > 0.
                && s[5] <= 20.,
            "shed actual source dimensions"
        );
    }
    Ok(())
}
/// Source coordinates are east/north/height. Palette and normals are evaluated
/// in f64 before the same final Float32 arrays; no display mesh is a collider.
pub(crate) fn emit(
    rows: &[Vec<f64>],
    mut height: impl FnMut(f64, f64) -> Result<f64>,
    cancel: &dyn Fn() -> bool,
    mut triangle: impl FnMut([[f64; 3]; 3], [f64; 3], [f64; 3]) -> Result<()>,
) -> Result<Stats> {
    validate(rows)?;
    let mut stats = Stats {
        requested: true,
        rows: rows.len(),
        ..Default::default()
    };
    for s in rows {
        ensure!(!cancel(), "shed cancelled");
        let pick = (s[0] * 7.3 + s[1] * 3.1).floor().abs() as u32;
        let wall = WALLS[pick as usize % WALLS.len()];
        let roof = ROOFS[((pick as i32) >> 2) as usize % ROOFS.len()];
        let p = corners(s, 0.);
        let e = corners(s, 0.15);
        let mut z = [0.; 4];
        for (i, [x, y]) in p.iter().copied().enumerate() {
            z[i] = height(x, y)?;
            ensure!(z[i].is_finite(), "shed actual ground unavailable");
        }
        let base = z.into_iter().fold(f64::INFINITY, f64::min) - 0.1;
        let top = z.into_iter().fold(f64::NEG_INFINITY, f64::max) + s[5];
        let ridge = top + 0.45;
        let mid = |a: [f64; 2], b: [f64; 2]| [(a[0] + b[0]) / 2., (a[1] + b[1]) / 2.];
        let r0 = mid(p[3], p[0]);
        let r1 = mid(p[1], p[2]);
        let e0 = mid(e[3], e[0]);
        let e1 = mid(e[1], e[2]);
        let at = |p: [f64; 2], z: f64| [p[0], p[1], z];
        let mut tri = |a: [f64; 3], b: [f64; 3], c: [f64; 3], rgb: [f64; 3]| -> Result<()> {
            ensure!(!cancel(), "shed cancelled during faces");
            let u = std::array::from_fn::<_, 3, _>(|i| b[i] - a[i]);
            let v = std::array::from_fn::<_, 3, _>(|i| c[i] - a[i]);
            let n = [
                u[1] * v[2] - u[2] * v[1],
                u[2] * v[0] - u[0] * v[2],
                u[0] * v[1] - u[1] * v[0],
            ];
            let len = n[0].hypot(n[1]).hypot(n[2]);
            let len = if len == 0. { 1. } else { len };
            let bounds = stats
                .bounds
                .get_or_insert([[f64::INFINITY; 3], [f64::NEG_INFINITY; 3]]);
            for p in [a, b, c] {
                for i in 0..3 {
                    bounds[0][i] = bounds[0][i].min(p[i]);
                    bounds[1][i] = bounds[1][i].max(p[i]);
                }
            }
            triangle([a, b, c], rgb, n.map(|x| x / len))?;
            stats.triangles += 1;
            stats.vertices += 3;
            stats.work += 1;
            Ok(())
        };
        for k in 0..4 {
            let a = at(p[k], base);
            let b = at(p[(k + 1) % 4], base);
            let c = at(p[(k + 1) % 4], top);
            let d = at(p[k], top);
            tri(a, b, c, wall)?;
            tri(a, c, d, wall)?;
        }
        tri(at(p[1], top), at(p[2], top), at(r1, ridge), wall)?;
        tri(at(p[3], top), at(p[0], top), at(r0, ridge), wall)?;
        let low = top - 0.15 * 0.45 / (s[4] / 2.);
        for [a, b, c, d] in [
            [at(e[0], low), at(e[1], low), at(e1, ridge), at(e0, ridge)],
            [at(e[2], low), at(e[3], low), at(e0, ridge), at(e1, ridge)],
        ] {
            tri(a, b, c, roof)?;
            tri(a, c, d, roof)?;
        }
        stats.work += 4;
    }
    Ok(stats)
}
pub(crate) fn prepare(
    world: &World,
    available: usize,
    mut capture: Option<&mut crate::physics_source::Collector<'_>>,
    cancel: &dyn Fn() -> bool,
) -> Result<(Mesh, Stats)> {
    ensure!(
        world.tiles.len() == 1 && !cancel(),
        "shed actual single-tile source/cancel"
    );
    let captured = capture.is_some();
    let rows = &world.tiles[0].metadata.sheds;
    validate(rows)?;
    ensure!((rows.len() as u64)*18<=20_000_000u64.checked_sub(world.sheds.work).context("shed remaining work")?,"shed emission work before allocation");
    let count = rows.len().checked_mul(42).context("shed render corners")?;
    let bytes = std::mem::size_of::<Mesh>()
        + count * std::mem::size_of::<Vertex>()
        + std::mem::size_of::<std::ops::Range<usize>>()
        + 2048;
    ensure!(
        bytes <= available,
        "shed actual remaining worker before allocation"
    );
    let mut mesh = Mesh::default();
    mesh.vertices.try_reserve_exact(count)?;
    ensure!(
        mesh.vertices.capacity() == count,
        "shed exact render allocation"
    );
    if count > 0 {
        mesh.double_sided.try_reserve_exact(1)?;
        mesh.double_sided.push(0..count);
    }
    let mut stats = emit(
        rows,
        |x, y| {
            Ok(if world.source_ground {
                world.capture_height(x, y)
            } else {
                world.ground(x, y)
            })
        },
        cancel,
        |t, color, normal| {
            if let Some(c) = capture.as_deref_mut() {
                c.triangle(
                    crate::physics_source::Kind::Shed,
                    crate::physics_source::Provenance::Shed,
                    0,
                    crate::physics_source::Role::Solid,
                    t,
                )?;
            }
            let row = rows[(mesh.vertices.len() / 42).min(rows.len() - 1)].as_slice();
            // Drawn a hand's breadth smaller: the mesh bank's shed encloses it.
            let t = t.map(|p| [row[0] + (p[0] - row[0]) * 0.93, row[1] + (p[1] - row[1]) * 0.93, p[2] - 0.09]);
            let normal = [normal[0] as f32, normal[2] as f32, -(normal[1] as f32)];
            let color = color.map(|v| v as f32);
            for p in t {
                mesh.vertices.push(Vertex {
                    position: [p[0] as f32, p[2] as f32, -(p[1] as f32)],
                    normal,
                    color,
                    uv: [0.; 2],
                });
            }
            Ok(())
        },
    )?;
    if let Some(c) = capture {
        if rows.is_empty() {
            c.absent(crate::physics_source::Kind::Shed)?;
        } else {
            c.complete(crate::physics_source::Kind::Shed)?;
        }
    }
    crate::render_roles::mark(&mut mesh, crate::render_roles::Role::GardenShed)?;
    stats.captured = captured;
    stats.bytes = crate::pavement_laying::mesh_bytes(&mesh);
    stats.phase_bytes = bytes;
    Ok((mesh, stats))
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn source_roof_overhang_palette_and_readiness_are_preserved() -> Result<()> {
        let rows = vec![vec![-5178.17, 1346.96, -1.25, 3.6, 2.1, 2.4]];
        let mut faces = Vec::new();
        let stats = emit(
            &rows,
            |x, y| Ok(x * 0.001 + y * 0.002),
            &|| false,
            |t, c, n| {
                assert!(n.iter().all(|v| v.is_finite()));
                assert!((n.iter().map(|n| n * n).sum::<f64>() - 1.).abs() < 1e-12);
                faces.push((t, c, n));
                Ok(())
            },
        )?;
        assert_eq!((stats.rows, stats.triangles, stats.vertices), (1, 14, 42));
        assert!(faces[..10].iter().all(|f| f.1 == faces[0].1));
        assert!(faces[10..].iter().all(|f| f.1 == faces[10].1));
        let wall_top = faces[..8]
            .iter()
            .flat_map(|f| f.0)
            .map(|p| p[2])
            .fold(f64::NEG_INFINITY, f64::max);
        let roof_top = faces[10..]
            .iter()
            .flat_map(|f| f.0)
            .map(|p| p[2])
            .fold(f64::NEG_INFINITY, f64::max);
        assert!((roof_top - wall_top - 0.45).abs() < 1e-12);
        let low = faces[10..]
            .iter()
            .flat_map(|f| f.0)
            .map(|p| p[2])
            .fold(f64::INFINITY, f64::min);
        assert!((low - (wall_top - 0.15 * 0.45 / (rows[0][4] / 2.))).abs() < 1e-12);
        let old = faces.len();
        assert!(
            emit(
                &rows,
                |_, _| Ok(f64::NAN),
                &|| false,
                |_, _, _| {
                    faces.push(([[0.; 3]; 3], [0.; 3], [0.; 3]));
                    Ok(())
                }
            )
            .is_err()
        );
        assert_eq!(faces.len(), old);
        assert!(
            emit(
                &rows,
                |_, _| Ok(0.),
                &|| true,
                |_, _, _| anyhow::bail!("cancelled before faces")
            )
            .is_err()
        );
        Ok(())
    }
}
