//! Source postermap.ts uses the three OpenFreeMap Noto Sans font stacks.
//! Decode glyph PBF at the original 24 px design size with its 3 px SDF border.
use crate::countryside::{archive, vector::Reader};
use anyhow::{Context, Result, ensure};
use std::collections::BTreeMap;
pub const STACKS: [&str; 3] = ["Regular", "Bold", "Italic"];
#[derive(Default)]
pub struct Fonts([BTreeMap<char, Glyph>; 3]);
struct Glyph {
    pixels: Vec<u8>,
    width: usize,
    height: usize,
    left: f64,
    top: f64,
    advance: f64,
}
impl Fonts {
    pub fn decode(&mut self, face: usize, page: usize, bytes: &[u8]) -> Result<()> {
        ensure!(
            bytes.len() <= 524288 && page < 2 && face < 3,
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
    angle: f64,
    room: f64,
    size: f64,
    face: usize,
}
fn line(path: &[Point]) -> Option<(Point, f64, f64)> {
    // Reject bends above the Source 30-degree line-symbol limit.
    let length = |p: &[Point]| (p[1][0] - p[0][0]).hypot(p[1][1] - p[0][1]);
    let total: f64 = path.windows(2).map(length).sum();
    let mut at = total * 0.5;
    for (i, p) in path.windows(2).enumerate() {
        let d = length(p);
        if d < 1e-6 {
            continue;
        }
        if at > d {
            at -= d;
            continue;
        }
        let (x, y) = ((p[1][0] - p[0][0]) / d, (p[1][1] - p[0][1]) / d);
        let aligned = |e: &&[Point]| {
            (e[1][0] - e[0][0]) * x + (e[1][1] - e[0][1]) * y >= 0.8660254037844386 * length(e)
        };
        let before = path[..=i]
            .windows(2)
            .rev()
            .take_while(aligned)
            .map(length)
            .sum::<f64>()
            + at;
        let after = path[i + 1..]
            .windows(2)
            .take_while(aligned)
            .map(length)
            .sum::<f64>()
            + d
            - at;
        let angle = if x < 0. { (-y).atan2(-x) } else { y.atan2(x) };
        return Some((
            [p[0][0] + x * at, p[0][1] + y * at],
            angle,
            2. * before.min(after),
        ));
    }
    None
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
                let (centre, angle, room) = if face == 1 {
                    let Some(&c) = path.first() else {
                        continue;
                    };
                    (c, 0., f64::INFINITY)
                } else {
                    let Some(v) = line(&path) else {
                        continue;
                    };
                    v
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
                    angle,
                    room,
                    size: size * plan.view.dpr,
                    face,
                });
            }
        }
    }
    Ok(())
}
struct Layout<'a> {
    label: &'a Candidate,
    font: &'a BTreeMap<char, Glyph>,
    width: f64,
    gap: f64,
    scale: f64,
}
impl Fonts {
    fn layout<'a>(&'a self, l: &'a Candidate) -> Option<Layout<'a>> {
        let font = &self.0[l.face];
        let gap = [0., 0.12, 0.3][l.face] * l.size;
        let scale = l.size / 24.;
        let mut width = -gap;
        for ch in l.text.chars() {
            width += font.get(&ch)?.advance * scale + gap;
        }
        (width > 0. && width <= l.room).then_some(Layout {
            label: l,
            font,
            width,
            gap,
            scale,
        })
    }
}
impl Layout<'_> {
    fn bounds(&self) -> [f64; 4] {
        let (s, c) = self.label.angle.sin_cos();
        let [x, y] = self.label.centre;
        let dx = (self.width * c.abs() + self.label.size * s.abs()) * 0.5 + 3.;
        let dy = (self.width * s.abs() + self.label.size * c.abs()) * 0.5 + 3.;
        [x - dx, y - dy, x + dx, y + dy]
    }
    fn paint(&self, canvas: &mut Canvas, fg: Colour, bg: Colour, halo: f64) -> Result<()> {
        let l = self.label;
        let (s, c) = l.angle.sin_cos();
        let [x, y] = l.centre;
        for outline in [true, false] {
            if outline && halo == 0. {
                continue;
            }
            let mut pen = -self.width * 0.5;
            for ch in l.text.chars() {
                let g = &self.font[&ch];
                let offset = pen + g.left * self.scale;
                pen += g.advance * self.scale + self.gap;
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
            angle: 0.,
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
