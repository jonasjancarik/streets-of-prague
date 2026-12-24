//! Source IPR roof attributes, kept separate from canonical physical roof data.
use super::{Stats, charge, roof_coverings::{Face, Frame, covering}};
use crate::Vertex;
use anyhow::{Context, Result, ensure};
use std::collections::BTreeMap;
type P = [f64; 3];
fn sub(a: P, b: P) -> P {
    std::array::from_fn(|i| a[i] - b[i])
}
fn dot(a: P, b: P) -> f64 {
    a.into_iter().zip(b).map(|(a, b)| a * b).sum()
}
fn cross(a: P, b: P) -> P {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}
fn length(p: P) -> f64 {
    p[0].hypot(p[1]).hypot(p[2])
}
fn key(v: Vertex) -> [i64; 3] {
    v.position
        .map(|p| (f64::from(p) * 100. + 0.5).floor() as i64)
}
fn root(parent: &mut [usize], mut i: usize) -> usize {
    while parent[i] != i {
        parent[i] = parent[parent[i]];
        i = parent[i];
    }
    i
}
/// Same Source tileWorker.ipr ordering: material, crowns, mansards, edges,
/// paired raw roof windows. Scratch is charged before any stage allocation.
pub(super) fn prepare(
    v: &mut [Vertex],
    a: &mut [[f32; 4]],
    codes: &[u8],
    hidden: &[u32],
    walls: &[super::roof_clutter::RoofWall],
    stats: &mut Stats,
) -> Result<()> {
    let n = codes.len();
    ensure!(
        v.len() == n * 3 && a.len() == v.len(),
        "IPR roof exact raw span"
    );
    // At most 3n corner/edge nodes and 3n incidence rows, including map nodes,
    // Vec growth, all arrays and the old vertex/attribute owners.
    let scratch = n
        .checked_mul(1536)
        .context("roof attribute scratch overflow")?;
    let peak = stats
        .preparation_bound
        .checked_add(scratch)
        .context("roof attribute peak")?;
    stats.preparation_bound = stats.preparation_bound.max(peak);
    ensure!(
        peak <= stats.preparation_limit,
        "IPR roof attribute same worker phase"
    );
    let active = |t: usize| hidden.binary_search(&(t as u32)).is_err();
    let mut normals = Vec::with_capacity(n);
    for t in 0..n {
        charge(&mut stats.work, 16)?;
        let p = v[t * 3].position.map(f64::from);
        let q = v[t * 3 + 1].position.map(f64::from);
        let r = v[t * 3 + 2].position.map(f64::from);
        let c = cross(sub(q, p), sub(r, p));
        let l = length(c);
        normals.push(if l > 0. {
            c.map(|x| (x / l) as f32)
        } else {
            [0.; 3]
        });
        let m = codes[t] & 15;
        if active(t) && m > 0 && m <= 10 {
            for f in &mut a[t * 3..t * 3 + 3] {
                f[3] = f32::from(m);
            }
        }
    }
    let soft = eyebrows(v, a, codes, &normals, &active, &mut stats.work)?;
    // crownRoofs uses centimetre corner identity and insertion order.
    let mut top = BTreeMap::<[i64; 3], (f64, f64, f64)>::new();
    let mut level_ids = BTreeMap::new();
    let mut levels = Vec::<([i64; 3], Vec<usize>)>::new();
    for t in 0..n {
        if !active(t) || matches!(codes[t] & 15,10|11) {
            continue;
        }
        charge(&mut stats.work, 12)?;
        let up = v[t * 3].normal[1];
        let m = a[t * 3][3];
        if f64::from(up) >= (3f64.to_radians()).cos() {
            if !matches!(m, 0. | 5. | 6. | 7.) {
                continue;
            }
            for w in &v[t * 3..t * 3 + 3] {
                let k = key(*w);
                let next = levels.len();
                let i = *level_ids.entry(k).or_insert_with(|| {
                    levels.push((k, Vec::new()));
                    next
                });
                levels[i].1.push(t);
            }
        } else if up >= 0.5 && m != 10. {
            let p = v[t * 3].position.map(f64::from);
            let q = v[t * 3 + 1].position.map(f64::from);
            let r = v[t * 3 + 2].position.map(f64::from);
            let height = p[1].max(q[1]).max(r[1]);
            let area = length(cross(sub(q, p), sub(r, p))) / 2.;
            let normal = v[t * 3].normal.map(f64::from);
            let h = normal[0].hypot(normal[2]);
            let h = if h == 0. { 1. } else { h };
            for w in &v[t * 3..t * 3 + 3] {
                if f64::from(w.position[1]) < height - 0.02 {
                    continue;
                }
                let k = key(*w);
                if top.get(&k).is_none_or(|old| old.2 < area) {
                    top.insert(k, (normal[0] / h, normal[2] / h, area));
                }
            }
        }
    }
    let mut fall = vec![None; n];
    let mut order = Vec::new();
    let mut queue = Vec::new();
    for (k, list) in &levels {
        if let Some(&(x, z, _)) = top.get(k) {
            for &t in list {
                if fall[t].is_none() {
                    fall[t] = Some((x, z));
                    order.push(t);
                    queue.push(t);
                }
            }
        }
    }
    while let Some(t) = queue.pop() {
        let d = fall[t];
        for w in &v[t * 3..t * 3 + 3] {
            if let Some(&i) = level_ids.get(&key(*w)) {
                for &u in &levels[i].1 {
                    charge(&mut stats.work, 1)?;
                    if fall[u].is_none() {
                        fall[u] = d;
                        order.push(u);
                        queue.push(u);
                    }
                }
            }
        }
    }
    let lean = 1. / 1f64.hypot(0.03);
    for t in order {
        let (x, z) = fall[t].unwrap();
        for i in t * 3..t * 3 + 3 {
            a[i][3] = 3.;
            v[i].normal = [
                (x * 0.03 * lean) as f32,
                lean as f32,
                (z * 0.03 * lean) as f32,
            ];
        }
    }
    drop(top);
    drop(level_ids);
    drop(levels);
    drop(fall);
    drop(queue);
    mansards(v, a, &normals, &active, walls, &mut stats.work)?;
    // roofEdges original part excludes raw material10/11 extras.
    let mut ids = BTreeMap::new();
    let mut corners = Vec::with_capacity(n * 3);
    for w in v.iter() {
        let next = ids.len();
        corners.push(*ids.entry(key(*w)).or_insert(next));
    }
    let edge = |t: usize, e: usize| {
        let x = corners[t * 3 + (e + 1) % 3];
        let y = corners[t * 3 + (e + 2) % 3];
        (x.min(y), x.max(y))
    };
    let original = |t: usize| active(t) && !matches!(codes[t] & 15, 10 | 11);
    let mut edges = BTreeMap::<(usize, usize), Vec<(usize, usize)>>::new();
    for (t, nrm) in normals.iter().enumerate() {
        if !original(t) || *nrm == [0.; 3] {
            continue;
        }
        for e in 0..3 {
            charge(&mut stats.work, 1)?;
            edges.entry(edge(t, e)).or_default().push((t, e));
        }
    }
    let mut parent = (0..n).collect::<Vec<_>>();
    let mut lines = vec![[0f64; 2]; n];
    let mut panel = vec![false; n];
    let mut joined = Vec::new();
    for t in 0..n {
        let nrm = normals[t].map(f64::from);
        if !original(t) || nrm[1] < 0.5 {
            continue;
        }
        let flat = nrm[1] > 0.97;
        for e in 0..3 {
            let o = v[t * 3 + e].position.map(f64::from);
            let p = v[t * 3 + (e + 1) % 3].position.map(f64::from);
            let q = v[t * 3 + (e + 2) % 3].position.map(f64::from);
            let d = sub(q, p);
            let len = length(d);
            if len <= 0. {
                continue;
            }
            // Tiles sweep over an eyebrow: no ridge or valley on its creases, and no sheet
            // trim, which would cover its slivers whole.
            let (mut inside, mut roof, mut above, mut below) = (soft[t], 0, false, false);
            for &(u, f) in &edges[&edge(t, e)] {
                charge(&mut stats.work, 1)?;
                if u == t {
                    continue;
                }
                let un = normals[u].map(f64::from);
                let r = v[u * 3 + f].position.map(f64::from);
                if un[1] >= 0.15 {
                    if dot(nrm, un) > 0.995 {
                        inside = true;
                        if flat == (un[1] > 0.97) {
                            let ru = root(&mut parent, u);
                            let rt = root(&mut parent, t);
                            parent[ru] = rt;
                        }
                        break;
                    }
                    if flat && un[1] > 0.97 {
                        joined.push((t, u));
                    }
                    roof = if dot(nrm, sub(r, p)) < 0. { 1 } else { 2 };
                } else if r[1] > p[1].max(q[1]) + 0.3 {
                    above = true;
                } else {
                    below = true;
                    panel[t] |= super::placement::panel(codes[u]);
                }
            }
            if flat && !inside {
                let angle = 4. * (-d[2]).atan2(d[0]);
                lines[t][0] += len * angle.cos();
                lines[t][1] += len * angle.sin();
            }
            let kind = if inside {
                0
            } else if roof != 0 {
                roof
            } else if above {
                5
            } else {
                let level = d[1].abs() < 0.12 * len;
                let lower = o[1] > (p[1] + q[1]) / 2. + 0.02;
                if flat || (level && lower) {
                    3
                } else if level && !below {
                    1
                } else {
                    4
                }
            };
            let delta = sub(o, p);
            let along = dot(delta, d) / len;
            let far = (dot(delta, delta) - along * along).max(0.).sqrt();
            for j in 0..3 {
                a[t * 3 + j][e] = if kind == 0 {
                    99.
                } else {
                    (kind as f64 * 100. + if j == e { far.min(98.) } else { 0. }) as f32
                };
            }
        }
    }
    let mut sum = vec![[0f64; 2]; n];
    for (t, line) in lines.iter().enumerate().take(n) {
        let r = root(&mut parent, t);
        sum[r][0] += line[0];
        sum[r][1] += line[1];
    }
    for t in 0..n {
        if !original(t) || normals[t][1] <= 0.97 {
            continue;
        }
        let w = a[t * 3][3];
        if w != 0. && (!(5. ..=9.).contains(&w) || w != w.floor()) {
            continue;
        }
        let r = root(&mut parent, t);
        if sum[r] == [0.; 2] {
            continue;
        }
        let mut angle = sum[r][1].atan2(sum[r][0]) / 4.;
        if angle < 0. {
            angle += std::f64::consts::FRAC_PI_2;
        }
        let grain = (0.45 * angle / std::f64::consts::FRAC_PI_2).min(0.45 - 1e-4);
        for f in &mut a[t * 3..t * 3 + 3] {
            f[3] = w + grain as f32;
        }
    }
    places(v, a, &normals, &mut parent, &sum, &panel, &joined, |t| original(t) && normals[t][1] >= 0.15, &soft, &mut stats.work)?;
    // Paired IPR roof windows retain their original two-triangle order.
    let mut t = 0;
    while t + 1 < n {
        if active(t) && active(t + 1) && codes[t] & 15 == 10 && codes[t + 1] & 15 == 10 {
            let p = v[t * 3].position.map(f64::from);
            let u = sub(v[t * 3 + 1].position.map(f64::from), p);
            let z = sub(v[(t + 1) * 3 + 2].position.map(f64::from), p);
            let lu = dot(u, u);
            let lv = dot(z, z);
            let lu = if lu == 0. { 1. } else { lu };
            let lv = if lv == 0. { 1. } else { lv };
            for i in t * 3..t * 3 + 6 {
                let delta = sub(v[i].position.map(f64::from), p);
                a[i] = [
                    (dot(delta, u) / lu) as f32,
                    (dot(delta, z) / lv) as f32,
                    lu.sqrt() as f32,
                    10.,
                ];
            }
            t += 2;
        } else {
            t += 1;
        }
    }
    Ok(())
}
/// Gives every connected plane of a roof its covering, and its corners their places on it in
/// metres (in `uv`), so that sheets, strips and courses begin at an edge and run with it.
#[allow(clippy::too_many_arguments)]
fn places(
    v: &mut [Vertex],
    a: &mut [[f32; 4]],
    normals: &[[f32; 3]],
    parent: &mut [usize],
    walls: &[[f64; 2]],
    panel: &[bool],
    joined: &[(usize, usize)],
    roof: impl Fn(usize) -> bool,
    soft: &[bool],
    work: &mut u64,
) -> Result<()> {
    let n = normals.len();
    charge(work, n as u64 * 24)?;
    // Level planes that meet share a covering: one roof, only laid to slightly different falls.
    let mut whole = parent.to_vec();
    for &(t, u) in joined {
        let (t, u) = (root(&mut whole, t), root(&mut whole, u));
        whole[u] = t;
    }
    let mut faces = BTreeMap::<usize, Face>::new();
    let mut falls = BTreeMap::<usize, P>::new();
    for t in (0..n).filter(|&t| roof(t) && !soft[t]) {
        let [p, q, r] = [0, 1, 2].map(|k| v[t * 3 + k].position.map(f64::from));
        let area = length(cross(sub(q, p), sub(r, p))) / 2.;
        let normal = falls.entry(root(parent, t)).or_default();
        let face = faces.entry(root(&mut whole, t)).or_default();
        for k in 0..3 {
            normal[k] += f64::from(v[t * 3].normal[k]) * area;
        }
        face.at = [0, 1].map(|k| face.at[k] + (p[k * 2] + q[k * 2] + r[k * 2]) / 3. * area);
        face.area += area;
        face.panel |= panel[t];
    }
    for face in faces.values_mut() {
        face.at = face.at.map(|x| x / face.area.max(1e-9));
    }
    let mut frames = BTreeMap::new();
    for (r, normal) in falls {
        frames.insert(r, Frame::new(normal, walls[r][1].atan2(walls[r][0]) / 4.));
    }
    for t in (0..n).filter(|&t| roof(t) && !soft[t]) {
        let r = root(parent, t);
        let frame = frames.get_mut(&r).unwrap();
        for w in &v[t * 3..t * 3 + 3] {
            frame.include(w);
        }
    }
    for t in (0..n).filter(|&t| roof(t) && !soft[t]) {
        let r = root(parent, t);
        let frame = &frames[&r];
        let w = a[t * 3][3];
        let flat = normals[t][1] > 0.97 && !matches!(w, 1. | 2. | 10.);
        let (cover, colour) =
            if flat { covering(w.floor(), v[t * 3].color, &faces[&root(&mut whole, t)]) } else { (w, v[t * 3].color) };
        for i in t * 3..t * 3 + 3 {
            v[i].uv = frame.place(&v[i]);
            if flat {
                v[i].color = colour;
                a[i][3] = if cover == w.floor() { w } else { cover };
                if matches!(cover, 3. | 4.) && v[i].normal[1] > 0.9999 {
                    v[i].normal = frame.lean();
                }
            }
        }
    }
    Ok(())
}
/// Eyebrow dormers (volské oko) come as fans of a dozen slivers, the flattest of them
/// marked as flat roof. They take the covering of the roof they swell from, and normals
/// halfway to the whole fan's, so that they read as one curved thing. True for their
/// triangles.
fn eyebrows(
    v: &mut [Vertex],
    a: &mut [[f32; 4]],
    codes: &[u8],
    normals: &[[f32; 3]],
    active: &impl Fn(usize) -> bool,
    work: &mut u64,
) -> Result<Vec<bool>> {
    const SLIVER: f64 = 1.2;
    let n = codes.len();
    let mut soft = vec![false; n];
    let mut small = Vec::<(usize, f64)>::new();
    for t in 0..n {
        charge(work, 1)?;
        if !active(t) || !matches!(codes[t] & 15, 1..=7) || normals[t][1] <= 0.2 {
            continue;
        }
        let [p, q, r] = [0, 1, 2].map(|k| v[t * 3 + k].position.map(f64::from));
        let area = length(cross(sub(q, p), sub(r, p))) / 2.;
        if area > 0. && area < SLIVER {
            small.push((t, area));
        }
    }
    let mut parent = (0..small.len()).collect::<Vec<_>>();
    let mut sides = BTreeMap::<([i64; 3], [i64; 3]), Vec<usize>>::new();
    for (i, &(t, _)) in small.iter().enumerate() {
        for e in 0..3 {
            let (p, q) = (key(v[t * 3 + e]), key(v[t * 3 + (e + 1) % 3]));
            let side = sides.entry((p.min(q), p.max(q))).or_default();
            for &j in side.iter() {
                charge(work, 1)?;
                if dot(normals[t].map(f64::from), normals[small[j].0].map(f64::from)) > 0.55 {
                    let (x, y) = (root(&mut parent, i), root(&mut parent, j));
                    parent[x] = y;
                }
            }
            side.push(i);
        }
    }
    drop(sides);
    let mut fans = BTreeMap::<usize, Vec<usize>>::new();
    for i in 0..small.len() {
        let r = root(&mut parent, i);
        fans.entry(r).or_default().push(i);
    }
    for fan in fans.values() {
        charge(work, fan.len() as u64)?;
        let covered = |i: &&usize| matches!(codes[small[**i].0] & 15, 1..=4);
        let area = fan.iter().map(|&i| small[i].1).sum::<f64>();
        if fan.iter().filter(covered).count() < 6 || area > 14. {
            continue;
        }
        let Some(&lead) = fan
            .iter()
            .filter(covered)
            .max_by(|x, y| small[**x].1.total_cmp(&small[**y].1))
        else {
            continue;
        };
        let lead = small[lead].0;
        let (colour, cover) = (v[lead * 3].color, f32::from(codes[lead] & 15));
        let mut mean = [0f64; 3];
        for &i in fan {
            let (t, area) = small[i];
            for (m, x) in mean.iter_mut().zip(normals[t]) {
                *m += f64::from(x) * area;
            }
        }
        // A steep little turret goes all the way round, and keeps its edges.
        let l = length(mean);
        if l < 0.65 * area {
            continue;
        }
        for &i in fan {
            let t = small[i].0;
            soft[t] = true;
            let half: P = std::array::from_fn(|k| f64::from(normals[t][k]) * 0.55 + mean[k] / l * 0.45);
            let l = length(half);
            for k in t * 3..t * 3 + 3 {
                v[k].normal = half.map(|x| (x / l) as f32);
                v[k].color = colour;
                a[k][3] = cover;
            }
        }
    }
    Ok(soft)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn an_eyebrow_takes_its_roof_and_loses_its_creases() {
        // Eight slivers from one apex, two of them marked flat, beside a big slope.
        let at = |x: f64, y: f64, z: f64| Vertex { position: [x as f32, y as f32, z as f32], color: [0.5, 0.2, 0.1], ..bytemuck::Zeroable::zeroed() };
        let rim = |i: usize| {
            let x = -1. + 0.25 * i as f64;
            at(x, 10. - x * x * 0.6, 2.2)
        };
        let (mut v, mut codes) = (Vec::new(), Vec::new());
        for i in 0..8 {
            v.extend([at(0., 10.05, 0.), rim(i), rim(i + 1)]);
            codes.push(if i == 3 || i == 4 { 7 } else { 1 });
        }
        for w in &mut v[9..15] {
            w.color = [0.2; 3];
        }
        v.extend([at(-20., 10., 0.), at(-20., 5., 8.), at(-10., 5., 8.)]);
        codes.push(1);
        let normals: Vec<[f32; 3]> = v
            .chunks(3)
            .map(|t| {
                let [p, q, r] = [0, 1, 2].map(|k| t[k].position.map(f64::from));
                let c = cross(sub(q, p), sub(r, p));
                c.map(|x| (x / length(c)) as f32)
            })
            .collect();
        assert!(normals.iter().all(|n| n[1] > 0.2));
        let mut a = codes.iter().flat_map(|c| [[0., 0., 0., f32::from(*c)]; 3]).collect::<Vec<_>>();
        let mut work = 0;
        let soft = eyebrows(&mut v, &mut a, &codes, &normals, &|_| true, &mut work).unwrap();
        assert_eq!(soft, [vec![true; 8], vec![false]].concat());
        assert!(a.iter().all(|f| f[3] == 1.));
        assert!(v.iter().all(|w| w.color == [0.5, 0.2, 0.1]));
    }
}
fn mansards(
    v: &[Vertex],
    a: &mut [[f32; 4]],
    normals: &[[f32; 3]],
    active: &impl Fn(usize) -> bool,
    walls: &[super::roof_clutter::RoofWall],
    work: &mut u64,
) -> Result<()> {
    let mut faces = BTreeMap::<[i64; 4], Vec<usize>>::new();
    for (t, n) in normals.iter().enumerate() {
        if !active(t) || n[1] <= 0.15 || n[1] >= 0.5 {
            continue;
        }
        let n = n.map(f64::from);
        let d = dot(n, v[t * 3].position.map(f64::from));
        let k = [
            (n[0] * 40. + 0.5).floor() as i64,
            (n[1] * 40. + 0.5).floor() as i64,
            (n[2] * 40. + 0.5).floor() as i64,
            (d / 0.5 + 0.5).floor() as i64,
        ];
        faces.entry(k).or_default().push(t);
    }
    for tris in faces.values() {
        let n = normals[tris[0]].map(f64::from);
        let h = n[0].hypot(n[2]);
        let e = [-n[2] / h, 0., n[0] / h];
        let u = [-n[1] * e[2], n[0] * e[2] - n[2] * e[0], n[1] * e[0]];
        let (mut lo, mut hi, mut bottom, mut top) = (
            f64::INFINITY,
            f64::NEG_INFINITY,
            f64::INFINITY,
            f64::NEG_INFINITY,
        );
        for &t in tris {
            for w in &v[t * 3..t * 3 + 3] {
                let p = w.position.map(f64::from);
                let s = dot(p, e);
                let q = dot(p, u);
                lo = lo.min(s);
                hi = hi.max(s);
                bottom = bottom.min(q);
                top = top.max(q);
            }
        }
        if hi - lo < 4. || top - bottom < 2. {
            continue;
        }
        let (mut fx, mut fy, mut fz, mut count) = (0., f64::INFINITY, 0., 0usize);
        for &t in tris {
            for w in &v[t * 3..t * 3 + 3] {
                let p = w.position.map(f64::from);
                if dot(p, u) < bottom + 0.3 {
                    fx += p[0];
                    fz += p[2];
                    fy = fy.min(p[1]);
                    count += 1;
                }
            }
        }
        fx /= count as f64;
        fz /= count as f64;
        let mut chosen = None;
        let mut under = 0.5 * (hi - lo);
        for w in walls {
            charge(work, 1)?;
            if (w.nx * n[0] + w.nz * n[2]) / h < 0.97
                || (w.nx * (fx - w.a[0]) + w.nz * (fz - w.a[1])).abs() > 1.5
                || w.top < fy - 3.
                || w.top > fy + 1.5
            {
                continue;
            }
            let along = w.t[0] * e[0] + w.t[1] * e[2];
            let s0 = w.a[0] * e[0] + w.a[1] * e[2] + along * w.from;
            let s1 = s0 + along * w.length;
            let shared = hi.min(s0.max(s1)) - lo.max(s0.min(s1));
            if shared > under && w.bays >= 1 {
                chosen = Some(w);
                under = shared;
            }
        }
        for &t in tris {
            for i in t * 3..t * 3 + 3 {
                let p = v[i].position.map(f64::from);
                a[i][1] = (dot(p, u) - bottom) as f32;
                if let Some(w) = chosen {
                    let width = w.bays as f64 * 3.2;
                    a[i][0] = (((p[0] - w.a[0]) * w.t[0] + (p[2] - w.a[1]) * w.t[1] - w.from)
                        / w.length
                        * width) as f32;
                    a[i][2] = width as f32;
                } else {
                    a[i][0] = (dot(p, e) - lo) as f32;
                    a[i][2] = (hi - lo) as f32;
                }
            }
        }
    }
    Ok(())
}
