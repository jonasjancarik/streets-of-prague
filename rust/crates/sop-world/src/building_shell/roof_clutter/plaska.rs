//! The oriel on the corner of Plaská and Újezd, Smíchov 612.
//! The city mesh has a nine-face pointed cap. Keep it as the support
//! underneath the drum and add the visible joinery in the roof batch.
use super::{Out, V, Vertex, add, rgb, scale, sub};
use anyhow::Result;
use std::f64::consts::{FRAC_PI_4, TAU};

pub(super) fn append(
    world: &crate::bounded::World,
    out: &mut Out<'_>,
    vertices: &[Vertex],
    hidden: &[u32],
) -> Result<()> {
    let buildings = &world.tiles[0].metadata.buildings;
    if !buildings.iter().any(|b| b.id == "way/28902053") {
        return Ok(());
    }
    // Project the surveyed apex for this map. A replaced or excluded roof
    // must not leave a second cupola floating above a custom landmark.
    let Ok(xy) = world
        .index
        .projection()
        .and_then(|p| p.to_local(14.404768, 50.0806346))
    else {
        return Ok(());
    };
    out.charge(vertices.len())?;
    if let Some(base) = eaves(vertices, hidden, xy) {
        build(out, base)?;
    }
    Ok(())
}

fn eaves(vertices: &[Vertex], hidden: &[u32], [x, y]: [f64; 2]) -> Option<V> {
    let mut rim = None;
    let mut faces = 0;
    for (i, tri) in vertices.chunks_exact(3).enumerate() {
        let Some(tip) = tri
            .iter()
            .find(|p| (p.position[0] as f64 - x).abs() < 0.18 && (p.position[2] as f64 + y).abs() < 0.18)
        else {
            continue;
        };
        let [cx, h, cz] = tip.position.map(f64::from);
        let edge = tri.iter().filter(|v| {
            let [px, ph, pz] = v.position.map(f64::from);
            (h - ph - 2.37).abs() < 0.08 && (1.55..1.98).contains(&(px - cx).hypot(pz - cz))
        });
        if edge.count() == 2 {
            if hidden.binary_search(&(i as u32)).is_ok() {
                return None;
            }
            rim = Some([cx, h - 2.37, cz]);
            faces += 1;
        }
    }
    rim.filter(|_| faces == 9)
}

// Angular position is measured from the south face towards the east.
fn point(c: V, angle: f64, radius: f64, height: f64) -> V {
    let (s, z) = angle.sin_cos();
    add(c, [s * radius, height, z * radius])
}

fn turning(
    out: &mut Out<'_>,
    c: V,
    sides: usize,
    profile: &[(f64, f64)],
    colour: V,
    copper: bool,
) -> Result<()> {
    let step = TAU / sides as f64;
    for p in profile.windows(2) {
        let [(y0, r0), (y1, r1)] = [p[0], p[1]];
        for k in 0..sides {
            let a = step * k as f64;
            let at = |t, r, h| point(c, a + t * step, r, h);
            let want = point([0.; 3], a + 0.5 * step, y1 - y0, r0 - r1);
            // Stagger the tone of adjacent sheets a little. The existing
            // copper material supplies standing seams, patina and wet glints.
            let tint = if copper {
                scale(colour, 0.94 + (k * 7 % 13) as f64 * 0.01)
            } else {
                colour
            };
            out.quad(
                at(0., r0, y0),
                at(1., r0, y0),
                at(1., r1, y1),
                at(0., r1, y1),
                want,
                tint,
                if copper { 4. } else { 5. },
            )?;
        }
    }
    Ok(())
}

// The small dark openings have a raised stone ring and inset reveal.
fn oculus(out: &mut Out<'_>, c: V, a: f64) -> Result<()> {
    let (s, z) = a.sin_cos();
    let normal = [s, 0., z];
    let centre = point(c, a, 1.59, 1.14);
    let at = |theta: f64, radius: f64, depth| {
        let (y, x) = theta.sin_cos();
        add(
            centre,
            add(
                [x * radius * z, y * radius, -x * radius * s],
                scale(normal, depth),
            ),
        )
    };
    for k in 0..12 {
        let t = k as f64 * TAU / 12.;
        let u = (k + 1) as f64 * TAU / 12.;
        out.tri(
            centre,
            at(t, 0.30, 0.),
            at(u, 0.30, 0.),
            normal,
            rgb(0x272128),
            5.,
        )?;
        out.quad(
            at(t, 0.30, 0.),
            at(u, 0.30, 0.),
            at(u, 0.30, 0.12),
            at(t, 0.30, 0.12),
            sub(centre, at(t, 0.30, 0.)),
            rgb(0x927c62),
            5.,
        )?;
        out.quad(
            at(t, 0.30, 0.12),
            at(u, 0.30, 0.12),
            at(u, 0.43, 0.06),
            at(t, 0.43, 0.06),
            normal,
            rgb(0xe4d5b9),
            5.,
        )?;
    }
    Ok(())
}

// Three window bays of the projecting corner, above the shop.
fn bay(out: &mut Out<'_>, c: V, angle: f64, bottom: f64, arched: bool) -> Result<()> {
    let (s, z) = angle.sin_cos();
    let mut piece = |x: f64, y: f64, r: f64, w: f64, h: f64, d: f64, colour| {
        let p = point(c, angle, r, bottom + y);
        let tint = rgb(colour);
        out.block(
            p[0] + x * z,
            p[2] - x * s,
            z,
            -s,
            w * 0.5,
            d * 0.5,
            p[1],
            p[1] + h,
            tint,
            Some(tint),
        )
    };
    piece(0., -0.16, 1.76, 1.35, 0.19, 0.42, 0xccbb9f)?;
    piece(0., 0., 1.70, 1.03, 2.43, 0.08, 0x3a4247)?;
    for side in [-1., 1.] {
        piece(side * 0.54, 0., 1.75, 0.13, 2.50, 0.30, 0xe2d2b5)?;
        piece(side * 0.43, 0., 1.76, 0.065, 2.39, 0.10, 0x756453)?;
        piece(side * 0.56, 2.37, 1.78, 0.23, 0.16, 0.36, 0xc3ac91)?;
    }
    piece(0., 0., 1.76, 0.052, 1.85, 0.08, 0x998672)?;
    piece(0., 1.76, 1.76, 0.96, 0.09, 0.08, 0xa18f7a)?;
    piece(0., 2.43, 1.74, 1.18, 0.17, 0.27, 0xc4b194)?;
    if arched {
        let at = |t: f64, r: f64, d: f64| {
            let (y, x) = t.sin_cos();
            add(
                point(c, angle, d, bottom + 2.55 + r * y),
                [x * r * z, 0., -x * r * s],
            )
        };
        for k in 0..8 {
            let t = k as f64 * TAU / 16.;
            let u = (k + 1) as f64 * TAU / 16.;
            let n = [s, 0., z];
            out.tri(
                at(t, 0., 1.74),
                at(t, 0.46, 1.74),
                at(u, 0.46, 1.74),
                n,
                rgb(0x443b33),
                5.,
            )?;
            out.quad(
                at(t, 0.45, 1.74),
                at(u, 0.45, 1.74),
                at(u, 0.47, 1.91),
                at(t, 0.47, 1.91),
                [0., -1., 0.],
                rgb(0x907b63),
                5.,
            )?;
            out.quad(
                at(t, 0.47, 1.91),
                at(u, 0.47, 1.91),
                at(u, 0.62, 1.87),
                at(t, 0.62, 1.87),
                n,
                rgb(0xe4d6bc),
                5.,
            )?;
        }
    }
    Ok(())
}

fn build(out: &mut Out<'_>, c: V) -> Result<()> {
    let stone = rgb(0xdac9ae);
    let metal = rgb(0x63877e);
    // String courses tie the bay to the adjoining floors.
    for h in [-15.25, -10.58, -2.04] {
        turning(
            out,
            c,
            16,
            &[(h - 0.18, 1.52), (h, 1.91), (h + 0.14, 1.91), (h + 0.20, 1.54)],
            stone,
            false,
        )?;
    }
    for k in 0..3 {
        let a = 0.051 - FRAC_PI_4 * k as f64;
        bay(out, c, a, -14.18, false)?;
        bay(out, c, a, -9.62, true)?;
        bay(out, c, a, -5.61, false)?;
    }
    // Bracketed cornice, round drum and its eight oculi.
    turning(
        out,
        c,
        24,
        &[
            (-0.56, 1.62),
            (-0.15, 1.96),
            (0.02, 2.12),
            (0.19, 2.12),
            (0.25, 1.64),
            (0.40, 1.56),
            (1.83, 1.56),
            (1.96, 1.70),
            (2.05, 1.70),
            (2.09, 1.24),
        ],
        stone,
        false,
    )?;
    for k in 0..24 {
        let a = 0.051 + k as f64 * TAU / 24.;
        let [x, y, z] = point(c, a, 1.90, -0.41);
        out.block(
            x,
            z,
            a.cos(),
            -a.sin(),
            0.096,
            0.14,
            y,
            y + 0.32,
            rgb(0xcbb99c),
            None,
        )?;
        if k % 3 == 0 {
            oculus(out, c, a)?;
        }
    }
    // Short, oxidised copper onion and the slender finial above it.
    turning(
        out,
        c,
        32,
        &[
            (2.04, 1.19),
            (2.24, 1.33),
            (2.51, 1.38),
            (2.83, 1.34),
            (3.10, 1.22),
            (3.40, 0.99),
            (3.66, 0.65),
            (3.85, 0.29),
            (3.97, 0.12),
        ],
        metal,
        true,
    )?;
    turning(
        out,
        c,
        10,
        &[
            (3.88, 0.13),
            (4.03, 0.19),
            (4.15, 0.10),
            (4.72, 0.065),
            (4.82, 0.15),
            (4.97, 0.11),
            (5.01, 0.044),
            (6.16, 0.012),
        ],
        rgb(0x3b584e),
        true,
    )?;
    out.block(
        c[0],
        c[2],
        1.,
        0.,
        0.28,
        0.034,
        c[1] + 5.53,
        c[1] + 5.60,
        metal,
        Some(metal),
    )
}

#[cfg(test)]
mod tests {
    use super::super::{Grid, Stats};
    use super::*;

    #[test]
    fn only_a_complete_visible_survey_cap_accepts_the_oriel() {
        let c = [5., 33.01, -8.];
        let mut vertices = Vec::new();
        for i in 0..9 {
            for p in [
                point(c, 0., 0., 2.37),
                point(c, i as f64 * TAU / 9., 1.78, 0.),
                point(c, (i + 1) as f64 * TAU / 9., 1.78, 0.),
            ] {
                vertices.push(Vertex {
                    position: p.map(|v| v as f32),
                    normal: [0., 1., 0.],
                    color: [1.; 3],
                    uv: [0.; 2],
                });
            }
        }
        let base = eaves(&vertices, &[], [5., 8.]).unwrap();
        assert!((base[1] - c[1]).abs() < 1e-4);
        assert!(eaves(&vertices, &[2], [5., 8.]).is_none());
        assert!(eaves(&vertices, &[], [6., 8.]).is_none());
        assert!(eaves(&vertices[3..], &[], [5., 8.]).is_none());
        let mut out = Out {
            ground: &|_, _| 13.,
            cancel: &|| false,
            grid: Grid::new(),
            vertices: Vec::new(),
            attrs: Vec::new(),
            fittings: Vec::new(),
            limit: 4 * 1024 * 1024,
            base: 0,
            work: 0,
            stats: Stats::default(),
        };
        build(&mut out, base).unwrap();
        assert_eq!(out.vertices.len(), out.attrs.len());
        assert!(out.vertices.len() / 3 < 3600);
        for v in out.vertices {
            assert!(v.position.into_iter().all(f32::is_finite));
            assert!(v.normal.into_iter().map(|n| n * n).sum::<f32>() > 0.99);
        }
    }
}
