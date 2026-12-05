//! The Source PavementDrivers cadence, retained by the same tile-car owner.
use super::*;
use sop_core::{network::{DriveGraph,NetworkError},traffic::{PavementRun,Traffic}};
struct Choice{home:usize,row:usize,id:CityActorId,point:[f64;2],heading:f64,run:PavementRun}
pub(super) struct State{wait:Option<f64>,initial:Option<(u64,f64)>,sequence:Option<u64>,order:Vec<(usize,usize)>,cursor:usize,chosen:Option<Choice>,departed:u64,last:Option<CityActorId>,memory:TemporaryCpu}
impl State{
    pub fn new(cache:&Cache<PreparedTile>,count:usize)->Result<Self>{let memory=cache.reserve_temporary_cpu(count*size_of::<(usize,usize)>()).ok_or(NetworkError::Limit("pavement candidate order credit"))?;let mut order=Vec::new();order.try_reserve_exact(count)?;Ok(Self{wait:None,initial:None,sequence:None,order,cursor:0,chosen:None,departed:0,last:None,memory})}
    pub fn grow(&mut self,cache:&Cache<PreparedTile>,count:usize)->Result<()>{if count<=self.order.capacity(){return Ok(());}let memory=cache.reserve_temporary_cpu(count*size_of::<(usize,usize)>()).ok_or(NetworkError::Limit("pavement live candidate order credit"))?;let mut next=Vec::new();next.try_reserve_exact(count)?;next.extend_from_slice(&self.order);let old=std::mem::replace(&mut self.order,next);drop(old);self.memory=memory;Ok(())}
    pub fn initialize(&mut self,random:&mut sop_core::random::SessionRandom)->Result<()>{if let Some((before,value))=self.initial{if random.draws()==before{ensure!(random.draw()==value,"pavement same private startup cursor");}else{ensure!(random.draws()>before,"pavement startup cursor order");}return Ok(());}let before=random.draws();let value=random.draw();self.wait=Some(10.+value*15.);self.initial=Some((before,value));Ok(())}
    pub fn status(&self)->serde_json::Value{serde_json::json!({"wait":self.wait,"pending":self.chosen.as_ref().map(|c|c.id),"departed":self.departed,"last":self.last,"order_credit":self.memory.bytes()})}
}
fn sample(random:&mut dyn FnMut()->f64)->Result<f64>{let value=random();ensure!(value.is_finite()&&(0. ..1.).contains(&value),"pavement Source random");Ok(value)}
impl Registry{
    pub fn initialize_departures(&mut self,random:&mut sop_core::random::SessionRandom)->Result<()>{self.departures.as_mut().context("pavement real scheduler owner")?.initialize(random)}
    /// Existing Population owns the only 0.5s credit. False retains its exact
    /// order/run while real ground arrives; no extra constructor or body exists.
    #[allow(clippy::too_many_arguments,reason="Borrowed existing Population and same car owners; no duplicate movement or lifetime")]
    pub fn pavement_life(&mut self,sequence:u64,traffic:&mut Traffic,motion:&mut NativeMotion,graph:&DriveGraph,world:&impl Ground,point:[f64;2],random:&mut dyn FnMut()->f64,seen:&mut impl FnMut(f64,f64)->bool,clear:&mut impl FnMut([f64;2],[f64;2],f64)->Result<Option<bool>>)->Result<bool>{
        let mut state=self.departures.take().context("pavement real scheduler owner")?;
        let result=self.pavement_inner(&mut state,sequence,traffic,motion,graph,world,point,random,seen,clear);self.departures=Some(state);result
    }
    #[allow(clippy::too_many_arguments,reason="Same exact borrowed Source lifecycle inputs")]
    fn pavement_inner(&mut self,state:&mut State,sequence:u64,traffic:&mut Traffic,motion:&mut NativeMotion,graph:&DriveGraph,world:&impl Ground,point:[f64;2],random:&mut dyn FnMut()->f64,seen:&mut impl FnMut(f64,f64)->bool,clear:&mut impl FnMut([f64;2],[f64;2],f64)->Result<Option<bool>>)->Result<bool>{
        if state.sequence==Some(sequence)&&state.order.is_empty(){return Ok(true);}
        if state.sequence!=Some(sequence)&&state.order.is_empty(){state.sequence=Some(sequence);let wait=state.wait.as_mut().context("pavement initial Source wait absent")?;*wait-=0.5;if *wait>0.{return Ok(true);}*wait=3.;state.cursor=0;
            for (h,home) in self.homes.iter().enumerate(){for (r,e) in home.cars.iter().enumerate(){if e.pavement.is_none(){continue;}let car=e.owner.as_ref().map(|p|p.car()).or_else(||e.active.and_then(|id|motion.vehicle(id).map(|v|&v.car)));if car.is_some_and(|c|{let d=(c.x-point[0]).hypot(c.y-point[1]);d>15.&&d<80.&&c.two_wheel().is_none()&&c.speed()<0.1&&c.damage==0.&&seen(c.x,c.y)}){ensure!(state.order.len()<state.order.capacity(),"pavement paid accepted census order");state.order.push((h,r));}}}
            // Deliberately deterministic bounded Native interpretation of the
            // Source nontransitive random comparator; not V8-sort draw parity.
            for i in 1..state.order.len(){let mut j=i;while j>0&&sample(random)?<0.5{state.order.swap(j,j-1);j-=1;}}
        }
        while state.cursor<state.order.len(){let(h,r)=state.order[state.cursor];let Some(entry)=self.homes.get(h).and_then(|h|h.cars.get(r))else{state.cursor+=1;state.chosen=None;continue;};let vehicle=entry.active.and_then(|id|motion.vehicle(id));let id=entry.owner.as_ref().map(|p|p.id()).or(entry.active);let car=entry.owner.as_ref().map(|p|p.car()).or_else(||vehicle.map(|v|&v.car));let Some((id,car,(edge,station)))=id.zip(car).zip(entry.pavement.as_ref()).map(|((id,c),e)|(id,c,e))else{state.cursor+=1;state.chosen=None;continue;};
            if car.damage!=0.||car.speed()>=0.1||car.two_wheel().is_some()||vehicle.is_some_and(|_|motion.parked_handback_ready(id).is_err()){state.cursor+=1;state.chosen=None;continue;}
            if state.chosen.is_none(){let Some(run)=PavementRun::choose(car,edge.clone(),*station,random)?else{state.cursor+=1;continue;};state.chosen=Some(Choice{home:h,row:r,id,point:[car.x,car.y],heading:car.h,run});}
            let chosen=state.chosen.as_mut().unwrap();if chosen.id!=id||chosen.point!=[car.x,car.y]||chosen.heading!=car.h{state.cursor+=1;state.chosen=None;continue;}
            let Some(current)=graph.get(&chosen.run.edge.raw().id).filter(|e|e.refs()>0&&e.raw()==chosen.run.edge.raw())else{self.wait=Some("actual_pavement_current_route");return Ok(true);};chosen.run.edge=current.clone();
            if traffic.agents().len()>=1024{self.wait=Some("actual_pavement_traffic_capacity");return Ok(true);}
            let mut ok=true;let mut d=1.;while d<chosen.run.distance(){let(p,n)=chosen.run.point(d);let half=chosen.run.half_width();match clear(p,n,half)?{None=>{self.demand=Some((id,[[p[0]-8.,p[1]-8.],[p[0]+8.,p[1]+8.]]));self.wait=Some("actual_pavement_clearance_support");return Ok(false);},Some(false)=>{ok=false;break;},Some(true)=>{}}
                if d<=chosen.run.check_others_until(){let radius=half+0.3;let overlaps=|other:&sop_core::driving::Car| (other.x-car.x).abs()<chosen.run.run+10.&&(other.y-car.y).abs()<chosen.run.run+10.&&(other.x-p[0]).abs()<4.&&(other.y-p[1]).abs()<4.&&(other.x-p[0]).hypot(other.y-p[1])<=radius+other.dimensions().width/2.;if self.logical().any(|o|o.id()!=id&&overlaps(o.car()))||motion.loose().iter().any(|v|v.vehicle().id()!=id&&overlaps(&v.vehicle().car)){ok=false;break;}}
                d+=1.;}
            if !ok{state.cursor+=1;state.chosen=None;continue;}
            let activation=if let Some(p)=&self.homes[chosen.home].cars[chosen.row].owner{match p.prepare_activation(graph.budget()){Ok(p)=>Some(p),Err(NetworkError::Limit(_))=>{self.wait=Some("actual_pavement_vehicle_credit");return Ok(false);},Err(e)=>return Err(e.into())}}else{None};
            let adoption=match traffic.prepare_pavement(graph,&self.ids,id,car,&chosen.run,random){Ok(p)=>p,Err(NetworkError::Limit(_))=>{self.wait=Some("actual_pavement_route_credit");return Ok(false);},Err(e)=>return Err(e.into())};
            let e=&mut self.homes[chosen.home].cars[chosen.row];let vehicle=if let Some(p)=e.owner.take(){p.activate(activation.context("pavement prepaid activation")?).map_err(|r|anyhow::anyhow!("pavement canonical activation: {:?}",r.error))?}else{motion.retire_mission_loose(id).map_err(|e|anyhow::anyhow!("pavement same Motion lease: {e:?}"))?};
            traffic.adopt_pavement(vehicle,adoption).map_err(|r|anyhow::anyhow!("pavement same Traffic lease: {:?}",r.error))?;self.homes[chosen.home].bank.as_ref().unwrap().invalidate(id)?;e.active=None;e.pavement=None;state.wait=Some(25.+sample(random)?*35.);state.departed+=1;state.last=Some(id);state.order.clear();state.chosen=None;self.wait=None;self.demand=None;return Ok(true);
        }
        state.order.clear();state.chosen=None;self.wait=None;self.demand=None;Ok(true)
    }
}
