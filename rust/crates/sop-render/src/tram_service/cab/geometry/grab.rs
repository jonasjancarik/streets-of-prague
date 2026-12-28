//! Right shelf grab, formed around an actual opening. The second
//! announcement switch is on the inside, near the left return (DPP p.10).
use super::*;

const CARBON: u32 = 71;
const PLUNGER: u32 = 86;
const END: f32 = 0.151;
const BEND: f32 = 0.026;
const RADIUS: f32 = 0.0165;
const STEPS: usize = 6;
const SIDES: usize = 16;

impl Mesh<'_> {
    pub(super) fn grab_handle(&mut self) {
        (self.base, self.rot) = plate(2);
        // Share spoke normals through the straight and both bends.
        let mut last = None::<[u16; SIDES]>;
        for end in [-1., 1.] {
            for j in 0..=STEPS + 1 {
                let k = if end < 0. { j } else { STEPS + 1 - j };
                let a = k.saturating_sub(1) as f32 * FRAC_PI_2 / STEPS as f32;
                let (s, c) = a.sin_cos();
                let x = if k == 0 {
                    -0.006
                } else {
                    GRAB.x + BEND * (1. - s)
                };
                let centre = vec3(x, GRAB.y, end * (END - BEND * (1. - c)));
                let outward = vec3(-s, 0., end * c);
                let ring: [u16; SIDES] = std::array::from_fn(|i| {
                    let (vertical, radial) = (i as f32 * TAU / SIDES as f32).sin_cos();
                    let n = outward * radial + Vec3::Y * vertical;
                    self.vertex(
                        centre + n * RADIUS,
                        n,
                        DARK,
                        CARBON,
                        [radial, vertical],
                        [0.; 3],
                    )
                });
                if let Some(prev) = last {
                    for i in 0..SIDES {
                        let j = (i + 1) % SIDES;
                        self.emit(&[prev[i], ring[i], ring[j], ring[j], prev[j], prev[i]]);
                    }
                }
                last = Some(ring);
            }
        }
        // The finger curls over the bar into the opening. Leave just
        // the satin upper edge of the switch visible when seated.
        let start = self.n;
        let axis = vec3(0.8, 0.6, 0.);
        self.turned(
            GRAB,
            axis,
            &[
                (0.008, 0.012, BLACK, SEAL),
                (0.016, 0.012, BLACK, SEAL),
                (0.017, 0.009, BLACK, SEAL),
                (0.015, 0.008, GRAPHITE, PLUNGER),
                (0.020, 0.008, GREY, PLUNGER),
                (0.021, 0.006, GREY, PLUNGER),
                (0.021, 0., BLACK, PLUNGER),
            ],
            14,
        );
        let travel = -(self.rot * axis * GRAB_TRAVEL);
        for v in &mut self.out[start..self.n] {
            if v.glow == PLUNGER as f32 {
                v.opening = travel.to_array();
            }
        }
    }
}
