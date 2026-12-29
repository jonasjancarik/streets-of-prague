//! Slightly domed elastomer caps and four larger door plungers. Each
//! point keeps its own ink and normal but shares the shaft axis on press.
use super::*;
use glam::vec2;

impl Mesh<'_> {
    pub(super) fn cap(&mut self, button: Button) {
        let (side, x, y, w, h) = button.key();
        debug_assert_eq!(w, h);
        let tag = button as u32 + KEY;
        let door = w > 22;
        // The coloured button in U5 spans about 63 of the bezel's 93
        // pixels. Its full press must clear the 24.8 mm inner bore.
        let diameter = if door { 24.2 } else { w as f32 };
        let count = if door { 24u16 } else { 18 };
        let centre = local(side, x, y, button.depth());
        let (u, v, tw, th) = TILES[(side + 3) as usize];
        let scale = vec2(tw as f32 / width(side) as f32, th as f32 / 260.);
        let uv = vec2(u as f32, v as f32) + scale * vec2(x as f32, y as f32);
        let axis = 1. + facet(side).1;
        let pole = self.vertex(
            centre,
            -Vec3::X,
            BLACK,
            tag,
            uv.to_array(),
            [0.5, 0.5, axis],
        );
        let profile = if door {
            [
                (0.76, 0.00007, 0.03),
                (0.93, 0.00029, 0.17),
                (1., 0.00096, 1.31),
            ]
        } else {
            [
                (0.65, 0.00006, 0.023),
                (0.865, 0.00028, 0.23),
                (0.993, 0.00111, 1.39),
            ]
        };
        let mut last = pole;
        for (r, step, slope) in profile {
            let start = self.n as u16;
            for j in 0..count {
                let (s, c) = (f32::from(j) * TAU / f32::from(count)).sin_cos();
                let radial = vec3(0., -s, c);
                let at = centre + radial * (diameter * 0.0005 * r) + Vec3::X * step;
                let n = (-Vec3::X + radial * slope).normalize();
                let d = vec2(c, s) * r * 0.5;
                let ink = uv + scale * d * diameter;
                self.vertex(
                    at,
                    n,
                    BLACK,
                    tag,
                    ink.to_array(),
                    [d.x + 0.5, d.y + 0.5, axis],
                );
                let k = (j + 1) % count;
                if last == pole {
                    self.emit(&[pole, start + k, start + j]);
                } else {
                    self.emit(&[
                        last + j,
                        last + k,
                        start + k,
                        start + k,
                        start + j,
                        last + j,
                    ]);
                }
            }
            last = start;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn curved_caps_share_the_hit_axis_and_preserve_the_label() {
        let mut mesh = vec![bytemuck::Zeroable::zeroed(); VERTICES];
        super::super::fill(&mut mesh);
        let mut total = 0;
        for &button in BUTTONS {
            if !button.domed() {
                continue;
            }
            let (side, x, y, ..) = button.key();
            let (origin, q) = plate(side);
            let at = origin + q * local(side, x, y, button.depth());
            let mut rim = 0;
            for v in mesh[..UNIQUE]
                .iter()
                .filter(|v| v.glow as u32 == KEY + button as u32)
            {
                let p = q.inverse() * (Vec3::from(v.position) - at);
                if rim == 0 {
                    assert!(p.length() < 1e-5);
                }
                assert!((-1e-5..0.0012).contains(&p.x));
                let (sin, cos) = (v.opening[2] - 1.).sin_cos();
                let normal = vec3(-cos * TILT.cos(), -cos * TILT.sin(), sin);
                assert!(normal.distance(q * -Vec3::X) < 1e-6);
                assert!(v.opening[..2].iter().all(|u| (0. ..=1.).contains(u)));
                rim += 1;
            }
            assert!(rim >= 55, "{button:?}");
            total += 1;
        }
        assert!(total >= 28);
    }
}
