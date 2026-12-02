//! Source skyView's plain lattice, polygon height field and sixteen horizon rays.
use super::*;
pub(super) fn prepare(
    world: &World,
    input: &Inputs,
    v: &[Vertex],
    a: &[[f32; 4]],
    work: &mut u64,
) -> Result<Vec<f32>> {
    let tile = &world.tiles[0];
    let b = tile.metadata.r#box;
    let n = ((b[2] - b[0]).max(b[3] - b[1])).ceil() as usize;
    ensure!((2..=1024).contains(&n), "shell sky actual tile domain");
    let w = n + 120;
    let ox = b[0] - 60.;
    let oy = b[1] - 60.;
    ensure!(
        w * w * 8 + n * n <= 2 * 1024 * 1024,
        "shell sky field preparation category"
    );
    let terrain = |x: f64, y: f64| tile.grid.sample(x - b[0], y - b[1]);
    let mut land = Vec::with_capacity(w * w);
    for j in 0..w {
        for i in 0..w {
            land.push(terrain(ox + i as f64 + 0.5, oy + j as f64 + 0.5) as f32);
        }
    }
    let mut field = land.clone();
    for s in &input.shapes {
        let Some(r) = s.rings.first().filter(|r| !r.is_empty()) else {
            continue;
        };
        let top = r
            .iter()
            .map(|p| terrain(p[0], p[1]))
            .fold(f64::INFINITY, f64::min)
            + s.h;
        let lo = r.iter().map(|p| p[1]).fold(f64::INFINITY, f64::min);
        let hi = r.iter().map(|p| p[1]).fold(f64::NEG_INFINITY, f64::max);
        let j0 = ((lo - oy).floor().max(0.) as usize).min(w);
        let j1 = ((hi - oy).floor().max(-1.) as isize).min(w as isize - 1);
        if j1 < j0 as isize {
            continue;
        }
        for j in j0..=j1 as usize {
            let y = oy + j as f64 + 0.5;
            let mut xs = Vec::new();
            for r in &s.rings {
                if r.is_empty() {
                    continue;
                }
                charge(work, r.len() as u64)?;
                let mut k = r.len() - 1;
                for i in 0..r.len() {
                    let p = r[i];
                    let q = r[k];
                    if (p[1] > y) != (q[1] > y) {
                        xs.push(p[0] + (y - p[1]) / (q[1] - p[1]) * (q[0] - p[0]));
                    }
                    k = i;
                }
            }
            xs.sort_by(f64::total_cmp);
            for pair in xs.as_chunks::<2>().0 {
                let i0 = ((pair[0] - ox - 0.5).ceil().max(0.) as usize).min(w);
                let i1 = ((pair[1] - ox - 0.5).floor().max(-1.) as isize).min(w as isize - 1);
                for i in i0..w {
                    if i as isize > i1 {
                        break;
                    }
                    field[j * w + i] = field[j * w + i].max(top as f32);
                    charge(work, 1)?;
                }
            }
        }
    }
    let reach = [
        1.5, 3., 4.5, 6., 8., 10., 13., 16., 20., 25., 30., 37., 45., 52., 60.,
    ];
    let mut rays = [[0isize; 15]; 16];
    for (k, ray) in rays.iter_mut().enumerate() {
        let t = (k as f64 + 0.5) * std::f64::consts::TAU / 16.;
        for (s, d) in reach.iter().enumerate() {
            ray[s] = (0.5 + t.sin() * d).floor() as isize * w as isize
                + (0.5 + t.cos() * d).floor() as isize;
        }
    }
    charge(work, (n * n * 16 * 15) as u64)?;
    let mut texels = vec![0u8; n * n];
    for j in 0..n {
        for i in 0..n {
            let c = (j + 60) * w + i + 60;
            if field[c] > land[c] + 0.5 {
                texels[j * n + i] = 255;
                continue;
            }
            let z0 = f64::from(land[c]) + 0.3;
            let mut sum = 0.;
            for ray in &rays {
                let mut t = 0f64;
                for (s, &offset) in ray.iter().enumerate() {
                    t = t.max((f64::from(field[(c as isize + offset) as usize]) - z0) / reach[s]);
                }
                sum += 1. / (1. + t * t);
            }
            texels[j * n + i] = (255. * sum / 16. + 0.5).floor() as u8;
        }
    }
    let at = |x: f64, y: f64| {
        let u = (x - b[0] - 0.5).clamp(0., n as f64 - 1.001);
        let v = (y - b[1] - 0.5).clamp(0., n as f64 - 1.001);
        let i = u.floor() as usize;
        let j = v.floor() as usize;
        let fu = u - i as f64;
        let fv = v - j as f64;
        let read = |i, j| f64::from(texels[j * n + i]);
        ((read(i, j) * (1. - fu) + read(i + 1, j) * fu) * (1. - fv)
            + (read(i, j + 1) * (1. - fu) + read(i + 1, j + 1) * fu) * fv)
            / 255.
    };
    Ok(v.iter()
        .zip(a)
        .map(|(p, a)| {
            if p.normal[1] > 0.5 {
                return 1.;
            }
            let x = f64::from(p.position[0]);
            let y = -f64::from(p.position[2]);
            let h = if a[2] > 0. {
                f64::from(a[1])
            } else {
                (f64::from(p.position[1]) - terrain(x, y)).max(0.)
            };
            let g = at(
                x + f64::from(p.normal[0]) * 1.2,
                y - f64::from(p.normal[2]) * 1.2,
            );
            let t = (h / 18.).min(1.);
            (g + (1. - g) * t * t * (3. - 2. * t)) as f32
        })
        .collect())
}
