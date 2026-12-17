use super::*;
#[derive(Deserialize, Debug, Default)]
#[serde(default)]
struct Station {
    x: f64,
    y: f64,
    h: f64,
    slope: f64,
    weight: f64,
    shoulder: f64,
    verge: f64,
    downhill: f64,
    bend: f64,
    kerb: f64,
    spur: Option<f64>,
}
#[derive(Deserialize, Debug)]
struct Strip {
    left: f64,
    right: f64,
    seam: bool,
    line: Vec<Station>,
}
#[derive(Deserialize, Debug, Default)]
#[serde(default)]
struct Crossing {
    x: f64,
    y: f64,
    dx: f64,
    dy: f64,
    h: f64,
    sign: f64,
    half: Option<f64>,
    weight: f64,
    slope: f64,
    horizontal: bool,
}
#[derive(Deserialize, Debug, Default)]
#[serde(default)]
pub(super) struct Grade {
    strips: Vec<Strip>,
    crossings: Vec<Crossing>,
    protected: Vec<Polygon>,
    #[serde(skip)]
    cells: Cells,
    #[serde(skip)]
    rows: Vec<(usize, usize)>,
}
impl Grade {
    pub(super) fn bytes(&self) -> usize {
        heap(&self.strips)
            + self.strips.iter().map(|s| heap(&s.line)).sum::<usize>()
            + heap(&self.crossings)
            + polys(&self.protected)
            + self.cells.bytes()
            + heap(&self.rows)
    }
    pub(super) fn index(&mut self) -> Result<()> {
        for (j, p) in self.strips.iter().enumerate() {
            for i in 1..p.line.len() {
                let (a, b) = (&p.line[i - 1], &p.line[i]);
                let len = hypot2(b.x - a.x, b.y - a.y);
                if !(0.01..=1.01).contains(&len) {
                    continue;
                }
                let r = (p.left.max(p.right) + a.shoulder.max(b.shoulder))
                    .max(a.spur.unwrap_or_default().abs())
                    .max(b.spur.unwrap_or_default().abs())
                    .max(if a.verge != 0. || b.verge != 0. {
                        8.
                    } else {
                        0.
                    })
                    + 1.;
                self.cells.add([a.x, a.y], r, 6., self.rows.len())?;
                self.rows.push((j, i));
            }
        }
        Ok(())
    }
    pub(super) fn at(&self, q: Query, mut h: f64, raw: &dyn Fn(Query) -> f64) -> f64 {
        if q.labelled() {
            return h;
        }
        let Query {
            x, y, reference, ..
        } = q;
        let list = self.cells.at(x, y, 6.);
        if list.is_empty() && self.crossings.is_empty() {
            return h;
        }
        let edge = q.edge();
        if q.side.is_none() && self.protected.iter().any(|p| in_polygon(p, x, y)) {
            return h;
        }
        if edge < 24. {
            for c in &self.crossings {
                let (px, py) = (x - c.x, y - c.y);
                let v = py * c.dx - px * c.dy;
                let along = (px * c.dx + py * c.dy).abs();
                let center = |horizontal| {
                    if horizontal {
                        raw(Query {
                            x: c.x + py * c.dx / c.dy,
                            side: None,
                            ..q
                        })
                    } else {
                        raw(Query {
                            y: c.y + px * c.dy / c.dx,
                            side: None,
                            ..q
                        })
                    }
                };
                if let Some(half) = c.half {
                    if along >= 21. || v.abs() > half + 4. {
                        continue;
                    }
                    let target = center(c.horizontal) + c.slope * v;
                    if target.is_finite() {
                        h += (target - h)
                            * c.weight
                            * ease((half + 4. - v.abs()) / 4.)
                            * ease((21. - along) / 13.)
                    }
                } else {
                    let d = c.sign * v;
                    if edge >= 12. || d <= 1. || d >= 8. || along > 16. {
                        continue;
                    }
                    let target = if edge < 1e-5 {
                        c.h - reference
                    } else {
                        center(c.dx.abs() <= c.dy.abs())
                    };
                    if target < h {
                        h += (target - h)
                            * ease(d - 1.)
                            * ease((8. - d) / 4.)
                            * ease((12. - edge) / 6.)
                    }
                }
            }
        }
        if edge < 1e-5 {
            return h;
        }
        let mut nearest = None;
        let mut best = f64::INFINITY;
        for &k in list {
            let (j, i) = self.rows[k];
            let strip = &self.strips[j];
            let (a, b) = (&strip.line[i - 1], &strip.line[i]);
            let len = hypot2(b.x - a.x, b.y - a.y);
            let (dx, dy) = ((b.x - a.x) / len, (b.y - a.y) / len);
            let (px, py) = (x - a.x, y - a.y);
            let (u, v) = (px * dx + py * dy, py * dx - px * dy);
            let t = (u / len).clamp(0., 1.);
            let end = u - t * len;
            let d2 = v * v + end * end;
            if d2 >= best {
                continue;
            }
            let dist = d2.sqrt();
            let extra = dist - if v < 0. { strip.right } else { strip.left };
            let spur = a.spur.or(b.spur).unwrap_or_default();
            let width = a.shoulder + t * (b.shoulder - a.shoulder);
            let verge = (a.verge != 0. || b.verge != 0.) && dist < 8.;
            if extra >= width && !verge && !(spur * v > 0. && dist < spur.abs()) {
                continue;
            }
            best = d2;
            nearest = Some((strip, i, t, v, extra, width, spur));
        }
        let Some((strip, i, t, v, offset, shoulder, spur)) = nearest else {
            return h;
        };
        let (a, b) = (&strip.line[i - 1], &strip.line[i]);
        let dist = best.sqrt();
        let weight = (a.weight + t * (b.weight - a.weight)) * ease(1. - offset / shoulder);
        let target = a.h + t * (b.h - a.h) - reference + v * (a.slope + t * (b.slope - a.slope));
        let mut goal = target;
        let mix = |a: f64, b: f64| a * (1. - t) + b * t;
        let bend = mix(a.bend, b.bend);
        if bend != 0. {
            let (mut total, mut sum) = (0., 0.);
            for p in &strip.line[i.saturating_sub(16)..(i + 17).min(strip.line.len())] {
                let w = (-((p.x - x).powi(2) + (p.y - y).powi(2)) / 28.).exp();
                total += w;
                sum += w * (p.h - reference);
            }
            goal += bend * (sum / total - goal);
        }
        if edge < 14. && strip.seam {
            let [x0, y0, x1, y1] = q.bounds;
            let x = if edge == x - x0 {
                x0
            } else if edge == x1 - x {
                x1
            } else {
                x
            };
            let y = if edge == y - y0 {
                y0
            } else if edge == y1 - y {
                y1
            } else {
                y
            };
            let anchor = raw(Query { x, y, ..q });
            if anchor.is_finite() {
                goal += (anchor - target) * (1. - ease(edge / 14.))
            }
        }
        let width = if spur * v > 0. && h > goal {
            spur.abs() - dist
        } else {
            1.2 - offset
        };
        let fill = mix(a.kerb, b.kerb) * ease(width / 1.1) * ease(edge / 2.);
        let bank = mix(a.verge, b.verge);
        let side = if bank == 0. {
            0.
        } else {
            ease(bank.signum() * v)
        };
        let uphill = bank.abs() * side * ease((8. - dist) / 4.);
        let verge = ease(edge / 4.)
            * (uphill + mix(a.downhill, b.downhill) * (1. - side) * ease((8. - dist) / 2.5));
        let blend = verge.max(fill).max(
            weight
                * if strip.seam {
                    1.
                } else {
                    ease((edge - 3.) / 20.)
                },
        );
        h + (goal - h) * blend
    }
}
