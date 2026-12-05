//! Scene-owned Source tile cars. Logical owners retain paid canonical data;
//! only actual query/contact obligations promote the SAME lease into Motion.
use crate::{native_motion::NativeMotion,native_traffic::parked_queries::{Bank,Builder},native_parking_cohort::{Census,Cohort},native_parking_job::Recipe};
use anyhow::{Context,Result,ensure};
use sop_core::{city_identity::{CityActorId,CityIds},network::{DriveEdge,GraphBudget},play::Ground,traffic::ParkedCar};
use sop_world::{MapIndex,streaming::{Cache,TemporaryCpu},tile_job::PreparedTile};
use std::{mem::size_of,sync::{Arc,Weak}};
struct Entry { owner: Option<ParkedCar>, active: Option<CityActorId>, pavement: Option<(Arc<DriveEdge>,f64)> }
struct Home { cars: Vec<Entry>, recipe: Recipe, builder:Option<Builder>, bank:Option<Arc<Bank>> }
struct Promotion{home:usize,row:usize,proof:sop_core::traffic::ParkedActivation}
pub(crate) struct Registry {
    epoch:u32,map:Weak<MapIndex>,ids:CityIds,homes:Vec<Home>,accepted:Census,
    promotions:Vec<Promotion>,demand:Option<(CityActorId,[[f64;2];2])>,
    // Drop actual cars/recipe buffers before returning their retained credits.
    _memory:TemporaryCpu,
}
impl Registry {
    pub fn header_bytes(homes:usize,cars:usize)->Result<usize>{
        sop_world::streaming::checked_bytes([size_of::<Self>(),homes*size_of::<Home>(),cars*size_of::<Entry>(),1024*size_of::<Promotion>(),8*size_of::<usize>()])
    }
    pub fn prepare(mut cohort:Cohort,index:&Arc<MapIndex>,cache:&Cache<PreparedTile>,ids:&CityIds)->Result<Self>{
        let census=cohort.census(index,cache)?;
        let memory=cache.reserve_temporary_cpu(Self::header_bytes(cohort.tickets().len(),census.accepted)?).context("parking actual registry header credit")?;
        let pool=ids.parked_pool().or_else(||(census.accepted==0).then(||ids.clone())).context("parking actual census-funded pool absent")?;
        ensure!(pool.available()>=census.accepted,"parking accepted census capacity");
        // Validate ALL existing constructor results before issuing the first ID.
        for recipe in cohort.recipes(){for parked in &recipe.output.cars.cars{
            let mut support=sop_core::support::Support::default();support.level=Some(0);support.height=Some(parked.ground);
            ParkedCar::validate(&parked.car,&support,parked.paint)?;
        }}
        let mut count=pool.reserve_capacity(census.accepted)?;
        let mut homes=Vec::new();homes.try_reserve_exact(cohort.tickets().len())?;
        let mut promotions=Vec::new();promotions.try_reserve_exact(1024)?;
        let epoch=cohort.epoch();
        for i in 0..cohort.tickets().len(){
            let recipe=cohort.take_recipe(i).context("parking completed recipe vanished")?;
            let mut cars=Vec::new();cars.try_reserve_exact(recipe.output.cars.cars.len())?;
            let circles=recipe.output.cars.cars.iter().try_fold(0usize,|sum,p|sum.checked_add(Builder::circle_count(&p.car)?).ok_or(sop_core::network::NetworkError::Limit("parked query circle census")))?;
            let builder=Builder::reserve(cache,recipe.output.cars.cars.len(),circles)?;
            homes.push(Home{cars,recipe,builder:Some(builder),bank:None});
        }
        // Every new inline vector exists and is paid before any identity is issued.
        for home in &mut homes{
            let recipe=&mut home.recipe;
            let cars=&mut home.cars;
            // Old constructor-vector capacity remains charged in this SAME recipe.
            // Move each canonical Car/heap once; no constructor or RNG is replayed.
            for parked in recipe.output.cars.cars.drain(..){
                let mut support=sop_core::support::Support::default();support.level=Some(0);support.height=Some(parked.ground);
                let owner=ParkedCar::from_prepared(&pool,&mut count,parked.car,support,parked.paint)?;
                home.builder.as_mut().unwrap().push(owner.id(),owner.car(),owner.support())?;
                cars.push(Entry{owner:Some(owner),active:None,pavement:parked.pavement});
            }
            home.bank=Some(home.builder.take().unwrap().finish(index,epoch,&pool)?);
        }
        Ok(Self{epoch,map:Arc::downgrade(index),ids:pool,homes,accepted:census,promotions,demand:None,_memory:memory})
    }
    pub fn owns(&self,index:&Arc<MapIndex>,epoch:u32)->bool{self.epoch==epoch&&self.map.ptr_eq(&Arc::downgrade(index))}
    pub fn logical(&self)->impl Iterator<Item=&ParkedCar>{self.homes.iter().flat_map(|h|h.cars.iter().filter_map(|e|e.owner.as_ref()))}
    pub fn linked(&self,id:CityActorId)->bool{self.homes.iter().any(|h|h.cars.iter().any(|e|e.active==Some(id)||e.owner.as_ref().is_some_and(|p|p.id()==id)))}
    /// Source tileCars.delete occurs at actual takeSeat, never at approach or
    /// GetIn cancellation. Motion/player remains the only owner of an active car.
    pub fn taken(&mut self,id:CityActorId)->Result<()>{
        let e=self.homes.iter_mut().flat_map(|h|h.cars.iter_mut()).find(|e|e.active==Some(id)).context("actual parked take association absent")?;
        e.active=None; e.pavement=None; Ok(())
    }
    pub fn banks(&self)->impl Iterator<Item=Arc<Bank>>+'_ {self.homes.iter().filter_map(|h|h.bank.clone())}
    pub fn count(&self)->usize{self.homes.iter().map(|h|h.cars.len()).sum()}
    pub fn car(&self,id:CityActorId)->Option<&ParkedCar>{self.logical().find(|p|p.id()==id)}
    pub fn demand(&self)->Option<[[f64;2];2]>{self.demand.map(|(_,r)|r)}
    pub fn omit_near(&mut self,point:[f64;2],radius:f64)->Result<()>{
        ensure!(point.into_iter().chain([radius]).all(f64::is_finite)&&radius>=0.,"parking actual Source overlap rule");
        for home in &mut self.homes{for entry in &mut home.cars{if entry.owner.as_ref().is_some_and(|p|(p.car().x-point[0]).hypot(p.car().y-point[1])<radius){let p=entry.owner.as_ref().unwrap();home.bank.as_ref().unwrap().invalidate(p.id())?;entry.owner=None;entry.pavement=None;}}}Ok(())
    }
    pub fn follow_published(&mut self,index:&Arc<MapIndex>,cache:&Cache<PreparedTile>,replacement:&sop_world::streaming::Replacement)->Result<()>{for home in &mut self.homes{home.recipe.stamp.follow_published(index,cache,replacement)?;}Ok(())}
    /// All selected resources/support are checked before moving any canonical Car.
    /// The caller supplies real swept/query relevance, never camera visibility.
    pub fn promote(&mut self,motion:&mut NativeMotion,world:&impl Ground,budget:&GraphBudget,mut relevant:impl FnMut(&ParkedCar)->Result<bool>)->Result<bool>{
        self.promotions.clear();self.demand=None;let mut selected=0usize;
        for (h,home) in self.homes.iter().enumerate(){for (r,e) in home.cars.iter().enumerate(){let Some(p)=&e.owner else{continue};if !relevant(p)?{continue;}selected+=1;
            if selected>motion.available_source_slots()||selected>self.promotions.capacity(){self.promotions.clear();anyhow::bail!("actual parked finite-owner capacity");}
            if !crate::native_traffic::traffic_footprint_ready(world,p.car())||motion.source_parked_ready(p,&self.ids,world)==Err(crate::native_motion::Error::Unready){self.demand=Some((p.id(),sop_core::play::native_car::readiness_region(p.car(),1./60.).map_err(|e|anyhow::anyhow!("parked support footprint: {e:?}"))?));self.promotions.clear();return Ok(false);}
            motion.source_parked_ready(p,&self.ids,world).map_err(|e|anyhow::anyhow!("parked actual Motion admission: {e:?}"))?;
            self.promotions.push(Promotion{home:h,row:r,proof:p.prepare_activation(budget)?});
        }}
        for promotion in self.promotions.drain(..){let home=&mut self.homes[promotion.home];let entry=&mut home.cars[promotion.row];let p=entry.owner.take().context("parked actual chosen owner disappeared")?;let id=p.id();
            let vehicle=match p.activate(promotion.proof){Ok(v)=>v,Err(rejected)=>{entry.owner=Some(*rejected.car);anyhow::bail!("parked activation: {:?}",rejected.error);}};
            if let Err(rejected)=motion.insert_source_parked(vehicle,&self.ids,world){entry.owner=Some(sop_core::traffic::ParkedCar::restore_unpublished(rejected.vehicle,&self.ids).map_err(|_|anyhow::anyhow!("parked unpublished owner changed"))?);anyhow::bail!("parked Motion publication: {:?}",rejected.error);}
            home.bank.as_ref().unwrap().invalidate(id)?;entry.active=Some(id);
        }Ok(true)
    }
    pub fn status(&self)->serde_json::Value{serde_json::json!({"epoch":self.epoch,"accepted":self.accepted.accepted,"four_wheel":self.accepted.four_wheel,"moto":self.accepted.moto,"logical":self.logical().count(),"active":self.homes.iter().flat_map(|h|&h.cars).filter(|e|e.active.is_some()).count(),"pool_capacity":self.ids.capacity(),"pool_active":self.ids.active(),"header_credit":self._memory.bytes()})}
}
