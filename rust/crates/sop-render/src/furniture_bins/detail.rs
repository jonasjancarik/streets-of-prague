//! Unindexed, flat-shaded detail triangles in the existing furniture atlas.
use glam::Vec3;

pub(super) struct Writer<'a>(pub(super) &'a mut Vec<u8>);
pub(super) type Point = [f32; 3];
impl Writer<'_> {
    pub(super) fn triangle(&mut self, colour: u32, a: Point, b: Point, c: Point) {
        let linear = |shift| {
            let v = ((colour >> shift) & 255u32) as f32 / 255.;
            if v <= 0.04045 {
                v / 12.92
            } else {
                ((v + 0.055) / 1.055).powf(2.4)
            }
        };
        let rgb = [linear(16), linear(8), linear(0)];
        let a3 = Vec3::from(a);
        let n = (Vec3::from(b) - a3).cross(Vec3::from(c) - a3).normalize();
        for [x, y, z] in [a, b, c] {
            // The common atlas's white swatch, like the plain metalwork.
            let point = [
                x,
                y,
                z,
                n.x,
                n.y,
                n.z,
                rgb[0],
                rgb[1],
                rgb[2],
                470.5 / 512.,
                1. - 445.5 / 512.,
            ];
            self.0.extend_from_slice(bytemuck::bytes_of(&point));
        }
    }
    pub(super) fn quad(&mut self, colour: u32, [a, b, c, d]: [Point; 4]) {
        self.triangle(colour, a, b, c);
        self.triangle(colour, a, c, d);
    }
    pub(super) fn strip<const N: usize>(&mut self, colour: u32, a: [Point; N], b: [Point; N]) {
        for i in 0..N {
            let j = (i + 1) % N;
            self.quad(colour, [a[i], b[i], b[j], a[j]]);
        }
    }
}
