//! Source map/roofClutter.ts, cold decoration only; no roof/support/rigid authority.
mod ipr;
pub(super) struct RoofWall { pub nx:f64,pub nz:f64,pub a:[f64;2],pub t:[f64;2],pub from:f64,pub length:f64,pub top:f64,pub bays:usize }
use crate::{Vertex,  building_stone::FacadeVertex, facade_route::StoneChunk};
use anyhow::{Context, Result, ensure};
use std::{collections::HashMap, mem::size_of};
type V = [f64; 3];
type SkyFn<'a>=dyn FnMut(&[Vertex],&[[f32;4]],&mut u64)->Result<Vec<f32>>+'a;
fn add(a: V, b: V) -> V {
    std::array::from_fn(|i| a[i] + b[i])
}
fn sub(a: V, b: V) -> V {
    std::array::from_fn(|i| a[i] - b[i])
}
fn scale(a: V, k: f64) -> V {
    a.map(|n| n * k)
}
fn dot(a: V, b: V) -> f64 {
    a.into_iter().zip(b).map(|(x, y)| x * y).sum()
}
fn cross(a: V, b: V) -> V {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}
fn len(a: V) -> f64 {
    a[0].hypot(a[1]).hypot(a[2])
}
fn hash(x: f64, z: f64, k: f64) -> f64 {
    let s = (((x * 10. + 0.5).floor()) * 12.9898 + ((z * 10. + 0.5).floor()) * 78.233 + k * 37.719)
        .sin()
        * 43758.5453;
    s - s.floor()
}
fn rgb(h: u32) -> V {
    [h >> 16, (h >> 8) & 255, h & 255].map(|n| {
        let c = f64::from(n) / 255.;
        if c <= 0.04045 {
            c / 12.92
        } else {
            ((c + 0.055) / 1.055).powf(2.4)
        }
    })
}
#[derive(Default, Clone, Copy, serde::Serialize)]
pub struct Stats {
    pub flat_sites:usize,
    pub flat_parts:usize,
    pub flat_triangles:usize,
    pub flat_chunks:usize,
    pub aerials: usize,
    pub pots: usize,
    pub slope_chimneys: usize,
    pub dormers: usize,
    pub triangles: usize,
    pub retained_bytes: usize,
    pub preparation_bytes: usize,
    pub work: u64,
    pub sample: Option<[f32; 3]>,
}
struct Out<'a> {
    ground:&'a dyn Fn(f64,f64)->f64,
    cancel:&'a dyn Fn()->bool,
    vertices: Vec<Vertex>,
    attrs: Vec<[f32; 4]>,
    limit: usize,
    base: usize,
    work: u64,
    stats: Stats,
}
impl Out<'_> {
    fn charge(&mut self, n: usize) -> Result<()> {
        self.work = self
            .work
            .checked_add(n as u64)
            .context("roof clutter work overflow")?;
        ensure!(self.work <= 20_000_000&&!(self.cancel)(), "roof clutter bounded Source work/cancellation");
        Ok(())
    }
    fn tri(&mut self, a: V, mut b: V, mut c: V, want: V, col: V, w: f64) -> Result<()> {
        self.charge(1)?;
        let mut normal = cross(sub(b, a), sub(c, a));
        if dot(normal, want) < 0. {
            std::mem::swap(&mut b, &mut c);
            normal = scale(normal, -1.);
        }
        let n = len(normal);
        let n = if n == 0. { 1. } else { n };
        normal = scale(normal, 1. / n);
        let count = self.vertices.len() + 3;
        ensure!(
            self.base + count.max(4) * 4 * (size_of::<Vertex>() + 16) + 4096 <= self.limit,
            "roof clutter output construction exceeds same cold allowance"
        );
        for p in [a, b, c] {
            let ground = (self.ground)(p[0], -p[2]);
            ensure!(ground.is_finite(), "roof clutter actual Source ground");
            self.vertices.push(Vertex {
                position: p.map(|n| n as f32),
                normal: normal.map(|n| n as f32),
                color: col.map(|n| n as f32),
                uv: [0.; 2],
            });
            self.attrs.push([0., (p[1] - ground) as f32, 0., w as f32]);
        }
        Ok(())
    }
    #[allow(clippy::too_many_arguments)]
    fn quad(&mut self, a: V, b: V, c: V, d: V, want: V, col: V, w: f64) -> Result<()> {
        self.tri(a, b, c, want, col, w)?;
        self.tri(a, c, d, want, col, w)
    }
    #[allow(clippy::too_many_arguments)]
    fn block(
        &mut self,
        x: f64,
        z: f64,
        ax: f64,
        az: f64,
        ha: f64,
        hb: f64,
        y0: f64,
        y1: f64,
        col: V,
        top: Option<V>,
    ) -> Result<()> {
        let c = [[-1., -1.], [1., -1.], [1., 1.], [-1., 1.]]
            .map(|[u, v]| [x + ax * ha * u - az * hb * v, z + az * ha * u + ax * hb * v]);
        for i in 0..4 {
            let p = c[i];
            let q = c[(i + 1) % 4];
            self.quad(
                [p[0], y0, p[1]],
                [q[0], y0, q[1]],
                [q[0], y1, q[1]],
                [p[0], y1, p[1]],
                [(p[0] + q[0]) * 0.5 - x, 0., (p[1] + q[1]) * 0.5 - z],
                col,
                5.,
            )?;
        }
        if let Some(top) = top {
            self.quad(
                [c[0][0], y1, c[0][1]],
                [c[1][0], y1, c[1][1]],
                [c[2][0], y1, c[2][1]],
                [c[3][0], y1, c[3][1]],
                [0., 1., 0.],
                top,
                0.,
            )?;
        }
        Ok(())
    }
    fn bar(&mut self, p: V, q: V, half: f64, col: V) -> Result<()> {
        let dx = q[0] - p[0];
        let dz = q[2] - p[2];
        let l = dx.hypot(dz);
        let l = if l == 0. { 1. } else { l };
        let sx = -dz / l * half;
        let sz = dx / l * half;
        let ring = |v: V| {
            [
                [v[0], v[1] + half, v[2]],
                [v[0] + sx, v[1], v[2] + sz],
                [v[0], v[1] - half, v[2]],
                [v[0] - sx, v[1], v[2] - sz],
            ]
        };
        let a = ring(p);
        let b = ring(q);
        for i in 0..4 {
            let j = (i + 1) % 4;
            self.quad(
                a[i],
                b[i],
                b[j],
                a[j],
                sub(add(a[i], a[j]), scale(p, 2.)),
                col,
                3.,
            )?;
        }
        Ok(())
    }
    fn aerial_keyed(&mut self, x: f64, y: f64, z: f64, key_x: f64, key_z: f64) -> Result<()> {
        let r = |k| hash(key_x, key_z, k);
        let mast = 1.3 + r(1.) * 1.1;
        let heading = 1.25 + (r(2.) - 0.5) * 0.5;
        let (dx, dz) = (heading.cos(), -heading.sin());
        let metal = rgb(0x77787a);
        self.block(x, z, dx, dz, 0.025, 0.025, y - 0.3, y + mast, metal, None)?;
        let l = 0.9 + r(3.) * 0.5;
        let top = y + mast - 0.08;
        self.bar(
            [x - dx * l * 0.35, top, z - dz * l * 0.35],
            [x + dx * l * 0.65, top, z + dz * l * 0.65],
            0.022,
            metal,
        )?;
        for i in 0..5 {
            let s = -0.3 + i as f64 * 0.22;
            let half = (0.4 - i as f64 * 0.045) * (0.9 + r(3.) * 0.2);
            let (cx, cz) = (x + dx * l * s, z + dz * l * s);
            self.bar(
                [cx + dz * half, top, cz - dx * half],
                [cx - dz * half, top, cz + dx * half],
                0.016,
                metal,
            )?;
        }
        self.stats.aerials += 1;
        Ok(())
    }
}
struct Face {
    tris: Vec<usize>,
    n: V,
    e: V,
    u: V,
    lo: f64,
    hi: f64,
    bottom: f64,
    top: f64,
    top_y: f64,
    d: f64,
    first: usize,
}
impl Face {
    fn at(&self, s: f64, u: f64) -> V {
        add(
            add(scale(self.e, s), scale(self.u, u)),
            scale(self.n, self.d),
        )
    }
    fn on(&self, vertices: &[Vertex], s: f64, u: f64, work: &mut Out<'_>) -> Result<bool> {
        for &t in &self.tris {
            work.charge(1)?;
            let q: [V; 3] = std::array::from_fn(|k| vertices[t * 3 + k].position.map(f64::from));
            let q = q.map(|p| [dot(p, self.e), dot(p, self.u)]);
            let det = (q[1][0] - q[0][0]) * (q[2][1] - q[0][1])
                - (q[2][0] - q[0][0]) * (q[1][1] - q[0][1]);
            if det.abs() < 1e-9 {
                continue;
            }
            let a =
                ((s - q[0][0]) * (q[2][1] - q[0][1]) - (q[2][0] - q[0][0]) * (u - q[0][1])) / det;
            let b =
                ((q[1][0] - q[0][0]) * (u - q[0][1]) - (s - q[0][0]) * (q[1][1] - q[0][1])) / det;
            if a >= 0. && b >= 0. && a + b <= 1. {
                return Ok(true);
            }
        }
        Ok(false)
    }
}
fn note(taken: &mut HashMap<(i64, i64), Vec<V>>, p: V) {
    taken
        .entry(((p[0] / 2.).floor() as i64, (p[2] / 2.).floor() as i64))
        .or_default()
        .push(p);
}
fn blocked(
    f: &Face,
    p: V,
    reach: f64,
    taken: &HashMap<(i64, i64), Vec<V>>,
    out: &mut Out<'_>,
) -> Result<bool> {
    for i in ((p[0] - reach) / 2.).floor() as i64..=((p[0] + reach) / 2.).floor() as i64 {
        for j in ((p[2] - reach) / 2.).floor() as i64..=((p[2] + reach) / 2.).floor() as i64 {
            if let Some(row) = taken.get(&(i, j)) {
                for &v in row {
                    out.charge(1)?;
                    if (v[0] - p[0]).hypot(v[2] - p[2]) > reach {
                        continue;
                    }
                    let a = dot(f.n, v) - f.d;
                    if a > 0.25 && a < 5. {
                        return Ok(true);
                    }
                }
            }
        }
    }
    Ok(false)
}
#[allow(clippy::too_many_arguments)]
pub(super) fn prepare(
    ground:&dyn Fn(f64,f64)->f64,
    sky:&mut SkyFn<'_>,
    vertices: &[Vertex],
    codes: &[u8],
    walls: &[RoofWall],
    hidden: &[u32],
    flat_hidden:&[u32],
    available: usize,
    size:[f64;2],origin:[f64;2],pitched:bool,cancel:&dyn Fn()->bool,
) -> Result<(Vec<StoneChunk>, Stats)> {
    let n = vertices.len() / 3;
    ensure!(n == codes.len(), "roof clutter actual input count");
    // Source positions, triangle references and 2m occupancy buckets coexist with
    // output and partition. Conservative per-input allowance includes Vec growth.
    let base = n
        .checked_mul(2048)
        .and_then(|b| b.checked_add(2 * 1024 * 1024))
        .context("roof clutter cold bound")?;
    ensure!(
        base <= available,
        "roof clutter same remaining cold allowance"
    );
    let mut out = Out {
        ground,
        cancel,
        vertices: Vec::new(),
        attrs: Vec::new(),
        limit: available,
        base,
        work: 0,
        stats: Stats::default(),
    };
    ipr::append(&mut out,vertices,codes,flat_hidden,size,origin)?;
    let flat_end=out.vertices.len();
    if pitched {
    let kept = |t: usize| hidden.binary_search(&(t as u32)).is_err();
    let material = |t: usize| codes[t] & 15;
    let mut order = Vec::new();
    for extras in [false, true] {
        for t in 0..n {
            out.charge(1)?;
            if kept(t) && matches!(material(t), 10 | 11) == extras {
                order.push(t)
            }
        }
    }
    let mut taken = HashMap::new();
    for &t in &order {
        let p: [V; 3] = std::array::from_fn(|k| vertices[t * 3 + k].position.map(f64::from));
        for v in p {
            note(&mut taken, v);
        }
        note(&mut taken, scale(add(add(p[0], p[1]), p[2]), 1. / 3.));
    }
    let mut list = Vec::<Face>::new();
    let mut found = HashMap::<[i64; 4], usize>::new();
    for &t in &order {
        if material(t) > 4 {
            continue;
        }
        let a = vertices[t * 3].position.map(f64::from);
        let b = vertices[t * 3 + 1].position.map(f64::from);
        let c = vertices[t * 3 + 2].position.map(f64::from);
        let mut normal = cross(sub(b, a), sub(c, a));
        let l = len(normal);
        if l <= 0.01 {
            continue;
        }
        normal = scale(normal, 1. / l);
        if normal[1] < 0.55 || normal[1] > 0.9 {
            continue;
        }
        let d = dot(normal, a);
        let key = [normal[0] * 40., normal[1] * 40., normal[2] * 40., d / 0.4]
            .map(|n| (n + 0.5).floor() as i64);
        let idx = *found.entry(key).or_insert_with(|| {
            let h = normal[0].hypot(normal[2]);
            let e = [-normal[2] / h, 0., normal[0] / h];
            let u = cross(e, normal);
            list.push(Face {
                tris: Vec::new(),
                n: normal,
                e,
                u,
                lo: f64::INFINITY,
                hi: f64::NEG_INFINITY,
                bottom: f64::INFINITY,
                top: f64::NEG_INFINITY,
                top_y: f64::NEG_INFINITY,
                d,
                first: t,
            });
            list.len() - 1
        });
        let f = &mut list[idx];
        f.tris.push(t);
        for p in [a, b, c] {
            let s = dot(p, f.e);
            let u = dot(p, f.u);
            f.lo = f.lo.min(s);
            f.hi = f.hi.max(s);
            f.bottom = f.bottom.min(u);
            f.top = f.top.max(u);
            f.top_y = f.top_y.max(p[1]);
        }
    }
    let mut at = 0;
    while at < order.len() {
        if material(order[at]) != 11 {
            at += 1;
            continue;
        }
        let start = at;
        while at < order.len() && material(order[at]) == 11 {
            at += 1;
        }
        if (at - start) % 20 != 0 {
            continue;
        }
        for k in (start..at).step_by(20) {
            let t = order[k + 18];
            let a = vertices[t * 3].position.map(f64::from);
            let b = vertices[t * 3 + 1].position.map(f64::from);
            let c = vertices[t * 3 + 2].position.map(f64::from);
            let x = (a[0] + c[0]) * 0.5;
            let z = (a[2] + c[2]) * 0.5;
            let y = a[1];
            let l = (b[0] - a[0]).hypot(b[2] - a[2]);
            let len = if l == 0. { 1. } else { l };
            let ax = (b[0] - a[0]) / len;
            let az = (b[2] - a[2]) / len;
            let r = |j| hash(x, z, j);
            let pots = if r(4.) < 0.25 {
                0
            } else if len > 0.9 {
                2
            } else {
                1
            };
            for j in 0..pots {
                let s = if pots == 1 {
                    0.
                } else {
                    (j as f64 - 0.5) * len * 0.5
                };
                out.block(
                    x + ax * s,
                    z + az * s,
                    ax,
                    az,
                    0.09,
                    0.09,
                    y,
                    y + 0.28 + r(5. + j as f64) * 0.2,
                    if r(7.) < 0.6 {
                        rgb(0x9a5a41)
                    } else {
                        rgb(0x77787a)
                    },
                    Some(rgb(0x464340)),
                )?;
                out.stats.pots += 1;
            }
            if r(0.) < 0.38 {
                // Aerial randomness is keyed to the chimney, not its offset mast.
                let before = out.stats.aerials;
                let mx = x + ax * (len / 2. + 0.03);
                let mz = z + az * (len / 2. + 0.03);
                // Preserve the Source chimney hash by passing it separately below.
                out.aerial_keyed(mx, y - 0.2, mz, x, z)?;
                ensure!(out.stats.aerials == before + 1, "roof aerial complete");
            }
        }
    }
    for f in &list {
        let length = f.hi - f.lo;
        let slope = f.top - f.bottom;
        let [nx, ny, nz] = f.n;
        let h = nx.hypot(nz);
        if length < 6. || slope < 4. {
            continue;
        }
        let mid = f.at((f.lo + f.hi) * 0.5, (f.bottom + f.top) * 0.5);
        let r = |k| hash(mid[0], mid[2], k);
        let roof = vertices[f.first * 3].color.map(f64::from);
        let cover = f64::from(material(f.first));
        if length >= 8. && r(1.) < 0.3 {
            let s = f.lo + 1.5 + r(2.) * (length - 3.);
            let u = f.top - 0.9 - r(3.) * 0.8;
            let q = f.at(s, u);
            if f.on(vertices, s, u, &mut out)?
                && f.on(vertices, s, u - 0.5, &mut out)?
                && !blocked(f, q, 1.1, &taken, &mut out)?
            {
                let top = f.top_y + 0.5 + r(4.) * 0.5;
                let a = 0.28 + r(5.) * 0.2;
                out.block(
                    q[0],
                    q[2],
                    f.e[0],
                    f.e[2],
                    a,
                    0.3,
                    q[1] - 0.6,
                    top,
                    rgb([0xd6d2c8, 0xcbc8c0, 0xc3c1bb][(r(6.) * 3.).floor() as usize]),
                    None,
                )?;
                out.block(
                    q[0],
                    q[2],
                    f.e[0],
                    f.e[2],
                    a + 0.06,
                    0.36,
                    top,
                    top + 0.08,
                    rgb(0x96938d),
                    Some(rgb(0x464340)),
                )?;
                out.block(
                    q[0],
                    q[2],
                    f.e[0],
                    f.e[2],
                    0.09,
                    0.09,
                    top + 0.08,
                    top + 0.4,
                    rgb(0x9a5a41),
                    Some(rgb(0x464340)),
                )?;
                note(&mut taken, [q[0], top, q[2]]);
                out.stats.slope_chimneys += 1;
            }
        }
        if r(7.) >= 0.4 || ny > 0.86 {
            continue;
        }
        let u0 = f.bottom + 1.2f64.max(slope * 0.3);
        let run = 1.55 * ny / h;
        if u0 + run / ny > f.top - 0.4 {
            continue;
        }
        let foot = f.at((f.lo + f.hi) * 0.5, f.bottom);
        let mut under = 0.5 * length;
        let mut selected = None;
        for w in walls {
            out.charge(1)?;
            if (w.nx * nx + w.nz * nz) / h < 0.97
                || (w.nx * (foot[0] - w.a[0]) + w.nz * (foot[2] - w.a[1])).abs() > 1.5
                || w.top < foot[1] - 3.
                || w.top > foot[1] + 1.5
            {
                continue;
            }
            let along = w.t[0] * f.e[0] + w.t[1] * f.e[2];
            let s0 = w.a[0] * f.e[0] + w.a[1] * f.e[2] + along * w.from;
            let s1 = s0 + along * w.length;
            let shared = f.hi.min(s0.max(s1)) - f.lo.max(s0.min(s1));
            if shared > under && w.bays >= 1 {
                selected = Some((w, along, s0));
                under = shared;
            }
        }
        let mut spots = Vec::new();
        if let Some((w, along, s0)) = selected {
            let step = if w.bays > 4 { 2 } else { 1 };
            let first = usize::from(w.bays > 4 && r(8.) < 0.5);
            for k in (first..w.bays).step_by(step) {
                spots.push(s0 + along * (k as f64 + 0.5) * w.length / w.bays as f64);
            }
        } else {
            let k = (length / 5.8).floor().max(1.) as usize;
            for i in 0..k {
                spots.push(f.lo + (i as f64 + 0.5) * length / k as f64);
            }
        }
        let back = [-nx / h, 0., -nz / h];
        for s in spots {
            let w = 0.625;
            if s - w < f.lo + 0.4 || s + w > f.hi - 0.4 {
                continue;
            }
            if !f.on(vertices, s - w, u0, &mut out)?
                || !f.on(vertices, s + w, u0, &mut out)?
                || !f.on(vertices, s, u0 + run / ny, &mut out)?
                || !f.on(vertices, s - w, u0 + run / ny * 0.7, &mut out)?
                || !f.on(vertices, s + w, u0 + run / ny * 0.7, &mut out)?
            {
                continue;
            }
            let m = f.at(s, u0 + run / ny * 0.4);
            if blocked(f, m, 1.5, &taken, &mut out)? {
                continue;
            }
            let a0 = f.at(s - w, u0);
            let a1 = f.at(s + w, u0);
            let b0 = add(a0, [0., 1.15, 0.]);
            let b1 = add(a1, [0., 1.15, 0.]);
            let g = add(f.at(s, u0), [0., 1.55, 0.]);
            let c0 = add(b0, scale(back, 1.15 * ny / h));
            let c1 = add(b1, scale(back, 1.15 * ny / h));
            let ridge = add(g, scale(back, run));
            let front = scale(back, -1.);
            let plaster = rgb(0xd6cfbf);
            out.quad(a0, a1, b1, b0, front, plaster, 5.)?;
            out.tri(b0, b1, g, front, plaster, 5.)?;
            out.tri(a0, b0, c0, scale(f.e, -1.), plaster, 5.)?;
            out.tri(a1, b1, c1, f.e, plaster, 5.)?;
            out.quad(b0, g, ridge, c0, [-f.e[0], 1., -f.e[2]], roof, cover)?;
            out.quad(b1, g, ridge, c1, [f.e[0], 1., f.e[2]], roof, cover)?;
            let pane = |side: f64, y| {
                add(
                    add(f.at(s + side * 0.36, u0), [0., y, 0.]),
                    scale(front, 0.02),
                )
            };
            out.quad(
                pane(-1., 0.25),
                pane(1., 0.25),
                pane(1., 0.98),
                pane(-1., 0.98),
                front,
                rgb(0x252a32),
                5.,
            )?;
            note(&mut taken, [m[0], m[1] + 1., m[2]]);
            out.stats.dormers += 1;
            if out.stats.sample.is_none() {
                out.stats.sample = Some(g.map(|n| n as f32));
            }
        }
    }
    }
    ensure!(
        out.vertices.len() == out.attrs.len(),
        "roof clutter complete attributes"
    );
    let sky = sky(&out.vertices, &out.attrs, &mut out.work)?;
    ensure!(out.work<=20_000_000,"roof clutter complete Source work");
    ensure!(!(out.cancel)(),"cancelled roof clutter preparation");
    let peak = (base
        + out.vertices.capacity() * 44
        + out.attrs.capacity() * 16
        + sky.capacity() * 4
        + out.vertices.len() * 3 * 84
        + 4096).max(out.stats.preparation_bytes);
    ensure!(
        peak <= available,
        "roof clutter actual partition growth overlap"
    );
    let mut chunks = Vec::new();
    for (from,to) in [(0,flat_end),(flat_end,out.vertices.len())] {
    for start in (from..to).step_by(8192 * 3) {
        let end = (start + 8192 * 3).min(to);
        let vertices = out.vertices[start..end].to_vec();
        let attributes = (start..end)
            .map(|i| FacadeVertex {
                facade: out.attrs[i],
                detail: [-1., 1., 1., 0.],
                sky: sky[i],
            })
            .collect::<Vec<_>>();
        let indices = (0..vertices.len() as u32).collect::<Vec<_>>();
        let mut bounds = [[f32::INFINITY; 3], [f32::NEG_INFINITY; 3]];
        for v in &vertices {
            for i in 0..3 {
                bounds[0][i] = bounds[0][i].min(v.position[i]);
                bounds[1][i] = bounds[1][i].max(v.position[i]);
            }
        }
        chunks.push(StoneChunk {
            vertices,
            attributes,
            indices,
            bounds,
            visibility: crate::Visibility::default(),
        });
        if from==0&&to==flat_end{out.stats.flat_chunks+=1;}
    }
    }
    out.stats.triangles = (out.vertices.len()-flat_end) / 3;
    out.stats.work = out.work;
    out.stats.preparation_bytes = peak;
    out.stats.retained_bytes = chunks.capacity() * size_of::<StoneChunk>()
        + chunks.iter().map(StoneChunk::retained_bytes).sum::<usize>();
    Ok((chunks, out.stats))
}
