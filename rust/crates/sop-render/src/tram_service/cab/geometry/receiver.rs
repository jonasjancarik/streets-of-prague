//! Intercom receiver and palm microphone on the right-hand equipment rack.
//! The wire follows the receiver at the upper end and the fixed socket at
//! the lower end. A separate colour on the grip is a material selector.
use super::*;

const PHONE: u32 = 10;
const COIL: u32 = 60;
const MIC: u32 = 59;
const N: usize = 16;

impl Mesh<'_> {
    pub(super) fn telephone(&mut self) {
        // Black cradle and two catches. Stations in millimetres from
        // the top edge of the rack follow the drawing on DPP p. 11.
        self.block(
            local(5, 53, 191, 0.014),
            vec3(0.026, 0.248, 0.076),
            RUBBER,
            SEAL,
        );
        for y in [75, 307] {
            self.block(
                local(5, 53, y, 0.021),
                vec3(0.042, 0.019, 0.082),
                DARK,
                VINYL,
            );
            self.block(
                local(5, 53, y, 0.042),
                vec3(0.012, 0.008, 0.072),
                STEEL,
                CHROME,
            );
        }
        let start = self.n;
        // Earpiece, narrow waist and the lower speaking cup. Each section
        // gives rack height, face depth, half-thickness and half-width.
        self.receiver(
            53,
            &[
                (63, 54, 9, 16),
                (66, 57, 20, 28),
                (72, 62, 29, 33),
                (81, 63, 32, 35),
                (108, 63, 32, 35),
                (120, 60, 30, 34),
                (129, 55, 24, 31),
                (141, 49, 20, 27),
                (158, 48, 18, 24),
                (213, 48, 18, 24),
                (236, 50, 19, 25),
                (251, 57, 26, 32),
                (259, 62, 32, 34),
                (271, 63, 32, 35),
                (296, 63, 31, 34),
                (307, 62, 27, 32),
                (314, 57, 20, 27),
                (317, 56, 9, 15),
            ],
            false,
        );
        for y in [96, 282] {
            self.face(local(5, 53, y, 0.096), 0.045, 0.032, [0.25, 0., 0.], PHONE);
        }
        // Strain relief on the handset. The coiled lead draws out into
        // a longer U as the driver lifts the receiver.
        self.turned(
            local(5, 53, 310, 0.057),
            -Vec3::Y,
            &[
                (0., 0.01, DARK, PHONE),
                (0.019, 0.007, DARK, PHONE),
                (0.026, 0.006, DARK, PHONE),
            ],
            10,
        );
        let lift = self.rot * LIFT_PHONE;
        for v in &mut self.out[start..self.n] {
            v.opening = lift.to_array();
        }
        self.lead(
            &[
                (53, 334, 57),
                (53, 381, 60),
                (53, 406, 59),
                (53, 422, 56),
                (53, 433, 50),
                (53, 439, 42),
                (53, 438, 31),
                (53, 433, 23),
                (53, 420, 17),
                (53, 395, 14),
                (53, 314, 14),
            ],
            true,
        );
        // The small station window is separate from the climate display.
        self.block(
            local(5, 116, 124, 0.006),
            vec3(0.012, 0.057, 0.046),
            DARK,
            SEAL,
        );
        self.face(
            local(5, 116, 124, 0.0125),
            0.035,
            0.043,
            [0.15, 0.016, 0.009],
            PHONE,
        );

        // This card uses UVs for the digit, not the card's travel field.
        for v in &mut self.out[self.n - 4..self.n] {
            v.opening = [0.; 3];
        }

        // Plated retaining clip behind the ivory microphone.
        self.block(
            local(5, 137, 264, 0.009),
            vec3(0.018, 0.089, 0.036),
            DARK,
            SEAL,
        );
        self.block(
            local(5, 137, 227, 0.018),
            vec3(0.033, 0.039, 0.037),
            STEEL,
            CHROME,
        );
        self.tube(
            local(5, 119, 209, 0.022),
            local(5, 155, 209, 0.022),
            0.005,
            STEEL,
            CHROME,
            10,
        );
        self.receiver(
            137,
            &[
                (218, 39, 9, 12),
                (222, 39, 20, 30),
                (229, 39, 27, 39),
                (245, 40, 31, 43),
                (264, 41, 33, 45),
                (289, 41, 33, 45),
                (311, 40, 30, 40),
                (333, 40, 24, 34),
                (347, 40, 18, 28),
                (354, 39, 12, 17),
                (356, 40, 8, 9),
            ],
            true,
        );
        self.face(local(5, 137, 270, 0.075), 0.067, 0.06, DARK, MIC);
        self.turned(
            local(5, 137, 348, 0.04),
            -Vec3::Y,
            &[
                (0., 0.011, BLACK, SEAL),
                (0.023, 0.007, BLACK, SEAL),
                (0.03, 0.006, DARK, SEAL),
            ],
            10,
        );
        let socket = local(5, 161, 491, 0.004);
        self.turned(
            socket,
            -Vec3::X,
            &[
                (0., 0.017, DARK, SEAL),
                (0.009, 0.016, STEEL, CHROME),
                (0.012, 0.012, RUBBER, VINYL),
                (0.026, 0.008, DARK, SEAL),
                (0.027, 0., DARK, SEAL),
            ],
            12,
        );
        self.lead(
            &[
                (137, 376, 40),
                (136, 404, 46),
                (134, 491, 60),
                (134, 561, 64),
                (137, 593, 61),
                (143, 604, 56),
                (152, 601, 47),
                (157, 583, 42),
                (160, 532, 38),
                (161, 498, 34),
                (161, 491, 26),
            ],
            false,
        );
    }

    fn receiver(&mut self, x: i32, shape: &[(i32, i32, i32, i32)], mic: bool) {
        // Rounded rectangular profiles. Store local offsets in the unused
        // UVs so the parting line and vents follow the lifted handset.
        let point = |i: usize, j: usize| {
            let (y, d, a, b) = shape[i];
            let (s, c) = (j as f32 * TAU / N as f32).sin_cos();
            let q = |x: f32| {
                let v = x.clamp(-1., 1.);
                v / (0.37 + 0.63 * v.abs())
            };
            local(5, x, y, d as f32 * 0.001) + vec3(-q(c) * a as f32, 0., q(s) * b as f32) * 0.001
        };
        let mut last = [0u16; N];
        let c = if mic { IVORY } else { RUBBER };
        for i in 0..shape.len() {
            let row: [u16; N] = std::array::from_fn(|j| {
                let p = point(i, j);
                let tangent = point(i, (j + 1) % N) - point(i, (j + N - 1) % N);
                let dy = point((i + 1).min(shape.len() - 1), j) - point(i.saturating_sub(1), j);
                let n = dy.cross(tangent).normalize();
                let uv = [p.z - (x - 260) as f32 * 0.001, shape[i].0 as f32 * 0.001];
                self.vertex(p, n, c, PHONE, uv, [0.; 3])
            });
            if i > 0 {
                for j in 0..N {
                    let k = (j + 1) % N;
                    self.emit(&[last[j], row[j], row[k], last[j], row[k], last[k]]);
                }
            }
            if i == 0 || i + 1 == shape.len() {
                let (y, d, ..) = shape[i];
                let mid = self.vertex(
                    local(5, x, y, d as f32 * 0.001),
                    if i == 0 { Vec3::Y } else { -Vec3::Y },
                    c,
                    PHONE,
                    [0., y as f32 * 0.001],
                    [0.; 3],
                );
                for j in 0..N {
                    let (a, b) = (row[j], row[(j + 1) % N]);
                    let tri = if i == 0 { [mid, a, b] } else { [mid, b, a] };
                    self.emit(&tri);
                }
            }
            last = row;
        }
    }

    fn lead(&mut self, knots: &[(i32, i32, i32)], moving: bool) {
        const SIDES: usize = 8;
        let pos = |i: usize| {
            let (x, y, d) = knots[i];
            local(5, x, y, d as f32 * 0.001)
        };
        let mut length = 0.;
        let mut last = [0u16; SIDES + 1];
        let lift = self.rot * LIFT_PHONE;
        for i in 0..knots.len() {
            let centre = pos(i);
            let back = pos(i.saturating_sub(1));
            let next = pos((i + 1).min(knots.len() - 1));
            length += centre.distance(back);
            let tangent = ((centre - back).normalize_or_zero()
                + (next - centre).normalize_or_zero())
            .normalize();
            let across = tangent.cross(Vec3::Z).normalize();
            let span = across.cross(tangent);
            let t = i as f32 / (knots.len() - 1) as f32;
            let w = if moving {
                1. - t * t * (3. - 2. * t)
            } else {
                0.
            };
            let row: [u16; SIDES + 1] = std::array::from_fn(|j| {
                let u = j as f32 / SIDES as f32;
                let (s, c) = (u * TAU).sin_cos();
                let n = across * c + span * s;
                self.vertex(
                    centre + n * 0.006,
                    n,
                    BLACK,
                    COIL,
                    [length, u],
                    (lift * w).to_array(),
                )
            });
            if i > 0 {
                for j in 0..SIDES {
                    self.emit(&[
                        last[j],
                        row[j],
                        row[j + 1],
                        last[j],
                        row[j + 1],
                        last[j + 1],
                    ]);
                }
            }
            last = row;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn caller_and_mic_stay_put_and_only_the_free_end_moves() {
        let mut vertices = vec![bytemuck::Zeroable::zeroed(); VERTICES];
        super::super::fill(&mut vertices);
        let lift = plate(5).1 * LIFT_PHONE;
        let mut attached = 0;
        let mut sliding = 0;
        let mut socket = 0;
        let mut number = 0;
        for v in &vertices[..UNIQUE] {
            let travel = Vec3::from(v.opening);
            match v.glow as u32 {
                PHONE if v.colour[0] == 0.15 => {
                    number += 1;
                    assert_eq!(travel, Vec3::ZERO);
                }
                PHONE if v.colour[0] > 0.4 => assert_eq!(travel, Vec3::ZERO),
                PHONE => assert!(travel.distance(lift) < 0.00001),
                COIL if travel == Vec3::ZERO => socket += 1,
                COIL if travel.distance(lift) < 0.00001 => attached += 1,
                COIL => {
                    assert!(travel.dot(lift) > 0. && travel.length() < lift.length());
                    sliding += 1;
                }
                _ => {}
            }
        }
        assert_eq!(number, 4);
        assert!(attached > 0 && socket > 0 && sliding > 0);
    }
}
