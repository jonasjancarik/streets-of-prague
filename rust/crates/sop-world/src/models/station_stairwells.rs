//! Source map/stationStairwells.ts. Build only on the owning tile, using
//! the same ground and Float32 transform boundaries as the street fixtures.
use super::hatch_geometry::{Geometry, box_geometry, cylinder, torus};
use crate::{Mesh, Vertex, bounded::World};
use anyhow::{Context, Result, ensure};
use glam::{DMat4, DQuat, DVec3 as V};
use std::f64::consts::{PI, TAU};
const STEEL: u32 = 0x344c49;
const ALUMINIUM: u32 = 0x9ba9a5;
const CONCRETE: u32 = 0x8b8677;
pub(crate) const FRAME: usize = 10158;
pub(crate) const PANE: usize = 1224;
pub(crate) struct Stairwells {
    pub frame: Mesh,
    pub glass: Mesh,
}
fn color(c: u32) -> [f32; 3] {
    [(c >> 16) as u8, (c >> 8) as u8, c as u8].map(|b| {
        let s = f64::from(b) / 255.;
        if s < 0.04045 {
            (s * 0.0773993808) as f32
        } else {
            (s * 0.9478672986 + 0.0521327014).powf(2.4) as f32
        }
    })
}
fn emit(mesh: &mut Mesh, g: Geometry, paint: u32) {
    let color = color(paint);
    for id in g.indices {
        mesh.vertices.push(Vertex {
            position: g.positions[id as usize],
            normal: g.normals[id as usize],
            color,
            uv: [0.; 2],
        });
    }
}
fn open(radius: f64, height: f64, n: usize) -> Geometry {
    let mut g = cylinder(radius, radius, height, n);
    g.indices.truncate(n * 6);
    g.positions.truncate(2 * (n + 1));
    g.normals.truncate(2 * (n + 1));
    g
}
fn cap(radius: f64) -> Geometry {
    let mut g = Geometry::default();
    for y in 0..=8 {
        let theta = (y as f64 / 8.) * (PI / 2.);
        for x in 0..=24 {
            let phi = (x as f64 / 24.) * TAU;
            let p = V::new(
                -radius * phi.cos() * theta.sin(),
                radius * theta.cos(),
                radius * phi.sin() * theta.sin(),
            );
            g.vertex(p, p.normalize());
        }
    }
    for y in 0..8 {
        for x in 0..24 {
            let b = y * 25 + x;
            if y != 0 {
                g.indices.extend([b + 1, b, b + 26]);
            }
            g.indices.extend([b, b + 25, b + 26]);
        }
    }
    g
}
struct Parts<'a> {
    mesh: &'a mut Mesh,
    base: V,
}
impl Parts<'_> {
    fn part(&mut self, mut g: Geometry, c: u32) {
        g.transform(DMat4::from_rotation_y(0.43));
        g.transform(DMat4::from_translation(self.base));
        emit(self.mesh, g, c);
    }
    fn beam(&mut self, a: V, b: V, width: f64, c: u32) {
        let axis = b - a;
        let mut g = open(width, axis.length(), 5);
        let d = axis.normalize();
        let q = DQuat::from_xyzw(d.z, 0., -d.x, 1. + d.y).normalize();
        g.transform(DMat4::from_quat(q));
        g.transform(DMat4::from_translation(a + axis * 0.5));
        self.part(g, c);
    }
    fn hoop(&mut self, r: f64, h: f64, gauge: f64, c: u32) {
        let mut g = torus(r, gauge, 5, 24);
        g.transform(DMat4::from_rotation_x(PI / 2.));
        g.transform(DMat4::from_translation(V::Y * h));
        self.part(g, c);
    }
    fn tread(&mut self, size: V, at: V, a: f64, c: u32) {
        let mut g = box_geometry(size.x, size.y, size.z, 1);
        g.transform(DMat4::from_translation(at));
        g.transform(DMat4::from_rotation_y(-a));
        self.part(g, c);
    }
    fn build(&mut self, r: f64, spring: f64) {
        let point = |a: f64, r: f64, h: f64| V::new(r * a.cos(), h, r * a.sin());
        for i in 0..12 {
            let a = TAU * i as f64 / 12.;
            self.beam(
                point(a, r, 0.15),
                point(a, r, spring),
                if i % 3 == 0 { 0.048 } else { 0.031 },
                STEEL,
            );
        }
        for cross in [false, true] {
            for offset in [-0.72, 0., 0.72] {
                let across = r * offset;
                let arch = (r * r - across * across).sqrt();
                let mut previous = None;
                for j in 0..=16 {
                    let theta = PI * j as f64 / 16.;
                    let u = arch * theta.cos();
                    let next = V::new(
                        if cross { across } else { u },
                        spring + arch * theta.sin(),
                        if cross { u } else { across },
                    );
                    if let Some(old) = previous {
                        self.beam(old, next, if cross { 0.037 } else { 0.052 }, STEEL);
                    }
                    if j == 0 || j == 16 {
                        self.beam(V::new(next.x, 0.18, next.z), next, 0.042, STEEL);
                    }
                    previous = Some(next);
                }
            }
        }
        for h in [0.22, 2.15, 3.25, 5.4, spring] {
            self.hoop(r, h, 0.044, STEEL);
        }
        self.hoop(
            r * (PI / 4.).cos(),
            spring + r * (PI / 4.).sin(),
            0.028,
            STEEL,
        );
        self.hoop(r, 0.13, 0.085, ALUMINIUM);
        let mut disc = cylinder(r * 0.97, r * 0.97, 0.20, 24);
        disc.transform(DMat4::from_translation(V::Y * 0.1));
        self.part(disc, 0x565852);
        let (outer, inner) = (r * 0.77, r * 0.27);
        let mut rail = None;
        for i in 0..=12 {
            let a = -0.8 * PI + i as f64 * 0.15;
            let h = 0.23 + i as f64 * 0.15;
            self.tread(
                V::new(outer - inner, 0.12, outer * 0.18),
                V::new((outer + inner) / 2., h, 0.),
                a,
                CONCRETE,
            );
            let hand = point(a, outer, h + 0.93);
            if i % 3 == 0 {
                self.beam(point(a, outer, h), hand, 0.032, STEEL);
            }
            if let Some(old) = rail {
                self.beam(old, hand, 0.042, ALUMINIUM);
            }
            rail = Some(hand);
        }
        self.tread(
            V::new(outer - inner, 0.16, 1.04),
            V::new((outer + inner) / 2., 2.03, 0.48),
            -0.8 * PI + 12. * 0.15,
            CONCRETE,
        );
        self.tread(
            V::new(1., 2.86, 0.95),
            V::new(0.1, 1.43, 0.05),
            0.,
            0x838e87,
        );
        let door = |x, h| V::new(x, h, -(r * r - 0.65 * 0.65).sqrt());
        for x in [-0.65, 0., 0.65] {
            self.beam(door(x, 0.16), door(x, 2.34), 0.038, STEEL);
        }
        self.beam(door(-0.65, 2.34), door(0.65, 2.34), 0.047, STEEL);
        for (x, y) in [(-0.54, -0.1), (0.1, 0.54)] {
            self.beam(door(x, 1.02), door(y, 1.02), 0.028, ALUMINIUM);
        }
    }
}

pub(crate) fn prepare(
    w: &World,
    available: usize,
    cancel: Option<&dyn Fn() -> bool>,
) -> Result<Option<Stairwells>> {
    let ways = [
        "way/839316634",
        "way/839316635",
        "way/839316636",
        "way/839316637",
    ];
    let mut ids = 0u8;
    let mut rows = [None; 4];
    let mut count = 0;
    for b in &w.tiles[0].metadata.buildings {
        if !b.own {
            continue;
        }
        let Some(i) = ways.iter().position(|id| *id == b.id) else {
            continue;
        };
        ensure!(ids & (1 << i) == 0, "duplicate station stairwell");
        ids |= 1 << i;
        rows[count] = Some(b);
        count += 1;
    }
    if count == 0 {
        return Ok(None);
    }
    let n = count * (FRAME + PANE);
    let bytes = std::mem::size_of::<Vertex>();
    // Includes one primitive at a time plus range metadata and the
    // old/new destination overlap on both appends.
    let target = (w.mesh.vertices.len() + n)
        .checked_mul(2 * bytes)
        .context("station append")?;
    ensure!(
        target
            .checked_add(n * bytes + 128 * 1024)
            .is_some_and(|p| p <= available),
        "station worker overlap"
    );
    let mut frame = Mesh::default();
    let mut glass = Mesh::default();
    frame.vertices.try_reserve_exact(count * FRAME)?;
    glass.vertices.try_reserve_exact(count * PANE)?;
    for b in rows.into_iter().flatten() {
        ensure!(
            !cancel.is_some_and(|c| c()),
            "cancelled station preparation"
        );
        let ring = b
            .rings
            .first()
            .filter(|r| r.len() >= 3)
            .context("invalid station footprint")?;
        let x = ring.iter().map(|p| p[0]).sum::<f64>() / ring.len() as f64;
        let north = ring.iter().map(|p| p[1]).sum::<f64>() / ring.len() as f64;
        let area = ring
            .iter()
            .zip(ring.iter().cycle().skip(1))
            .map(|(p, q)| p[0] * q[1] - p[1] * q[0])
            .sum::<f64>()
            / 2.;
        let r = (area.abs() / PI).sqrt();
        let base = w.capture_height(x, north);
        let spring = 220.4 - w.index.reference() - base - r;
        ensure!(
            r > 0.65 && spring.is_finite() && spring > 0.18,
            "invalid station drum"
        );
        Parts {
            mesh: &mut frame,
            base: V::new(x, base, -north),
        }
        .build(r, spring);
        let mut wall = open(r - 0.055, spring - 0.17, 24);
        wall.transform(DMat4::from_translation(V::new(
            x,
            base + (spring + 0.17) / 2.,
            -north,
        )));
        emit(&mut glass, wall, 0xb3d4d4);
        let mut g = cap(r - 0.055);
        g.transform(DMat4::from_translation(V::new(x, base + spring, -north)));
        emit(&mut glass, g, 0xb3d4d4);
    }
    ensure!(
        frame.vertices.len() == count * FRAME && glass.vertices.len() == count * PANE,
        "station primitive count {} {}",
        frame.vertices.len(),
        glass.vertices.len()
    );
    glass.double_sided.push(0..glass.vertices.len());
    crate::render_roles::mark(&mut glass, crate::render_roles::Role::StationGlass)?;
    Ok(Some(Stairwells { frame, glass }))
}
