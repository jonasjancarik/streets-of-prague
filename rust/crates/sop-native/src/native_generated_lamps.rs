//! Source street/path fill retained by real resident World generations. Generated
//! rows have coordinate-derived appearance and share the existing capped lamp
//! frame, maps, material adapters and Source darkness/clock.
use super::native_street_lamps::{Environment, charge};
use anyhow::{Context, Result, ensure};
use sop_world::{
    bounded::World,
    street_lamps::{Row, Source, lit::Index},
};
use std::{
    mem::size_of,
    sync::{Arc, Weak},
};
const _: () = assert!(sop_world::streaming::NATIVE_CPU_WORLDS <= u128::BITS as usize);
pub const CAP: usize = 16_384;
pub const FIRST: u32 = sop_world::street_lamps::MAX_ROWS as u32;
#[derive(Clone, Copy)]
pub struct Lamp {
    pub row: Row,
    pub deck: Option<f64>,
    level: Option<i32>,
    pub anchors: [[f64; 2]; 2],
    owners: u128,
    serial: u64,
}
impl Lamp {
    pub(crate) fn owner_count(&self) -> u32 {
        self.owners.count_ones()
    }
}
#[derive(Clone, Copy, Default, serde::Serialize)]
pub struct Status {
    pub lamps: usize,
    pub hung: usize,
    pub paths: usize,
    pub bridges: usize,
    pub bridge_pending: usize,
    pub owners: usize,
    pub retired: usize,
    pub shared: usize,
    pub work: u64,
    pub bytes: usize,
    pub near: usize,
    pub truncated: usize,
}
#[derive(Default)]
pub struct State {
    lamps: Vec<Lamp>,
    owners: Vec<Weak<World>>,
    serial: u64,
    post_cells:Vec<(i64,u32)>,
    // Set only after a complete sync. A pending bridge still polls the real
    // deck even when the resident Worlds themselves have not changed.
    indexed_owners: Option<u128>,
    pub status: Status,
}
fn cell(p: [f64; 2]) -> i64 {
    ((p[0] / 100.).floor() as i64 + 2048) * 4096 + (p[1] / 100.).floor() as i64 + 2048
}
impl State {
    pub const fn preparation_bytes()->usize{size_of::<Self>()+CAP*(size_of::<Lamp>()+size_of::<(i64,u32)>())+sop_world::streaming::NATIVE_CPU_WORLDS*size_of::<Weak<World>>()}
    pub fn allocated(&self)->bool{self.lamps.capacity()!=0}
    pub fn new() -> Result<Self> {
        let mut lamps = Vec::new();
        lamps.try_reserve_exact(CAP)?;
        let mut owners = Vec::new();
        owners.try_reserve_exact(sop_world::streaming::NATIVE_CPU_WORLDS)?;
        ensure!(
            lamps.capacity() == CAP && owners.capacity() == sop_world::streaming::NATIVE_CPU_WORLDS,
            "generated lamp exact capacity"
        );
        owners.resize_with(sop_world::streaming::NATIVE_CPU_WORLDS, Weak::new);
        let mut post_cells=Vec::new();post_cells.try_reserve_exact(CAP)?;
        let bytes = post_cells.capacity()*size_of::<(i64,u32)>()+size_of::<Self>()
            + lamps.capacity() * size_of::<Lamp>()
            + owners.capacity() * size_of::<Weak<World>>();
        Ok(Self {
            lamps,
            owners,
            serial: 0,
            post_cells,
            indexed_owners: None,
            status: Status {
                bytes,
                ..Default::default()
            },
        })
    }
    pub fn clear(&mut self) {
        self.lamps.clear();
        self.post_cells.clear();
        self.indexed_owners = None;
        self.owners.iter_mut().for_each(|o| *o = Weak::new());
        self.serial = 0;
        self.status = Status {
            bytes: self.status.bytes,
            ..Default::default()
        };
    }
    pub fn lamp(&self, id: u32) -> Option<&Lamp> {
        id.checked_sub(FIRST)
            .and_then(|i| self.lamps.get(i as usize))
            .filter(|l| l.owners != 0)
    }
    /// Cold parking reads every actual standing generated pole in its tile,
    /// independently of the visible-light/close-model draw cohort.
    pub(crate) fn parking_recipe_count_bound(&self)->usize{self.lamps.len()}
    pub(crate) fn parking_posts(&self,bounds:[f64;4],mut visit:impl FnMut(Row)) {
        for lamp in &self.lamps {let row=lamp.row;
            if lamp.owners!=0&&[0,2,3].contains(&row.kind)&&row.point[0]>=bounds[0]&&row.point[0]<=bounds[2]&&row.point[1]>=bounds[1]&&row.point[1]<=bounds[3] {visit(row);}
        }
    }
    // Same tile ownership as the generated lamps. Only split roads which
    // actually carry a bridge, and only for nearby posts.
    pub(crate) fn on_bridge_road(&self, [x,y]:[f64;2], work:&mut u64)->Result<bool> {
        for world in self.owners.iter().filter_map(Weak::upgrade) {
            for tile in &world.tiles {
                for edge in &tile.metadata.drive {
                    if !edge.bridge && edge.level.is_none_or(|l|l<=0)
                        && edge.levels.as_ref().is_none_or(|v|v.iter().all(|&(_,l)|l<=0)) {continue;}
                    let reach = edge.width.unwrap_or(7.)/2.-0.5;
                    if reach<=0. {continue;}
                    let close = |pair:&[[f64;2]]| {
                        let [a,b]=pair[0];
                        let dx=pair[1][0]-a;
                        let dy=pair[1][1]-b;
                        let d=dx*dx+dy*dy;
                        let t=if d==0. {0.}else{(((x-a)*dx+(y-b)*dy)/d).clamp(0.,1.)};
                        (x-a-dx*t).hypot(y-b-dy*t)<reach
                    };
                    charge(work)?;
                    if !edge.pts.windows(2).any(close) {continue;}
                    for span in sop_world::roads::by_level(edge) {
                        if span.level.map_or(edge.bridge,|l|l>0) && span.pts.windows(2).any(close) {
                            return Ok(true);
                        }
                    }
                }
            }
        }
        Ok(false)
    }
    pub fn samples(&self, point: [f64; 2]) -> Vec<serde_json::Value> {
        let mut nearest: [Option<(f64, &Lamp)>; 8] = [None; 8];
        for l in self
            .lamps
            .iter()
            .filter(|l| l.owners != 0 && l.row.kind != 254)
        {
            let d = (l.row.point[0] - point[0]).hypot(l.row.point[1] - point[1]);
            if let Some(i) = nearest
                .iter()
                .position(|v| v.is_none_or(|(old, _)| d < old))
            {
                for j in (i + 1..8).rev() {
                    nearest[j] = nearest[j - 1];
                }
                nearest[i] = Some((d, l));
            }
        }
        nearest.into_iter().flatten().map(|(distance,l)|serde_json::json!({"id":l.row.id,"point":l.row.point,"kind":l.row.kind,"deck":l.deck,"owner_count":l.owners.count_ones(),"distance":distance,"anchors":if l.row.kind==7{Some(l.anchors)}else{None}})).collect()
    }
    fn within(
        &mut self,
        survey: &Source,
        p: [f64; 2],
        r: f64,
        survey_only: bool,
        owner: u128,
        work: &mut u64,
    ) -> Result<bool> {
        let found = survey.first_within(p, r, work)?;
        if survey_only {
            return Ok(found.is_some());
        }
        let mut first: Option<usize> = None;
        for (i, l) in self.lamps.iter().enumerate() {
            charge(work)?;
            if l.owners != 0
                && l.row.kind != 254
                && (l.row.point[0] - p[0]).hypot(l.row.point[1] - p[1]) < r
                && found.is_none_or(|s| cell(l.row.point) < cell(s.point))
                && first.is_none_or(|j| {
                    (cell(l.row.point), l.serial)
                        < (cell(self.lamps[j].row.point), self.lamps[j].serial)
                })
            {
                first = Some(i);
            }
        }
        if let Some(i) = first {
            self.lamps[i].owners |= owner;
            return Ok(true);
        }
        Ok(found.is_some())
    }
    fn add(&mut self, p: [f64; 2], kind: u8, owner: u128, anchors: [[f64; 2]; 2]) -> Result<()> {
        self.add_at_level(p,kind,owner,anchors,None)
    }
    fn add_at_level(&mut self,p:[f64;2],kind:u8,owner:u128,anchors:[[f64;2];2],level:Option<i32>)->Result<()> {
        let i = self
            .lamps
            .iter()
            .position(|l| l.owners == 0)
            .unwrap_or(self.lamps.len());
        ensure!(i < CAP, "generated lamp retained row cap");
        self.serial = self
            .serial
            .checked_add(1)
            .context("generated lamp insertion order")?;
        let l = Lamp {
            row: Row {
                id: FIRST + i as u32,
                point: p,
                kind,
            },
            deck: None,
            level,
            anchors,
            owners: owner,
            serial: self.serial,
        };
        if i == self.lamps.len() {
            self.lamps.push(l);
        } else {
            self.lamps[i] = l;
        }
        Ok(())
    }
    pub fn sync(
        &mut self,
        survey: &Source,
        lit: Option<&Index>,
        worlds: &[Weak<World>],
        env: &impl Environment,
    ) -> Result<()> {
        let mut current = 0u128;
        let mut work = 0;
        for (i, old) in self.owners.iter_mut().enumerate() {
            if old.strong_count() > 0 && worlds.iter().any(|w| w.ptr_eq(old)) {
                current |= 1u128 << i;
            } else {
                *old = Weak::new();
            }
        }
        // Compare both directions. An expired owner, a replacement at the
        // same tile, a new World or any earlier error requires a full sync.
        if self.indexed_owners.take() == Some(current) && self.status.bridge_pending == 0
            && worlds.iter().all(|world| self.owners.iter().enumerate().any(|(i, old)|
                current & (1u128 << i) != 0 && old.ptr_eq(world)))
        {
            self.indexed_owners = Some(current);
            self.status.work = 0;
            return Ok(());
        }
        let mut retired = 0;
        for l in &mut self.lamps {
            let was = l.owners;
            l.owners &= current;
            if was != 0 && l.owners == 0 {
                retired += 1;
            }
        }
        self.status.retired += retired;
        for world in worlds {
            if self
                .owners
                .iter()
                .any(|w| w.strong_count() > 0 && w.ptr_eq(world))
            {
                continue;
            }
            let Some(world) = world.upgrade() else {
                continue;
            };
            let slot = self
                .owners
                .iter()
                .position(|w| w.strong_count() == 0)
                .context("generated resident owner cap")?;
            let bit = 1u128 << slot;
            ensure!(
                survey.owns(&world.index) && lit.is_none_or(|l| l.owns(&world.index)),
                "generated actual map identity"
            );
            let result = self.fill(survey, lit, &world, bit, &mut work);
            if let Err(e) = result {
                for l in &mut self.lamps {
                    l.owners &= !bit;
                }
                return Err(e);
            }
            self.owners[slot] = Arc::downgrade(&world);
            current |= bit;
        }
        // Deferred bridge spots require the current real deck and neighbour
        // support. Errors retain a pending spot; no invented ground is installed.
        for i in 0..self.lamps.len() {
            let l = self.lamps[i];
            if l.owners == 0 || l.row.kind != 254 {
                continue;
            }
            let p = l.row.point;
            let at = |point| match l.level {
                None => env.deck(point),
                Some(level) => env.support(point,level),
            };
            let Ok(Some(h)) = at(p) else { continue };
            if self.within(survey, p, 20., false, l.owners, &mut work)? {
                self.lamps[i].owners = 0;
                continue;
            }
            let [nx, ny] = l.anchors[0];
            let mut out = 0.;
            let mut pending = false;
            while out < 16. {
                charge(&mut work)?;
                match at([p[0] + nx * (out + 0.5), p[1] + ny * (out + 0.5)]) {
                    Ok(Some(_)) => out += 0.5,
                    Ok(None) => break,
                    Err(_) => {
                        pending = true;
                        break;
                    }
                }
            }
            if pending {
                continue;
            }
            out = (out - 0.6_f64).max(0.);
            let post = [p[0] + nx * out, p[1] + ny * out];
            let Ok(height) = at(post) else { continue };
            self.lamps[i].row.point = post;
            self.lamps[i].row.kind = 3;
            self.lamps[i].deck = height.or(Some(h));
        }
        self.status.lamps = self
            .lamps
            .iter()
            .filter(|l| l.owners != 0 && l.row.kind != 254)
            .count();
        self.status.hung = self
            .lamps
            .iter()
            .filter(|l| l.owners != 0 && l.row.kind == 7)
            .count();
        self.status.bridges = self
            .lamps
            .iter()
            .filter(|l| l.owners != 0 && l.deck.is_some())
            .count();
        self.status.paths = self
            .lamps
            .iter()
            .filter(|l| l.owners != 0 && l.row.kind == 3 && l.deck.is_none())
            .count();
        self.status.bridge_pending = self
            .lamps
            .iter()
            .filter(|l| l.owners != 0 && l.row.kind == 254)
            .count();
        self.status.shared = self
            .lamps
            .iter()
            .filter(|l| l.owners.count_ones() > 1)
            .count();
        self.status.owners = self.owners.iter().filter(|o| o.strong_count() > 0).count();
        self.status.work = work;
        self.index_posts();
        self.indexed_owners = Some(current);
        Ok(())
    }
    fn fill(
        &mut self,
        survey: &Source,
        lit: Option<&Index>,
        world: &World,
        owner: u128,
        work: &mut u64,
    ) -> Result<()> {
        for tile in &world.tiles {
            let walls = &tile.metadata.buildings;
            for (path, edges) in [(false, &tile.metadata.drive), (true, &tile.metadata.walk)] {
                if path && lit.is_none() {
                    continue;
                }
                for e in edges {
                    if (path && e.tunnel)
                        || (!path
                            && ["motorway", "motorway_link", "track", "service"]
                                .contains(&e.hw.as_str()))
                        || (path
                            && (e.bridge
                                || !["footway", "path", "pedestrian", "steps", "cycleway"]
                                    .contains(&e.hw.as_str())))
                    {
                        continue;
                    }
                    ensure!(
                        e.pts
                            .iter()
                            .flatten()
                            .all(|v| v.is_finite() && v.abs() < 200_000.),
                        "generated actual edge coordinates"
                    );
                    let mut next = 15.;
                    let mut s = 0.;
                    let mut side = 1.;
                    for pair in e.pts.windows(2) {
                        let [a, b] = [pair[0], pair[1]];
                        let len = (b[0] - a[0]).hypot(b[1] - a[1]);
                        while next <= s + len {
                            charge(work)?;
                            let t = (next - s) / len;
                            let level = e.levels.as_deref().unwrap_or_default().iter()
                                .rev().find(|&&(at,_)| at<=next).map(|&(_,l)|l).or(e.level);
                            next += 30.;
                            if !path && level.map_or(e.tunnel, |l| l<0) { continue; }
                            let p = [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t];
                            let n = [-(b[1] - a[1]) / len, (b[0] - a[0]) / len];
                            if self.within(survey, p, 20., false, owner, work)? {
                                continue;
                            }
                            let light = if let Some(lit) = lit {
                                lit.at(p, work)?
                            } else {
                                -1
                            };
                            if !path && level.map_or(e.bridge, |l| l>0) {
                                if light == 0 {
                                    continue;
                                }
                                self.add_at_level(p, 254, owner, [[n[0] * side, n[1] * side], [0.; 2]], level)?;
                                side = -side;
                                continue;
                            }
                            if path && (self.within(survey, p, 40., true, 0, work)? || light < 1) {
                                continue;
                            }
                            let l = cast(walls, p, n, work)?;
                            let r = cast(walls, p, [-n[0], -n[1]], work)?;
                            if path {
                                let out = e.width.unwrap_or(0.).max(2.) / 2. + 0.6;
                                let side = if l >= out + 1. {
                                    1.
                                } else if r >= out + 1. {
                                    -1.
                                } else {
                                    0.
                                };
                                if side != 0. {
                                    self.add(
                                        [p[0] + n[0] * out * side, p[1] + n[1] * out * side],
                                        3,
                                        owner,
                                        [[0.; 2]; 2],
                                    )?;
                                }
                                continue;
                            }
                            if lit.is_none() {
                                if !l.is_finite() || !r.is_finite() {
                                    continue;
                                }
                            } else {
                                if light < 1 {
                                    continue;
                                }
                                if l + r > if light > 1 { 18. } else { 26. } {
                                    if self.within(survey, p, 40., true, 0, work)? {
                                        continue;
                                    }
                                    let out = e.width.unwrap_or(0.).max(4.) / 2. + 1.;
                                    let side = if l < out + 1. && r >= out + 1. {
                                        -1.
                                    } else {
                                        1.
                                    };
                                    if (if side > 0. { l } else { r }).min(18.) < out + 1. {
                                        continue;
                                    }
                                    self.add(
                                        [p[0] + n[0] * out * side, p[1] + n[1] * out * side],
                                        0,
                                        owner,
                                        [[0.; 2]; 2],
                                    )?;
                                    continue;
                                }
                            }
                            self.add(
                                p,
                                7,
                                owner,
                                [
                                    [p[0] + n[0] * l, p[1] + n[1] * l],
                                    [p[0] - n[0] * r, p[1] - n[1] * r],
                                ],
                            )?;
                        }
                        s += len;
                    }
                }
            }
        }
        Ok(())
    }
    #[cfg(feature="rapier-physics")]
    pub(crate) fn post_rows(&self,bounds:[f64;4],mut each:impl FnMut(Row)->Result<()>)->Result<()>{
        let min=[(bounds[0]/100.).floor()as i64,(bounds[1]/100.).floor()as i64];let max=[(bounds[2]/100.).floor()as i64,(bounds[3]/100.).floor()as i64];
        ensure!((max[0]-min[0]+1)*(max[1]-min[1]+1)<=9,"actual lamp post body source-cell query bound");
        for x in min[0]..=max[0]{for y in min[1]..=max[1]{let key=(x+2048)*4096+y+2048;let a=self.post_cells.partition_point(|p|p.0<key);let b=self.post_cells.partition_point(|p|p.0<=key);for &(_,slot)in &self.post_cells[a..b]{let l=&self.lamps[slot as usize];if l.owners!=0&&[0,2,3].contains(&l.row.kind)&&l.row.point[0]>=bounds[0]&&l.row.point[0]<=bounds[2]&&l.row.point[1]>=bounds[1]&&l.row.point[1]<=bounds[3]{each(l.row)?;}}}}Ok(())
    }
    #[cfg(feature="rapier-physics")]
    pub(crate) fn owns_post(&self,row:Row)->bool{self.lamp(row.id).is_some_and(|l|l.row.kind==row.kind&&l.row.point.map(f64::to_bits)==row.point.map(f64::to_bits)&&l.owners!=0&&self.owners.iter().enumerate().any(|(i,w)|l.owners&(1u128<<i)!=0&&w.strong_count()>0))}
    fn index_posts(&mut self){self.post_cells.clear();for(i,l)in self.lamps.iter().enumerate(){if l.owners!=0&&[0,2,3].contains(&l.row.kind){self.post_cells.push((cell(l.row.point),i as u32));}}self.post_cells.sort_unstable_by_key(|p|*p);}
    /// Merge after original survey rows in each Source100m cell, then apply its
    ///5600 near truncation. No second6000-pool budget or hidden extra draws.
    pub fn merge_near(&mut self, near: &mut Vec<Row>, point: [f64; 2], radius: f64) {
        self.status.near = 0;
        self.status.truncated = 0;
        for l in self.lamps.iter().filter(|l| {
            l.owners != 0
                && l.row.kind != 254
                && (l.row.point[0] - point[0]).abs() < radius
                && (l.row.point[1] - point[1]).abs() < radius
        }) {
            self.status.near += 1;
            let ck = cell(l.row.point);
            let pos = near.partition_point(|r| {
                let c = cell(r.point);
                c < ck
                    || (c == ck
                        && (r.id < FIRST || self.lamps[(r.id - FIRST) as usize].serial < l.serial))
            });
            if pos >= 5600 {
                self.status.truncated += 1;
                continue;
            }
            if near.len() == 5600 {
                near.pop();
                self.status.truncated += 1;
            }
            near.insert(pos, l.row);
        }
    }
}
pub(crate) fn cast(
    walls: &[sop_world::bounded::Building],
    p: [f64; 2],
    d: [f64; 2],
    work: &mut u64,
) -> Result<f64> {
    let mut best = f64::INFINITY;
    for wall in walls.iter().filter(|w| w.minh < 3.) {
        let Some(ring) = wall.rings.first() else {
            continue;
        };
        for i in 0..ring.len() {
            charge(work)?;
            let a = ring[i];
            let b = ring[(i + 1) % ring.len()];
            // Same Source18m wall neighbourhood, without retaining its temporary grid.
            if a[0].min(b[0]) > p[0] + 18.
                || a[0].max(b[0]) < p[0] - 18.
                || a[1].min(b[1]) > p[1] + 18.
                || a[1].max(b[1]) < p[1] - 18.
            {
                continue;
            }
            let ex = b[0] - a[0];
            let ey = b[1] - a[1];
            let den = d[0] * ey - d[1] * ex;
            if den.abs() < 1e-9 {
                continue;
            }
            let qx = a[0] - p[0];
            let qy = a[1] - p[1];
            let t = (qx * ey - qy * ex) / den;
            let u = (qx * d[1] - qy * d[0]) / den;
            if t > 0. && t < 18. && t < best && (0. ..=1.).contains(&u) {
                best = t;
            }
        }
    }
    Ok(best)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn generated_merge_keeps_source_cell_order_and_original_near_cap() {
        let mut state = State::new().unwrap();
        state.add([0., 0.], 0, 1, [[0.; 2]; 2]).unwrap();
        state.add([-10., 0.], 3, 1, [[0.; 2]; 2]).unwrap();
        let mut near = Vec::with_capacity(5600);
        for id in 0..5600 {
            near.push(Row {
                id,
                point: [0., 0.],
                kind: 0,
            });
        }
        state.merge_near(&mut near, [0.; 2], 100.);
        assert_eq!(near.len(), 5600);
        assert_eq!(near[0].id, FIRST + 1);
        assert_eq!(near[1].id, 0);
        assert_eq!(near[5599].id, 5598);
        assert_eq!(state.status.truncated, 2);
    }
}
