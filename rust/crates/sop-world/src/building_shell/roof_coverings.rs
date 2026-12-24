//! What a flat or nearly flat roof is covered with, and where on it each point lies.
//! IPR's photographs tell a colour and a rough class; the rest follows from the building.
use super::placement::hash;
use crate::Vertex;

/// Roof materials as the renderer reads them in facade.w.
pub(super) const METAL: f32 = 3.;
const FELT: f32 = 5.;
const MEMBRANE: f32 = 6.;
const GRAVEL: f32 = 7.;
const PLANTED: f32 = 8.;
const PAVING: f32 = 9.;

/// Colours of roofs that nobody measured, compared with aerial photographs of Prague.
const FELTS: [u32; 5] = [0x747371, 0x6d6e6e, 0x7b7975, 0x70706c, 0x55565a];
const SILVERED: [u32; 2] = [0xa2a4a4, 0x969896];
const MEMBRANES: [u32; 3] = [0xb9b9b5, 0xc4c3be, 0xa9abab];
const GRAVELS: [u32; 3] = [0x87827b, 0x7e7a74, 0x918b82];
const SHEETS: [u32; 7] = [0xa5aaab, 0x999fa1, 0xafb2b1, 0x8a9092, 0x5e6265, 0x7c463d, 0x5f6c61];

/// One roof face: all its connected triangles in one plane.
#[derive(Clone, Copy, Default)]
pub(super) struct Face {
    /// Square metres.
    pub area: f64,
    /// A panel block's: these are felted nearly without exception.
    pub panel: bool,
    /// Where it is, for choices that stay the same.
    pub at: [f64; 2],
}
impl Face {
    fn pick(&self, salt: f64) -> f64 {
        hash(self.at[0].round() * 0.37 + salt, self.at[1].round() * 0.73 - salt)
    }
    fn paint(&self, colours: &[u32]) -> [f32; 3] {
        let hex = colours[(self.pick(4.1) * colours.len() as f64) as usize % colours.len()];
        let shade = (0.92 + 0.16 * self.pick(6.7)) as f32;
        [16, 8, 0].map(|shift| crate::linear((hex >> shift) as u8) * shade)
    }
}

/// ipr_buildings.py greys the terracotta of a flat roof that nobody measured to 35 %, which
/// leaves it pink. These eight exact colours mean "not known".
fn unmeasured(colour: [f32; 3]) -> bool {
    const TILES: [u32; 8] =
        [0xb2644b, 0xa6543f, 0xbf7256, 0x9e5442, 0xad5f45, 0xa8634f, 0xba6e50, 0xa15540];
    TILES.iter().any(|hex| {
        [16, 8, 0].iter().zip(colour).all(|(shift, c)| {
            let mixed = f64::from((hex >> shift) as u8) * 0.35 + 138. * 0.65;
            let c = f64::from(c);
            let c = if c <= 0.0031308 { c * 12.92 } else { 1.055 * c.powf(1. / 2.4) - 0.055 };
            (c * 255. - mixed).abs() < 0.6
        })
    })
}

/// The covering and colour of a triangle flatter than 14 degrees. `code` is the measured class
/// (or the sheet metal of a crown); a measured colour stays.
pub(super) fn covering(code: f32, colour: [f32; 3], face: &Face) -> (f32, [f32; 3]) {
    let h = face.pick(1.3);
    let high = colour.into_iter().fold(0., f32::max);
    let low = colour.into_iter().fold(1., f32::min);
    let vivid = (high - low) / high.max(0.001);
    if unmeasured(colour) {
        if code == METAL && face.area < 900. {
            return (METAL, face.paint(&SHEETS));
        }
        // Few small roofs have gravel or a membrane; most halls and shopping centres do.
        let [felt, silver, gravel] = match face {
            f if f.panel => [0.86, 0.90, 0.92],
            f if f.area > 900. => [0.42, 0.46, 0.62],
            _ => [0.62, 0.74, 0.84],
        };
        return if h < felt {
            (FELT, face.paint(&FELTS))
        } else if h < silver {
            (FELT, face.paint(&SILVERED))
        } else if h < gravel {
            (GRAVEL, face.paint(&GRAVELS))
        } else {
            (MEMBRANE, face.paint(&MEMBRANES))
        };
    }
    let cover = match code {
        // Greys between dark felt and white plastic: old felt whose slate grit has faded, mostly.
        0. | GRAVEL if h < if face.panel { 0.94 } else { 0.66 } => FELT,
        0. | GRAVEL => GRAVEL,
        // Pale roofs of tenements are often felt under aluminium paint.
        MEMBRANE if face.area < 400. && h < 0.35 => FELT,
        // A trace of green is a trick of the light; only a real green is a garden.
        PLANTED if vivid < 0.42 => FELT,
        // Bright red is painted sheet; muted brown on something small, a terrace.
        PAVING if vivid > 0.72 && face.area > 25. => METAL,
        PAVING if face.area > 220. => FELT,
        _ => code,
    };
    (cover, colour)
}

/// Room for the places of a face in its own metres.
#[derive(Clone, Copy)]
pub(super) struct Frame {
    /// The direction of the fall on the map (x east, y north), or along the walls of a flat roof.
    down: [f64; 2],
    stretch: f64,
    low: [f64; 2],
}
/// Whole sheets of 60 cm: keeps the corner itself apart from "no place known", (0, 0).
const SHIFT: f64 = 4.2;
impl Frame {
    /// From the sum of the face's normals; a level one goes by the angle of its walls.
    pub(super) fn new(normal: [f64; 3], walls: f64) -> Self {
        let flat = normal[0].hypot(normal[2]);
        let steep = flat > 0.004 * normal[1];
        let down = if steep {
            [normal[0] / flat, -normal[2] / flat]
        } else {
            [-walls.sin(), walls.cos()]
        };
        let l = flat.hypot(normal[1]).max(1e-9);
        Self { down, stretch: (normal[1] / l).max(0.3), low: [f64::INFINITY, f64::NEG_INFINITY] }
    }
    /// A slight fall along these axes, for sheet metal that lies level.
    pub(super) fn lean(&self) -> [f32; 3] {
        let l = 1f64.hypot(0.012);
        [self.down[0] * 0.012 / l, 1. / l, -self.down[1] * 0.012 / l].map(|x| x as f32)
    }
    fn raw(&self, v: &Vertex) -> [f64; 2] {
        let p = [f64::from(v.position[0]), -f64::from(v.position[2])];
        let [x, y] = self.down;
        [p[1] * x - p[0] * y, (p[0] * x + p[1] * y) / self.stretch]
    }
    pub(super) fn include(&mut self, v: &Vertex) {
        let p = self.raw(v);
        self.low = [self.low[0].min(p[0]), self.low[1].max(p[1])];
    }
    /// Metres along the eave from the face's end, and down the fall, 0 at its lowest point.
    pub(super) fn place(&self, v: &Vertex) -> [f32; 2] {
        let p = self.raw(v);
        [(p[0] - self.low[0] + SHIFT) as f32, (p[1] - self.low[1]) as f32]
    }
}
/// The renderer's `detail` for a roof vertex: its place, if it has one, and that it has.
pub(super) fn detail(v: &Vertex) -> [f32; 4] {
    if v.uv == [0.; 2] { [-1., 1., 1., 0.] } else { [v.uv[0], v.uv[1], 2., 0.] }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn at(x: f32, y: f32, z: f32) -> Vertex {
        Vertex { position: [x, y, z], ..bytemuck::Zeroable::zeroed() }
    }
    #[test]
    fn a_pitched_roof_counts_its_courses_up_from_the_eave() {
        // Falls to the north (render -z) at 45 degrees, far from the map's middle.
        let corners = [at(9000., 10., -5000.), at(9010., 10., -5000.), at(9000., 16., -4994.)];
        let mut frame = Frame::new([0., 1., -1.], 0.);
        for v in &corners {
            frame.include(v);
        }
        let place = corners.map(|v| frame.place(&v));
        assert_eq!(place.map(|p| p[1].abs() < 1e-4), [true, true, false]);
        assert!((place[2][1] + 72f32.sqrt()).abs() < 1e-3, "{place:?}");
        assert!(((place[0][0] - place[1][0]).abs() - 10.).abs() < 1e-3);
        assert!(place.iter().all(|p| p[0] >= 4.19));
    }
    #[test]
    fn unmeasured_pink_is_replaced_and_measured_colours_stay() {
        let pink = [150, 123, 114].map(crate::linear);
        let grey = [105, 110, 96].map(crate::linear);
        let mut felt = 0;
        for i in 0..400 {
            let face = Face { area: 300., panel: true, at: [f64::from(i) * 7., 31.] };
            let (cover, colour) = covering(0., pink, &face);
            assert!(cover >= FELT && colour[0] / colour[2] < 1.3, "{colour:?}");
            felt += u32::from(cover == FELT);
            assert_eq!(covering(GRAVEL, grey, &face).1, grey);
            assert_eq!(covering(PLANTED, grey, &face).0, FELT);
        }
        assert!(felt > 320);
    }
}
