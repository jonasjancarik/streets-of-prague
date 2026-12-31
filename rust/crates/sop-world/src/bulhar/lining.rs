//! Wilsonova is a short covered box with an open cutting at each end.
//! Clipping the lining by the top surface (which includes the road below
//! the flyover) used to open holes in both retaining walls and the roof.
use super::{EAST, Point, WEST, floor};
use crate::{
    Mesh,
    tunnel_interior::{Part, Shell, Source},
};
use anyhow::{Context, Result};

type P = [f64; 3];
const CLEAR: f64 = 4.55;

#[derive(Clone, Copy)]
struct Section {
    // Points on the two outer edges of the actual floor polygon,
    // from west to east. Wall heights are relative to the rail grade.
    edges: [Point; 2],
    walls: [f64; 2],
}

impl Section {
    fn new(s: Point, n: Point, south: f64, north: f64) -> Self {
        Self {
            edges: [s, n],
            walls: [south, north],
        }
    }

    fn between(self, next: Self, t: f64) -> Self {
        let lerp = |a: Point, b: Point| [0, 1].map(|i| a[i] + (b[i] - a[i]) * t);
        Self {
            edges: [0, 1].map(|i| lerp(self.edges[i], next.edges[i])),
            walls: lerp(self.walls, next.walls),
        }
    }

    fn point(self, side: usize, h: f64, inset: f64) -> Result<P> {
        let [x, y] = self.edges[side];
        let [a, b] = self.edges[1 - side];
        let len = (a - x).hypot(b - y);
        let x = x + (a - x) * inset / len;
        let y = y + (b - y) * inset / len;
        Ok([
            x,
            y,
            floor(x, y).context("Wilsonova lining outside surveyed floor")? + h,
        ])
    }
}

fn quad(
    mesh: &mut Mesh,
    part: Part,
    points: [P; 4],
    uv: [Point; 4],
    emit: &mut Source<'_>,
) -> Result<()> {
    for indices in [[0, 1, 2], [0, 2, 3]] {
        let t = indices.map(|j| points[j]);
        emit(part, t)?;
        let first = mesh.vertices.len();
        mesh.triangle(
            t.map(|[x, y, z]| sop_core::render_position(x, y, z)),
            [0.14, 0.13, 0.12],
        );
        for (v, j) in mesh.vertices[first..].iter_mut().zip(indices) {
            v.uv = uv[j].map(|d| d as f32);
        }
    }
    Ok(())
}

pub(crate) fn lining(tile: i32, emit: &mut Source<'_>) -> Result<Shell> {
    let a = WEST.boundary;
    let b = EAST.boundary;
    let seam = Section::new(a[9], a[8], 4.7, 1.55);
    // Outer returns follow the banks and end clear of the pavement.
    // The soffit spans just the ramp. The deck further west is separate.
    let west = [
        Section::new([-2095.3, 2889.85], [-2092.7, 2897.7], 0.25, 0.20),
        Section::new(a[2], a[5], 2.65, 0.98),
        Section::new(a[1], a[6], 2.45, 1.25),
        Section::new(a[0], a[7], 3.05, 1.35),
        seam,
    ];
    let east = [
        seam,
        Section::new(b[9], b[0], 5.3, 5.3),
        Section::new(b[8], b[1], 5.3, 5.3),
        Section::new(b[7], b[2], 5.3, 5.3),
        Section::new(b[6], b[3], 5.3, 5.3),
        Section::new([-2023.2, 2910.00], [-2026.1, 2918.3], 3.1, 3.8),
        Section::new([-2018.1, 2914.7], [-2022.0, 2922.15], 0.35, 0.25),
    ];
    let rows = if tile == 60 { &west[..] } else { &east[..] };
    let mut shell = Shell {
        roof: Mesh::default(),
        walls: Mesh::default(),
    };
    let mut along = if tile == 60 { 0. } else { 30. };
    for (j, pair) in rows.windows(2).enumerate() {
        let covered = tile == 61 && (1..=3).contains(&j);
        let mut a = pair[0];
        let n = 8;
        for i in 1..=n {
            let b = pair[0].between(pair[1], i as f64 / n as f64);
            let [x, y] = a.edges[0];
            let end = along + (b.edges[0][0] - x).hypot(b.edges[0][1] - y);
            for k in 0..2 {
                let (u, v, s, t) = if k == 1 {
                    (a, b, along, end)
                } else {
                    (b, a, end, along)
                };
                let (l, r) = (u.walls[k], v.walls[k]);
                let pts = [
                    u.point(k, -0.20, 0.045)?,
                    v.point(k, -0.20, 0.045)?,
                    v.point(k, r, 0.045)?,
                    u.point(k, l, 0.045)?,
                ];
                quad(
                    &mut shell.walls,
                    Part::Wall,
                    pts,
                    [
                        [s / 4.8, 0.],
                        [t / 4.8, 0.],
                        [t / 4.8, r / 5.4],
                        [s / 4.8, l / 5.4],
                    ],
                    emit,
                )?;
                let cap = [pts[3], pts[2], v.point(k, r, -0.32)?, u.point(k, l, -0.32)?];
                quad(
                    &mut shell.walls,
                    Part::Wall,
                    cap,
                    [
                        [s / 4.8, 0.9],
                        [t / 4.8, 0.9],
                        [t / 4.8, 0.97],
                        [s / 4.8, 0.97],
                    ],
                    emit,
                )?;
            }
            if covered {
                let pts = [
                    a.point(0, CLEAR, 0.)?,
                    a.point(1, CLEAR, 0.)?,
                    b.point(1, CLEAR, 0.)?,
                    b.point(0, CLEAR, 0.)?,
                ];
                let (s, t) = (along / 6.4, end / 6.4);
                quad(
                    &mut shell.roof,
                    Part::Roof,
                    pts,
                    [[s, 0.], [s, 1.], [t, 1.], [t, 0.]],
                    emit,
                )?;
            }
            along = end;
            a = b;
        }
    }
    if tile == 61 {
        for p in [east[1], east[4]] {
            let pts = [
                p.point(0, CLEAR, -0.32)?,
                p.point(1, CLEAR, -0.32)?,
                p.point(1, 5.3, -0.32)?,
                p.point(0, 5.3, -0.32)?,
            ];
            quad(
                &mut shell.walls,
                Part::Wall,
                pts,
                [[0., 0.83], [1.7, 0.83], [1.7, 0.98], [0., 0.98]],
                emit,
            )?;
        }
    }
    shell.walls.double_sided.push(0..shell.walls.vertices.len());
    Ok(shell)
}
