use super::*;
#[derive(Deserialize, Debug)]
struct Shoulder {
    label: u8,
    grade: f64,
    depth: f64,
}
#[derive(Deserialize, Debug, Default)]
#[serde(default, rename_all = "camelCase")]
struct Station {
    x: f64,
    y: f64,
    lo: f64,
    hi: f64,
    graded: bool,
    fork_tip: bool,
    joined: bool,
    back: Option<[f64; 2]>,
    shoulder: Option<Shoulder>,
}
#[derive(Deserialize, Debug)]
pub(super) struct Banks {
    pub(super) terrace: crate::terrain::Terrace,
    runs: Vec<Vec<Station>>,
    #[serde(skip)]
    cells: Cells,
    #[serde(skip)]
    rows: Vec<(usize, usize)>,
    #[serde(skip)]
    corners: Vec<(usize, bool)>,
    #[serde(skip)]
    pub(super) graded: bool,
}
const REACH: f64 = 1.6;
impl Banks {
    pub(super) fn mount(&self, x:f64, y:f64, reference:f64) -> Option<[f64;4]> {
        let mut best = 1.25 * 1.25;
        let mut mount = None;
        for run in &self.runs {
            for (i,pair) in run.windows(2).enumerate() {
                let (a,b) = (&pair[0],&pair[1]);
                if (a.hi-a.lo).min(b.hi-b.lo) < 4.5 || (i==0 && !a.joined)
                    || (i+2==run.len() && !b.joined) {continue;}
                let (dx,dy) = (b.x-a.x,b.y-a.y);
                let t = ((x-a.x)*dx + (y-a.y)*dy)/(dx*dx+dy*dy);
                if !(0. ..=1.).contains(&t) {continue;}
                let (u,v) = (a.x+dx*t,a.y+dy*t);
                let d2 = (u-x).powi(2)+(v-y).powi(2);
                if d2 < best {
                    best=d2;
                    mount=Some([u,v,a.lo+(b.lo-a.lo)*t-reference,(-dx).atan2(dy)]);
                }
            }
        }
        mount
    }
    pub(super) fn bytes(&self) -> usize {
        heap(&self.runs)
            + self.runs.iter().map(heap).sum::<usize>()
            + polys(&self.terrace.polys)
            + self.cells.bytes()
            + heap(&self.rows)
            + heap(&self.corners)
    }
    pub(super) fn index(&mut self) -> Result<()> {
        for (j, run) in self.runs.iter().enumerate() {
            ensure!(!run.is_empty(), "empty terrace run");
            self.graded |= run[0].graded;
            for end in [false, true] {
                let p = &run[if end { run.len() - 1 } else { 0 }];
                if p.back.is_some() && p.shoulder.is_some() {
                    self.corners.push((j, end))
                }
            }
            for i in 1..run.len() {
                let (a, b) = (&run[i - 1], &run[i]);
                self.cells.rect(
                    [
                        a.x.min(b.x) - REACH,
                        a.y.min(b.y) - REACH,
                        a.x.max(b.x) + REACH,
                        a.y.max(b.y) + REACH,
                    ],
                    4.,
                    self.rows.len(),
                )?;
                self.rows.push((j, i));
            }
        }
        Ok(())
    }
    pub(super) fn at(&self, q: Query, graded: bool, raw: &dyn Fn(Query) -> f64) -> f64 {
        let raised = q.side == Some(self.terrace.label);
        let mut h = raw(if raised {
            Query { side: Some(0), ..q }
        } else {
            q
        });
        let Query {
            x, y, reference, ..
        } = q;
        let high = || self.terrace.polys.iter().any(|p| in_polygon(p, x, y));
        let mut dist = REACH * REACH;
        let mut nearest = None;
        if raised || !q.labelled() {
            for &k in self.cells.at(x, y, 4.) {
                let (j, i) = self.rows[k];
                let run = &self.runs[j];
                if run[0].graded != graded {
                    continue;
                }
                let (a, b) = (&run[i - 1], &run[i]);
                let (dx, dy) = (b.x - a.x, b.y - a.y);
                let (px, py) = (x - a.x, y - a.y);
                let t = ((px * dx + py * dy) / (dx * dx + dy * dy)).clamp(0., 1.);
                let d = (px - t * dx).powi(2) + (py - t * dy).powi(2);
                if d < dist {
                    dist = d;
                    nearest = Some((run, i, t, dx, dy))
                }
            }
        }
        if let Some((run, i, t, dx, dy)) = nearest {
            let (a, b) = (&run[i - 1], &run[i]);
            let outside = |p: &Station, sign: f64| {
                if !p.joined {
                    return false;
                }
                let (u, v) = (x - p.x, y - p.y);
                let Some([ex, ey]) = p.back else {
                    return sign * (u * dx + v * dy) < -1e-6;
                };
                let (dx, dy) = (ex - p.x, ey - p.y);
                let along = sign * (u * dy - v * dx);
                along < -1e-6 || (!raised && along < 1e-6 && u * dx + v * dy > 1e-6)
            };
            if !outside(a, 1.) && !outside(b, -1.) {
                let upper = raised || (q.side.is_none() && high());
                let target = if upper {
                    a.hi + (b.hi - a.hi) * t
                } else {
                    a.lo + (b.lo - a.lo) * t
                } - reference;
                let d = dist.sqrt();
                let start = if run[0].joined {
                    f64::INFINITY
                } else {
                    (i - 1) as f64
                };
                let end = if run[run.len() - 1].joined {
                    f64::INFINITY
                } else {
                    (run.len() - i) as f64
                };
                let reach = (start + t).min(end - t);
                let along = if a.graded {
                    reach / if upper { 7. } else { 3.5 }
                } else if upper {
                    1.
                } else {
                    reach / 2.
                };
                let weight = 1_f64.min((REACH - d) / 0.6);
                h += (target - h) * weight.min(along);
                if a.graded && !upper {
                    h -= (h - target - 0.5).max(0.) * weight.min(reach);
                    let tip = if a.fork_tip {
                        Some((a, t))
                    } else if b.fork_tip {
                        Some((b, 1. - t))
                    } else {
                        None
                    };
                    if let Some((p, u)) = tip {
                        let lip = raw(Query {
                            x: p.x,
                            y: p.y,
                            side: Some(0),
                            ..q
                        }) - target
                            - 0.5;
                        if lip > 0. {
                            let slope = target + 0.5 * (1. - d) + lip * (1. - u);
                            h += (slope - h).max(0.) * weight
                        }
                    }
                }
            }
        }
        for &(j, end) in &self.corners {
            let run = &self.runs[j];
            if run[0].graded != graded {
                continue;
            }
            let a = &run[if end { run.len() - 1 } else { 0 }];
            let (Some([ex, ey]), Some(c)) = (a.back, &a.shoulder) else {
                continue;
            };
            if q.labelled() && !raised && q.side != Some(c.label) {
                continue;
            }
            let width = hypot2(ex - a.x, ey - a.y);
            let (nx, ny) = ((ex - a.x) / width, (ey - a.y) / width);
            let d = (x - a.x) * nx + (y - a.y) * ny;
            let s = if end { 1. } else { -1. } * ((x - a.x) * ny - (y - a.y) * nx);
            if d < if q.side == Some(c.label) {
                -0.15
            } else {
                -1e-6
            } || d >= c.depth
                || s <= -7.
                || s >= 3.
            {
                continue;
            }
            if d < 1.5
                && (q.side == Some(0) || (q.side.is_none() && !high() && (s < 0. || d < 0.001)))
            {
                continue;
            }
            let w = fade(
                (3. * d / c.depth - 2.)
                    .max((-s - 5.) / 2.)
                    .max((s - 1.) / 2.),
            );
            return h + (a.hi - reference + s * c.grade - h) * w;
        }
        h
    }
}
