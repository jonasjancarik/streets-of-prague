use super::{
    DecodedCanopy, Error, Input, Limits, Random, Raster, conifer, lattice_seed, value_noise,
};
use crate::source_math::hypot2;
use std::collections::{BTreeMap, btree_map::Entry};
pub(super) const WOOD: u8 = 200;
const PARK: u8 = 120;
const GROVE: u8 = 180;
const GARDEN: u8 = 90;
const SHRUBBERY: u8 = 170;
pub(super) const SHRUB: u8 = 3;
pub(super) const CONIFER: u8 = 4;
#[derive(Clone, Copy)]
pub(super) struct Tree {
    pub x: f64,
    pub y: f64,
    pub radius: f64,
    pub kind: u8,
    pub tall: f64,
    pub neighbor: bool,
    pub flowering:bool,
    pub birch: bool,
    pub ginkgo: bool,
    pub evergreen: bool,
    pub measured: Option<f64>,
    pub photo: Option<[f64; 3]>,
    pub outline: Option<[f64; 8]>,
}
impl Tree {
    fn new(x: f64, y: f64, radius: f64, kind: u8) -> Self {
        Self {
            x,
            y,
            radius,
            kind,
            tall: 1.,
            neighbor: false,
            flowering:false,
            birch: false,
            ginkgo: false,
            evergreen: false,
            measured: None,
            photo: None,
            outline: None,
        }
    }
    fn band(mut self, band: i8, u: f64) -> Self {
        if band > 0 {
            self.radius *= [1., 0.65, 1., 1.2][band as usize];
            self.measured = Some(match band {
                1 => 4.5 + u * 3.,
                2 => 9. + u * 5.,
                3 => 16. + u * 6.,
                _ => unreachable!(),
            });
        }
        self
    }
    pub(super) fn group(&self) -> usize {
        if self.kind == CONIFER {
            3
        } else if self.kind == SHRUB {
            2
        } else if self.kind == 1 && self.radius >= 5. {
            1
        } else {
            0
        }
    }
}
pub(super) struct Budget {
    pub limits: Limits,
    pub work: u64,
    bytes: usize,
}
impl Budget {
    pub fn new(limits: Limits) -> Self {
        Self {
            limits,
            work: 0,
            bytes: 0,
        }
    }
    pub fn take(&mut self, n: usize) -> Result<(), Error> {
        self.work = self
            .work
            .checked_add(n as u64)
            .filter(|n| *n <= self.limits.work)
            .ok_or(Error::Limit)?;
        Ok(())
    }
    pub(super) fn bytes(&mut self, n: usize) -> Result<(), Error> {
        self.bytes = self
            .bytes
            .checked_add(n)
            .filter(|n| *n <= self.limits.bytes)
            .ok_or(Error::Limit)?;
        Ok(())
    }
    pub fn vector<T>(&mut self, n: usize) -> Result<Vec<T>, Error> {
        self.bytes(
            n.checked_mul(std::mem::size_of::<T>())
                .ok_or(Error::Limit)?,
        )?;
        let mut v = Vec::new();
        v.try_reserve_exact(n).map_err(|_| Error::Allocation)?;
        Ok(v)
    }
    pub fn push<T>(&mut self, v: &mut Vec<T>, value: T, maximum: usize) -> Result<(), Error> {
        self.take(1)?;
        if v.len() >= maximum {
            return Err(Error::Limit);
        }
        if v.len() == v.capacity() {
            let next = v.capacity().saturating_mul(2).max(16).min(maximum);
            self.bytes(
                (next - v.capacity())
                    .checked_mul(std::mem::size_of::<T>())
                    .ok_or(Error::Limit)?,
            )?;
            v.try_reserve_exact(next - v.len())
                .map_err(|_| Error::Allocation)?;
        }
        v.push(value);
        Ok(())
    }
    fn candidates(&self, n: usize) -> Result<(), Error> {
        // Bound the potential rectangle before entering it. Actual candidates
        // still charge before every mutation; comparing this conservative
        // overestimate to remaining work would reject exact-budget replays.
        if n as u64 > self.limits.work {
            Err(Error::Limit)
        } else {
            Ok(())
        }
    }
}
struct Spatial {
    cell: f64,
    entries: BTreeMap<i64, Vec<usize>>,
}
fn key(i: i64, j: i64) -> i64 {
    i * 65536 + j
}
impl Spatial {
    fn new(cell: f64) -> Self {
        Self {
            cell,
            entries: BTreeMap::new(),
        }
    }
    fn index(&mut self, t: usize, trees: &[Tree], budget: &mut Budget) -> Result<(), Error> {
        let tree = &trees[t];
        let k = key(
            (tree.x / self.cell).floor() as i64,
            (tree.y / self.cell).floor() as i64,
        );
        if let Entry::Vacant(entry) = self.entries.entry(k) {
            // Pinned std BTreeMap nodes are <=512 bytes. Charging a whole node
            // per distinct key covers even the first sparse leaf/internal node.
            budget.bytes(512)?;
            entry.insert(Vec::new());
        }
        budget.push(self.entries.get_mut(&k).unwrap(), t, budget.limits.trees)
    }
    #[expect(
        clippy::too_many_arguments,
        reason = "Source separation query includes point, radius, margin, search range and charged budget"
    )]
    fn covered(
        &self,
        trees: &[Tree],
        x: f64,
        y: f64,
        radius: f64,
        apart: f64,
        range: i64,
        budget: &mut Budget,
    ) -> Result<bool, Error> {
        let i0 = (x / self.cell).floor() as i64;
        let j0 = (y / self.cell).floor() as i64;
        for i in i0 - range..=i0 + range {
            for j in j0 - range..=j0 + range {
                budget.take(1)?;
                for &n in self.entries.get(&key(i, j)).into_iter().flatten() {
                    budget.take(1)?;
                    let t = &trees[n];
                    if hypot2(t.x - x, t.y - y) < (t.radius + radius) * apart {
                        return Ok(true);
                    }
                }
            }
        }
        Ok(false)
    }
}
fn range(min: f64, max: f64, step: f64, margin: f64, floor: bool) -> (i64, i64) {
    let start = (min - margin) / step;
    let start = if floor { start.floor() } else { start.ceil() } as i64;
    let stop = ((max + margin) / step).ceil() as i64 + 2;
    (start, stop)
}
fn rectangle(budget: &Budget, x: (i64, i64), y: (i64, i64)) -> Result<(), Error> {
    budget.candidates(
        ((x.1 - x.0) as usize)
            .checked_mul((y.1 - y.0) as usize)
            .ok_or(Error::Limit)?,
    )
}
struct Context<'a, 'b> {
    raster: &'a Raster<'b>,
    canopy: Option<&'a DecodedCanopy>,
    trees: Vec<Tree>,
    random: Random,
    real: Spatial,
    budget: &'a mut Budget,
}
struct Border<'a,E> {
    parks:&'a [crate::bounded::Polygon],
    environment:&'a mut E,
    plants:&'a mut Vec<super::Plant>,
    occupied:std::collections::BTreeSet<i64>,
    cells:BTreeMap<(i32,i32),[f32;3]>,
}
impl<E:super::Environment> Border<'_,E>{
    fn plant(&mut self,ctx:&mut Context<'_,'_>,x:f64,y:f64,scale:f64,g:&mut Random)->Result<(),Error>{
        if ctx.at(x,y)?!=PARK{return Ok(());}
        let mut inside=false;
        for park in self.parks{
            for ring in park{ctx.budget.take(ring.len())?;}
            if crate::bounded::in_polygon(park,x,y){inside=true;break;}
        }
        if !inside{return Ok(());}
        let reach=0.94*scale;
        for k in 0..8{
            let a=f64::from(k)*std::f64::consts::FRAC_PI_4;
            if ctx.at(x+a.cos()*reach,y+a.sin()*reach)?!=PARK{return Ok(());}
        }
        let key=(x/0.85).floor() as i64*65536+(y/0.85).floor() as i64;
        if self.occupied.contains(&key){return Ok(());}
        let east=(self.environment.height(x+reach,y)?-self.environment.height(x-reach,y)?)/(2.*reach);
        let north=(self.environment.height(x,y+reach)?-self.environment.height(x,y-reach)?)/(2.*reach);
        if hypot2(east,north)>0.7{return Ok(());}
        ctx.budget.bytes(96)?;
        self.occupied.insert(key);
        let kind=if value_noise(x,y,8.,0x7ab5)?+0.14*g.next_unit()>0.57 {1.}else{0.};
        let pose=[x,self.environment.height(x,y)?,y,g.next_unit()*std::f64::consts::TAU,scale,kind,east,north].map(|v|v as f32);
        if !pose.iter().all(|v|v.is_finite()){return Err(Error::Height);}
        let cell=((pose[0]/24.).floor() as i32,(pose[2]/24.).floor() as i32);
        let origin=match self.cells.entry(cell) {
            Entry::Occupied(o)=>*o.get(),
            Entry::Vacant(v)=>{ctx.budget.bytes(144)?;*v.insert([pose[0],pose[1],-pose[2]])}
        };
        ctx.budget.push(self.plants,super::Plant{pose,origin},ctx.budget.limits.cells)
    }
}
impl Context<'_, '_> {
    fn at(&mut self, x: f64, y: f64) -> Result<u8, Error> {
        self.budget.take(1)?;
        self.raster.at(x, y)
    }
    fn young(&mut self, x: f64, y: f64) -> Result<bool, Error> {
        self.budget.take(1)?;
        self.raster.is_young(x, y)
    }
    fn standing(&mut self, x: f64, y: f64) -> Result<i8, Error> {
        self.budget.take(1)?;
        match self.canopy {
            Some(c) => c.standing(x, y),
            None => Ok(-1),
        }
    }
    fn push(&mut self, t: Tree) -> Result<(), Error> {
        self.budget
            .push(&mut self.trees, t, self.budget.limits.trees)
    }
    fn surveyed(&mut self, x: f64, y: f64) -> Result<bool, Error> {
        let i0 = (x / 16.).floor() as i64;
        let j0 = (y / 16.).floor() as i64;
        for i in i0 - 1..=i0 + 1 {
            for j in j0 - 1..=j0 + 1 {
                self.budget.take(1)?;
                for &n in self.real.entries.get(&key(i, j)).into_iter().flatten() {
                    self.budget.take(1)?;
                    let tree = &self.trees[n];
                    let d = hypot2(tree.x - x, tree.y - y);
                    if d < 3.5 {
                        return Ok(true);
                    }
                    if tree.measured.is_none() {
                        continue;
                    }
                    let a =
                        ((y - tree.y).atan2(x - tree.x) / (2. * std::f64::consts::PI) * 8.) % 8.;
                    let t = (a + 8.) % 8.;
                    let k = t.floor() as usize;
                    let reach = tree.outline.map_or(1., |outline| {
                        (outline[k] * (k as f64 + 1. - t) + outline[(k + 1) % 8] * (t - k as f64))
                            / 100.
                    });
                    if d < 0.85 * tree.radius * reach {
                        return Ok(true);
                    }
                }
            }
        }
        Ok(false)
    }
    fn wood_depth(&mut self, x: f64, y: f64) -> Result<f64, Error> {
        let mut depth = 8.;
        for k in 0..8 {
            self.budget.take(1)?;
            let a = k as f64 * std::f64::consts::PI / 4.;
            let c = a.cos();
            let s = a.sin();
            let mut d = 2.;
            while d < depth {
                let v = self.at(x + c * d, y + s * d)?;
                if v != WOOD && v != 255 {
                    depth = d;
                    break;
                }
                d += 2.;
            }
        }
        Ok(depth)
    }
    fn stand_of(&mut self, x: f64, y: f64) -> Result<Tree, Error> {
        self.budget.take(1)?;
        let stand = value_noise(x, y, 40., 0x6a1f)?;
        let pine = (0.3 + (stand - 0.5) * 2.4).clamp(0.04, 0.92);
        let seed = ((x * 8.).floor() as i32 as u32).wrapping_mul(19349663)
            ^ ((y * 8.).floor() as i32 as u32).wrapping_mul(83492791);
        let one = Random::new(seed).next_unit();
        let mut tree = Tree::new(x, y, 0., if one < pine { CONIFER } else { 0 });
        tree.tall =
            0.86 + 0.5 * value_noise(x, y, 55., 0x2d7b)? + if one > 0.96 { 0.35 } else { 0. };
        Ok(tree)
    }
    #[expect(
        clippy::too_many_arguments,
        reason = "Keep the source addWood point/size/edge/ownership/band/RNG parameters explicit"
    )]
    fn add_wood(
        &mut self,
        x: f64,
        y: f64,
        radius: f64,
        edge: f64,
        mine: bool,
        band: i8,
        u: f64,
    ) -> Result<(), Error> {
        let mut t = self.stand_of(x, y)?;
        t.radius = if t.kind == CONIFER {
            radius * 0.8
        } else {
            radius
        };
        t.tall *= 0.6 + 0.4 * edge;
        t.neighbor = !mine;
        self.push(t.band(band, u))
    }
    fn wood(&mut self) -> Result<Spatial, Error> {
        let geo = self.raster.geo();
        let min = [-geo.origin[0], -geo.origin[1]];
        let max = [geo.size[0] - geo.origin[0], geo.size[1] - geo.origin[1]];
        for (step, salt, phase) in [(4.5, 0x5d2a, 0), (3.4, 0x77e1, 1)] {
            let xr = range(min[0], max[0], step, 8., true);
            let yr = range(min[1], max[1], step, 8., true);
            rectangle(self.budget, xr, yr)?;
            for j in yr.0..yr.1 {
                if j as f64 * step >= max[1] + 8. {
                    break;
                }
                for i in xr.0..xr.1 {
                    if i as f64 * step >= max[0] + 8. {
                        break;
                    }
                    self.budget.take(1)?;
                    let mut g = Random::new(lattice_seed(i as i32, j as i32, salt));
                    let x = (i as f64 + g.next_unit()) * step;
                    let y = (j as f64 + g.next_unit()) * step;
                    let mine = x >= min[0] && x < max[0] && y >= min[1] && y < max[1];
                    let size = g.next_unit();
                    let pick = g.next_unit();
                    let tall = if phase == 1 { g.next_unit() } else { 0. };
                    let nx = x.max(min[0] + 0.5).min(max[0] - 0.5);
                    let ny = y.max(min[1] + 0.5).min(max[1] - 0.5);
                    if phase == 0 {
                        let v = self.at(nx, ny)?;
                        let band = self.standing(nx, ny)?;
                        if band == 0 && v != PARK && v != GROVE {
                            continue;
                        }
                        if v == WOOD && !self.young(nx, ny)? {
                            let edge = self.wood_depth(x, y)? / 8.;
                            let rad = (3. + size * 3.2) * (0.55 + 0.45 * edge);
                            let keep = 0.62
                                * (0.25 + 0.75 * edge)
                                * (0.8 + 0.4 * value_noise(x, y, 30., 0x31c5)?);
                            if pick < keep && !self.surveyed(x, y)? {
                                self.add_wood(x, y, rad, edge, mine, band, g.next_unit())?;
                            }
                        } else if mine
                            && ((v == PARK && pick < 0.09) || (v == GROVE && pick < 0.45))
                        {
                            let rad = if band == 0 {
                                1.2 + size * 0.6
                            } else {
                                2.8 + size * 2.8
                            };
                            let kind = if conifer(x, y, 0.08)? { CONIFER } else { 1 };
                            let mut t = Tree::new(
                                x,
                                y,
                                if kind == CONIFER { rad * 0.8 } else { rad },
                                kind,
                            );
                            if band == 0 {
                                t.measured = Some(4. + g.next_unit() * 1.5);
                            }
                            if !self.surveyed(x, y)? {
                                self.push(t.band(band, g.next_unit()))?;
                            }
                        }
                    } else {
                        if self.at(nx, ny)? != WOOD
                            || !self.young(nx, ny)?
                            || self.surveyed(x, y)?
                        {
                            continue;
                        }
                        let edge = self.wood_depth(x, y)? / 8.;
                        if pick
                            > 0.8
                                * (0.4 + 0.6 * edge)
                                * (0.8 + 0.4 * value_noise(x, y, 20., 0x77e1)?)
                        {
                            continue;
                        }
                        let mut t = self.stand_of(x, y)?;
                        t.radius = (1.3 + size * 1.3) * if t.kind == CONIFER { 0.8 } else { 1. };
                        t.tall = 0.55 + 0.25 * tall;
                        t.neighbor = !mine;
                        self.push(t)?;
                    }
                }
            }
        }
        let mut index = Spatial::new(8.);
        for n in 0..self.trees.len() {
            index.index(n, &self.trees, self.budget)?;
        }
        let step = 3.4;
        let xr = range(min[0], max[0], step, 8., true);
        let yr = range(min[1], max[1], step, 8., true);
        rectangle(self.budget, xr, yr)?;
        for j in yr.0..yr.1 {
            if j as f64 * step >= max[1] + 8. {
                break;
            }
            for i in xr.0..xr.1 {
                if i as f64 * step >= max[0] + 8. {
                    break;
                }
                self.budget.take(1)?;
                let mut g = Random::new(lattice_seed(i as i32, j as i32, 0x1b83));
                let x = (i as f64 + g.next_unit()) * step;
                let y = (j as f64 + g.next_unit()) * step;
                let size = g.next_unit();
                let nx = x.max(min[0] + 0.5).min(max[0] - 0.5);
                let ny = y.max(min[1] + 0.5).min(max[1] - 0.5);
                let band = self.standing(nx, ny)?;
                if self.at(nx, ny)? != WOOD
                    || self.young(nx, ny)?
                    || band == 0
                    || self.surveyed(x, y)?
                    || index.covered(&self.trees, x, y, 0., 1.25, 1, self.budget)?
                {
                    continue;
                }
                let edge = self.wood_depth(x, y)? / 8.;
                if edge < 0.4 {
                    continue;
                }
                let mine = x >= min[0] && x < max[0] && y >= min[1] && y < max[1];
                self.add_wood(
                    x,
                    y,
                    (2.4 + size * 1.6) * (0.7 + 0.3 * edge),
                    edge,
                    mine,
                    band,
                    g.next_unit(),
                )?;
                index.index(self.trees.len() - 1, &self.trees, self.budget)?;
            }
        }
        Ok(index)
    }
    fn edge_shrubs(&mut self, index: &mut Spatial) -> Result<(), Error> {
        let geo = self.raster.geo();
        let min = [-geo.origin[0], -geo.origin[1]];
        let max = [geo.size[0] - geo.origin[0], geo.size[1] - geo.origin[1]];
        let mut placed = Spatial::new(4.);
        let step = 2.6;
        let xr = range(min[0], max[0], step, 0., true);
        let yr = range(min[1], max[1], step, 0., true);
        rectangle(self.budget, xr, yr)?;
        for j in yr.0..yr.1 {
            if j as f64 * step >= max[1] {
                break;
            }
            for i in xr.0..xr.1 {
                if i as f64 * step >= max[0] {
                    break;
                }
                self.budget.take(1)?;
                let mut g = Random::new(lattice_seed(i as i32, j as i32, 0x4b9d));
                let x = (i as f64 + g.next_unit()) * step;
                let y = (j as f64 + g.next_unit()) * step;
                let pick = g.next_unit();
                let size = g.next_unit();
                if x < min[0]
                    || x >= max[0]
                    || y < min[1]
                    || y >= max[1]
                    || ![GARDEN, PARK, 40, 100, 140].contains(&self.at(x, y)?)
                {
                    continue;
                }
                let mut near = 0.;
                'near: for k in 0..8 {
                    let a = k as f64 * std::f64::consts::PI / 4.;
                    for d in [2.5, 5.] {
                        if self.at(x + a.cos() * d, y + a.sin() * d)? == WOOD {
                            near = d;
                            break 'near;
                        }
                    }
                }
                if near == 0. || self.surveyed(x, y)? {
                    continue;
                }
                let fade = if near < 3. { 1. } else { 0.55 };
                let patchy = 0.4 + 1.2 * value_noise(x, y, 18., 0x4b9d)?;
                if pick < 0.3 * fade * patchy {
                    let rad = 0.9 + size * 0.8;
                    // Source probes floor((x+i*CELL)/CELL), not floor(x/CELL)+i.
                    let mut crowded = false;
                    'crowded: for di in -1..=1 {
                        for dj in -1..=1 {
                            let key = key(
                                ((x + di as f64 * 4.) / 4.).floor() as i64,
                                ((y + dj as f64 * 4.) / 4.).floor() as i64,
                            );
                            self.budget.take(1)?;
                            for &n in placed.entries.get(&key).into_iter().flatten() {
                                self.budget.take(1)?;
                                let t = self.trees[n];
                                if hypot2(t.x - x, t.y - y) < (t.radius + rad) * 0.7 {
                                    crowded = true;
                                    break 'crowded;
                                }
                            }
                        }
                    }
                    if crowded {
                        continue;
                    }
                    let n = self.trees.len();
                    self.push(Tree::new(x, y, rad, SHRUB))?;
                    placed.index(n, &self.trees, self.budget)?;
                } else if pick > 1. - 0.05 * fade * patchy {
                    let band = self.standing(x, y)?;
                    if band != 0 && !index.covered(&self.trees, x, y, 0., 1., 1, self.budget)? {
                        let kind = if conifer(x, y, 0.3)? { CONIFER } else { 1 };
                        let mut t = Tree::new(x, y, 1.7 + size * 1.1, kind);
                        t.tall = 0.8;
                        self.push(t.band(band, g.next_unit()))?;
                        index.index(self.trees.len() - 1, &self.trees, self.budget)?;
                    }
                }
            }
        }
        Ok(())
    }
    fn clear(&mut self, x: f64, y: f64, rad: f64, inside: f64) -> Result<bool, Error> {
        if self.at(x, y)? != GARDEN {
            return Ok(false);
        }
        for k in 0..8 {
            let a = (k as f64 / 8.) * std::f64::consts::PI * 2.;
            if self.at(x + a.cos() * rad * inside, y + a.sin() * rad * inside)? == 0 {
                return Ok(false);
            }
        }
        Ok(true)
    }
    fn park_clear(&mut self, near:&Spatial,x:f64,y:f64,r:f64,apart:f64)->Result<bool,Error>{
        if self.at(x,y)?!=PARK || self.standing(x,y)?==0 || near.covered(&self.trees,x,y,r,apart,1,self.budget)? {return Ok(false);}
        for k in 0..8 {
            let a=f64::from(k)*std::f64::consts::FRAC_PI_4;
            if self.at(x+a.cos()*(r+0.8),y+a.sin()*(r+0.8))?!=PARK {return Ok(false);}
        }
        Ok(true)
    }
    fn gardens(&mut self,land:Option<&crate::tree_land::Input>,environment:&mut impl super::Environment,plants:&mut Vec<super::Plant>) -> Result<(), Error> {
        let geo = self.raster.geo();
        let min = [-geo.origin[0], -geo.origin[1]];
        let max = [geo.size[0] - geo.origin[0], geo.size[1] - geo.origin[1]];
        let mut near = Spatial::new(8.);
        for n in 0..self.trees.len() {
            near.index(n, &self.trees, self.budget)?;
        }
        for (step, salt, shrubs) in [(8., 0x51f3, false), (5.5, 0x2c9e, true)] {
            let xr = range(min[0], max[0], step, 0., false);
            let yr = range(min[1], max[1], step, 0., false);
            rectangle(self.budget, xr, yr)?;
            for j in yr.0..yr.1 {
                if j as f64 * step >= max[1] {
                    break;
                }
                for i in xr.0..xr.1 {
                    if i as f64 * step >= max[0] {
                        break;
                    }
                    self.budget.take(1)?;
                    let mut g = Random::new(lattice_seed(i as i32, j as i32, salt));
                    let x = (i as f64 + 0.15 + g.next_unit() * 0.7) * step;
                    let y = (j as f64 + 0.15 + g.next_unit() * 0.7) * step;
                    if !shrubs {
                        if g.next_unit() > 0.3 {
                            continue;
                        }
                        let rad = if g.next_unit() < 0.4 {
                            3.8 + g.next_unit() * 2.2
                        } else {
                            1.8 + g.next_unit() * 1.4
                        };
                        let band = self.standing(x, y)?;
                        if band == 0
                            || !self.clear(x, y, rad, 0.6)?
                            || near.covered(&self.trees, x, y, rad, 0.7, 1, self.budget)?
                        {
                            continue;
                        }
                        let t = if conifer(x, y, 0.08)? {
                            Tree::new(x, y, rad * 0.8, CONIFER)
                        } else {
                            Tree::new(x, y, rad, if g.next_unit() < 0.15 { 2 } else { 1 })
                        };
                        self.push(t.band(band, g.next_unit()))?;
                    } else {
                        let park=self.at(x,y)?==PARK;
                        if g.next_unit() > if park{0.24}else{0.1} {
                            continue;
                        }
                        let rad = 0.8 + g.next_unit() * 0.9;
                        if park {
                            if value_noise(x,y,16.,0x593a)?<0.58 || !near.covered(&self.trees,x,y,rad,1.8,1,self.budget)? || !self.park_clear(&near,x,y,rad,0.65)?{continue;}
                            self.push(Tree::new(x,y,rad,SHRUB))?;
                            near.index(self.trees.len()-1,&self.trees,self.budget)?;
                            let mut angle=g.next_unit()*std::f64::consts::TAU;
                            for _ in 0..2{
                                let small=rad*(0.52+0.27*g.next_unit());
                                let distance=(rad+small)*(0.46+0.15*g.next_unit());
                                let bx=x+angle.cos()*distance;
                                let by=y+angle.sin()*distance;
                                if self.park_clear(&near,bx,by,small,0.42)? {
                                    self.push(Tree::new(bx,by,small,SHRUB))?;
                                    near.index(self.trees.len()-1,&self.trees,self.budget)?;
                                }
                                angle+=0.8+g.next_unit()*2.1;
                            }
                            continue;
                        }
                        if !self.clear(x, y, rad + 0.3, 1.)?
                            || near.covered(&self.trees, x, y, rad, 0.7, 1, self.budget)?
                        {
                            continue;
                        }
                        self.push(Tree::new(x, y, rad, SHRUB))?;
                    }
                    near.index(self.trees.len() - 1, &self.trees, self.budget)?;
                }
            }
        }
        if let Some(land)=land && let Some(parks)=land.areas.get("park") && !parks.is_empty() {
            let mut border=Border{parks,environment,plants,occupied:Default::default(),cells:Default::default()};
            for kind in ["path","dirt","pavement"] {
                let Some((_,rings))=land.roads.iter().find(|(k,_)|k==kind) else{continue};
                for polygon in rings {
                    let Some(rim)=polygon.first() else{continue};
                    let mut carry=1.5;
                    let mut cover=0.65;
                    for i in 0..rim.len(){
                        let [x,y]=rim[i];
                        let [ex,ey]=rim[(i+1)%rim.len()];
                        let length=hypot2(ex-x,ey-y);
                        if length==0.{continue;}
                        let ux=(ex-x)/length;
                        let uy=(ey-y)/length;
                        while cover<length{
                            self.budget.take(1)?;
                            let px=x+cover*ux;
                            let py=y+cover*uy;
                            let drift=value_noise(px,py,15.,0x7d13)?;
                            cover+=if drift>0.49{0.95}else{1.65};
                            if drift<0.34{continue;}
                            let seed=((px*16.).floor() as i32).wrapping_mul(19349663)^((py*16.).floor() as i32).wrapping_mul(83492791);
                            let mut g=Random::new(seed as u32);
                            for side in [-1.,1.]{
                                let depth=1.18+0.72*g.next_unit();
                                border.plant(self,px-side*uy*depth,py+side*ux*depth,0.87+g.next_unit()*0.43,&mut g)?;
                                if drift>0.52{
                                    let back=depth+0.65+g.next_unit()*0.75;
                                    border.plant(self,px+ux*0.47-side*uy*back,py+uy*0.47+side*ux*back,0.87+g.next_unit()*0.48,&mut g)?;
                                }
                            }
                        }
                        cover-=length;
                        while carry<length {
                            self.budget.take(1)?;
                            let px=x+carry*ux;
                            let py=y+carry*uy;
                            let patch=value_noise(px,py,19.,0x7d13)?;
                            carry+=(3.2-(patch-0.62)*9.).max(1.35);
                            if patch<0.62{continue;}
                            let mut g=Random::new(lattice_seed((px*8.).floor() as i32,(py*8.).floor() as i32,0));
                            let inset=2.15+1.1*value_noise(px,py,7.,0x3e1f)?+g.next_unit()*0.65;
                            for side in [-1.,1.]{
                                let bx=px-side*uy*inset;
                                let by=py+side*ux*inset;
                                let radius=0.58+0.65*g.next_unit();
                                if !self.park_clear(&near,bx,by,radius,0.65)?{continue;}
                                let mut inside=false;
                                for park in parks {
                                    for ring in park{self.budget.take(ring.len())?;}
                                    if crate::bounded::in_polygon(park,bx,by){inside=true;break;}
                                }
                                if !inside{continue;}
                                let mut t=Tree::new(bx,by,radius,SHRUB);
                                t.flowering=patch>0.68;
                                self.push(t)?;
                                near.index(self.trees.len()-1,&self.trees,self.budget)?;
                            }
                        }
                        carry-=length;
                    }
                }
            }
        }
        Ok(())
    }
    fn canopy_trees(&mut self) -> Result<(), Error> {
        let geo = self.raster.geo();
        let min = [-geo.origin[0], -geo.origin[1]];
        let max = [geo.size[0] - geo.origin[0], geo.size[1] - geo.origin[1]];
        let mut near = Spatial::new(8.);
        for n in 0..self.trees.len() {
            if self.trees[n].kind != SHRUB {
                near.index(n, &self.trees, self.budget)?;
            }
        }
        let step = 3.5;
        let xr = range(min[0], max[0], step, 0., true);
        let yr = range(min[1], max[1], step, 0., true);
        rectangle(self.budget, xr, yr)?;
        for j in yr.0..yr.1 {
            if j as f64 * step >= max[1] {
                break;
            }
            for i in xr.0..xr.1 {
                if i as f64 * step >= max[0] {
                    break;
                }
                self.budget.take(1)?;
                let mut g = Random::new(lattice_seed(i as i32, j as i32, 0x6c3a));
                let x = (i as f64 + 0.15 + g.next_unit() * 0.7) * step;
                let y = (j as f64 + 0.15 + g.next_unit() * 0.7) * step;
                if x < min[0] || x >= max[0] || y < min[1] || y >= max[1] {
                    continue;
                }
                let band = self.standing(x, y)?;
                if band < 1 || self.at(x, y)? == 0 {
                    continue;
                }
                let mut open = true;
                for k in 0..8 {
                    let a = k as f64 * std::f64::consts::PI / 4.;
                    if self.at(x + a.cos() * 1.2, y + a.sin() * 1.2)? <= 1 {
                        open = false;
                        break;
                    }
                }
                if !open || near.covered(&self.trees, x, y, 0., 0.9, 2, self.budget)? {
                    continue;
                }
                let rad = ([0., 1.6, 2.8, 3.6][band as usize]
                    + g.next_unit() * [0., 1., 1.4, 1.6][band as usize])
                    / if band == 1 {
                        0.65
                    } else if band == 3 {
                        1.2
                    } else {
                        1.
                    };
                let t = if conifer(x, y, 0.08)? {
                    Tree::new(x, y, rad * 0.8, CONIFER)
                } else {
                    Tree::new(x, y, rad, 1)
                };
                self.push(t.band(band, g.next_unit()))?;
                near.index(self.trees.len() - 1, &self.trees, self.budget)?;
            }
        }
        Ok(())
    }
}
pub(super) fn place(input: &Input<'_>, land:Option<&crate::tree_land::Input>, environment:&mut impl super::Environment,plants:&mut Vec<super::Plant>, budget: &mut Budget) -> Result<(Vec<Tree>, Random), Error> {
    if input.trees.len() > budget.limits.trees || input.shrubs.len() > budget.limits.trees {
        return Err(Error::Limit);
    }
    if let Some(canopy) = input.canopy
        && (canopy.geo.size != input.raster.geo.size
            || canopy.geo.origin != input.raster.geo.origin)
    {
        return Err(Error::Invalid);
    }
    // Validate all metadata before allocating placement records or invoking queries.
    for t in input.trees {
        budget.take(t.len().checked_add(1).ok_or(Error::Limit)?)?;
        if !(2..=64).contains(&t.len()) || t.iter().any(|v| !v.is_finite() || v.abs() > 1e6) {
            return Err(Error::Invalid);
        }
    }
    for p in input.shrubs {
        budget.take(1)?;
        if !super::coordinate(p[0], p[1]) {
            return Err(Error::Invalid);
        }
    }
    let mut ctx = Context {
        raster: input.raster,
        canopy: input.canopy,
        trees: Vec::new(),
        random: Random::new(42),
        real: Spatial::new(16.),
        budget,
    };
    for t in input.trees {
        let x = t[0];
        let y = t[1];
        let k = t.get(2).copied();
        let kind = if k == Some(1.) {
            CONIFER
        } else if k == Some(3.) {
            SHRUB
        } else if k == Some(2.) {
            2
        } else {
            1
        };
        let top = t.get(3).copied().filter(|v| *v <= 40.);
        let radius = t.get(4).copied();
        let mut tree;
        if let (Some(top), Some(radius)) = (top, radius.filter(|r| *r > 0.)) {
            tree = Tree::new(
                x,
                y,
                radius.clamp(if kind==SHRUB {0.25}else{1.5}, if kind == 1 { 9. } else { 5. }),
                kind,
            );
            tree.measured = Some(top);
            if t.len() >= 13 {
                tree.outline = Some(t[5..13].try_into().unwrap());
            }
            if t.len() == 16 {
                tree.photo = Some(t[13..16].try_into().unwrap());
            }
        } else if kind == SHRUB {
            tree=Tree::new(x,y,0.9+ctx.random.next_unit()*0.7,SHRUB);
        } else if top.is_some() && radius == Some(0.) {
            tree = Tree::new(
                x,
                y,
                if kind == CONIFER { 1. } else { 1.2 } + ctx.random.next_unit() * 0.6,
                kind,
            );
            tree.measured = Some(4. + ctx.random.next_unit() * 1.5);
        } else if k == Some(1.) {
            tree = Tree::new(x, y, 2.6 + ctx.random.next_unit() * 1.8, CONIFER);
        } else if k == Some(2.) {
            tree = Tree::new(x, y, 1.7 + ctx.random.next_unit() * 0.9, 2);
        } else {
            tree = Tree::new(x, y, 3. + ctx.random.next_unit() * 2.5, 1);
        }
        tree.birch=k==Some(4.);
        if k==Some(super::GINKGO) {
            // Upright, open crowns: the surface models read most of them as a low, wide bush.
            tree.ginkgo=true;
            tree.radius=tree.radius.clamp(1.8,3.4);
            tree.measured=Some(tree.measured.unwrap_or(0.).max(tree.radius*3.1));
            tree.outline=None;
            tree.photo=None;
        }
        tree.evergreen=k==Some(3.);
        ctx.push(tree)?;
        ctx.real
            .index(ctx.trees.len() - 1, &ctx.trees, ctx.budget)?;
    }
    let mut wood = ctx.wood()?;
    ctx.edge_shrubs(&mut wood)?;
    let geo = ctx.raster.geo();
    let min = [-geo.origin[0], -geo.origin[1]];
    let max = [geo.size[0] - geo.origin[0], geo.size[1] - geo.origin[1]];
    rectangle(
        ctx.budget,
        (0, (geo.size[0] / 6.).ceil() as i64 + 2),
        (0, (geo.size[1] / 6.).ceil() as i64 + 2),
    )?;
    let mut y = min[1];
    while y < max[1] {
        let mut x = min[0];
        while x < max[0] {
            ctx.budget.take(1)?;
            if ctx.at(x, y)? == 60 && ctx.random.next_unit() < 0.85 && ctx.standing(x, y)? != 0 {
                let t = Tree::new(
                    x + (ctx.random.next_unit() - 0.5),
                    y + (ctx.random.next_unit() - 0.5),
                    1.7 + ctx.random.next_unit() * 0.8,
                    2,
                );
                ctx.push(t)?;
            }
            x += 6.;
        }
        y += 6.;
    }
    ctx.budget.take(ctx.trees.len())?;
    ctx.trees.retain(|t| !t.neighbor);
    ctx.gardens(land,environment,plants)?;
    if input.canopy.is_some() {
        ctx.canopy_trees()?;
    }
    let step = 2.2;
    let xr = range(min[0], max[0], step, 0., false);
    let yr = range(min[1], max[1], step, 0., false);
    rectangle(ctx.budget, xr, yr)?;
    let maximum = ((xr.1 - xr.0) as usize)
        .checked_mul((yr.1 - yr.0) as usize)
        .ok_or(Error::Limit)?;
    let mut found = Vec::new();
    for j in yr.0..yr.1 {
        if j as f64 * step >= max[1] {
            break;
        }
        for i in xr.0..xr.1 {
            if i as f64 * step >= max[0] {
                break;
            }
            ctx.budget.take(1)?;
            let mut g = Random::new(lattice_seed(i as i32, j as i32, 0x3e71));
            let x = (i as f64 + 0.12 + g.next_unit() * 0.76) * step;
            let y = (j as f64 + 0.12 + g.next_unit() * 0.76) * step;
            if x>=min[0] && x<max[0] && y>=min[1] && y<max[1] && ctx.at(x, y)? == SHRUBBERY {
                let found_index=found.len();
                ctx.budget.push(
                    &mut found,
                    (x,y,g.next_unit(),found_index),
                    maximum,
                )?;
            }
        }
    }
    let grow=(found.len() as f64/500.).max(1.).sqrt().min(1.8);
    if found.len()>500 {
        ctx.budget.take(found.len()*found.len().ilog2() as usize)?;
        found.sort_unstable_by(|a,b|a.2.total_cmp(&b.2).then(a.3.cmp(&b.3)));
        found.truncate(500);
    }
    for (x,y,_,_) in found {
        let mut radius=(1.+value_noise(x,y,8.,0xb051)?)*grow;
        for k in 0..8{
            let a=f64::from(k)*std::f64::consts::FRAC_PI_4;
            let mut reach=0.75;
            while reach<radius {
                if !matches!(ctx.at(x+a.cos()*reach,y+a.sin()*reach)?,SHRUBBERY|255){
                    radius=reach;
                    break;
                }
                reach+=0.5;
            }
        }
        ctx.push(Tree::new(x,y,radius,SHRUB))?;
    }
    for &[x, y] in input.shrubs {
        let rad = 0.9 + ctx.random.next_unit() * 0.7;
        ctx.push(Tree::new(x, y, rad, SHRUB))?;
    }
    Ok((ctx.trees, ctx.random))
}

#[cfg(test)]
mod track_tests {
    use super::*;
    #[test]
    fn track_width_depends_on_kind_and_survey_origin() {
        let mut budget=Budget::new(Limits::default());
        let tree=Tree::new(0.,2.,2.,1);
        for (kind,listed) in [("rail",true),("tram",false),("funicular",false)] {
            let rails=[crate::static_tram::Rail{kind:kind.into(),pts:vec![[-10.,0.],[10.,0.]]}];
            assert_eq!(super::super::on_track(&tree,true,&rails,&mut budget),Ok(listed));
            assert_eq!(super::super::on_track(&tree,false,&rails,&mut budget),Ok(true));
        }
    }
}
