//! Bridge slabs, open fascia and parapets from ground.ts. Preparation only;
//! retained chunks carry the result, including stone balusters and lightwell rails.
use crate::{
    Mesh, Vertex,
    bounded::{Polygon, in_polygon},
    levels::Mask,
};
use anyhow::{Result, ensure};
use serde::Deserialize;
/// Authored slab surface versus its actual fascia/parapet/rail faces. No
/// geometry is recovered from the returned Float32 mesh.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Part {
    Deck,
    Wall,
}
type Emit<'a> = dyn FnMut(Part, [[f64; 3]; 3]) -> Result<()> + 'a;

#[derive(Debug, Deserialize)]
pub struct DeckSurface {
    pub road: Vec<Polygon>,
    pub pavement: Vec<Polygon>,
    #[serde(default)]
    pub ballast:Vec<Polygon>,
    #[serde(default)]
    pub grass:Vec<Polygon>,
}
/// Source paintOn selection, including older maps that do not name the level.
/// The most frequent sampled candidate wins, with source insertion-order ties.
pub fn stone_levels(
    tile: &crate::TileMetadata,
    levels: &[crate::levels::Level],
) -> Result<std::collections::BTreeSet<i32>> {
    let mut stone = std::collections::BTreeSet::new();
    let mut work = 0_usize;
    for e in &tile.drive {
        if e.name.as_deref() != Some("most Legií") || e.tunnel {
            continue;
        }
        for span in crate::roads::by_level(e) {
            if !span.level.map_or(e.bridge, |l| l > 0) {
                continue;
            }
            for pts in crate::roads::clip_line(&span.pts, tile.r#box) {
                let selected = span
                    .level
                    .and_then(|number| tile.structures.iter().position(|s| s.level == number));
                let selected = if selected.is_some() {
                    selected
                } else {
                    let mut counts = Vec::<(usize, usize)>::new();
                    for pair in pts.windows(2) {
                        let a = pair[0];
                        let b = pair[1];
                        let n = ((b[0] - a[0]).hypot(b[1] - a[1]) / 3.).ceil().max(1.) as usize;
                        work = work.saturating_add(n);
                        ensure!(
                            work <= 1_048_576,
                            "bridge road selection exceeds preparation budget"
                        );
                        for k in 0..n {
                            let x = a[0] + (b[0] - a[0]) * k as f64 / n as f64;
                            let y = a[1] + (b[1] - a[1]) * k as f64 / n as f64;
                            for (i, (s, l)) in tile.structures.iter().zip(levels).enumerate() {
                                if s.kind == crate::levels::Kind::Bridge && l.mask.at(x, y) {
                                    if let Some((_, count)) =
                                        counts.iter_mut().find(|(at, _)| *at == i)
                                    {
                                        *count += 1;
                                    } else {
                                        counts.push((i, 1));
                                    }
                                }
                            }
                        }
                    }
                    let mut best = None;
                    let mut most = 0;
                    for (i, n) in counts {
                        if n > most {
                            most = n;
                            best = Some(i);
                        }
                    }
                    best
                };
                if let Some(k) = selected {
                    stone.insert(tile.structures[k].level);
                }
            }
        }
    }
    Ok(stone)
}
#[derive(Clone,Copy,Debug)]
pub struct Side {
    pub a: [f64; 2],
    pub b: [f64; 2],
    pub ha: f64,
    pub hb: f64,
    pub out: [f64; 2],
}
pub fn open_sides(
    polys: &[Polygon],
    bounds: [f64; 4],
    mask: &Mask,
    height: &impl Fn(f64, f64) -> f64,
    terrain: &impl Fn(f64, f64) -> f64,
    surveyed: Option<&DeckSurface>,
) -> Result<Vec<Side>> {
    Ok(all_sides(polys,bounds,mask,height,terrain,surveyed)?.into_iter().filter_map(|(s,meet)|(!meet).then_some(s)).collect())
}
pub(crate) fn all_sides(
    polys: &[Polygon],
    bounds: [f64; 4],
    mask: &Mask,
    height: &impl Fn(f64, f64) -> f64,
    terrain: &impl Fn(f64, f64) -> f64,
    surveyed: Option<&DeckSurface>,
) -> Result<Vec<(Side,bool)>> {
    let mut sides = Vec::new();
    let mut work = 0_usize;
    for rings in polys {
        for (i, ring) in rings.iter().enumerate() {
            let hole = i > 0 && surveyed.is_some();
            let area: f64 = (0..ring.len())
                .map(|k| {
                    let a = ring[k];
                    let b = ring[(k + 1) % ring.len()];
                    a[0] * b[1] - b[0] * a[1]
                })
                .sum();
            let sign = if hole && area > 0. { -1. } else { 1. };
            for k in 0..ring.len() {
                let p = ring[k];
                let q = ring[(k + 1) % ring.len()];
                ensure!(
                    p.iter().chain(&q).all(|x| x.is_finite()),
                    "nonfinite bridge edge"
                );
                let len = (q[0] - p[0]).hypot(q[1] - p[1]);
                ensure!(
                    len.is_finite() && len <= 3_145_728.,
                    "excessive bridge edge length"
                );
                let cut = [
                    (0, bounds[0]),
                    (0, bounds[2]),
                    (1, bounds[1]),
                    (1, bounds[3]),
                ]
                .iter()
                .any(|&(axis, v)| (p[axis] - v).abs() < 0.05 && (q[axis] - v).abs() < 0.05);
                if len < 0.05 || cut {
                    continue;
                }
                let ux = (q[0] - p[0]) / len;
                let uy = (q[1] - p[1]) / len;
                let n = (len / 3.).ceil() as usize;
                work = work.saturating_add(n);
                ensure!(work <= 1_048_576, "bridge sides exceed preparation budget");
                for s in 0..n {
                    let at = |v| {
                        [
                            p[0] + (q[0] - p[0]) * v / n as f64,
                            p[1] + (q[1] - p[1]) * v / n as f64,
                        ]
                    };
                    let a = at(s as f64);
                    let b = at((s + 1) as f64);
                    let mx = (a[0] + b[0]) / 2.;
                    let my = (a[1] + b[1]) / 2.;
                    let mut meets=false;
                    let out =
                        if hole && fitted(surveyed, mx - 0.18 * uy * sign, my + 0.18 * ux * sign) {
                            [uy * sign, -ux * sign]
                        } else {
                            let left = mask.at(mx - uy * 0.8, my + ux * 0.8);
                            let right = mask.at(mx + uy * 0.8, my - ux * 0.8);
                            meets=(height(mx, my) - terrain(mx, my)).abs() < 1.2;
                            if left == right {
                                continue;
                            }
                            if left { [uy, -ux] } else { [-uy, ux] }
                        };
                    let ha = height(a[0], a[1]);
                    let hb = height(b[0], b[1]);
                    ensure!(
                        ha.is_finite() && hb.is_finite(),
                        "nonfinite bridge side height"
                    );
                    sides.push((Side { a, b, ha, hb, out },meets));
                }
            }
        }
    }
    Ok(sides)
}
pub(crate) fn fitted(s: Option<&DeckSurface>, x: f64, y: f64) -> bool {
    s.is_some_and(|s| {
        s.road
            .iter()
            .chain(&s.pavement).chain(&s.ballast).chain(&s.grass)
            .any(|p| in_polygon(p, x, y))
    })
}
// Render coordinates, double until the final upload. Wind every quad toward its
// supplied normal so double-sided lighting agrees on both sides of a parapet.
fn quad(
    mesh: &mut Mesh,
    p: [[f64; 3]; 4],
    n: [f64; 3],
    color: [f32; 3],
    emit: &mut dyn FnMut([[f64; 3]; 3]) -> Result<()>,
) -> Result<()> {
    ensure!(
        mesh.vertices.len() < 6_291_456 && p.iter().flatten().chain(&n).all(|v| v.is_finite()),
        "invalid or excessive bridge geometry"
    );
    let mut uv = [[0f32; 2]; 4];
    quad_uv(mesh, p, n, color, emit, &mut uv)
}
fn quad_uv(
    mesh: &mut Mesh,
    mut p: [[f64; 3]; 4],
    n: [f64; 3],
    color: [f32; 3],
    emit: &mut dyn FnMut([[f64; 3]; 3]) -> Result<()>,
    uv: &mut [[f32; 2]; 4],
) -> Result<()> {
    ensure!(
        mesh.vertices.len() < 6_291_456 && p.iter().flatten().chain(&n).all(|v| v.is_finite()),
        "invalid or excessive bridge geometry"
    );
    let u = glam::DVec3::from(p[1]) - glam::DVec3::from(p[0]);
    let v = glam::DVec3::from(p[2]) - glam::DVec3::from(p[0]);
    if u.cross(v).dot(glam::DVec3::from(n)) < 0. {
        p.swap(1, 3);
        uv.swap(1, 3);
    }
    emit([p[0], p[1], p[2]])?;
    emit([p[0], p[2], p[3]])?;
    for i in [0, 1, 2, 0, 2, 3] {
        mesh.vertices.push(Vertex {
            position: p[i].map(|x| x as f32),
            normal: n.map(|x| x as f32),
            color,
            uv: uv[i],
        });
    }
    Ok(())
}
struct Rail<'a> {
    mesh: &'a mut Mesh,
    side: &'a Side,
    color: [f32; 3],
    len: f64,
    ux: f64,
    uy: f64,
    emit: &'a mut dyn FnMut([[f64; 3]; 3]) -> Result<()>,
}
impl<'a> Rail<'a> {
    fn new(
        mesh: &'a mut Mesh,
        side: &'a Side,
        color: [f32; 3],
        emit: &'a mut dyn FnMut([[f64; 3]; 3]) -> Result<()>,
    ) -> Self {
        let len = (side.b[0] - side.a[0]).hypot(side.b[1] - side.a[1]);
        Self {
            mesh,
            side,
            color,
            len,
            ux: (side.b[0] - side.a[0]) / len,
            uy: (side.b[1] - side.a[1]) / len,
            emit,
        }
    }
    fn at(&self, s: f64, c: f64, z: f64) -> [f64; 3] {
        let e = self.side;
        [
            e.a[0] + self.ux * s - e.out[0] * c,
            e.ha + (e.hb - e.ha) * s / self.len + z,
            -(e.a[1] + self.uy * s - e.out[1] * c),
        ]
    }
    fn block(&mut self, s: [f64; 2], c: [f64; 2], z: [f64; 2], bottom: bool) -> Result<()> {
        let [s0, s1] = s;
        let [c0, c1] = c;
        let [z0, z1] = z;
        let [ox, oy] = self.side.out;
        for (ps, n) in [
            (
                [
                    self.at(s0, c0, z1),
                    self.at(s1, c0, z1),
                    self.at(s1, c1, z1),
                    self.at(s0, c1, z1),
                ],
                [0., 1., 0.],
            ),
            (
                [
                    self.at(s0, c0, z0),
                    self.at(s1, c0, z0),
                    self.at(s1, c0, z1),
                    self.at(s0, c0, z1),
                ],
                [ox, 0., -oy],
            ),
            (
                [
                    self.at(s1, c1, z0),
                    self.at(s0, c1, z0),
                    self.at(s0, c1, z1),
                    self.at(s1, c1, z1),
                ],
                [-ox, 0., oy],
            ),
            (
                [
                    self.at(s1, c0, z0),
                    self.at(s1, c1, z0),
                    self.at(s1, c1, z1),
                    self.at(s1, c0, z1),
                ],
                [self.ux, 0., -self.uy],
            ),
            (
                [
                    self.at(s0, c1, z0),
                    self.at(s0, c0, z0),
                    self.at(s0, c0, z1),
                    self.at(s0, c1, z1),
                ],
                [-self.ux, 0., self.uy],
            ),
        ] {
            quad(self.mesh, ps, n, self.color, self.emit)?;
        }
        if bottom {
            quad(
                self.mesh,
                [
                    self.at(s0, c1, z0),
                    self.at(s1, c1, z0),
                    self.at(s1, c0, z0),
                    self.at(s0, c0, z0),
                ],
                [0., -1., 0.],
                self.color,
                self.emit,
            )?;
        }
        Ok(())
    }
    fn steel(&mut self) -> Result<()> {
        for (s, z, w) in [
            ([0., self.len], [0.50, 0.55], 0.055),
            ([0., self.len], [0.97, 1.03], 0.065),
            ([0., 0.065_f64.min(self.len)], [0.10, 1.02], 0.065),
        ] {
            let [s0, s1] = s;
            let [z0, z1] = z;
            let u = 0.12;
            let v = u + w;
            let [ox, oy] = self.side.out;
            for (p, n) in [
                (
                    [
                        self.at(s0, u, z0),
                        self.at(s1, u, z0),
                        self.at(s1, u, z1),
                        self.at(s0, u, z1),
                    ],
                    [ox, 0., -oy],
                ),
                (
                    [
                        self.at(s1, v, z0),
                        self.at(s0, v, z0),
                        self.at(s0, v, z1),
                        self.at(s1, v, z1),
                    ],
                    [-ox, 0., oy],
                ),
                (
                    [
                        self.at(s0, u, z1),
                        self.at(s1, u, z1),
                        self.at(s1, v, z1),
                        self.at(s0, v, z1),
                    ],
                    [0., 1., 0.],
                ),
                (
                    [
                        self.at(s0, v, z0),
                        self.at(s1, v, z0),
                        self.at(s1, u, z0),
                        self.at(s0, u, z0),
                    ],
                    [0., -1., 0.],
                ),
                (
                    [
                        self.at(s0, u, z0),
                        self.at(s0, v, z0),
                        self.at(s0, v, z1),
                        self.at(s0, u, z1),
                    ],
                    [-self.ux, 0., self.uy],
                ),
                (
                    [
                        self.at(s1, v, z0),
                        self.at(s1, u, z0),
                        self.at(s1, u, z1),
                        self.at(s1, v, z1),
                    ],
                    [self.ux, 0., -self.uy],
                ),
            ] {
                quad(self.mesh, p, n, self.color, self.emit)?;
            }
        }
        Ok(())
    }
    fn stone(&mut self, run: f64) -> Result<()> {
        const W: f64 = 0.42;
        self.block([0., self.len], [0., W], [0., 0.2], false)?;
        self.block([0., self.len], [0., W], [0.8, 0.96], false)?;
        let mut s = 0.15;
        while s < self.len {
            self.block([s - 0.07, s + 0.07], [0.13, W - 0.13], [0.2, 0.8], false)?;
            s += 0.3;
        }
        let mut k = (run / 3.2).ceil();
        while k * 3.2 < run + self.len {
            let s = k * 3.2 - run;
            self.block([s - 0.26, s + 0.26], [-0.04, W + 0.04], [0., 1.08], false)?;
            self.block(
                [s - 0.08, s + 0.08],
                [W / 2. - 0.08, W / 2. + 0.08],
                [1.08, 1.16],
                false,
            )?;
            let centre = self.at(s, W / 2., 1.08 + 0.06 + 0.21);
            let ring = |i: f64, j: f64| {
                let th = std::f64::consts::PI * j / 4.;
                let ph = std::f64::consts::PI * 2. * i / 8.;
                let n = [th.sin() * ph.cos(), th.cos(), th.sin() * ph.sin()];
                (std::array::from_fn(|k| centre[k] + n[k] * 0.21), n)
            };
            for i in 0..8 {
                for j in 0..4 {
                    let i = i as f64;
                    let j = j as f64;
                    let p = [
                        ring(i, j).0,
                        ring(i + 1., j).0,
                        ring(i + 1., j + 1.).0,
                        ring(i, j + 1.).0,
                    ];
                    quad(
                        self.mesh,
                        [p[3], p[2], p[1], p[0]],
                        ring(i + 0.5, j + 0.5).1,
                        self.color,
                        self.emit,
                    )?;
                }
            }
            k += 1.;
        }
        Ok(())
    }
}
pub fn slab(
    polys: &[Polygon],
    bounds: [f64; 4],
    mask: &Mask,
    height: impl Fn(f64, f64) -> f64,
    terrain: impl Fn(f64, f64) -> f64,
    stone: bool,
    surveyed: Option<&DeckSurface>,
) -> Result<Mesh> {
    slab_inner(
        polys, bounds, mask, height, terrain, stone, surveyed, None, None,None,
    )
}
/// Genuine f64 source faces in map [east,north,height-relative] coordinates,
/// observed before upload. The caller supplies readiness/coverage/byte limits
/// and may cancel/refuse by returning an error from the bounded face callback.
#[allow(clippy::too_many_arguments)]
pub fn slab_with_source(
    polys: &[Polygon],
    bounds: [f64; 4],
    mask: &Mask,
    height: impl Fn(f64, f64) -> f64,
    terrain: impl Fn(f64, f64) -> f64,
    stone: bool,
    surveyed: Option<&DeckSurface>,
    emit: &mut Emit<'_>,
) -> Result<Mesh> {
    slab_inner(
        polys,
        bounds,
        mask,
        height,
        terrain,
        stone,
        surveyed,
        Some(emit),
        None,None,
    )
}
#[allow(clippy::too_many_arguments)]
pub(crate) fn slab_finished(
    polys: &[Polygon],
    bounds: [f64; 4],
    mask: &Mask,
    height: impl Fn(f64, f64) -> f64,
    terrain: impl Fn(f64, f64) -> f64,
    stone: bool,
    surveyed: Option<&DeckSurface>,
    emit: Option<&mut Emit<'_>>,
    finish: Option<&crate::bridge_stone::Recipe>,
    ends:Option<&crate::bridge_ends::Ends>,
) -> Result<Mesh> {
    slab_inner(
        polys, bounds, mask, height, terrain, stone, surveyed, emit, finish,ends,
    )
}
#[allow(clippy::too_many_arguments)]
fn slab_inner(
    polys: &[Polygon],
    bounds: [f64; 4],
    mask: &Mask,
    height: impl Fn(f64, f64) -> f64,
    terrain: impl Fn(f64, f64) -> f64,
    stone: bool,
    surveyed: Option<&DeckSurface>,
    mut emit: Option<&mut Emit<'_>>,
    finish: Option<&crate::bridge_stone::Recipe>,
    ends:Option<&crate::bridge_ends::Ends>,
) -> Result<Mesh> {
    let color = [crate::linear(142), crate::linear(139), crate::linear(132)];
    let meet=|x,y|ends.map_or((1.,0.),|e|e.meet(x,y,&height,&terrain));
    let slab=|x,y|{let (lift,off)=meet(x,y);height(x,y)+off-0.45*(1.-lift)};
    let mut top = if let Some(source) = emit.as_deref_mut() {
        let mut geometry = crate::drape::Geometry::polygons(polys)?;
        geometry.subdivide(2.)?;
        geometry.mesh_with_source(slab, color, &mut |triangle| {
            // The recessed concrete is a visual underlay. Contact follows the riding surface.
            source(Part::Deck,triangle.map(|[x,y,h]|[x,y,h+0.45*(1.-meet(x,y).0)]))
        })?
    } else {
        crate::drape::polygons(polys, 2., slab, color)?
    };
    let mut wall_emit = |triangle: [[f64; 3]; 3]| {
        if let Some(source) = emit.as_deref_mut() {
            source(Part::Wall, triangle.map(|[x, h, z]| [x, -z, h]))
        } else {
            Ok(())
        }
    };
    let mut walls = Mesh::default();
    let mut steel = Mesh::default();
    let mut rails = Vec::new();
    if finish.is_some() {
        rails.try_reserve_exact(4096)?;
    }
    let mut run = 0.;
    use crate::bridge_ends::Treatment;
    let original;
    let sides=if let Some(e)=ends{&e.sides}else{
        original=open_sides(polys,bounds,mask,&height,&terrain,surveyed)?.into_iter().map(|s|(s,Treatment::Ordinary)).collect::<Vec<_>>();
        &original
    };
    for &(side,treatment) in sides {
        let Side {
            a,
            b,
            ha,
            hb,
            out: [ox, oy],
        } = side;
        let out = [ox, 0., -oy];
        let inn = [-ox, 0., oy];
        match treatment{
            Treatment::Hidden|Treatment::Flush=>continue,
            Treatment::Face(_)|Treatment::Track=>{
                let [la,lb]=if let Treatment::Face(z)=treatment{z}else{[ha-1.2,hb-1.2]};
                quad(&mut walls,[[a[0],la,-a[1]],[b[0],lb,-b[1]],[b[0],hb,-b[1]],[a[0],ha,-a[1]]],out,color,&mut wall_emit)?;
                continue
            }
            _=>{}
        }
        if stone {
            quad(
                &mut walls,
                [
                    [a[0], ha - 1.2, -a[1]],
                    [b[0], hb - 1.2, -b[1]],
                    [b[0], hb, -b[1]],
                    [a[0], ha, -a[1]],
                ],
                out,
                color,
                &mut wall_emit,
            )?;
            let mut rail = Rail::new(&mut walls, &side, color, &mut wall_emit);
            rail.stone(run)?;
            run += rail.len;
        } else {
            let rail = matches!(treatment,Treatment::Steel)||fitted(
                surveyed,
                (a[0] + b[0]) / 2. - 0.18 * ox,
                (a[1] + b[1]) / 2. - 0.18 * oy,
            );
            let cap = if rail { 0.16 } else { 1. };
            let ia = [a[0] - ox * 0.35, a[1] - oy * 0.35];
            let ib = [b[0] - ox * 0.35, b[1] - oy * 0.35];
            let accepted = finish.and_then(|f| crate::bridge_stone::rail(&side, &f.bridge, bounds));
            if let Some(r) = accepted {
                ensure!(rails.len() < 4096, "Charles exact side receipt bound");
                rails.push(r);
            }
            let mut uvs = if accepted.is_some() {
                crate::bridge_stone::side_uv(&side, cap)
            } else {
                [[[0.; 2]; 4]; 3]
            };
            quad_uv(
                &mut walls,
                [
                    [a[0], ha - 1.2, -a[1]],
                    [b[0], hb - 1.2, -b[1]],
                    [b[0], hb + cap, -b[1]],
                    [a[0], ha + cap, -a[1]],
                ],
                out,
                color,
                &mut wall_emit,
                &mut uvs[0],
            )?;
            quad_uv(
                &mut walls,
                [
                    [ib[0], hb, -ib[1]],
                    [ia[0], ha, -ia[1]],
                    [ia[0], ha + cap, -ia[1]],
                    [ib[0], hb + cap, -ib[1]],
                ],
                inn,
                color,
                &mut wall_emit,
                &mut uvs[1],
            )?;
            quad_uv(
                &mut walls,
                [
                    [a[0], ha + cap, -a[1]],
                    [b[0], hb + cap, -b[1]],
                    [ib[0], hb + cap, -ib[1]],
                    [ia[0], ha + cap, -ia[1]],
                ],
                [0., 1., 0.],
                color,
                &mut wall_emit,
                &mut uvs[2],
            )?;
            if rail {
                Rail::new(
                    &mut steel,
                    &side,
                    [crate::linear(129), crate::linear(144), crate::linear(139)],
                    &mut wall_emit,
                )
                .steel()?;
            }
        }
    }
    if finish.is_some() {
        crate::bridge_stone::finish(&mut top, &mut walls, &rails)?;
    }
    top.append(walls);
    top.append(steel);
    if !top.vertices.is_empty() {
        top.double_sided.push(0..top.vertices.len());
    }
    Ok(top)
}
