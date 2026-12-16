//! Source fences.ts uses a 40 cm reach around the section, independently
//! of the decorative hedge noise. Carry that width into the standing mesh.
//! Each end follows the local ground sample through the whole cross section.
use super::{Kind, Section};
use anyhow::Result;

pub const HEDGE_FACES: usize = 36;
impl Section {
    pub fn collision_faces(&self) -> usize {
        if self.kind == Kind::Hedge as u32 {
            HEDGE_FACES
        } else {
            4
        }
    }
}

pub(super) fn hedge(
    a: [f64; 3],
    b: [f64; 3],
    height: f64,
    mut emit: impl FnMut([[f64; 3]; 3]) -> Result<()>,
) -> Result<()> {
    let (x, y) = (b[0] - a[0], b[1] - a[1]);
    let scale = Kind::Hedge.material().radius / x.hypot(y);
    let (x, y) = (x * scale, y * scale);
    let k = std::f64::consts::FRAC_1_SQRT_2;
    let end = |[e, n, z]: [f64; 3], s: f64| {
        let p = |u: f64, v: f64| [e + s * (x * u - y * v), n + s * (y * u + x * v), z];
        [p(0., -1.), p(k, -k), p(1., 0.), p(k, k), p(0., 1.)]
    };
    let [a0, a1, a2, a3, a4] = end(a, -1.);
    let [b0, b1, b2, b3, b4] = end(b, 1.);
    let base = [a4, b0, b1, b2, b3, b4, a0, a1, a2, a3];
    let top = base.map(|[x, y, z]| [x, y, z + height]);
    // Opposite long sides first. Their first triangles retain the paired
    // endpoints for authenticating the section against its Source table.
    for i in [0, 5, 1, 2, 3, 4, 6, 7, 8, 9] {
        let j = (i + 1) % 10;
        emit([base[i], base[j], top[j]])?;
        emit([base[i], top[j], top[i]])?;
    }
    // Split the roof and floor at both ends of the slope.
    for [i, j, k] in [
        [0, 1, 5],
        [0, 5, 6],
        [1, 2, 3],
        [1, 3, 4],
        [1, 4, 5],
        [6, 7, 8],
        [6, 8, 9],
        [6, 9, 0],
    ] {
        emit([top[i], top[j], top[k]])?;
        emit([base[k], base[j], base[i]])?;
    }
    Ok(())
}

#[test]
fn slope_has_two_closed_caps_and_authored_side_reach() {
    for (x, y) in [(0., 2.), (-1., 0.), (1.8, -2.4), (0.03, 0.04)] {
        let mut faces = Vec::new();
        hedge([1., 2., 3.], [1. + x, 2. + y, 3.8], 1.2, |f| {
            faces.push(f);
            Ok(())
        })
        .unwrap();
        assert_eq!(faces.len(), HEDGE_FACES);
        for f in &faces {
            for i in 0..3 {
                let (a, b) = (f[i], f[(i + 1) % 3]);
                assert_ne!(a, b);
                assert_eq!(
                    faces
                        .iter()
                        .filter(|g| (0..3).any(|j| g[j] == b && g[(j + 1) % 3] == a))
                        .count(),
                    1
                );
                let d = if a[2] == 3. || a[2] == 4.2 {
                    (a[0] - 1.).hypot(a[1] - 2.)
                } else {
                    (a[0] - 1. - x).hypot(a[1] - 2. - y)
                };
                assert!((d - 0.4).abs() < 1e-12);
            }
        }
    }
}
