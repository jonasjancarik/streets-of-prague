//! Scene-owned Source tile cars. Logical owners retain paid canonical data;
//! only actual query/contact obligations promote the SAME lease into Motion.
use crate::{native_motion::NativeMotion,native_traffic::parked_queries::{Bank,Builder},native_parking_cohort::{Census,Cohort},native_parking_job::Recipe};
use anyhow::{Context,Result,ensure};
use sop_core::{city_identity::{CityActorId,CityIds},network::{DriveEdge,GraphBudget},play::Ground,traffic::ParkedCar};
use sop_world::{MapIndex,streaming::{Cache,TemporaryCpu},tile_job::PreparedTile};
use std::{mem::size_of,sync::{Arc,Weak}};
struct Entry { owner: Option<ParkedCar>, active: Option<CityActorId>, pavement: Option<(Arc<DriveEdge>,f64)>,pose:sop_core::presentation::Transform,paint:[f32;4], selected:bool }
struct Home { cars: Vec<Entry>, recipe: Recipe, builder:Option<Builder>, bank:Option<Arc<Bank>> }
struct Promotion{home:usize,row:usize,proof:sop_core::traffic::ParkedActivation}
pub(crate) struct Registry {
    epoch:u32,map:Weak<MapIndex>,ids:CityIds,homes:Vec<Home>,accepted:Census,
    max_radius:f64,promotions:Vec<Promotion>,demand:Option<(CityActorId,[[f64;2];2])>,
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
            anyhow::ensure!(parked.pose.is_some(),"parking actual accepted picture absent");
            crate::native_traffic::paint(parked.paint)?;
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
                let paint=crate::native_traffic::paint(parked.paint)?;let pose=parked.pose.context("parking prepared ground picture absent")?;
                let owner=ParkedCar::from_prepared(&pool,&mut count,parked.car,support,parked.paint)?;
                home.builder.as_mut().unwrap().push(owner.id(),owner.car(),owner.support())?;
                cars.push(Entry{owner:Some(owner),active:None,pavement:parked.pavement,pose,paint,selected:false});
            }
            home.bank=Some(home.builder.take().unwrap().finish(index,epoch,&pool)?);
        }
        #[cfg(feature="rapier-physics")] let max_radius=homes.iter().flat_map(|h|&h.cars).filter_map(|e|e.owner.as_ref()).map(|p|crate::native_physics::driver::contact_radius(p.car())).fold(0.,f64::max);
        #[cfg(not(feature="rapier-physics"))] let max_radius=0.;
        Ok(Self{max_radius,epoch,map:Arc::downgrade(index),ids:pool,homes,accepted:census,promotions,demand:None,_memory:memory})
    }
    pub fn owns(&self,index:&Arc<MapIndex>,epoch:u32)->bool{self.epoch==epoch&&self.map.ptr_eq(&Arc::downgrade(index))}
    pub fn logical(&self)->impl Iterator<Item=&ParkedCar>{self.homes.iter().flat_map(|h|h.cars.iter().filter_map(|e|e.owner.as_ref()))}
    pub fn poses(&self)->impl Iterator<Item=crate::native_traffic::Pose>+'_ {
        self.homes.iter().flat_map(|h|h.cars.iter()).filter_map(|e|{let p=e.owner.as_ref()?;let c=p.car();let class=c.four_wheel()?.class;
            Some(crate::native_traffic::Pose{id:p.id(),class,paint:e.paint,x:c.x,y:c.y,h:c.h,height:p.support().height?,level:p.support().level,vx:0.,vy:0.,braking:false,angular_velocity:0.,loose:true,broken:0,wheel_picture:None,transform:e.pose})})
    }
    pub fn cycle_poses(&self)->impl Iterator<Item=crate::native_traffic::CyclePose>+'_ {
        self.homes.iter().flat_map(|h|h.cars.iter()).filter_map(|e|{let p=e.owner.as_ref()?;let c=p.car();let sop_core::driving::VehicleKind::TwoWheel(kind)=c.kind()else{return None};
            Some(crate::native_traffic::CyclePose{id:p.id(),kind,courier:c.courier,paint:e.paint,x:c.x,y:c.y,h:c.h,height:p.support().height?,level:p.support().level,vx:0.,vy:0.,angular_velocity:0.,loose:true,braking:false,transform:e.pose,ride:c.cycle_animation(),rider:None,wheels:None})})
    }
    pub fn visit_accepted_ground(&self,visit:&mut dyn FnMut(CityActorId,&sop_core::driving::Car,sop_core::presentation::Transform,f64)->Result<()>)->Result<()>{
        for e in self.homes.iter().flat_map(|h|&h.cars){if let Some(p)=&e.owner{visit(p.id(),p.car(),e.pose,p.car().dimensions().height)?;}}Ok(())
    }
    pub fn linked(&self,id:CityActorId)->bool{self.homes.iter().any(|h|h.cars.iter().any(|e|e.active==Some(id)||e.owner.as_ref().is_some_and(|p|p.id()==id)))}
    /// Source tileCars.delete occurs at actual takeSeat, never at approach or
    /// GetIn cancellation. Motion/player remains the only owner of an active car.
    pub fn taken(&mut self,id:CityActorId)->Result<()>{
        let e=self.homes.iter_mut().flat_map(|h|h.cars.iter_mut()).find(|e|e.active==Some(id)).context("actual parked take association absent")?;
        e.active=None; e.pavement=None; Ok(())
    }
    pub fn banks(&self)->impl Iterator<Item=Arc<Bank>>+'_ {self.homes.iter().filter_map(|h|h.bank.clone())}
    pub fn census(&self)->Census{self.accepted}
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
    #[cfg(feature="rapier-physics")]
    pub fn plan_promotions(&mut self,motion:&NativeMotion,world:&impl Ground,budget:&GraphBudget,mut relevant:impl FnMut(&ParkedCar)->Result<bool>)->Result<bool>{
        self.promotions.clear();self.demand=None;for e in self.homes.iter_mut().flat_map(|h|&mut h.cars){e.selected=false;}
        let result=(||{
            for h in 0..self.homes.len(){for r in 0..self.homes[h].cars.len(){
                let selected=self.homes[h].cars[r].owner.as_ref().map(&mut relevant).transpose()?.unwrap_or(false);
                if selected&&!self.stage(h,r,motion,world,budget)?{return Ok(false);}
            }}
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
                            crate::native_physics::driver::contact_reachable(source.car(),source.support().height,other.car(),other.support().height)
                        }else{false};
                        if connected{ready=self.stage(home,row,motion,world,budget)?;}Ok(())
                    })?;
                    if !ready{return Ok(false);}
                }
                cursor+=1;
            }Ok(true)
        })();
        if !matches!(result,Ok(true)){self.promotions.clear();}result
    }
    #[cfg(feature="rapier-physics")]
    fn stage(&mut self,home:usize,row:usize,motion:&NativeMotion,world:&impl Ground,budget:&GraphBudget)->Result<bool>{
        let e=&self.homes[home].cars[row];if e.selected{return Ok(true);}
        let Some(p)=&e.owner else{return Ok(true);};
        anyhow::ensure!(self.promotions.len()<motion.available_source_slots()&&self.promotions.len()<self.promotions.capacity(),"actual parked finite-owner capacity");
        let readiness=motion.source_parked_ready(p,&self.ids,world);
        if !crate::native_traffic::traffic_footprint_ready(world,p.car())||readiness==Err(crate::native_motion::Error::Unready){
            self.demand=Some((p.id(),sop_core::play::native_car::readiness_region(p.car(),1./60.).map_err(|e|anyhow::anyhow!("parked support footprint: {e:?}"))?));return Ok(false);
        }
        readiness.map_err(|e|anyhow::anyhow!("parked actual Motion admission: {e:?}"))?;
        let proof=p.prepare_activation(budget)?;
        self.homes[home].cars[row].selected=true;self.promotions.push(Promotion{home,row,proof});Ok(true)
    }
    #[cfg(feature="rapier-physics")]
    pub fn publish_promotions(&mut self,motion:&mut NativeMotion,world:&impl Ground)->Result<()>{
        for promotion in self.promotions.drain(..){let home=&mut self.homes[promotion.home];let entry=&mut home.cars[promotion.row];let p=entry.owner.take().context("parked actual chosen owner disappeared")?;let id=p.id();
            let vehicle=match p.activate(promotion.proof){Ok(v)=>v,Err(rejected)=>{entry.owner=Some(*rejected.car);anyhow::bail!("parked activation: {:?}",rejected.error);}};
            if let Err(rejected)=motion.insert_source_parked(vehicle,&self.ids,world){entry.owner=Some(sop_core::traffic::ParkedCar::restore_unpublished(rejected.vehicle,&self.ids).map_err(|_|anyhow::anyhow!("parked unpublished owner changed"))?);anyhow::bail!("parked Motion publication: {:?}",rejected.error);}
            home.bank.as_ref().unwrap().invalidate(id)?;entry.active=Some(id);
        }Ok(())
    }
    pub fn status(&self)->serde_json::Value{serde_json::json!({"epoch":self.epoch,"accepted":self.accepted.accepted,"four_wheel":self.accepted.four_wheel,"moto":self.accepted.moto,"logical":self.logical().count(),"active":self.homes.iter().flat_map(|h|&h.cars).filter(|e|e.active.is_some()).count(),"pool_capacity":self.ids.capacity(),"pool_active":self.ids.active(),"header_credit":self._memory.bytes()})}
}
