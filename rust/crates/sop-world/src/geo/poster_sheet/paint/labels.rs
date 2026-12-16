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
    continued: bool,
    room: f64,
    size: f64,
    face: usize,
}
fn segment(p: &[Point]) -> f64 {
    (p[1][0] - p[0][0]).hypot(p[1][1] - p[0][1])
}
// MapLibre checks cumulative absolute turning in a moving window, including
// bends between two glyph centres. Two cursors bound the scan without a
// per-corner allocation. Coincident vertices have no heading.
fn fits_bends(path: &[Point], station: f64, width: f64, em: f64, face: usize) -> bool {
    let limit = if face == 0 { std::f64::consts::FRAC_PI_6 } else { std::f64::consts::FRAC_PI_4 };
    let start = station - width * 0.5;
    let end = station + width * 0.5;
    let mut at = 0.;
    let mut previous: Option<Point> = None;
    let corners = path.windows(2).filter_map(move |pair| {
        let length = segment(pair);
        if length == 0. { return None; }
        let distance = at;
        at += length;
        let [x,y] = [pair[1][0]-pair[0][0], pair[1][1]-pair[0][1]];
        let [u,v] = previous.replace([x,y])?;
        if distance <= start { return None; }
        Some((distance, (u*y-v*x).atan2(u*x+v*y).abs()))
    });
    let mut tail = corners.clone().peekable();
    let mut sum = 0.;
    for (distance, turn) in corners {
        if distance >= end { break; }
        sum += turn;
        while let Some(&(first, angle)) = tail.peek() {
            if distance - first <= 0.6 * em { break; }
            sum -= angle;
            tail.next();
        }
        if sum > limit { return false; }
    }
    true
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
// MapLibre symbol_layout clips before getAnchors. A tile buffer may hold
// joined geometry for picking, but cannot emit another tile's labels.
fn clipped(a: Point, b: Point, extent: f64) -> Option<(Point, Point)> {
    let (mut lo, mut hi) = (0f64, 1f64);
    for i in 0..2 {
        let d = b[i] - a[i];
        if d == 0. {
            if !(0. ..=extent).contains(&a[i]) {
                return None;
            }
            continue;
        }
        let (p, q) = (-a[i] / d, (extent - a[i]) / d);
        lo = lo.max(p.min(q));
        hi = hi.min(p.max(q));
    }
    if lo >= hi {
        return None;
    }
    let at = |t: f64| std::array::from_fn(|i| (a[i] + t * (b[i] - a[i])).clamp(0., extent));
    Some((
        if lo == 0. { a } else { at(lo) },
        if hi == 1. { b } else { at(hi) },
    ))
}

fn runs(
    path: &[Point],
    extent: f64,
    mut visit: impl FnMut(&mut [Point]) -> Result<()>,
) -> Result<()> {
    let mut line = Vec::new();
    for pair in path.windows(2) {
        let Some((a, b)) = clipped(pair[0], pair[1], extent) else {
            continue;
        };
        if a == b {
            continue;
        }
        if line.last() != Some(&a) {
            if !line.is_empty() {
                visit(&mut line)?;
                line.clear();
            }
            line.push(a);
        }
        line.push(b);
    }
    if !line.is_empty() {
        visit(&mut line)?;
    }
    Ok(())
}

// Source postermap.ts uses line placement with the style default of
// 250 CSS pixels. Derive spacing after shaping, in poster pixel units.
// MapLibre lays anchors out in integer zoom buckets, using the text
// size at zoom 18. Project the bucket to current sheet pixels separately
// from glyph painting so a fractional zoom doesn't shift the anchor phase.
#[derive(Clone, Copy)]
struct AnchorGrid {
    pixel: f64,
    overscale: f64,
}
impl AnchorGrid {
    fn new(zoom: f64, dpr: f64) -> Self {
        Self {
            pixel: dpr * zoom.fract().exp2(),
            overscale: (zoom.floor() - super::super::SOURCE_MAX_ZOOM).max(0.).exp2(),
        }
    }
}
fn stations(
    room: f64,
    width: f64,
    em: f64,
    grid: AnchorGrid,
    continued: bool,
) -> impl Iterator<Item = f64> {
    let base = 250. * grid.pixel;
    let spacing = base.max(width + base * 0.25);
    let half = width * 0.5;
    let offset = if continued {
        spacing * 0.5 * grid.overscale % spacing
    } else {
        (half + 2. * em) * grid.overscale % spacing
    };
    let start = if offset < half {
        offset + spacing
    } else {
        offset
    };
    std::iter::successors(Some(start), move |s| Some(*s + spacing))
        .take_while(move |s| *s + half <= room)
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
                let project = |points: &mut [Point]| -> Result<()> {
                    for p in points {
                        *p = plan.pixel(key, [p[0] / extent, p[1] / extent])?;
                    }
                    Ok(())
                };
                let inside = |p: &Point| p.iter().all(|v| (0. ..=extent).contains(v));
                let uncut = path.iter().all(inside);
                let mut offer =
                    |line: &mut [Point], names: &mut super::super::Names| -> Result<()> {
                        let Some(&first) = line.first() else {
                            return Ok(());
                        };
                        let continued = first.into_iter().any(|v| v == 0. || v == extent);
                        project(line)?;
                        if face == 0 && uncut {
                            names.add_street(name, line)?;
                        }
                        if face == 0 && z < 14. {
                            return Ok(());
                        }
                        // A long street may be visible even when both endpoints
                        // and its midpoint are outside the current viewport.
                        if plan.view.size.into_iter().enumerate().any(|(i, max)| {
                            line.iter().all(|p| p[i] < 0.)
                                || line.iter().all(|p| p[i] >= f64::from(max))
                        }) {
                            return Ok(());
                        }
                        let room = if face == 1 {
                            f64::INFINITY
                        } else {
                            line.windows(2).map(segment).sum()
                        };
                        if room <= 0. {
                            return Ok(());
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
                            centre: line[0],
                            continued,
                            path: match face {
                                1 => None,
                                0 if uncut => Some(names.streets.last().unwrap().1.clone()),
                                _ => {
                                    names.label_path_bytes +=
                                        std::mem::size_of_val(line) + 2 * size_of::<usize>();
                                    ensure!(
                                        names.label_path_bytes <= 2 * 1024 * 1024,
                                        "poster clipped label path budget"
                                    );
                                    Some(std::sync::Arc::from(&*line))
                                }
                            },
                            room,
                            size: size * plan.view.dpr,
                            face,
                        });
                        Ok(())
                    };
                if uncut || face == 1 {
                    offer(&mut path, names)?;
                } else {
                    if face != 0 || z >= 14. {
                        runs(&path, extent, |line| offer(line, names))?;
                    }
                    if face == 0 {
                        project(&mut path)?;
                        names.add_street(name, &path)?;
                    }
                }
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
    fn measure(&self, l: &Candidate, s: &str) -> Option<f64> {
        let font = &self.0[l.face];
        let gap = [0., 0.12, 0.3][l.face] * l.size;
        let scale = l.size / 24.;
        s.chars()
            .try_fold(-gap, |w, ch| Some(w + font.get(&ch)?.advance * scale + gap))
    }
    fn layout<'a>(&'a self, l: &'a Candidate) -> Option<Layout<'a>> {
        if let Some(path) = l.path.as_deref()
            && !fits_bends(path,l.room*0.5,self.measure(l,&l.text)?,l.size,l.face) {
            return None;
        }
        self.layout_at(l, l.room * 0.5)
    }
    fn layout_at<'a>(&'a self, l: &'a Candidate, station: f64) -> Option<Layout<'a>> {
        let font = &self.0[l.face];
        let gap = [0., 0.12, 0.3][l.face] * l.size;
        let scale = l.size / 24.;
        let measure = |s: &str| self.measure(l, s);
        let full = measure(&l.text)?;
        if full <= 0. || full > l.room {
            return None;
        }
        let mut glyphs = Vec::with_capacity(l.text.len());
        let mut width = full;
        if let Some(path) = l.path.as_deref() {
            let (_, axis) = Cursor::new(path).sample(station)?;
            let reverse = axis[0] < 0. || (axis[0] == 0. && axis[1] > 0.);
            let mut cursor = Cursor::new(path);
            let mut pen = station - full * 0.5;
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
    zoom: f64,
) -> Result<usize> {
    let grid = AnchorGrid::new(zoom, dpr);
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
            continued: false,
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
        let mut place = |layout: Layout<'_>, canvas: &mut Canvas| -> Result<()> {
            canvas.spend(occupied.len())?;
            let [x, y, r, b] = layout.bounds();
            if x < 0. || y < 0. || r >= canvas.width as f64 || b >= canvas.height as f64 {
                return Ok(());
            }
            if occupied.iter().any(|([p, q, u, v], s)| {
                let repeat = 125. * grid.pixel;
                if *s == l.text
                    && l.path.is_some()
                    && ((r + x - u - p) * 0.5).hypot((b + y - v - q) * 0.5) < repeat
                {
                    return true;
                }
                let pad = if *s == l.text && l.path.is_none() {
                    200. * dpr
                } else {
                    0.
                };
                r + pad > *p && x - pad < *u && b + pad > *q && y - pad < *v
            }) {
                return Ok(());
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
            Ok(())
        };
        let Some(path) = l.path.as_deref() else {
            if let Some(layout) = fonts.layout(l) {
                place(layout, canvas)?;
            }
            continue;
        };
        let Some(width) = fonts.measure(l, &l.text) else {
            continue;
        };
        let em = if l.face == 0 { 15. } else { 18. } * grid.pixel;
        let width = width * (em / l.size);
        if width <= 0. || width > l.room {
            continue;
        }
        let mut shaped = false;
        for station in stations(l.room, width, em, grid, l.continued) {
            canvas.spend(4 * path.len() + l.text.len())?;
            if fits_bends(path,station,width,em,l.face)
                && let Some(layout) = fonts.layout_at(l, station) {
                shaped = true;
                place(layout, canvas)?;
            }
        }
        // Short, non-continuing lines get a centre attempt if the junction
        // offset could not fit or every candidate straddled a sharp corner.
        if !shaped && !l.continued {
            canvas.spend(4 * path.len() + l.text.len())?;
            if fits_bends(path,l.room*0.5,width,em,l.face)
                && let Some(layout) = fonts.layout_at(l,l.room*0.5) {
                place(layout, canvas)?;
            }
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
            continued: false,
            room: path.windows(2).map(segment).sum(),
            size: 10.,
            face: 0,
        }
    }
    #[test]
    fn long_streets_repeat_in_css_space_and_short_lines_avoid_junctions() {
        let f = fonts();
        let road = street(&[[-100., 40.], [1600., 40.]]);
        let width = f.measure(&road, &road.text).unwrap();
        let grid = AnchorGrid::new(14., 1.);
        let at = stations(road.room, width, 10., grid, false).collect::<Vec<_>>();
        assert_eq!(at, [45., 295., 545., 795., 1045., 1295., 1545.]);
        assert_eq!(
            stations(900., 100., 20., AnchorGrid::new(14., 2.), true).collect::<Vec<_>>(),
            [250., 750.]
        );
        assert_eq!(
            stations(700., 210., 10., grid, false).collect::<Vec<_>>(),
            [125., 397.5]
        );
        let visible = f.layout_at(&road, at[1]).unwrap().bounds();
        assert!(visible[0] > 0. && visible[2] < 320.);
        assert!(f.layout(&road).unwrap().bounds()[0] > 320.);
        assert_eq!(stations(55., width, 10., grid, false).count(), 0);
        assert!(f.layout(&street(&[[1., 5.], [56., 5.]])).is_some());
    }
    #[test]
    fn street_anchor_phase_matches_maplibre_overscaled_source_tiles() {
        // getAnchors, 8192 extent, shaped width 120 at 24 em, 15 px at z18.
        for (z, local, continued) in [
            (14., 67.5, 125.), (15., 135., 250.), (16., 270., 250.),
            (17., 40., 250.), (18., 80., 250.),
        ] {
            for (fraction,dpr) in [(0.,1.), (0.5,1.75), (0.75,2.)] {
                let grid = AnchorGrid::new(z+fraction,dpr);
                let p = grid.pixel;
                for (edge,first) in [(false,local),(true,continued)] {
                    let mut marks = stations(2000.*p,75.*p,15.*p,grid,edge);
                    assert!((marks.next().unwrap()/p-first).abs()<1e-8);
                    assert!((marks.next().unwrap()/p-first-250.).abs()<1e-8);
                }
            }
        }
    }
    #[test]
    fn buffered_lines_reenter_without_bridging_across_the_tile() {
        let mut lines = Vec::new();
        runs(&[[-5., 3.], [12., 3.], [12., 8.], [-5., 8.]], 10., |p| {
            lines.push(p.to_vec());
            Ok(())
        })
        .unwrap();
        assert_eq!(
            lines,
            [vec![[0., 3.], [10., 3.]], vec![[10., 8.], [0., 8.]]]
        );
    }
    #[test]
    fn opposite_bends_accumulate_only_within_the_anchor_window() {
        let angle=20_f64.to_radians();
        for gap in [4.,9.,10.] {
            let x=gap*angle.cos();
            let y=gap*angle.sin();
            let mut line=[[0.,0.],[60.,0.],[60.,0.],[60.+x,y],[120.+x,y]];
            for _ in 0..2 {
                let station=60.+gap*0.5;
                assert_eq!(fits_bends(&line,station,75.,15.,0),gap>9.);
                assert!(fits_bends(&line,station,75.,15.,2));
                assert!(fits_bends(&line,20.,30.,15.,0));
                line.reverse();
            }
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
