//! Actual source streetWheels.ts steel wheel profile and hatch mounting.
use super::hatch_geometry::{self as geo, Geometry, Piece, rgb};
use anyhow::{Result, ensure};
use glam::{DMat4, DVec3};
use std::f64::consts::PI;
fn steel_template() -> Piece {
    let mut pieces = Vec::new();
    let mut turn = |color, profile: &[[f64; 2]]| {
        let mut g = geo::lathe(profile, 32);
        g.transform(DMat4::from_rotation_x(PI / 2.));
        pieces.push(Piece::new(g, rgb(color)));
    };
    turn(
        0x252626,
        &[
            [0.65, -0.42],
            [0.79, -0.50],
            [0.89, -0.48],
            [0.956, -0.39],
            [0.99, -0.28],
            [1., -0.16],
            [0.986, -0.145],
            [1., -0.127],
            [1., 0.115],
            [0.985, 0.134],
            [1., 0.15],
            [0.991, 0.28],
            [0.97, 0.36],
            [0.92, 0.423],
            [0.83, 0.48],
            [0.74, 0.48],
            [0.68, 0.44],
            [0.65, 0.403],
        ],
    );
    turn(0x363737, &[[0.835, 0.477], [0.847, 0.481], [0.858, 0.476]]);
    turn(
        0x464a4a,
        &[
            [0.64, -0.39],
            [0.666, -0.38],
            [0.67, 0.38],
            [0.652, 0.444],
            [0.613, 0.446],
            [0.602, 0.37],
        ],
    );
    for (color, radius, z) in [(0x505355, 0.527, 0.115), (0x383c3d, 0.32, 0.12)] {
        let mut g = geo::circle(radius, 24);
        g.transform(DMat4::from_translation(DVec3::new(0., 0., z)));
        pieces.push(Piece::new(g, rgb(color)));
    }
    for i in 0..10 {
        let mut g = geo::steel_vent();
        g.transform(DMat4::from_rotation_z(i as f64 * 2. * (PI / 10.)));
        pieces.push(Piece::new(g, rgb(0x737b7d)));
    }
    let mut g = geo::lathe(
        &[
            [0.266, 0.272],
            [0.25, 0.38],
            [0.2, 0.397],
            [0.12, 0.392],
            [0.10, 0.414],
            [0.002, 0.414],
        ],
        32,
    );
    g.transform(DMat4::from_rotation_x(PI / 2.));
    pieces.push(Piece::new(g, rgb(0x7b8283)));
    for i in 0..5 {
        let a = i as f64 * 2. * PI / 5.;
        let (x, y) = (0.17 * a.cos(), 0.17 * a.sin());
        let mut g = geo::circle(0.043, 10);
        g.transform(DMat4::from_translation(DVec3::new(x, y, 0.404)));
        pieces.push(Piece::new(g, rgb(0x393d3d)));
        let mut g = geo::circle(0.029, 6);
        g.transform(DMat4::from_rotation_z(0.3));
        g.transform(DMat4::from_translation(DVec3::new(x, y, 0.411)));
        pieces.push(Piece::new(g, rgb(0x898e8f)));
    }
    let mut result = Piece::new(Geometry::default(), [0.; 3]);
    for piece in pieces {
        result.append(piece);
    }
    result
}
fn well(x: f64, radius: f64, z: f64, width: f64) -> Piece {
    let side = z.signum();
    let depth = z - side * (width * 0.52 + 0.045);
    let mut g = Geometry::default();
    g.positions
        .push([x as f32, (radius - 0.12) as f32, depth as f32]);
    for i in 0..=20 {
        let a = i as f64 / 20. * PI;
        let px = x + (radius + 0.058) * a.cos();
        let y = radius + (radius + 0.058) * a.sin();
        g.positions.push([px as f32, y as f32, depth as f32]);
        g.positions
            .push([px as f32, y as f32, (z + side * width * 0.43) as f32]);
        if i > 0 {
            let back = 1 + i * 2;
            let lip = back + 1;
            g.indices.extend([
                0,
                back - 2,
                back,
                back - 2,
                lip,
                back,
                back - 2,
                lip - 2,
                lip,
            ]);
        }
    }
    if side < 0. {
        g.indices.reverse();
    }
    g.compute_normals();
    Piece::new(g, [0.009; 3])
}
pub(super) fn wheels(mounts: &[f64; 16]) -> Result<Vec<Piece>> {
    ensure!(
        mounts.iter().all(|v| v.is_finite() && v.abs() <= 10000.),
        "invalid hatch wheel mounts"
    );
    ensure!(
        mounts
            .as_chunks::<4>()
            .0
            .iter()
            .all(|m| m[1] > 0. && m[3] > 0.),
        "invalid hatch wheel dimensions"
    );
    let template = steel_template();
    let mut pieces = Vec::with_capacity(8);
    for &[x, radius, z, width] in mounts.as_chunks::<4>().0 {
        let mut p = template.clone();
        p.geometry
            .transform(DMat4::from_scale(DVec3::new(radius, radius, width)));
        if z < 0. {
            p.geometry.transform(DMat4::from_rotation_y(PI));
        }
        p.geometry
            .transform(DMat4::from_translation(DVec3::new(x, radius, z)));
        p.hinges.fill([x as f32, z as f32, -(radius as f32)]);
        pieces.push(p);
        pieces.push(well(x, radius, z, width));
    }
    Ok(pieces)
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
        mounts: [f64; 16],
        cases: Vec<Case>,
    }
    fn check(g: &Piece, c: &Case) {
        assert_eq!(g.geometry.indices, c.indices, "{} indices", c.name);
        for (name, got, want) in [
            ("position", &g.geometry.positions, &c.positions),
            ("normal", &g.geometry.normals, &c.normals),
            ("color", &g.colors, c.colors.as_ref().unwrap()),
        ] {
            assert_eq!(got.len() * 3, want.len(), "{} {name} count", c.name);
            for (i, (a, b)) in got.iter().flatten().zip(want).enumerate() {
                assert!((a - b).abs() < 2e-5, "{} {name}{i}: {a} != {b}", c.name);
            }
        }
        if let Some(h) = &c.hinges {
            assert_eq!(g.hinges.iter().flatten().copied().collect::<Vec<_>>(), *h);
        }
        if let Some(p) = &c.painted {
            assert_eq!(g.painted, *p);
        }
    }
    #[test]
    fn source_hatch_steel_template_and_all_eight_wheel_well_pieces_match() {
        let golden: Golden = serde_json::from_slice(
            &crate::unpack(include_bytes!(
                "../../../../tests/fixtures/formed-hatch.json.gz"
            ))
            .unwrap(),
        )
        .unwrap();
        check(
            &steel_template(),
            golden
                .cases
                .iter()
                .find(|c| c.name == "steel-template")
                .unwrap(),
        );
        for (i, p) in wheels(&golden.mounts).unwrap().iter().enumerate() {
            check(
                p,
                golden
                    .cases
                    .iter()
                    .find(|c| c.name == format!("wheel{i}"))
                    .unwrap(),
            );
        }
        let mut bad = golden.mounts;
        bad[1] = 0.;
        assert!(wheels(&bad).is_err());
        bad[1] = f64::NAN;
        assert!(wheels(&bad).is_err());
    }
}
