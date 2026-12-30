//! Source lamps.ts CoreCar head/tail pools and horizontal markers. No solver,
//! gameplay timer/RNG, inferred vehicle, air beam or shadow blocker registry.
/// Read-only genuine picture identity; this owns no actor or CityId lease.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, serde::Serialize)]
pub enum Key {
    Original,
    City(sop_core::city_identity::CityActorId),
}
use anyhow::{Context, Result, ensure};
use sop_core::{driving::Car, presentation::Transform};
use sop_render::street_lamps::{Glow, Pool};
use sop_world::models::headlights::Mount;
use std::mem::size_of;
pub(super) fn bus_mount(
    models: &sop_world::models::bus_service::PreparedBuses,
    class: sop_core::vehicle::FourWheelClass,
) -> Result<Mount> {
    use sop_core::vehicle::FourWheelClass::{Bus, Minibus};
    let slot = match class {
        Bus => 0,
        Minibus => 1,
        _ => anyhow::bail!("bus optics require an actual bus or minibus"),
    };
    let spec = models.metadata.bodies[slot].spec.headlights;
    let mount = Mount {
        forward: spec.forward, across: spec.across, height: spec.height,
        glow: spec.glow, street_reach: spec.street_reach,
    };
    mount.validate()?;
    Ok(mount)
}

pub const MAX_BODIES: usize = 2048;
const _:()=assert!(sop_render::city_cars::MAX_CANDIDATES<=u16::MAX as usize&&sop_render::car_shade::MAX<=MAX_BODIES);
const MAX_POOLS: usize = 6000;
const MAX_GLOWS: usize = 8000;
#[derive(Clone, Copy, Debug)]
pub enum Mode {
    Loose,
    Driven,
}
#[derive(Clone, Copy)]
pub struct Body {
    key: Key,
    point: [f64; 2],
    heading: f64,
    ground: f64,
    below: f64,
    length: f64,
    width: f64,
    height:f64,
    shaped:bool,
    speed: f64,
    loose: bool,
    two: bool,
    broken: u8,
    braking: bool,
    mount: [f64;5],
    has_mount:bool,
    has_reach:bool,
    fitted: bool,
}
impl Body {
    /// Keep ownership, support, activation and braking on the real vehicle.
    /// Translate the accepted lamp mounts with its displayed planar pose.
    pub(crate) fn at_picture(mut self, picture: Transform) -> Self {
        let [x, y, _] = picture.origin;
        let [fx, fy, _] = picture.axes[0];
        if [x, y, fx, fy].into_iter().all(f64::is_finite) && fx * fx + fy * fy > 1e-10 {
            self.point = [x, y];
            self.heading = fy.atan2(fx);
        }
        self
    }

    fn mount(&self)->Option<Mount>{self.has_mount.then(||Mount{forward:self.mount[0],across:self.mount[1],height:self.mount[2],glow:self.mount[3],street_reach:self.has_reach.then_some(self.mount[4])})}
    /// Actual caller-owned Car/support/model packet only. Source lights use its
    /// planar x/y/h and real ground, not a guessed 3D spotlight on a solver proxy.
    #[allow(clippy::too_many_arguments)]
    pub fn from_car(
        key: Key,
        car: &Car,
        mode: Mode,
        ground: f64,
        below: f64,
        transform: Transform,
        mount: Option<Mount>,
        fitted: bool,
    ) -> Result<Self> {
        let d = car.dimensions();
        let two = car.two_wheel().is_some();
        ensure!(
            [
                car.x,
                car.y,
                car.h,
                car.speed(),
                ground,
                below,
                d.length,
                d.width
            ]
            .into_iter()
            .chain(transform.origin)
            .chain(transform.axes.into_iter().flatten())
            .all(f64::is_finite)
                && d.length > 0.
                && d.width > 0.
                && d.length <= 32.
                && d.width <= 8.,
            "real vehicle-light body/support"
        );
        if let Some(m) = mount {
            m.validate()?;
        }
        ensure!(
            !fitted || mount.is_some(),
            "fitted body without actual optic mount"
        );
        Ok(Self {
            key,
            point: [car.x, car.y],
            heading: car.h,
            ground,
            below,
            length: d.length,
            width: d.width,
            height:d.height,
            shaped:!two&&d.height<1.7&&!matches!(car.body_key(),"truck"|"artic"|"bus"|"minibus"|"fire"|"garbage"),
            speed: car.speed(),
            loose: matches!(mode, Mode::Loose),
            two,
            broken: if car.burnt==Some(true) {
                u8::MAX
            } else if two {
                0
            } else {
                car.damage_state().map_or(0, |d| d.broken())
            },
            braking: car.braking,
            mount:mount.map_or([0.;5],|m|[m.forward,m.across,m.height,m.glow,m.street_reach.unwrap_or(0.)]),
            has_mount:mount.is_some(),
            has_reach:mount.is_some_and(|m|m.street_reach.is_some()),
            fitted,
        })
    }
}
#[derive(Clone, Copy, Debug, Default, serde::Serialize)]
pub struct Status {
    pub bodies: usize,
    pub active: usize,
    pub parked: usize,
    pub pending: usize,
    pub pools: usize,
    pub beacon_pools: usize,
    pub glows: usize,
    pub high: usize,
    pub clipped_pools: usize,
    pub clipped_glows: usize,
    pub cpu_bytes: usize,
    pub frame: u64,
}
#[derive(Clone, Copy, serde::Serialize)]
pub struct Sample {
    pub key: Key,
    pub point: [f64; 2],
    pub ground: f64,
    pub high: bool,
    pub two: bool,
    pub loose: bool,
    pub broken: u8,
    pub braking: bool,
    pub mount: Option<Mount>,
    pub fitted: bool,
}
#[derive(Clone,Copy)]
pub struct Shade{pub key:Key,pub picture:sop_render::car_shade::Instance}
#[derive(Default)]
pub struct State {
    colours: [[f32; 3]; 2],
    bodies: Vec<Body>,
    ids: Vec<u16>,
    pub pools: Vec<Pool>,
    pub glows: Vec<Glow>,
    pool_owners:Vec<u16>,
    shade_current:Vec<Shade>,shade_next:Vec<Shade>,shade_pending:bool,shade_sum:f64,shade_next_sum:f64,shade_sequence:u64,shade_scope:Option<u32>,
    pub status: Status,
    shade_view:Option<(sop_render::source_viewpoint::View,Option<[f32;4]>,Option<Key>)>,
    logical_memory:Option<sop_world::streaming::TemporaryCpu>,
}
// Source main.ts see(c) feeds both CarPool and the corresponding driver
// roles. View.radius already includes +10 for lamps. Keep the extra two
// metres on each axis, including box corners outside the inscribed circle.
// No query, population or physics membership is derived from this value.
#[derive(Clone, Copy, Default)]
pub(super) struct PeerView {
    pub view: Option<sop_render::source_viewpoint::View>,
    pub cut: Option<[f32;4]>,
}
impl PeerView {
    pub fn includes(self, point: [f64;2], height:f64) -> bool {
        self.view.is_none_or(|v| drawn(v,self.cut,false,point,height))
    }
    pub fn vehicle(self, v: &sop_core::traffic::CityVehicle) -> bool {
        v.support.height.is_none_or(|z| self.includes([v.car.x, v.car.y], z))
    }
}

/// src/main.ts appends inCar before see(). Only peers are tested against
/// the cutaway and view box. The lamp radius is Source viewRadius + 10 m.
pub(super) fn drawn(
    view: sop_render::source_viewpoint::View,
    cut: Option<[f32; 4]>,
    controlled: bool,
    point: [f64; 2],
    height: f64,
) -> bool {
    controlled || (in_view(view, point) && !cut.is_some_and(|[x, z, y, radius]| {
        radius > 0. && height > f64::from(z)
            && (point[0] - f64::from(x)).hypot(point[1] + f64::from(y)) < f64::from(radius)
    }))
}

pub(super) fn in_view(view: sop_render::source_viewpoint::View, point: [f64; 2]) -> bool {
    (point[0] - view.point[0]).abs() < view.radius + 2.
        && (point[1] - view.point[1]).abs() < view.radius + 2.
}
fn reserve<T>(n: usize) -> Result<Vec<T>> {
    let mut v = Vec::new();
    v.try_reserve_exact(n)?;
    ensure!(v.capacity() == n, "vehicle-light exact bounded buffer");
    Ok(v)
}
impl State {
    pub fn new(requested: bool) -> Result<Self> {
        if !requested {
            return Ok(Self::default());
        }
        let mut s = Self {
            colours: sop_world::models::headlights::colours(),
            bodies: reserve(MAX_BODIES)?,
            ids: reserve(MAX_BODIES)?,
            pools: reserve(MAX_POOLS)?,
            glows: reserve(MAX_GLOWS)?,
            pool_owners:reserve(MAX_POOLS)?,
            shade_current:reserve(sop_render::car_shade::MAX)?,shade_next:reserve(sop_render::car_shade::MAX)?,shade_pending:false,shade_sum:f64::NAN,shade_next_sum:0.,shade_sequence:0,shade_scope:None,
            status: Status::default(),shade_view:None,logical_memory:None,
        };
        s.status.cpu_bytes = size_of::<Self>()
            + s.bodies.capacity() * size_of::<Body>()
            + s.ids.capacity() * size_of::<u16>()
            + s.pools.capacity() * 48
            + s.glows.capacity() * 32+s.pool_owners.capacity()*size_of::<u16>()+(s.shade_current.capacity()+s.shade_next.capacity())*size_of::<Shade>();
        ensure!(
            s.status.cpu_bytes <= 2 * 1024 * 1024,
            "vehicle light fixed CPU kit"
        );
        Ok(s)
    }
    /// Full logical input storage is census funded; Source output caps stay fixed.
    pub fn prepare_logical<T>(&mut self,cache:&sop_world::streaming::Cache<T>,count:usize)->Result<bool>{
        let count=count.max(MAX_BODIES);
        if count>sop_render::city_cars::MAX_CANDIDATES{return Ok(false);}
        if [self.bodies.capacity(),self.ids.capacity(),self.shade_current.capacity(),self.shade_next.capacity()].into_iter().all(|n|n>=count){return Ok(true);}
        let bytes=count*(size_of::<Body>()+size_of::<u16>()+2*size_of::<Shade>())+size_of::<([usize;12],Option<sop_world::streaming::TemporaryCpu>)>();
        let Some(memory)=cache.reserve_temporary_cpu(bytes)else{return Ok(false);};
        let mut bodies=reserve(count)?;let mut ids=reserve(count)?;let mut current=reserve(count)?;let mut next=reserve(count)?;
        bodies.extend_from_slice(&self.bodies);ids.extend_from_slice(&self.ids);current.extend_from_slice(&self.shade_current);next.extend_from_slice(&self.shade_next);
        self.bodies=bodies;self.ids=ids;self.shade_current=current;self.shade_next=next;self.logical_memory=Some(memory);
        self.status.cpu_bytes=size_of::<Self>()+self.bodies.capacity()*size_of::<Body>()+self.ids.capacity()*size_of::<u16>()+self.pools.capacity()*48+self.glows.capacity()*32+self.pool_owners.capacity()*size_of::<u16>()+(self.shade_current.capacity()+self.shade_next.capacity())*size_of::<Shade>();Ok(true)
    }
    pub fn source_shade_view(&mut self,view:sop_render::source_viewpoint::View,cut:Option<[f32;4]>,controlled:Option<Key>){self.shade_view=Some((view,cut,controlled));}
    pub fn shade_in_view(&self,key:Key,point:[f64;2])->bool{
        self.shade_view.is_none_or(|(view,_,controlled)|controlled==Some(key)||in_view(view, point))
    }
    pub fn shade_eligible(&self,key:Key,point:[f64;2],height:f64)->bool{
        self.shade_view.is_none_or(|(view, cut, controlled)| {
            drawn(view, cut, controlled == Some(key), point, height)
        })
    }
    pub fn shade_candidates(&self)->usize{self.shade_current.len()}
    pub fn logical_credit(&self)->usize{self.logical_memory.as_ref().map_or(0,|m|m.bytes())}
    pub(super) fn prepare_cache_handoff<T>(&self,cache:&sop_world::streaming::Cache<T>)->Result<Option<sop_world::streaming::TemporaryCpu>>{
        if self.logical_memory.as_ref().is_none_or(|m|cache.owns_temporary_cpu(m)){return Ok(None);}
        let bytes=self.bodies.capacity()*size_of::<Body>()+self.ids.capacity()*size_of::<u16>()
            +(self.shade_current.capacity()+self.shade_next.capacity())*size_of::<Shade>()
            +size_of::<([usize;12],Option<sop_world::streaming::TemporaryCpu>)>();
        Ok(Some(cache.reserve_temporary_cpu(bytes).context("incoming Cache retained logical light/shade input credit")?))
    }
    pub(super) fn publish_cache_handoff(&mut self,memory:Option<sop_world::streaming::TemporaryCpu>){if let Some(memory)=memory{self.logical_memory=Some(memory);}}
    pub fn can_rebind_accepted_shades(&self,old:u32,next:u32)->bool{old.checked_add(1)==Some(next)&&self.shade_scope.is_none_or(|epoch|epoch==old)}
    /// Picture namespace only: retain accepted world-space rows and sequence.
    /// This does not turn a Car readback into current physical authority.
    pub fn rebind_accepted_shades(&mut self,old:u32,next:u32)->Result<()>{ensure!(self.can_rebind_accepted_shades(old,next),"actual accepted shade stopped namespace");if self.shade_scope.is_some(){self.shade_scope=Some(next);}Ok(())}
    pub fn begin_source(&mut self,epoch:u32){
        if self.shade_scope!=Some(epoch){self.shade_current.clear();self.shade_next.clear();self.shade_sum=f64::NAN;self.shade_sequence=0;self.shade_scope=Some(epoch);}
        self.begin();
    }
    pub fn begin(&mut self) {
        self.bodies.clear();
        self.ids.clear();
        self.pools.clear();self.pool_owners.clear();
        self.glows.clear();
        let bytes = self.status.cpu_bytes;
        let frame = self.status.frame;
        self.status = Status {
            cpu_bytes: bytes,
            frame,
            ..Default::default()
        };
    }
    pub fn pending(&mut self) {
        self.status.pending += 1;
    }
    pub fn push(&mut self, b: Body) -> Result<()> {
        ensure!(
            self.bodies.len() < self.bodies.capacity(),
            "vehicle light body cap"
        );
        self.bodies.push(b);
        Ok(())
    }
    pub fn begin_shades(&mut self,epoch:u32){
        if self.shade_scope!=Some(epoch){self.shade_current.clear();self.shade_sum=f64::NAN;self.shade_sequence=0;self.shade_scope=Some(epoch);}
        self.shade_next.clear();self.shade_pending=false;self.shade_next_sum=0.;
    }
    pub fn finish_shades(&mut self)->Result<()>{
        if self.shade_pending{return Ok(());}
        ensure!(self.shade_next_sum.is_finite(),"Source under-car complete sum");
        // Rebuild this scratch for the shade namespace. Light publication
        // rebuilds it independently; the two accepted cohorts can differ.
        self.ids.clear();self.ids.extend((0..self.shade_next.len()).map(|i|i as u16));
        self.ids.sort_unstable_by_key(|i|match self.shade_next[usize::from(*i)].key{Key::Original=>2,Key::City(id)=>id.encoded()});
        ensure!(self.ids.windows(2).all(|p|self.shade_next[usize::from(p[0])].key!=self.shade_next[usize::from(p[1])].key),"duplicate actual Source under-car owner");
        if self.shade_sum!=self.shade_next_sum||self.shade_current.len()!=self.shade_next.len(){
            self.shade_sequence=self.shade_sequence.checked_add(1).context("Source under-car picture sequence")?;
            self.shade_sum=self.shade_next_sum;std::mem::swap(&mut self.shade_current,&mut self.shade_next);
        }else{for(current,next)in self.shade_current.iter_mut().zip(&self.shade_next){current.key=next.key;}}
        self.shade_next.clear();Ok(())
    }
    pub fn pending_shade(&mut self){self.shade_pending=true;}
    pub fn shade_pending(&self)->bool{self.shade_pending}
    pub fn push_shade(&mut self,key:Key,picture:sop_render::car_shade::Instance,sum:f64)->Result<()>{ensure!(self.shade_next.len()<self.shade_next.capacity(),"complete Source under-car picture exceeds funded capacity");ensure!(sum.is_finite(),"Source under-car update sum");if self.shade_next.len()<sop_render::car_shade::MAX{self.shade_next_sum+=sum;}self.shade_next.push(Shade{key,picture});Ok(())}
    pub fn shade_sequence(&self)->u64{self.shade_sequence}
    pub fn shade_picture(&self)->&[Shade]{&self.shade_current[..self.shade_current.len().min(sop_render::car_shade::MAX)]}
    /// The two intact headlights share a road beam. At low angles their
    /// reflections separate at the actual lens spacing. Each tail light and
    /// any surviving single headlight already have their own offset pool.
    pub fn street_optics(&self) -> impl Iterator<Item = (&Pool, f32)> {
        self.pools.iter().zip(&self.pool_owners).filter_map(|(pool, &owner)| {
            if !matches!(pool.at[3] as u32, 1 | 3) {
                return None;
            }
            let body = &self.bodies[usize::from(owner)];
            let across = if pool.shape[2] > 6. && !body.two && body.broken & 3 == 0 {
                body.mount().map_or(body.width * 0.5 - 0.3, |m| m.across)
            } else {
                0.
            };
            Some((pool, across as f32))
        })
    }

    pub fn pool_owner(&self,index:usize)->Result<Key>{ensure!(self.status.frame>0&&self.pool_owners.len()==self.pools.len(),"Source pool owner current finished frame");let ordinal=*self.pool_owners.get(index).context("Source pool ordinal absent")?;Ok(self.bodies.get(usize::from(ordinal)).context("Source pool actual body absent")?.key)}
    /// Exact accepted Body order; encoded includes the real generation. No
    /// current actor/terrain lookup is permitted on this retained picture.
    pub(crate) fn visit_light_fx(&self,mut visit:impl FnMut(Key,sop_render::light_fx::Roof,Option<Mount>,bool,u8,bool)->Result<()>)->Result<()>{for b in &self.bodies{let owner=match b.key{Key::Original=>2,Key::City(id)=>id.encoded()};visit(b.key,sop_render::light_fx::Roof{point:b.point,heading:b.heading,ground:b.ground,size:[b.length,b.width,b.height],owner},b.mount(),b.two,b.broken,!(b.loose&&b.speed<0.5))?;}Ok(())}
    pub fn spray_bodies(&self, mut visit: impl FnMut(Key, f64, bool) -> Result<()>) -> Result<()> {
        for b in &self.bodies {
            visit(b.key, b.ground, b.loose)?;
        }
        Ok(())
    }
    pub fn shadow_bodies(&self,mut visit:impl FnMut(Key,[f64;2],f64,[f64;2],f64,f64,bool)){for b in &self.bodies{let halves=if b.two{[-0.38*b.length,-0.1*b.width]}else{[b.length*0.5*if b.shaped{-1.}else{1.},b.width*0.5]};visit(b.key,b.point,b.heading,halves,b.ground,if b.two{1.1f64.min(b.height*0.7)}else{b.height},b.two&&!b.loose);}}
    pub fn samples(&self) -> [Option<Sample>; 8] {
        let mut out = [None; 8];
        for (o, b) in out.iter_mut().zip(&self.bodies) {
            *o = Some(Sample {
                key: b.key,
                point: b.point,
                ground: b.ground,
                high: b.ground - b.below > 4.,
                two: b.two,
                loose: b.loose,
                broken: b.broken,
                braking: b.braking,
                mount: b.mount(),
                fitted: b.fitted,
            });
        }
        out
    }
    #[cfg(test)]
    fn finish(&mut self, on: f64, street: bool, pools: usize, glows: usize) -> Result<()> {
        self.finish_at(on, street, pools, glows, |body, _| Some(body.below))
    }
    pub fn finish_at(
        &mut self,
        on: f64,
        street: bool,
        static_pools: usize,
        static_glows: usize,
        mut terrain: impl FnMut(&Body, [f64; 2]) -> Option<f64>,
    ) -> Result<()> {
        ensure!(
            on.is_finite()
                && (0. ..=1.).contains(&on)
                && static_pools <= MAX_POOLS
                && static_glows <= MAX_GLOWS,
            "vehicle light whole base frame"
        );
        // Shades may publish first and use a larger cohort. Never interpret
        // their ordinals as light-body indices, or append beyond paid scratch.
        ensure!(self.bodies.len()<=self.ids.capacity(),"funded vehicle light ordinal scratch");
        self.ids.clear();self.ids.extend((0..self.bodies.len()).map(|i|i as u16));
        self.ids.sort_unstable_by_key(|i|match self.bodies[usize::from(*i)].key{Key::Original=>2,Key::City(id)=>id.encoded()});
        ensure!(
            self.ids.windows(2).all(|p| self.bodies[usize::from(p[0])].key != self.bodies[usize::from(p[1])].key),
            "duplicate actual vehicle light owner"
        );
        self.status.bodies = self.bodies.len();
        self.status.frame = self
            .status
            .frame
            .checked_add(1)
            .context("vehicle light frame exhausted")?;
        if on <= 0.005 {
            return Ok(());
        }
        let [head, tail] = self.colours;
        let pc = MAX_POOLS - static_pools;
        let gc = MAX_GLOWS - static_glows;
        for (ordinal,b) in self.bodies.iter().enumerate() {
            if b.loose && b.speed < 0.5 {
                self.status.parked += 1;
                continue;
            }
            self.status.active += 1;
            let fx = b.heading.cos();
            let fy = b.heading.sin();
            let l = b.length / 2.;
            let w = b.width / 2.;
            let m = b.mount();
            let hh = m.map_or(0.75, |m| m.height);
            let across = m.map_or(w - 0.3, |m| m.across);
            let origin = m.map_or(l, |m| m.forward);
            let forward = m.map_or(l - 0.05, |m| m.forward);
            let start = self.pools.len();
            let high_before = self.status.high;
            let clipped_before = self.status.clipped_pools;
            let mut missing = false;
            let brake = if b.braking { 2.4 } else { 1. };
            let heads = b.broken & 3;
            let mut add = |p: [f64; 2],
                           dir: [f64; 2],
                           len: f64,
                           wid: f64,
                           c: [f32; 3],
                           intensity: f64,
                           up: f64| {
                if self.pools.len() >= pc {
                    self.status.clipped_pools += 1;
                    return;
                }
                // lamps.ts add(): DECK compares carZ with terrain at this
                // exact bumper or offset surviving optic, before f32 packing.
                let Some(below) = terrain(b, p).filter(|z| z.is_finite()) else {
                    missing = true;
                    return;
                };
                let high = b.ground - below > 4.;
                self.pools.push(Pool {
                    at: [
                        p[0] as f32,
                        -p[1] as f32,
                        b.ground as f32,
                        if high { 3. } else { 1. },
                    ],
                    shape: [dir[0] as f32, -dir[1] as f32, len as f32, wid as f32],
                    colour: [
                        c[0] * intensity as f32,
                        c[1] * intensity as f32,
                        c[2] * intensity as f32,
                        up as f32,
                    ],
                });
                self.pool_owners.push(ordinal as u16);self.status.high += usize::from(high);
            };
            if heads == 0 {
                add(
                    [b.point[0] + fx * origin, b.point[1] + fy * origin],
                    [fx, fy],
                    if b.two { 16. } else { 24. },
                    if b.two { 3. } else { 5. },
                    head,
                    if b.two { 1.2 } else { 2.2 },
                    hh,
                )
            } else if heads < 3 {
                let side = if heads == 1 { -across } else { across };
                add(
                    [
                        b.point[0] + fx * origin - fy * side,
                        b.point[1] + fy * origin + fx * side,
                    ],
                    [fx, fy],
                    22.,
                    3.2,
                    head,
                    1.3,
                    hh,
                )
            }
            for side in if b.two { &[0.][..] } else { &[-1., 1.][..] } {
                let x = side * (w - 0.3);
                if b.broken & if *side > 0. { 4 } else { 8 } == 0 {
                    add(
                        [b.point[0] - fx * l - fy * x, b.point[1] - fy * l + fx * x],
                        [-fx, -fy],
                        if b.two { 2. } else { 3.5 },
                        if b.two { 0.6 } else { 1.2 },
                        tail,
                        (if b.two { 0.3 } else { 0.22 }) * brake,
                        0.75,
                    )
                }
            }
            if missing {
                // A neighbour may be streaming across a tile seam. Keep
                // the body for shadows, but never publish half its optics.
                self.pools.truncate(start);
                self.pool_owners.truncate(start);
                self.status.high = high_before;
                self.status.clipped_pools = clipped_before;
                self.status.active -= 1;
                self.status.pending += 1;
                continue;
            }
            // The broad horizontal discs are map markers. A cycle has no car
            // mount, but its own mesh already shows the head and brake lamps.
            // Keep both pools above, including the beam that lights the road.
            if street && b.two {
                continue;
            }
            for (along, c, size, left) in [
                (forward, head, m.map_or(0.9, |m| m.glow), 1u8),
                (-l - 0.05, tail, if b.braking { 0.8 } else { 0.5 }, 4),
            ] {
                // Exact Source current fitted optics suppress their own duplicate markers.
                if m.is_some_and(|m| {
                    street
                        && if m.street_reach.is_none() {
                            left == 1
                        } else {
                            b.fitted
                        }
                }) {
                    continue;
                }
                for side in if b.two { &[0.][..] } else { &[-1., 1.][..] } {
                    if b.broken & if *side > 0. { left } else { left * 2 } != 0 {
                        continue;
                    }
                    if self.glows.len() >= gc {
                        self.status.clipped_glows += 1;
                        continue;
                    }
                    let x = side * if left == 1 { across } else { w - 0.3 };
                    self.glows.push(Glow {
                        at: [
                            (b.point[0] + fx * along - fy * x) as f32,
                            (b.ground + if left == 1 { hh } else { 0.75 }) as f32,
                            (-(b.point[1] + fy * along + fx * x)) as f32,
                            size as f32,
                        ],
                        colour: [c[0] * 0.8, c[1] * 0.8, c[2] * 0.8, 0.],
                    });
                }
            }
        }
        self.status.pools = self.pools.len();
        self.status.glows = self.glows.len();
        Ok(())
    }
}
pub use sop_render::street_lamps::ServiceBar as Bar;
pub fn own_bar(car: &Car) -> Option<Bar> {
    use sop_core::traffic::CityVehicle;
    if car.burnt == Some(true) || car.beacon == Some(sop_core::driving::Beacon::Off) {return None;}
    if CityVehicle::supported_police_body(car) {Some(Bar::Police)}
    else if CityVehicle::supported_fire_body(car) {Some(Bar::Fire)}
    else if CityVehicle::supported_ambulance_body(car) {Some(Bar::Ambulance)}
    else {None}
}

impl State {
    // lamps.ts flashing follows all tail lights, including when a loose car's
    // own headlamps are off. Match only a car in this accepted picture.
    pub fn spill(&mut self, id:u64, bar:Bar, time:f64, static_count:usize,
        mut terrain:impl FnMut([f64;2])->Option<f64>) -> Result<()> {
        ensure!(static_count<=MAX_POOLS && time.is_finite(),"service light frame");
        let Ok(i)=self.ids.binary_search_by_key(&id,|&ordinal|match self.bodies[usize::from(ordinal)].key {
            Key::Original=>2,Key::City(key)=>key.encoded()
        }) else {return Ok(())};
        let ordinal=self.ids[i];
        let b=&self.bodies[usize::from(ordinal)];
        if b.key==Key::Original {return Ok(())}
        let room=MAX_POOLS-static_count-self.pools.len();
        let reach=bar.reach();
        let (sin,cos)=b.heading.sin_cos();
        let mut pair=[None,None];
        for (i,lit) in bar.flash(time).into_iter().take(room).enumerate() {
            let side=if i==0 {0.5} else {-0.5};
            let p=[b.point[0]-sin*side*b.width,b.point[1]+cos*side*b.width];
            let Some(z)=terrain(p).filter(|z|z.is_finite()) else {self.pending();return Ok(())};
            let rgb=match (bar,i) {
                (Bar::Ambulance,0)=>[1.,0.045,0.065],
                (Bar::Refuse,_)=>[1.,0.55,0.1],
                _=>[0.12,0.38,1.],
            };
            let gain=0.12+1.9*f64::from(lit);
            pair[i]=Some(Pool{
                at:[p[0] as f32,-p[1] as f32,b.ground as f32,if b.ground-z>4. {2.}else{0.}],
                shape:[1.,-0.,reach,reach],
                colour:[(rgb[0]*gain)as f32,(rgb[1]*gain)as f32,(rgb[2]*gain)as f32,(b.height+0.25)as f32],
            });
        }
        self.status.clipped_pools+=2usize.saturating_sub(room);
        for pool in pair.into_iter().flatten(){
            self.status.high+=usize::from(pool.at[3]==2.);
            self.status.beacon_pools+=1;
            self.pools.push(pool);self.pool_owners.push(ordinal);
        }
        self.status.pools=self.pools.len();
        Ok(())
    }
}
#[cfg(test)]
mod tests {
    #[test]
    fn service_spill_tracks_real_owner_strobe_sides_and_full_bank() {
        use sop_core::{vehicle::{self,FourWheelClass::*},driving::Beacon};
        let budget=sop_core::network::GraphBudget::new(Default::default());
        let ids=sop_core::city_identity::CityIds::new(&budget,2).unwrap();
        let lease=ids.allocate().unwrap();
        let id=lease.id();
        let mut s=State::new(true).unwrap();
        for (class,bar,reach,rate,left,right) in [
            (Police,Bar::Police,19.,1.4,[0.12,0.38,1.],[0.12,0.38,1.]),
            (Fire,Bar::Fire,24.,1.2,[0.12,0.38,1.],[0.12,0.38,1.]),
            (Ambulance,Bar::Ambulance,18.,1.6,[1.,0.045,0.065],[0.12,0.38,1.]),
            (Garbage,Bar::Refuse,14.,1.,[1.,0.55,0.1],[1.,0.55,0.1]),
        ] {
            let mut c=Car::from_profile(vehicle::profile(class,None).unwrap(),10.,20.,0.).unwrap();
            assert!(own_bar(&c)==(class!=Garbage).then_some(bar));
            c.beacon=Some(Beacon::Off);assert!(own_bar(&c).is_none());
            c.beacon=None;c.burnt=Some(true);assert!(own_bar(&c).is_none());c.burnt=None;
            let mut b=body(&c,None,Mode::Loose,false);b.key=Key::City(id);
            let half=b.width/2.;let height=b.height+0.25;
            for (phase,gains) in [(0.,[2.02,0.12]),(0.14,[0.12,0.12]),(0.26,[2.02,0.12]),(0.51,[0.12,2.02]),(0.8,[0.12,2.02])] {
                s.begin();s.push(b).unwrap();s.finish(1.,false,0,0).unwrap();
                s.spill(ids.allocate().unwrap().id().encoded(),bar,0.,0,|_|panic!()).unwrap();
                s.spill(id.encoded(),bar,phase/rate,0,|p|(p[1]>20.).then_some(7.)).unwrap();
                assert_eq!((s.status.pending,s.pools.len()),(1,0));
                s.spill(id.encoded(),bar,phase/rate,0,|p|Some(if p[1]>20.{7.}else{8.})).unwrap();
                assert_eq!((s.status.beacon_pools,s.status.high,s.status.pools),(2,1,2));
                for (i,rgb) in [left,right].into_iter().enumerate(){
                    let p=&s.pools[i];assert_eq!(s.pool_owner(i).unwrap(),Key::City(id));
                    assert_eq!(p.at,[10.,-(20.+if i==0{half}else{-half})as f32,12.,if i==0{2.}else{0.}]);
                    assert_eq!(p.shape,[1.,0.,reach,reach]);
                    assert_eq!(p.colour[3],height as f32);
                    assert_eq!(p.colour[..3],rgb.map(|v|(v*gains[i])as f32));
                }
            }
            s.begin();s.push(b).unwrap();s.finish(1.,false,MAX_POOLS-1,0).unwrap();
            s.spill(id.encoded(),bar,0.,MAX_POOLS-1,|p|{assert!(p[1]>20.);Some(8.)}).unwrap();
            s.spill(id.encoded(),bar,0.,MAX_POOLS-1,|_|panic!()).unwrap();
            assert_eq!((s.status.pools,s.status.clipped_pools),(1,3));
        }
    }

    use super::*;

    #[test]
    fn service_vehicles_keep_their_lease_across_box_corners_and_stacked_roads() {
        use sop_core::{city_identity::CityIds, network::GraphBudget, traffic::CityVehicle, vehicle::{self,FourWheelClass::*}};
        let budget = GraphBudget::new(Default::default());
        let ids = CityIds::new(&budget, 16).unwrap();
        let view = sop_render::source_viewpoint::View {
            point: [0., 0.], height: 100., radius: 118., box_xy: None,
        };
        let corner = PeerView { view: Some(view), cut: None };
        let tunnel = PeerView { cut: Some([119., 4., -119., 6.]), ..corner };
        for (class, paint) in [
            (Bus, CityVehicle::SOURCE_BUS_PAINT), (Minibus, CityVehicle::SOURCE_BUS_PAINT),
            (Ambulance, CityVehicle::SOURCE_AMBULANCE_PAINT), (Fire, CityVehicle::SOURCE_FIRE_PAINT),
            (Police, sop_core::police::Livery::Silver.paint()),
            (Garbage, "#e8701e"), (Truck, "#a03f3f"), (Artic, "#a03f3f"),
        ] {
            let car = Car::from_profile(vehicle::profile(class, None).unwrap(), 119., 119., 0.).unwrap();
            let mut support = sop_core::support::Support::default();
            support.height = Some(5.);
            let v = CityVehicle::from_restored_four_wheel(&budget, &ids, car, support, paint).unwrap();
            let id = v.id();
            assert!(corner.vehicle(&v));
            assert!(!tunnel.vehicle(&v));
            assert!(PeerView { cut: Some([119., 5., -119., 6.]), ..corner }.vehicle(&v));
            assert!(!PeerView { view: Some(sop_render::source_viewpoint::View { point: [-1., 0.], ..view }), ..corner }.vehicle(&v));
            assert!(corner.vehicle(&v));
            assert_eq!(v.id(), id);
            assert_eq!(ids.available(), 15);
        }
        assert_eq!(ids.available(), 16);
    }

    #[test]
    fn spray_and_shade_keep_the_driven_car_and_apply_strict_peer_boundaries() {
        let view = sop_render::source_viewpoint::View { point: [10.,20.], height: 20., radius: 20., box_xy: None };
        let cut = Some([10.,11.,-20.,3.]);
        for point in [[10.,20.], [32.,20.], [10.,-2.], [10.,500.]] {
            assert!(drawn(view, cut, true, point, 12.));
            assert!(!drawn(view, cut, false, point, 12.));
        }
        assert!(drawn(view, cut, false, [10.,20.], 11.));
        assert!(drawn(view, cut, false, [13.,20.], 12.));
        assert!(drawn(view, None, false, [31.999,20.], 12.));
    }

    #[test]
    fn actual_census_inputs_keep_source_shade_pool_limits_and_paid_ownership() {
        let count=2049;
        let cache=sop_world::streaming::Cache::<()>::new(Default::default()).unwrap();
        let tiny=sop_world::streaming::Cache::<()>::new(sop_world::streaming::Budget{cpu_bytes:1,..Default::default()}).unwrap();
        let (c,m)=source();let mut state=State::new(true).unwrap();
        assert!(!state.prepare_logical(&tiny,count).unwrap());
        assert_eq!(state.logical_credit(),0);
        assert!(state.prepare_logical(&cache,count).unwrap());
        let credit=state.logical_credit();assert!(credit>0);
        let ids=sop_core::city_identity::CityIds::new_with_parked_pool(&sop_core::network::GraphBudget::new(Default::default()),1024,0,count).unwrap();
        let pool=ids.parked_pool().unwrap();let leases:Vec<_>=(0..count).map(|_|pool.allocate().unwrap()).collect();
        state.begin_source(1);state.begin_shades(1);
        let view=sop_render::source_viewpoint::View{point:[10.,20.],height:20.,radius:20.,box_xy:None};
        let controlled=Key::City(leases[0].id());state.source_shade_view(view,Some([10.,11.,-20.,3.]),Some(controlled));
        assert!(state.shade_eligible(controlled,[1e5,1e5],100.));
        assert!(!state.shade_eligible(Key::Original,[32.,20.],10.));
        assert!(!state.shade_eligible(Key::Original,[10.,20.],12.));
        assert!(state.shade_eligible(Key::Original,[10.,20.],10.));
        let d=c.dimensions();let picture=sop_render::car_shade::Instance::from_ground(Transform{origin:[10.,20.,12.],axes:c.axes},d.length,d.width).unwrap();
        for lease in &leases {let key=Key::City(lease.id());let mut b=body(&c,m,Mode::Driven,false);b.key=key;state.push(b).unwrap();state.push_shade(key,picture,41.).unwrap();}
        state.finish_shades().unwrap();state.finish(1.,false,0,0).unwrap();
        assert_eq!(state.status.bodies,count);
        assert_eq!(state.shade_candidates(),count);
        assert_eq!(state.shade_picture().len(),sop_render::car_shade::MAX);
        assert_eq!(state.pools.len(),MAX_POOLS);
        assert!(state.status.clipped_pools>0);
        assert_eq!(state.shade_picture()[0].key,controlled);
        for i in 0..state.pools.len(){state.pool_owner(i).unwrap();}
        let sequence=state.shade_sequence();let kept=state.shade_picture()[0].picture.model;
        assert!(state.prepare_logical(&cache,count+1024).unwrap());
        assert_eq!(state.shade_sequence(),sequence);assert_eq!(state.shade_picture()[0].picture.model,kept);
        state.begin_shades(1);state.push_shade(controlled,picture,1.).unwrap();state.pending_shade();state.finish_shades().unwrap();
        assert_eq!(state.shade_candidates(),count);
        assert!(state.logical_credit()>credit);
        let foreign=sop_world::streaming::Cache::<()>::new(Default::default()).unwrap();assert!(state.prepare_cache_handoff(&tiny).is_err());assert_eq!(tiny.counts().cpu_bytes,0);
        let prepared=state.prepare_cache_handoff(&foreign).unwrap();assert!(prepared.is_some());assert!(cache.counts().cpu_bytes>0&&foreign.counts().cpu_bytes>0);state.publish_cache_handoff(prepared);
        assert_eq!(cache.counts().cpu_bytes,0);assert!(foreign.owns_temporary_cpu(state.logical_memory.as_ref().unwrap()));assert_eq!(state.shade_sequence(),sequence);assert_eq!(state.shade_picture()[0].picture.model,kept);
        let capacity=state.bodies.capacity();let paid=state.logical_credit();state.begin_source(2);assert_eq!(state.shade_candidates(),0);assert_eq!(state.bodies.capacity(),capacity);assert_eq!(state.logical_credit(),paid);
        drop(state);assert_eq!(cache.counts().cpu_bytes,0);assert_eq!(foreign.counts().cpu_bytes,0);
    }

    fn source() -> (Car, Option<Mount>) {
        let raw = std::fs::read(
            std::env::var_os("SOP_NATIVE_PUBLIC_ROOT").map(std::path::PathBuf::from)
                .unwrap_or_else(||std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../public"))
                .join("cars.glb"),
        )
        .unwrap();
        let source = sop_world::models::traffic::PreparedTrafficBodies::decode(&raw).unwrap();
        (
            Car::new(10., 20., 0.),
            source.headlamp(sop_core::vehicle::FourWheelClass::Hatch),
        )
    }
    fn body(c: &Car, m: Option<Mount>, mode: Mode, fitted: bool) -> Body {
        Body::from_car(
            Key::Original,
            c,
            mode,
            12.,
            5.,
            Transform {
                origin: c.origin,
                axes: c.axes,
            },
            m,
            fitted,
        )
        .unwrap()
    }
    #[test]
    fn sampled_lamp_mount_keeps_ground_identity_and_braking() {
        let mut car = Car::new(10., 20., 0.);
        car.braking = true;
        let original = body(&car, None, Mode::Driven, false);
        let pose = Transform {
            origin: [10.125, 19.75, 12.5],
            axes: [[0.,1.,0.],[-1.,0.,0.],[0.,0.,1.]],
        };
        let shown = original.at_picture(pose);
        assert_eq!(shown.point, [10.125, 19.75]);
        assert_eq!(shown.heading, std::f64::consts::FRAC_PI_2);
        assert_eq!((shown.key, shown.ground, shown.below, shown.braking), (Key::Original, 12., 5., true));
        assert_eq!([car.x, car.y], original.point);
        let upright = Transform { axes: [[0.,0.,1.],[0.,1.,0.],[-1.,0.,0.]], ..pose };
        assert_eq!(original.at_picture(upright).point, original.point);
    }

    #[test]
    fn production_bus_pages_supply_their_own_beam_and_glow_mounts() {
        use sop_core::vehicle::{self, FourWheelClass::*};
        let root = std::env::var_os("SOP_NATIVE_PUBLIC_ROOT").map(std::path::PathBuf::from)
            .unwrap_or_else(|| std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../public"));
        let drivers = std::fs::read(root.join("car-drivers.glb")).unwrap();
        let models = sop_world::models::bus_service::PreparedBuses::from_portable(&drivers).unwrap();
        assert!(bus_mount(&models, Truck).is_err());
        let mut state = State::new(true).unwrap();
        for (class, forward, across) in [(Bus, 6.02, 0.81), (Minibus, 3.77, 0.635)] {
            let mount = bus_mount(&models, class).unwrap();
            assert_eq!((mount.forward, mount.across, mount.height, mount.glow), (forward, across, 0.725, 0.34));
            let c = Car::from_profile(vehicle::profile(class, None).unwrap(), 10., 20., 0.).unwrap();
            for street in [false, true] {
                state.begin_source(1);
                state.push(body(&c, Some(mount), Mode::Driven, false)).unwrap();
                state.finish(1., street, 0, 0).unwrap();
                assert_eq!(state.pools.len(), 3);
                assert_eq!(state.pools[0].at[0], (10. + forward) as f32);
                assert_eq!(state.pools[0].colour[3], 0.725);
                assert_eq!(state.glows.len(), if street { 2 } else { 4 });
            }
            state.begin_source(1);
            state.push(body(&c, Some(mount), Mode::Loose, false)).unwrap();
            state.finish(1., false, 0, 0).unwrap();
            assert!(state.pools.is_empty() && state.glows.is_empty());
        }
    }

    #[test]
    fn source_heavy_dimensions_feed_default_headlights_glows_and_shadow_bounds(){
        use sop_core::vehicle::{self,FourWheelClass};
        for class in [FourWheelClass::Truck,FourWheelClass::Artic,FourWheelClass::Garbage]{
            let c=Car::from_profile(vehicle::profile(class,None).unwrap(),10.,20.,0.).unwrap();let d=c.dimensions();
            let mut s=State::new(true).unwrap();s.begin_source(1);s.begin_shades(1);s.push(body(&c,None,Mode::Driven,false)).unwrap();
            let picture=sop_render::car_shade::Instance::from_ground(Transform{origin:[10.,20.,12.],axes:c.axes},d.length,d.width).unwrap();
            s.push_shade(Key::Original,picture,41.).unwrap();s.finish(1.,false,0,0).unwrap();s.finish_shades().unwrap();
            assert_eq!(s.shade_picture().len(),1);let sequence=s.shade_sequence();let kept=s.shade_picture()[0].picture.model;
            s.begin_source(1);s.begin_shades(1);s.push(body(&c,None,Mode::Driven,false)).unwrap();s.push_shade(Key::Original,picture,41.).unwrap();s.finish(1.,false,0,0).unwrap();s.finish_shades().unwrap();
            assert_eq!(s.shade_sequence(),sequence,"unchanged Source picture uploaded again");
            s.begin_source(1);s.begin_shades(1);s.push(body(&c,None,Mode::Driven,false)).unwrap();s.pending_shade();s.finish(1.,false,0,0).unwrap();s.finish_shades().unwrap();
            assert_eq!(s.shade_sequence(),sequence);assert_eq!(s.shade_picture()[0].picture.model,kept,"held support erased accepted shade");
            assert_eq!((s.status.pools,s.status.glows),(3,4));
            assert!((f64::from(s.pools[0].at[0])-(10.+d.length/2.)).abs()<1e-5);
            assert!((f64::from(s.glows[0].at[0])-(10.+d.length/2.-0.05)).abs()<1e-5);
            assert!((f64::from(s.glows[0].at[1])-12.75).abs()<1e-5);
            let mut count=0;s.shadow_bodies(|key,point,heading,halves,ground,height,two|{
                assert_eq!(key,Key::Original);assert_eq!(point,[10.,20.]);assert_eq!(heading,0.);
                assert_eq!(halves,[d.length/2.,d.width/2.]);assert_eq!(ground,12.);assert_eq!(height,d.height);assert!(!two);count+=1;
            });assert_eq!(count,1);
            assert!(!s.can_rebind_accepted_shades(1,3));s.rebind_accepted_shades(1,2).unwrap();assert_eq!(s.shade_sequence(),sequence);assert_eq!(s.shade_picture()[0].picture.model,kept);assert!(s.rebind_accepted_shades(1,2).is_err());
            s.begin_source(2);s.begin_shades(2);s.push_shade(Key::Original,picture,42.).unwrap();s.finish_shades().unwrap();assert_eq!(s.shade_sequence(),sequence+1,"first fresh picture reused an old upload sequence");
        }
    }
    #[test]
    fn actual_pool_ordinals_resolve_full_identity_and_reset_with_frame() {
        let (c,m)=source();let budget=sop_core::network::GraphBudget::new(Default::default());
        let ids=sop_core::city_identity::CityIds::new(&budget,1).unwrap();
        let lease=ids.allocate().unwrap();let first=lease.id();
        let mut b=body(&c,m,Mode::Driven,false);b.key=Key::City(first);
        let mut s=State::new(true).unwrap();s.begin();s.push(b).unwrap();s.finish(1.,false,0,0).unwrap();
        assert_eq!(s.pools.len(),3);for i in 0..3{assert_eq!(s.pool_owner(i).unwrap(),Key::City(first));}
        s.pool_owners[0]=u16::MAX;assert!(s.pool_owner(0).is_err());
        s.begin();assert!(s.pool_owner(0).is_err());drop(lease);
        let lease=ids.allocate().unwrap();let second=lease.id();assert_eq!(first.slot(),second.slot());assert_ne!(first,second);
        b.key=Key::City(second);s.push(b).unwrap();s.finish(1.,false,0,0).unwrap();
        assert_eq!(s.pool_owner(0).unwrap(),Key::City(second));
        // Real cold publication can finish more shade rows than light bodies
        // before filling lights. Both keep their own full-ID/ordinal meaning.
        let bytes=s.status.cpu_bytes;let capacity=s.ids.capacity();
        let d=c.dimensions();let picture=sop_render::car_shade::Instance::from_ground(Transform{origin:[10.,20.,12.],axes:c.axes},d.length,d.width).unwrap();
        s.begin_source(1);s.begin_shades(1);
        s.push_shade(Key::Original,picture,41.).unwrap();s.push_shade(Key::City(second),picture,42.).unwrap();s.finish_shades().unwrap();
        s.push(b).unwrap();s.finish(1.,false,0,0).unwrap();
        assert_eq!(s.shade_picture().len(),2);assert_eq!(s.status.bodies,1);
        for i in 0..s.pools.len(){assert_eq!(s.pool_owner(i).unwrap(),Key::City(second));}
        assert_eq!(s.ids.len(),1);assert_eq!(s.ids.capacity(),capacity);assert_eq!(s.status.cpu_bytes,bytes);
    }
    #[test]
    fn deck_is_sampled_at_each_lamp_and_a_missing_tail_retries_atomically() {
        let (mut c, m) = source();
        let mut s = State::new(true).unwrap();
        let optics = m.unwrap();
        for mask in [0, 1, 2, 3, 4, 8, 15] {
            c.restore_dents(sop_core::damage::DentState::from_saved(None, mask, false).unwrap()).unwrap();
            let b = body(&c, m, Mode::Driven, false);
            let mut origins = Vec::new();
            s.begin();
            s.push(b).unwrap();
            s.finish_at(1., false, 0, 0, |_, p| {
                origins.push(p);
                Some(if p[1] > 20. { 7.999 } else { 8. })
            }).unwrap();
            let mut expected = Vec::new();
            let heads = mask & 3;
            if heads != 3 {
                let side = match heads { 1 => -optics.across, 2 => optics.across, _ => 0. };
                expected.push([10. + optics.forward, 20. + side]);
            }
            for (bit, side) in [(8, -1.), (4, 1.)] {
                if mask & bit == 0 {
                    expected.push([10. - b.length / 2., 20. + side * (b.width / 2. - 0.3)]);
                }
            }
            assert_eq!(origins, expected);
            assert_eq!(s.pools.len(), expected.len());
            for (p, across) in s.street_optics() {
                let pair = heads == 0 && p.shape[2] > 6.;
                assert_eq!(across, if pair { optics.across as f32 } else { 0. });
            }
            assert_eq!(s.status.high, expected.iter().filter(|p| p[1] > 20.).count());
            for (i, p) in expected.iter().enumerate() {
                assert_eq!(s.pools[i].at[3], if p[1] > 20. { 3. } else { 1. });
                assert_eq!(s.pool_owner(i).unwrap(), Key::Original);
            }
        }
        let (c, m) = source();
        for missing in [None, Some(f64::NAN), Some(5.)] {
            s.begin();
            s.push(body(&c, m, Mode::Driven, false)).unwrap();
            s.finish_at(1., false, 0, 0, |_, p| if p[1] > 20. { missing } else { Some(5.) }).unwrap();
            if missing.is_some_and(f64::is_finite) {
                assert_eq!((s.status.high, s.status.pending, s.glows.len()), (3, 0, 4));
            } else {
                assert_eq!((s.status.high, s.status.pending, s.status.active), (0, 1, 0));
                assert!(s.pools.is_empty() && s.pool_owners.is_empty() && s.glows.is_empty());
            }
        }
    }

    #[test]
    fn source_broken_sides_braking_and_real_mount_projection() {
        let (mut c, m) = source();
        let mt = m.unwrap();
        let mut s = State::new(true).unwrap();
        s.begin();
        s.push(body(&c, m, Mode::Driven, false)).unwrap();
        s.finish(1., false, 0, 0).unwrap();
        assert_eq!((s.status.pools, s.status.glows, s.status.high), (3, 4, 3));
        assert!((f64::from(s.pools[0].at[0]) - (10. + mt.forward)).abs() < 1e-5);
        assert_eq!(s.pools[0].at[3], 3.);
        assert_eq!(&s.pools[0].shape[2..], &[24., 5.]);
        let tail = s.pools[1].colour[0];
        c.braking = true;
        c.restore_dents(sop_core::damage::DentState::from_saved(None, 1, false).unwrap())
            .unwrap();
        s.begin();
        s.push(body(&c, m, Mode::Driven, false)).unwrap();
        s.finish(1., false, 0, 0).unwrap();
        assert_eq!((s.pools.len(), s.glows.len()), (3, 3));
        assert_eq!(&s.pools[0].shape[2..], &[22., 3.2]);
        assert!((f64::from(-s.pools[0].at[1]) - (20. - mt.across)).abs() < 1e-5);
        assert!((s.pools[1].colour[0] / tail - 2.4).abs() < 1e-5);
        c.restore_dents(sop_core::damage::DentState::from_saved(None, 15, false).unwrap())
            .unwrap();
        s.begin();
        s.push(body(&c, m, Mode::Driven, false)).unwrap();
        s.finish(1., false, 0, 0).unwrap();
        assert!(s.pools.is_empty() && s.glows.is_empty());
    }
    #[test]
    fn source_parked_day_and_fitted_markers_have_distinct_rules() {
        let (c, m) = source();
        let mut s = State::new(true).unwrap();
        let cap = (s.bodies.capacity(), s.pools.capacity(), s.glows.capacity());
        s.begin();
        s.push(body(&c, m, Mode::Loose, false)).unwrap();
        s.finish(1., false, 0, 0).unwrap();
        assert_eq!(s.status.parked, 1);
        assert!(s.pools.is_empty());
        s.begin();
        s.push(body(&c, m, Mode::Driven, true)).unwrap();
        s.finish(1., true, 0, 0).unwrap();
        assert_eq!(s.pools.len(), 3);
        assert!(
            s.glows.is_empty(),
            "actual fitted street optics must not receive duplicate markers"
        );
        // A paused/recreated device receives the same real fitted-body packet
        // after its new static base; no simulation is needed to restore the tail.
        let held_car=serde_json::to_value(&c).unwrap();
        // All three public vec4 fields, bit-for-bit (including signed zero).
        let pool_bits=|p:&Pool|[p.at.map(f32::to_bits),p.shape.map(f32::to_bits),p.colour.map(f32::to_bits)];
        assert_eq!(size_of::<Pool>(),12*size_of::<u32>());
        let held_pools=s.pools.iter().map(pool_bits).collect::<Vec<_>>();
        for _ in 0..2 {
            s.begin_source(2);
            s.push(body(&c,m,Mode::Driven,true)).unwrap();
            s.finish(1.,true,65,142).unwrap();
            assert_eq!(s.pools.iter().map(pool_bits).collect::<Vec<_>>(),held_pools);
            assert_eq!(s.pools.len()+65,68,"complete captured static+vehicle pool cohort");
            for i in 0..s.pools.len(){assert_eq!(s.pool_owner(i).unwrap(),Key::Original);}
            assert_eq!(cap,(s.bodies.capacity(),s.pools.capacity(),s.glows.capacity()));
            assert_eq!(serde_json::to_value(&c).unwrap(),held_car);
        }
        s.begin();
        s.push(body(&c, m, Mode::Driven, true)).unwrap();
        s.finish(0.005, true, 0, 0).unwrap();
        assert!(s.pools.is_empty() && s.glows.is_empty());
        s.begin();
        s.push(body(&c, m, Mode::Driven, false)).unwrap();
        s.finish(1., true, 0, 0).unwrap();
        assert_eq!(
            s.glows.len(),
            4,
            "preformed pages must retain Source markers"
        );
        assert_eq!(
            cap,
            (s.bodies.capacity(), s.pools.capacity(), s.glows.capacity())
        );
        s.begin();
        s.push(body(&c, m, Mode::Driven, false)).unwrap();
        s.push(body(&c, m, Mode::Driven, false)).unwrap();
        assert!(s.finish(1., false, 0, 0).is_err());
    }
    #[test]
    fn street_cycles_keep_their_beams_and_brake_light_without_map_markers() {
        use sop_core::two_wheel::Kind;
        let mut lights = State::new(true).unwrap();
        for kind in [Kind::Bike, Kind::Moto] {
            let mut car = Car::from_two_wheel(kind, 10., 20., 0.).unwrap();
            car.braking = true;
            let body = Body::from_car(
                Key::Original, &car, Mode::Driven, 12., 12.,
                Transform { origin: car.origin, axes: car.axes }, None, false,
            ).unwrap();
            let mut pools = Vec::new();
            for street in [false, true, false] {
                lights.begin();
                lights.push(body).unwrap();
                lights.finish(1., street, 0, 0).unwrap();
                assert_eq!(lights.glows.len(), if street { 0 } else { 2 });
                assert_eq!(lights.status.clipped_glows, 0);
                assert_eq!(lights.pools.len(), 2);
                let current = bytemuck::cast_slice::<_, u8>(&lights.pools);
                if pools.is_empty() {
                    pools.extend_from_slice(current);
                }
                assert_eq!(current, pools);
            }
        }
    }
    #[test]
    fn source_two_wheel_and_combined_capacity_rules_do_not_relabel_bodies() {
        let budget = sop_core::network::GraphBudget::new(Default::default());
        let ids = sop_core::city_identity::CityIds::new(&budget, 1).unwrap();
        let lease = ids.allocate().unwrap();
        let c = Car::from_two_wheel(sop_core::two_wheel::Kind::Bike, 10., 20., 0.).unwrap();
        let b = Body::from_car(
            Key::City(lease.id()),
            &c,
            Mode::Driven,
            12.,
            12.,
            Transform {
                origin: c.origin,
                axes: c.axes,
            },
            None,
            false,
        )
        .unwrap();
        assert!(b.two);
        let mut s = State::new(true).unwrap();
        s.begin();
        s.push(b).unwrap();
        s.finish(1., false, 0, 0).unwrap();
        assert_eq!((s.pools.len(), s.glows.len()), (2, 2));
        assert_eq!(&s.pools[0].shape[2..], &[16., 3.]);
        assert!(s.street_optics().all(|(_, across)| across == 0.));
        assert_eq!(s.pools[1].shape[2], 2.);
        s.begin();
        s.push(b).unwrap();
        s.finish(1., false, 5999, 7999).unwrap();
        assert_eq!((s.pools.len(), s.glows.len()), (1, 1));
        assert_eq!((s.status.clipped_pools, s.status.clipped_glows), (1, 1));
        assert!(s.status.cpu_bytes <= 2 * 1024 * 1024);
    }
}
