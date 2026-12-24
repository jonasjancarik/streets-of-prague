//! Prague's enamelled plates: the street plate of the 1960 order (80 x 40 cm, the name in 9 cm
//! letters over the quarter and district in 4.7 cm ones), the red conscription plate (32 x 25 cm)
//! and the blue orientation plate (25 x 20 cm) below it. The sheet is domed and stands off the
//! wall on four bolts. Its woven frame, wear and gloss are painted by native_enamel.wgsl from
//! the metres on the plate that travel in the facade attribute; only the letters are cut here.
use super::*;
use std::{collections::HashMap, sync::OnceLock};

/// How detail.x says "enamel": 300, ten for each kind of plate, up to nine for its age.
const ENAMEL: f64 = 300.;
const SHEET: f32 = 0.;
const LETTER: f32 = 1.;
const METAL: f32 = 2.;
const WHITE: u32 = 0xe9ebe5;

struct Glyph {
    width: f64,
    triangles: Vec<[[f64; 2]; 3]>,
}
struct Face {
    glyphs: HashMap<char, Glyph>,
    kern: HashMap<(char, char), f64>,
}
fn faces() -> &'static HashMap<String, Face> {
    static FACES: OnceLock<HashMap<String, Face>> = OnceLock::new();
    FACES.get_or_init(|| {
        #[derive(serde::Deserialize)]
        struct Outline {
            w: f64,
            c: Vec<Vec<[f64; 2]>>,
        }
        #[derive(serde::Deserialize)]
        struct Stored {
            glyphs: HashMap<char, Outline>,
            kern: HashMap<String, f64>,
        }
        let stored: HashMap<String, Stored> =
            serde_json::from_slice(include_bytes!("../../../../../assets/plate-letters-v1.json"))
                .expect("plate letters");
        stored
            .into_iter()
            .map(|(name, face)| {
                let glyphs = face
                    .glyphs
                    .into_iter()
                    .map(|(c, o)| {
                        let triangles = triangulate(&o.c).expect("plate letter outline");
                        (c, Glyph { width: o.w / 1000., triangles })
                    })
                    .collect();
                let kern = face
                    .kern
                    .into_iter()
                    .filter_map(|(pair, k)| {
                        let mut c = pair.chars();
                        Some(((c.next()?, c.next()?), k / 1000.))
                    })
                    .collect();
                (name, Face { glyphs, kern })
            })
            .collect()
    })
}
fn in_ring(p: &[[f64; 2]], q: [f64; 2]) -> bool {
    let mut inside = false;
    let mut j = p.len() - 1;
    for i in 0..p.len() {
        let (a, b) = (p[i], p[j]);
        if (a[1] > q[1]) != (b[1] > q[1])
            && q[0] < (b[0] - a[0]) * (q[1] - a[1]) / (b[1] - a[1]) + a[0]
        {
            inside = !inside;
        }
        j = i;
    }
    inside
}
/// Outlines to triangles in capital heights, holes cut out, counterclockwise.
fn triangulate(rings: &[Vec<[f64; 2]>]) -> Result<Vec<[[f64; 2]; 3]>> {
    let depth = |i: usize| {
        (0..rings.len()).filter(|&j| j != i && in_ring(&rings[j], rings[i][0])).count()
    };
    let depths = (0..rings.len()).map(depth).collect::<Vec<_>>();
    let mut out = Vec::new();
    for (i, outer) in rings.iter().enumerate() {
        if depths[i] % 2 != 0 {
            continue;
        }
        let mut points = outer.clone();
        let mut holes = Vec::new();
        for (j, inner) in rings.iter().enumerate() {
            if depths[j] == depths[i] + 1 && in_ring(outer, inner[0]) {
                holes.push(points.len());
                points.extend_from_slice(inner);
            }
        }
        let flat = points.iter().flatten().copied().collect::<Vec<_>>();
        for t in earcutr::earcut(&flat, &holes, 2)?.as_chunks::<3>().0 {
            let mut p = t.map(|k| points[k].map(|v| v / 1000.));
            if cross(p) < 0. {
                p.swap(1, 2);
            }
            out.push(p);
        }
    }
    Ok(out)
}
fn cross(p: [[f64; 2]; 3]) -> f64 {
    (p[1][0] - p[0][0]) * (p[2][1] - p[0][1]) - (p[1][1] - p[0][1]) * (p[2][0] - p[0][0])
}

/// One line of lettering, centred: its width at full size, and the triangles of its letters.
struct Line {
    face: &'static Face,
    letters: Vec<(f64, char)>,
    width: f64,
    /// How much wider than drawn the letters are; the uprights thicken with it.
    stretch: f64,
}
impl Line {
    /// Sizes in capital heights; `track` is added between letters as the sign writer spaced them.
    fn set((face, stretch): (&'static Face, f64), text: &str, track: f64) -> Self {
        let mut letters = Vec::new();
        let mut x = 0.;
        let mut last = None;
        for c in text.chars() {
            let c = match c {
                '–' | '—' | '‑' => '-',
                '’' | '‘' => '\'',
                '\u{a0}' => ' ',
                c => c,
            };
            let Some(glyph) = face.glyphs.get(&c) else {
                continue;
            };
            if let Some(last) = last {
                x += track + face.kern.get(&(last, c)).copied().unwrap_or(0.) * stretch;
            }
            letters.push((x, c));
            x += glyph.width * stretch;
            last = Some(c);
        }
        Self { face, letters, width: x, stretch }
    }
}

#[derive(Clone, Copy, PartialEq)]
pub(super) enum Kind {
    Street,
    Conscription,
    Orientation,
}
struct Sheet {
    kind: Kind,
    size: [f64; 2],
    /// Height of the edge over the wall, and of the middle over the edge.
    edge: f64,
    rise: f64,
    cells: [usize; 2],
    age: f64,
    at: DVec3,
    n: DVec3,
    right: DVec3,
    layer: f64,
}
impl Kind {
    pub(super) fn size(self) -> [f64; 2] {
        match self {
            Self::Street => [0.8, 0.4],
            Self::Conscription => [0.32, 0.25],
            Self::Orientation => [0.25, 0.2],
        }
    }
    fn ground(self) -> u32 {
        match self {
            Self::Street => 0xab161a,
            Self::Conscription => 0xac1719,
            Self::Orientation => 0x182660,
        }
    }
}
impl Sheet {
    fn new(kind: Kind, age: f64, at: DVec3, n: DVec3, right: DVec3) -> Self {
        let (edge, rise, cells) = match kind {
            Kind::Street => (0.007, 0.014, [10, 6]),
            Kind::Conscription => (0.006, 0.009, [6, 5]),
            Kind::Orientation => (0.006, 0.008, [6, 5]),
        };
        // Letters lie this far over the sheet: enough to be told apart at a distant place on the map.
        let layer = paint_layer_step(at, n, 0.0002);
        Self { kind, size: kind.size(), edge, rise, cells, age, at, n, right, layer }
    }
    /// Dome over the plate, 0 at its rim: x to the right and y up, in metres from the middle.
    fn dome(&self, x: f64, y: f64) -> f64 {
        let (u, v) = (2. * x / self.size[0], 2. * y / self.size[1]);
        self.rise * (1. - u.powi(4)).max(0.) * (1. - v.powi(4)).max(0.)
    }
    /// The faceted sheet itself, so letters laid on it never sink in or float.
    fn height(&self, x: f64, y: f64) -> f64 {
        let [nx, ny] = self.cells;
        let fx = ((x / self.size[0] + 0.5) * nx as f64).clamp(0., nx as f64);
        let fy = ((y / self.size[1] + 0.5) * ny as f64).clamp(0., ny as f64);
        let (ix, iy) = ((fx as usize).min(nx - 1), (fy as usize).min(ny - 1));
        let (u, v) = (fx - ix as f64, fy - iy as f64);
        let z = |i: usize, j: usize| {
            self.dome(
                (i as f64 / nx as f64 - 0.5) * self.size[0],
                (j as f64 / ny as f64 - 0.5) * self.size[1],
            )
        };
        self.edge
            + if u + v <= 1. {
                z(ix, iy) + u * (z(ix + 1, iy) - z(ix, iy)) + v * (z(ix, iy + 1) - z(ix, iy))
            } else {
                z(ix + 1, iy + 1)
                    + (1. - u) * (z(ix, iy + 1) - z(ix + 1, iy + 1))
                    + (1. - v) * (z(ix + 1, iy) - z(ix + 1, iy + 1))
            }
    }
    fn normal(&self, x: f64, y: f64) -> DVec3 {
        let (u, v) = (2. * x / self.size[0], 2. * y / self.size[1]);
        let dx = -8. * self.rise / self.size[0] * u.powi(3) * (1. - v.powi(4));
        let dy = -8. * self.rise / self.size[1] * v.powi(3) * (1. - u.powi(4));
        (self.n - self.right * dx - DVec3::Y * dy).normalize()
    }
    fn vertex(&self, [x, y]: [f64; 2], over: f64, normal: DVec3, part: f32, paint: u32) -> PaintVertex {
        let kind = match self.kind {
            Kind::Street => 0.,
            Kind::Conscription => 10.,
            Kind::Orientation => 20.,
        };
        // Whole hundredths, so the shader reads the same number all over the plate.
        let age = (self.age.clamp(0., 1.) * 900.).round() / 100.;
        PaintVertex {
            position: (self.at + self.right * x + DVec3::Y * y + self.n * over)
                .to_array()
                .map(|v| v as f32),
            normal: normal.to_array().map(|v| v as f32),
            color: color(paint),
            plate: [
                (x + self.size[0] * 0.5) as f32,
                (y + self.size[1] * 0.5) as f32,
                (ENAMEL + kind + age) as f32,
                part,
            ],
        }
    }
}
/// The part of a polygon on one side of a line.
fn half(p: &[[f64; 2]], d: impl Fn([f64; 2]) -> f64) -> Vec<[f64; 2]> {
    let Some(&end) = p.last() else {
        return Vec::new();
    };
    let (mut last, mut a) = (end, d(end));
    let mut out = Vec::with_capacity(p.len() + 1);
    for &q in p {
        let b = d(q);
        if (a >= 0.) != (b >= 0.) {
            let t = a / (a - b);
            out.push(std::array::from_fn(|k| last[k] + (q[k] - last[k]) * t));
        }
        if b >= 0. {
            out.push(q);
        }
        (last, a) = (q, b);
    }
    out
}
impl Draw {
    fn put(&mut self, tri: [PaintVertex; 3]) -> Result<()> {
        ensure!(self.vertices.len() + 3 <= 65536, "enamel plate vertex cap");
        self.vertices.extend(tri);
        self.work += 3;
        Ok(())
    }
    /// A letter's triangle, cut along the facets of the sheet it is fired on.
    fn letter(&mut self, sheet: &Sheet, tri: [[f64; 2]; 3], paint: u32) -> Result<()> {
        let [w, h] = sheet.size;
        let [nx, ny] = sheet.cells;
        let grid = |p: [f64; 2]| [(p[0] / w + 0.5) * nx as f64, (p[1] / h + 0.5) * ny as f64];
        let range = |axis: usize, n: usize| {
            let v = tri.map(|p| grid(p)[axis]);
            let lo = v[0].min(v[1]).min(v[2]).floor().max(0.) as usize;
            let hi = v[0].max(v[1]).max(v[2]).ceil().max(0.) as usize;
            lo..hi.min(n)
        };
        for i in range(0, nx) {
            for j in range(1, ny) {
                self.work += 24;
                let mut q = tri.to_vec();
                q = half(&q, |p| grid(p)[0] - i as f64);
                q = half(&q, |p| (i + 1) as f64 - grid(p)[0]);
                q = half(&q, |p| grid(p)[1] - j as f64);
                q = half(&q, |p| (j + 1) as f64 - grid(p)[1]);
                for upper in [1., -1.] {
                    let q = half(&q, |p| {
                        let g = grid(p);
                        upper * (g[0] - i as f64 + g[1] - j as f64 - 1.)
                    });
                    for k in 1..q.len().saturating_sub(1) {
                        let t = [q[0], q[k], q[k + 1]];
                        if cross(t) > 1e-9 {
                            self.put(t.map(|p| {
                                let over = sheet.height(p[0], p[1]) + sheet.layer;
                                sheet.vertex(p, over, sheet.normal(p[0], p[1]), LETTER, paint)
                            }))?;
                        }
                    }
                }
            }
        }
        Ok(())
    }
    /// Text centred over `base`, squeezed to `most` metres when it would be longer.
    fn line(&mut self, sheet: &Sheet, line: &Line, cap: f64, base: f64, most: f64) -> Result<()> {
        let squeeze = (most / (line.width * cap).max(1e-6)).min(1.);
        for &(x, c) in &line.letters {
            for t in &line.face.glyphs[&c].triangles {
                let p = t.map(|p| [(x + p[0] * line.stretch - line.width * 0.5) * cap * squeeze, base + p[1] * cap]);
                self.letter(sheet, p, WHITE)?;
            }
        }
        Ok(())
    }
    fn sheet(&mut self, sheet: &Sheet) -> Result<()> {
        let [w, h] = sheet.size;
        let [nx, ny] = sheet.cells;
        let paint = sheet.kind.ground();
        let at = |i: usize, j: usize| {
            [(i as f64 / nx as f64 - 0.5) * w, (j as f64 / ny as f64 - 0.5) * h]
        };
        for i in 0..nx {
            for j in 0..ny {
                let on = |p: [f64; 2]| {
                    sheet.vertex(p, sheet.height(p[0], p[1]), sheet.normal(p[0], p[1]), SHEET, paint)
                };
                let [a, b, c, d] = [at(i, j), at(i + 1, j), at(i + 1, j + 1), at(i, j + 1)].map(on);
                self.put([a, b, d])?;
                self.put([b, c, d])?;
            }
        }
        // The turned edge, back to the wall.
        let corner = [[-w, -h], [w, -h], [w, h], [-w, h]].map(|p| p.map(|v| v * 0.5));
        for k in 0..4 {
            let (a, b) = (corner[k], corner[(k + 1) % 4]);
            let out = (sheet.right * (a[0] + b[0]) + DVec3::Y * (a[1] + b[1])).normalize();
            let v = |p, over| sheet.vertex(p, over, out, METAL, 0x15161c);
            let quad = [v(a, 0.), v(b, 0.), v(b, sheet.edge), v(a, sheet.edge)];
            self.put([quad[0], quad[1], quad[2]])?;
            self.put([quad[0], quad[2], quad[3]])?;
        }
        // Hexagon bolts through the corners, zinc plated or long since rusted.
        let (inset, radius, tall) = match sheet.kind {
            Kind::Street => (0.030, 0.0058, 0.0035),
            _ => (0.011, 0.0046, 0.0028),
        };
        let metal = if sheet.age > 0.72 { 0x5a3a28 } else if sheet.age > 0.4 { 0x6f6a64 } else { 0x9b9d9c };
        for (k, c) in corner.iter().enumerate() {
            let middle = [c[0] - inset * c[0].signum(), c[1] - inset * c[1].signum()];
            let base = sheet.height(middle[0], middle[1]);
            let turn = sheet.age * 40. + k as f64 * 1.7;
            let point = |i: usize| {
                let a = turn + i as f64 * std::f64::consts::TAU / 6.;
                [middle[0] + radius * a.cos(), middle[1] + radius * a.sin()]
            };
            for i in 0..6 {
                let (a, b) = (point(i), point(i + 1));
                let away = [(a[0] + b[0]) * 0.5 - middle[0], (a[1] + b[1]) * 0.5 - middle[1]];
                let out = (sheet.right * away[0] + DVec3::Y * away[1]).normalize();
                let v = |p, over, normal| sheet.vertex(p, over, normal, METAL, metal);
                let side = [v(a, base - 0.001, out), v(b, base - 0.001, out), v(b, base + tall, out), v(a, base + tall, out)];
                self.put([side[0], side[1], side[2]])?;
                self.put([side[0], side[2], side[3]])?;
                let top = |p| v(p, base + tall, sheet.n);
                self.put([top(middle), top(a), top(b)])?;
            }
        }
        Ok(())
    }
    pub(super) fn street_plate(&mut self, at: DVec3, n: DVec3, right: DVec3, name: &str, caption: &str, age: f64) -> Result<()> {
        let sheet = Sheet::new(Kind::Street, age, at, n, right);
        self.sheet(&sheet)?;
        let (face, wide, small) = lettering(age);
        let (title, caption) = (name.to_uppercase(), caption.to_uppercase());
        let one = Line::set(face, &title, wide);
        let words = title.split(' ').collect::<Vec<_>>();
        // The writer narrows a long name, and starts a second line only when that is not enough.
        if one.width * 0.09 * 0.55 > 0.64 && words.len() > 1 {
            let (_, first, second) = (1..words.len())
                .map(|k| {
                    let a = Line::set(face, &words[..k].join(" "), wide);
                    let b = Line::set(face, &words[k..].join(" "), wide);
                    (a.width.max(b.width), a, b)
                })
                .min_by(|a, b| a.0.total_cmp(&b.0))
                .context("street name words")?;
            self.line(&sheet, &first, 0.066, 0.048, 0.60)?;
            self.line(&sheet, &second, 0.066, -0.044, 0.62)?;
            self.line(&sheet, &Line::set(face, &caption, small), 0.040, -0.113, 0.54)?;
        } else {
            let one = if one.width * 0.09 > 0.64 { Line::set(face, &title, wide * 0.4) } else { one };
            self.line(&sheet, &one, 0.092, -0.016, 0.64)?;
            self.line(&sheet, &Line::set(face, &caption, small), 0.047, -0.094, 0.58)?;
        }
        Ok(())
    }
    /// `lines` are the quarter and "Praha N"; the blue plate carries its number alone.
    pub(super) fn house_plate(&mut self, kind: Kind, at: DVec3, n: DVec3, right: DVec3, number: &str, lines: &[String], age: f64) -> Result<()> {
        let sheet = Sheet::new(kind, age, at, n, right);
        self.sheet(&sheet)?;
        let (face, _, small) = lettering(age);
        let digits = if age > OLD { (&faces()["digits"], 1.) } else { face };
        let number = Line::set(digits, number, if age > OLD { 0.02 } else { 0.05 });
        let [w, h] = sheet.size;
        if lines.is_empty() {
            let cap = if kind == Kind::Orientation { 0.096 } else { 0.105 };
            return self.line(&sheet, &number, cap, -cap * 0.5, w - 0.065);
        }
        self.line(&sheet, &number, 0.090, h * 0.5 - 0.034 - 0.090, w - 0.075)?;
        for (k, text) in lines.iter().take(2).enumerate() {
            let line = Line::set(face, &text.to_uppercase(), small);
            self.line(&sheet, &line, 0.027, -0.040 - 0.040 * k as f64, w - 0.075)?;
        }
        Ok(())
    }
}
/// From this age a plate has the squared, wide-set letters of the decades after the war.
const OLD: f64 = 0.55;
/// The face, and how far apart its name and its small lines are set.
fn lettering(age: f64) -> ((&'static Face, f64), f64, f64) {
    if age > OLD {
        ((&faces()["old"], 1.2), 0.11, 0.15)
    } else {
        ((&faces()["new"], 0.97), 0.01, 0.04)
    }
}
/// Fixed for a plate: most are fairly fresh, about a third old, a few in ruins.
pub(super) fn age(text: &str, at: DVec3) -> f64 {
    let mut h = 0xcbf2_9ce4_8422_2325_u64;
    let place = [(at.x * 4.).round() as i64, (at.z * 4.).round() as i64];
    for b in text.bytes().chain(place.iter().flat_map(|v| v.to_le_bytes())) {
        h = (h ^ u64::from(b)).wrapping_mul(0x100_0000_01b3);
    }
    h ^= h >> 29;
    h = h.wrapping_mul(0xbf58_476d_1ce4_e5b9);
    (((h >> 40) as f64) / f64::from(1 << 24)).powf(1.6)
}

#[cfg(test)]
mod tests {
    use super::*;
    fn empty() -> Draw {
        Draw { vertices: vec![], texts: vec![], work: 0, peak_bytes: 0 }
    }
    fn letters(draw: &Draw) -> Vec<&PaintVertex> {
        draw.vertices.iter().filter(|v| v.plate[3] == LETTER).collect()
    }
    #[test]
    fn street_names_of_every_length_stay_inside_the_frame() {
        // Up to the woven corners, which reach about 11 cm in at the very edge.
        for age in [0.1, 0.9] {
            for name in ["Ke", "Italská", "Pod Nuselskými schody", "Náměstí Protifašistických bojovníků", "Čs. armády", "28. října"] {
                let mut draw = empty();
                draw.street_plate(DVec3::ZERO, DVec3::Z, DVec3::X, name, "Uhříněves – Praha 10", age).unwrap();
                assert!(draw.vertices.len().is_multiple_of(3) && draw.vertices.len() < 20000, "{name} {}", draw.vertices.len());
                let marks = letters(&draw);
                assert!(marks.len() > 500);
                for v in &marks {
                    let [x, y, code, _] = v.plate;
                    assert!((0.075..=0.725).contains(&x) && (0.065..=0.345).contains(&y), "{name} at {x} {y}");
                    assert!((300. ..310.).contains(&code));
                }
                for t in draw.vertices.chunks_exact(3) {
                    let p = |i: usize| DVec3::from_array(t[i].position.map(f64::from));
                    let face = (p(1) - p(0)).cross(p(2) - p(0));
                    let normal = DVec3::from_array(t[0].normal.map(f64::from));
                    assert!(face.dot(normal) > -1e-9, "every face looks out");
                }
            }
        }
    }
    #[test]
    fn house_plates_carry_their_lines_and_stay_inside_the_border() {
        let lines = ["Kolovraty".to_string(), "Praha 10".to_string()];
        for (kind, number, lines) in [
            (Kind::Conscription, "1948", &lines[..]),
            (Kind::Conscription, "7", &[][..]),
            (Kind::Orientation, "128a", &[][..]),
        ] {
            for age in [0.2, 0.8] {
                let mut draw = empty();
                draw.house_plate(kind, DVec3::ZERO, DVec3::Z, DVec3::X, number, lines, age).unwrap();
                let [w, h] = kind.size().map(|v| v as f32);
                for v in letters(&draw) {
                    let [x, y, ..] = v.plate;
                    assert!(x > 0.02 && x < w - 0.02 && y > 0.018 && y < h - 0.018, "{number} at {x} {y}");
                }
                assert!(draw.vertices.len() < 6000, "{number}: {}", draw.vertices.len());
            }
        }
    }
    #[test]
    fn letters_lie_on_the_sheet_even_far_out_on_the_map() {
        let at = DVec3::new(-16800., 210., 12400.);
        let sheet = Sheet::new(Kind::Street, 0.3, at, DVec3::X, -DVec3::Z);
        let mut draw = empty();
        draw.street_plate(at, DVec3::X, -DVec3::Z, "Dejvická", "Dejvice – Praha 6", 0.3).unwrap();
        for v in letters(&draw) {
            let [x, y] = [f64::from(v.plate[0]) - 0.4, f64::from(v.plate[1]) - 0.2];
            let over = f64::from(v.position[0]) - at.x - sheet.height(x, y);
            assert!(over > 0. && over < 0.008, "{over}");
        }
    }
    /// Writes plates for the preview in assets/plates/preview.py.
    #[test]
    #[ignore = "writes SOP_PLATES_OUT"]
    fn plates_for_the_preview() {
        let out = std::env::var("SOP_PLATES_OUT").unwrap();
        let mut draw = empty();
        let house = |quarter: &str, n: u32| [quarter.to_string(), format!("Praha {n}")];
        for (i, (name, caption, age)) in [
            ("Bubenečská", "Dejvice – Praha 6", 0.08), ("Úřednická", "Dejvice – Praha 6", 0.78),
            ("Pod Nuselskými schody", "Vinohrady – Praha 2", 0.45), ("Náměstí Protifašistických bojovníků", "Uhříněves – Praha 10", 0.2),
            ("Wagnerova", "Háje – Praha 4", 0.95), ("Italská", "Vinohrady – Praha 2", 0.62),
        ].into_iter().enumerate() {
            let at = DVec3::new((i % 2) as f64 * 0.88, -((i / 2) as f64) * 0.48, 0.);
            draw.street_plate(at, DVec3::Z, DVec3::X, name, caption, age).unwrap();
        }
        for (i, (cp, co, lines, age)) in [
            ("1948", "9", house("Smíchov", 5), 0.05), ("942", "15", house("Žižkov", 3), 0.65),
            ("50", "1i", house("Jinonice", 5), 0.4), ("333", "128", house("Nové Město", 1), 0.97),
        ].into_iter().enumerate() {
            let x = -0.27 + i as f64 * 0.47;
            draw.house_plate(Kind::Conscription, DVec3::new(x, -1.45, 0.), DVec3::Z, DVec3::X, cp, &lines, age).unwrap();
            draw.house_plate(Kind::Orientation, DVec3::new(x, -1.69, 0.), DVec3::Z, DVec3::X, co, &[], age * 0.9).unwrap();
        }
        let floats = draw.vertices.iter().flat_map(|v| {
            v.position.into_iter().chain(v.normal).chain(v.color).chain(v.plate)
        }).flat_map(f32::to_le_bytes).collect::<Vec<_>>();
        println!("{} triangles", draw.vertices.len() / 3);
        std::fs::write(out, floats).unwrap();
    }
}
