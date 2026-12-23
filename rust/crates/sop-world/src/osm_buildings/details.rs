//! Source map/roofDetails.ts: immutable id-hash placement and exact primitive
//! parts. These are Source-authored roof equipment, never a new actor owner.
use super::{
    Work,
    geometry::{Output, Site},
    rules,
};
use anyhow::{Result, ensure};
use std::mem::size_of;
type Rgb = [f64; 3];
#[derive(Clone, Copy)]
enum Shape {
    Box,
    Skylight,
    Panel,
    Slab,
}
/// A part of the plan that has a shared shape of its own (building_shell's fittings).
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Use {
    Lift,
    Hatch,
    /// With its number of fans.
    Unit(u8),
    Duct,
    Skylight,
    Solar,
    Plant,
    Vent,
    Path,
}
/// One such part: its middle, its ridge's direction, whole sizes and colours.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Piece {
    pub what: Use,
    pub at: [f64; 2],
    pub axis: [f64; 2],
    pub size: [f64; 3],
    pub top: Rgb,
    pub side: Rgb,
}
#[derive(Clone, Copy)]
struct Part {
    what: Use,
    shape: Shape,
    x: f64,
    y: f64,
    a: f64,
    b: f64,
    c: f64,
    s: f64,
    h: f64,
    rgb: Rgb,
    side: Rgb,
    top: f64,
}
#[derive(Clone, Copy)]
struct Rect {
    x: f64,
    y: f64,
    hw: f64,
    hd: f64,
    c: f64,
    s: f64,
}
fn rect(p: Part, grow: f64) -> Rect {
    Rect {
        x: p.x,
        y: p.y,
        hw: p.a / 2. + grow,
        hd: p.b / 2. + grow,
        c: p.c,
        s: p.s,
    }
}
fn overlap(p: Rect, q: Rect) -> bool {
    for r in [p, q] {
        for [ax, ay] in [[r.c, r.s], [-r.s, r.c]] {
            let reach =
                |o: Rect| (o.c * ax + o.s * ay).abs() * o.hw + (-o.s * ax + o.c * ay).abs() * o.hd;
            if ((q.x - p.x) * ax + (q.y - p.y) * ay).abs() >= reach(p) + reach(q) {
                return false;
            }
        }
    }
    true
}
fn on_roof(site: &Site<'_>, contains:Option<&dyn Fn(f64,f64)->bool>, p: Part, margin: f64, work: &mut Work<'_>) -> Result<bool> {
    let hw = p.a / 2. + margin;
    let hd = p.b / 2. + margin;
    let nu = (2. * hw / 1.5).ceil().max(1.);
    let nv = (2. * hd / 1.5).ceil().max(1.);
    ensure!(
        nu.is_finite() && nv.is_finite() && nu <= u32::MAX as f64 && nv <= u32::MAX as f64,
        "OSM actual roof part sampling domain"
    );
    for i in 0..=nu as u32 {
        for j in 0..=nv as u32 {
            work.take(site.rings.iter().map(Vec::len).sum::<usize>() as u64+1)?;
            let u = -hw + 2. * hw * f64::from(i) / nu;
            let v = -hd + 2. * hd * f64::from(j) / nv;
            let x=p.x+p.c*u-p.s*v;let y=p.y+p.s*u+p.c*v;
            if !contains.map_or_else(||crate::bounded::in_polygon(site.rings,x,y),|inside|inside(x,y)) {
                return Ok(false);
            }
        }
    }
    Ok(true)
}
fn grained(m: f64, axis: f64) -> f64 {
    let q = std::f64::consts::FRAC_PI_2;
    let a = (axis % q + q) % q;
    m + (0.45 * a / q).min(0.45 - 1e-4)
}
fn pick(palette: &[u32], u: f64) -> Rgb {
    rules::rgb(palette[(u * palette.len() as f64).floor() as usize % palette.len()])
}
struct Plan<'a> {
    site: &'a Site<'a>,
    contains:Option<&'a dyn Fn(f64,f64)->bool>,
    n: usize,
    parts: Vec<Part>,
    placed: Vec<Rect>,
}
impl Plan<'_> {
    fn r(&mut self) -> f64 {
        let u = rules::hash(&format!("{}:{}", self.site.id, self.n));
        self.n += 1;
        u
    }
    fn occupied(&self, part: Part, grow: f64, work: &mut Work<'_>) -> Result<bool> {
        let rc = rect(part, grow);
        for p in &self.placed {
            work.take(1)?;
            if overlap(rc, *p) { return Ok(true); }
        }
        Ok(false)
    }
    fn add(
        &mut self,
        part: Part,
        margin: f64,
        gap: f64,
        skip: usize,
        work: &mut Work<'_>,
    ) -> Result<bool> {
        let rc = rect(part, gap / 2.);
        if !on_roof(self.site,self.contains,part,margin,work)? {
            return Ok(false);
        }
        for (i, p) in self.placed.iter().enumerate() {
            work.take(1)?;
            if i < skip && overlap(rc, *p) {
                return Ok(false);
            }
        }
        if self.parts.len() == self.parts.capacity() {
            let cap = (self.parts.len() + 1).max(self.parts.capacity().max(32) * 2);
            let bytes = cap * (size_of::<Part>() + size_of::<Rect>());
            work.phase(bytes + 4096)?;
            let old = self.parts.capacity() * size_of::<Part>()
                + self.placed.capacity() * size_of::<Rect>();
            self.parts.try_reserve_exact(cap - self.parts.len())?;
            self.placed.try_reserve_exact(cap - self.placed.len())?;
            work.held = work.held - old
                + self.parts.capacity() * size_of::<Part>()
                + self.placed.capacity() * size_of::<Rect>();
        }
        self.placed.push(rc);
        self.parts.push(part);
        Ok(true)
    }
}
fn plan<'a>(site: &'a Site<'a>, contains:Option<&'a dyn Fn(f64,f64)->bool>, work: &mut Work<'_>) -> Result<Vec<Part>> {
    let mut p = Plan {
        site,
        contains,
        n: 0,
        parts: Vec::new(),
        placed: Vec::new(),
    };
    let [x0, y0, x1, y1] = site.bounds;
    let area = site.area;
    let c = site.axis.cos();
    let s = site.axis.sin();
    let hall = rules::HALLS.contains(&site.kind);
    let tall = site.height >= 13.;
    let mx = (x0 + x1) / 2.;
    let my = (y0 + y1) / 2.;
    let near = |u: f64, v: f64, spread: f64| {
        [
            mx + (u - 0.5) * spread * (x1 - x0),
            my + (v - 0.5) * spread * (y1 - y0),
        ]
    };
    let to_u = |x: f64, y: f64| [c * (x - mx) + s * (y - my), -s * (x - mx) + c * (y - my)];
    let from_u = |u: f64, v: f64| [mx + c * u - s * v, my + s * u + c * v];
    let top = |m| grained(m, site.axis);
    let mut doors = Vec::new();
    let mut plant = Vec::new();
    work.phase(8 * 16 + 4096)?;
    doors.try_reserve_exact(3)?;
    plant.try_reserve_exact(5)?;
    work.held += 8 * 16;
    if tall && area >= 150. && !hall {
        let want = 1 + usize::from(area > 500.) + usize::from(area > 1300.);
        let mut got = 0;
        for t in 0..30 {
            if got >= want {
                break;
            }
            let [x, y] = near(p.r(), p.r(), if t < 10 { 0.5 } else { 0.9 });
            let a = 2.8 + p.r() * 1.6;
            let b = 3. + p.r() * 2.;
            let part = Part {
                what: Use::Lift,
                shape: Shape::Box,
                x,
                y,
                a,
                b,
                c,
                s,
                h: 2.4 + p.r() * 0.6,
                rgb: pick(rules::DETAIL_LIFT_TOP, p.r()),
                side: pick(rules::DETAIL_LIFT_WALL, p.r()),
                top: top(5.),
            };
            if p.add(part, 0.9, 0.8, usize::MAX, work)? {
                got += 1;
                doors.push([x, y]);
            }
        }
    }
    if doors.is_empty() && area >= 90. {
        for _ in 0..12 {
            let [x, y] = near(p.r(), p.r(), 0.7);
            let part = Part {
                what: Use::Hatch,
                shape: Shape::Box,
                x,
                y,
                a: 0.9 + p.r() * 0.4,
                b: 1. + p.r() * 0.4,
                c,
                s,
                h: 0.45 + p.r() * 0.2,
                rgb: pick(rules::DETAIL_METAL, p.r()),
                side: pick(rules::DETAIL_METAL, p.r()),
                top: 3.,
            };
            if p.add(part, 0.9, 0.8, usize::MAX, work)? {
                doors.push([x, y]);
                break;
            }
        }
    }
    if area >= 100. && (hall || area >= 400. || rules::hash(&format!("{}:plant", site.id)) < 0.85) {
        let groups = (1. + (area / 450.).floor()).min(5.) as usize;
        for _ in 0..groups {
            for _ in 0..14 {
                let cell = 0.9 + p.r() * 0.35;
                let fans = if p.r() < 0.4 { 1. } else { 2. };
                let units = 1. + (p.r() * if hall || area > 600. { 4. } else { 2.5 }).floor();
                let a = cell * fans;
                let run = units * a + (units - 1.) * 0.25;
                let h = 1. + p.r() * 0.4;
                let [x, y] = near(p.r(), p.r(), 0.9);
                let [u0, v0] = to_u(x, y);
                let whole = Part {
                    what: Use::Unit(fans as u8),
                    shape: Shape::Box,
                    x,
                    y,
                    a: run,
                    b: cell,
                    c,
                    s,
                    h,
                    rgb: rules::rgb(rules::DETAIL_UNIT_TOP[0]),
                    side: rules::rgb(rules::DETAIL_METAL[0]),
                    top: 0.,
                };
                if !on_roof(site,contains,whole,0.9,work)?
                    || p.occupied(whole, 0.4, work)?
                {
                    continue;
                }
                let from = p.placed.len();
                let rgb = pick(rules::DETAIL_UNIT_TOP, p.r());
                let side = pick(rules::DETAIL_METAL, p.r());
                for k in 0..units as usize {
                    let [ux, uy] = from_u(u0 - run / 2. + a / 2. + k as f64 * (a + 0.25), v0);
                    p.add(
                        Part {
                            what: Use::Unit(fans as u8),
                            shape: Shape::Box,
                            x: ux,
                            y: uy,
                            a,
                            b: cell,
                            c,
                            s,
                            h,
                            rgb,
                            side,
                            top: 12.,
                        },
                        0.9,
                        0.2,
                        usize::MAX,
                        work,
                    )?;
                }
                plant.push([x, y]);
                let across = p.r() < 0.5;
                let u = to_u(mx, my);
                let dir = if u[usize::from(across)] - if across { v0 } else { u0 } >= 0. {
                    1.
                } else {
                    -1.
                };
                let len = 3. + p.r() * 8.;
                let wd = 0.4 + p.r() * 0.2;
                let start = if across { cell / 2. } else { run / 2. };
                let mid = start + len / 2.;
                let [dx, dy] = if across {
                    from_u(u0 + (p.r() - 0.5) * (run - wd), v0 + dir * mid)
                } else {
                    from_u(u0 + dir * mid, v0 + (p.r() - 0.5) * (cell - wd))
                };
                p.add(
                    Part {
                        what: Use::Duct,
                        shape: Shape::Box,
                        x: dx,
                        y: dy,
                        a: if across { wd } else { len },
                        b: if across { len } else { wd },
                        c,
                        s,
                        h: wd,
                        rgb: side,
                        side,
                        top: 3.,
                    },
                    0.5,
                    0.2,
                    from,
                    work,
                )?;
                break;
            }
        }
    }
    if area >= 500. && !tall || hall && area >= 300. {
        let pitch_u = 5. + p.r() * 4.;
        let pitch_v = 7. + p.r() * 3.;
        let len = 3. + p.r() * 3.;
        let cap = (area / 110.).floor().min(24.) as usize;
        let mut got = 0;
        let ux = (x1 - x0) / 2. + (y1 - y0) / 2.;
        let mut v = -ux;
        while v <= ux && got < cap {
            let mut u = -ux;
            while u <= ux && got < cap {
                work.take(1)?;
                let x = mx + c * u - s * v;
                let y = my + s * u + c * v;
                if p.add(
                    Part {
                        what: Use::Skylight,
                        shape: Shape::Skylight,
                        x,
                        y,
                        a: len,
                        b: 1.2,
                        c,
                        s,
                        h: 0.32,
                        rgb: rules::rgb(0x8d9091),
                        side: rules::rgb(0x8d9091),
                        top: 10.,
                    },
                    1.9,
                    1.2,
                    usize::MAX,
                    work,
                )? {
                    got += 1;
                }
                u += pitch_u + len;
            }
            v += pitch_v;
        }
    }
    let share = if rules::SOLAR_BIG.contains(&site.kind) {
        0.5
    } else if rules::SOLAR_MID.contains(&site.kind) {
        0.3
    } else {
        0.14
    };
    if area >= 120. && rules::hash(&format!("{}:solar", site.id)) < share {
        let max_rows = (1. + (area / 250.).floor()).min(6.) as usize;
        let depth = 1.6;
        let rgb = pick(rules::DETAIL_PANEL, p.r());
        let cell = |x, y, a| Part {
            what: Use::Solar,
            shape: Shape::Panel,
            x,
            y,
            a,
            b: depth,
            c: 1.,
            s: 0.,
            h: depth * (18. * std::f64::consts::PI / 180.).tan(),
            rgb,
            side: rules::rgb(0x8a8d90),
            top: 13.,
        };
        let mut made = 0;
        let mut rows = 0;
        let mut y = y0 + 0.9 + depth / 2.;
        while y <= y1 - 0.9 && rows < max_rows && made < 14 {
            let mut run = 0.;
            let mut from = 0.;
            let before = made;
            let mut x = x0 + 0.9;
            while x <= x1 - 0.9 {
                work.take(1)?;
                let one = cell(x + 0.5, y, 1.);
                if on_roof(site,contains,one,0.4,work)?
                    && !p.occupied(one, 0., work)?
                {
                    if run == 0. {
                        from = x;
                    }
                    run += 1.;
                    if run >= 12. {
                        if run >= 2.
                            && made < 14
                            && p.add(cell(from + run / 2., y, run), 0.4, 0.3, usize::MAX, work)?
                        {
                            made += 1;
                        }
                        run = 0.;
                    }
                } else {
                    if run >= 2.
                        && made < 14
                        && p.add(cell(from + run / 2., y, run), 0.4, 0.3, usize::MAX, work)?
                    {
                        made += 1;
                    }
                    run = 0.;
                }
                x += 1.;
            }
            if run >= 2.
                && made < 14
                && p.add(cell(from + run / 2., y, run), 0.4, 0.3, usize::MAX, work)?
            {
                made += 1;
            }
            if made > before {
                rows += 1;
            }
            y += 3.1;
        }
    }
    if area >= 90. {
        let count = ((1.5 + area / 200.) * (0.6 + p.r() * 0.8)).floor().min(12.) as usize;
        for _ in 0..count {
            for _ in 0..12 {
                let [x, y] = near(p.r(), p.r(), 0.95);
                let big = (hall || area > 700.) && p.r() < 0.5;
                let a = if big {
                    2. + p.r() * 1.6
                } else {
                    0.5 + p.r() * 0.9
                };
                let b = if big { 1.5 + p.r() } else { 0.5 + p.r() * 1.3 };
                let part = Part {
                    what: Use::Plant,
                    shape: Shape::Box,
                    x,
                    y,
                    a,
                    b,
                    c,
                    s,
                    h: if big {
                        1.2 + p.r() * 0.7
                    } else {
                        0.4 + p.r() * 0.7
                    },
                    rgb: pick(rules::DETAIL_METAL, p.r()),
                    side: pick(rules::DETAIL_METAL, p.r()),
                    top: top(0.),
                };
                if p.add(part, 0.9, 0.8, usize::MAX, work)? {
                    break;
                }
            }
        }
    }
    if area >= 90. {
        let count = (2. + (area / 90. * (0.5 + p.r())).floor()).min(20.) as usize;
        for _ in 0..count {
            let [x, y] = near(p.r(), p.r(), 0.95);
            let d = 0.2 + p.r() * 0.15;
            let part = Part {
                what: Use::Vent,
                shape: Shape::Box,
                x,
                y,
                a: d,
                b: d,
                c,
                s,
                h: 0.3 + p.r() * 0.4,
                rgb: pick(rules::DETAIL_STUB, p.r()),
                side: pick(rules::DETAIL_STUB, p.r()),
                top: top(0.),
            };
            p.add(part, 0.5, 0.3, usize::MAX, work)?;
        }
    }
    if !doors.is_empty() && !plant.is_empty() && area >= 400. {
        let rgb = pick(rules::DETAIL_SLAB, p.r());
        let material = top(0.);
        for [px, py] in plant.iter().copied() {
            let [du, dv] = to_u(doors[0][0], doors[0][1]);
            let [pu, pv] = to_u(px, py);
            for [ua, va, ub, vb] in [[du, dv, pu, dv], [pu, dv, pu, pv]] {
                let len = (ub - ua).hypot(vb - va);
                let steps = (len / 0.52).floor() as usize;
                for k in 1..steps {
                    work.take(1)?;
                    let [x, y] = from_u(
                        ua + (ub - ua) * k as f64 / steps as f64,
                        va + (vb - va) * k as f64 / steps as f64,
                    );
                    let mut colour = rgb;
                    for v in &mut colour {
                        *v *= 0.92 + 0.16 * p.r();
                    }
                    p.add(
                        Part {
                            what: Use::Path,
                            shape: Shape::Slab,
                            x,
                            y,
                            a: 0.5,
                            b: 0.5,
                            c,
                            s,
                            h: 0.05,
                            rgb: colour,
                            side: rgb,
                            top: material,
                        },
                        0.3,
                        0.01,
                        usize::MAX,
                        work,
                    )?;
                }
            }
        }
    }
    let placed = p.placed.capacity() * size_of::<Rect>();
    drop(p.placed);
    drop(doors);
    drop(plant);
    work.held -= placed + 8 * 16;
    Ok(p.parts)
}
#[allow(
    clippy::too_many_arguments,
    reason = "Actual Source part attributes and same paid output context"
)]
fn tri(
    out: &mut Output,
    p: [[f64; 3]; 3],
    want: [f64; 3],
    rgb: Rgb,
    fac: [[f64; 4]; 3],
    size: [f64; 2],
    origin: [f64; 2],
    work: &mut Work<'_>,
) -> Result<()> {
    let u = std::array::from_fn::<_, 3, _>(|i| p[1][i] - p[0][i]);
    let v = std::array::from_fn::<_, 3, _>(|i| p[2][i] - p[0][i]);
    let n = [
        u[1] * v[2] - u[2] * v[1],
        u[2] * v[0] - u[0] * v[2],
        u[0] * v[1] - u[1] * v[0],
    ];
    let flip = n.iter().zip(want).map(|(a, b)| a * b).sum::<f64>() < 0.;
    let start = out.vertices.len();
    out.raw_tri(p[0], p[1], p[2], [rgb; 3], want, 0., size, origin, work)?;
    let order = if flip { [0, 2, 1] } else { [0, 1, 2] };
    for (i, k) in order.into_iter().enumerate() {
        out.vertices[start + i].normal = [want[0] as f32, want[2] as f32, -want[1] as f32];
        out.attrs[start + i] = fac[k].map(|v| v as f32);
    }
    out.cut_last(work)
}
#[allow(clippy::too_many_arguments)]
fn quad(
    out: &mut Output,
    p: [[f64; 3]; 4],
    want: [f64; 3],
    rgb: Rgb,
    fac: [[f64; 4]; 4],
    size: [f64; 2],
    origin: [f64; 2],
    work: &mut Work<'_>,
) -> Result<()> {
    tri(
        out,
        [p[0], p[1], p[2]],
        want,
        rgb,
        [fac[0], fac[1], fac[2]],
        size,
        origin,
        work,
    )?;
    tri(
        out,
        [p[0], p[2], p[3]],
        want,
        rgb,
        [fac[0], fac[2], fac[3]],
        size,
        origin,
        work,
    )
}
pub(super) fn build(
    out: &mut Output,
    site: &Site<'_>,
    size: [f64; 2],
    origin: [f64; 2],
    ground: &dyn Fn(f64, f64) -> f64,
    work: &mut Work<'_>,
) -> Result<usize> {
    build_with_contains(out,site,size,origin,ground,None,&mut |_|{},work)
}
#[allow(clippy::too_many_arguments,reason="Same Source planner with an exact immutable IPR roof coverage callback")]
pub(super) fn build_with_contains(
    out:&mut Output,site:&Site<'_>,size:[f64;2],origin:[f64;2],ground:&dyn Fn(f64,f64)->f64,contains:Option<&dyn Fn(f64,f64)->bool>,piece:&mut dyn FnMut(Piece),work:&mut Work<'_>,
)->Result<usize>{
    let parts = plan(site,contains,work)?;
    let count = parts.len();
    for p in &parts {
        if p.what != Use::Path {
            piece(Piece { what: p.what, at: [p.x, p.y], axis: [p.c, p.s], size: [p.a, p.b, p.h], top: p.rgb, side: p.side });
        }
        let z0 = site.z;
        let at =
            |u: f64, v: f64, h: f64| [p.x + p.c * u - p.s * v, p.y + p.s * u + p.c * v, z0 + h];
        let wall = |p: [f64; 3]| [0., p[2] - ground(p[0], p[1]), 0., 5.];
        let hu = p.a / 2.;
        let hv = p.b / 2.;
        if matches!(p.shape, Shape::Panel) {
            let lo = 0.15;
            let hi = lo + p.h;
            let sw = at(-hu, -hv, lo);
            let se = at(hu, -hv, lo);
            let ne = at(hu, hv, hi);
            let nw = at(-hu, hv, hi);
            let tilt = 18. * std::f64::consts::PI / 180.;
            let up = p.b / tilt.cos();
            quad(
                out,
                [sw, se, ne, nw],
                [0., -tilt.sin(), tilt.cos()],
                p.rgb,
                [
                    [0., 0., 0., p.top],
                    [p.a, 0., 0., p.top],
                    [p.a, up, 0., p.top],
                    [0., up, 0., p.top],
                ],
                size,
                origin,
                work,
            )?;
            let back = [at(-hu, hv, 0.), at(hu, hv, 0.), ne, nw];
            quad(
                out,
                back,
                [0., 1., 0.],
                p.side,
                back.map(wall),
                size,
                origin,
                work,
            )?;
            let left = [at(-hu, -hv, 0.), at(-hu, hv, 0.), nw];
            tri(
                out,
                left,
                [-1., 0., 0.],
                p.side,
                left.map(wall),
                size,
                origin,
                work,
            )?;
            let right = [at(hu, hv, 0.), at(hu, -hv, 0.), ne];
            tri(
                out,
                right,
                [1., 0., 0.],
                p.side,
                right.map(wall),
                size,
                origin,
                work,
            )?;
            continue;
        }
        if !matches!(p.shape, Shape::Slab) {
            for (a, b, want) in [
                (at(-hu, -hv, 0.), at(hu, -hv, 0.), [p.s, -p.c, 0.]),
                (at(hu, -hv, 0.), at(hu, hv, 0.), [p.c, p.s, 0.]),
                (at(hu, hv, 0.), at(-hu, hv, 0.), [-p.s, p.c, 0.]),
                (at(-hu, hv, 0.), at(-hu, -hv, 0.), [-p.c, -p.s, 0.]),
            ] {
                let face = [a, b, [b[0], b[1], z0 + p.h], [a[0], a[1], z0 + p.h]];
                quad(out, face, want, p.side, face.map(wall), size, origin, work)?;
            }
        }
        let face = [
            at(-hu, -hv, p.h),
            at(hu, -hv, p.h),
            at(hu, hv, p.h),
            at(-hu, hv, p.h),
        ];
        let fac = if matches!(p.shape, Shape::Skylight) {
            [
                [0., 0., p.b, 10.],
                [1., 0., p.b, 10.],
                [1., 1., p.b, 10.],
                [0., 1., p.b, 10.],
            ]
        } else if p.top == 12. {
            [
                [0., 0., p.b, 12.],
                [p.a, 0., p.b, 12.],
                [p.a, p.b, p.b, 12.],
                [0., p.b, p.b, 12.],
            ]
        } else {
            face.map(|v| [0., v[2] - ground(v[0], v[1]), 0., p.top])
        };
        quad(out, face, [0., 0., 1.], p.rgb, fac, size, origin, work)?;
    }
    let held = parts.capacity() * size_of::<Part>();
    drop(parts);
    work.held -= held;
    Ok(count)
}
