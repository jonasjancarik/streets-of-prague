use super::*;
pub(super) mod labels;
type Colour = [u8; 3];
const WATER: Colour = [52, 70, 79];
const INK: Colour = [20, 13, 12];

pub(super) struct Canvas {
    pub rgba: Vec<u8>,
    pub features: usize,
    width: usize,
    height: usize,
    clip: Vec<[usize; 2]>,
    crossings: Vec<(usize, f64)>,
    remaining: usize,
}
fn grow(z: f64, from: f64, a: f64, to: f64, b: f64) -> f64 {
    a + (b - a) * (1.5_f64.powf(z.clamp(from, to) - from) - 1.) / (1.5_f64.powf(to - from) - 1.)
}
#[derive(Clone, Copy)]
struct Stroke {
    colour: Colour,
    width: f64,
    alpha: f64,
    dash: Option<[f64; 2]>,
}
impl Stroke {
    fn new(colour: Colour, width: f64) -> Self {
        Self {
            colour,
            width,
            alpha: 1.,
            dash: None,
        }
    }
}
fn road(z: f64, class: &str, pass: u8) -> Option<Stroke> {
    let s = |colour, from, a, b| Stroke::new(colour, grow(z, from, a, 18., b));
    Some(match (class, pass) {
        ("rail", 0) => Stroke {
            dash: Some([3., 2.]),
            ..s([108, 93, 85], 11., 0.6, 2.5)
        },
        ("minor" | "service", 1 | 2) if z >= 12. => {
            let mut line = if pass == 1 {
                s([191, 174, 146], 12., 1., 18.)
            } else {
                s([250, 246, 238], 12., 0.5, 15.)
            };
            line.alpha = ((z - 12.) / 1.5).clamp(0., 1.);
            line
        }
        ("path" | "track" | "pedestrian", 3) if z >= 15. => Stroke {
            dash: Some([2., 1.5]),
            ..s([155, 138, 114], 15., 0.6, 1.6)
        },
        ("primary" | "secondary" | "tertiary", 4) => Stroke {
            alpha: 0.6,
            ..s(INK, 10., 2.2, 27.)
        },
        ("primary" | "secondary" | "tertiary", 5) => s([255, 250, 240], 10., 1.2, 23.),
        ("motorway" | "trunk", 6) => s(INK, 9., 1.6, 30.),
        ("motorway" | "trunk", 7) => s([200, 36, 29], 9., 1., 26.),
        _ => return None,
    })
}
fn pixel(x: f64, limit: usize) -> usize {
    ((x - 0.5).ceil() as usize).min(limit)
}
impl Canvas {
    pub fn new([w, h]: [u32; 2]) -> Self {
        Self {
            width: w as usize,
            height: h as usize,
            rgba: PAPER.repeat((w * h) as usize),
            features: 0,
            clip: vec![[0, w as usize]; h as usize],
            crossings: Vec::new(),
            remaining: 400_000_000 + ((w * h) as usize).saturating_sub(super::BASE_PIXELS) * 40,
        }
    }
    fn spend(&mut self, n: usize) -> Result<()> {
        self.remaining = self
            .remaining
            .checked_sub(n)
            .ok_or_else(|| anyhow::anyhow!("poster work limit"))?;
        Ok(())
    }
    fn colour(&mut self, x: usize, y: usize, c: Colour, a: f64) {
        let at = (y * self.width + x) * 4;
        let dst = &mut self.rgba[at..at + 3];
        if a >= 1. {
            dst.copy_from_slice(&c);
        } else {
            for (p, v) in dst.iter_mut().zip(c) {
                *p = (f64::from(*p) * (1. - a) + f64::from(v) * a).round() as u8;
            }
        }
    }
    // Pixel centres and half-open edges keep adjacent buffered tiles single-owned.
    fn spans(&mut self, paths: &[Vec<Point>], fill: Option<(Colour, f64)>) -> Result<()> {
        self.crossings.clear();
        for path in paths {
            for edge in path.windows(2) {
                let (a, b) = if edge[0][1] <= edge[1][1] {
                    (edge[0], edge[1])
                } else {
                    (edge[1], edge[0])
                };
                let start = pixel(a[1], self.height);
                let end = pixel(b[1], self.height);
                self.spend(end - start)?;
                ensure!(
                    self.crossings.len() + end - start <= 524288,
                    "poster polygon scanline limit"
                );
                for y in start..end {
                    self.crossings.push((
                        y,
                        a[0] + (b[0] - a[0]) * ((y as f64 + 0.5 - a[1]) / (b[1] - a[1])),
                    ));
                }
            }
        }
        self.crossings
            .sort_unstable_by(|a, b| a.0.cmp(&b.0).then(a.1.total_cmp(&b.1)));
        ensure!(
            self.crossings.len().is_multiple_of(2),
            "poster open polygon"
        );
        for i in (0..self.crossings.len()).step_by(2) {
            let (y, left) = self.crossings[i];
            let (r, right) = self.crossings[i + 1];
            ensure!(y == r, "poster ring does not close");
            let (lo, hi) = (pixel(left, self.width), pixel(right, self.width));
            if let Some((c, a)) = fill {
                let [l, h] = self.clip[y];
                let range = lo.max(l)..hi.min(h);
                self.spend(range.len())?;
                for x in range {
                    self.colour(x, y, c, a);
                }
            } else {
                self.clip[y] = [lo, hi];
            }
        }
        Ok(())
    }
    fn stroke(&mut self, paths: &[Vec<Point>], s: Stroke, dpr: f64) -> Result<()> {
        let width = s.width * dpr;
        let reach = width * 0.5 + 0.5;
        for path in paths {
            let mut travelled = 0.;
            for edge in path.windows(2) {
                let [[x, y], [u, v]] = [edge[0], edge[1]];
                let (dx, dy) = (u - x, v - y);
                let length = dx.hypot(dy);
                if length < 1e-8 {
                    continue;
                }
                let (a, b) = (dx / length, dy / length);
                let rows =
                    pixel(y.min(v) - reach, self.height)..pixel(y.max(v) + reach, self.height);
                self.spend(rows.len())?;
                for row in rows {
                    let py = row as f64 + 0.5 - y;
                    let [l, h] = self.clip[row];
                    let (mut lo, mut hi) = (x.min(u) - reach, x.max(u) + reach);
                    if b.abs() > 1e-8 {
                        let mid = x + py * a / b;
                        lo = lo.max(mid - reach / b.abs());
                        hi = hi.min(mid + reach / b.abs());
                    }
                    let cols = pixel(lo, self.width).max(l)..pixel(hi, self.width).min(h);
                    self.spend(cols.len())?;
                    for col in cols {
                        let px = col as f64 + 0.5 - x;
                        let t = (px * a + py * b).clamp(0., length);
                        if let Some([on, off]) = s.dash
                            && (travelled + t) / width % (on + off) >= on
                        {
                            continue;
                        }
                        let alpha =
                            (reach - (px - t * a).hypot(py - t * b)).clamp(0., 1.) * s.alpha;
                        if alpha > 0. {
                            self.colour(col, row, s.colour, alpha);
                        }
                    }
                }
                travelled += length;
            }
        }
        Ok(())
    }
    pub fn paint(&mut self, plan: &Plan, key: Key, tile: &Tile<'_>) -> Result<()> {
        // Project both ends of each common boundary identically. The tile
        // buffer is still available for joins, casings and labels.
        let z = plan.zoom;
        let dpr = plan.view.dpr;
        let mut corners = Vec::new();
        for uv in [[0., 0.], [1., 0.], [1., 1.], [0., 1.], [0., 0.]] {
            corners.push(plan.pixel(key, uv)?);
        }
        self.clip.fill([0, 0]);
        self.spans(&[corners], None)?;
        let mut roads = Vec::new();
        let mut vertices = 0;
        for (index, name) in [
            "landuse",
            "landcover",
            "landuse",
            "water",
            "waterway",
            "building",
            "transportation",
        ]
        .iter()
        .enumerate()
        {
            let Some(layer) = tile.layers.get(*name) else {
                continue;
            };
            if index == 5 && z < 14. {
                continue;
            }
            let scale = 1. / f64::from(layer.extent);
            for f in layer.poster_features() {
                let mut f = f?;
                let tag = |key: &str| f.props.get(key).and_then(|v| v.as_str()).unwrap_or("");
                let class = tag("class");
                let tunnel = tag("brunnel") == "tunnel";
                let fill = match (index, class, f.kind) {
                    (0, "industrial" | "railway", 3) => Some(([224, 214, 196], 1.)),
                    (1, "wood", 3) => Some(([185, 189, 143], 1.)),
                    (1, "farmland", 3) => Some(([226, 219, 189], 1.)),
                    (1, "grass" | "wetland", 3) => Some(([203, 205, 156], 1.)),
                    (2, "cemetery", 3) => Some(([195, 193, 159], 1.)),
                    (3, _, 3) => Some((WATER, 1.)),
                    (5, _, 3) => Some(([211, 195, 168], (z - 14.).clamp(0., 1.))),
                    (4 | 6, _, 2) if !tunnel => None,
                    _ => continue,
                };
                for path in &mut f.geometry {
                    vertices += path.len();
                    ensure!(vertices <= 400000, "poster projected tile vertices");
                    self.spend(path.len() * 8)?;
                    for p in path {
                        *p = plan.pixel(key, [p[0] * scale, p[1] * scale])?;
                    }
                }
                self.features += 1;
                if let Some((c, a)) = fill {
                    self.spans(&f.geometry, Some((c, a)))?;
                    if index == 5 {
                        self.stroke(
                            &f.geometry,
                            Stroke {
                                alpha: a,
                                ..Stroke::new([187, 169, 139], 1.)
                            },
                            dpr,
                        )?;
                    }
                } else if index == 4 {
                    self.stroke(
                        &f.geometry,
                        Stroke::new(WATER, grow(z, 12., 0.5, 18., 4.)),
                        dpr,
                    )?;
                } else if (0..8).any(|pass| road(z, class, pass).is_some()) {
                    ensure!(roads.len() < 32768, "poster road feature count");
                    roads.push((class.to_owned(), f.geometry));
                }
            }
        }
        for pass in 0..8 {
            for (class, paths) in &roads {
                if let Some(s) = road(z, class, pass) {
                    self.stroke(paths, s, dpr)?;
                }
            }
        }
        Ok(())
    }
}
#[test]
fn holes_and_half_open_tile_edges() {
    let mut c = Canvas::new([8, 8]);
    let ring = |a: f64, b: f64| vec![[a, a], [b, a], [b, b], [a, b], [a, a]];
    c.spans(&[ring(0., 8.), ring(2., 6.)], Some((WATER, 1.)))
        .unwrap();
    assert_eq!(
        c.rgba.chunks_exact(4).filter(|p| p[..3] == WATER).count(),
        48
    );
    c.clip.fill([0, 0]);
    c.spans(&[ring(2., 6.)], None).unwrap();
    c.spans(&[ring(0., 8.)], Some((INK, 1.))).unwrap();
    assert_eq!(c.rgba.chunks_exact(4).filter(|p| p[..3] == INK).count(), 16);
    assert_eq!(road(15., "minor", 2).unwrap().colour, [250, 246, 238]);
    assert!(road(14., "path", 3).is_none());
}
