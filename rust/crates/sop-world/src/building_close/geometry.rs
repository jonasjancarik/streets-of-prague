//! Source wall-space clipping. Original triangles remain the placement authority.
use super::{
    cell::{self, P, Shape, V},
    *,
};
use crate::building_stone::{
    self, FacadeVertex, Limits, PreparedFacade, SourceIdentity,
};
use glam::DVec3;
mod corner_plates;
mod kit;
mod balcony;
mod displays;
mod shop_front;
mod shopfront;
mod slope;
pub(super) use shopfront::closing;
#[cfg(test)]
pub(super) use shopfront::{WIDTHS, tests::samples};
pub(super) mod blocks;

/// Authored flight: render X/Z are map X/-Y; Y is absolute elevation.
#[derive(Clone, Copy, Debug)]
pub struct Step {
    pub authored: [f32; 8],
}
impl Step {
    // streetFacades.ts receives a Float32Array even when the authored mesh
    // uses doubles. Its two projections are independent after rounding.
    pub fn contains(&self, x: f64, map_y: f64) -> bool {
        let [ax, az, bx, bz, ox, oz, _, _] = self.authored.map(f64::from);
        let (ay, by, oy) = (-az, -bz, -oz);
        let (px, py) = (x - ax, map_y - ay);
        let (ux, uy) = (bx - ax, by - ay);
        let along = (px * ux + py * uy) / (ux * ux + uy * uy);
        if !(0. ..=1.).contains(&along) {
            return false;
        }
        let out = (px * ox + py * oy) / (ox * ox + oy * oy);
        if !(0. ..=1.).contains(&out) {
            return false;
        }
        // Only cells populated by addFlights can return this flight. On an
        // almost orthogonal rounded basis the projections alone may extend
        // just across the edge of a two-metre bucket.
        let indexed = |v: f64, a: f64, b: f64, offset: f64| {
            let cell = |p: f64| (p / 2.).floor();
            let low = a.min(b) + offset.min(0.);
            let high = a.max(b) + offset.max(0.);
            (cell(low)..=cell(high)).contains(&cell(v))
        };
        indexed(x, ax, bx, ox) && indexed(map_y, ay, by, oy)
    }
}

#[test]
fn andel_doorstep_uses_source_sidecar_at_the_pavement_edge() {
    // Deployed beta [51,57], wall 3939 ordinal 1. Reference values from
    // ce295e034 addFlights + stepAt, including map Y versus render Z.
    let step = Step { authored: [
        -4474.303205434071_f64, -1272.4005248214207, -4474.668478327747,
        -1274.5745758393653, -0.5719829328150036, 0.09610163665800397,
        16.53721800607738, 16.95206175607738,
    ].map(|v| v as f32) };
    assert!(step.contains(-4474.966512310134, 1272.8479349782324));
    assert!(!step.contains(-4474.967512310134, 1272.8479349782324));
    assert!(!step.contains(-4475.309501878413, 1274.5195668755948));
    assert!(step.contains(-4475.309501878413 + 0.3, 1274.396698096524));
    assert!(step.contains(-4475.286517902917 + 0.3, 1274.5195668755948));
    assert!(!Step { authored: [0.; 8] }.contains(0., 0.));
}
/// What a front leaves out so that a very long or very rich wall still fits its
/// memory: each step also leaves out what the ones before it do.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Cut {
    Full,
    /// Without the stains of downpipes and the small things fixed to the wall.
    Bare,
    /// The older, lighter cells above the ground floor.
    Light,
    /// The upper floors only drawn, as from far off.
    Drawn,
}
impl Cut {
    pub fn next(self) -> Option<Self> {
        match self {
            Cut::Full => Some(Cut::Bare),
            Cut::Bare => Some(Cut::Light),
            Cut::Light => Some(Cut::Drawn),
            Cut::Drawn => None,
        }
    }
    /// The lighter form to try after this error, if the wall's size can be to blame.
    pub fn after(self, error: &anyhow::Error) -> Option<Self> {
        if error.is::<SourceNone>() { None } else { self.next() }
    }
}
pub struct Prepared {
    pub cut: Cut,
    pub(super) opposite_doors: Vec<[f32; 3]>,
    pub shop_mounts:Vec<displays::ShopMount>,
    pub key: Key,
    pub source: Arc<Source>,
    pub facade: PreparedFacade,
    pub steps: Vec<Step>,
    pub work: usize,
    pub peak_bytes: usize,
    flight_faces: Vec<(u32, [[f64; 3]; 3])>,
    flight_draws: Vec<([Vertex; 3], [FacadeVertex; 3])>,
    flight_feet: Vec<(u32, [f64; 8])>,
    board_faces: Vec<BoardFace>,
}
struct BoardFace {
    ordinal: u32,
    world: [[f64; 3]; 3],
    draw: [Vertex; 3],
    attributes: [FacadeVertex; 3],
}
struct Output {
    fields: [Vec<f32>; 12],
    meter: Meter,
    flight_faces: Vec<(u32, [[f64; 3]; 3])>,
    flight_draws: Vec<([Vertex; 3], [FacadeVertex; 3])>,
    flight_feet: Vec<(u32, [f64; 8])>,
    flight_tag: Option<u32>,
    board_tag: Option<(u32, [f32; 3])>,
    board_faces: Vec<BoardFace>,
    /// Where the heights of what is being written land on the wall.
    bend: slope::Bend,
    /// The pavement along the wall and the wall's width.
    foot: (Vec<f32>, f64),
}
impl Output {
    fn new(scratch: usize, limit: usize) -> Self {
        Self {
            fields: std::array::from_fn(|_| Vec::new()),
            flight_faces: Vec::new(),
            flight_draws: Vec::new(),
            flight_feet: Vec::new(),
            flight_tag: None,
            board_tag: None,
            board_faces: Vec::new(),
            bend: slope::Bend::None,
            foot: (Vec::new(), 0.),
            meter: Meter {
                limit,
                work: 0,
                output_bytes: 0,
                scratch,
            },
        }
    }
    #[allow(
        clippy::too_many_arguments,
        reason = "Source authored wall-space contract and explicit ownership inputs"
    )]
    fn emit(
        &mut self,
        src: &[InputVertex; 3],
        poly: &[P],
        layer: i32,
        ao: f64,
        kind: i32,
        paint: Option<[f64; 3]>,
        finish: Option<f64>,
        bay: f64,
    ) -> Result<()> {
        self.meter.tick(poly.len() + 3)?;
        let a = src[0].facade;
        let b = src[1].facade;
        let c = src[2].facade;
        let av = [f64::from(a[0]), f64::from(a[1])];
        let uv = [
            (f64::from(b[0]) - f64::from(a[0])),
            (f64::from(b[1]) - f64::from(a[1])),
        ];
        let vv = [
            (f64::from(c[0]) - f64::from(a[0])),
            (f64::from(c[1]) - f64::from(a[1])),
        ];
        let det = cell::cross(uv, vv);
        ensure!(det.abs() >= 1e-6, "close singular source triangle");
        let bend = self.bend;
        // The foot of a flight of steps goes on into a pavement that falls away in front of it.
        let sunk = if self.flight_tag.is_some() && !self.foot.0.is_empty() { 0.14 } else { 0. };
        let mut points = poly.iter().map(|p| P { y: bend.up(p.y) - if p.y < 0.005 { sunk } else { 0. }, ..*p }).collect::<Vec<_>>();
        let bounds = [
            av,
            [f64::from(b[0]), f64::from(b[1])],
            [f64::from(c[0]), f64::from(c[1])],
        ];
        for j in 0..3 {
            points = clip(&points, bounds[j], bounds[(j + 1) % 3], det.signum());
            self.meter.tick(points.len())?;
            if points.len() < 3 {
                return Ok(());
            }
        }
        let x = DVec3::from_array(src[0].vertex.position.map(f64::from));
        let u = DVec3::from_array(src[1].vertex.position.map(f64::from)) - x;
        let v = DVec3::from_array(src[2].vertex.position.map(f64::from)) - x;
        let n = u.cross(v).normalize();
        // A shared wall can contain the neighbour's reverse-facing triangles.
        // Clipping the same board to both sides would merge two stands nearly
        // two metres apart into one collider. Keep the pavement side only.
        if let Some((_, outward)) = self.board_tag
            && n.dot(DVec3::from_array(outward.map(f64::from))) < 0.
        {
            return Ok(());
        }
        let place = |p: P| {
            let dx = [p.x - av[0], p.y - av[1]];
            let a = cell::cross(dx, vv) / det;
            let b = cell::cross(uv, dx) / det;
            (x + u * a + v * b + n * p.z, a, b)
        };
        for i in 1..points.len() - 1 {
            let mut p = [points[0], points[i], points[i + 1]];
            if det < 0. {
                p.reverse();
            }
            let q = p.map(place);
            let normal = (q[1].0 - q[0].0).cross(q[2].0 - q[0].0);
            if normal.length_squared() < 1e-14 {
                continue;
            }
            let normal = normal.normalize();
            if let Some(tag) = self.flight_tag {
                ensure!(
                    self.flight_faces.len() < 8192,
                    "complete Source stair emitter bound"
                );
                self.flight_faces.push((tag, q.map(|p| p.0.to_array())));
            }
            ensure!(
                self.fields[0].len() / 3 + self.board_faces.len() * 3 + 3 <= VERTICES,
                "close complete vertex cap"
            );
            self.meter.bytes(if self.board_tag.is_some() {
                size_of::<BoardFace>()
            } else {
                3 * 72
            })?;
            for (j, p) in p.into_iter().enumerate() {
                let (world, u, v) = q[j];
                self.fields[0].extend(world.to_array().map(|n| n as f32));
                self.fields[1].extend(normal.to_array().map(|n| n as f32));
                self.fields[2].extend(
                    p.uv.map(|[u, v]| [u, v, 0.])
                        .or(paint)
                        .unwrap_or_else(|| {
                            std::array::from_fn(|k| {
                                let a = f64::from(src[0].vertex.color[k]);
                                a + u
                                    * (f64::from(src[1].vertex.color[k])
                                        - f64::from(src[0].vertex.color[k]))
                                    + v * (f64::from(src[2].vertex.color[k])
                                        - f64::from(src[0].vertex.color[k]))
                            })
                        })
                        .map(|n| n as f32),
                );
                let along = p.word.map_or(p.x, |word| {
                    (p.x / bay).floor() * bay + bay * (0.5 - (word - 0.5) / 1.55)
                });
                let mut height = bend.down(p.y);
                // Bare wall and stone weather by their height over the pavement.
                if height < slope::FOOT && (layer < 0 || layer >= 200 || matches!(kind, 3 | 4)) {
                    let (y, drop) = if matches!(bend, slope::Bend::Door { .. }) { (p.y, 0.) } else { (height, bend.drop()) };
                    height = slope::weathered(y, height_along(&self.foot.0, p.x, self.foot.1) - drop);
                }
                self.fields[3].extend([along as f32, height as f32, a[2], a[3]]);
                self.fields[4].push(
                    (f64::from(src[0].sky)
                        + u * (f64::from(src[1].sky) - f64::from(src[0].sky))
                        + v * (f64::from(src[2].sky) - f64::from(src[0].sky)))
                        as f32,
                );
                let fascia = kind == 13;
                let value = if fascia && p.uv.is_none() {
                    finish.unwrap_or(0.) + 0.04 + 0.92 * p.light
                } else {
                    finish.unwrap_or(p.z)
                };
                let (layer, value) = p.code.map_or((f64::from(layer), value), |c| blocks::relief::turn(kind, c, n).into());
                self.fields[5].extend([
                    layer as f32,
                    if fascia || kind == 11 {
                        ao
                    } else {
                        ao * p.light
                    } as f32,
                    kind as f32,
                    value as f32,
                ]);
            }
            if self.flight_tag.is_some() || self.board_tag.is_some() {
                let first = self.fields[0].len() / 3 - 3;
                let vertices = std::array::from_fn(|j| {
                    let i = first + j;
                    Vertex {
                        position: self.fields[0][i * 3..i * 3 + 3].try_into().unwrap(),
                        normal: self.fields[1][i * 3..i * 3 + 3].try_into().unwrap(),
                        color: self.fields[2][i * 3..i * 3 + 3].try_into().unwrap(),
                        uv: [0.; 2],
                    }
                });
                let attrs = std::array::from_fn(|j| {
                    let i = first + j;
                    FacadeVertex {
                        facade: self.fields[3][i * 4..i * 4 + 4].try_into().unwrap(),
                        detail: self.fields[5][i * 4..i * 4 + 4].try_into().unwrap(),
                        sky: self.fields[4][i],
                    }
                });
                if let Some((ordinal, _)) = self.board_tag {
                    self.meter.tick(self.board_faces.len())?;
                    ensure!(
                        self.board_faces
                            .iter()
                            .filter(|f| f.ordinal == ordinal)
                            .count()
                            < super::BOARD_TRIANGLES,
                        "complete Source board emitter cap"
                    );
                    self.board_faces.push(BoardFace {
                        ordinal,
                        world: q.map(|p| p.0.to_array()),
                        draw: vertices,
                        attributes: attrs,
                    });
                    for (field, width) in self.fields[..6].iter_mut().zip([3, 3, 3, 4, 1, 4]) {
                        field.truncate(field.len() - 3 * width);
                    }
                } else {
                    self.flight_draws.push((vertices, attrs));
                }
            }
        }
        Ok(())
    }
    fn sidecar(&mut self, field: usize, words: &[f32]) -> Result<()> {
        self.meter.bytes(words.len() * 4)?;
        self.fields[field].extend_from_slice(words);
        Ok(())
    }
}
#[test]
fn ujezd_chalkboard_is_only_clipped_to_the_street_side() -> Result<()> {
    // At Újezd, tile 51_61 wall 658 also includes two triangles from
    // the next building facing back into the café. Both share its UVs.
    let at = |x: f32, y: f32| InputVertex {
        vertex: Vertex {
            position: [-x, y, 0.],
            normal: [0., 0., 1.],
            color: [0.5; 3],
            uv: [0.; 2],
        },
        facade: [x, y, 3., 2.],
        sky: 1.,
    };
    let (a, b, c, d) = (at(0., -0.5), at(3., -0.5), at(3., 1.5), at(0., 1.5));
    let faces = kit::chalkboard(1.5, 0.95, [0.2; 3], 0);
    let mut out = Output::new(0, PREPARATION_BYTES);
    out.board_tag = Some((0, [0., 0., 1.]));
    for src in [[a, c, b], [a, d, c], [a, b, c], [a, c, d]] {
        for f in &faces {
            out.emit(&src, &f.points, 0, f.ao, f.kind, f.paint, f.finish, 3.)?;
        }
    }
    let points = out.board_faces.iter().flat_map(|f| f.world).collect::<Vec<_>>();
    assert!(!points.is_empty());
    assert!(points.iter().all(|p| (0.8..1.1).contains(&p[2])));
    // Both halves of the clipped board survive the diagonal.
    assert!(points.iter().any(|p| p[0] < -1.7));
    assert!(points.iter().any(|p| p[0] > -1.3));
    Ok(())
}

fn clip(poly: &[P], a: V, b: V, sign: f64) -> Vec<P> {
    if poly.is_empty() {
        return Vec::new();
    }
    let mut out = Vec::with_capacity(poly.len() + 1);
    let mut last = *poly.last().unwrap();
    let edge = [b[0] - a[0], b[1] - a[1]];
    let distance = |p: P| sign * cell::cross(edge, [p.x - a[0], p.y - a[1]]);
    let mut d0 = distance(last);
    for &p in poly {
        let d = distance(p);
        if (d >= 0.) != (d0 >= 0.) {
            let t = d0 / (d0 - d);
            out.push(P {
                x: last.x + (p.x - last.x) * t,
                y: last.y + (p.y - last.y) * t,
                z: last.z + (p.z - last.z) * t,
                light: last.light + (p.light - last.light) * t,
                word: last.word.zip(p.word).map(|(a, b)| a + (b - a) * t),
                uv: last.uv.zip(p.uv).map(|(a, b)| [0, 1].map(|k| a[k] + (b[k] - a[k]) * t)),
                code: last.code.zip(p.code).map(|(a, b)| [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t]),
            });
        }
        if d >= 0. {
            out.push(p);
        }
        last = p;
        d0 = d;
    }
    out
}
fn on_wall(w: &Wall, x: f64, y: f64) -> bool {
    w.input.as_chunks::<3>().0.iter().any(|t| {
        let p = t.map(|v| [f64::from(v.facade[0]), f64::from(v.facade[1])]);
        let c = std::array::from_fn::<_, 3, _>(|i| {
            cell::cross(
                [p[(i + 1) % 3][0] - p[i][0], p[(i + 1) % 3][1] - p[i][1]],
                [x - p[i][0], y - p[i][1]],
            )
        });
        c.iter().all(|v| *v >= -0.00001) || c.iter().all(|v| *v <= 0.00001)
    })
}
fn world_at(w: &Wall, x: f64, y: f64) -> Option<DVec3> {
    for t in w.input.as_chunks::<3>().0 {
        let a = t[0].facade.map(f64::from);
        let b = t[1].facade.map(f64::from);
        let c = t[2].facade.map(f64::from);
        let u = [b[0] - a[0], b[1] - a[1]];
        let v = [c[0] - a[0], c[1] - a[1]];
        let det = cell::cross(u, v);
        if det.abs() < 1e-6 {
            continue;
        }
        let p = [x - a[0], y - a[1]];
        let s = cell::cross(p, v) / det;
        let r = cell::cross(u, p) / det;
        if s < -1e-5 || r < -1e-5 || s + r > 1.00001 {
            continue;
        }
        let a = DVec3::from_array(t[0].vertex.position.map(f64::from));
        return Some(
            a + (DVec3::from_array(t[1].vertex.position.map(f64::from)) - a) * s
                + (DVec3::from_array(t[2].vertex.position.map(f64::from)) - a) * r,
        );
    }
    None
}
fn fits(w: &Wall, layer: usize, j: usize, bottom: f64, h: f64, bay: f64) -> bool {
    let t = tables();
    let mw = bay.min(t.f_street_width[layer]);
    let start = j as f64 * bay + (bay - mw) * 0.5;
    t.openings[layer].iter().all(|r| {
        let lo = start + r[0] / 256. * mw - 0.045;
        let hi = start + r[2] / 256. * mw + 0.045;
        let peak = t.caps[layer].iter().fold(r[1], |y, p| y.min(p[1]));
        let sill = bottom + (1. - r[3] / 512.) * h - 0.035;
        let head = bottom + (1. - peak / 512.) * h + 0.055;
        [lo, (lo + hi) * 0.5, hi].into_iter().all(|x| {
            on_wall(w, x, sill) && on_wall(w, x, head) && on_wall(w, x, (sill + head) * 0.5)
        })
    })
}
fn color(hex: u32) -> [f64; 3] {
    [16, 8, 0].map(|s| {
        let n = f64::from((hex >> s) & 255) / 255.;
        if n <= 0.04045 {
            n / 12.92
        } else {
            ((n + 0.055) / 1.055).powf(2.4)
        }
    })
}
const FINISHES: [[u32; 2]; 6] = [
    [0x415750, 0xe8d4ad],
    [0x624343, 0xa85343],
    [0x455263, 0xd8cbb3],
    [0x76573e, 0xb99a70],
    [0x444545, 0x819381],
    [0x4a6062, 0xdbcbac],
];
const WALL_PAINT: [u32; 8] = [
    0xe6e6e0, 0x3b3e3d, 0xd9d9d2, 0xb3271e, 0x6e4a33, 0x3f6a2c, 0xc8283a, 0xe9e3da,
];

pub fn prepare(source: Arc<Source>, key: Key) -> Result<Prepared> {
    prepare_fitting(source, key, PREPARATION_BYTES, &|| false)
}
/// The richest form of a front that fits into `limit`.
pub(crate) fn prepare_fitting(source: Arc<Source>, key: Key, limit: usize, cancelled: &impl Fn() -> bool) -> Result<Prepared> {
    let mut cut = Cut::Full;
    loop {
        match prepare_limited(source.clone(), key.clone(), limit, cancelled, &[], cut) {
            Err(e) if !cancelled() => cut = cut.after(&e).ok_or(e)?,
            done => return done,
        }
    }
}
/// Whether a façade number stands for a house with its own set of blocks.
pub(super) fn authored(facade: f64) -> bool {
    blocks::set_for(facade).is_some()
}
pub(crate) fn prepare_limited(
    source: Arc<Source>,
    key: Key,
    limit: usize,
    cancelled: &impl Fn() -> bool,
    prints: &[signs::Print],
    cut: Cut,
) -> Result<Prepared> {
    ensure!(
        limit.saturating_sub(source.bytes) <= PREPARATION_BYTES
            && limit <= crate::tile_job::physics_budget::WORKER_BYTES && !cancelled(),
        "close bounded producer phase/cancellation"
    );
    ensure!(
        source.digest == key.digest && source.tile == key.ticket.tile,
        "close source ticket/digest"
    );
    let (ordinal,w) = source
        .walls
        .iter().enumerate()
        .find(|(_,w)| w.id == key.wall)
        .context("close group absent")?;
    ensure!(
        w.input.len().is_multiple_of(3) && !w.input.is_empty(),
        "close complete input"
    );
    let f = w.input[0].facade.map(f64::from);
    let style = f[3].floor() as usize;
    ensure!(style <= 4, "Source facade style domain");
    let look = (((f[3] - style as f64) * 32768.).floor() as usize) % 16;
    let interwar = look == 13;
    let width = f[2] % 1024.;
    let pitch = if interwar {
        tables().f_mod[13]
    } else {
        tables().f_bay[style]
    };
    let bays = (width / pitch + 0.5).floor() as usize;
    ensure!(bays > 0 && bays <= 320, "Source bays");
    let bay = width / bays as f64;
    let seed = ((f[3] - style as f64) * 32768.).floor() % 997.;
    let ground = tables().f_ground[style];
    let storey = tables().f_storey[style]
        * (0.8 + (((f[3] - style as f64) * 1024.).floor() % 32.) * 0.45 / 31.);
    let mut stalls=Vec::new();
    let mut displays = BTreeMap::<usize, (i32, i32)>::new();
    let mut named = BTreeMap::<usize, shopfront::Mapped>::new();
    if bay >= 1.8 {
        for &[u, stock, word] in &w.shops {
            let j = (f64::from(u) / bay).floor() as i32;
            let neighbour = if f64::from(u) / bay - f64::from(j) > 0.5 {
                1
            } else {
                -1
            };
            for k in [j, j + neighbour, j - neighbour] {
                if k < 0
                    || k as usize >= bays
                    || ((f64::from(k) + 0.5) * bay - f64::from(u)).abs() > 4.
                    || displays.contains_key(&(k as usize))
                {
                    continue;
                }
                let layer = module(f[3], k as usize, 0, bays);
                if tables().f_door.contains(&layer) && !tables().shopfronts.contains(&layer) {
                    continue;
                }
                let (trade,shop,name)=signs::resolve(prints,word as i32);
                // Two corner shops in five put their fruit outside like a greengrocer.
                if matches!(trade,2|32)||trade==16&&shop%5<2{stalls.push((k as usize,trade));}
                displays.insert(k as usize, (stock as i32, trade));
                named.insert(k as usize, shopfront::Mapped { stock: stock as i32, word: trade, shop, name, noodles: signs::noodles(word as i32) });
                break;
            }
        }
    }
    let claimed = shopfront::claims(&named, bays, |j| {
        let layer = module(f[3], j, 0, bays);
        !cell::house_door(layer) && !(tables().f_door.contains(&layer) && !tables().shopfronts.contains(&layer))
            && fits(w, layer, j, 0., ground, bay)
    });
    let module_at = |j: usize, row: usize| {
        if row == 0 && claimed.contains(&j) {
            if pick(seed, j as f64, 19.) < 0.5 {
                58
            } else {
                66
            }
        } else {
            let layer = module(f[3], j, row, bays);
            let look = look.min(13);
            // Nobody opens a shop a storey above the street.
            if row == 0 && style < 3 && look != 4 && tables().shopfronts.contains(&layer) && w.pavement((j as f64 + 0.5) * bay, width) < -1.7 {
                tables().f_elevation[look * 10 + 8]
            } else {
                layer
            }
        }
    };
    let mut out = Output::new(source.bytes + size_of::<Output>() + 64 * 1024, limit);
    out.foot = (w.foot.clone(), width);
    let mut shapes = BTreeMap::<usize, Shape>::new();
    let mut eligibility = BTreeMap::new();
    let mut modeled = false;
    // Utility doors, mounted labels, and downpipes share the same Source masks.
    let auxiliaries = kit::wall(w, width, bay, bays, ground, storey, style, seed, &module_at)?;
    let row = shopfront::Row { wall: w, width, bay, bays, ground, floor: 0., style, interwar, seed, busy: &auxiliaries.busy };
    let fronts = shopfront::plan(&row, &named, &module_at, &mut out.meter)?;
    let shop_mounts=displays::shop_mounts(w,bay,bays,width,ground,seed,auxiliaries.pipe,&stalls,&fronts.doors,&module_at,&mut out.meter)?;
    out.fronts(w, &fronts.whole)?;
    let set = blocks::set_for(f[3]);
    let slope = slope::Slope::new(w, width, bay, bays, ground, seed, &fronts, slope::stoop(style, f[2], seed), &auxiliaries.busy, &module_at);
    let mut front = Vec::new();
    if (style <= 2 || set.is_some()) && cut < Cut::Drawn {
        let mut wall = blocks::Front::new(w, width, bay, bays, ground, storey, seed);
        wall.cellars.extend(slope.cellars.iter().map(|c| c.1));
        if let Some(set) = set {
            front = blocks::front(set, &wall, &module_at);
            blocks::relief::tag(&mut front, 0);
            if cut == Cut::Full {
                front.extend(blocks::damp(set, style, &wall, &module_at, auxiliaries.pipe));
            }
        }
        if cut == Cut::Full && style <= 2 {
            front.extend(blocks::fixtures(&wall, &module_at, set.map_or(0.03, blocks::Set::proud)));
        }
    }
    let mut cells = BTreeMap::<(usize, usize), Option<Vec<kit::Face>>>::new();
    for src in w.input.as_chunks::<3>().0 {
        ensure!(!cancelled(), "close Source triangle preparation cancelled");
        let minx = src
            .iter()
            .map(|v| f64::from(v.facade[0]))
            .fold(f64::INFINITY, f64::min);
        let maxx = src
            .iter()
            .map(|v| f64::from(v.facade[0]))
            .fold(f64::NEG_INFINITY, f64::max);
        let miny = src
            .iter()
            .map(|v| f64::from(v.facade[1]))
            .fold(f64::INFINITY, f64::min);
        let maxy = src
            .iter()
            .map(|v| f64::from(v.facade[1]))
            .fold(f64::NEG_INFINITY, f64::max);
        let floors = fronts.parts.iter().flat_map(|(part, floor)| fronts.faces[part.clone()].iter().map(move |f| (f, slope::Bend::Floor(*floor))));
        for (face, bend) in auxiliaries.faces.iter().map(|f| (f, slope::Bend::None)).chain(floors) {
            out.bend = bend;
            out.emit(
                src,
                &face.points,
                face.layer,
                face.ao,
                face.kind,
                face.paint,
                face.finish,
                bay,
            )?;
        }
        for board in &fronts.boards {
            out.bend = slope::Bend::Floor(w.pavement(board.x, width));
            out.board_tag = Some((board.bay as u32, w.normal));
            for face in shopfront::chalkboard(board) {
                out.emit(src, &face.points, 0, face.ao, face.kind, face.paint, face.finish, bay)?;
            }
            out.board_tag = None;
        }
        out.bend = slope::Bend::None;
        for (j, o) in &slope.cellars {
            let mut faces = blocks::ground::cellar(set.map(blocks::Set::ground), *o, *j, seed);
            blocks::relief::tag(&mut faces, 0);
            for face in faces.iter().filter(|f| f.reaches([minx, miny, maxx, maxy])) {
                out.emit(src, &face.points, face.layer, face.ao, face.kind, face.paint, face.finish, bay)?;
            }
        }
        for face in &front {
            out.meter.tick(1)?;
            // A portal goes down with its door.
            out.bend = slope.bend_of(&face.points, bay, ground, &module_at);
            if out.bend != slope::Bend::None {
                out.emit(src, &face.points, face.layer, face.ao, face.kind, face.paint, face.finish, bay)?;
                continue;
            }
            if !face.reaches([minx, miny, maxx, maxy]) {
                continue;
            }
            out.emit(src, &face.points, face.layer, face.ao, face.kind, face.paint, face.finish, bay)?;
        }
        out.bend = slope::Bend::None;
        let band = |out: &mut Output, [minx, maxx]: V, lo: f64, hi: f64, layer: i32, paint: Option<[f64; 3]>| -> Result<()> {
            if hi > lo {
                out.emit(
                    src,
                    &[
                        P::new(minx, lo, 0.),
                        P::new(maxx, lo, 0.),
                        P::new(maxx, hi, 0.),
                    ],
                    layer,
                    1.,
                    if style == 3 || layer >= 200 { 0 } else { 1 },
                    paint,
                    None,
                    bay,
                )?;
                out.emit(
                    src,
                    &[
                        P::new(minx, lo, 0.),
                        P::new(maxx, hi, 0.),
                        P::new(minx, hi, 0.),
                    ],
                    layer,
                    1.,
                    if style == 3 || layer >= 200 { 0 } else { 1 },
                    paint,
                    None,
                    bay,
                )?;
            }
            Ok(())
        };
        for [l, b, r, t] in slope.base([minx, maxx], miny) {
            for x in slope::paces(l, r) {
                // Rough render, or the coat of a modelled front: a wall picture would stretch
                // in waves along a falling pavement.
                let (layer, paint) = if set.is_some() { (200, None) } else { (206, Some(color(0xb0aa9e))) };
                band(&mut out, x, b, t.min(maxy), layer, paint)?;
            }
        }
        let upper_rows = if style == 3 {
            12
        } else if interwar {
            8
        } else if set.is_some() {
            blocks::MAX_ROWS
        } else {
            3
        };
        band(
            &mut out,
            [minx, maxx],
            (ground + upper_rows as f64 * storey).max(miny),
            maxy,
            -1,
            None,
        )?;
        for row in 0..=upper_rows {
            let bottom = if row > 0 {
                ground + (row - 1) as f64 * storey
            } else {
                0.
            };
            let h = if row > 0 { storey } else { ground };
            if bottom + if row == 0 { slope.lowest() } else { 0. } >= maxy || bottom + h <= miny {
                continue;
            }
            for j in ((minx / bay).floor().max(0.) as usize)
                ..bays.min((maxx / bay).ceil().max(0.) as usize)
            {
                if row == 0 && fronts.covers(j) {
                    modeled = true;
                    continue;
                }
                out.bend = slope.doors.get(&j).copied().filter(|_| row == 0).unwrap_or_default();
                let bend = out.bend;
                let layer = module_at(j, row);
                let fits = *eligibility
                    .entry((j, row))
                    .or_insert_with(|| fits(w, layer, j, bottom, h, bay));
                if let Some(set) = set.filter(|_| fits && if row > 0 { cut < Cut::Light } else { blocks::ground::takes(layer, h) }) {
                    let faces = cells
                        .entry((layer, row))
                        .or_insert_with(|| {
                            let mut faces = if row > 0 {
                                blocks::cell(set, layer, row, bay, h)?
                            } else {
                                blocks::ground::faces(&set.ground(), layer, bay, h).0
                            };
                            blocks::relief::tag(&mut faces, blocks::relief::list(set, style, layer, row, h));
                            Some(faces)
                        });
                    if let Some(faces) = faces {
                        let mut windows = if row > 0 {
                            blocks::window(set, layer, row, j, bay, h, seed)
                        } else {
                            blocks::ground::window(&set.ground(), layer, j, bay, h, seed)
                        };
                        blocks::relief::tag(&mut windows, blocks::relief::list(set, style, layer, row, h));
                        let extras = kit::bay(
                            // The sets have flower boxes of their own.
                            layer, j, row, bay, h, if row == 1 { 2 } else { style }, seed, false,
                            false, None, -1, &[color(0); 2],
                        )?;
                        let x = j as f64 * bay;
                        for (face, x) in faces
                            .iter()
                            .chain(&windows)
                            .map(|f| (f, x))
                            .chain(extras.iter().map(|f| (f, 0.)))
                        {
                            out.meter.tick(1)?;
                            let p = face.points.iter().map(|p| p.shifted(x, bottom)).collect::<Vec<_>>();
                            if !kit::Face::spans(&p, [minx, miny, maxx, maxy]) {
                                continue;
                            }
                            out.emit(src, &p, layer as i32, face.ao, face.kind, face.paint, face.finish, bay)?;
                        }
                        modeled = true;
                        continue;
                    }
                }
                if !fits || (row > 0 && cut == Cut::Drawn) || (row > 3 && layer != 113 && !cell::is_loggia(layer)) {
                    // Source keeps high loggias, but plain windows above row3
                    // and clipped cells use masonry/infill in the new families.
                    // Where no picture fits, the wall is plain plaster, or the coat of a panel block.
                    let cover = if fits { layer as i32 } else if style == 3 { 212 } else { 200 };
                    let lo = j as f64 * bay;
                    let hi = lo + bay;
                    let top = bottom + h;
                    out.emit(
                        src,
                        &[
                            P::new(lo, bottom, 0.),
                            P::new(hi, bottom, 0.),
                            P::new(hi, top, 0.),
                        ],
                        cover,
                        1.,
                        0,
                        None,
                        None,
                        bay,
                    )?;
                    out.emit(
                        src,
                        &[
                            P::new(lo, bottom, 0.),
                            P::new(hi, top, 0.),
                            P::new(lo, top, 0.),
                        ],
                        cover,
                        1.,
                        0,
                        None,
                        None,
                        bay,
                    )?;
                    continue;
                }
                let shop = row == 0 && tables().shopfronts.contains(&layer);
                let group = j / 2;
                let finish =
                    FINISHES[(pick(seed, group as f64, 12.) * 6.).floor() as usize].map(color);
                let awning = shop && pick(seed, group as f64, 13.) < 0.36;
                let mapped = if row == 0 {
                    displays.get(&j).copied()
                } else {
                    None
                };
                let other = if j.is_multiple_of(2) { j + 1 } else { j - 1 };
                let sign = shop
                    && mapped.map_or_else(
                        || {
                            !displays.contains_key(&other)
                                && (j.is_multiple_of(2)
                                    || !tables().shopfronts.contains(&module_at(j - 1, 0)))
                        },
                        |m| m.1 >= 0,
                    );
                let room=mapped.or_else(||if shop{displays.get(&other).copied()}else{None});
                let any=(pick(seed,group as f64,9.)*20.).floor() as usize;
                let stock=match room{
                    Some((id,_)) if id>=0=>id as usize,
                    Some(_) if any==14=>15,
                    _=>any,
                };
                let trade=mapped.map_or_else(||tables().stock_signs[stock],|m|m.1);
                let furnishing = pick(seed, j as f64, 20. + row as f64);
                let shape_key = layer * 4 + usize::from(row > 0) * 2 + usize::from(awning);
                if let std::collections::btree_map::Entry::Vacant(e) = shapes.entry(shape_key) {
                    ensure!(
                        out.meter.scratch
                            + out.meter.output_bytes * 2
                            + 2 * 8192 * size_of::<cell::Tri>()
                            <= limit,
                        "close authored cell allocation phase"
                    );
                    let shape = cell::shape(
                        layer,
                        bay,
                        h,
                        bay.min(tables().f_street_width[layer]),
                        row > 0,
                        style,
                        awning,
                    )?;
                    out.meter.tick(shape.tris.len() * 3)?;
                    out.meter.scratch += shape.tris.capacity() * size_of::<cell::Tri>();
                    ensure!(
                        out.meter.scratch + out.meter.output_bytes * 2 <= limit,
                        "Source shape cache same64MiB"
                    );
                    e.insert(shape);
                }
                let shade = set.filter(|_| !shop && row == 0).map_or(0, |set| blocks::relief::list(set, style, layer, row, h));
                let level = row == 0 && slope.level.contains(&j);
                let plate = slope::portal(layer, bay, h).filter(|_| row == 0 && cell::house_door(layer) && bend != slope::Bend::None);
                for tri in &shapes[&shape_key].tris {
                    out.meter.tick(1)?;
                    if level && tri.flight.is_some() {
                        continue;
                    }
                    // The bells beside the door hang at the height of a hand from the pavement.
                    let bend = match plate {
                        Some([.., r, _]) if tri.kind == 15 && tri.p.iter().all(|p| p.x > r && p.y > 1.1 && p.y < 1.6) => slope::Bend::Floor(w.pavement(j as f64 * bay + r, width)),
                        _ => bend,
                    };
                    out.bend = bend;
                    let mut p = tri.p.map(|p| p.shifted(j as f64 * bay, bottom));
                    if let Some(set) = set.filter(|_| !shop && row == 0) {
                        let Some(kept) = blocks::keep(set, tri.kind, tri.flight.is_some(), p, shade) else { continue };
                        p = kept;
                    } else if let Some(set) = set.filter(|_| !shop && tri.kind == 0 && p.iter().all(|p| p.z > -0.02)) {
                        p = p.map(|p| blocks::render(set, p));
                    }
                    if p.iter().all(|p| p.x > maxx)
                        || p.iter().all(|p| p.x < minx)
                        || p.iter().all(|p| bend.up(p.y) > maxy)
                        || p.iter().all(|p| bend.up(p.y) < miny)
                    {
                        continue;
                    }
                    let pane = tri.kind == -1;
                    let kind = if pane {
                        1
                    } else if set.is_some() && tri.flight.is_some() {
                        4 // Granite.
                    } else if (tri.kind == 13 && !sign) || matches!(tri.kind, -4..=-2) {
                        11
                    } else {
                        tri.kind
                    };
                    let paint = match tri.kind {
                        -2 => Some(color(0xddd8c8)),
                        -3 => Some(color(0xd6ad2b)),
                        -4 => Some(color(0x8d918d)),
                        11 | 13 if shop => Some(finish[0]),
                        12 if shop => Some(finish[1]),
                        _ => None,
                    };
                    let value = if pane {
                        Some(furnishing)
                    } else if kind == 13 {
                        Some(f64::from(trade))
                    } else if kind == 9 {
                        Some((stock+1) as f64)
                    } else {
                        None
                    };
                    out.flight_tag = tri.flight.map(|i| ((j as u32) << 16) | i as u32);
                    out.emit(src, &p, if layer==113{41}else{layer as i32}, tri.ao, kind, paint, value, bay)?;
                    out.flight_tag = None;
                }
                out.bend = bend;
                // Panel blocks keep the glazed metal doors of their older cells.
                if row == 0 && set.is_some() && style != 3 {
                    let mut leaves = blocks::door(layer, j, bay, h, style, seed, bend.drop());
                    out.bend = slope::Bend::None;
                    blocks::relief::tag(&mut leaves, shade);
                    for face in leaves {
                        out.meter.tick(1)?;
                        let p = face.points.iter().map(|p| p.shifted(j as f64 * bay, bottom)).collect::<Vec<_>>();
                        if kit::Face::spans(&p, [minx, miny, maxx, maxy]) {
                            out.emit(src, &p, layer as i32, face.ao, face.kind, face.paint, face.finish, bay)?;
                        }
                    }
                }
                if (1..=4).contains(&row)&&(cell::is_loggia(layer)||layer==113){
                    // The local seed is a pure function of row and bay, so a
                    // split facade reconstructs the same household on each side.
                    for mut face in balcony::furniture(layer,j,row,bay,h,seed){
                        for p in &mut face.points{*p=p.shifted(j as f64*bay,bottom);}
                        out.emit(src,&face.points,if layer==113{41}else{layer as i32},face.ao,face.kind,face.paint,face.finish,bay)?;
                    }
                }
                for face in kit::bay(
                    layer, j, row, bay, h, style, seed, shop, sign, mapped, trade, &finish,
                )? {
                    let p = face
                        .points
                        .iter()
                        .map(|p| p.shifted(0., bottom))
                        .collect::<Vec<_>>();
                    out.emit(
                        src,
                        &p,
                        layer as i32,
                        face.ao,
                        face.kind,
                        face.paint,
                        if face.kind==13{Some(f64::from(trade))}else{face.finish},
                        bay,
                    )?;
                    out.flight_tag = None;
                }
                if row == 0
                    && shop
                    && sign
                    && let Some((_, word)) = mapped.filter(|(_, word)| {
                        tables().words.get(*word as usize).is_some_and(|w| {
                            [
                                "KAVÁRNA",
                                "PEKAŘSTVÍ",
                                "CUKRÁRNA",
                                "RESTAURACE",
                                "PIVNICE",
                                "BISTRO",
                                "ZMRZLINA",
                            ]
                            .contains(&w.as_str())
                        })
                    })
                    && pick(seed, j as f64, 25.) < 0.55
                {
                    out.board_tag = Some((j as u32, w.normal));
                    let x = j as f64 * bay
                        + bay
                            * if pick(seed, j as f64, 26.) < 0.5 {
                                0.3
                            } else {
                                0.7
                            };
                    for face in kit::chalkboard(x, 0.95, finish[0], word) {
                        let p = face
                            .points
                            .iter()
                            .map(|p| p.shifted(0., bottom))
                            .collect::<Vec<_>>();
                        out.emit(
                            src,
                            &p,
                            layer as i32,
                            face.ao,
                            face.kind,
                            face.paint,
                            face.finish,
                            bay,
                        )?;
                    }
                    out.board_tag = None;
                }
                if !tables().openings[layer].is_empty() {
                    modeled = true;
                }
            }
        }
        out.bend = slope::Bend::None;
        kit::foot(&mut out, w, src, width, bay, bays, ground, style, &module_at, &fronts, &slope)?;
    }
    if !modeled || out.fields[0].is_empty() {
        ensure!(!cancelled(), "close Source None cancelled");
        // The small escaping proof and error handle overlap the original arenas.
        let proof_bytes=size_of::<SourceNone>()+size_of::<anyhow::Error>();
        ensure!(out.meter.output_bytes*2+out.meter.scratch+proof_bytes<=limit,"close actual Source None phase");
        return Err(SourceNone{source:Arc::downgrade(&source),key,ordinal,work:out.meter.work}.into());
    }
    let [mut plates, mut doors] = [auxiliaries.plates, auxiliaries.doors];
    let mut opposite_doors = auxiliaries.opposite_doors;
    corner_plates::Front { wall: w, width, bay, bays, ground, storey, busy: &auxiliaries.busy, module: &module_at }
        .mounts(&out.fields[0], &mut plates, &mut doors, &mut opposite_doors);
    for (field, words) in [
        (8, plates),
        (9, auxiliaries.plaques),
        (10, doors),
    ] {
        out.sidecar(field, &words)?;
    }
    let steps = out.fields[7]
        .as_chunks::<8>()
        .0
        .iter()
        .map(|authored| Step {
            authored: *authored,
        })
        .collect();
    // Packed one at a time: the room the fields grew into already counts twice.
    for field in &mut out.fields {
        let mut exact = Vec::new();
        exact.try_reserve_exact(field.len())?;
        exact.extend_from_slice(field);
        *field = exact;
    }
    let grown = out.meter.output_bytes * 2;
    let built = building_stone::prepare_owned(
        std::mem::replace(&mut out.fields, std::array::from_fn(|_| Vec::new())),
        SourceIdentity {
            key: (u64::from(key.ticket.tile.0 as u32) << 32) | u64::from(key.wall),
            generation: key.generation,
        },
        Limits {
            peak_bytes: limit.saturating_sub(out.meter.scratch),
            work: WORK.saturating_sub(out.meter.work),
            ..Limits::default()
        },
    )?;
    let extras = shop_mounts.capacity()*size_of::<displays::ShopMount>() + out.board_faces.capacity() * size_of::<BoardFace>()
        + opposite_doors.capacity() * size_of::<[f32; 3]>()
        + out.flight_faces.capacity() * size_of::<(u32, [[f64; 3]; 3])>()
        + out.flight_draws.capacity() * size_of::<([Vertex; 3], [FacadeVertex; 3])>()
        + out.flight_feet.capacity() * size_of::<(u32, [f64; 8])>();
    let peak_bytes = built.accounting().peak_bytes.max(grown) + out.meter.scratch + extras;
    ensure!(
        peak_bytes <= limit,
        "close actual complete allocation overlap"
    );
    let work = out.meter.work + built.accounting().work;
    Ok(Prepared {
        cut,
        opposite_doors,
        key,
        source,
        facade: built,
        steps,
        work,
        peak_bytes,
        flight_faces: out.flight_faces,
        flight_draws: out.flight_draws,
        flight_feet: out.flight_feet,
        board_faces: out.board_faces,shop_mounts,
    })
}
impl Prepared {
    pub fn board_vertex_count(&self) -> usize {
        self.board_faces.len() * 3
    }
    pub fn boards(&self, world: &Arc<crate::bounded::World>) -> Result<Vec<Arc<Board>>> {
        let mut out = Vec::new();
        let mut ordinals = Vec::new();
        for f in &self.board_faces {
            if !ordinals.contains(&f.ordinal) {
                ordinals.push(f.ordinal);
            }
        }
        ensure!(ordinals.len() <= super::MAX_FRONTAGE_BOARDS, "complete Source board count");
        for ordinal in ordinals {
            let mut vertices = Vec::new();
            let mut draw = Vec::new();
            let mut attrs = Vec::new();
            for f in self.board_faces.iter().filter(|f| f.ordinal == ordinal) {
                vertices.extend(f.world);
                draw.extend(f.draw);
                attrs.extend(f.attributes);
            }
            out.push(Board::new(
                world,
                &self.source,
                self.key.clone(),
                ordinal,
                vertices,
                draw,
                attrs,
            )?);
        }
        Ok(out)
    }
    pub fn retained_aux_bytes(&self) -> usize {
        self.shop_mounts.capacity()*size_of::<displays::ShopMount>()+self.board_faces.capacity() * size_of::<BoardFace>()
            + self.opposite_doors.capacity() * size_of::<[f32; 3]>()
            + self.steps.capacity() * size_of::<Step>()
            + self.flight_faces.capacity() * size_of::<(u32, [[f64; 3]; 3])>()
            + self.flight_draws.capacity() * size_of::<([Vertex; 3], [FacadeVertex; 3])>()
            + self.flight_feet.capacity() * size_of::<(u32, [f64; 8])>()
    }
    /// The immutable f64 faces were captured by the Source emitter before any
    /// render f32 field was written. No Mesh/renderer inference enters physics.
    pub fn flights(&self, world: &Arc<crate::bounded::World>) -> Result<Vec<Arc<Flight>>> {
        let mut out = Vec::new();
        for (ordinal, &(tag, authored)) in self.flight_feet.iter().enumerate() {
            let mut vertices = Vec::new();
            let mut triangles = Vec::new();
            let mut draw_vertices = Vec::new();
            let mut draw_attributes = Vec::new();
            let [a, b, c, d, _, _, _, _] = authored;
            let axis = [c - a, d - b];
            let length2 = axis[0] * axis[0] + axis[1] * axis[1];
            ensure!(length2 > 1e-8, "Source flight span");
            // Each authored footprint may end where an original wall triangle meets
            // the pavement. Clip only along that actual segment, preserving real rise.
            for (face_index, (_, face)) in self
                .flight_faces
                .iter()
                .enumerate()
                .filter(|(_, (k, _))| *k == tag)
            {
                let draw = self.flight_draws[face_index];
                let mut poly = (0..3)
                    .map(|i| FlightPoint {
                        world: face[i],
                        vertex: draw.0[i],
                        attribute: draw.1[i],
                    })
                    .collect::<Vec<_>>();
                for upper in [false, true] {
                    if poly.is_empty() {
                        break;
                    }
                    let mut next = Vec::new();
                    let project = |p: FlightPoint| {
                        ((p.world[0] - a) * axis[0] + (p.world[2] - b) * axis[1]) / length2
                    };
                    let distance = |p| if upper { 1. - project(p) } else { project(p) };
                    let mut last = *poly.last().unwrap();
                    let mut d0 = distance(last);
                    for &p in &poly {
                        let q = distance(p);
                        if (q >= 0.) != (d0 >= 0.) {
                            let t = d0 / (d0 - q);
                            next.push(last.lerp(p, t));
                        }
                        if q >= 0. {
                            next.push(p);
                        }
                        last = p;
                        d0 = q;
                    }
                    poly = next;
                }
                for i in 1..poly.len().saturating_sub(1) {
                    let points = [poly[0], poly[i], poly[i + 1]];
                    let p = points.map(|p| DVec3::from_array(p.world));
                    if (p[1] - p[0]).cross(p[2] - p[0]).length_squared() < 1e-14 {
                        continue;
                    }
                    ensure!(
                        triangles.len() < super::flight::FLIGHT_TRIANGLES
                            && vertices.len() + 3 <= super::flight::FLIGHT_VERTICES,
                        "complete Source clipped flight cap"
                    );
                    let first = vertices.len() as u32;
                    vertices.extend(points.map(|p| p.world));
                    for mut p in points {
                        p.vertex.position = p.world.map(|n| n as f32);
                        draw_vertices.push(p.vertex);
                        draw_attributes.push(p.attribute);
                    }
                    triangles.push([first, first + 1, first + 2]);
                }
            }
            out.push(Flight::new(
                world,
                &self.source,
                self.key.clone(),
                ordinal as u32,
                authored,
                vertices,
                triangles,
                draw_vertices,
                draw_attributes,
            )?);
        }
        Ok(out)
    }
}
#[derive(Clone, Copy)]
struct FlightPoint {
    world: [f64; 3],
    vertex: Vertex,
    attribute: FacadeVertex,
}
impl FlightPoint {
    fn lerp(self, p: Self, t: f64) -> Self {
        let mut out = self;
        out.world = std::array::from_fn(|k| self.world[k] + (p.world[k] - self.world[k]) * t);
        for (a, b) in bytemuck::cast_slice_mut::<Vertex, f32>(std::slice::from_mut(&mut out.vertex))
            .iter_mut()
            .zip(bytemuck::cast_slice::<Vertex, f32>(std::slice::from_ref(
                &p.vertex,
            )))
        {
            *a = (*a as f64 + (*b as f64 - *a as f64) * t) as f32;
        }
        for (a, b) in
            bytemuck::cast_slice_mut::<FacadeVertex, f32>(std::slice::from_mut(&mut out.attribute))
                .iter_mut()
                .zip(bytemuck::cast_slice::<FacadeVertex, f32>(
                    std::slice::from_ref(&p.attribute),
                ))
        {
            *a = (*a as f64 + (*b as f64 - *a as f64) * t) as f32;
        }
        out
    }
}
