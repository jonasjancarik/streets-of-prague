//! Read-only full-roster person relevance. This bank never changes solver receipts.
use super::{Error, actors, backend::{Backend, Body}, driver, sparse_contacts};
use rapier3d_f64::{math::Vector, parry::bounding_volume::{Aabb, BoundingVolume}, prelude::ColliderHandle};
use sop_core::{city_identity::CityActorId, driving::Car};
const CAPACITY:usize=actors::contact_capacity::CARS+2+32+1;
struct Query { car:Option<Option<CityActorId>>, collider:Option<ColliderHandle>, bounds:Aabb }
pub(super) struct Queries { values:Vec<Query>, stamp:Option<(u64,u64)> }
impl Default for Queries { fn default()->Self { Self { values:Vec::with_capacity(CAPACITY),stamp:None } } }
impl Queries {
    pub fn capacity_bytes()->usize { std::mem::size_of::<Self>()+2*std::mem::size_of::<usize>()+CAPACITY*std::mem::size_of::<Query>() }
    fn check(&self,epoch:u64,sequence:u64)->Result<(),Error>{if self.stamp==Some((epoch,sequence)){Ok(())}else{Err(Error::ForeignSource)}}
    fn push(&mut self,query:Query)->Result<(),Error>{if self.values.len()==CAPACITY{return Err(Error::Limit);}self.values.push(query);Ok(())}
    pub fn begin(&mut self,b:&Backend,dynamic:impl Iterator<Item=Result<(Option<CityActorId>,Body,Aabb),Error>>,props:impl Iterator<Item=Body>,epoch:u64,sequence:u64)->Result<(),Error>{
        self.stamp=None;self.values.clear();
        for value in dynamic {let(id,body,rays)=value?;let mut bounds=sparse_contacts::collider_aabb(b,body,None,true)?;bounds.merge(&rays);
            self.push(Query{car:Some(id),collider:Some(body.collider),bounds})?;}
        for body in props {let bounds=sparse_contacts::collider_aabb(b,body,None,false)?;
            self.push(Query{car:None,collider:Some(body.collider),bounds})?;}
        self.stamp=Some((epoch,sequence));Ok(())
    }
    pub fn car_present(&self,id:Option<CityActorId>,epoch:u64,sequence:u64)->Result<bool,Error>{self.check(epoch,sequence)?;Ok(self.values.iter().any(|q|q.car==Some(id)))}
    /// A genuine Source car not installed yet. The same canonical conservative
    /// closure radius encloses its chassis, wheel rays, spin and fixed-step sweep.
    pub fn cold_car(&mut self,id:Option<CityActorId>,car:&Car,height:Option<f64>,epoch:u64,sequence:u64)->Result<(),Error>{
        if self.car_present(id,epoch,sequence)? {return Ok(());}
        let h=car.external_motion.map(|_|car.origin[2]).or(height).ok_or(Error::Invalid)?;
        let r=driver::contact_radius(car);if !h.is_finite()||!r.is_finite(){return Err(Error::Invalid);}
        let p=Vector::new(car.x,h,-car.y);
        self.push(Query{car:Some(id),collider:None,bounds:Aabb::new(p-Vector::splat(r),p+Vector::splat(r))})
    }
    pub fn snapshot(&mut self,b:&Backend,s:&actors::Snapshot,epoch:u64,sequence:u64)->Result<(),Error>{
        self.check(epoch,sequence)?;
        self.push(Query{car:None,collider:None,bounds:s.query_aabb(b.world.integration_parameters.prediction_distance())?})
    }
    pub fn unknown_relevant(&self,b:&Backend,point:[f64;2],radius:f64,previous:Option<ColliderHandle>,epoch:u64,sequence:u64)->Result<bool,Error>{
        self.check(epoch,sequence)?;if !point.into_iter().chain([radius]).all(f64::is_finite)||radius<0.{return Err(Error::Invalid);}
        Ok(self.values.iter().any(|q|(point[0]+radius>=q.bounds.mins.x&&point[0]-radius<=q.bounds.maxs.x&&-point[1]+radius>=q.bounds.mins.z&&-point[1]-radius<=q.bounds.maxs.z)
            ||q.collider.zip(previous).is_some_and(|(a,p)|b.world.narrow_phase.contact_pair(a,p).is_some())))
    }
    pub fn relevant(&self,b:&Backend,s:&actors::Snapshot,previous:Option<ColliderHandle>,epoch:u64,sequence:u64)->Result<bool,Error>{
        self.check(epoch,sequence)?;let bounds=s.query_aabb(b.world.integration_parameters.prediction_distance())?;
        Ok(self.values.iter().any(|q|q.bounds.intersects(&bounds)||q.collider.zip(previous).is_some_and(|(a,p)|b.world.narrow_phase.contact_pair(a,p).is_some())))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use actors::{Key,Primitive,Snapshot};
    use sop_core::{city_identity::CityIds,network::{GraphBudget,GraphLimits}};
    #[test]
    fn full_logical_roster_keeps_real_prop_and_walker_queries_without_nearest_clipping(){
        let budget=GraphBudget::new(GraphLimits::default());
        let ids=CityIds::new_with_crowd_pool(&budget,1024,1216).unwrap();
        let people=ids.crowd_pool().unwrap();
        let leases:Vec<_>=(0..1200).map(|_|people.allocate().unwrap()).collect();
        let mut backend=Backend::new();
        let body=backend.insert_prop([0.5,1.,0.5],[0.,1.,0.],[0.,0.,0.,1.],8.);
        let mut queries=Queries::default();
        queries.begin(&backend,std::iter::empty(),std::iter::once(body),1,1).unwrap();
        let person=|i:usize,x:f64|Snapshot{key:Key::Person(leases[i].id()),primitive:Primitive::Capsule{radius:0.3,half_segment:0.5,offset:0.8},matrix:glam::DMat4::from_translation(glam::DVec3::new(x,0.,0.)).to_cols_array_2d(),velocity:[0.;3],angular_velocity:[0.;3],mass:0.};
        let selected=(0..1200).filter(|&i|queries.relevant(&backend,&person(i,i as f64-600.),None,1,1).unwrap()).count();
        assert_eq!(selected,1);
        assert!(queries.unknown_relevant(&backend,[0.,0.],0.3,None,1,1).unwrap());
        assert!(!queries.unknown_relevant(&backend,[30.,0.],0.3,None,1,1).unwrap());
        let mut walker=person(0,20.);walker.key=Key::Walker;
        queries.snapshot(&backend,&walker,1,1).unwrap();
        assert!(queries.relevant(&backend,&person(0,20.),None,1,1).unwrap(),"no-car Walker query is still required");
        let dense=(0..50).filter(|&i|queries.relevant(&backend,&person(i,0.),None,1,1).unwrap()).count();
        assert_eq!(dense,50);assert!(dense>actors::contact_capacity::CROWD_PEOPLE,"the host must hold the whole genuine dense set before solve, never select nearest48");
        assert_eq!(queries.relevant(&backend,&person(0,0.),None,1,2),Err(Error::ForeignSource));
        assert_eq!(ids.active(),0);assert_eq!(people.active(),1200);
    }
}
