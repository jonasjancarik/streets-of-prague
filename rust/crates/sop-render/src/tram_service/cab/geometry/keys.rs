//! Lock hardware visible in the oblique 9326 view. Both bunches swing
//! about the inserted key. The shaft and cylinder stay in the cabinet.
use super::*;

const NICKEL: Paint = [0.52, 0.535, 0.508];
const BRASS: Paint = [0.59, 0.383, 0.110];
const TAB: Paint = [0.802, 0.513, 0.018];

impl Mesh<'_> {
    pub(super) fn keys(&mut self) {
        for (x, y, z, sign) in [(0.592, -0.61, -0.3435, 1.), (0.581, -0.557, 0.343, -1.)] {
            self.place(vec3(x, y, z), Quat::IDENTITY);
            let arm = Vec3::Z * sign;
            let right = sign < 0.;
            let reach = if right { 0.031 } else { 0.049 };
            if !right {
                self.turned(
                    Vec3::ZERO,
                    arm,
                    &[
                        (0., 0.019, DARK, VINYL),
                        (0.003, 0.018, STEEL, CHROME),
                        (0.005, 0.014, STEEL, CHROME),
                        (0.006, 0., BLACK, 0),
                    ],
                    18,
                );
            }
            self.block(
                arm * (reach * 0.5),
                vec3(0.006, 0.009, reach),
                STEEL,
                CHROME,
            );
            self.block(
                arm * (reach - 0.004),
                vec3(0.009, 0.019, 0.016),
                NICKEL,
                CHROME,
            );
            let at = self.base + arm * reach;
            self.place(at, Quat::from_rotation_y(sign * 0.46));
            let radius = if right { 0.011 } else { 0.017 };
            self.hoop::<22, 6>(Vec3::Y * (-radius + 0.002), radius, 0.0015, NICKEL);
            let low = at - Vec3::Y * (2. * radius - 0.002);
            if right {
                self.place(
                    low,
                    Quat::from_rotation_y(-0.68) * Quat::from_rotation_z(-0.14),
                );
                self.hoop::<13, 5>(-Vec3::Y * 0.005, 0.006, 0.001, STEEL);
                self.block(vec3(0., -0.024, 0.), vec3(0.016, 0.03, 0.004), TAB, KEYS);
                self.block(
                    vec3(0.002, -0.028, 0.002),
                    vec3(0.006, 0.008, 0.001),
                    BLACK,
                    KEYS,
                );
            } else {
                // Three nickel blanks and one brass key. The heads are
                // actual open loops. Cut shoulders and teeth into the edges.
                for (j, (tilt, yaw, len, metal)) in [
                    (-0.48, -0.62, 0.043, NICKEL),
                    (-0.11, 1.15, 0.058, BRASS),
                    (0.47, -0.17, 0.052, NICKEL),
                    (0.11, 0.42, 0.045, NICKEL),
                ]
                .into_iter()
                .enumerate()
                {
                    let pivot = low + vec3(tilt * 0.018, 0.002, (j as f32 - 1.5) * 0.0035);
                    self.place(
                        pivot,
                        Quat::from_rotation_z(tilt) * Quat::from_rotation_y(yaw),
                    );
                    self.hoop::<14, 5>(vec3(0., -0.006, 0.), 0.008, 0.0022, metal);
                    self.block(vec3(0., -0.015, 0.), vec3(0.018, 0.009, 0.004), metal, KEYS);
                    self.block(
                        vec3(0., -0.018 - len * 0.5, 0.),
                        vec3(0.006, len, 0.0023),
                        metal,
                        KEYS,
                    );
                    for i in [0., 1., 2.] {
                        self.block(
                            vec3(0.004, -0.023 - len + i * 0.006 + 0.009, 0.),
                            vec3(0.005, 0.0032, 0.0023),
                            metal,
                            KEYS,
                        );
                    }
                }
            }
        }
        self.place(Vec3::ZERO, Quat::IDENTITY);
    }
    fn hoop<const N: usize, const M: usize>(
        &mut self,
        centre: Vec3,
        r: f32,
        gauge: f32,
        metal: Paint,
    ) {
        let start = self.n as u16;
        for i in 0..N {
            let (s, c) = (i as f32 * TAU / N as f32).sin_cos();
            let radial = vec3(c, s, 0.);
            for k in 0..M {
                let (v, u) = (k as f32 * TAU / M as f32).sin_cos();
                let n = radial * u + Vec3::Z * v;
                self.vertex(
                    centre + radial * r + n * gauge,
                    n,
                    metal,
                    KEYS,
                    [0.; 2],
                    [0.; 3],
                );
                let idx = |i: usize, j: usize| start + ((i % N) * M + (j % M)) as u16;
                self.emit(&[
                    idx(i, k),
                    idx(i + 1, k),
                    idx(i + 1, k + 1),
                    idx(i + 1, k + 1),
                    idx(i, k + 1),
                    idx(i, k),
                ]);
            }
        }
    }
}
