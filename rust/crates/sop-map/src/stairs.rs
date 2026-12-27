//! Fit only compact flights confirmed by a single ground-level walk segment.
use super::*;
use sop_world::tin::Tin;

struct Fit {
    id: usize,
    x: f64,
    y: f64,
    dx: f64,
    dy: f64,
    half: f64,
    length: f64,
    low: f64,
    high: f64,
    count: usize,
}
impl Fit {
    fn at(&self, s: f64, w: f64) -> Point {
        [
            self.x + self.dx * s - self.dy * w,
            self.y + self.dy * s + self.dx * w,
        ]
    }
    fn radius(&self) -> f64 {
        (self.length / 2. + 3.).hypot(self.half + 1.5)
    }
    fn square(&self, paved: &terrain::Regions) -> (V, V) {
        let run = self.length / self.count as f64;
        let limit = (self.half * 0.3).min(0.4);
        let mut edges: Vec<Point> = vec![];
        'row: for i in 0..=self.count {
            let mut pair = [0.; 2];
            let s = i as f64 * run;
            for (k, sign) in [-1., 1.].into_iter().enumerate() {
                let mut lo = self.half - limit;
                let mut hi = self.half + limit;
                let inside = |d| paved.at(self.at(s, d * sign)) == 1;
                if !inside(lo) || inside(hi) {
                    break 'row;
                }
                while hi - lo > 0.0005 {
                    let mid = (lo + hi) / 2.;
                    if inside(mid) { lo = mid } else { hi = mid }
                }
                pair[k] = hi * sign;
                if i > 0 && (pair[k] - edges[i - 1][k]).abs() > 0.2 * run {
                    break 'row;
                }
            }
            edges.push(pair);
        }
        if edges.len() != self.count + 1 {
            edges = vec![[-self.half, self.half]; self.count + 1];
        }
        let half = edges
            .iter()
            .flatten()
            .fold(self.half, |w, d| w.max(d.abs()));
        let mut t = vec![];
        let mut n = vec![];
        for (i, pair) in edges.windows(2).enumerate() {
            let [a, b] = pair[0];
            let [c, d] = pair[1];
            let s = i as f64 * run;
            let h = self.low + (self.high - self.low) * (i + 1) as f64 / self.count as f64;
            let coords = |pts: &[Point]| {
                std::iter::once(h)
                    .chain(pts.iter().flatten().copied())
                    .collect::<Vec<_>>()
            };
            t.push(coords(&[
                self.at(s, a),
                self.at(s, b),
                self.at(s + run, d),
                self.at(s + run, c),
            ]));
            n.push(coords(&[
                self.at(s + 0.03, a + (c - a) * 0.03 / run),
                self.at(s + 0.03, b + (d - b) * 0.03 / run),
            ]));
        }
        (
            json!([self.id,{"t":t,"n":n}]),
            json!({"x":self.x,"y":self.y,"dx":self.dx,"dy":self.dy,"length":self.length,"half":half,"low":self.low,"high":self.high}),
        )
    }
}
pub fn fit(t: &V, tin: &Tin) -> Result<(Vec<V>, Vec<V>, Vec<Point>)> {
    let mut fits = vec![];
    if items(&t["flights"]).is_empty() {
        return Ok((vec![], vec![], vec![]));
    }
    let make = |keys: &[&str]| -> Result<terrain::Regions> {
        let mut polys = vec![];
        for k in keys {
            for p in items(&t["roads"][k]) {
                polys.push((1, parse(p)?));
            }
        }
        Ok(terrain::Regions::new(polys))
    };
    let blocked = make(&["road", "sett", "trambed"])?;
    let paved = make(&["pavement", "pavement_asphalt", "path"])?;
    let [a, b, c, d] = tin.file.r#box;
    let height = |x, y| tin.sample(x, y, None, 0.);
    for (id, flight) in items(&t["flights"]).iter().enumerate() {
        let steps = items(&flight["t"]);
        if !(3..=32).contains(&steps.len()) || items(&flight["n"]).len() + 1 != steps.len() {
            continue;
        }
        let mut points = vec![];
        let mut area = 0.;
        for step in steps {
            let ring: Vec<f64> = parse(step)?;
            ensure!(
                ring.len() >= 7 && ring.len() % 2 == 1,
                "invalid stair outline"
            );
            let pts = ring[1..].as_chunks::<2>().0;
            area += pts
                .iter()
                .zip(pts.iter().cycle().skip(1))
                .map(|(p, q)| p[0] * q[1] - p[1] * q[0])
                .sum::<f64>()
                .abs()
                / 2.;
            points.extend_from_slice(pts);
        }
        let mut best = None;
        let mut score = f64::INFINITY;
        let measured = parse::<f64>(&steps.last().unwrap()[0])? - parse::<f64>(&steps[0][0])?;
        for path in items(&t["walk"]) {
            let width = path["width"].as_f64().unwrap_or_default();
            if !(1. ..=4.).contains(&width)
                || path["bridge"] == true
                || path["tunnel"] == true
                || path["level"].as_i64().unwrap_or(0) != 0
                || !matches!(path["hw"].as_str(), Some("footway" | "steps" | "path"))
            {
                continue;
            }
            for w in parse::<Vec<Point>>(&path["pts"])?.windows(2) {
                let [u, v] = w[0];
                let span = (w[1][0] - u).hypot(w[1][1] - v);
                if span < 1. {
                    continue;
                }
                let (mut dx, mut dy) = ((w[1][0] - u) / span, (w[1][1] - v) / span);
                let (mut start, mut end, mut left, mut right) = (
                    f64::INFINITY,
                    f64::NEG_INFINITY,
                    f64::INFINITY,
                    f64::NEG_INFINITY,
                );
                for &[px, py] in &points {
                    let s = (px - u) * dx + (py - v) * dy;
                    let r = (py - v) * dx - (px - u) * dy;
                    start = start.min(s);
                    end = end.max(s);
                    left = left.min(r);
                    right = right.max(r);
                }
                let length = end - start;
                let offset = (left + right).abs() / 2.;
                if start < -0.65
                    || end > span + 0.65
                    || !(1.2..=12.).contains(&length)
                    || offset > 0.4
                    || !(0.65 * width..=1.15 * width).contains(&(right - left))
                    || area < 0.83 * length * (right - left)
                {
                    continue;
                }
                if [start, end].iter().any(|s| {
                    let x = u + dx * s;
                    let y = v + dy * s;
                    (x - a).min(c - x).min(y - b).min(d - y) < 5.
                }) {
                    continue;
                }
                let (mut x, mut y) = (u + dx * start, v + dy * start);
                let Some((mut low, mut high)) =
                    height(x, y).zip(height(u + dx * end, v + dy * end))
                else {
                    continue;
                };
                if low > high {
                    std::mem::swap(&mut low, &mut high);
                    x += length * dx;
                    y += length * dy;
                    dx = -dx;
                    dy = -dy;
                }
                let rise = high - low;
                let count = (rise / 0.16).round() as usize;
                if rise < 0.36
                    || (rise - measured).abs() >= 0.5
                    || !(0.23..=0.65).contains(&(length / count as f64))
                {
                    continue;
                }
                if points.iter().any(|&[px, py]| {
                    height(px, py).is_none_or(|h| {
                        (h - low - rise * ((px - x) * dx + (py - y) * dy) / length).abs() > 0.6
                    })
                }) {
                    continue;
                }
                let error = offset + 1. - area / (length * (right - left));
                if error < score {
                    score = error;
                    best = Some(Fit {
                        id,
                        x,
                        y,
                        dx,
                        dy,
                        length,
                        half: width / 2.,
                        low,
                        high,
                        count,
                    });
                }
            }
        }
        if let Some(f) = best {
            if (0..=((f.length + 6.) * 2.) as usize).any(|i| {
                [-f.half, 0., f.half]
                    .iter()
                    .any(|&w| blocked.at(f.at(i as f64 / 2. - 3., w)) != 0)
            }) {
                continue;
            }
            fits.push(f);
        }
    }
    let mut flights = vec![];
    let mut stairs = vec![];
    let mut points = vec![];
    for f in &fits {
        let [x, y] = f.at(f.length / 2., 0.);
        if fits.iter().any(|g| {
            let [u, v] = g.at(g.length / 2., 0.);
            f.id != g.id && (x - u).hypot(y - v) < f.radius() + g.radius()
        }) {
            continue;
        }
        let (flight, stair) = f.square(&paved);
        flights.push(flight);
        stairs.push(stair);
        points.extend([f.at(0., 0.), f.at(f.length, 0.)]);
    }
    Ok((flights, stairs, points))
}

#[test]
fn square_steps_share_an_edge_and_end_at_landing() {
    let fit = Fit {
        id: 2,
        x: 0.,
        y: 0.,
        dx: 1.,
        dy: 0.,
        half: 1.,
        length: 3.,
        low: 180.,
        high: 181.6,
        count: 10,
    };
    let (flight, _) = fit.square(&terrain::Regions::new(vec![]));
    let steps = items(&flight[1]["t"]);
    assert_eq!(steps.len(), 10);
    for pair in steps.windows(2) {
        assert!((pair[0][5].as_f64().unwrap() - pair[1][3].as_f64().unwrap()).abs() < 1e-10);
        assert_eq!(pair[0][6], pair[1][4]);
    }
    assert_eq!(steps.last().unwrap()[0], 181.6);
}
