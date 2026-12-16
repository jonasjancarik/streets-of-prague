//! Offline title mesh, run from the repository root with ttf-parser 0.25.1
//! and earcutr 0.4.3. Source text: portraits.ts and cs.ts. Bebas Neue
//! Regular (OFL), trailer/media, SHA256 08e4623805102d819f58601e46e345648846075e363b2ceb23313c2d1c83ec73.
//! One em = 1000. Each line is a LE u16 vertex count followed by i16 XY pairs.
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
fn main() {
    let ttf = std::fs::read("trailer/media/BebasNeue-Regular.ttf").unwrap();
    let font = Face::parse(&ttf, 0).unwrap();
    assert_eq!(font.units_per_em(), 1000);
    let mut data = Vec::new();
    for line in ["Streets", "of Prague", "Ulice", "Prahy"] {
        let mut left = 0;
        let mut vertices = Vec::new();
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
                for r in &path.rings {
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
                    for [x, y] in points {
                        vertices.push([left + x as i16, 700 - y as i16]);
                    }
                }
                assert!(
                    (actual - expected).abs() < expected * 0.01,
                    "{ch}: {actual} vs {expected}"
                );
            }
            left += font.glyph_hor_advance(id).unwrap() as i16 + 10;
        }
        println!("{line} {left} {} vertices", vertices.len());
        data.extend(u16::try_from(vertices.len()).unwrap().to_le_bytes());
        for v in vertices.into_iter().flatten() {
            data.extend(v.to_le_bytes());
        }
    }
    std::fs::write("rust/crates/sop-render/src/start_poster/wordmark.bin", data).unwrap();
}
