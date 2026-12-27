//! Scene-owned Source tile cars. Logical owners retain paid canonical data;
//! only actual query/contact obligations promote the SAME lease into Motion.
use crate::{native_motion::NativeMotion,native_traffic::parked_queries::{Bank,Builder},native_parking_cohort::{Census,Cohort},native_parking_job::Recipe};
use anyhow::{Context,Result,ensure};
use sop_core::{city_identity::{CityActorId,CityIds},network::DriveEdge,traffic::ParkedCar};
use sop_world::{MapIndex,streaming::{Cache,TemporaryCpu},tile_job::PreparedTile};
#[cfg(feature="rapier-physics")]
use sop_core::network::GraphBudget;
use sop_core::play::Ground;
use std::{mem::size_of,sync::{Arc,Weak}};
pub(crate) type AcceptedLightVisitor<'a> = dyn FnMut(CityActorId,&sop_core::driving::Car,&sop_core::presentation::Transform,&sop_core::presentation::Transform,f64,f64)->Result<()>+'a;
#[derive(Clone,Copy)]
pub(crate) struct AcceptedGround{pose:sop_core::presentation::Transform,floor:f64,below:f64}
// Charged by size_of::<Entry>(). Only the logical owner can populate this
// copy. Invalidate before any mutable car access, transfer or epoch change.
struct Entry { picture:std::sync::OnceLock<Option<sop_render::near_city_cars::Instance>>, fire:std::sync::OnceLock<crate::native_fire_sources::Entry>, standing:crate::native_motion::loose_life::Standing, owner: Option<ParkedCar>, active: Option<CityActorId>, pavement: Option<(Arc<DriveEdge>,f64)>,pose:sop_core::presentation::Transform,paint:[f32;4],ground:AcceptedGround, #[cfg(feature="rapier-physics")] selected:bool }
impl Entry {
    fn invalidate_views(&mut self) {
        self.picture.take();
        self.fire.take();
    }

    fn mission_car_mut(&mut self, id: CityActorId) -> Option<&mut sop_core::driving::Car> {
        if self.owner.as_ref()?.id() != id {
            return None;
        }
        self.invalidate_views();
        Some(self.owner.as_mut()?.car_mut())
    }

    // Paid by header_bytes. Only the canonical logical owner can supply a
    // picture. Even a settled handback with the same ID has a new readback.
    // Area, weather, camera LOD and player masks are still evaluated live.
    fn drawn_instance(&self, peers:&crate::native_street_cars::CarView)->Option<&sop_render::near_city_cars::Instance>{
        let p=self.owner.as_ref()?;
        let car=p.car();
        if !peers.includes([car.x,car.y],p.support().height?){return None;}
        self.parked_instance()
    }
    fn parked_instance(&self) -> Option<&sop_render::near_city_cars::Instance> {
        let p = self.owner.as_ref()?;
        self.picture.get_or_init(|| {
            p.support().height?;
            let c = p.car();
            let class = c.four_wheel()?.class;
            let mut paint = self.paint;
            paint[3] = if c.burnt == Some(true) { 2. } else { 1. };
            Some(sop_render::near_city_cars::Instance {
                id: p.id(),
                class,
                model: self.pose.render_matrix(),
                paint,
                // Source CarPool excludes stationary loose cars from running
                // and brake lamps. Damage flags remain part of the picture.
                lamps: u32::from(c.damage_state().map_or(0, |d| d.broken())),
                position: [c.x, c.y],
                heading: c.h,
                forward_speed: 0.,
                angular_velocity: 0.,
                occupied: false,
                wheel_picture: crate::native_traffic::WheelPicture::from_car(c).map(Into::into),
            })
        }).as_ref()
    }
}
#[cfg(test)]
mod picture_tests {
    use super::*;
    use sop_core::{driving::Car, vehicle::FourWheelClass, network::{GraphBudget, GraphLimits}};

    #[test]
    fn logical_picture_follows_damage_and_only_the_current_owner() {
        let budget = GraphBudget::new(GraphLimits::default());
        let ids = CityIds::new_with_parked_pool(&budget, 1024, 0, 1).unwrap();
        let pool = ids.parked_pool().unwrap();
        let mut count = pool.reserve_capacity(1).unwrap();
        let (profile, paint) = sop_core::traffic::source_constructor_profile(
            FourWheelClass::Hatch, &mut || 0.5,
        ).unwrap();
        let car = Car::from_profile(profile, 11., 23., 0.).unwrap();
        let mut support = sop_core::support::Support::default();
        assert!(support.restore_surface(car.x, car.y, 0, 0.));
        let p = ParkedCar::from_prepared(&pool, &mut count, car, support, paint).unwrap();
        let id = p.id();
        let pose = sop_core::presentation::Transform {
            origin: [11., 23., 0.],
            axes: [[1., 0., 0.], [0., 1., 0.], [0., 0., 1.]],
        };
        let mut row = Entry {
            owner: Some(p), active: None, fire: Default::default(), picture: Default::default(),
            pavement: None, pose, paint: [0.1, 0.2, 0.3, 1.], standing: Default::default(),
            ground: AcceptedGround { pose, floor: 0., below: 0. },
            #[cfg(feature="rapier-physics")]
            selected: false,
        };
        use crate::native_vehicle_lights::PeerView;
        let view=Some(sop_render::source_viewpoint::View{point:[0.,0.],radius:21.,height:100.,box_xy:None});
        let local = crate::native_street_cars::CarView::local;
        let edge=PeerView{view,cut:None};
        assert!(row.drawn_instance(&local(edge)).is_none());
        assert!(row.picture.get().is_none(),"no offscreen instance work");
        let view=Some(sop_render::source_viewpoint::View{point:[-11.,1.],..view.unwrap()});
        let bridge=PeerView{view,cut:Some([11.,-1.,-23.,5.])};
        assert!(row.drawn_instance(&local(bridge)).is_none());
        assert_eq!(row.owner.as_ref().unwrap().id(),id);
        let same_floor=PeerView{view,cut:Some([11.,0.,-23.,5.])};
        let first = row.drawn_instance(&local(same_floor)).unwrap();
        assert!(row.drawn_instance(&local(edge)).is_none(),"cached car outside current view");
        assert!(row.drawn_instance(&local(bridge)).is_none(),"cached car above the tunnel");
        assert!(std::ptr::eq(first,row.drawn_instance(&local(PeerView::default())).unwrap()));
        assert_eq!(first.id, id);
        assert_eq!(first.model, pose.render_matrix());
        assert_eq!(first.paint, row.paint);
        assert!(first.wheel_picture.is_some() && !first.occupied);
        assert!(std::ptr::eq(first, row.parked_instance().unwrap()));
        row.mission_car_mut(id).unwrap().burnt = Some(true);
        assert!(row.picture.get().is_none());
        assert_eq!(row.parked_instance().unwrap().paint[3], 2.);
        let _transferred = row.owner.take().unwrap();
        assert!(row.parked_instance().is_none());
    }
}

// Home rows never move or change chassis. Transfers only vacate a slot or
// give it back. Keep the Source order and read current owners on both passes.
fn cycle_rows(expected: usize, two_wheel: impl Iterator<Item=bool>) -> Result<Vec<usize>> {
    let mut rows = Vec::new();
    rows.try_reserve_exact(expected)?;
    ensure!(rows.capacity() == expected, "parking cycle row memory");
    for (row, is_cycle) in two_wheel.enumerate() {
        if is_cycle {
            ensure!(rows.len() < expected, "parking cycle row overflow");
            rows.push(row);
        }
    }
    ensure!(rows.len() == expected, "parking cycle census changed");
    Ok(rows)
}

#[test]
fn cycle_rows_keep_source_order_across_empty_slots_and_reject_wrong_census() {
    let kinds = [false, true, true, false, false, true];
    let rows = cycle_rows(3, kinds.into_iter()).unwrap();
    assert_eq!(rows, [1,2,5]);
    for active in [Some(1), Some(2), Some(5), None] {
        let visible = |i: &usize| Some(*i) != active;
        assert!(rows.iter().copied().filter(visible)
            .eq((0..kinds.len()).filter(|&i| kinds[i]).filter(visible)));
    }
    assert!(cycle_rows(2, kinds.into_iter()).is_err());
    assert!(cycle_rows(4, kinds.into_iter()).is_err());
    assert!(cycle_rows(0, std::iter::empty()).unwrap().is_empty());
}

struct Home {
    cars: Vec<Entry>,
    cycle_rows: Vec<usize>,
    recipe: Recipe,
    builder: Option<Builder>,
    bank: Option<Arc<Bank>>,
    picture_bounds: std::sync::OnceLock<PictureBounds>,
    _header_memory: Arc<TemporaryCpu>,
}

struct PictureBounds {
    lo: [f64; 2],
    hi: [f64; 2],
}
impl PictureBounds {
    fn new(centres: impl IntoIterator<Item = [f64; 2]>) -> Self {
        let mut lo = [f64::INFINITY; 2];
        let mut hi = [f64::NEG_INFINITY; 2];
        for point in centres {
            for (i, v) in point.into_iter().enumerate() {
                lo[i] = lo[i].min(v);
                hi[i] = hi[i].max(v);
            }
        }
        Self { lo, hi }
    }

    fn in_view(&self, view: sop_render::source_viewpoint::View) -> bool {
        if self.lo[0] > self.hi[0] || self.lo[1] > self.hi[1] {
            return false;
        }
        let closest = std::array::from_fn(|i| view.point[i].clamp(self.lo[i], self.hi[i]));
        crate::native_vehicle_lights::in_view(view, closest)
    }
}

impl Home {
    // Settled cars can cross tile boundaries. Bound actual centres and keep
    // the per-car view and cutaway tests. Removal only makes the box looser.
    fn in_view(&self, view: sop_render::source_viewpoint::View) -> bool {
        self.picture_bounds.get_or_init(|| {
            PictureBounds::new(self.cars.iter().filter_map(|entry| {
                let car = entry.owner.as_ref()?.car();
                Some([car.x, car.y])
            }))
        }).in_view(view)
    }
}

#[test]
fn parked_picture_bounds_cover_strict_edges_and_displaced_cars() {
    let view = sop_render::source_viewpoint::View {
        point: [-90., 100.], height: 90., radius: 8., box_xy: None,
    };
    assert!(!PictureBounds::new([]).in_view(view));
    assert!(!PictureBounds::new([[-100., 100.], [-400., 101.]]).in_view(view));
    let centres = [[-400., 101.], [-99.99, 109.99], [200., -10.]];
    let bounds = PictureBounds::new(centres);
    for centre in centres {
        for dx in [-10., -9.99, 0., 9.99, 10.] {
            for dy in [-10., -9.99, 0., 9.99, 10.] {
                let camera = sop_render::source_viewpoint::View {
                    point: [centre[0] + dx, centre[1] + dy], ..view
                };
                if crate::native_vehicle_lights::in_view(camera, centre) {
                    assert!(bounds.in_view(camera));
                }
            }
        }
    }
}
pub(crate) struct EpochStop{next:u32,banks:[Option<Arc<Bank>>;49],grounds:Vec<(usize,usize,AcceptedGround)>,_ground_memory:TemporaryCpu}
#[cfg(feature="rapier-physics")]
pub(crate) struct Handback {home:usize,row:usize,id:CityActorId,bank:Arc<Bank>,ground:AcceptedGround}
#[cfg(feature="rapier-physics")]
struct Promotion{home:usize,row:usize,proof:sop_core::traffic::ParkedActivation}
#[cfg(not(feature="rapier-physics"))]
type Promotion=();
#[path="native_parking_departures.rs"]
mod departures;
#[path="native_parking_observation.rs"]
mod observation;
pub(crate) struct Registry {
    departures:Option<departures::State>,
    epoch:u32,map:Weak<MapIndex>,ids:CityIds,homes:Vec<Home>,accepted:Census,
    max_radius:f64,wait:Option<&'static str>,promotions:Vec<Promotion>,demand:Option<[[f64;2];2]>,
    // Drop actual cars/recipe buffers before returning their retained credits.
    _memory:Arc<TemporaryCpu>,
}
impl crate::native_motion::RestingBodies for Registry {
    fn resting_body(&self,id:CityActorId)->Result<Option<crate::native_motion::Body<'_>>,crate::native_motion::Error>{
        if !self.ids.contains(id)||!self.ids.is_live(id){return Ok(None);}
        for home in &self.homes {
            let row=home.bank.as_ref().ok_or(crate::native_motion::Error::Provider)?.logical_row(id).map_err(|_|crate::native_motion::Error::Provider)?;
            if let Some(row)=row {
                let entry=home.cars.get(row).ok_or(crate::native_motion::Error::Provider)?;
                let owner=entry.owner.as_ref().filter(|p|p.id()==id).ok_or(crate::native_motion::Error::Provider)?;
                return Ok(Some(crate::native_motion::Body{car:owner.car(),support:owner.support(),held:false,transform:Some(entry.pose)}));
            }
        }
        Ok(None)
    }
}
impl Registry {
    pub fn mission_ready(&self,ids:&CityIds,epoch:u64)->Result<(),sop_core::taxi_mission::Error>{
        if epoch!=u64::from(self.epoch)||!self.ids.same_namespace(ids)||self.map.upgrade().is_none(){return Err(sop_core::taxi_mission::Error::Unready("mission actual parked owner"));}Ok(())
    }
    pub fn mission_car_mut(&mut self,id:CityActorId)->Option<&mut sop_core::driving::Car>{
        if !self.ids.contains(id)||!self.ids.is_live(id){return None;}
        self.homes.iter_mut().find_map(|home| {
            let car = home.cars.iter_mut().find_map(|e| e.mission_car_mut(id))?;
            home.picture_bounds.take();
            Some(car)
        })
    }
    /// Actual logical owners are disjoint from active Motion/Traffic leases.
    /// Bank row and issuer authentication precede the borrowed callback.
    pub fn visit_source_members(&self,ids:&CityIds,epoch:u64,visit:&mut impl FnMut(&ParkedCar,&std::sync::OnceLock<crate::native_fire_sources::Entry>)->Result<(),sop_core::network::NetworkError>)->Result<(),sop_core::network::NetworkError>{
        self.mission_ready(ids,epoch).map_err(|_|sop_core::network::NetworkError::Invalid("Source parked namespace/epoch"))?;
        let scope=ids.source_loose_scope()?;
        for home in &self.homes{let bank=home.bank.as_ref().ok_or(sop_core::network::NetworkError::Invalid("Source parked bank absent"))?;
            let mut matches=bank.source_rows(self.epoch,&self.ids)?;
            for (row,entry) in home.cars.iter().enumerate(){if let Some(p)=&entry.owner{
                if entry.active.is_some()||!p.has_city_owner(&self.ids)||!matches(row,p.id())||scope.position(p.car().source_loose())?.is_none(){return Err(sop_core::network::NetworkError::Invalid("Source parked same live lease/row"));}
                visit(p,&entry.fire)?;
            }}
        }Ok(())
    }
    pub fn mission_body(&self,id:CityActorId)->Option<crate::native_motion::Body<'_>>{
        use crate::native_motion::RestingBodies;self.resting_body(id).ok().flatten()
    }
    pub fn header_bytes(homes:usize,cars:usize,motos:usize)->Result<usize>{
        sop_world::streaming::checked_bytes([size_of::<Self>(),observation::SCRATCH_BYTES,homes*(size_of::<Home>()+size_of::<(Vec<Entry>,Vec<usize>,Builder)>()),cars*size_of::<Entry>(),motos*size_of::<usize>(),1024*size_of::<Promotion>(),size_of::<TemporaryCpu>()+4*size_of::<usize>()])
    }
    pub fn prepare(source:&mut Option<Box<Cohort>>,index:&Arc<MapIndex>,cache:&Cache<PreparedTile>,ids:&CityIds)->Result<Self>{
        let cohort=source.as_deref().context("parking completed cohort absent")?;
        let census=cohort.census(index,cache)?;ensure!(cohort.recipes().count()==cohort.tickets().len(),"parking exact completed Source cohort");
        let memory=cache.reserve_temporary_cpu(Self::header_bytes(49,census.accepted,census.moto)?).ok_or(sop_core::network::NetworkError::Limit("parking actual registry header credit"))?;
        let memory=Arc::new(memory);
        let pool=ids.parked_pool().or_else(||(census.accepted==0).then(||ids.clone())).context("parking actual census-funded pool absent")?;
        ensure!(pool.available()>=census.accepted,"parking accepted census capacity");
        // Validate ALL existing constructor results before issuing the first ID.
        for recipe in cohort.recipes(){for parked in &recipe.output.cars.cars{
            let mut support=sop_core::support::Support::default();support.level=Some(0);support.height=Some(parked.ground);
            ParkedCar::validate(&parked.car,&support,parked.paint)?;
            anyhow::ensure!(parked.pose.is_some(),"parking actual accepted picture absent");
            crate::native_traffic::paint(parked.paint)?;
        }}
        let departures=Some(departures::State::new(cache,census.accepted)?);
        let mut count=pool.reserve_capacity(census.accepted)?;
        let mut homes=Vec::new();homes.try_reserve_exact(49)?;
        let mut promotions=Vec::new();promotions.try_reserve_exact(1024)?;
        let epoch=cohort.epoch();
        // Prepay and allocate all destinations while the completed cohort still
        // owns every exact constructor result. Budget refusal consumes nothing.
        let mut staging=Vec::new();staging.try_reserve_exact(49)?;
        for recipe in cohort.recipes(){
            let mut cars=Vec::new();cars.try_reserve_exact(recipe.output.cars.cars.len())?;
            let ticket=recipe.stamp.ticket();let prepared=cache.resident(ticket.tile).filter(|r|r.ticket==ticket).and_then(|r|r.payload.as_ref()).context("parking accepted light source ticket")?;
            ensure!(recipe.stamp.owns_payload(index,ticket,prepared),"parking accepted light source payload");let w=&*prepared.world;
            for parked in &recipe.output.cars.cars{
                let c=&parked.car;let mut support=sop_core::support::Support::default();support.level=Some(0);support.height=Some(parked.ground);
                ensure!(w.raw_level_height(c.x,c.y,0).is_finite(),"parking accepted light actual level0");
                let floor=support.view(w).height(c.x,c.y);let below=w.lamp_terrain(c.x,c.y).context("parking accepted light actual terrain below")?;ensure!(floor.is_finite(),"parking accepted light floor");
                let pose=parked.pose.context("parking prepared ground picture absent")?;
                cars.push(Entry{picture:Default::default(),fire:Default::default(),standing:Default::default(),owner:None,active:None,pavement:None,pose,paint:crate::native_traffic::paint(parked.paint)?,ground:AcceptedGround{pose,floor,below},#[cfg(feature="rapier-physics")]selected:false});
            }
            let circles=recipe.output.cars.cars.iter().try_fold(0usize,|sum,p|sum.checked_add(Builder::circle_count(&p.car)?).ok_or(sop_core::network::NetworkError::Limit("parked query circle census")))?;
            let rows = cycle_rows(recipe.output.counts.moto,
                recipe.output.cars.cars.iter().map(|p| p.car.two_wheel().is_some()))?;
            staging.push((cars,rows,Builder::reserve(cache,recipe.output.cars.cars.len(),circles)?));
        }
        let mut cohort=*source.take().context("parking prepared cohort disappeared")?;
        for (i,(cars,cycle_rows,builder)) in staging.into_iter().enumerate(){
            let recipe=cohort.take_recipe(i).context("parking completed recipe vanished")?;
            homes.push(Home{cars,cycle_rows,recipe,builder:Some(builder),bank:None,picture_bounds:Default::default(),_header_memory:memory.clone()});
        }
        // Every new inline vector exists and is paid before any identity is issued.
        for home in &mut homes{
            let recipe=&mut home.recipe;
            let cars=&mut home.cars;
            // Old constructor-vector capacity remains charged in this SAME recipe.
            // Move each canonical Car/heap once; no constructor or RNG is replayed.
            for (entry,parked) in cars.iter_mut().zip(recipe.output.cars.cars.drain(..)){
                let mut support=sop_core::support::Support::default();support.level=Some(0);support.height=Some(parked.ground);
                let owner=ParkedCar::from_prepared(&pool,&mut count,parked.car,support,parked.paint)?;
                home.builder.as_mut().unwrap().push(owner.id(),owner.car(),owner.support())?;
                entry.owner=Some(owner);entry.pavement=parked.pavement;
            }
            home.bank=Some(home.builder.take().unwrap().finish(index,epoch,&pool)?);
        }
        #[cfg(feature="rapier-physics")] let max_radius=homes.iter().flat_map(|h|&h.cars).filter_map(|e|e.owner.as_ref()).map(|p|crate::native_physics::driver::contact_radius(p.car())).fold(0.,f64::max);
        #[cfg(not(feature="rapier-physics"))] let max_radius=0.;
        Ok(Self{departures,max_radius,wait:None,epoch,map:Arc::downgrade(index),ids:pool,homes,accepted:census,promotions,demand:None,_memory:memory})
    }
    pub fn known_tiles(&self)->[Option<sop_world::streaming::TileId>;49]{let mut out=[None;49];for (i,h) in self.homes.iter().enumerate(){out[i]=Some(h.recipe.stamp.ticket().tile);}out}
    pub fn source_tickets(&self)->impl Iterator<Item=sop_world::streaming::Ticket>+'_ {self.homes.iter().map(|h|h.recipe.stamp.ticket())}
    pub fn source_homes_current(&self,index:&Arc<MapIndex>,cache:&Cache<PreparedTile>)->bool{self.homes.iter().all(|h|{let t=h.recipe.stamp.ticket();cache.resident(t.tile).filter(|r|r.ticket==t).and_then(|r|r.payload.as_ref()).is_some_and(|p|h.recipe.stamp.owns_payload(index,t,p))})}
    #[cfg(feature="rapier-physics")]
    pub fn stale_home(&self,index:&Arc<MapIndex>,cache:&Cache<PreparedTile>,keep:&[Option<sop_world::streaming::TileId>;49])->Option<usize>{self.homes.iter().position(|h|{let t=h.recipe.stamp.ticket();!keep.contains(&Some(t.tile))||!cache.resident(t.tile).filter(|r|r.ticket==t).and_then(|r|r.payload.as_ref()).is_some_and(|p|h.recipe.stamp.owns_payload(index,t,p))})}
    #[cfg(feature="rapier-physics")]
    pub fn select_handbacks(&mut self,mut candidate:impl FnMut(CityActorId)->Result<bool>)->Result<bool> {
        // Reuse the promotion scratch bit. A successful selection grants no
        // authority to retire. All ownership checks still precede handback.
        let mut any = false;
        for e in self.homes.iter_mut().flat_map(|h|&mut h.cars) {
            // Most cars are dormant. Avoid dirtying each row to store false again.
            if e.active.is_none() && !e.selected {
                continue;
            }
            e.selected=match e.active {Some(id)=>candidate(id)?,None=>false};
            any |= e.selected;
        }
        Ok(any)
    }
    /// Taking a car out of the solver wakes the ones that rest against it. A car goes only
    /// together with every resting car it could then touch. Returns whether any still goes.
    #[cfg(feature="rapier-physics")]
    pub fn keep_touching(&mut self, motion: &NativeMotion, world: &impl Ground) -> bool {
        let entries = || self.homes.iter().enumerate()
            .flat_map(|(h, home)| home.cars.iter().enumerate().map(move |(r, e)| (h, r, e)));
        let mut going: Vec<_> = entries().filter(|(_, _, e)| e.selected)
            .filter_map(|(h, r, e)| Some((h, r, motion.vehicle(e.active?)?))).collect();
        let mut staying: Vec<_> = motion.loose().iter().map(|v| v.vehicle())
            .filter(|v| v.source_parked_origin() && !going.iter().any(|g| g.2.id() == v.id())).collect();
        let mut kept = Vec::new();
        while let Some(v) = staying.pop() {
            going.retain(|&(h, r, g)| {
                let touching = crate::native_physics::driver::parking::reachable(&v.car, &v.support, &g.car, &g.support, world);
                if touching { kept.push((h, r)); staying.push(g); }
                !touching
            });
        }
        let any = !going.is_empty();
        for (h, r) in kept { self.homes[h].cars[r].selected = false; }
        any
    }
    #[cfg(feature="rapier-physics")]
    pub fn handback_at(&self,home:usize,row:usize)->Option<CityActorId>{
        let e=&self.homes[home].cars[row];
        e.active.filter(|_|e.selected)
    }
    #[cfg(feature="rapier-physics")]
    pub fn home_active_at(&self,home:usize,row:usize)->Option<CityActorId>{self.homes[home].cars.get(row).and_then(|e|e.active)}
    #[cfg(feature="rapier-physics")]
    pub fn home_logical(&self,home:usize)->impl Iterator<Item=&ParkedCar>{self.homes[home].cars.iter().filter_map(|e|e.owner.as_ref())}
    #[cfg(feature="rapier-physics")]
    pub fn home_count(&self,home:usize)->usize{self.homes[home].cars.len()}
    #[cfg(feature="rapier-physics")]
    pub fn retire_home(&mut self,home:usize)->Result<()>{
        self.retire_home_with(home,&mut|_|Ok(()),&mut|p|{drop(p);Ok(())})
    }
    #[cfg(feature="rapier-physics")]
    pub fn retire_home_with(&mut self,home:usize,prepare:&mut impl FnMut(&ParkedCar)->Result<()>,retire:&mut impl FnMut(ParkedCar)->Result<()>)->Result<()>{
        ensure!(self.homes[home].cars.iter().all(|e|e.active.is_none()),"parking active same-body retirement incomplete");
        for p in self.home_logical(home){prepare(p)?;}
        let mut h=self.homes.remove(home);for e in &mut h.cars{if let Some(p)=e.owner.take(){h.bank.as_ref().unwrap().invalidate(p.id())?;retire(p)?;}}
        self.accepted.accepted-=h.recipe.output.counts.accepted;self.accepted.four_wheel-=h.recipe.output.counts.four_wheel;self.accepted.moto-=h.recipe.output.counts.moto;self.accepted.pavement-=h.recipe.output.counts.pavement;
        drop(h);Ok(())
    }
    #[cfg(feature="rapier-physics")]
    pub fn retired_active(&mut self,home:usize,row:usize,id:CityActorId)->Result<()>{let e=&mut self.homes[home].cars[row];ensure!(e.active==Some(id),"parking actual retired tile association");e.active=None;e.pavement=None;Ok(())}
    pub fn prepare_departure_capacity(&mut self,cache:&Cache<PreparedTile>,additional:usize)->Result<()>{let count=self.count().checked_add(additional).context("pavement live order census overflow")?;self.departures.as_mut().unwrap().grow(cache,count)}
    pub fn publish_source_membership(&mut self)->Result<()>{
        let count=self.logical().filter(|p|!p.car().source_loose().is_member()).count();
        self.ids.source_loose_append_room(count)?;
        for home in &mut self.homes{for entry in &mut home.cars{if let Some(car)=&mut entry.owner{car.publish_source_loose()?;}}}Ok(())
    }
    pub fn append(&mut self,mut next:Self)->Result<()>{
        ensure!(self.departures.as_ref().unwrap().capacity()>=self.count()+next.count(),"pavement whole live order prepaid before identity publication");
        ensure!(self.epoch==next.epoch&&self.map.ptr_eq(&next.map)&&self.ids.same_namespace(&next.ids)&&self.homes.len()+next.homes.len()<=49,"parking same-issuer live cohort publication");
        ensure!(next.homes.iter().all(|n|!self.homes.iter().any(|h|h.recipe.stamp.ticket().tile==n.recipe.stamp.ticket().tile)),"parking duplicate live home");
        if !self.ids.same_pool(&next.ids){ensure!(self.accepted.accepted==0&&self.homes.iter().all(|h|h.cars.is_empty())&&next.ids.is_parked_pool(),"parking zero-census pool activation");self.ids=next.ids.clone();}
        next.publish_source_membership()?;
        self.max_radius=self.max_radius.max(next.max_radius);self.accepted.accepted+=next.accepted.accepted;self.accepted.four_wheel+=next.accepted.four_wheel;self.accepted.moto+=next.accepted.moto;self.accepted.pavement+=next.accepted.pavement;self.accepted.recipe_bytes+=next.accepted.recipe_bytes;
        // Each moved Home retains the SAME fully prepaid header/entry loan.
        self.homes.append(&mut next.homes);Ok(())
    }
    pub fn owns(&self,index:&Arc<MapIndex>,epoch:u32)->bool{self.epoch==epoch&&self.map.ptr_eq(&Arc::downgrade(index))}
    pub fn logical(&self)->impl Iterator<Item=&ParkedCar>{self.homes.iter().flat_map(|h|h.cars.iter().filter_map(|e|e.owner.as_ref()))}
    /// Genuine stopped cars retain their current footprints until fresh body admission.
    pub fn stopped_interests(&self)->impl Iterator<Item=([f64;2],[f64;2])>+'_ {self.logical().filter(|p|p.car().requires_external_import()).map(|p|{let c=p.car();([c.x,c.y],[c.x+c.vx*3.,c.y+c.vy*3.])})}
    /// Same logical four-wheel roster as poses(), without building every
    /// door, wheel, paint, damage and transform packet for a count query.
    pub fn selections(&self)->impl Iterator<Item=(CityActorId,sop_core::vehicle::FourWheelClass,[f64;2],bool)>+'_ {
        self.logical().filter_map(|p| {
            let car = p.car();
            let class = car.four_wheel()?.class;
            p.support().height?;
            Some((p.id(), class, [car.x,car.y], car.burnt != Some(true)))
        })
    }
    fn picture_entries(&self, view: Option<sop_render::source_viewpoint::View>) -> impl Iterator<Item = &Entry> {
        self.homes.iter().filter(move |h| view.is_none_or(|v| h.in_view(v)))
            .flat_map(|h| &h.cars)
    }
    pub fn parked_instances<'a>(&'a self, peers:&'a crate::native_street_cars::CarView) -> impl Iterator<Item = &'a sop_render::near_city_cars::Instance> {
        self.picture_entries(peers.bounds()).filter_map(move |e| e.drawn_instance(peers))
    }
    pub fn cycle_poses(&self)->impl Iterator<Item=crate::native_traffic::CyclePose>+'_ {
        self.homes.iter().flat_map(|h|h.cycle_rows.iter().map(|&i| &h.cars[i])).filter_map(|e|{let p=e.owner.as_ref()?;let c=p.car();let sop_core::driving::VehicleKind::TwoWheel(kind)=c.kind()else{return None};
            Some(crate::native_traffic::CyclePose{stand:c.parked_stand(),share_system:c.share.as_ref().map(|s|s.system),id:p.id(),kind,courier:c.courier,paint:[e.paint[0],e.paint[1],e.paint[2],if c.burnt==Some(true){2.}else{1.}],x:c.x,y:c.y,h:c.h,height:p.support().height?,level:p.support().level,vx:0.,vy:0.,angular_velocity:0.,loose:true,braking:false,transform:e.pose,ride:c.cycle_animation(),rider:None,wheels:c.external_cycle_wheels()})})
    }
    pub fn visit_accepted_light(&self, view: Option<sop_render::source_viewpoint::View>, visit: &mut AcceptedLightVisitor<'_>) -> Result<()> {
        for e in self.picture_entries(view) {
            if let Some(p) = &e.owner && p.car().four_wheel().is_some() {
                visit(p.id(), p.car(), &e.pose, &e.ground.pose, e.ground.floor, e.ground.below)?;
            }
        }
        Ok(())
    }
    #[cfg(feature="rapier-physics")]
    fn current_ground(index:&Arc<MapIndex>,cache:&Cache<PreparedTile>,car:&sop_core::driving::Car,support:&sop_core::support::Support,world:&impl Ground)->Result<Option<AcceptedGround>>{
        let Some(level)=support.level else{return Ok(None);};
        let Some(w)=cache.residents().filter_map(|r|r.payload.as_ref()).map(|p|&*p.world).find(|w|w.source_ground&&Arc::ptr_eq(&w.index,index)&&w.lamp_terrain(car.x,car.y).is_some())else{return Ok(None);};
        if !support.height.is_some_and(f64::is_finite)||!(if level==sop_core::support::ROOFTOP{w.rooftop_owned(car.x,car.y)}else{w.raw_level_height(car.x,car.y,level)}).is_finite(){return Ok(None);}
        let floor=support.view(world).height(car.x,car.y);let Some(below)=w.lamp_terrain(car.x,car.y)else{return Ok(None);};if !floor.is_finite(){return Ok(None);}
        let pose=match sop_core::presentation::car_ground_transform(car,support,world){Ok(p)=>p,Err(sop_core::presentation::ExtractError::Unready)=>return Ok(None),Err(e)=>anyhow::bail!("parking actual accepted ground picture: {e:?}")};
        Ok(Some(AcceptedGround{pose,floor,below}))
    }
    pub fn source_standing(&self,id:CityActorId)->Result<crate::native_motion::loose_life::Standing>{
        self.homes.iter().flat_map(|h|&h.cars).find(|e|e.active==Some(id)||e.owner.as_ref().is_some_and(|p|p.id()==id)).map(|e|e.standing).context("actual loose tile association")
    }
    pub fn set_source_standing(&mut self,id:CityActorId,standing:crate::native_motion::loose_life::Standing)->Result<()>{
        let e=self.homes.iter_mut().flat_map(|h|&mut h.cars).find(|e|e.active==Some(id)||e.owner.as_ref().is_some_and(|p|p.id()==id)).context("actual loose tile association")?;
        e.standing=standing;Ok(())
    }
    /// Genuine inactive tile owners only; active entries are advanced by the
    /// SAME Motion scan. Current private handback refuses every Fire reference.
    pub fn preflight_source_logical_life(&self,at:[f64;2],offscreen:&mut impl FnMut(f64,f64)->bool,prepare:&mut impl FnMut(&ParkedCar)->Result<()>)->Result<usize>{
        use crate::native_motion::loose_life::Observation;
        let mut count=0;
        for home in &self.homes{for e in &home.cars{if let Some(p)=e.owner.as_ref(){
            let c=p.car();let mut standing=e.standing;
            if standing.round(Observation::car(c,true,at,false,offscreen(c.x,c.y))).is_some(){
                ensure!(c.physical.is_none(),"logical parked removal has a live physical owner");
                #[cfg(feature="rapier-physics")]ensure!(!e.selected,"logical parked removal during activation");
                ensure!(home.bank.as_ref().context("logical parked source bank absent")?.logical_row(p.id())?.is_some(),"logical parked actual live row absent");
                prepare(p)?;count+=1;
            }
        }}}Ok(count)
    }
    pub fn source_logical_life(&mut self,at:[f64;2],offscreen:&mut impl FnMut(f64,f64)->bool,prepare:&mut impl FnMut(&ParkedCar)->Result<()>,retire:&mut impl FnMut(ParkedCar)->Result<()>)->Result<usize>{
        use crate::native_motion::loose_life::Observation;
        let mut removed=0;
        for home in self.homes.iter_mut().rev(){for e in home.cars.iter_mut().rev(){
            let Some(p)=e.owner.as_ref()else{continue;};let c=p.car();
            let mut standing=e.standing;
            let decision=standing.round(Observation{tile_linked:true,distance:(c.x-at[0]).hypot(c.y-at[1]),two:c.two_wheel().is_some(),shared:c.share.is_some(),in_car:false,speed:c.speed(),damage:c.damage,offscreen:offscreen(c.x,c.y)});
            if decision.is_some(){
                ensure!(c.physical.is_none(),"logical parked removal has a live physical owner");
                #[cfg(feature="rapier-physics")] ensure!(!e.selected,"logical parked removal during activation");
                prepare(p)?;
                home.bank.as_ref().context("logical parked source bank absent")?.invalidate(p.id())?;
                let owner=e.owner.take().unwrap();retire(owner)?;e.pavement=None;removed+=1;
            }
            e.standing=standing;
        }}Ok(removed)
    }
    pub fn source_linked(&self,vehicle:&sop_core::traffic::CityVehicle)->bool{vehicle.has_city_owner(&self.ids)&&self.linked(vehicle.id())}
    pub fn linked(&self,id:CityActorId)->bool{self.homes.iter().any(|h|h.cars.iter().any(|e|e.active==Some(id)||e.owner.as_ref().is_some_and(|p|p.id()==id)))}
    /// Source tileCars.delete occurs at actual takeSeat, never at approach or
    /// GetIn cancellation. Motion/player remains the only owner of an active car.
    pub fn taken(&mut self,id:CityActorId)->Result<()>{
        let e=self.homes.iter_mut().flat_map(|h|h.cars.iter_mut()).find(|e|e.active==Some(id)).context("actual parked take association absent")?;
        e.active=None; e.pavement=None; Ok(())
    }
    #[cfg(feature="rapier-physics")]
    pub fn visit_logical_stop(&self,old:u32,next:u32,visit:&mut impl FnMut(CityActorId,&sop_core::driving::Car)->Result<()>)->Result<()>{for p in self.logical(){p.external_stop_preflight(old,next)?;visit(p.id(),p.car())?;}Ok(())}
    #[cfg(feature="rapier-physics")]
    pub fn prepare_epoch_stop(&self,index:&Arc<MapIndex>,cache:&Cache<PreparedTile>,motion:&NativeMotion,world:&impl Ground,next:u32)->Result<Option<EpochStop>>{
        ensure!(self.epoch.checked_add(1)==Some(next),"parked exact stopped epoch");let mut banks=std::array::from_fn(|_|None);
        let active=self.homes.iter().flat_map(|h|&h.cars).filter(|e|e.active.is_some()).count();let ground_memory=cache.reserve_temporary_cpu(active*size_of::<(usize,usize,AcceptedGround)>()+4*size_of::<usize>()).ok_or(sop_core::network::NetworkError::Limit("parking stopped ground picture credit"))?;let mut grounds=Vec::new();grounds.try_reserve_exact(active)?;
        for (h,home) in self.homes.iter().enumerate(){
            let mut count=0;let mut circles=0;
            for e in &home.cars{let car=if let Some(p)=&e.owner{Some(p.car())}else{e.active.and_then(|id|motion.vehicle(id).map(|v|&v.car))};if let Some(c)=car{count+=1;circles+=Builder::circle_count(c)?;}}
            let mut b=Builder::reserve(cache,count,circles)?;
            for (row,e) in home.cars.iter().enumerate(){if let Some(p)=&e.owner{b.push_stopped_at(row,p.id(),p.car(),p.support())?;}else if let Some(id)=e.active{let v=motion.vehicle(id).context("parked stop actual return owner")?;ensure!(home.cycle_rows.binary_search(&row).is_ok()==v.car.two_wheel().is_some(),"parking stopped chassis changed");let Some(g)=Self::current_ground(index,cache,&v.car,&v.support,world)?else{return Ok(None);};grounds.push((h,row,g));b.push_stopped_at(row,id,&v.car,&v.support)?;}}
            banks[h]=Some(b.finish(index,next,&self.ids)?);
        }Ok(Some(EpochStop{next,banks,grounds,_ground_memory:ground_memory}))
    }
    pub fn apply_epoch_stop(&mut self,mut plan:EpochStop,motion:&mut NativeMotion,mut proof:impl FnMut(CityActorId)->Option<sop_core::driving::StoppedExternal>)->Result<()>{
        let old=self.epoch;let mut grounds=plan.grounds.into_iter();
        for (h,home) in self.homes.iter_mut().enumerate(){
            home.picture_bounds.take();
            for (row,e) in home.cars.iter_mut().enumerate(){
            e.invalidate_views();
            if let Some(p)=&mut e.owner{p.apply_external_stop(proof(p.id()),old,plan.next)?;}
            else if let Some(id)=e.active{
                let (gh,gr,g)=grounds.next().context("parking stopped accepted ground absent")?;ensure!((gh,gr)==(h,row),"parking stopped accepted ground order");e.ground=g;
                let mut v=motion.retire_mission_loose(id).map_err(|e|anyhow::anyhow!("parked stopped same-lease move: {e:?}"))?;
                v.car.apply_external_stop(proof(id),Some(id),u64::from(old),u64::from(plan.next))?;
                let pose=if v.car.external_motion.is_some(){sop_core::presentation::Transform{origin:v.car.origin,axes:v.car.axes}}else{e.pose};
                e.owner=Some(ParkedCar::restore_stopped(v,&self.ids,plan.next).map_err(|_|anyhow::anyhow!("parked stopped canonical owner changed"))?);e.active=None;e.pose=pose;
            }
        }home.bank=Some(plan.banks[h].take().context("parked stopped DTO bank")?);}
        self.epoch=plan.next;self.demand=None;self.promotions.clear();Ok(())
    }
    #[cfg(feature="rapier-physics")]
    pub fn home_len(&self)->usize{self.homes.len()}
    #[cfg(feature="rapier-physics")]
    pub fn prepare_handback(&self,index:&Arc<MapIndex>,cache:&Cache<PreparedTile>,vehicle:&sop_core::traffic::CityVehicle,sequence:u64,world:&impl Ground)->Result<Option<Handback>>{
        ensure!(self.owns(index,self.epoch)&&ParkedCar::settled_ready(vehicle,&self.ids,u64::from(self.epoch),sequence),"parked same-lease settled handback");
        let Some(ground)=Self::current_ground(index,cache,&vehicle.car,&vehicle.support,world)?else{return Ok(None);};
        let (home,row)=self.homes.iter().enumerate().find_map(|(h,v)|v.cars.iter().position(|e|e.active==Some(vehicle.id())).map(|r|(h,r))).context("parked actual active tile association")?;
        let h=&self.homes[home];ensure!(h.cycle_rows.binary_search(&row).is_ok()==vehicle.car.two_wheel().is_some(),"parking handback chassis changed");let count=h.cars.iter().filter(|e|e.owner.is_some()).count()+1;
        let circles=h.cars.iter().filter_map(|e|e.owner.as_ref()).try_fold(Builder::circle_count(&vehicle.car)?,|n,p|n.checked_add(Builder::circle_count(p.car())?).context("parked handback circle census"))?;
        // Both actual immutable DTO banks remain credited through publication.
        let mut builder=Builder::reserve(cache,count,circles)?;
        for (r,e) in h.cars.iter().enumerate(){if r==row{builder.push_at(r,vehicle.id(),&vehicle.car,&vehicle.support)?;}else if let Some(p)=&e.owner{builder.push_at(r,p.id(),p.car(),p.support())?;}}
        Ok(Some(Handback{home,row,id:vehicle.id(),bank:builder.finish(index,self.epoch,&self.ids)?,ground}))
    }
    #[cfg(feature="rapier-physics")]
    pub fn commit_handback(&mut self,plan:Handback,witness:crate::native_physics::ParkedHandback,vehicle:sop_core::traffic::CityVehicle)->Result<()>{
        ensure!(plan.id==witness.id()&&plan.id==vehicle.id()&&witness.epoch()==u64::from(self.epoch)&&self.homes[plan.home].cars[plan.row].active==Some(plan.id),"parked exact acknowledged handback");
        let pose=witness.pose();
        let owner=ParkedCar::restore_settled(vehicle,&self.ids,witness.epoch(),witness.sequence()).map_err(|_|anyhow::anyhow!("parked checked handback state changed"))?;
        self.homes[plan.home].picture_bounds.take();
        let h=&mut self.homes[plan.home];let e=&mut h.cars[plan.row];e.invalidate_views();e.owner=Some(owner);e.active=None;e.pose=pose;e.ground=plan.ground;#[cfg(feature="rapier-physics")]{e.selected=false;}h.bank=Some(plan.bank);Ok(())
    }
    pub fn banks(&self)->impl Iterator<Item=Arc<Bank>>+'_ {self.homes.iter().filter_map(|h|h.bank.clone())}
    pub fn census(&self)->Census{self.accepted}
    pub fn count(&self)->usize{self.homes.iter().map(|h|h.cars.len()).sum()}
    #[cfg(feature="rapier-physics")]
    pub fn wait(&self)->Option<&'static str>{self.wait}
    pub fn demand(&self)->Option<[[f64;2];2]>{self.demand}
    pub fn omit_near(&mut self,point:[f64;2],radius:f64)->Result<()>{
        ensure!(point.into_iter().chain([radius]).all(f64::is_finite)&&radius>=0.,"parking actual Source overlap rule");
        for home in &mut self.homes{for entry in &mut home.cars{if entry.owner.as_ref().is_some_and(|p|(p.car().x-point[0]).hypot(p.car().y-point[1])<radius){let p=entry.owner.as_ref().unwrap();home.bank.as_ref().unwrap().invalidate(p.id())?;entry.owner=None;entry.pavement=None;}}}Ok(())
    }
    pub fn follow_published(&mut self,index:&Arc<MapIndex>,cache:&Cache<PreparedTile>,replacement:&sop_world::streaming::Replacement)->Result<()>{for home in &mut self.homes{home.recipe.stamp.follow_published(index,cache,replacement)?;}Ok(())}
    /// All selected resources/support are checked before moving any canonical Car.
    /// The caller supplies real swept/query relevance, never camera visibility.
    #[cfg(feature="rapier-physics")]
    pub fn plan_promotions(&mut self, motion: &NativeMotion, world: &impl Ground, budget: &GraphBudget,
        mut relevant: impl FnMut(&ParkedCar, &Self) -> Result<Option<&'static str>>) -> Result<bool>
    {
        self.promotions.clear();self.demand=None;self.wait=None;
        let result=(||{
            let seeds=crate::native_cpu_phase("parking_seeds");
            for h in 0..self.homes.len(){for r in 0..self.homes[h].cars.len(){
                // Clear stale flags before the seed test without writing every row.
                let entry = &mut self.homes[h].cars[r];
                if entry.selected {
                    entry.selected = false;
                }
                let selected=if let Some(p)=self.homes[h].cars[r].owner.as_ref(){relevant(p,self)?}else{None};
                if let Some(source) = selected && !self.stage(h, r, motion, world, budget, source)? {
                    return Ok(false);
                }
            }}
            drop(seeds);
            // Same complete contact closure, using the existing immutable Source
            // cell index instead of all-pairs scans or a nearest-N selection.
            let mut cursor=0;
            while cursor<self.promotions.len(){
                let h=self.promotions[cursor].home;let r=self.promotions[cursor].row;
                let car=self.homes[h].cars[r].owner.as_ref().unwrap().car();
                let point=[car.x,car.y];let radius=crate::native_physics::driver::contact_radius(car)+self.max_radius;
                for home in 0..self.homes.len(){let bank=self.homes[home].bank.as_ref().unwrap().clone();let mut ready=true;
                    bank.visit_near(point,radius,&mut |row|->Result<()>{
                        if !ready||self.homes[home].cars[row].selected{return Ok(());}
                        let connected=if let Some(other)=&self.homes[home].cars[row].owner{
                            let source=self.homes[h].cars[r].owner.as_ref().unwrap();
                            crate::native_physics::driver::parking::reachable(source.car(),source.support(),other.car(),other.support(),world)
                        }else{false};
                        if connected{ready=self.stage(home, row, motion, world, budget, "parked contact")?;}Ok(())
                    })?;
                    if !ready{return Ok(false);}
                }
                cursor+=1;
            }Ok(true)
        })();
        if !matches!(result,Ok(true)) {
            self.promotions.clear();
            // An early admission hold may leave untouched handback bits in
            // the suffix. No selection survives an unpublished transaction.
            for e in self.homes.iter_mut().flat_map(|h| &mut h.cars) { e.selected = false; }
        }
        result
    }
    #[cfg(feature="rapier-physics")]
    fn stage(&mut self, home: usize, row: usize, motion: &NativeMotion, world: &impl Ground,
        budget: &GraphBudget, source: &'static str) -> Result<bool>
    {
        let e=&self.homes[home].cars[row];if e.selected{return Ok(true);}
        let Some(p)=&e.owner else{return Ok(true);};
        if self.promotions.len()>=motion.available_source_slots()||self.promotions.len()>=self.promotions.capacity(){self.wait=Some("actual_parked_vehicle_capacity");return Ok(false);}
        let readiness=motion.source_parked_ready(self.epoch,p,&self.ids,world);
        if !crate::native_traffic::traffic_footprint_ready(world,p.car())||readiness==Err(crate::native_motion::Error::Unready){
            tracing::debug!(target:"sop_native::residency", source, id=?p.id(), x=p.car().x,
                ticket=?self.homes[home].recipe.stamp.ticket(), row,
                y=p.car().y, "parked contact needs ground");
            self.wait = Some("actual_parked_vehicle_support");
            self.demand = Some(crate::native_parking_cohort::contact_region(p.car())?);
            return Ok(false);
        }
        readiness.map_err(|e|anyhow::anyhow!("parked actual Motion admission: {e:?}"))?;
        let proof=match p.prepare_activation(budget){Ok(p)=>p,Err(sop_core::network::NetworkError::Limit(_))=>{self.wait=Some("actual_parked_vehicle_credit");return Ok(false);},Err(e)=>return Err(e.into())};
        self.homes[home].cars[row].selected=true;self.promotions.push(Promotion{home,row,proof});Ok(true)
    }
    #[cfg(feature="rapier-physics")]
    pub fn publish_promotions(&mut self,motion:&mut NativeMotion,bridge:&mut crate::native_motion_bridge::NativeMotionBridge,world:&impl Ground)->Result<bool>{
        let cycles=self.promotions.iter().filter(|p|self.homes[p.home].cars[p.row].owner.as_ref().is_some_and(|c|c.car().two_wheel().is_some())).count();if !bridge.parked_picture_room(self.promotions.len()-cycles,cycles).map_err(|e|anyhow::anyhow!("parked picture phase: {e:?}"))?{return Ok(false);}
        for promotion in self.promotions.drain(..){let home=&mut self.homes[promotion.home];let entry=&mut home.cars[promotion.row];entry.invalidate_views();let p=entry.owner.take().context("parked actual chosen owner disappeared")?;let id=p.id();
            let vehicle=match p.activate(promotion.proof){Ok(v)=>v,Err(rejected)=>{entry.owner=Some(*rejected.car);anyhow::bail!("parked activation: {:?}",rejected.error);}};
            if let Err(rejected)=motion.insert_source_parked(self.epoch,vehicle,&self.ids,world){let v=&rejected.vehicle;let (origin,moving,stopped,physical,owner,duplicate)=(v.source_parked_origin(),sop_core::driving::native_coast::moving(&v.car),v.car.stopped_external_matches(Some(id),u64::from(self.epoch)),v.car.physical.is_some(),v.has_city_owner(&self.ids),motion.vehicle(id).is_some());entry.owner=Some(sop_core::traffic::ParkedCar::restore_unpublished(rejected.vehicle,&self.ids).map_err(|_|anyhow::anyhow!("parked unpublished owner changed"))?);anyhow::bail!("parked Motion publication: {:?}; id={id:?},epoch={},origin={origin},moving={moving},stopped={stopped},physical={physical},owner={owner},duplicate={duplicate}",rejected.error,self.epoch);}
            bridge.publish_parked_picture(motion,id,entry.pose).map_err(|e|anyhow::anyhow!("parked accepted same-owner picture: {e:?}"))?;
            home.bank.as_ref().unwrap().invalidate(id)?;entry.active=Some(id);
        }Ok(true)
    }
    /// Explicit one-target diagnostic over the same genuine current owners.
    pub(crate) fn inspect_source(&self,slot:u32,generation:u32,motion:Option<&NativeMotion>,ids:&CityIds)->Result<Option<serde_json::Value>>{
        ensure!(self.ids.same_namespace(ids),"Source inspection Registry actual namespace");
        for home in &self.homes {for entry in &home.cars {
            let id=entry.owner.as_ref().map(ParkedCar::id).or(entry.active);
            let Some(id)=id.filter(|id|id.slot()==slot&&id.generation()==generation)else{continue;};
            ensure!(self.ids.is_live(id),"Source inspection actual live parked identity");
            let car=entry.owner.as_ref().map(ParkedCar::car).or_else(||motion.and_then(|m|m.vehicle(id)).map(|v|&v.car));
            return Ok(Some(serde_json::json!({"id":id,"linked":true,"logical":entry.owner.is_some(),"ticket":home.recipe.stamp.ticket(),"damage":car.map(|c|c.damage),"point":car.map(|c|[c.x,c.y])})));
        }}Ok(None)
    }
    pub fn status(&self,point:[f64;2],motion:Option<&NativeMotion>)->serde_json::Value{
        // Bounded status-only observations. No simulation query, floor sample,
        // replacement Car or per-frame actor registry is created here.
        let mut nearest=Vec::with_capacity(16);
        let mut pavement_observation=observation::Observation::new();
        for home in &self.homes{for e in &home.cars{
            let (id,car,support)=if let Some(p)=&e.owner{(p.id(),p.car(),p.support())}else if let Some(v)=e.active.and_then(|id|motion.and_then(|m|m.vehicle(id))){(v.id(),&v.car,&v.support)}else{continue;};
            let distance=(car.x-point[0]).hypot(car.y-point[1]);
            pavement_observation.visit(e,car,support,id,home.recipe.stamp.ticket(),distance);
            let row=(distance,id,car,support,home.recipe.stamp.ticket(),e.owner.is_some(),e.pavement.is_some());
            if nearest.len()<16{nearest.push(row);}else if distance<nearest.last().unwrap().0{nearest.pop();nearest.push(row);}else{continue;}
            nearest.sort_unstable_by(|a,b|a.0.total_cmp(&b.0).then_with(||a.1.encoded().cmp(&b.1.encoded())));
        }}
        let nearby:Vec<_>=nearest.into_iter().map(|(distance,id,car,support,ticket,logical,pavement)|serde_json::json!({"id":id,"ticket":ticket,"logical":logical,"pavement":pavement,"stopped_import":car.requires_external_import(),"vx":car.vx,"vy":car.vy,"distance":distance,"x":car.x,"y":car.y,"h":car.h,"height":support.height,"level":support.level,"class":car.four_wheel().map(|p|p.class),"variant":car.four_wheel().and_then(|p|p.variant.as_ref()),"cycle":match car.kind(){sop_core::driving::VehicleKind::TwoWheel(sop_core::two_wheel::Kind::Moto)=>Some("moto"),_=>None},"entry_geometry":car.interaction_geometry,"damage":car.damage,"burnt":car.burnt})).collect();
        serde_json::json!({"pavement_observation":pavement_observation,"departures":self.departures.as_ref().map(|d|d.status()),"epoch":self.epoch,"wait":self.wait,"accepted":self.accepted.accepted,"four_wheel":self.accepted.four_wheel,"moto":self.accepted.moto,"pavement":self.accepted.pavement,"logical":self.logical().count(),"active":self.homes.iter().flat_map(|h|&h.cars).filter(|e|e.active.is_some()).count(),"pool_capacity":self.ids.capacity(),"pool_active":self.ids.active(),"header_credit":self._memory.bytes(),"nearby":nearby,"source_tiles":self.homes.iter().map(|h|serde_json::json!({"ticket":h.recipe.stamp.ticket(),"posts_stamp":h.recipe.post_stamp,"accepted":h.recipe.output.counts.accepted})).collect::<Vec<_>>()})
    }
}
