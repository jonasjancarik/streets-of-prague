use super::*;
pub(super) type Placed = (Vec<Vertex>, Vec<[f32; 4]>, Vec<u32>, Vec<u32>,Vec<crate::building_close::GroupSpec>,Vec<StoneChunk>,super::roof_clutter::Stats,Vec<super::yards::Front>);
type Split = (Vec<Vertex>, Vec<[f32; 4]>, Vec<u32>);
use std::{
    collections::{HashMap, HashSet},
    sync::OnceLock,
};
#[derive(serde::Deserialize)]
struct Style {
    bay: [f64; 5],
    ground: [f64; 5],
    storey: [f64; 5],
    cornice: [f64; 5],
    codes: Vec<(usize, Vec<(usize, f64)>)>,
    palettes: Vec<Vec<[f64; 3]>>,
}
fn style() -> &'static Style {
    static S: OnceLock<Style> = OnceLock::new();
    S.get_or_init(|| {
        serde_json::from_slice(include_bytes!(
            "../../../../assets/building-shell-style-v1.json"
        ))
        .expect("generated source style data")
    })
}
/// Whether a wall's material byte says it belongs to a prefabricated panel block.
pub(super) fn panel(code: u8) -> bool {
    style().codes.get(usize::from(code >> 4)).is_some_and(|c| code >> 4 > 0 && c.0 == 3)
}
fn rnd(x: f64) -> f64 {
    (x + 0.5).floor()
}
pub(super) fn hash(x: f64, y: f64) -> f64 {
    let s = (x * 127.1 + y * 311.7).sin() * 43758.5453;
    s - s.floor()
}
fn point(v: Vertex, k: f64) -> [i64; 3] {
    v.position.map(|p| rnd(f64::from(p) * k) as i64)
}
fn up(parent: &mut [usize], mut i: usize) -> usize {
    let mut root = i;
    while parent[root] != root {
        root = parent[root];
    }
    while parent[i] != i {
        let next = parent[i];
        parent[i] = root;
        i = next;
    }
    root
}
fn owner(
    vertices: &[Vertex],
    attrs: &[[f32; 4]],
    base: &[[u8; 3]],
    keep: impl Fn(usize) -> bool,
) -> Vec<usize> {
    let n = base.len();
    let mut p = vec![usize::MAX; n];
    let mut seen = HashMap::new();
    for t in 0..n {
        if attrs[t * 3][2] <= 0. || keep(t) {
            continue;
        }
        p[t] = t;
        for &v in &vertices[t * 3..t * 3 + 3] {
            let key = (point(v, 100.), base[t]);
            if let Some(&o) = seen.get(&key) {
                let a = up(&mut p, t);
                let b = up(&mut p, o);
                p[a] = b;
            } else {
                seen.insert(key, t);
            }
        }
    }
    for t in 0..n {
        if p[t] != usize::MAX {
            p[t] = up(&mut p, t);
        }
    }
    p
}
use super::roof_clutter::RoofWall;
pub(super) struct Wall {
    pub(super) tris: Vec<usize>,
    pub(super) nx: f64,
    pub(super) nz: f64,
    pub(super) a: [f64; 2],
    pub(super) b: [f64; 2],
    pub(super) length: f64,
    pub(super) from:f64,
    pub(super) to: f64,
    /// The height that this wall's façade measures from, and of the pavement along it.
    pub(super) base: f64,
    foot: Vec<f64>,
    top: f64,
    pub(super) top_y: f64,
    /// How many storeys have windows in each bay: 0 where the wall is too low for any.
    pub(super) rows: Vec<i32>,
    pub(super) bay: f64,
}
pub(super) fn inside(p: [f64; 2], rings: &Polygon) -> bool {
    let mut at = false;
    for r in rings {
        if r.is_empty() {
            continue;
        }
        let mut j = r.len() - 1;
        for i in 0..r.len() {
            let a = r[i];
            let b = r[j];
            if (a[1] > p[1]) != (b[1] > p[1])
                && p[0] < (b[0] - a[0]) * (p[1] - a[1]) / (b[1] - a[1]) + a[0]
            {
                at = !at;
            }
            j = i;
        }
    }
    at
}
fn hits(input: &Inputs, p: [f64; 2], work: &mut u64) -> Result<Vec<usize>> {
    let mut out = Vec::new();
    for (i, s) in input.shapes.iter().enumerate() {
        charge(work, 1)?;
        if s.part
            || p[0] < s.bounds[0]
            || p[1] < s.bounds[1]
            || p[0] > s.bounds[2]
            || p[1] > s.bounds[3]
        {
            continue;
        }
        charge(work, s.rings.iter().map(Vec::len).sum::<usize>() as u64)?;
        if inside(p, &s.rings) {
            out.push(i);
        }
    }
    Ok(out)
}
fn parties(walls: &[Wall], input: &Inputs, work: &mut u64,footprints:bool) -> Result<HashSet<usize>> {
    let turns = rnd(std::f64::consts::PI / 0.03) as i64;
    let mut buckets = HashMap::<(i64, i64), Vec<usize>>::new();
    let key = |w: &Wall| {
        let mut a = w.nz.atan2(w.nx);
        let mut d = w.nx * w.a[0] + w.nz * w.a[1];
        if a < 0. {
            a += std::f64::consts::PI;
            d = -d;
        }
        (rnd(a / 0.03) as i64 % turns, rnd(d / 0.4) as i64)
    };
    for (i, w) in walls.iter().enumerate() {
        buckets.entry(key(w)).or_default().push(i);
    }
    let mut party = HashSet::new();
    for (i, w) in walls.iter().enumerate() {
        let (k, l) = key(w);
        let tx = (w.b[0] - w.a[0]) / w.length;
        let tz = (w.b[1] - w.a[1]) / w.length;
        for di in -1..=1 {
            for dj in -1..=1 {
                for &j in buckets
                    .get(&((k + di + turns) % turns, l + dj))
                    .into_iter()
                    .flatten()
                {
                    charge(work, 1)?;
                    let o = &walls[j];
                    if i == j || w.nx * o.nx + w.nz * o.nz > -0.995 {
                        continue;
                    }
                    if (w.nx * (o.a[0] - w.a[0]) + w.nz * (o.a[1] - w.a[1])).abs() > 0.35 {
                        continue;
                    }
                    let s1 = (o.a[0] - w.a[0]) * tx + (o.a[1] - w.a[1]) * tz;
                    let s2 = (o.b[0] - w.a[0]) * tx + (o.b[1] - w.a[1]) * tz;
                    if w.length.min(s1.max(s2)) - 0f64.max(s1.min(s2)) > 0.5 * w.length {
                        party.insert(i);
                    }
                }
            }
        }
        if !footprints || party.contains(&i) || w.length < 2. {
            continue;
        }
        let steps = (rnd(w.length / 2.) as usize).max(3);
        let mut covered = 0;
        for s in 0..steps {
            let f = (s as f64 + 0.5) / steps as f64;
            let x = w.a[0] + (w.b[0] - w.a[0]) * f;
            let z = w.a[1] + (w.b[1] - w.a[1]) * f;
            let own = hits(input, [x - w.nx * 1.5, -(z - w.nz * 1.5)], work)?;
            if hits(input, [x + w.nx * 1.5, -(z + w.nz * 1.5)], work)?
                .iter()
                .any(|j| !own.contains(j) && input.shapes[*j].h >= 4f64.max(w.top * 0.4))
            {
                covered += 1;
            }
        }
        if covered as f64 >= 0.5 * steps as f64 {
            party.insert(i);
        }
    }
    Ok(party)
}
/// The bare rectangle in the middle of a party wall, between the neighbour's roof and the
/// wall's own eaves.
/// Styles from here on have no windows but can be seen, so they get the plaster and dirt of a
/// bare wall. Between 5 and this a wall is hidden by the house next door.
pub(super) const BARE: f32 = 10.;
/// Whether a wall between two houses stands clear of the one next door somewhere.
fn shows(world: &World, input: &Inputs, w: &Wall, work: &mut u64) -> Result<bool> {
    for f in [0.1, 0.3, 0.5, 0.7, 0.9] {
        let (x, z) = (w.a[0] + (w.b[0] - w.a[0]) * f, w.a[1] + (w.b[1] - w.a[1]) * f);
        let own = hits(input, [x - w.nx * 1.5, -(z - w.nz * 1.5)], work)?;
        let out = [x + w.nx, -(z + w.nz)];
        let next = hits(input, out, work)?.into_iter().filter(|j| !own.contains(j)).map(|j| input.shapes[j].h).fold(f64::NEG_INFINITY, f64::max);
        if next == f64::NEG_INFINITY || w.top_y > ground(world, out[0], out[1])? + next + 0.4 {
            return Ok(true);
        }
    }
    Ok(false)
}
fn gable(world: &World, input: &Inputs, v: &[Vertex], w: &Wall, work: &mut u64) -> Option<Gable> {
    let width = (w.length - 1.6).min(11.);
    if width < 4.5 || w.top < 9. {
        return None;
    }
    let (tx, tz) = ((w.b[0] - w.a[0]) / w.length, (w.b[1] - w.a[1]) / w.length);
    let (mut low, mut high) = (f64::NEG_INFINITY, f64::INFINITY);
    for k in 0..7 {
        let s = w.length / 2. + width * (f64::from(k) / 6. - 0.5);
        let (x, z) = (w.a[0] + tx * s, w.a[1] + tz * s);
        // How far the wall itself reaches along this upright.
        let mut reach = [f64::INFINITY, f64::NEG_INFINITY];
        for &t in &w.tris {
            let p: [[f64; 2]; 3] = std::array::from_fn(|i| {
                let [x, y, z] = v[t * 3 + i].position.map(f64::from);
                [(x - w.a[0]) * tx + (z - w.a[1]) * tz - s, y]
            });
            for (a, b) in [(p[0], p[1]), (p[1], p[2]), (p[2], p[0])] {
                if (a[0] > 0.) != (b[0] > 0.) {
                    let y = a[1] + (b[1] - a[1]) * a[0] / (a[0] - b[0]);
                    reach = [reach[0].min(y), reach[1].max(y)];
                }
            }
        }
        let own = hits(input, [x - w.nx * 1.5, -(z - w.nz * 1.5)], work).ok()?;
        for d in [1., 4.] {
            let (u, r) = (x + w.nx * d, z + w.nz * d);
            for j in hits(input, [u, -r], work).ok()?.into_iter().filter(|j| !own.contains(j)) {
                low = low.max(ground(world, u, -r).ok()? + input.shapes[j].h);
            }
        }
        low = low.max(reach[0]);
        high = high.min(reach[1]);
    }
    let (low, high) = (low + 0.9, high - 0.5);
    (high - low > 3.1).then(|| Gable {
        at: [(w.a[0] + w.b[0]) / 2., -(w.a[1] + w.b[1]) / 2.],
        normal: [w.nx, -w.nz],
        width,
        low,
        high,
    })
}
pub(super) fn ground(world: &World, x: f64, y: f64) -> Result<f64> {
    let h = world.mapped_fence_height(x, y);
    ensure!(h.is_finite(), "shell actual Source terrain sampler");
    Ok(h)
}
fn coords(
    world: &World,
    input: &Inputs,
    v: &[Vertex],
    stats: &mut Stats,footprints:bool,
) -> Result<(Vec<[f32; 4]>, Vec<Wall>)> {
    let n = v.len() / 3;
    let mut parent = vec![usize::MAX; n];
    let mut normals = vec![[0.; 2]; n];
    let mut edges = HashMap::new();
    for t in 0..n {
        charge(&mut stats.work, 1)?;
        let p = v[t * 3].position.map(f64::from);
        let q = v[t * 3 + 1].position.map(f64::from);
        let r = v[t * 3 + 2].position.map(f64::from);
        let a = [q[0] - p[0], q[1] - p[1], q[2] - p[2]];
        let b = [r[0] - p[0], r[1] - p[1], r[2] - p[2]];
        let nx = a[1] * b[2] - a[2] * b[1];
        let ny = a[2] * b[0] - a[0] * b[2];
        let nz = a[0] * b[1] - a[1] * b[0];
        let h = nx.hypot(nz);
        if h == 0. || ny.abs() > 0.15 * nx.hypot(ny).hypot(nz) {
            continue;
        }
        normals[t] = [nx / h, nz / h];
        parent[t] = t;
        let keys = [
            point(v[t * 3], 1000.),
            point(v[t * 3 + 1], 1000.),
            point(v[t * 3 + 2], 1000.),
        ];
        for (a, b) in [(0, 1), (1, 2), (2, 0)] {
            let e = if keys[a] < keys[b] {
                (keys[a], keys[b])
            } else {
                (keys[b], keys[a])
            };
            if let Some(&o) = edges.get(&e) {
                let other: [f64; 2] = normals[o];
                if (normals[t][0] * other[0] + normals[t][1] * other[1]).abs() > 0.999 {
                    let x = up(&mut parent, t);
                    let y = up(&mut parent, o);
                    parent[x] = y;
                }
            } else {
                edges.insert(e, t);
            }
        }
    }
    let projection = world.index.projection()?;
    let centers = [
        projection.to_local(14.4213, 50.0875)?,
        projection.to_local(14.4034, 50.0880)?,
        projection.to_local(14.3975, 50.0890)?,
    ];
    let mut group = HashMap::<usize, usize>::new();
    let mut lists = Vec::<Vec<usize>>::new();
    for t in 0..n {
        if parent[t] != usize::MAX {
            let root = up(&mut parent, t);
            let i = *group.entry(root).or_insert_with(|| {
                lists.push(Vec::new());
                lists.len() - 1
            });
            lists[i].push(t);
        }
    }
    let mut attrs = vec![[0.; 4]; v.len()];
    let mut walls = Vec::new();
    for tris in lists {
        let first = up(&mut parent, tris[0]);
        let [nx, nz] = normals[first];
        let [rx, rz] = [-nz, nx];
        let (mut lo, mut hi, mut a, mut b) = (f64::INFINITY, f64::NEG_INFINITY, 0, 0);
        for &t in &tris {
            for (i, vertex) in v.iter().enumerate().skip(t * 3).take(3) {
                let p = vertex.position.map(f64::from);
                let s = p[0] * rx + p[2] * rz;
                if s < lo {
                    lo = s;
                    a = i;
                }
                if s > hi {
                    hi = s;
                    b = i;
                }
            }
        }
        let pa = v[a].position.map(f64::from);
        let pb = v[b].position.map(f64::from);
        let length = (pb[0] - pa[0]).hypot(pb[2] - pa[2]);
        let length = if length == 0. { 1. } else { length };
        let tx = (pb[0] - pa[0]) / length;
        let tz = (pb[2] - pa[2]) / length;
        let (mut from, mut to, mut top, mut top_y, mut bottom) = (
            f64::INFINITY,
            f64::NEG_INFINITY,
            0f64,
            f64::NEG_INFINITY,
            f64::INFINITY,
        );
        // One level for the whole wall, or its windows would not line up.
        let mut g = f64::INFINITY;
        for &t in &tris {
            for vertex in &v[t * 3..t * 3 + 3] {
                let p = vertex.position;
                g = g.min(ground(world, f64::from(p[0]), -f64::from(p[2]))?);
            }
        }
        for &t in &tris {
            for i in t * 3..t * 3 + 3 {
                let p = v[i].position.map(f64::from);
                let s = (p[0] - pa[0]) * tx + (p[2] - pa[2]) * tz;
                attrs[i][0] = s as f32;
                attrs[i][1] = (p[1] - g) as f32;
                from = from.min(s);
                to = to.max(s);
                top = top.max(f64::from(attrs[i][1]));
                top_y = top_y.max(p[1]);
                bottom = bottom.min(f64::from(attrs[i][1]));
            }
        }
        let x = (pa[0] + pb[0]) / 2.;
        let y = -(pa[2] + pb[2]) / 2.;
        let pick = hash((x / 60.).floor(), (y / 60.).floor());
        let core = centers
            .iter()
            .zip([750., 550., 450.])
            .any(|(c, r)| (x - c[0]).hypot(y - c[1]) < r);
        let d = (x - centers[0][0]).hypot(y - centers[0][1]);
        let style = if top < 8.5 {
            4
        } else if core {
            if pick < 0.65 { 1 } else { 0 }
        } else if top > 20. && d > 3500. {
            3
        } else if d > 1800. && pick < 0.25 {
            2
        } else {
            0
        };
        let w = style as f64 + 0.999 * hash(pa[0], pa[2]);
        // Nor does the edge of a petrol station's roof get windows, or a wall's dirt.
        let [cx, cy] = [(pa[0] + pb[0]) / 2., -(pa[2] + pb[2]) / 2.];
        let canopy = bottom > 2.5 && top - bottom < 1.6 && world.tiles[0].metadata.canopies.iter().any(|c| c.edge([cx, cy]) < 0.6);
        let rooftop = canopy || bottom > 6. && top - bottom < 5. && to - from <= 3.5;
        for &t in &tris {
            for a in &mut attrs[t * 3..t * 3 + 3] {
                a[0] = (f64::from(a[0]) - from) as f32;
                a[2] = if rooftop {
                    0.
                } else {
                    (to - from).max(0.5) as f32
                };
                a[3] = w as f32;
            }
        }
        walls.push(Wall {
            tris,
            nx,
            nz,
            a: [pa[0], pa[2]],
            b: [pb[0], pb[2]],
            length,
            from,
            to,
            base: g,
            foot: Vec::new(),
            top,
            top_y,
            rows: Vec::new(),
            bay: 0.,
        });
    }
    let mut party = parties(&walls, input, &mut stats.work,footprints)?;
    if footprints {
        let free = super::neighbours::missing(world, input, v, &walls, &party, &mut stats.work)?;
        party.retain(|i| !free.contains(i));
    }
    for &i in &party {
        let by = if footprints && shows(world, input, &walls[i], &mut stats.work)? { BARE } else { 5. };
        for &t in &walls[i].tris {
            for a in &mut attrs[t * 3..t * 3 + 3] {
                a[3] += by;
            }
        }
    }
    stats.groups = walls.len();
    stats.party_groups = party.len();
    if footprints {
        let mut found: Vec<_> = party.iter().filter_map(|&i| gable(world, input, v, &walls[i], &mut stats.work)).collect();
        found.sort_by(|a, b| {
            let size = |g: &Gable| g.width * (g.high - g.low);
            size(b).total_cmp(&size(a)).then(a.at[0].total_cmp(&b.at[0])).then(a.at[1].total_cmp(&b.at[1]))
        });
        for (slot, g) in stats.gables.iter_mut().zip(found) {
            *slot = Some(g);
        }
    }
    Ok((attrs, walls))
}
fn pitched(v: &[Vertex], a: &[[f32; 4]], walls: &[Wall], owner: &[usize]) -> HashSet<usize> {
    let key = |a: usize, b: usize| {
        let a = point(v[a], 100.);
        let b = point(v[b], 100.);
        if a < b { (a, b) } else { (b, a) }
    };
    let mut eaves = HashMap::<_, Vec<usize>>::new();
    for (i, w) in walls.iter().enumerate() {
        if w.length < 9. || a[w.tris[0] * 3][3].floor() != 2. {
            continue;
        }
        for &t in &w.tris {
            for j in 0..3 {
                let ai = t * 3 + j;
                let bi = t * 3 + (j + 1) % 3;
                let p = v[ai].position.map(f64::from);
                let q = v[bi].position.map(f64::from);
                if p[1].min(q[1]) < w.top_y - 0.25
                    || (p[1] - q[1]).abs() > 0.25
                    || (p[0] - q[0]).hypot(p[2] - q[2]) < 2.5
                {
                    continue;
                }
                eaves.entry(key(ai, bi)).or_default().push(i);
            }
        }
    }
    let mut flats = HashSet::new();
    for (t, &o) in owner.iter().enumerate() {
        if o != usize::MAX {
            continue;
        }
        for j in 0..3 {
            let ai = t * 3 + j;
            let bi = t * 3 + (j + 1) % 3;
            let ci = t * 3 + (j + 2) % 3;
            let p = v[ai].position.map(f64::from);
            let q = v[bi].position.map(f64::from);
            let r = v[ci].position.map(f64::from);
            let rise = r[1] - p[1].max(q[1]);
            if rise < 0.45 || (p[1] - q[1]).abs() > 0.25 {
                continue;
            }
            for &i in eaves.get(&key(ai, bi)).into_iter().flatten() {
                let w = &walls[i];
                let run = -((r[0] - p[0]) * w.nx + (r[2] - p[2]) * w.nz);
                if run > 0.5 && rise > run * 0.25 && rise < run * 2.8 {
                    flats.insert(owner[w.tris[0]]);
                }
            }
        }
    }
    flats
}
fn bays(w: f64, length: f64) -> usize {
    let s = w.floor() as usize;
    if s >= 5 {
        return 0;
    }
    let pitch = if s == 2 && (w * 32768.).floor() as usize % 16 == 13 {
        3.8
    } else {
        style().bay[s]
    };
    (length / pitch + 0.5).floor() as usize
}
pub(super) fn top_at(a: &[[f32; 4]], wall: &Wall, x: f64) -> f64 {
    let mut top = f64::NEG_INFINITY;
    for &t in &wall.tris {
        for i in 0..3 {
            let p = a[t * 3 + i];
            let q = a[t * 3 + (i + 1) % 3];
            let ax = f64::from(p[0]);
            let bx = f64::from(q[0]);
            if (ax - x) * (bx - x) > 0. || ax == bx {
                continue;
            }
            top = top
                .max(f64::from(p[1]) + (f64::from(q[1]) - f64::from(p[1])) * (x - ax) / (bx - ax));
        }
    }
    top
}
fn range(a: &[[f32; 4]], t: usize, bay: f64, n: usize) -> (usize, usize) {
    let p = &a[t * 3..t * 3 + 3];
    let lo = p
        .iter()
        .map(|p| f64::from(p[0]))
        .fold(f64::INFINITY, f64::min);
    let hi = p
        .iter()
        .map(|p| f64::from(p[0]))
        .fold(f64::NEG_INFINITY, f64::max);
    let j = (((lo + 0.02) / bay).floor().max(0.) as usize).min(n - 1);
    (
        j,
        ((((hi - 0.02) / bay).floor().max(0.) as usize).min(n - 1)).max(j),
    )
}
fn rows(a: &mut [[f32; 4]], wall: &mut Wall, s: usize, fit: f64) {
    let length = f64::from(a[wall.tris[0] * 3][2]);
    let count = bays(f64::from(a[wall.tris[0] * 3][3]), length);
    if count == 0 || length >= 1024. {
        return;
    }
    let g = style().ground[s];
    let h = style().storey[s] * fit;
    wall.bay = length / count as f64;
    for j in 0..count {
        let mut top = f64::INFINITY;
        for k in [0.14, 0.32, 0.5, 0.68, 0.86] {
            top = top.min(top_at(a, wall, (j as f64 + k) * wall.bay));
        }
        wall.rows.push(if top < g * 0.86 {
            0
        } else {
            1 + ((top - g) / h + 0.14).floor().max(0.) as i32
        });
    }
    for &t in &wall.tris {
        let (j0, j1) = range(a, t, wall.bay, count);
        let same = (j0..=j1).all(|j| wall.rows[j] == wall.rows[j0]);
        for p in &mut a[t * 3..t * 3 + 3] {
            p[2] = (length
                + if same {
                    1024. * f64::from(wall.rows[j0].min(62) + 1)
                } else {
                    0.
                }) as f32;
        }
    }
}
/// The most a wall may end over its pavement and still be taken down to it.
const GAP: f64 = 2.2;
pub(super) fn lowest(w: &Wall, vertices: &[Vertex]) -> f64 {
    w.tris.iter().flat_map(|t| &vertices[t * 3..t * 3 + 3]).map(|v| f64::from(v.position[1])).fold(f64::INFINITY, f64::min)
}
/// The surveyed houses stand on one flat base, which on a slope can end in the air: such
/// walls go on down into the pavement.
fn ground_walls(house: &[usize], walls: &[Wall], vertices: &mut [Vertex], attrs: &mut [[f32; 4]], stats: &mut Stats) -> Result<()> {
    for &i in house {
        let w = &walls[i];
        let low = lowest(w, vertices);
        let foot = w.foot.iter().copied().fold(f64::INFINITY, f64::min);
        if !(0.03..GAP).contains(&(low - foot)) {
            continue;
        }
        charge(&mut stats.work, house.len() as u64)?;
        let along = [(w.b[0] - w.a[0]) / w.length, (w.b[1] - w.a[1]) / w.length];
        let below = house.iter().filter(|&&k| k != i).any(|&k| {
            let o = &walls[k];
            let from = |p: [f64; 2]| [p[0] - w.a[0], p[1] - w.a[1]];
            let at = |p: [f64; 2]| from(p)[0] * along[0] + from(p)[1] * along[1];
            let (p, q) = (at(o.a).min(at(o.b)), at(o.a).max(at(o.b)));
            o.nx * w.nx + o.nz * w.nz > 0.9 && (from(o.a)[0] * w.nx + from(o.a)[1] * w.nz).abs() < 0.6
                && q.min(w.length) - p.max(0.) > 0.3 && lowest(o, vertices) < low - 0.03
        });
        if below {
            continue;
        }
        let by = low - foot + 0.12;
        for v in w.tris.iter().flat_map(|t| t * 3..t * 3 + 3) {
            if f64::from(vertices[v].position[1]) < low + 0.02 {
                vertices[v].position[1] -= by as f32;
                attrs[v][1] -= by as f32;
            }
        }
    }
    Ok(())
}
struct Frontage {
    side: super::frontage::Side,
    corner: bool,
    eaves: Option<f64>,
}

// A gable can extend a storey above the main cornice. Sample the wall
// across its width, then let long façades outweigh short returns.
fn eaves_height(width: f64, mut height: impl FnMut(f64) -> f64) -> f64 {
    let mut samples = [0.1, 0.3, 0.5, 0.7, 0.9].map(|u| height(u * width));
    samples.sort_unstable_by(f64::total_cmp);
    samples[2]
}

fn common_eaves(fronts: &mut [(f64, f64, usize)]) -> f64 {
    fronts.sort_unstable_by(|a, b| a.0.total_cmp(&b.0));
    let mut left = fronts.iter().map(|f| f.1).sum::<f64>() * 0.5;
    for &(height, width, _) in fronts.iter() {
        left -= width;
        if left <= 0. { return height; }
    }
    unreachable!("nonempty group of positive wall widths")
}

/// Puts every house on one level (frontage.rs) and says which of its walls have shops.
#[allow(clippy::too_many_arguments)]
fn stand(world: &World, input: &Inputs, vertices: &mut [Vertex], attrs: &mut [[f32; 4]], walls: &mut [Wall], owners: &[usize], stats: &mut Stats) -> Result<HashMap<usize, Frontage>> {
    use super::frontage::{self, Side, Standing};
    let streets = frontage::Streets::new(world);
    let mut houses = std::collections::BTreeMap::<usize, Vec<usize>>::new();
    let mut standing = Vec::with_capacity(walls.len());
    for (i, w) in walls.iter_mut().enumerate() {
        let t = w.tris[0];
        let party = attrs[t * 3][3] >= 5.;
        houses.entry(if owners[t] == usize::MAX { t } else { owners[t] }).or_default().push(i);
        w.foot = frontage::foot(world, w, [w.from, w.to])?;
        charge(&mut stats.work, w.foot.len() as u64 * 8)?;
        let low = lowest(w, vertices);
        let side = if party || w.to - w.from < 1.5 { Side::Back } else { streets.side(w, input, &mut stats.work)? };
        standing.push(Standing { side, high: frontage::highest(&w.foot), grounded: !party && w.to - w.from > 1.5 && low < frontage::highest(&w.foot) + GAP });
    }
    for list in houses.values() {
        ground_walls(list, walls, vertices, attrs, stats)?;
    }
    let mut out = HashMap::new();
    for list in houses.values() {
        let group = list.iter().map(|&i| Standing { ..standing[i] }).collect::<Vec<_>>();
        // A corner shop looks out on both its streets.
        let best = group.iter().map(|s| s.side).max().unwrap_or(Side::Unknown);
        let corner = list.iter().zip(&group).any(|(&i, s)| {
            matches!(s.side, Side::Street(_))
                && list.iter().zip(&group).any(|(&k, o)| matches!(o.side, Side::Street(_)) && (walls[i].nx * walls[k].nx + walls[i].nz * walls[k].nz).abs() < 0.8)
        });
        // Separate terraces and different construction types retain their own grid.
        let mut fronts = std::collections::BTreeMap::<_, Vec<_>>::new();
        for ((&i, level), s) in list.iter().zip(frontage::levels(&group)).zip(&group) {
            let w = &mut walls[i];
            let by = level - w.base;
            for &t in &w.tris {
                for a in &mut attrs[t * 3..t * 3 + 3] {
                    a[1] = (f64::from(a[1]) - by) as f32;
                }
            }
            w.top -= by;
            w.base = level;
            let t = w.tris[0];
            out.insert(t, Frontage { side: if s.side == Side::Back { Side::Back } else { best }, corner, eaves: None });
            let width = w.to - w.from;
            let style_id = attrs[t * 3][3].floor() as usize;
            if s.grounded && style_id < 5 && width >= 2. && attrs[t * 3][2] > 0. {
                charge(&mut stats.work, 15 * w.tris.len() as u64)?;
                let eaves = eaves_height(width, |x| top_at(attrs, w, x));
                if eaves.is_finite() && eaves >= style().ground[style_id] + style().storey[style_id] {
                    fronts.entry((level.to_bits(), style_id)).or_default().push((eaves, width, t));
                }
            }
        }
        for fronts in fronts.values_mut() {
            let height = common_eaves(fronts);
            for &(_, _, t) in fronts.iter() {
                out.get_mut(&t).unwrap().eaves = Some(height);
            }
        }
    }
    Ok(out)
}
/// The variant of a wall that puts its front doors where the pavement comes nearest the
/// floor, and has a shop if its layout is one with shops. The rest are the storey height,
/// trim, look and layout packed with it.
fn entrance(wall: &Wall, style: f64, pick: f64, [fit, two, look, comp]: [f64; 4], bays: usize) -> f64 {
    if bays == 0 || wall.foot.len() < 2 {
        return pick;
    }
    let bay = (wall.to - wall.from) / bays as f64;
    let pavement = |x: f64| {
        let k = (x / (wall.to - wall.from)).clamp(0., 1.) * (wall.foot.len() - 1) as f64;
        let i = (k as usize).min(wall.foot.len() - 2);
        wall.foot[i] + (wall.foot[i + 1] - wall.foot[i]) * (k - i as f64)
    };
    let cost = |pick: f64| {
        let seed = (pick * 1024. + fit * 32. + two * 16. + look) % 997.;
        let run = bays.min(8);
        let door = (crate::building_close::pick(seed, 0., 1.) * run as f64).floor() as usize;
        (door..bays).step_by(run).map(|j| (wall.base - pavement((j as f64 + 0.5) * bay)).abs()).fold(0., f64::max)
    };
    let packed = |pick: f64| f64::from((style + (pick * 1024. + fit * 32. + two * 16. + look + (comp + 0.5) / 8.) / 32768.) as f32);
    let sells = |pick: f64| (0..bays.min(16)).any(|j| crate::building_close::shop(packed(pick), j, bays));
    let mut all = (0..32).map(|k| (pick + f64::from(k)) % 32.).map(|p| (p, cost(p))).collect::<Vec<_>>();
    if comp < 5. && all.iter().any(|p| sells(p.0)) {
        all.retain(|p| sells(p.0));
    }
    let least = all.iter().map(|p| p.1).fold(f64::INFINITY, f64::min);
    all.into_iter().find(|p| p.1 <= least + 0.06).map_or(pick, |p| p.0)
}
pub(super) fn place(
    world: &World,
    input: &Inputs,
    raw: &[u8],
    vertices: Vec<Vertex>,
    stats: &mut Stats,
    osm:Option<&crate::osm_buildings::Prepared>,
) -> Result<Placed> {
    place_with_cancel(world,input,raw,vertices,stats,osm,None,false,&||false)
}
#[allow(clippy::too_many_arguments)]
pub(super) fn place_with_cancel(
    world:&World,input:&Inputs,raw:&[u8],mut vertices:Vec<Vertex>,stats:&mut Stats,osm:Option<&crate::osm_buildings::Prepared>,field:Option<&crate::sky_view::Field>,support_only:bool,cancel:&dyn Fn()->bool,
)->Result<Placed>{
    let n = vertices.len() / 3;
    charge(&mut stats.work, n as u64 * 64)?;
    let osm_codes;let osm_base;
    let (codes,base)=if let Some(source)=osm {
        ensure!(source.belongs(world)&&source.body_vertices==vertices.len(),"OSM actual facade source");
        osm_codes=vec![0u8;n];osm_base=(0..n).map(|t|vertices[t*3].color.map(|c|(f64::from(c)*255.+0.5).floor()as u8)).collect::<Vec<_>>();
        (&osm_codes[..],&osm_base[..])
    }else{
    let color = (8 + n * 18 + 3) & !3;
    let material = color + n * 3;
    ensure!(
        raw.len() == material + n,
        "shell required Source material/style bytes"
    );
    let codes = &raw[material..];
    let base = (0..n)
        .map(|t| raw[color + t * 3..color + t * 3 + 3].try_into().unwrap())
        .collect::<Vec<[u8; 3]>>();
    osm_base=base;
    (codes,&osm_base[..])
    };
    let (mut attrs, mut walls) = coords(world, input, &vertices, stats,osm.is_none())?;
    for t in 0..n {
        let code = (codes[t] >> 4) as usize;
        if code > 0 && code < style().codes.len() && attrs[t * 3][2] > 0. {
            for a in &mut attrs[t * 3..t * 3 + 3] {
                let w = f64::from(a[3]);
                a[3] = (style().codes[code].0 as f64
                    + (w / 5.).floor() * 5.
                    + w.fract()) as f32;
            }
        }
    }
    let owners = owner(&vertices, &attrs, base, |_| false);
    let mut shops = stand(world, input, &mut vertices, &mut attrs, &mut walls, &owners, stats)?;
    let (plain, mut yards) = super::yards::prepare(world, input, &vertices, &attrs, &walls, &mut stats.work)?;
    for t in plain.iter().flat_map(|&i| &walls[i].tris) {
        for a in &mut attrs[t * 3..t * 3 + 3] {
            a[3] = a[3] % 5. + if osm.is_none() { BARE } else { 5. };
        }
    }
    let flats = pitched(&vertices, &attrs, &walls, &owners);
    let mut picks = HashMap::new();
    // Source look selection, storey fitting and row masks share building seeds.
    for wall in &mut walls {
        let t = wall.tris[0];
        let w = f64::from(attrs[t * 3][3]);
        let whole = w.floor();
        let s = whole as usize % 5;
        let Frontage { side, corner, eaves } = shops.remove(&t).expect("standing wall");
        let top = eaves.unwrap_or_else(|| wall
            .tris
            .iter()
            .flat_map(|t| attrs[t * 3..t * 3 + 3].iter())
            .map(|p| f64::from(p[1]))
            .fold(0., f64::max));
        let room = top - style().ground[s] - style().cornice[s];
        let count = rnd(room / style().storey[s]);
        let scale = if count >= 1. {
            room / count / style().storey[s]
        } else {
            1.
        };
        let fit = rnd((scale - 0.8) / 0.45 * 31.).clamp(0., 31.);
        let c = (codes[t] >> 4) as usize;
        let c = if c > 0 && c < style().codes.len() && style().codes[c].0 == s {
            c
        } else {
            s + 1
        };
        let b = if owners[t] != usize::MAX {
            owners[t]
        } else {
            t
        };
        let p = vertices[b * 3].position;
        let r = *picks
            .entry(b)
            .or_insert_with(|| hash(f64::from(p[2]) * 0.71, f64::from(p[0]) * 1.37));
        let mix = &style().codes[c].1;
        let total = mix.iter().map(|p| p.1).sum::<f64>();
        let mut sum = 0.;
        let mut look = mix.last().unwrap().0;
        for &(l, k) in mix {
            sum += k / total;
            if r < sum {
                look = l;
                break;
            }
        }
        if look == 2 && flats.contains(&b) {
            look = 13;
        }
        // Five of the eight layouts have shops on the ground floor, the rest only a door
        // and windows (building_close::module). The one with shops is chosen by the street.
        let trade = hash(r * 13., 5.3);
        // A main street has them in whole rows, a quiet one here and there, most at its corners.
        use super::frontage::Side;
        let (odds, whole_rows) = match side {
            Side::Back => (0., 0.),
            Side::Unknown => (0.3, 0.3),
            Side::Street(1) => (if corner { 0.42 } else { 0.18 }, 0.15),
            Side::Street(2) => (if corner { 0.6 } else { 0.4 }, 0.4),
            Side::Street(_) => (0.85, 0.75),
        };
        let trading = hash(r * 29.3, 7.7) < odds;
        let comp = if !trading {
            5. + (trade * 3.).floor()
        } else if hash(r * 53.9, 2.9) < whole_rows {
            (trade * 3.).floor()
        } else {
            3. + (trade * 2.).floor()
        };
        let two = if hash(r * 91.7, 3.1) < 0.45 { 1. } else { 0. };
        let mut pick = (w.fract() * 32.).floor();
        if s == 3 {
            pick = pick % 16.
                + if if wall.nz.abs() > wall.nx.abs() {
                    wall.nz > 0.
                } else {
                    wall.nx < 0.
                } {
                    16.
                } else {
                    0.
                };
        } else if whole < 5. {
            pick = entrance(wall, s as f64, pick, [fit, if [0, 1, 5, 6, 7, 9, 11].contains(&look) { two } else { 0. }, look as f64, comp], bays(s as f64 + if look == 13 { 13.5 / 32768. } else { 0. }, wall.to - wall.from));
        }
        let fraction = (pick * 1024.
            + fit * 32.
            + if [0, 1, 5, 6, 7, 9, 11].contains(&look) {
                two * 16.
            } else {
                0.
            }
            + look as f64
            + (comp + 0.5) / 8.)
            / 32768.;
        for &t in &wall.tris {
            for a in &mut attrs[t * 3..t * 3 + 3] {
                a[3] = (f64::from(a[3]).floor() + fraction) as f32;
            }
        }
        if whole < 5. {
            charge(
                &mut stats.work,
                (bays(f64::from(attrs[t * 3][3]), f64::from(attrs[t * 3][2]))
                    * 15
                    * wall.tris.len()) as u64,
            )?;
            rows(&mut attrs, wall, s, 0.8 + fit * 0.45 / 31.);
        }
    }
    let mut flat_hidden=world.landmarks.parents();flat_hidden.sort_unstable();flat_hidden.dedup();
    if osm.is_none(){
    // Source measured walls/chimneys retain their original linear photographic colour.
    let own = owner(&vertices, &attrs, base, |t| {
        [11, 15].contains(&(codes[t] & 15))
    });
    let mut at = HashMap::<usize, (f64, f64, usize)>::new();
    for t in 0..n {
        let o = own[t];
        if o == usize::MAX {
            continue;
        }
        let p = vertices[t * 3].position;
        let x = f64::from(p[0]);
        if at.get(&o).is_none_or(|a| x < a.0) {
            at.insert(o, (x, f64::from(p[2]), t));
        }
    }
    let mut paint = HashMap::new();
    for (o, (x, z, t)) in at {
        let s = attrs[t * 3][3].floor() as usize % 5;
        let list = &style().palettes[s];
        let h = hash(rnd(x * 10.) / 10., rnd(z * 10.) / 10.);
        paint.insert(
            o,
            list[(h * list.len() as f64).floor() as usize].map(|c| c * (0.96 + 0.08 * hash(z, x))),
        );
    }
    for t in 0..n {
        if own[t] == usize::MAX {
            continue;
        }
        let c = paint[&own[t]];
        let was = base[t].map(|n| {
            let c = f64::from(n) / 255.;
            if c <= 0.04045 {
                c / 12.92
            } else {
                ((c + 0.055) / 1.055).powf(2.4)
            }
        });
        for v in &mut vertices[t * 3..t * 3 + 3] {
            for i in 0..3 {
                v.color[i] = (f64::from(v.color[i]) * c[i] / was[i].max(0.001)) as f32;
            }
        }
    }
        for (t, code) in codes.iter().enumerate().take(n) {
            if ([11, 15].contains(&(code & 15)) || attrs[t * 3][3] >= BARE) && vertices[t * 3].normal[1].abs() < 0.3 {
                for v in &mut vertices[t * 3..t * 3 + 3] {
                    v.color = party_plaster(v.color);
                }
            }
        }
    }
    if osm.is_none() {
        super::yards::tar(input, &mut vertices, codes, &mut stats.work)?;
    }
    // Survey roof windows/chimneys and party walls never acquire facade modules.
    for t in 0..n {
        if [10, 11].contains(&(codes[t] & 15)) {
            for a in &mut attrs[t * 3..t * 3 + 3] {
                a[2] = 0.;
            }
        }
    }
    if let Some(source)=osm {
        for (range,finish) in &source.flat{for a in &mut attrs[range.clone()]{a[3]=*finish as f32;}}
        for range in &source.modeled{attrs[range.clone()].fill([0.;4]);}
    }
    let mut mapped = Vec::new();
    for wall in &walls {
        charge(&mut stats.work, input.rays.len() as u64)?;
        if mapped_wall(&vertices, wall, input) {
            stats.mapped_groups += 1;
            mapped.extend(wall.tris.iter().map(|t| *t as u32));
        }
    }
    mapped.sort_unstable();
    mapped.dedup();
    let specs=walls.iter().filter_map(|wall|{
        let a=attrs[wall.tris[0]*3];let width=a[2]%1024.;
        if !(2.0..=100.0).contains(&width)||a[3].floor()>=5.||!wall.tris.iter().all(|t|attrs[t*3][2]%1024.==width&&attrs[t*3][3]==a[3]){return None;}
        let mut parents=wall.tris.iter().map(|t|*t as u32).collect::<Vec<_>>();parents.sort_unstable();
        Some(crate::building_close::GroupSpec{id:parents[0],parents,normal:[wall.nx as f32,0.,wall.nz as f32],foot:wall.foot.iter().map(|h|(h-wall.base) as f32).collect()})
    }).collect();
    // Source hides custom-model IPR before reordering original/extras. Close
    // facade replacements do not hide roof-clutter input or its wall bays.
    let mut hidden=world.landmarks.parents();
    if let Some(p)=&world.passages.prepared{hidden.extend(p.edits.iter().map(|e|e.parent));}
    let canopies=&world.tiles[0].metadata.canopies;
    if !canopies.is_empty(){
        hidden.extend((0..n).filter(|t|{
            let p=[0,1,2].map(|v|vertices[t*3+v].position.map(f64::from));
            let at=[(p[0][0]+p[1][0]+p[2][0])/3.,-(p[0][2]+p[1][2]+p[2][2])/3.];
            canopies.iter().any(|c|c.holds(at))
        }).map(|t|t as u32));
    }
    hidden.sort_unstable();hidden.dedup();
    if !support_only{
        let found=super::extensions::prepare(world,input,&vertices,&attrs,&walls,&owners,&plain,&hidden,codes,&yards,&mut stats.work)?;
        yards.extend(found);
    }
    // Nothing stands on a petrol station's roof: no chimneys, no roof windows.
    let bare_roofs=if canopies.is_empty(){None}else{
        let mut all=flat_hidden.clone();all.extend(&hidden);all.sort_unstable();all.dedup();Some(all)
    };
    hidden.sort_unstable();hidden.dedup();
    let roof_walls=walls.iter().filter(|w|w.tris.iter().all(|t|hidden.binary_search(&(*t as u32)).is_err())).map(|w|{
        let t=[(w.b[0]-w.a[0])/w.length,(w.b[1]-w.a[1])/w.length];
        RoofWall{nx:w.nx,nz:w.nz,a:w.a,t,from:w.from,length:w.length,top:w.top_y,bays:if w.rows.is_empty(){bays(f64::from(attrs[w.tris[0]*3][3]),w.length)}else{w.rows.len()}}
    }).collect::<Vec<_>>();
    if osm.is_none(){
        // Of two windows or chimneys in one place only the first stays.
        hidden.extend(super::roof_clutter::spots::thin_out(&mut vertices,codes,&hidden));
        hidden.sort_unstable();hidden.dedup();
        // Source computes roof attributes before openPassages cuts them. The
        // optional clutter keeps its existing separate cut-parent exclusions.
        super::roof_surface::prepare(&mut vertices,&mut attrs,codes,&flat_hidden,&roof_walls,stats)?;
        // What slopes on a petrol station's roof is a rooflight's sheet metal, never tiles.
        for &t in bare_roofs.iter().flatten(){
            let at=t as usize*3;let p=vertices[at].position.map(f64::from);
            if (0.3..0.97).contains(&vertices[at].normal[1])&&canopies.iter().any(|c|c.holds([p[0],-p[2]])||c.edge([p[0],-p[2]])<0.3){
                for i in at..at+3{vertices[i].color=[0.34,0.35,0.36];attrs[i][3]=super::roof_coverings::METAL;}
            }
        }
    }
    let roof_room=stats.preparation_limit.checked_sub(stats.preparation_bound).context("roof clutter same shell remaining credit")?;
    // The roof height lookup and shell surfaces are independent of these
    // decoration chunks. Only a full visual preparation can publish them.
    ensure!(!cancel(), "cancelled shell roof preparation");
    let (roof, roof_stats) = if support_only || osm.is_some() {
        (Vec::new(), super::roof_clutter::Stats::default())
    } else {
        super::roof_clutter::prepare(
            world,
            &|x,y| world.mapped_fence_height(x,y),
            &mut |v,a,w| input.detail_sky(world,v,a,w,field),
            &vertices, codes, &roof_walls, &hidden,
            bare_roofs.as_deref().unwrap_or(&flat_hidden), roof_room, cancel,
        )?
    };
    stats.preparation_bound=stats.preparation_bound.checked_add(roof_stats.preparation_bytes).context("roof clutter full shell peak")?;
    let (v, a, p) = split(vertices, attrs, walls, stats)?;
    Ok((v, a, p, mapped,specs,roof,roof_stats,yards))
}
/// A bare wall between houses keeps the tone it has in the aerial photographs, but there it
/// often lies in deep shade, almost black or blue. Old cement plaster is never that dark.
fn party_plaster(c: [f32; 3]) -> [f32; 3] {
    let luma = |c: [f32; 3]| c[0] * 0.2126 + c[1] * 0.7152 + c[2] * 0.0722;
    let l = luma(c).clamp(0.002, 1.);
    let to = if l < 0.6 { 0.3 + l * 0.5 } else { l };
    let grey = 0.3 + 0.5 * (1. - (l / 0.25).min(1.));
    std::array::from_fn(|i| {
        let warm = [1.08, 1., 0.86][i] * to;
        let own = c[i] / l * to;
        own + (warm - own) * grey
    })
}
#[test]
fn vinohrady_gable_does_not_add_a_storey_to_one_bay() {
    let street = eaves_height(22., |_| 17.63);
    let side = eaves_height(23., |x| if (2.5..6.).contains(&x) { 19.10 } else { 17.63 });
    let mut fronts = [(19.44, 4.8, 0), (side, 23., 1), (street, 22., 2)];
    assert_eq!(common_eaves(&mut fronts), 17.63);
    assert_eq!(side, street);
    fronts.reverse();
    assert_eq!(common_eaves(&mut fronts), 17.63);
}

#[test]
fn party_walls_are_plaster_and_not_shade() {
    let luma = |c: [f32; 3]| c[0] * 0.2126 + c[1] * 0.7152 + c[2] * 0.0722;
    let dark = party_plaster([0.012, 0.016, 0.014]);
    assert!(luma(dark) > 0.23 && dark[0] > dark[2], "{dark:?}");
    // Light walls keep their tone, and the order of light and dark stays.
    assert!((luma(party_plaster([0.6, 0.55, 0.45])) - 0.56).abs() < 0.03);
    assert!(luma(party_plaster([0.3; 3])) > luma(party_plaster([0.1; 3])));
}
fn split(v: Vec<Vertex>, a: Vec<[f32; 4]>, walls: Vec<Wall>, stats: &mut Stats) -> Result<Split> {
    let mut pieces = HashMap::<usize, Vec<(Vec<[f64; 3]>, i32)>>::new();
    for wall in &walls {
        if wall.rows.is_empty() || wall.bay == 0. {
            continue;
        }
        for &t in &wall.tris {
            if a[t * 3][2] >= 1024. || a[t * 3][2] <= 0. {
                continue;
            }
            let xs = [a[t * 3][0], a[t * 3 + 1][0], a[t * 3 + 2][0]].map(f64::from);
            let (j0, j1) = range(&a, t, wall.bay, wall.rows.len());
            let mut rest = vec![[1., 0., 0.], [0., 1., 0.], [0., 0., 1.]];
            let mut out = Vec::new();
            let mut from = j0;
            for j in j0 + 1..=j1 + 1 {
                if j <= j1 && wall.rows[j] == wall.rows[from] {
                    continue;
                }
                let part = if j <= j1 {
                    clip(&rest, xs, j as f64 * wall.bay, true)
                } else {
                    rest.clone()
                };
                if part.len() >= 3 {
                    out.push((part, wall.rows[from].min(62) + 1));
                }
                if j <= j1 {
                    rest = clip(&rest, xs, j as f64 * wall.bay, false);
                }
                from = j;
            }
            if !out.is_empty() {
                pieces.insert(t, out);
            }
        }
    }
    let total = v.len() / 3
        + pieces
            .values()
            .map(|list| list.iter().map(|(poly, _)| poly.len() - 2).sum::<usize>() - 1)
            .sum::<usize>();
    ensure!(total <= 1_000_000, "shell existing facade vertex bound");
    // Original maps/edge ownership plus the exact planned split streams, nested
    // clipping weights and final unshared typed chunks coexist. Charge that phase
    // before allocation, within the same worker's remaining preparation envelope.
    let peak = stats.context_bytes + v.len() / 3 * 1046 + total * 3 * 148 + 2 * 1024 * 1024;
    stats.preparation_bound = stats.preparation_bound.max(peak);
    ensure!(
        stats.preparation_bound <= stats.preparation_limit,
        "shell split/output preparation budget"
    );
    let mut vertices = Vec::new();
    let mut attrs = Vec::new();
    let mut parents = Vec::new();
    vertices.try_reserve_exact(total * 3)?;
    attrs.try_reserve_exact(total * 3)?;
    parents.try_reserve_exact(total)?;
    for t in 0..v.len() / 3 {
        charge(&mut stats.work, 1)?;
        if let Some(list) = pieces.get(&t) {
            for (poly, code) in list {
                for i in 1..poly.len() - 1 {
                    for w in [poly[0], poly[i], poly[i + 1]] {
                        let lerp = |f: fn(Vertex) -> [f32; 3]| {
                            let p = [f(v[t * 3]), f(v[t * 3 + 1]), f(v[t * 3 + 2])];
                            std::array::from_fn(|j| {
                                (w[0] * f64::from(p[0][j])
                                    + w[1] * f64::from(p[1][j])
                                    + w[2] * f64::from(p[2][j]))
                                    as f32
                            })
                        };
                        vertices.push(Vertex {
                            position: lerp(|v| v.position),
                            normal: lerp(|v| v.normal),
                            color: lerp(|v| v.color),
                            uv: [0.; 2],
                        });
                        let mut f = std::array::from_fn(|j| {
                            (w[0] * f64::from(a[t * 3][j])
                                + w[1] * f64::from(a[t * 3 + 1][j])
                                + w[2] * f64::from(a[t * 3 + 2][j]))
                                as f32
                        });
                        f[2] = a[t * 3][2] % 1024. + 1024. * (*code as f32);
                        f[3] = a[t * 3][3];
                        attrs.push(f);
                    }
                    parents.push(t as u32);
                }
            }
        } else {
            vertices.extend_from_slice(&v[t * 3..t * 3 + 3]);
            attrs.extend_from_slice(&a[t * 3..t * 3 + 3]);
            parents.push(t as u32);
        }
        ensure!(
            vertices.len() <= 3_000_000,
            "shell existing facade vertex bound"
        );
    }
    Ok((vertices, attrs, parents))
}
pub(super) fn mapped_wall(v: &[Vertex], wall: &Wall, input: &Inputs) -> bool {
    let mut low = [f64::INFINITY; 2];
    let mut high = [f64::NEG_INFINITY; 2];
    for &t in &wall.tris {
        for p in &v[t * 3..t * 3 + 3] {
            for (i, j) in [(0, 0), (1, 2)] {
                low[i] = low[i].min(f64::from(p.position[j]));
                high[i] = high[i].max(f64::from(p.position[j]));
            }
        }
    }
    // Source RayGrid street-side, extent, depth and facing guards. Protect the
    // mapped ground frontage as a whole; this slice does not fabricate its trade.
    input.rays.iter().any(|r| {
        let x = r[0];
        let z = -r[1];
        if x < low[0] - 20. || x > high[0] + 20. || z < low[1] - 20. || z > high[1] + 20. {
            return false;
        }
        let dx = r[2] - x;
        let dz = -r[3] - z;
        let len = dx.hypot(dz);
        if len <= 0. {
            return false;
        }
        let dx = dx / len;
        let dz = dz / len;
        let facing = dx * wall.nx + dz * wall.nz;
        if facing > -0.65 {
            return false;
        }
        let reach = (((low[0] + high[0]) * 0.5 - x) * wall.nx
            + ((low[1] + high[1]) * 0.5 - z) * wall.nz)
            / facing;
        if reach < 2. || reach > len + 3. || len - reach > r[4] {
            return false;
        }
        let px = x + dx * reach;
        let pz = z + dz * reach;
        px >= low[0] - 0.15 && px <= high[0] + 0.15 && pz >= low[1] - 0.15 && pz <= high[1] + 0.15
    })
}
fn clip(poly: &[[f64; 3]], xs: [f64; 3], at: f64, below: bool) -> Vec<[f64; 3]> {
    let mut out = Vec::new();
    let x = |w: [f64; 3]| w[0] * xs[0] + w[1] * xs[1] + w[2] * xs[2] - at;
    for i in 0..poly.len() {
        let a = poly[i];
        let b = poly[(i + 1) % poly.len()];
        let xa = x(a);
        let xb = x(b);
        let inside = if below { xa <= 0. } else { xa >= 0. };
        let other = if below { xb <= 0. } else { xb >= 0. };
        if inside {
            out.push(a);
        }
        if inside != other {
            let k = xa / (xa - xb);
            out.push(std::array::from_fn(|j| a[j] + (b[j] - a[j]) * k));
        }
    }
    out
}
