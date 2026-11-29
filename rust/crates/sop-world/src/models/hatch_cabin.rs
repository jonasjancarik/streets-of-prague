//! Source passengerCabin.ts hatch interior, on the canonical cabin layout.
use super::hatch_geometry::{self as geo, Geometry, Piece, rgb};
use anyhow::{Result, ensure};
use glam::{DMat4, DQuat, DVec3};
use std::f64::consts::PI;
struct Cabin {
    pieces: Vec<Piece>,
}
impl Cabin {
    fn add(&mut self, color: u32, mut g: Geometry, at: DVec3) {
        g.transform(DMat4::from_translation(at));
        let mut p = Piece::new(g, rgb(color));
        p.hinges.fill([0., 0., 13.]);
        self.pieces.push(p);
    }
    fn cushion(&mut self, color: u32, at: DVec3, size: DVec3, radius: f64, recline: f64) {
        let mut g = geo::rounded_box(size.x, size.y, size.z, radius);
        if recline != 0. {
            g.transform(DMat4::from_rotation_z(recline));
        }
        g.merge_vertices();
        self.add(color, g, at);
    }
    fn cube(&mut self, color: u32, at: DVec3, size: DVec3) {
        self.add(color, geo::box_geometry(size.x, size.y, size.z, 1), at);
    }
}
pub(super) fn cabin(layout: &[f64]) -> Result<Vec<Piece>> {
    ensure!(
        layout.len() >= 12 && layout.len() <= 57 && (layout.len() - 9).is_multiple_of(3),
        "invalid hatch cabin layout length"
    );
    ensure!(
        layout.iter().all(|v| v.is_finite() && v.abs() <= 10000.),
        "invalid hatch cabin coordinates"
    );
    let (front, back, half, floor, belt, roof, roof_front, roof_back, roof_half) = (
        layout[0], layout[1], layout[2], layout[3], layout[4], layout[5], layout[6], layout[7],
        layout[8],
    );
    ensure!(
        front > back && half > 0.12 && roof_half > 0.04 && belt > floor && roof - floor > 0.4,
        "invalid hatch cabin dimensions"
    );
    ensure!(
        layout[9..].as_chunks::<3>().0.iter().all(|s| s[2] > 0.),
        "invalid hatch seat width"
    );
    let mut c = Cabin { pieces: Vec::new() };
    let v = DVec3::new;
    let (fabric, insert, trim, plastic, chrome) =
        (0x484b49, 0x555858, 0x343735, 0x505350, 0x959995);
    for &[x, blender_y, width] in layout[9..].as_chunks::<3>().0 {
        let z = -blender_y;
        let bench = width > 0.85;
        let squab = floor + 0.095;
        let shoulder = (roof - 0.23).min(floor + 0.72);
        c.cushion(fabric, v(x, squab, z), v(0.49, 0.15, width), 0.064, 0.);
        c.cushion(
            insert,
            v(x + 0.018, squab + 0.069, z),
            v(0.41, 0.048, width * 0.76),
            0.023,
            0.,
        );
        let height = shoulder - squab;
        c.cushion(
            fabric,
            v(x - 0.225, squab + height * 0.56, z),
            v(0.134, height, width),
            0.060,
            0.145,
        );
        c.cushion(
            insert,
            v(x - 0.164, squab + height * 0.56, z),
            v(0.027, height * 0.76, width * 0.69),
            0.012,
            0.145,
        );
        for side in [-1., 1.] {
            c.cushion(
                fabric,
                v(x - 0.164, squab + height * 0.50, z + side * width * 0.423),
                v(0.096, height * 0.79, width * 0.13),
                0.029,
                0.145,
            );
            c.cushion(
                fabric,
                v(x + 0.014, squab + 0.057, z + side * width * 0.416),
                v(0.403, 0.077, width * 0.15),
                0.031,
                0.,
            );
        }
        let rests: &[f64] = if bench {
            &[-width * 0.31, width * 0.31]
        } else {
            &[0.]
        };
        for &offset in rests {
            for post in [-0.069, 0.069] {
                c.cube(
                    chrome,
                    v(x - 0.25, shoulder + 0.052, z + offset + post),
                    v(0.014, 0.10, 0.014),
                );
            }
            c.cushion(
                fabric,
                v(x - 0.25, shoulder + 0.137, z + offset),
                v(0.125, 0.155, 0.237),
                0.055,
                0.11,
            );
        }
    }
    let (driver_x, driver_z, dash_top) = (layout[9], -layout[10], belt - 0.015);
    c.cushion(
        trim,
        v(front - 0.13, dash_top - 0.072, 0.),
        v(0.36, 0.146, 2. * half - 0.14),
        0.064,
        0.,
    );
    c.cushion(
        plastic,
        v(front - 0.27, dash_top - 0.15, 0.),
        v(0.12, 0.125, 2. * half - 0.24),
        0.054,
        0.,
    );
    c.cushion(
        0x252a2b,
        v(front - 0.26, dash_top + 0.015, driver_z),
        v(0.22, 0.114, 0.325),
        0.050,
        0.,
    );
    for z in [-half * 0.78, 0., half * 0.78] {
        c.cube(
            0x242728,
            v(front - 0.337, dash_top - 0.11, z),
            v(0.019, 0.056, 0.15),
        );
        for h in [-0.013, 0.011] {
            c.cube(
                0x646866,
                v(front - 0.348, dash_top - 0.11 + h, z),
                v(0.008, 0.008, 0.131),
            );
        }
    }
    let wheel_x = (front - 0.32).min(driver_x + 0.33);
    let wheel_y = (belt - 0.055).max(floor + 0.46);
    let hub = v(wheel_x, wheel_y, driver_z);
    let column = v(front - 0.24, dash_top - 0.13, driver_z) - hub;
    let mut shaft = geo::cylinder(0.033, 0.049, column.length(), 10);
    shaft.transform(DMat4::from_quat(DQuat::from_rotation_arc(
        DVec3::Y,
        column.normalize(),
    )));
    c.add(trim, shaft, hub + column / 2.);
    let mut ring = geo::torus(0.157, 0.018, 7, 28);
    ring.transform(DMat4::from_rotation_y(PI / 2.));
    ring.transform(DMat4::from_rotation_z(-0.35));
    c.add(0x2c3031, ring, hub);
    for a in [PI * 0.48, PI * 1.52, PI] {
        let (dy, dz) = (a.cos() * 0.142, a.sin() * 0.142);
        let axis = v(-dy * 0.34, dy, dz);
        let mut g = geo::cylinder(0.011, 0.015, axis.length(), 7);
        g.transform(DMat4::from_quat(DQuat::from_rotation_arc(
            DVec3::Y,
            axis.normalize(),
        )));
        c.add(
            trim,
            g,
            v(hub.x + axis.x / 2., hub.y + dy / 2., hub.z + dz / 2.),
        );
    }
    c.cushion(trim, hub, v(0.069, 0.094, 0.128), 0.030, 0.);
    c.cushion(
        plastic,
        v(driver_x + 0.12, floor + 0.12, 0.),
        v(0.59, 0.20, 0.16),
        0.048,
        0.,
    );
    c.cushion(
        trim,
        v(driver_x + 0.23, floor + 0.25, 0.),
        v(0.065, 0.12, 0.060),
        0.024,
        0.,
    );
    c.cube(
        trim,
        v(roof_front + 0.035, roof - 0.105, 0.),
        v(0.027, 0.10, 0.026),
    );
    c.cushion(
        trim,
        v(roof_front + 0.006, roof - 0.153, 0.),
        v(0.051, 0.067, 0.211),
        0.021,
        0.,
    );
    c.cube(
        0x899396,
        v(roof_front - 0.022, roof - 0.152, 0.),
        v(0.007, 0.044, 0.182),
    );
    for side in [-1., 1.] {
        c.cushion(
            0x696b65,
            v(roof_front - 0.060, roof - 0.049, side * roof_half * 0.54),
            v(0.116, 0.025, 0.279),
            0.011,
            0.,
        );
    }
    c.cushion(
        0x282d2e,
        v(front - 0.314, belt - 0.179, 0.),
        v(0.079, 0.193, 0.250),
        0.031,
        -0.12,
    );
    c.cube(
        0x3a4546,
        v(front - 0.356, belt - 0.15, 0.),
        v(0.008, 0.076, 0.167),
    );
    for z in [-0.065, 0.065] {
        let mut g = geo::cylinder(0.018, 0.018, 0.017, 10);
        g.transform(DMat4::from_rotation_z(PI / 2.));
        c.add(0x676d6c, g, v(front - 0.363, belt - 0.223, z));
    }
    if back < roof_back - 0.35 {
        c.cube(
            fabric,
            v((back + roof_back) * 0.5, belt - 0.048, 0.),
            v(roof_back - back, 0.048, 2. * roof_half - 0.08),
        );
    }
    ensure!(
        c.pieces.iter().all(|p| p
            .geometry
            .positions
            .iter()
            .chain(&p.geometry.normals)
            .flatten()
            .all(|v| v.is_finite())),
        "nonfinite hatch cabin vertex"
    );
    Ok(c.pieces)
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
        colors: Option<Vec<f32>>,
        hinges: Option<Vec<f32>>,
        painted: Option<Vec<f32>>,
        indices: Vec<u32>,
    }
    #[derive(Deserialize)]
    struct Golden {
        layout: Vec<f64>,
        cases: Vec<Case>,
    }
    #[test]
    fn every_source_hatch_cabin_piece_matches() {
        let source: Golden = serde_json::from_slice(
            &crate::unpack(include_bytes!(
                "../../../../tests/fixtures/formed-hatch.json.gz"
            ))
            .unwrap(),
        )
        .unwrap();
        let pieces = cabin(&source.layout).unwrap();
        assert_eq!(pieces.len(), 65);
        assert_eq!(
            pieces
                .iter()
                .map(|p| p.geometry.positions.len())
                .sum::<usize>(),
            3170
        );
        for (i, p) in pieces.iter().enumerate() {
            let want = source
                .cases
                .iter()
                .find(|c| c.name == format!("cabin{i}"))
                .unwrap();
            assert_eq!(p.geometry.indices, want.indices, "cabin{i} indices");
            for (name, got, want) in [
                ("position", &p.geometry.positions, &want.positions),
                ("normal", &p.geometry.normals, &want.normals),
                ("color", &p.colors, want.colors.as_ref().unwrap()),
                ("hinge", &p.hinges, want.hinges.as_ref().unwrap()),
            ] {
                assert_eq!(got.len() * 3, want.len(), "cabin{i} {name} count");
                for (j, (a, b)) in got.iter().flatten().zip(want).enumerate() {
                    assert!((a - b).abs() < 2e-5, "cabin{i} {name}{j}: {a} != {b}");
                }
            }
            assert_eq!(p.painted, *want.painted.as_ref().unwrap());
        }
        assert!(cabin(&[]).is_err());
        let mut bad = source.layout;
        bad[5] = bad[3];
        assert!(cabin(&bad).is_err());
        bad[5] = f64::NAN;
        assert!(cabin(&bad).is_err());
    }
}
