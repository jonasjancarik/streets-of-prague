//! Full Source policy storage uses the existing primary namespace. This is
//! storage funding, not another population, simulation, or actor-count target.
use super::{Chase,Crew,Event,Officer};
use sop_core::{city_identity::CityActorId,network::{GraphBudget,GraphMemory,NetworkError,Point},police::OtherOfficer};
use sop_world::models::avatar::AvatarController;
use std::mem::{replace,size_of};

const CARS:usize=0;
const OFFICERS:usize=1;
const CREW:usize=2;
const ROLE:usize=3;
const CONTROLLER_CREDITS:usize=5;
const EVENTS:usize=6;
const MOVERS:usize=7;
const MOVER_STAGE:usize=8;
const POINTS:usize=9;
const SNAPSHOTS:usize=10;

pub(super) struct Storage {
    primary:usize,
    pub car_prefix:Option<super::CarPrefix>,
    pub early_prefix:Option<super::EarlyPrefix>,
    pub staged_patrol:Option<crate::native_traffic::police_birth::Staged>,
    pub staged_block:Option<Box<super::response::BlockBirth>>,
    pub budget:GraphBudget,
    controllers:Vec<GraphMemory>,
    pub movers:Vec<CityActorId>,
    pub mover_stage:Vec<CityActorId>,
    #[cfg(feature="rapier-physics")]
    pub mover_stamp:Option<(u64,u64)>,
    pub points:Vec<Point>,
    pub snapshots:Vec<Option<OtherOfficer>>,
    #[cfg(feature="rapier-physics")]
    pub people:crate::native_crowd::rigid_contacts::Frame<1024>,
    vectors:[Option<GraphMemory>;12],
    // Drop actual owned buffers/controller credits before their header permit.
    _memory:GraphMemory,
}
impl Storage {
    pub fn new(budget:&GraphBudget,primary:usize)->Result<Box<Self>,NetworkError>{
        if primary==0||primary>1024{return Err(NetworkError::Invalid("full Source Police actual primary scope"));}
        let memory=budget.reserve_memory(size_of::<Self>())?;
        Ok(Box::new(Self{primary,car_prefix:None,early_prefix:None,staged_patrol:None,staged_block:None,budget:budget.clone(),vectors:std::array::from_fn(|_|None),controllers:Vec::new(),movers:Vec::new(),mover_stage:Vec::new(),
            #[cfg(feature="rapier-physics")]mover_stamp:None,
            points:Vec::new(),snapshots:Vec::new(),
            #[cfg(feature="rapier-physics")]people:Default::default(),_memory:memory}))
    }
    pub fn primary(&self)->usize{self.primary}
    pub fn paid_bytes(&self)->usize{self._memory.bytes()+self.vectors.iter().flatten().map(GraphMemory::bytes).sum::<usize>()+self.controllers.iter().map(GraphMemory::bytes).sum::<usize>()}
    /// Old and replacement buffers both retain their own Graph credit while
    /// they coexist. Only moved records enter the replacement; no Clone/actor
    /// construction/identity changes occur here.
    fn grow<T>(budget:&GraphBudget,values:&mut Vec<T>,memory:&mut Option<GraphMemory>,needed:usize,extra:usize)->Result<(),NetworkError>{
        if values.capacity()>=needed{return Ok(());}
        let bytes=needed.checked_mul(size_of::<T>().checked_add(extra).ok_or(NetworkError::Limit("Police storage item invoice"))?).ok_or(NetworkError::Limit("Police storage invoice"))?;
        let credit=budget.reserve_memory(bytes)?;
        let mut next=Vec::new();next.try_reserve_exact(needed).map_err(|_|NetworkError::Limit("Police funded vector allocation"))?;
        if next.capacity()!=needed{return Err(NetworkError::Limit("Police actual vector capacity"));}
        next.append(values);
        drop(replace(values,next));
        *memory=Some(credit);
        Ok(())
    }
    /// Called before Source constructors or namespace/crew mutations. All
    /// general consumers have room for the same actual future obligations.
    #[allow(clippy::too_many_arguments,reason="Prepay the existing distinct owner buffers before one Source admission")]
    pub fn reserve(
        &mut self,budget:&GraphBudget,cars:&mut Vec<Chase>,officers:&mut Vec<Officer>,crew:&mut Vec<Crew>,roles:&mut [Vec<AvatarController>;2],events:&mut Vec<Event>,additional_cars:usize,additional_people:usize,
    )->Result<(),NetworkError>{
        let car_count=cars.len().checked_add(additional_cars).ok_or(NetworkError::Limit("Police actual car obligations"))?;
        let people=officers.len().checked_add(crew.len()).and_then(|n|n.checked_add(additional_people)).ok_or(NetworkError::Limit("Police actual person obligations"))?;
        if car_count.checked_add(people).is_none_or(|n|n>self.primary){return Err(NetworkError::Limit("Police same primary union"));}
        Self::grow(budget,cars,&mut self.vectors[CARS],car_count,0)?;
        #[cfg(feature="rapier-physics")]
        let skin=size_of::<super::r2_bounds::Cache>();
        #[cfg(not(feature="rapier-physics"))]
        let skin=0;
        Self::grow(budget,officers,&mut self.vectors[OFFICERS],people,skin)?;
        Self::grow(budget,crew,&mut self.vectors[CREW],people,0)?;
        Self::grow(budget,&mut self.movers,&mut self.vectors[MOVERS],car_count,0)?;
        Self::grow(budget,&mut self.mover_stage,&mut self.vectors[MOVER_STAGE],car_count,0)?;
        Self::grow(budget,&mut self.points,&mut self.vectors[POINTS],car_count,0)?;
        Self::grow(budget,&mut self.snapshots,&mut self.vectors[SNAPSHOTS],people,0)?;
        // Every remaining crew member can be the next actual alternating role.
        // A selected controller moves into Officer and returns to this SAME pool.
        let room=crew.len().checked_add(additional_people).ok_or(NetworkError::Limit("Police future crew figures"))?;
        let needed=roles.iter().map(|v|room.saturating_sub(v.len())).sum::<usize>();
        let credits=self.controllers.len().checked_add(needed).ok_or(NetworkError::Limit("Police actual controller credits"))?;
        if credits>2*self.primary{return Err(NetworkError::Limit("Police primary controller storage"));}
        Self::grow(budget,&mut self.controllers,&mut self.vectors[CONTROLLER_CREDITS],credits,0)?;
        for(role,pool)in roles.iter_mut().enumerate(){
            // Every issued controller may synchronously return (including a
            // whole arrival/reset). Pay its empty pool slot while it is out.
            let issued=officers.iter().filter(|o|o.role()==role).count();
            let n=pool.len().checked_add(issued).and_then(|n|n.checked_add(room.saturating_sub(pool.len()))).ok_or(NetworkError::Limit("Police actual returning role room"))?;
            Self::grow(budget,pool,&mut self.vectors[ROLE+role],n,0)?;
        }
        // Actual finite Source effects can exceed the old 16/8 estimate. The
        // event room is prepaid from these current obligations, never a fixed
        // logical-person or nearest-picture cut.
        let event_room=events.len().checked_add(4*(car_count+people)+16).ok_or(NetworkError::Limit("Police Source event room"))?;
        Self::grow(budget,events,&mut self.vectors[EVENTS],event_room,0)
    }
    #[cfg(not(target_arch="wasm32"))]
    pub fn retirements(&mut self,values:&mut Vec<crate::native_player_vehicle::Retired>,additional:usize)->Result<(),NetworkError>{
        let needed=values.len().checked_add(additional).filter(|n|*n<=self.primary)
            .ok_or(NetworkError::Limit("Police actual retained retirement union"))?;
        Self::grow(&self.budget,values,&mut self.vectors[11],needed,0)
    }
    pub fn controllers(&mut self,budget:&GraphBudget,roles:&mut [Vec<AvatarController>;2],crew:usize,assets:&super::Assets)->Result<(),NetworkError>{
        let additional=roles.iter().map(|pool|crew.saturating_sub(pool.len())).sum::<usize>();
        if self.controllers.len()+additional>self.controllers.capacity()||roles.iter().any(|pool|pool.capacity()<crew){return Err(NetworkError::Invalid("Police figures must be funded before construction"));}
        if additional==0{return Ok(());}
        let quotes=[assets.role(0).controller_quote(),assets.role(1).controller_quote()];
        let [male,female]=quotes;let quotes=[male.map_err(|_|NetworkError::Invalid("actual Police male controller invoice"))?,female.map_err(|_|NetworkError::Invalid("actual Police female controller invoice"))?];
        // Both actual role obligations are prepaid BEFORE either constructor.
        // This temporary credit bank is itself paid, and drops before its loan.
        let header_bytes=size_of::<Vec<GraphMemory>>().checked_add(additional.checked_mul(size_of::<GraphMemory>()).ok_or(NetworkError::Limit("Police controller staging invoice"))?).ok_or(NetworkError::Limit("Police controller staging invoice"))?;
        let _headers=budget.reserve_memory(header_bytes)?;
        let mut credits=Vec::new();credits.try_reserve_exact(additional).map_err(|_|NetworkError::Limit("Police controller credit allocation"))?;
        if credits.capacity()!=additional{return Err(NetworkError::Limit("actual Police controller credit capacity"));}
        for (pool,quote) in roles.iter().zip(quotes){
            for _ in pool.len()..crew{credits.push(budget.reserve_memory(quote.construction_bytes-size_of::<AvatarController>())?);}
        }
        let before=roles.each_ref().map(Vec::len);
        let result=(||->Result<(),NetworkError>{
            for(role,pool)in roles.iter_mut().enumerate(){
                while pool.len()<crew{
                    let controller=assets.role(role).civilian_controller(0,0).map_err(|_|NetworkError::Invalid("actual Source Police uniform controller"))?;
                    if controller.retained_bytes()!=quotes[role].retained_bytes{return Err(NetworkError::Limit("actual Source Police controller vector capacities"));}
                    pool.push(controller);
                }
            }Ok(())
        })();
        if let Err(error)=result{
            // Actual new controllers die before either still-owned heap loan.
            for(pool,len)in roles.iter_mut().zip(before){pool.truncate(len);}return Err(error);
        }
        self.controllers.append(&mut credits);

        Ok(())
    }
}
