//! Offline title mesh, run from the repository root with ttf-parser 0.25.1
//! and earcutr 0.4.3. Source text: portraits.ts and cs.ts. Bebas Neue
//! Regular (OFL), trailer/media, SHA256 08e4623805102d819f58601e46e345648846075e363b2ceb23313c2d1c83ec73.
//! Each line starts with u16 point and index counts. Each point stores
//! XY in 1/1000 em (i16), XY inset in 1/60 px (i8), and the next point
//! on the same contour (u16). Fill indices follow as u16. All little endian.
use ttf_parser::{Face, OutlineBuilder};

#[derive(Default)]
struct Path {
    rings: Vec<Vec<[f32; 2]>>,
}
impl OutlineBuilder for Path {
    fn move_to(&mut self, x: f32, y: f32) {
        self.rings.push(vec![[x, y]]);
    }
    fn line_to(&mut self, x: f32, y: f32) {
        self.rings.last_mut().unwrap().push([x, y]);
    }
    fn quad_to(&mut self, x1: f32, y1: f32, x: f32, y: f32) {
        let [a, b] = *self.rings.last().unwrap().last().unwrap();
        for i in 1..=6 {
            let t = i as f32 / 6.;
            let u = 1. - t;
            self.line_to(
                u * u * a + 2. * u * t * x1 + t * t * x,
                u * u * b + 2. * u * t * y1 + t * t * y,
            );
        }
    }
    fn curve_to(&mut self, _: f32, _: f32, _: f32, _: f32, _: f32, _: f32) {
        panic!("expected quadratic outlines");
    }
    fn close(&mut self) {
        let r = self.rings.last_mut().unwrap();
        if r.first() == r.last() {
            r.pop();
        }
    }
}
fn area(r: &[[f32; 2]]) -> f32 {
    r.iter()
        .zip(r.iter().cycle().skip(1))
        .map(|(a, b)| a[0] * b[1] - b[0] * a[1])
        .sum::<f32>()
        * 0.5
}
// A one-pixel coverage strip joins the fill to the transparent outside.
// The miter points towards ink, including around counters such as the O.
fn add_ring(out: &mut Vec<[i16; 4]>, ring: &[[f32; 2]], hole: bool, left: i16) {
    let sign = area(ring).signum() * if hole { -1. } else { 1. };
    let normal = |a: [f32; 2], b: [f32; 2]| {
        let (x, y) = (b[0] - a[0], b[1] - a[1]);
        let k = sign / x.hypot(y);
        [-y * k, -x * k] // y flips in screen coordinates
    };
    let first = out.len();
    let n = ring.len();
    for (i, &p) in ring.iter().enumerate() {
        let a = normal(ring[(i + n - 1) % n], p);
        let b = normal(p, ring[(i + 1) % n]);
        let k = 60. / (1. + a[0] * b[0] + a[1] * b[1]).max(0.5);
        let miter = [0, 1].map(|j| i8::try_from(((a[j] + b[j]) * k).round() as i32).unwrap());
        out.push([
            left + p[0].round() as i16,
            700 - p[1].round() as i16,
            i16::from_le_bytes(miter.map(|v| v as u8)),
            i16::try_from(first + (i + 1) % n).unwrap(),
        ]);
    }
}

fn main() {
    let ttf = std::fs::read("trailer/media/BebasNeue-Regular.ttf").unwrap();
    let font = Face::parse(&ttf, 0).unwrap();
    assert_eq!(font.units_per_em(), 1000);
    let mut data = Vec::new();
    for line in ["Streets", "of Prague", "Ulice", "Prahy"] {
        let mut left = 0;
        let mut vertices = Vec::new();
        let mut indices = Vec::new();
        for ch in line.chars() {
            let id = font.glyph_index(ch).unwrap();
            let mut path = Path::default();
            if ch != ' ' {
                font.outline_glyph(id, &mut path).unwrap();
                // Each of these letters has one outside contour.
                path.rings
                    .sort_by(|a, b| area(b).abs().total_cmp(&area(a).abs()));
                let mut holes = Vec::new();
                let mut flat = Vec::new();
                let base = vertices.len();
                for r in &path.rings {
                    add_ring(&mut vertices, r, !flat.is_empty(), left);
                    if !flat.is_empty() {
                        holes.push(flat.len() / 2);
                    }
                    for &[x, y] in r {
                        flat.extend([x.round() as f64, y.round() as f64]);
                    }
                }
                let triangles = earcutr::earcut(&flat, &holes, 2).unwrap();
                let expected = path.rings.iter().map(|r| area(r)).sum::<f32>().abs();
                let mut actual = 0.;
                for tri in triangles.chunks_exact(3) {
                    let points = [tri[0], tri[1], tri[2]]
                        .map(|i| [flat[2 * i] as f32, flat[2 * i + 1] as f32]);
                    actual += area(&points).abs();
                    for &index in tri {
                        indices.push(u16::try_from(base + index).unwrap());
                    }
                }
                assert!(
                    (actual - expected).abs() < expected * 0.01,
                    "{ch}: {actual} vs {expected}"
                );
            }
            left += font.glyph_hor_advance(id).unwrap() as i16 + 10;
        }
        println!(
            "{line} {left} {} points {} indices {} vertices",
            vertices.len(),
            indices.len(),
            2 * (vertices.len() * 6 + indices.len())
        );
        data.extend(u16::try_from(vertices.len()).unwrap().to_le_bytes());
        data.extend(u16::try_from(indices.len()).unwrap().to_le_bytes());
        for v in vertices.into_iter().flatten() {
            data.extend(v.to_le_bytes());
        }
        for v in indices {
            data.extend(v.to_le_bytes());
        }
    }
    std::fs::write("rust/crates/sop-render/src/start_poster/wordmark.bin", data).unwrap();
}
