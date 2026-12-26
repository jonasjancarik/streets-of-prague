use super::*;
use sop_world::{
    HeightGrid, TerrainMetadata,
    terrain::{Sampler, Terrace},
    tin::Tin,
};

pub fn binary(dir: &Path, key: &str, suffix: &str) -> Result<(String, Vec<u8>)> {
    let path = format!("tiles/{key}.{suffix}.bin");
    let gz = format!("{path}.gz");
    let name = if dir.join(&gz).try_exists()? {
        gz
    } else {
        path
    };
    Ok((name.clone(), fs::read(dir.join(name))?))
}
pub struct Surface {
    pub bounds: Bounds,
    pub grid: HeightGrid,
    pub tin: Option<Tin>,
    pub terraces: Vec<Terrace>,
    sampler: Sampler,
    reference: f64,
}
impl Surface {
    pub fn load(
        dir: &Path,
        key: &str,
        index: &V,
        t: &V,
        reference: f64,
        use_tin: bool,
    ) -> Result<Self> {
        let bounds = parse(&t["box"])?;
        let meta: TerrainMetadata = parse(&index["terrain"])?;
        let grid = HeightGrid::decode(
            &sop_world::unpack(&binary(dir, key, "height")?.1)?,
            &meta,
            reference,
        )?;
        let mut terraces: Vec<Terrace> = parse(&json!(items(&t["terraces"])))?;
        let lines = parse::<Vec<_>>(&json!(items(&t["stepLines"])))?;
        let sampler = Sampler::new(&grid, &terraces, &lines, reference, meta.unit)?;
        let tin = if use_tin {
            Some(
                sop_world::tin::File::decode(
                    &sop_world::unpack(&binary(dir, key, "tin")?.1)?,
                    bounds,
                )?
                .build()?,
            )
        } else {
            None
        };
        if (!t["terraces"].is_null() || grid.labels.is_some())
            && !terraces.iter().any(|r| r.label == 1)
        {
            terraces.push(Terrace {
                label: 1,
                polys: parse(&json!(items(&t["areas"]["water"])))?,
                h: None,
            });
        }
        Ok(Self {
            bounds,
            grid,
            tin,
            terraces,
            sampler,
            reference,
        })
    }
    pub fn height(&self, p: Point, side: Option<u8>) -> f64 {
        self.tin
            .as_ref()
            .and_then(|tin| tin.sample(p[0], p[1], side, self.reference))
            .unwrap_or_else(|| {
                self.sampler.sample(
                    &self.grid,
                    &self.terraces,
                    [self.bounds[0], self.bounds[1]],
                    p[0],
                    p[1],
                    side,
                )
            })
    }
}
pub struct Regions {
    polys: Vec<(u8, Polygon)>,
    cells: HashMap<(i32, i32), Vec<usize>>,
}
impl Regions {
    pub fn new(polys: Vec<(u8, Polygon)>) -> Self {
        let mut cells = HashMap::<_, Vec<_>>::new();
        for (i, (_, p)) in polys.iter().enumerate() {
            let Some(r) = p.first() else { continue };
            let mut b = [i32::MAX, i32::MAX, i32::MIN, i32::MIN];
            for v in r {
                for k in 0..2 {
                    let n = (v[k] / 8.).floor() as i32;
                    b[k] = b[k].min(n);
                    b[k + 2] = b[k + 2].max(n);
                }
            }
            for x in b[0]..=b[2] {
                for y in b[1]..=b[3] {
                    cells.entry((x, y)).or_default().push(i);
                }
            }
        }
        Self { polys, cells }
    }
    pub fn at(&self, [x, y]: Point) -> u8 {
        self.cells
            .get(&((x / 8.).floor() as i32, (y / 8.).floor() as i32))
            .and_then(|ids| {
                ids.iter().find_map(|&i| {
                    let (label, p) = &self.polys[i];
                    in_polygon(p, x, y).then_some(*label)
                })
            })
            .unwrap_or(0)
    }
}
pub fn clip(a: Point, b: Point, bounds: Bounds) -> Option<[Point; 2]> {
    let (mut lo, mut hi) = (0f64, 1f64);
    for k in 0..2 {
        let d = b[k] - a[k];
        if d.abs() < 1e-12 {
            if a[k] < bounds[k] || a[k] > bounds[k + 2] {
                return None;
            }
            continue;
        }
        let u = (bounds[k] - a[k]) / d;
        let v = (bounds[k + 2] - a[k]) / d;
        lo = lo.max(u.min(v));
        hi = hi.min(u.max(v));
    }
    (hi > lo).then(|| [lo, hi].map(|s| [a[0] + (b[0] - a[0]) * s, a[1] + (b[1] - a[1]) * s]))
}
fn key(p: Point) -> [i64; 2] {
    p.map(|v| (v * 1000.).round() as i64)
}
// Split at crossings and corners within two centimetres, then suppress shared sides.
fn outlines(regions: &Regions, b: Bounds) -> Vec<Vec<Point>> {
    let mut segments = vec![];
    for (_, poly) in &regions.polys {
        for ring in poly {
            for (&a, &z) in ring.iter().zip(ring.iter().cycle().skip(1)) {
                if key(a) != key(z) {
                    segments.push((a, z));
                }
            }
        }
    }
    let mut nodes: Vec<_> = segments
        .iter()
        .map(|&(a, z)| vec![(0., a), (1., z)])
        .collect();
    for (i, &([x, y], [u, v])) in segments.iter().enumerate() {
        let (dx, dy) = (u - x, v - y);
        let len = dx.hypot(dy);
        for (j, &([a, c], [d, e])) in segments.iter().enumerate() {
            if i == j
                || a.min(d) > x.max(u) + 0.02
                || a.max(d) < x.min(u) - 0.02
                || c.min(e) > y.max(v) + 0.02
                || c.max(e) < y.min(v) - 0.02
            {
                continue;
            }
            let r = ((a - x) * dx + (c - y) * dy) / (len * len);
            if (1e-6..1. - 1e-6).contains(&r) && ((a - x) * dy - (c - y) * dx).abs() < 0.02 * len {
                nodes[i].push((r, [a, c]));
            }
            let (sx, sy) = (d - a, e - c);
            let det = dx * sy - dy * sx;
            if det.abs() < 1e-12 {
                continue;
            }
            let t = ((a - x) * sy - (c - y) * sx) / det;
            let q = ((a - x) * dy - (c - y) * dx) / det;
            if t.min(1. - t) * len > 0.001 && q.min(1. - q) * sx.hypot(sy) > 0.001 {
                nodes[i].push((t, [x + t * dx, y + t * dy]));
            }
        }
    }
    let mut seen = HashSet::new();
    let mut runs: Vec<Vec<Point>> = vec![];
    for mut line in nodes {
        line.sort_by(|a, b| a.0.total_cmp(&b.0));
        for pair in line.windows(2) {
            let Some([a, z]) = clip(pair[0].1, pair[1].1, b) else {
                continue;
            };
            let (k, l) = (key(a), key(z));
            if k == l
                || (0..4).any(|i| (a[i % 2] - b[i]).abs() < 1e-4 && (z[i % 2] - b[i]).abs() < 1e-4)
                || !seen.insert((k.min(l), k.max(l)))
            {
                continue;
            }
            if let Some(run) = runs.last_mut().filter(|r| key(*r.last().unwrap()) == k) {
                run.push(z);
            } else {
                runs.push(vec![a, z]);
            }
        }
    }
    runs
}
pub fn run(dir: &Path, out: &Path, keys: &str, compress: bool) -> Result<()> {
    let index: V = read(dir.join("index.json"))?;
    fs::create_dir_all(out)?;
    for k in keys.split(',') {
        ensure!(
            k.split_once('_')
                .is_some_and(|(x, y)| x.parse::<i32>().is_ok() && y.parse::<i32>().is_ok()),
            "invalid tile {k}"
        );
        let t: V = read(dir.join(format!("tiles/{k}.json")))?;
        let s = Surface::load(dir, k, &index, &t, 0., false)?;
        let mut sorted: Vec<_> = s.terraces.iter().collect();
        sorted.sort_by_key(|r| {
            if r.h.is_some() {
                0
            } else if r.label == 1 {
                1
            } else {
                2
            }
        });
        let sides = Regions::new(
            sorted
                .into_iter()
                .flat_map(|r| r.polys.iter().map(|p| (r.label, p.clone())))
                .collect(),
        );
        let mut paved = vec![];
        for mat in [
            "road",
            "sett",
            "pavement",
            "pavement_asphalt",
            "path",
            "dirt",
            "parking",
        ] {
            let v = &t[if mat == "parking" { "areas" } else { "roads" }][mat];
            for p in items(v) {
                paved.push((1, parse(p)?));
            }
        }
        let paved = Regions::new(paved);
        let b = s.bounds;
        let side = |x: f64, y: f64| {
            sides.at([
                x.clamp(b[0] + 0.001, b[2] - 0.001),
                y.clamp(b[1] + 0.001, b[3] - 0.001),
            ])
        };
        let h = |p, l| s.height(p, (!sides.polys.is_empty()).then_some(l));
        let [nx, ny] = [0, 1].map(|i| ((b[i + 2] - b[i]) * 2.).round() as usize + 1);
        ensure!(nx <= 4096 && ny <= 4096, "terrain dimensions");
        let n = nx * ny;
        let mut data = vec![0; n * 6];
        for j in 0..ny {
            for i in 0..nx {
                let x = if i + 1 == nx {
                    b[2]
                } else {
                    b[0] + i as f64 / 2.
                };
                let y = if j + 1 == ny {
                    b[3]
                } else {
                    b[1] + j as f64 / 2.
                };
                let l = side(x, y);
                let m = j * nx + i;
                let z = h([x, y], l);
                ensure!(z.is_finite(), "missing elevation {k} at {x},{y}");
                data[m * 4..m * 4 + 4].copy_from_slice(&(z as f32).to_le_bytes());
                data[4 * n + m] = l;
                data[5 * n + m] = paved.at([x, y]);
            }
        }
        let mut lines = vec![];
        let mut lengths = vec![];
        for run in outlines(&sides, b) {
            let begin = lines.len();
            for (i, pair) in run.windows(2).enumerate() {
                let [x, y] = pair[0];
                let (dx, dy) = (pair[1][0] - x, pair[1][1] - y);
                let len = dx.hypot(dy);
                let steps = (len * 4.).ceil() as usize;
                for a in 0..steps + usize::from(i + 2 == run.len()) {
                    let (x, y) = (
                        x + dx * a as f64 / steps as f64,
                        y + dy * a as f64 / steps as f64,
                    );
                    let shift = if a == 0 {
                        0.1f64.min(len / 2.)
                    } else if a == steps {
                        -0.1f64.min(len / 2.)
                    } else {
                        0.
                    };
                    let [l, r] = [0.05, -0.05].map(|d| {
                        side(
                            x + (dx * shift - dy * d) / len,
                            y + (dy * shift + dx * d) / len,
                        )
                    });
                    for v in [x, y, h([x, y], l), h([x, y], r), l as f64, r as f64] {
                        ensure!(v.is_finite(), "missing wall height");
                        lines.extend((v as f32).to_le_bytes());
                    }
                }
            }
            lengths.push((lines.len() - begin) / 24);
        }
        if compress {
            write(&out.join(format!("{k}.grid.bin.gz")), &gzip(&data)?)?;
        } else {
            write(&out.join(format!("{k}.grid.bin")), &data)?;
        }
        write(&out.join(format!("{k}.lines.bin")), &lines)?;
        write(
            &out.join(format!("{k}.json")),
            &serde_json::to_vec(
                &json!({"k":k,"i":t["i"],"j":t["j"],"box":b,"grid":0.5,"nx":nx,"ny":ny,"lengths":lengths}),
            )?,
        )?;
    }
    Ok(())
}

#[test]
fn tile_boundaries_and_wall_intersections() {
    let b = [0., 0., 10., 10.];
    assert_eq!(clip([-1., 2.], [11., 2.], b), Some([[0., 2.], [10., 2.]]));
    let polys = Regions::new(vec![
        (1, vec![vec![[1., 1.], [9., 1.], [9., 9.], [1., 9.]]]),
        (2, vec![vec![[5., 0.], [8., 0.], [8., 10.], [5., 10.]]]),
    ]);
    assert_eq!(polys.at([6., 3.]), 1);
    assert!(outlines(&polys, b).iter().flatten().any(|p| *p == [5., 1.]));
}
