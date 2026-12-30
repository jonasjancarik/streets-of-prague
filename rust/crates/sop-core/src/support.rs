//! Actor-local support selection: an overpass does not lift an actor below it.
//! Ordered transitions follow TileWorld.track/surfaceAt/below in the reference.
use crate::play::Ground;
use serde::{Deserialize, Serialize};
pub const CLIMB: f64 = 1.5;
pub const ROOFTOP: i32 = 10000;
/// Source TileWorld.grid.at for cold, untracked placement only: a genuine
/// positive bridge mask opens blocked base terrain. Tracked actors continue
/// using their selected level/cell; raw base-cell semantics never change.
/// Missing ownership or a declared positive mask with unknown support refuses.
pub fn untracked_cell(world:&impl Ground,x:f64,y:f64)->Option<u8>{
    world.placement_cell(x,y)
}
/// Fallback for providers exposing individual levels instead of a prepared mask.
pub(crate) fn project_cell(world:&(impl Ground + ?Sized),x:f64,y:f64)->Option<u8>{
    if !world.ready(x,y){return None;}
    let base=world.base_cell(x,y);
    if base==0{return Some(0);}
    let mut bridge=false;let mut unknown=false;
    world.each_level(x,y,&mut |level,h|{if level>0&&level!=ROOFTOP{if h.is_finite(){bridge=true;}else{unknown=true;}}});
    if unknown{None}else{Some(if bridge{0}else{base})}
}
#[cfg(test)]
mod cold_cell_tests{
    use super::*;
    #[test]
    fn only_a_bogie_follows_reachable_rails_into_the_portal() {
        struct Portal;
        impl Ground for Portal {
            fn ready(&self, _: f64, _: f64) -> bool { true }
            fn solid(&self, _: f64, _: f64) -> bool { false }
            fn height(&self, x: f64, _: f64) -> f64 { if x > 0. { 19.3 } else { 18. } }
            fn tram_level(&self, x: f64, _: f64) -> Option<i32> {
                Some(if x > 0. { -1 } else { 0 })
            }
            fn level_height(&self, x: f64, y: f64, l: i32) -> f64 {
                match l {
                    -1 if y == 0. => 18.05,
                    -1 if y == 1. => 13.,
                    0 => self.height(x, y),
                    _ => f64::NAN,
                }
            }
        }
        let mut s = Support::default();
        assert_eq!(s.track_tram(&Portal, 0., 0.), 0);
        assert_eq!(s.sample(&Portal, 3.5, 0.), 19.3);
        assert_eq!(s.sample_bogie(&Portal, 3.5, 0.), 18.05);
        assert_eq!(s.sample_bogie(&Portal, 3.5, 1.), 19.3);
        assert_eq!(s.sample_bogie(&Portal, 3.5, 2.), 19.3);
        assert_eq!(s.sample_bogie(&Portal, -3.5, 0.), 18.);
    }
    #[test]
    fn leading_bogie_takes_the_deck_before_the_body_leaves_the_bank() {
        struct Bank;
        impl Ground for Bank {
            fn ready(&self, _: f64, _: f64) -> bool { true }
            fn solid(&self, _: f64, _: f64) -> bool { false }
            fn height(&self, x: f64, _: f64) -> f64 { if x > 0. { 13.2 } else { 13.6 } }
            fn tram_level(&self, x: f64, _: f64) -> Option<i32> {
                Some(i32::from(x > 0.))
            }
            fn level_height(&self, x: f64, y: f64, l: i32) -> f64 {
                match l {
                    1 if y == 0. => 13.75,
                    1 if y == 1. => 18.,
                    0 => self.height(x, y),
                    _ => f64::NAN,
                }
            }
        }
        let mut s = Support::default();
        assert_eq!(s.track_tram(&Bank, 0., 0.), 0);
        assert_eq!(s.sample(&Bank, 3.5, 0.), 13.2);
        assert_eq!(s.sample_bogie(&Bank, 3.5, 0.), 13.75);
        assert_eq!(s.sample_bogie(&Bank, 3.5, 1.), 13.2);
        assert_eq!(s.sample_bogie(&Bank, 3.5, 2.), 13.2);
        assert_eq!(s.sample_bogie(&Bank, -3.5, 0.), 13.6);
    }
    #[test]
    fn tram_retries_until_surveyed_then_reacquires_after_jump() {
        struct Deck(std::cell::Cell<u32>);
        impl Ground for Deck {
            fn ready(&self,_:f64,_:f64)->bool {true}
            fn height(&self,_:f64,_:f64)->f64 {0.}
            fn solid(&self,_:f64,_:f64)->bool {false}
            fn tram_level(&self,x:f64,_:f64)->Option<i32> {
                self.0.set(self.0.get()+1);
                (self.0.get()>1).then_some(if x==0. {2} else {0})
            }
            fn level_height(&self,_:f64,_:f64,l:i32)->f64 {if l==2 {10.}else{0.}}
        }
        let world=Deck(std::cell::Cell::new(0));
        let mut s=Support::default();
        assert_eq!(s.track_tram(&world,0.,0.),0);
        assert_eq!(s.track_tram(&world,0.,0.),2);
        s.track_tram(&world,7.,5.);
        assert_eq!(world.0.get(),2);
        assert_eq!(s.track_tram(&world,14.,10.1),0);
        assert_eq!(world.0.get(),3);
    }
    #[test]
    fn bore_handoff_uses_nearest_reachable_floor_in_source_order() {
        struct Bores;
        impl Ground for Bores {
            fn solid(&self,_:f64,_:f64)->bool {false}
            fn height(&self,_:f64,_:f64)->f64 {30.}
            fn each_level(&self,_:f64,_:f64,visit:&mut dyn FnMut(i32,f64)){
                visit(-2,3.5); visit(-3,4.5); visit(-4,3.75); visit(-5,4.25);
            }
        }
        let mut s=Support{level:Some(-1),height:Some(4.),..Default::default()};
        assert_eq!(s.sample(&Bores,0.,0.),3.75);
        assert_eq!(s.view(&Bores).height(0.,0.),3.75);
        s.grounded=true;
        assert_eq!(s.sample(&Bores,0.,0.),30.);
        assert_eq!(surface_near(&Bores,0.,0.,0,Some(2.)),30.);
        assert_eq!(surface_near(&Bores,0.,0.,ROOFTOP,Some(4.)),30.);
    }
    struct World{ready:bool,level:Option<i32>,height:f64}
    impl Ground for World{
        fn ready(&self,_:f64,_:f64)->bool{self.ready}
        fn height(&self,_:f64,_:f64)->f64{0.}
        fn solid(&self,_:f64,_:f64)->bool{true}
        fn each_level(&self,_:f64,_:f64,v:&mut dyn FnMut(i32,f64)){if let Some(l)=self.level{v(l,self.height);}}
    }
    #[test]
    fn placement_and_synchronous_queries_share_isolation_without_changing_contacts() {
        struct Prepared;
        impl Ground for Prepared {
            fn ready(&self,x:f64,_:f64)->bool { x>=0. }
            fn height(&self,_:f64,_:f64)->f64 { 0. }
            fn solid(&self,_:f64,_:f64)->bool { false }
            fn placement_cell(&self,x:f64,y:f64)->Option<u8> { self.ready(x,y).then_some(254) }
        }
        let world = std::sync::Arc::new(Prepared);
        for (x,expected) in [(-1.,None),(1.,Some(254))] {
            assert_eq!(untracked_cell(&world,x,0.),expected);
            assert_eq!(world.grid_at(x,0.),expected.unwrap_or(255));
            assert_eq!(world.cell_at(x,0.,0,0.),0);
        }
    }
    #[test]
    fn enclosed_ground_affects_cold_guess_but_only_walls_lift_tracked_actors() {
        struct Deck(u8);
        impl Ground for Deck {
            fn height(&self,_:f64,_:f64)->f64 { 0. }
            fn solid(&self,_:f64,_:f64)->bool { self.0 == 255 }
            fn base_cell(&self,_:f64,_:f64)->u8 { self.0 }
            fn has_levels(&self,_:f64,_:f64)->bool { true }
            fn each_level(&self,_:f64,_:f64,v:&mut dyn FnMut(i32,f64)) { v(1,6.); }
            fn level_height(&self,_:f64,_:f64,l:i32)->f64 { if l==1 {6.} else {0.} }
        }
        for (raw,cold,tracked) in [(0,0,0),(254,1,0),(255,1,1)] {
            let world=std::sync::Arc::new(Deck(raw));
            assert_eq!(guess(&world,0.,0.).0,cold);
            let mut actor=Support{level:Some(0),height:Some(0.),..Default::default()};
            assert_eq!(actor.track(&world,0.,0.),tracked);
        }
    }
    #[test]
    fn tracked_ground_reads_only_local_masks_and_preserves_layer_order() {
        use std::cell::Cell;
        #[derive(Default)]
        struct Tile {
            samples: Cell<usize>,
            blockers: Cell<usize>,
            scans: Cell<usize>,
        }
        impl Ground for Tile {
            fn height(&self, _: f64, _: f64) -> f64 {
                self.samples.set(self.samples.get() + 1);
                0.
            }
            fn solid(&self, _: f64, _: f64) -> bool {
                self.blockers.set(self.blockers.get() + 1);
                true
            }
            fn has_levels(&self, _: f64, _: f64) -> bool { true }
            fn each_level(&self, x: f64, _: f64, visit: &mut dyn FnMut(i32, f64)) {
                self.scans.set(self.scans.get() + 1);
                match x as i32 {
                    1 => { visit(3, 10.); visit(2, 6.); }
                    2 => { visit(-1, -1.); visit(1, 1.); }
                    3 => visit(-2, -4.),
                    _ => {}
                }
            }
            fn level_height(&self, x: f64, y: f64, level: i32) -> f64 {
                match (x as i32, level) {
                    (_, 0) => self.height(x, y),
                    (1, 3) => 10., (1, 2) => 6.,
                    (2, -1) => -1., (2, 1) => 1.,
                    (3, -2) => -4.,
                    _ => f64::NAN,
                }
            }
        }
        let tile = Tile::default();
        // Same tile, outside all masks, above a wall, portal tie, and tunnel only.
        for (x, level, height, samples, blockers) in [
            (0., 0, 0., 1, 0), (1., 2, 6., 1, 1), (2., -1, -1., 1, 0), (3., 0, 0., 2, 0),
        ] {
            let mut s = Support { level: Some(0), height: Some(0.), ..Default::default() };
            assert_eq!(s.track(&tile, x, 0.), level);
            assert_eq!(s.height, Some(height));
            assert_eq!((tile.samples.take(), tile.blockers.take(), tile.scans.take()), (samples, blockers, 1));
        }
        let mut s = Support { level: Some(2), height: Some(6.), ..Default::default() };
        assert_eq!(s.track(&tile, 1., 0.), 2);
        assert_eq!((tile.samples.take(), tile.scans.take()), (0, 0));
        assert_eq!(s.track(&tile, 0., 0.), 0);
        assert_eq!(s.height, Some(0.));
    }
    #[test]
    fn cold_global_cell_opens_only_actual_positive_bridge_and_keeps_raw_cells(){
        for(level,height,ready,want)in[(None,0.,true,Some(255)),(Some(-1),4.,true,Some(255)),(Some(ROOFTOP),4.,true,Some(255)),(Some(1),4.,true,Some(0)),(Some(1),f64::NAN,true,None),(Some(1),4.,false,None)]{
            let w=World{ready,level,height};assert_eq!(untracked_cell(&w,0.,0.),want);assert_eq!(w.base_cell(0.,0.),255);assert_eq!(w.cell_at(0.,0.,0,0.),255);
        }
    }
}
#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq)]
#[serde(rename_all = "snake_case")]
pub enum Kind {
    Bridge,
    Tunnel,
    Ground,
}
#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq)]
#[serde(untagged)]
pub enum Hint {
    Number(i32),
    Kind(Kind),
}
#[derive(Clone, Copy, Debug, Default, Deserialize, Serialize)]
pub struct EdgeHint {
    #[serde(default)]
    pub bridge: bool,
    #[serde(default)]
    pub tunnel: bool,
    pub level: Option<i32>,
}
#[derive(Clone, Copy, Debug, Deserialize, Serialize)]
pub struct Overboard {
    pub level: i32,
    pub z: f64,
    #[serde(default)]
    pub down: bool,
}
#[derive(Clone, Debug, Default, Deserialize, Serialize)]
#[serde(default)]
pub struct Support {
    pub level: Option<i32>,
    #[serde(rename = "gz")]
    pub height: Option<f64>,
    pub hint: Option<Hint>,
    #[serde(rename = "roadLevel")]
    pub road_level: Option<i32>,
    pub grounded: bool,
    #[serde(skip)]
    on_rails: bool,
    pub overboard: Option<Overboard>,
    #[serde(rename = "e")]
    pub edge: Option<EdgeHint>,
    #[serde(skip)]
    previous: Option<[f64; 2]>,
    #[serde(skip)]
    road_revision: u64,
}
#[derive(Clone, Copy, Debug)]
pub struct Below {
    pub level: i32,
    pub height: f64,
    pub roof: f64,
}
pub fn below(world: &impl Ground, x: f64, y: f64, z: f64) -> Below {
    let mut b = Below {
        level: 0,
        height: world.terrain_height(x, y),
        roof: f64::INFINITY,
    };
    world.each_level(x, y, &mut |level, h| {
        if level <= 0 {
            return;
        }
        if h > z + CLIMB {
            b.roof = b.roof.min(h);
        } else if h > b.height {
            b.level = level;
            b.height = h;
        }
    });
    b
}
pub fn landing(world: &impl Ground, x: f64, y: f64, z: f64) -> Below {
    let mut b = below(world, x, y, z);
    let top = world.rooftop_at(x, y);
    if top > b.height && top <= z + 0.6 {
        b.height = top;
        b.level = ROOFTOP;
    }
    b
}
pub fn lowest_bridge(world: &impl Ground, x: f64, y: f64) -> Option<(i32, f64)> {
    let mut best = None;
    world.each_level(x, y, &mut |level, h| {
        if level > 0 && best.is_none_or(|(l, _)| level < l) {
            best = Some((level, h));
        }
    });
    best
}
pub fn guess(world: &impl Ground, x: f64, y: f64) -> (i32, f64) {
    let g = world.terrain_height(x, y);
    lowest_bridge(world, x, y)
        .filter(|&(_, h)| h - g < CLIMB || world.base_cell(x, y) != 0)
        .unwrap_or((0, g))
}
pub fn surface(world: &impl Ground, x: f64, y: f64, level: i32) -> f64 {
    let h = world.level_height(x, y, level);
    if h.is_finite() {
        h
    } else {
        world.terrain_height(x, y)
    }
}
/// Source surfaceAt for an offset sample. Only look for a neighbouring
/// level when the current one is absent or at grade, never through a roof.
pub fn surface_near(world:&impl Ground,x:f64,y:f64,level:i32,near:Option<f64>)->f64 {
    let h=world.level_height(x,y,level);
    if level!=0 && h.is_finite() {return h;}
    let ground=if level==0 {h}else{world.terrain_height(x,y)};
    let Some(z)=near else {return ground};
    if level==ROOFTOP || !ground.is_finite() || (ground-z).abs()<=CLIMB {return ground;}
    let mut best=ground;
    let mut distance=CLIMB;
    world.each_level(x,y,&mut |candidate,height|{
        let d=(height-z).abs();
        if candidate!=level && d<distance {
            distance=d;
            best=height;
        }
    });
    best
}
impl Support {
    pub fn sample(&self,world:&impl Ground,x:f64,y:f64)->f64 {
        surface_near(world,x,y,self.level.unwrap_or(0),self.height.filter(|_|!self.grounded))
    }
    /// One end of a car can already be on a bridge or in a tunnel while
    /// its centre is still on open track. The bank can be within CLIMB
    /// too. Prefer the surveyed rail floor if the bogie can reach it.
    pub fn sample_bogie(&self, world: &impl Ground, x: f64, y: f64) -> f64 {
        if self.on_rails && self.level == Some(0)
            && let Some(z) = self.height
            && let Some(l) = world.tram_level(x, y)
            && l != 0
        {
            let h = world.level_height(x, y, l);
            if (h - z).abs() < CLIMB {
                return h;
            }
        }
        self.sample(world, x, y)
    }
    /// Source teleportTo clears level/_tx before awaiting real World readiness.
    /// Other hints/retained height are not fabricated or replaced by ground0.
    pub fn invalidate_teleport_position(&mut self) {
        self.level=None;
        self.previous=None;
    }
    /// Source shore Object.assign(level/gz/_tx/_ty), without a replacement query.
    /// Hints, route fields, grounded and edge metadata keep their source values.
    pub fn restore_surface(&mut self, x: f64, y: f64, level: i32, gz: f64) -> bool {
        if ![x, y, gz].into_iter().all(f64::is_finite) {
            return false;
        }
        self.level = Some(level);
        self.height = Some(gz);
        self.previous = Some([x, y]);
        true
    }
    /// Source fly writes level/gz/_tx/_ty before sync so tracking does not
    /// choose a different surface during the same landing update.
    pub fn place(&mut self, world: &impl Ground, x: f64, y: f64, level: i32) {
        self.level = Some(level);
        self.height = Some(world.level_height(x, y, level));
        self.previous = Some([x, y]);
    }
    /// A missing deck survey is retried even when the tram has not moved.
    pub fn track_tram(&mut self, world: &impl Ground, x: f64, y: f64) -> i32 {
        let jumped = self.previous.is_some_and(|p| (x-p[0]).abs() + (y-p[1]).abs() > 12.);
        if self.level.is_none() || jumped || !self.on_rails {
            let level = world.tram_level(x,y);
            self.on_rails = level.is_some();
            if let Some(level) = level {
                self.hint = Some(Hint::Number(level));
            }
        }
        self.track(world,x,y)
    }
    pub fn track(&mut self, world: &impl Ground, x: f64, y: f64) -> i32 {
        let numeric = match self.hint {
            Some(Hint::Number(l)) => Some(l),
            _ => None,
        };
        let road = self.road_level.or(numeric);
        if let Some(current) = self.level
            && self.previous == Some([x, y])
            && numeric.is_none()
            && road
                .is_none_or(|l| Some(l) == self.level && self.road_revision == world.revision(x, y))
            && (!self.grounded || self.level == Some(0))
        {
            return current;
        }
        if self
            .previous
            .is_some_and(|p| (x - p[0]).abs() + (y - p[1]).abs() > 12.)
        {
            self.level = None;
        }
        self.previous = Some([x, y]);
        if let Some(over) = self.overboard {
            let level = if over.down {
                below(world, x, y, over.z - 1.2 - CLIMB).level
            } else {
                self.level.unwrap_or(over.level)
            };
            self.level = Some(level);
            self.height = Some(surface(world, x, y, level));
            return level;
        }
        if self.level == Some(ROOFTOP) {
            let top = world.level_height(x, y, ROOFTOP);
            if top.is_finite() {
                self.height = Some(top);
                return ROOFTOP;
            }
            self.level = None;
        }
        if let Some(road) = road {
            self.hint = None;
            self.road_revision = world.revision(x, y);
            if road != 0 {
                let h = world.raw_level_height(x, y, road);
                if h.is_finite() {
                    self.level = Some(road);
                    self.height = Some(h);
                    return road;
                }
            }
            self.level = Some(0);
            self.height = Some(world.terrain_height(x, y));
            return 0;
        }
        if !world.has_levels(x, y) || self.grounded {
            self.level = Some(0);
            self.height = Some(world.terrain_height(x, y));
            return 0;
        }
        if self.level.is_none() {
            let hint = self.hint.take().or_else(|| {
                self.edge.map(|e| {
                    Hint::Kind(if e.tunnel {
                        Kind::Tunnel
                    } else if e.bridge {
                        Kind::Bridge
                    } else {
                        Kind::Ground
                    })
                })
            });
            let mut level = match hint {
                Some(Hint::Kind(Kind::Ground)) => Some(0),
                None => Some(guess(world, x, y).0),
                _ => None,
            };
            if level.is_none()
                && let Some(named) = self.edge.and_then(|e| e.level)
            {
                world.each_level(x, y, &mut |l, _| {
                    if l == named {
                        level = Some(named);
                    }
                });
            }
            if level.is_none() {
                let mut found = 0;
                world.each_level(x, y, &mut |l, _| {
                    if (hint == Some(Hint::Kind(Kind::Bridge))) == (l > 0)
                        && (found == 0 || l.abs() < i32::abs(found))
                    {
                        found = l;
                    }
                });
                level = Some(found);
            }
            self.level = level;
        } else if self.level == Some(0) {
            // has_levels is tile-wide. Only a mask at this exact point needs
            // a terrain comparison, and only a positive mask can lift us out
            // of a wall. Most walkers only need the final surface sample.
            let mut terrain = None;
            let mut reach = None;
            let mut reach_d = CLIMB;
            let mut bridge = None;
            world.each_level(x, y, &mut |l, h| {
                if l == 0 {
                    return;
                }
                let g = *terrain.get_or_insert_with(|| world.terrain_height(x, y));
                let d = (h - self.height.unwrap_or(g)).abs().min((h - g).abs());
                if d < reach_d {
                    reach = Some(l);
                    reach_d = d;
                }
                if l > 0 && bridge.is_none_or(|old| l < old) {
                    bridge = Some(l);
                }
            });
            if let Some(l) = reach {
                self.level = Some(l);
            } else if let Some(l) = bridge && world.base_cell(x, y) == 255 {
                self.level = Some(l);
            }
        } else {
            let level = self.level.unwrap();
            let here = world.level_height(x, y, level);
            let z = self.height.unwrap_or_else(|| world.terrain_height(x, y));
            // Only a missing or discontinuous deck can trigger a handoff.
            if !(here.is_nan() || (here - z).abs() > 2. * CLIMB) {
                self.height = Some(if here.is_finite() { here } else { world.terrain_height(x, y) });
                return level;
            }
            let g = world.terrain_height(x, y);
            let mut reach = None;
            let mut reach_d = CLIMB;
            let mut near = 0;
            let mut near_d = f64::INFINITY;
            let mut consider = |l: i32, h: f64| {
                let d = (h - z).abs();
                if d < reach_d && l != 0 {
                    reach = Some(l);
                    reach_d = d;
                }
                if d < near_d {
                    near = l;
                    near_d = d;
                }
            };
            consider(0, g);
            world.each_level(x, y, &mut consider);
            self.level = Some(reach.unwrap_or(if (g - z).abs() < CLIMB { 0 } else { near }));
        }
        let level = self.level.unwrap_or(0);
        self.height = Some(surface(world, x, y, level));
        level
    }
    pub fn view<'a, G: Ground>(&'a self, world: &'a G) -> View<'a, G> {
        View {
            world,
            level: self.level.unwrap_or(0),
            height: self.height.unwrap_or(0.),
            near: self.height.filter(|_|!self.grounded),
        }
    }
}
pub struct View<'a, G: Ground> {
    pub world: &'a G,
    pub level: i32,
    pub height: f64,
    near: Option<f64>,
}
impl<G:Ground> View<'_,G>{
    pub fn walker_stencil(&self,x:f64,y:f64)->bool {
        [[0.,0.],[0.3,0.],[-0.3,0.],[0.,0.3],[0.,-0.3]].into_iter()
            .any(|[dx,dy]|self.world.walker_cell_at(x+dx,y+dy,self.level,self.height)!=0)
    }
}
impl<G: Ground> Ground for View<'_, G> {
    fn road_at(&self, x: f64, y: f64) -> Option<bool> {
        self.world.road_at(x, y)
    }
    fn height(&self, x: f64, y: f64) -> f64 {
        surface_near(self.world,x,y,self.level,self.near)
    }
    fn solid(&self, x: f64, y: f64) -> bool {
        self.world.cell_at(x, y, self.level, self.height) != 0
    }
}
