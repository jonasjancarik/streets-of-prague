//! Source postermap.ts uses the three OpenFreeMap Noto Sans font stacks.
//! Decode glyph PBF at the original 24 px design size with its 3 px SDF border.
use crate::countryside::{archive, vector::Reader};
use anyhow::{Context, Result, ensure};
use std::collections::BTreeMap;
pub const STACKS: [&str; 3] = ["Regular", "Bold", "Italic"];
#[derive(Default)]
pub struct Fonts([BTreeMap<char, Glyph>; 3], usize);
pub(in crate::geo::poster_sheet) fn needed(labels: &[Candidate]) -> Result<Vec<(usize, usize)>> {
    let mut pages = std::collections::BTreeSet::from([(0, 0)]);
    for l in labels {
        for c in l.text.chars() {
            // The provider exposes 256-codepoint BMP ranges. Do not
            // substitute incorrect glyphs for supplementary characters.
            if u32::from(c) <= 65535 {
                pages.insert((l.face, c as usize / 256));
            }
        }
        ensure!(pages.len() <= 16, "poster font request bound");
    }
    Ok(pages.into_iter().collect())
}
struct Glyph {
    pixels: Vec<u8>,
    width: usize,
    height: usize,
    left: f64,
    top: f64,
    advance: f64,
}
impl Fonts {
    pub fn loaded(&self, face: usize, page: usize) -> bool {
        self.0
            .get(face)
            .is_some_and(|font| font.keys().any(|c| *c as usize / 256 == page))
    }
    pub fn retained_bytes(&self) -> usize {
        self.1
    }
    pub fn decode(&mut self, face: usize, page: usize, bytes: &[u8]) -> Result<()> {
        ensure!(
            bytes.len() <= 524288 && page < 256 && face < 3,
            "poster font range"
        );
        let raw;
        let data = if bytes.starts_with(&[31, 139]) {
            raw = archive::gunzip_limited(bytes, 786432)?;
            &raw[..]
        } else {
            bytes
        };
        let mut r = Reader::new(data);
        ensure!(r.tag()? == Some((1, 2)), "poster font stack");
        let mut font = Reader::new(r.bytes()?);
        ensure!(r.tag()?.is_none(), "extra poster font stack");
        let mut rows = BTreeMap::new();
        let mut name = None;
        let mut range = None;
        while let Some((id, wire)) = font.tag()? {
            match (id, wire) {
                (1, 2) => name = Some(std::str::from_utf8(font.bytes()?)?),
                (2, 2) => range = Some(std::str::from_utf8(font.bytes()?)?),
                (3, 2) => {
                    let mut g = Reader::new(font.bytes()?);
                    let mut values = [0; 8];
                    let mut pixels = &[][..];
                    while let Some((field, w)) = g.tag()? {
                        match (field, w) {
                            (2, 2) => pixels = g.bytes()?,
                            (1 | 3..=7, 0) => values[field as usize] = u32::try_from(g.n()?)?,
                            _ => g.skip(w)?,
                        }
                    }
                    let [_, code, _, w, h, l, t, advance] = values;
                    ensure!(
                        code as usize / 256 == page
                            && w <= 96
                            && h <= 96
                            && advance <= 128
                            && l <= 256
                            && t <= 256,
                        "glyph metrics"
                    );
                    let ch = char::from_u32(code).context("poster glyph id")?;
                    let width = w as usize + 6;
                    let height = h as usize + 6;
                    ensure!(
                        pixels.len() == width * height || (pixels.is_empty() && w * h == 0),
                        "glyph SDF extent"
                    );
                    let signed = |v: u32| f64::from(((v >> 1) as i32) ^ -((v & 1) as i32));
                    let glyph = Glyph {
                        width,
                        height,
                        left: signed(l) - 3.,
                        top: -signed(t) - 29.,
                        advance: f64::from(advance),
                        pixels: pixels.to_vec(),
                    };
                    ensure!(rows.insert(ch, glyph).is_none(), "duplicate poster glyph");
                }
                _ => font.skip(wire)?,
            }
        }
        let expected = format!("Noto Sans {}", STACKS[face]);
        ensure!(
            name.and_then(|s| s.split(',').next()) == Some(&expected)
                && range == Some(format!("{}-{}", page * 256, page * 256 + 255).as_str())
                && !rows.is_empty(),
            "foreign poster font"
        );
        ensure!(!self.loaded(face, page), "duplicate poster range");
        let charge: usize = rows.values().map(|g| g.pixels.capacity() + 192).sum();
        ensure!(
            self.1 + charge <= 4 * 1024 * 1024 - 32768,
            "poster font cache bound"
        );
        self.1 += charge;
        self.0[face].append(&mut rows);
        Ok(())
    }
}
impl Glyph {
    fn sample(&self, x: f64, y: f64) -> f64 {
        let at = |x: usize, y: usize| f64::from(self.pixels[y * self.width + x]);
        if x < 0. || y < 0. || x >= self.width as f64 - 1. || y >= self.height as f64 - 1. {
            return 0.;
        }
        let (i, j) = (x as usize, y as usize);
        let row = |k| at(i, k) * (1. - x.fract()) + at(i + 1, k) * x.fract();
        row(j) * (1. - y.fract()) + row(j + 1) * y.fract()
    }
}
use super::super::{Key, Plan, Point, Tile};
use super::{Canvas, Colour, INK, grow, pixel};
pub(in crate::geo::poster_sheet) struct Candidate {
    text: String,
    area: Option<String>,
    centre: Point,
    path: Option<std::sync::Arc<[Point]>>,
    room: f64,
    size: f64,
    face: usize,
}
fn segment(p: &[Point]) -> f64 {
    (p[1][0] - p[0][0]).hypot(p[1][1] - p[0][1])
}
// Cursor advances monotonically in source vertex order, including for
// right-to-left roads (lay out the last character first on those).
struct Cursor<'a> {
    path: &'a [Point],
    at: f64,
}
impl<'a> Cursor<'a> {
    fn new(path: &'a [Point]) -> Self {
        Self { path, at: 0. }
    }
    fn sample(&mut self, distance: f64) -> Option<(Point, Point)> {
        while self.path.len() >= 2 {
            let d = segment(self.path);
            if d > 0. && self.at + d >= distance {
                let [x, y] = self.path[0];
                let axis = [(self.path[1][0] - x) / d, (self.path[1][1] - y) / d];
                return Some((
                    [
                        x + axis[0] * (distance - self.at),
                        y + axis[1] * (distance - self.at),
                    ],
                    axis,
                ));
            }
            self.at += d;
            self.path = &self.path[1..];
        }
        None
    }
}
pub(in crate::geo::poster_sheet) fn collect(
    labels: &mut Vec<Candidate>,
    names: &mut super::super::Names,
    plan: &Plan,
    key: Key,
    tile: &Tile<'_>,
) -> Result<()> {
    let z = plan.zoom;
    for layer_name in ["place", "water_name", "transportation_name"] {
        let Some(layer) = tile.layers.get(layer_name) else {
            continue;
        };
        let extent = f64::from(layer.extent);
        for f in layer.poster_features() {
            let f = f?;
            let prop = |k: &str| f.props.get(k).and_then(|v| v.as_str());
            let Some(name) = prop("name:cs").or_else(|| prop("name")) else {
                continue;
            };
            if name.trim().is_empty() || name.len() > 120 || name.chars().any(char::is_control) {
                continue;
            }
            let (face, size) = match (layer_name, f.kind) {
                ("place", 1) => (
                    1,
                    match prop("class") {
                        Some("city") if z < 11. => 18.,
                        Some("town") if z < 11. => 14.,
                        Some("suburb") => 15.,
                        Some("quarter") => 13.,
                        Some("neighbourhood" | "village" | "hamlet") => 11.5,
                        _ => continue,
                    },
                ),
                ("water_name", 2) => (2, grow(z, 12., 12., 17., 18.)),
                ("transportation_name", 2) => (0, grow(z, 14., 10., 18., 15.)),
                _ => continue,
            };
            for mut path in f.geometry {
                for p in &mut path {
                    *p = plan.pixel(key, [p[0] / extent, p[1] / extent])?;
                }
                if face == 0 {
                    names.add_street(name, &path)?;
                    if z < 14. {
                        continue;
                    }
                }
                let (centre, room) = if face == 1 {
                    let Some(&c) = path.first() else {
                        continue;
                    };
                    (c, f64::INFINITY)
                } else {
                    let total: f64 = path.windows(2).map(segment).sum();
                    let Some((v, _)) = Cursor::new(&path).sample(total * 0.5) else {
                        continue;
                    };
                    (v, total)
                };
                if centre
                    .iter()
                    .zip(plan.view.size)
                    .any(|(&n, max)| n < 0. || n >= f64::from(max))
                {
                    continue;
                }
                ensure!(labels.len() < 16384, "poster labels bound");
                labels.push(Candidate {
                    area: (face == 1 && !matches!(prop("class"), Some("city" | "town")))
                        .then(|| name.to_owned()),
                    text: if face == 1 {
                        name.to_uppercase()
                    } else {
                        name.to_owned()
                    },
                    centre,
                    path: match face {
                        0 => Some(names.streets.last().unwrap().1.clone()),
                        2 => {
                            names.water_bytes += std::mem::size_of_val(path.as_slice());
                            ensure!(
                                names.water_bytes <= 2 * 1024 * 1024,
                                "poster water path budget"
                            );
                            Some(path.into())
                        }
                        _ => None,
                    },
                    room,
                    size: size * plan.view.dpr,
                    face,
                });
            }
        }
    }
    Ok(())
}
struct Placed<'a> {
    glyph: &'a Glyph,
    centre: Point,
    axis: Point,
}
struct Layout<'a> {
    label: &'a Candidate,
    glyphs: Vec<Placed<'a>>,
    width: f64,
    scale: f64,
}
impl Fonts {
    fn layout<'a>(&'a self, l: &'a Candidate) -> Option<Layout<'a>> {
        let font = &self.0[l.face];
        let gap = [0., 0.12, 0.3][l.face] * l.size;
        let scale = l.size / 24.;
        let measure = |s: &str| {
            s.chars()
                .try_fold(-gap, |w, ch| Some(w + font.get(&ch)?.advance * scale + gap))
        };
        let full = measure(&l.text)?;
        if full <= 0. || full > l.room {
            return None;
        }
        let mut glyphs = Vec::with_capacity(l.text.len());
        let mut width = full;
        if let Some(path) = l.path.as_deref() {
            let (_, axis) = Cursor::new(path).sample(l.room * 0.5)?;
            let reverse = axis[0] < 0. || (axis[0] == 0. && axis[1] > 0.);
            let mut cursor = Cursor::new(path);
            let mut pen = (l.room - full) * 0.5;
            let mut previous: Option<Point> = None;
            let mut chars = l.text.chars();
            while let Some(ch) = if reverse {
                chars.next_back()
            } else {
                chars.next()
            } {
                let glyph = &font[&ch];
                let w = glyph.advance * scale;
                let (centre, mut tangent) = cursor.sample(pen + w * 0.5)?;
                if reverse {
                    tangent = [-tangent[0], -tangent[1]];
                }
                // Source street-name limits successive character angles to
                // 30 degrees. Water uses the default 45 degree limit.
                let min_dot = if l.face == 0 {
                    0.8660254037844386
                } else {
                    std::f64::consts::FRAC_1_SQRT_2
                };
                if previous.is_some_and(|p| p[0] * tangent[0] + p[1] * tangent[1] < min_dot) {
                    return None;
                }
                previous = Some(tangent);
                glyphs.push(Placed {
                    glyph,
                    centre,
                    axis: tangent,
                });
                pen += w + gap;
            }
        } else {
            // CSS text-max-width is in em. Wrap only at word boundaries,
            // keeping an indivisible long name and a single pick target.
            let mut lines = Vec::new();
            let limit = if l.face == 1 {
                if l.area.is_some() { 8. } else { 10. }
            } else {
                f64::INFINITY
            } * l.size;
            let mut tail = l.text.as_str();
            while measure(tail)? > limit {
                let Some((mut cut, _)) = tail.match_indices(' ').next() else {
                    break;
                };
                for (i, _) in tail.match_indices(' ').skip(1) {
                    if measure(&tail[..i])? > limit {
                        break;
                    }
                    cut = i;
                }
                lines.push(&tail[..cut]);
                tail = tail[cut..].trim_start();
            }
            lines.push(tail);
            width = 0.;
            for (i, line) in lines.iter().enumerate() {
                let w = measure(line)?;
                width = width.max(w);
                let mut x = l.centre[0] - w * 0.5;
                let y = l.centre[1] + (i as f64 - (lines.len() - 1) as f64 * 0.5) * 1.2 * l.size;
                for ch in line.chars() {
                    let glyph = &font[&ch];
                    let advance = glyph.advance * scale;
                    glyphs.push(Placed {
                        glyph,
                        centre: [x + advance * 0.5, y],
                        axis: [1., 0.],
                    });
                    x += advance + gap;
                }
            }
        }
        Some(Layout {
            label: l,
            glyphs,
            width,
            scale,
        })
    }
}
impl Layout<'_> {
    fn bounds(&self) -> [f64; 4] {
        let mut bounds = [
            f64::INFINITY,
            f64::INFINITY,
            f64::NEG_INFINITY,
            f64::NEG_INFINITY,
        ];
        for p in &self.glyphs {
            let [x, y] = p.centre;
            let [c, s] = p.axis.map(f64::abs);
            let w = p.glyph.advance * self.scale;
            let dx = (w * c + self.label.size * s) * 0.5 + 3.;
            let dy = (w * s + self.label.size * c) * 0.5 + 3.;
            bounds[0] = bounds[0].min(x - dx);
            bounds[1] = bounds[1].min(y - dy);
            bounds[2] = bounds[2].max(x + dx);
            bounds[3] = bounds[3].max(y + dy);
        }
        bounds
    }
    fn paint(&self, canvas: &mut Canvas, fg: Colour, bg: Colour, halo: f64) -> Result<()> {
        let l = self.label;
        for outline in [true, false] {
            if outline && halo == 0. {
                continue;
            }
            for p in &self.glyphs {
                let g = p.glyph;
                let [x, y] = p.centre;
                let [c, s] = p.axis;
                let offset = (g.left - g.advance * 0.5) * self.scale;
                if g.pixels.is_empty() {
                    continue;
                }
                let top = (g.top + 8.) * self.scale;
                let [left, upper] = [x + c * offset - s * top, y + s * offset + c * top];
                let (w, h) = (g.width as f64 * self.scale, g.height as f64 * self.scale);
                let mx = left + (c * w - s * h) * 0.5;
                let my = upper + (s * w + c * h) * 0.5;
                let rx = (c.abs() * w + s.abs() * h) * 0.5;
                let ry = (s.abs() * w + c.abs() * h) * 0.5;
                let cols = pixel(mx - rx, canvas.width)..pixel(mx + rx, canvas.width);
                let rows = pixel(my - ry, canvas.height)..pixel(my + ry, canvas.height);
                canvas.spend(cols.len() * rows.len())?;
                for j in rows {
                    for i in cols.clone() {
                        let dx = i as f64 + 0.5 - left;
                        let dy = j as f64 + 0.5 - upper;
                        let value = g.sample(
                            (c * dx + s * dy) / self.scale - 0.5,
                            (-s * dx + c * dy) / self.scale - 0.5,
                        );
                        let d = (value - 192.) * self.scale / 32.;
                        let alpha = (0.5 + d + if outline { halo } else { 0. }).clamp(0., 1.)
                            * if l.face == 2 { 0.8 } else { 1. };
                        if alpha > 0. {
                            canvas.colour(i, j, if outline { bg } else { fg }, alpha);
                        }
                    }
                }
            }
        }
        Ok(())
    }
}
pub(in crate::geo::poster_sheet) fn draw(
    canvas: &mut Canvas,
    labels: &mut [Candidate],
    names: &mut super::super::Names,
    fonts: &Fonts,
    dpr: f64,
) -> Result<usize> {
    labels.sort_by(|a, b| {
        [2, 0, 1][a.face]
            .cmp(&[2, 0, 1][b.face])
            .then(b.size.total_cmp(&a.size))
            .then(b.room.total_cmp(&a.room))
    });
    let mut occupied = Vec::<([f64; 4], &str)>::new();
    // Keep the data attribution on the sheet itself even under the search HUD.
    let one = ["OpenFreeMap  © OpenMapTiles  © OpenStreetMap contributors"];
    let two = [
        "OpenFreeMap  © OpenMapTiles",
        "© OpenStreetMap contributors",
    ];
    let size = (11. * dpr).max(10.).min((canvas.width as f64 - 14.) / 17.);
    let lines: &[&str] = if canvas.width as f64 >= size * 33. + 14. {
        &one
    } else {
        &two
    };
    let mut credits = Vec::new();
    let mut left = canvas.width as f64;
    let h = 1.4 * size;
    let top = canvas.height as f64 - h * lines.len() as f64 - 5.;
    for (i, text) in lines.iter().enumerate() {
        let mut l = Candidate {
            text: text.to_string(),
            area: None,
            centre: [0., top + h * (i as f64 + 0.5)],
            path: None,
            room: f64::INFINITY,
            size,
            face: 0,
        };
        let width = fonts.layout(&l).context("poster attribution glyphs")?.width;
        l.centre[0] = canvas.width as f64 - width * 0.5 - 6.;
        left = left.min(canvas.width as f64 - width - 12.);
        credits.push(l);
    }
    ensure!(left >= 0. && top >= 0., "poster credit dimensions");
    for y in top.floor() as usize..canvas.height {
        for x in left.floor() as usize..canvas.width {
            canvas.colour(x, y, [255, 250, 240], 0.92);
        }
    }
    for l in &credits {
        fonts.layout(l).unwrap().paint(canvas, INK, INK, 0.)?;
    }
    occupied.push(([left, top, canvas.width as f64, canvas.height as f64], ""));
    for l in labels.iter() {
        let Some(layout) = fonts.layout(l) else {
            continue;
        };
        let [x, y, r, b] = layout.bounds();
        if x < 0. || y < 0. || r >= canvas.width as f64 || b >= canvas.height as f64 {
            continue;
        }
        if occupied.iter().any(|([p, q, u, v], s)| {
            let pad = if *s == l.text { 200. * dpr } else { 0. };
            r + pad > *p && x - pad < *u && b + pad > *q && y - pad < *v
        }) {
            continue;
        }
        ensure!(occupied.len() < 4096, "poster label count");
        if let Some(area) = &l.area {
            names.places.push((area.as_str().into(), l.centre));
        }
        occupied.push(([x, y, r, b], &l.text));
        let paper = [236, 228, 214];
        match l.face {
            0 => layout.paint(canvas, [62, 50, 44], [255, 250, 240], 1.4 * dpr)?,
            1 => layout.paint(canvas, INK, paper, 2. * dpr)?,
            _ => layout.paint(canvas, paper, paper, 0.)?,
        }
    }
    Ok(occupied.len() - 1)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn font_requests_follow_actual_face_and_include_credit_and_typography() {
        let mut a = street(&[]);
        a.text = "Nábřeží – Praha".into();
        let mut b = street(&[]);
        b.text = "ŘÍČANY".into();
        b.face = 1;
        assert_eq!(
            needed(&[a, b]).unwrap(),
            [(0, 0), (0, 1), (0, 32), (1, 0), (1, 1)]
        );
    }
    fn fonts() -> Fonts {
        let mut f = Fonts::default();
        for face in &mut f.0 {
            for c in "PRAHA ".chars() {
                face.insert(
                    c,
                    Glyph {
                        pixels: vec![],
                        width: 0,
                        height: 0,
                        left: 0.,
                        top: 0.,
                        advance: 24.,
                    },
                );
            }
        }
        f
    }
    fn street(path: &[Point]) -> Candidate {
        Candidate {
            text: "PRAHA".into(),
            area: None,
            centre: [0., 0.],
            path: Some(path.into()),
            room: path.windows(2).map(segment).sum(),
            size: 10.,
            face: 0,
        }
    }
    #[test]
    fn curved_road_reads_upright_in_both_vertex_orders_and_rejects_corner() {
        let f = fonts();
        let mut path = [[0., 0.], [20., 0.], [20., 0.], [40., 6.], [60., 19.]];
        for _ in 0..2 {
            let l = street(&path);
            let layout = f.layout(&l).unwrap();
            let at = |c| {
                layout
                    .glyphs
                    .iter()
                    .find(|g| std::ptr::eq(g.glyph, &f.0[0][&c]))
                    .unwrap()
            };
            assert!(at('P').centre[0] < at('H').centre[0]);
            assert!(at('P').axis[0] > 0.99 && at('H').axis[1] > 0.25);
            assert!(at('P').centre[1] < at('H').centre[1]);
            path.reverse();
        }
        assert!(
            f.layout(&street(&[[0., 0.], [30., 0.], [30., 30.]]))
                .is_none()
        );
    }
    #[test]
    fn place_wraps_as_one_centred_feature_and_keeps_both_rows_in_collision_box() {
        let f = fonts();
        let mut l = street(&[]);
        l.path = None;
        l.room = f64::INFINITY;
        l.face = 1;
        l.area = Some("Praha Praha".into());
        l.text = "PRAHA PRAHA".into();
        let a = f.layout(&l).unwrap();
        assert_eq!(a.glyphs.len(), 10);
        assert!(a.width < 80.);
        let [_, top, _, bottom] = a.bounds();
        assert!(top < -12. && bottom > 12. && (bottom + top).abs() < 0.001);
    }
}
