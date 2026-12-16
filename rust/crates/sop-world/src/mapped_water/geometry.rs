use super::*;
fn area(r: &[[f64; 2]]) -> f64 {
    r.iter()
        .enumerate()
        .map(|(i, a)| {
            let b = r[(i + 1) % r.len()];
            a[0] * b[1] - b[0] * a[1]
        })
        .sum::<f64>()
        * 0.5
}
pub(super) fn quiet(rs: &Polygon, b: [f64; 4]) -> bool {
    let Some(r) = rs.first() else {
        return false;
    };
    let complete = r.iter().all(|p| {
        p[0] > b[0] + 0.04 && p[1] > b[1] + 0.04 && p[0] < b[2] - 0.04 && p[1] < b[3] - 0.04
    });
    let a = area(r).abs() - rs.iter().skip(1).map(|r| area(r).abs()).sum::<f64>();
    complete && a > 0. && a <= 3000.
}
pub(super) fn polygons(p: &[Polygon]) -> Result<g::Geometry> {
    let p = crate::drape::Geometry::polygons(p)?;
    Ok(g::Geometry {
        positions: p.points.into_iter().map(|p| [p[0], 0., -p[1]]).collect(),
        indices: p.indices,
        extra: None,
    })
}
pub(super) fn strips(lines: &[Vec<[f64; 2]>], width: f64) -> Result<g::Geometry> {
    strip_lines(lines.iter().map(Vec::as_slice),width,false)
}
pub(super) fn strip_lines<'a>(lines:impl Iterator<Item=&'a [[f64;2]]>,width:f64,renormalize:bool)->Result<g::Geometry>{
    let mut g = g::Geometry::default();
    for line in lines.filter(|l| l.len() >= 2) {
        for (i, seg) in line.windows(2).enumerate() {
            let [a, b] = [seg[0], seg[1]];
            let len = (b[0] - a[0]).hypot(b[1] - a[1]);
            let len = if len == 0. { 1. } else { len };
            let [ux, uy] = [(b[0] - a[0]) / len, (b[1] - a[1]) / len];
            let [a, b] = [
                if i > 0 {
                    [a[0] - ux * width * 0.5, a[1] - uy * width * 0.5]
                } else {
                    a
                },
                if i + 1 < line.len() - 1 {
                    [b[0] + ux * width * 0.5, b[1] + uy * width * 0.5]
                } else {
                    b
                },
            ];
            // Source quad() measures the extended endpoints again. Retain
            // the existing shoreline's rounding for its accepted pictures.
            let [ux,uy]=if renormalize {
                let dx=b[0]-a[0];
                let dy=b[1]-a[1];
                let len=dx.hypot(dy);
                let len=if len==0. {1.}else{len};
                [dx/len,dy/len]
            }else{[ux,uy]};
            let [nx, ny] = [uy * width * 0.5, -ux * width * 0.5];
            let k = g.positions.len();
            g.positions.extend([
                [a[0] + nx, 0., -a[1] - ny],
                [a[0] - nx, 0., -a[1] + ny],
                [b[0] - nx, 0., -b[1] + ny],
                [b[0] + nx, 0., -b[1] - ny],
            ]);
            g.indices.extend([k, k + 1, k + 2, k, k + 2, k + 3]);
        }
    }
    Ok(g)
}
pub(super) fn skirts(water: &[Polygon], bounds: [f64; 4]) -> Result<g::Geometry> {
    let mut g = g::Geometry {
        extra: Some(Vec::new()),
        ..Default::default()
    };
    for rs in water {
        for (k, ring) in rs.iter().enumerate() {
            ensure!(ring.len() >= 2, "water shore ring");
            let d = if (k == 0) == (area(ring) > 0.) {
                6.
            } else {
                -6.
            };
            let mut closed = ring.clone();
            closed.extend([ring[0], ring[1]]);
            let off = sop_core::network::offset_line(&closed, -d);
            let inner = &closed[1..closed.len() - 1];
            let off = &off[1..off.len() - 1];
            let n = inner.len();
            let base = g.positions.len();
            for (p, q) in inner.iter().zip(off) {
                g.positions.extend([[p[0], 0., -p[1]], [q[0], 0., -q[1]]]);
                g.extra.as_mut().unwrap().extend([1., 0.]);
            }
            for i in 0..n {
                let a = inner[i];
                let b = inner[(i + 1) % n];
                let skip = [
                    (0, bounds[0]),
                    (0, bounds[2]),
                    (1, bounds[1]),
                    (1, bounds[3]),
                ]
                .iter()
                .any(|&(k, v)| (a[k] - v).abs() < 0.05 && (b[k] - v).abs() < 0.05);
                if skip {
                    continue;
                }
                let a = base + i * 2;
                let b = base + (i + 1) % n * 2;
                g.indices.extend([a, a + 1, b + 1, a, b + 1, b]);
            }
        }
    }
    Ok(g)
}

pub(super) fn outlines(water: &[Polygon], bounds: [f64; 4]) -> Vec<Vec<[f64; 2]>> {
    let mut out = Vec::new();
    for rings in water {
        for ring in rings {
            let mut run = Vec::new();
            for i in 0..ring.len() {
                let a = ring[i];
                let b = ring[(i + 1) % ring.len()];
                let cut = [
                    (0, bounds[0]),
                    (0, bounds[2]),
                    (1, bounds[1]),
                    (1, bounds[3]),
                ]
                .iter()
                .any(|&(k, v)| (a[k] - v).abs() < 0.05 && (b[k] - v).abs() < 0.05);
                if cut {
                    if run.len() > 1 {
                        out.push(std::mem::take(&mut run));
                    }
                    run.clear();
                    continue;
                }
                if run.is_empty() {
                    run.push(a);
                }
                run.push(b);
            }
            if run.len() > 1 {
                out.push(run);
            }
        }
    }
    out
}
