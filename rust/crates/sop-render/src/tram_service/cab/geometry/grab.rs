//! Right shelf grab. Hold the outboard switch for demand release. The
//! inside switch is for stop announcements (DPP pp.6,10).
use super::*;

const CARBON: u32 = 71;
const PLUNGER: u32 = 86;
const RELEASE: u32 = 231;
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
                    GRAB.x + GRAB_BEND * (1. - s)
                };
                let y = if k == 0 { -0.146 } else { GRAB.y };
                let centre = vec3(x, y, end * (GRAB_END - GRAB_BEND * (1. - c)));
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
        self.grab_switch(RELEASE_HUB, RELEASE_AXIS, RELEASE);
        // Fingers curl over the bar into the opening. Only the satin
        // upper edge of the inner switch is visible when seated.
        self.grab_switch(GRAB, vec3(0.8, 0.6, 0.), PLUNGER);
    }

    fn grab_switch(&mut self, hub: Vec3, axis: Vec3, tag: u32) {
        let start = self.n;
        self.turned(
            hub,
            axis,
            &[
                (0.008, 0.012, BLACK, SEAL),
                (0.016, 0.012, BLACK, SEAL),
                (0.017, 0.009, BLACK, SEAL),
                (0.015, 0.008, GRAPHITE, tag),
                (0.020, 0.008, GREY, tag),
                (0.021, 0.006, GREY, tag),
                (0.021, 0., BLACK, tag),
            ],
            14,
        );
        let travel = -(self.rot * axis * GRAB_TRAVEL);
        for v in &mut self.out[start..self.n] {
            if v.glow == tag as f32 {
                v.opening = travel.to_array();
            }
        }
    }
}
