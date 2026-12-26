//! Two passes over ground roads. The second runs the game's profile sampler
//! before Python rejects regressions across connected tile seams.
use super::*;
use sop_world::levels::{Grade, Grades};
use std::collections::{BTreeMap, VecDeque};

struct Page {
    surface: terrain::Surface,
    roads: terrain::Regions,
    parts: Vec<Grade>,
    grades: Grades,
}
struct Map<'a> {
    dir: &'a Path,
    index: V,
    keys: HashSet<String>,
    mesh: HashSet<String>,
    origin: Point,
    size: f64,
    proposed: V,
    cache: VecDeque<(String, Page)>,
}
impl Map<'_> {
    fn key(&self, x: f64, y: f64) -> String {
        format!(
            "{}_{}",
            ((x + self.origin[0]) / self.size).floor() as i32,
            ((y + self.origin[1]) / self.size).floor() as i32
        )
    }
    fn sample(&mut self, p: Point) -> Result<Option<f64>> {
        let k = self.key(p[0], p[1]);
        if !self.keys.contains(&k) {
            return Ok(None);
        }
        let pos = self.cache.iter().position(|v| v.0 == k);
        let page = if let Some(i) = pos {
            &self.cache[i].1
        } else {
            let t: V = read(self.dir.join(format!("tiles/{k}.json")))?;
            let surface =
                terrain::Surface::load(self.dir, &k, &self.index, &t, 0., self.mesh.contains(&k))?;
            let mut polys = vec![];
            for mat in ["road", "sett", "trambed"] {
                for p in items(&t["roads"][mat]) {
                    polys.push((1, parse(p)?));
                }
            }
            let parts = items(&t["magistrala"])
                .iter()
                .chain(items(&self.proposed[&k]))
                .map(parse)
                .collect::<Result<Vec<Grade>>>()?;
            let grades = Grades::new(&parts)?;
            if self.cache.len() >= 24 {
                self.cache.pop_front();
            }
            self.cache.push_back((
                k,
                Page {
                    surface,
                    roads: terrain::Regions::new(polys),
                    parts,
                    grades,
                },
            ));
            &self.cache.back().unwrap().1
        };
        if page.roads.at(p) == 0 {
            return Ok(None);
        }
        let z = page
            .grades
            .sample(&page.parts, || page.surface.height(p, None), p, 0, None, 0.);
        ensure!(z.is_finite(), "invalid road height at {p:?}");
        Ok(Some(z))
    }
}
struct Sample {
    p: Point,
    dir: Point,
    s: f64,
    h: [Option<f64>; 5],
}
fn median(mut v: Vec<f64>) -> Option<f64> {
    v.sort_by(f64::total_cmp);
    v.get(v.len() / 2).copied()
}
fn ease(x: f64) -> f64 {
    let x = x.clamp(0., 1.);
    x * x * (3. - 2. * x)
}
fn fit(samples: &[Sample], hits: &[usize], half: f64, width: f64, end: f64) -> Vec<[f64; 12]> {
    if hits.is_empty() {
        return vec![];
    }
    let n = samples.len();
    let len = samples[n - 1].s;
    let mut low: Vec<_> = samples
        .iter()
        .map(|p| median(p.h.iter().flatten().copied().collect()))
        .collect();
    let mut high = low.clone();
    let limits: Vec<f64> = (0..n)
        .map(|i| {
            let a = samples[i.saturating_sub(4)].dir;
            let b = samples[(i + 4).min(n - 1)].dir;
            if a[0] * b[0] + a[1] * b[1] < 0.72 {
                0.025
            } else {
                0.16
            }
        })
        .collect();
    for reverse in [false, true] {
        for t in 1..n {
            let (i, j) = if reverse {
                (n - 1 - t, n - t)
            } else {
                (t, t - 1)
            };
            let rise = limits[i].min(limits[j]) * (samples[i].s - samples[j].s).abs();
            if let (Some(a), Some(b)) = (low[i], low[j]) {
                low[i] = Some(a.min(b + rise));
            }
            if let (Some(a), Some(b)) = (high[i], high[j]) {
                high[i] = Some(a.max(b - rise));
            }
        }
    }
    let mut out = vec![];
    let mut prev: Option<[f64; 5]> = None;
    let mut nearest = 0;
    for (i, p) in samples.iter().enumerate() {
        while nearest + 1 < hits.len() && hits[nearest + 1].abs_diff(i) < hits[nearest].abs_diff(i)
        {
            nearest += 1;
        }
        let distance = hits[nearest].abs_diff(i);
        if distance > 20 || low[i].is_none() {
            prev = None;
            continue;
        }
        let (mut w, mut s, mut ss, mut z, mut sz, mut cross) = (0., 0., 0., 0., 0., 0.);
        for j in i.saturating_sub(16)..(i + 17).min(n) {
            let q = &samples[j];
            let Some((a, b)) = low[j].zip(high[j]) else {
                continue;
            };
            let h = (a + b) / 2.;
            let d = q.s - p.s;
            let g = (-d * d / 36.).exp();
            w += g;
            s += g * d;
            ss += g * d * d;
            z += g * h;
            sz += g * d * h;
            cross += g * q.h[0]
                .zip(q.h[4])
                .map_or(0., |(r, l)| ((r - l) / width).clamp(-0.04, 0.04));
        }
        let det = w * ss - s * s;
        if det < 0.01 {
            prev = None;
            continue;
        }
        let node = [
            (p.p[0] * 100.).round() / 100.,
            (p.p[1] * 100.).round() / 100.,
            ((z * ss - s * sz) / det * 100.).round(),
            (cross / w * 1000.).round(),
            (100. * ease((20. - distance as f64) / 12.) * ease(p.s.min(len - p.s) / end)).round(),
        ];
        if let Some(q) = prev
            && q[..2] != node[..2]
        {
            out.push([
                0.,
                half + 0.12,
                q[0],
                q[1],
                q[2],
                q[3],
                node[0],
                node[1],
                node[2],
                node[3],
                q[4],
                node[4],
            ]);
        }
        prev = Some(node);
    }
    out
}
fn report(
    map: &Map,
    edge: &V,
    points: &[Sample],
    width: f64,
    left: f64,
    end: f64,
) -> (V, Vec<usize>) {
    let mut row = json!({"id":edge["id"]});
    let mut hits = vec![];
    let bbox = items(&map.index["bbox_wgs84"]);
    let mid = |k: usize| (bbox[k].as_f64().unwrap() + bbox[k + 2].as_f64().unwrap()) / 2.;
    let lat0 = mid(1);
    let lon0 = mid(0);
    let len = points.last().map_or(0., |p| p.s);
    let mut worst = [(0f64, [lat0, lon0]); 8];
    let lean = |p: &Sample| p.h[4].zip(p.h[0]).map(|(l, r)| (l - r) * 100. / width);
    for (i, p) in points.iter().enumerate() {
        if p.s < end || len - p.s < end || i == 0 {
            continue;
        }
        let mut note = |k: usize, v: f64| {
            if v.abs() > worst[k].0.abs() {
                let lat = lat0 + p.p[1] / (111132.92 - 559.82 * (2. * lat0.to_radians()).cos());
                let lon = lon0
                    + p.p[0]
                        / (111412.84 * lat.to_radians().cos()
                            - 93.5 * (3. * lat.to_radians()).cos());
                worst[k] = (v, [lat, lon]);
            }
        };
        let mut rough = false;
        let across = |j: usize| -> Option<f64> {
            let window = points.get(j.checked_sub(2)?..j + 3)?;
            median(window.iter().map(lean).collect::<Option<_>>()?)
        };
        if let Some(v) = across(i) {
            note(0, v);
            rough |= v.abs() > 13.5;
            if i >= 4
                && points[i - 4].s >= end
                && let Some(a) = across(i - 4)
            {
                note(1, v - a);
                rough |= (v - a).abs() > 10.;
            }
        }
        if let (Some(l), Some(c), Some(r)) = (p.h[4], p.h[2], p.h[0]) {
            note(6, c - l - (r - l) * left / width);
        }
        for k in 0..5 {
            let Some(h) = p.h[k] else { continue };
            if let Some(prior) = points[i - 1].h[k] {
                let change = h - prior;
                let beside = points
                    .get(i + 1)
                    .and_then(|q| q.h[k])
                    .map_or(0., |z| (z - h).abs())
                    .max(
                        i.checked_sub(2)
                            .and_then(|j| points[j].h[k])
                            .map_or(0., |z| (prior - z).abs()),
                    );
                note(7, (change.abs() - beside).max(0.));
            }
            for (m, d) in [2, 5, 12, 3].into_iter().enumerate() {
                if i < d || i + d >= points.len() {
                    continue;
                }
                let (a, b) = (&points[i - d], &points[i + d]);
                if a.s < end || len - b.s < end {
                    continue;
                }
                if let Some((x, y)) = a.h[k].zip(b.h[k]) {
                    let delta = h - (x + (y - x) * (p.s - a.s) / (b.s - a.s));
                    if m == 3 {
                        if k == 2 {
                            note(5, h - (x + y) / 2.);
                        }
                        continue;
                    }
                    note(2 + m, delta);
                    rough |= m < 3 && delta.abs() > 0.115 * d as f64 + 0.035;
                }
            }
        }
        if rough {
            hits.push(i);
        }
    }
    for (name, (v, at)) in [
        "lean", "twist", "wave2", "wave5", "wave12", "bump", "crown", "step",
    ]
    .into_iter()
    .zip(worst)
    {
        row[name] = json!(v);
        row[format!("{name}At")] = json!(at);
    }
    (row, hits)
}
// Prevent the shoulder of a fitted road from moving an adjacent parallel road.
fn protect(parts: &mut Vec<[f64; 12]>, roads: &[(f64, Vec<Point>)]) {
    let mut bins = HashMap::<_, Vec<_>>::new();
    let cell = |x: f64| (x / 24.).floor() as i32;
    for p in parts.iter() {
        bins.entry((cell(p[2]), cell(p[3]))).or_default().push(p);
    }
    let mut guards = vec![];
    for &(half, ref pts) in roads {
        for w in pts.windows(2) {
            let [x, y] = w[0];
            let [u, v] = w[1];
            let (dx, dy) = (u - x, v - y);
            let len = dx * dx + dy * dy;
            if len < 0.01 {
                continue;
            }
            let range = |a: f64, b: f64| cell(a.min(b) - half - 14.)..=cell(a.max(b) + half + 14.);
            if range(x, u).any(|i| {
                range(y, v).any(|j| {
                    bins.get(&(i, j)).is_some_and(|bin| {
                        bin.iter().any(|p| {
                            let (a, b) = (p[6] - p[2], p[7] - p[3]);
                            if (dx * a + dy * b).abs() < 0.6 * (len * (a * a + b * b)).sqrt() {
                                return false;
                            }
                            let t = (((p[2] - x) * dx + (p[3] - y) * dy) / len).clamp(0., 1.);
                            (p[2] - x - t * dx).hypot(p[3] - y - t * dy) < half + p[1] + 1.5
                        })
                    })
                })
            }) {
                guards.push([0., half, x, y, 0., 0., u, v, 0., 0., -1., -1.]);
            }
        }
    }
    parts.extend(guards);
}
#[test]
fn guards_only_parallel_neighbours() {
    let mut parts = vec![[0., 3., 5., 1., 0., 0., 6., 1., 0., 0., 100., 100.]];
    protect(
        &mut parts,
        &[
            (2., vec![[0., 4.], [12., 4.]]),
            (3., vec![[5., 0.], [5., 10.]]),
        ],
    );
    assert_eq!(parts.len(), 2);
    assert_eq!(parts[1][10], -1.);
}
pub fn run(dir: &Path, report_path: &Path, proposal: &Path, mode: &str) -> Result<()> {
    ensure!(
        matches!(mode, "--fit-grades" | "--grades"),
        "unknown grade mode"
    );
    let fitting = mode == "--fit-grades";
    let index: V = read(dir.join("index.json"))?;
    let origin = parse(&index["origin"])?;
    let size: f64 = parse(&index["tile"])?;
    let tiles: Vec<_> = items(&index["tiles"])
        .iter()
        .map(|v| format!("{}_{}", v[0], v[1]))
        .collect();
    ensure!(
        size > 0. && items(&index["bbox_wgs84"]).len() == 4,
        "map frame"
    );
    let mut map = Map {
        dir,
        keys: tiles.iter().cloned().collect(),
        mesh: parse(&index["tin"]["tiles"])?,
        index,
        origin,
        size,
        cache: VecDeque::new(),
        proposed: if fitting { V::Null } else { read(proposal)? },
    };
    let mut rows = vec![];
    let mut seen = HashSet::new();
    let mut parts = BTreeMap::<String, Vec<[f64; 12]>>::new();
    let mut fitted = vec![];
    let mut neighbours = vec![];
    for key in tiles {
        let tile: V = read(dir.join(format!("tiles/{key}.json")))?;
        for e in items(&tile["drive"]) {
            let id = e["id"].as_str().context("edge id")?;
            if !seen.insert(id.to_owned())
                || e["bridge"] == true
                || e["tunnel"] == true
                || !e["levels"].is_null()
                || e["level"].as_i64().unwrap_or(0) != 0
            {
                continue;
            }
            let width = e["width"].as_f64().unwrap_or(6.);
            let end = width.max(4.);
            let half = (width / 2.).max(1.);
            let [right, left] =
                [0, 1].map(|i| (e["kerb"][i].as_f64().unwrap_or(half).min(half) - 0.75).max(0.5));
            let mut points = vec![];
            let mut s = 0.;
            let pts = parse::<Vec<Point>>(&e["pts"])?;
            for pair in pts.windows(2) {
                let [x, y] = pair[0];
                let (dx, dy) = (pair[1][0] - x, pair[1][1] - y);
                let len = dx.hypot(dy);
                if len < 1e-6 {
                    continue;
                }
                let (u, v) = (dx / len, dy / len);
                let n = len.round().max(1.) as usize;
                for a in 0..n {
                    let d = len * a as f64 / n as f64;
                    let p = [x + u * d, y + v * d];
                    let mut h = [None; 5];
                    for (i, o) in [-right, -right / 2., 0., left / 2., left]
                        .into_iter()
                        .enumerate()
                    {
                        h[i] = map.sample([p[0] - v * o, p[1] + u * o])?;
                    }
                    points.push(Sample {
                        p,
                        dir: [u, v],
                        s: s + d,
                        h,
                    });
                }
                s += len;
            }
            let (row, hits) = report(&map, e, &points, left + right, left, end);
            rows.push(row);
            if fitting {
                let first = fitted.len();
                if e["hw"] != "service" && e["hw"] != "living_street" {
                    fitted.extend(fit(&points, &hits, left.max(right), left + right, end));
                }
                if first == fitted.len() {
                    neighbours.push((half, pts));
                }
            }
        }
    }
    protect(&mut fitted, &neighbours);
    for part in fitted {
        let pad = part[1] + 3.;
        let range = |a: f64, b: f64, o: f64| {
            ((a.min(b) + o - pad) / size).floor() as i32
                ..=((a.max(b) + o + pad) / size).floor() as i32
        };
        for x in range(part[2], part[6], origin[0]) {
            for y in range(part[3], part[7], origin[1]) {
                parts.entry(format!("{x}_{y}")).or_default().push(part);
            }
        }
    }
    if fitting {
        write(proposal, &serde_json::to_vec(&parts)?)?;
    }
    write(
        report_path,
        &serde_json::to_vec(&json!({"built":map.index["built"],"rows":rows}))?,
    )
}

#[test]
fn grade_keeps_a_climb_and_removes_a_spike() -> Result<()> {
    let points = (0..=50)
        .map(|i| {
            let s = i as f64;
            Sample {
                p: [s, 0.],
                dir: [1., 0.],
                s,
                h: [Some(180. + 0.04 * s + if i == 25 { 1. } else { 0. }); 5],
            }
        })
        .collect::<Vec<_>>();
    let parts = fit(&points, &[25], 3., 6., 6.);
    let parts: Vec<Grade> = parse(&json!(parts))?;
    let grade = Grades::new(&parts)?;
    let at = |i: usize| grade.sample(&parts, || points[i].h[2].unwrap(), points[i].p, 0, None, 0.);
    // The two-metre chord must pass the same wave limit as the pipeline.
    assert!((at(25) - (at(23) + at(27)) / 2.).abs() < 0.29);
    assert!((at(25) - 181.).abs() < 0.4, "fitted height {}", at(25));
    assert!((at(40) - at(10) - 1.2).abs() < 0.05);
    assert_eq!(at(0), 180.);
    Ok(())
}
