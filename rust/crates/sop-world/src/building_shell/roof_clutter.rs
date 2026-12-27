//! Source map/roofClutter.ts, cold decoration only; no roof/support/rigid authority.
mod ipr;
mod plaska;
pub(super) mod fittings;
pub(super) mod spots;
use spots::{GAP, Spot};
use fittings::Fitting;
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
    pub windows: usize,
    pub walkways: usize,
    pub dishes: usize,
    pub guards: usize,
    pub gutters: usize,
    /// Instances of the shared shapes, in the last `fitting_chunks` chunks.
    pub fittings: usize,
    pub fitting_chunks: usize,
    pub triangles: usize,
    pub retained_bytes: usize,
    pub preparation_bytes: usize,
    pub work: u64,
    pub sample: Option<[f32; 3]>,
}
struct Out<'a> {
    ground:&'a dyn Fn(f64,f64)->f64,
    cancel:&'a dyn Fn()->bool,
    grid: Grid,
    vertices: Vec<Vertex>,
    attrs: Vec<[f32; 4]>,
    fittings: Vec<Fitting>,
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
}
struct Face {
    id: usize,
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
        let p = self.at(s, u);
        let key = square(p[0], p[2]);
        work.charge(1 + work.grid.get(&key).map_or(0, Vec::len))?;
        let here = work.grid.get(&key).into_iter().flatten();
        Ok(here.filter(|(face, _)| *face == self.id).any(|&(_, t)| self.holds(vertices, t, s, u)))
    }
    fn holds(&self, vertices: &[Vertex], t: usize, s: f64, u: f64) -> bool {
        let q: [V; 3] = std::array::from_fn(|k| vertices[t * 3 + k].position.map(f64::from));
        let q = q.map(|p| [dot(p, self.e), dot(p, self.u)]);
        let det =
            (q[1][0] - q[0][0]) * (q[2][1] - q[0][1]) - (q[2][0] - q[0][0]) * (q[1][1] - q[0][1]);
        if det.abs() < 1e-9 {
            return false;
        }
        let a = ((s - q[0][0]) * (q[2][1] - q[0][1]) - (q[2][0] - q[0][0]) * (u - q[0][1])) / det;
        let b = ((q[1][0] - q[0][0]) * (u - q[0][1]) - (s - q[0][0]) * (q[1][1] - q[0][1])) / det;
        a >= 0. && b >= 0. && a + b <= 1.
    }
}
/// The pitched faces' triangles by the 4 m squares they touch, as (face, triangle), with
/// 0.4 m to spare because a face joins planes that lie a little apart.
type Grid = HashMap<(i64, i64), Vec<(usize, usize)>>;
fn square(x: f64, z: f64) -> (i64, i64) {
    ((x / 4.).floor() as i64, (z / 4.).floor() as i64)
}
fn grid(list: &[Face], vertices: &[Vertex], out: &mut Out<'_>) -> Result<()> {
    for f in list {
        for &t in &f.tris {
            let q: [V; 3] = std::array::from_fn(|k| vertices[t * 3 + k].position.map(f64::from));
            let edge = |i: usize, sign: f64| {
                q.iter().map(|p| p[i] * sign).fold(f64::NEG_INFINITY, f64::max) * sign + 0.4 * sign
            };
            let (a, b) = (square(edge(0, -1.), edge(2, -1.)), square(edge(0, 1.), edge(2, 1.)));
            for x in a.0..=b.0 {
                for z in a.1..=b.1 {
                    out.charge(1)?;
                    out.grid.entry((x, z)).or_default().push((f.id, t));
                }
            }
        }
    }
    Ok(())
}
/// The pitched roof at a point: its height there and how it rises along `across`.
fn roof_at(list: &[Face], vertices: &[Vertex], x: f64, z: f64, near: f64, across: V, out: &mut Out<'_>) -> Result<Option<[f64; 2]>> {
    let key = square(x, z);
    out.charge(1 + out.grid.get(&key).map_or(0, Vec::len))?;
    for &(face, t) in out.grid.get(&key).into_iter().flatten() {
        let f = &list[face];
        let y = (f.d - f.n[0] * x - f.n[2] * z) / f.n[1];
        let p = [x, y, z];
        if (y - near).abs() <= 3. && f.holds(vertices, t, dot(p, f.e), dot(p, f.u)) {
            return Ok(Some([y, -dot(f.n, across) / f.n[1]]));
        }
    }
    Ok(None)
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
    world: &crate::bounded::World,
    ground:&dyn Fn(f64,f64)->f64,
    sky:&mut SkyFn<'_>,
    vertices: &[Vertex],
    codes: &[u8],
    walls: &[RoofWall],
    hidden: &[u32],
    flat_hidden:&[u32],
    available: usize,
    cancel: &dyn Fn() -> bool,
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
        grid: Grid::new(),
        vertices: Vec::new(),
        attrs: Vec::new(),
        fittings: Vec::new(),
        limit: available,
        base,
        work: 0,
        stats: Stats::default(),
    };
    let pitched = world.render_roof_clutter;
    ipr::append(&mut out, vertices, codes, flat_hidden, world.index.size, world.index.origin, pitched)?;
    let flat_end=out.vertices.len();
    if pitched {
    plaska::append(world, &mut out, vertices, hidden)?;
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
                id: list.len(),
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
    grid(&list, vertices, &mut out)?;
    let (mut spots, _) = spots::standing(vertices, codes, hidden);
    out.charge(n + spots.len() * spots.len())?;
    let mut at = 0;
    while at + 1 < order.len() {
        // A roof window: (a, b, c) and (a, c, d), a and b its lower corners.
        let (t, next) = (order[at], order[at + 1]);
        if material(t) != 10 || material(next) != 10 || next != t + 1 {
            at += 1;
            continue;
        }
        at += 2;
        out.charge(4)?;
        let p = |t: usize, k: usize| vertices[t * 3 + k].position.map(f64::from);
        let (a, b, c, d) = (p(t, 0), p(t, 1), p(t, 2), p(next, 2));
        let (e, up) = (sub(b, a), sub(d, a));
        let (w, h) = (len(e), len(up));
        let mut n = cross(e, up);
        let area = len(n);
        if p(next, 0) != a || p(next, 1) != c || w < 0.3 || h < 0.3 || w > 3.5 || h > 3.5 || area < 0.9 * w * h {
            continue;
        }
        n = scale(n, if n[1] < 0. { -1. } else { 1. } / area);
        // The shape's z points down the slope.
        let mut axis = scale(e, 1. / w);
        if dot(cross(axis, n), up) > 0. {
            axis = scale(axis, -1.);
        }
        let mid = scale(add(a, c), 0.5);
        let r = |k| hash(mid[0], mid[2], k);
        let parts = if w > 1.35 { 1 << 3 } else if r(40.) < 0.16 { 1 << 2 } else if r(41.) < 0.16 { 1 << 1 } else { 0 };
        let tint = rgb([0x4b4844, 0x4b4844, 0x57534d, 0x6d6f70, 0x5a4334][(r(42.) * 5.).floor().min(4.) as usize]);
        out.fittings.push(Fitting { kind: fittings::WINDOW, at: sub(mid, scale(n, 0.05)), axis, tint, half: [w * 0.5, h * 0.5], roof: [n[0], n[1], n[2], 0.], seed: r(43.), parts, wear: 0. });
        out.stats.windows += 1;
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
            // The city model's own block: 6 cm of cap all round, 8 cm high; the ridge 1.5 m
            // above its foot. The shared chimney is drawn round it.
            let half = [l * 0.5 - 0.06, (c[0] - b[0]).hypot(c[2] - b[2]) * 0.5 - 0.06];
            let top = y - 0.08;
            let across = [-az, 0., ax];
            let foot = (k..k + 8).flat_map(|i| vertices[order[i] * 3..order[i] * 3 + 3].iter()).map(|v| f64::from(v.position[1])).fold(f64::INFINITY, f64::min);
            let ridge_y = foot + 1.5;
            let mut side = [None; 2];
            for (i, s) in [-1., 1.].into_iter().enumerate() {
                let o = s * (half[1] + 0.25);
                side[i] = roof_at(&list, vertices, x + across[0] * o, z + across[2] * o, ridge_y - 0.5, across, &mut out)?.map(|[h, rise]| [h - rise * o - top, rise]);
            }
            // Without a pitched roof beside it, the sheet lies hidden below.
            let roof = fittings::ridge(side[0], side[1]).unwrap_or([ridge_y - top - 1., 0., 0.4, 0.4]);
            let own = vertices[order[k] * 3].color.map(f64::from);
            let red = own[0] > own[1] * 1.8;
            let bare = red || r(20.) < 0.24;
            let height = -(roof[0] - roof[3] * (half[1] - roof[1]).abs());
            let (mut parts, topped) = fittings::stack_parts(half[0], height, bare, &r);
            if height > 0.7 && r(37.) < 0.4 {
                parts |= 1 << 18;
            }
            out.fittings.push(Fitting { kind: fittings::CHIMNEY, at: [x, top, z], axis: [ax, 0., az], tint: if bare { fittings::brick(r(27.)) } else { own }, half, roof, seed: r(28.), parts, wear: r(21.).powf(1.6) });
            out.stats.pots += topped;
            if let (Some(_), Some(_)) = (side[0], side[1]) && r(26.) < 0.34 {
                // The sweep's plank runs from the stack along the ridge, where there is one.
                let way = if r(29.) < 0.5 { 1. } else { -1. };
                let mid = way * (half[0] + 1.26);
                let mut free = true;
                for o in [0.5, 2.45] {
                    for s in [-0.45, 0.45] {
                        let (a, c) = (way * (half[0] + o), roof[1] + s);
                        free = free && roof_at(&list, vertices, x + ax * a + across[0] * c, z + az * a + across[2] * c, ridge_y, across, &mut out)?.is_some();
                    }
                }
                let plank = Spot { at: [x + ax * mid, y, z + az * mid], axis: [ax, az], half: [1.1, 0.25] };
                if free && !spots.iter().any(|o| o.touches(&plank, 0.02)) {
                    let at = [x + ax * mid + across[0] * roof[1], top + roof[0], z + az * mid + across[2] * roof[1]];
                    out.fittings.push(Fitting { kind: fittings::WALKWAY, at, axis: [ax, 0., az], tint: own, half: [1.1, 0.17], roof: [0., 0., roof[2], roof[3]], seed: r(31.), parts: 0, wear: 0. });
                    out.stats.walkways += 1;
                }
            }
            if height > 0.9 && r(33.) < 0.16 {
                // Dishes look south to the satellites; the stack is behind them.
                let turn = (r(34.) - 0.5) * 0.5 + 0.12;
                let look = [turn.sin(), 0., turn.cos()];
                let (u, v) = (look[0] * ax + look[2] * az, look[0] * across[0] + look[2] * across[2]);
                // Not where the aerial's mast stands.
                let beside = r(0.) < 0.38 && u.abs() > v.abs() && u > 0.;
                let off = if u.abs() > v.abs() { [u.signum() * (half[0] + 0.12), 0.] } else { [0., v.signum() * (half[1] + 0.12)] };
                if !beside {
                out.fittings.push(Fitting { kind: fittings::DISH, at: [x + ax * off[0] + across[0] * off[1], top - 0.72 - 0.15 * r(35.), z + az * off[0] + across[2] * off[1]], axis: [look[2], 0., -look[0]], tint: own, half: [0.3; 2], roof: [0.; 4], seed: r(36.), parts: 0, wear: 0. });
                out.stats.dishes += 1;
                }
            }
            if r(0.) < 0.38 {
                // Aerials look east to the Žižkov tower; half the masts still carry the old VHF one.
                let heading = 1.25 + (r(2.) - 0.5) * 0.5;
                let at = [x + ax * (len / 2. + 0.075), y - 0.2 - 0.5 * r(1.), z + az * (len / 2. + 0.075)];
                out.fittings.push(Fitting { kind: fittings::AERIAL, at, axis: [heading.cos(), 0., -heading.sin()], tint: own, half: [0.45 + r(3.) * 0.25, 0.1], roof: [0.; 4], seed: r(38.), parts: if r(39.) < 0.5 { 2 } else { 6 }, wear: 0. });
                out.stats.aerials += 1;
            }
        }
    }
    for f in &list {
        // Gutters under the eaves, but not where another roof goes on below. One house has
        // one sheet, picked by the colour of its roof.
        if f.hi - f.lo < 2.5 || f.top - f.bottom < 1.5 || out.work > 12_000_000 {
            continue;
        }
        let h = f.n[0].hypot(f.n[2]);
        let house = vertices[f.first * 3].color.map(f64::from);
        let steps = ((f.hi - f.lo - 0.1).floor() as usize).min(400);
        let mut from = None;
        for i in 0..=steps + 1 {
            let s = f.lo + 0.05 + i as f64;
            let eave = i <= steps && f.on(vertices, s, f.bottom + 0.05, &mut out)?;
            match (eave, from) {
                (true, None) => from = Some(s),
                (false, Some(a)) => {
                    from = None;
                    let b = if i > steps { f.hi } else { s - 1. };
                    let count = ((b - a) / 6.).ceil();
                    if b - a < 1.9 {
                        continue;
                    }
                    let half = (b - a) / count * 0.5;
                    for k in 0..count as usize {
                        let at = f.at(a + (k as f64 * 2. + 1.) * half, f.bottom);
                        let (x, z) = (at[0] + f.n[0] / h * 0.3, at[2] + f.n[2] / h * 0.3);
                        if roof_at(&list, vertices, x, z, at[1], f.n, &mut out)?.is_some() {
                            continue;
                        }
                        let axis = [f.n[2] / h, 0., -f.n[0] / h];
                        out.fittings.push(Fitting { kind: fittings::GUTTER, at, axis, tint: rgb(0x6d6f70), half: [half, 0.1], roof: fittings::slope(0., h / f.n[1]), seed: hash(house[0] * 97., house[1] * 89., 72.), parts: u32::from(k == 0) << 1 | u32::from(k + 1 == count as usize) << 2, wear: 0. });
                        out.stats.gutters += 1;
                    }
                }
                _ => {}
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
            let spot = Spot { at: q, axis: [f.e[0], f.e[2]], half: [0.55, 0.36] };
            if f.on(vertices, s, u, &mut out)?
                && f.on(vertices, s, u - 0.5, &mut out)?
                && !spots.iter().any(|o| o.touches(&spot, GAP))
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
                // z = axis x up; `fall` is how the roof drops that way.
                let across = [-f.e[2], 0., f.e[0]];
                let fall = dot(f.n, across) / ny;
                let bare = r(50.) < 0.35;
                let (parts, topped) = fittings::stack_parts(a, top - q[1], bare, &|k| r(k + 60.));
                out.fittings.push(Fitting { kind: fittings::CHIMNEY, at: [q[0], top, q[2]], axis: f.e, tint: if bare { fittings::brick(r(51.)) } else { rgb([0xd6d2c8, 0xcbc8c0, 0xc3c1bb][(r(6.) * 3.).floor() as usize]) }, half: [a, 0.3], roof: fittings::slope(q[1] - top, fall), seed: r(52.), parts, wear: r(53.).powf(1.6) });
                out.stats.pots += topped;
                note(&mut taken, [q[0], top, q[2]]);
                spots.push(spot);
                out.stats.slope_chimneys += 1;
            }
        }
        // A snow guard above the eaves, in lengths of up to six metres.
        if slope > 3.5 && r(70.) < 0.34 && matches!(material(f.first), 1..=4) {
            let u = f.bottom + 0.6;
            let count = (length / 6.).ceil().max(1.) as usize;
            let run = (length - 0.7) / count as f64;
            let reach = run * 0.5 - 0.05;
            for i in 0..count.min(40) {
                let s = f.lo + 0.35 + (i as f64 + 0.5) * run;
                let q = f.at(s, u);
                let strip = Spot { at: q, axis: [f.e[0], f.e[2]], half: [reach, 0.15] };
                let mut clear = !blocked(f, q, 0.6, &taken, &mut out)? && !spots.iter().any(|o| o.touches(&strip, 0.1));
                for t in [-1., -0.5, 0., 0.5, 1.] {
                    clear = clear && f.on(vertices, s + t * reach, u, &mut out)? && f.on(vertices, s + t * reach, u - 0.4, &mut out)?;
                }
                if clear {
                    // x runs so that z, which is x cross up, points down the slope.
                    let axis = [nz / h, 0., -nx / h];
                    out.fittings.push(Fitting { kind: fittings::GUARD, at: q, axis, tint: rgb(0x3a3b3d), half: [reach, 0.1], roof: fittings::slope(0., h / ny), seed: r(71.), parts: 0, wear: 0. });
                    out.stats.guards += 1;
                }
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
        let mut middles = Vec::new();
        if let Some((w, along, s0)) = selected {
            let step = if w.bays > 4 { 2 } else { 1 };
            let first = usize::from(w.bays > 4 && r(8.) < 0.5);
            for k in (first..w.bays).step_by(step) {
                middles.push(s0 + along * (k as f64 + 0.5) * w.length / w.bays as f64);
            }
        } else {
            let k = (length / 5.8).floor().max(1.) as usize;
            for i in 0..k {
                middles.push(f.lo + (i as f64 + 0.5) * length / k as f64);
            }
        }
        let back = [-nx / h, 0., -nz / h];
        for s in middles {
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
            let spot = Spot { at: m, axis: [f.e[0], f.e[2]], half: [0.7, run * 0.5 + 0.1] };
            if blocked(f, m, 1.5, &taken, &mut out)? || spots.iter().any(|o| o.touches(&spot, GAP)) {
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
            spots.push(spot);
            out.fittings.push(Fitting { kind: fittings::DORMER, at: f.at(s, u0), axis: [nz / h, 0., -nx / h], tint: scale(plaster, 0.86 + 0.2 * r(9.)), half: [0.625, 0.5], roof: fittings::slope(0., h / ny), seed: hash(m[0], m[2], 44.), parts: 0, wear: 0.2 });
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
    // At most a few instances for every twenty input triangles: well within the 2048
    // bytes each of them has set aside.
    let fitted = fittings::chunks(&out.fittings);
    out.stats.fittings = out.fittings.len();
    out.stats.fitting_chunks = fitted.len();
    chunks.extend(fitted);
    out.stats.triangles = (out.vertices.len()-flat_end) / 3;
    out.stats.work = out.work;
    out.stats.preparation_bytes = peak;
    out.stats.retained_bytes = chunks.capacity() * size_of::<StoneChunk>()
        + chunks.iter().map(StoneChunk::retained_bytes).sum::<usize>();
    Ok((chunks, out.stats))
}
