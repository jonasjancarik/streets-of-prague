//! Read-only full-roster person relevance. This bank never changes solver receipts.
use super::{Error, actors, backend::{Backend, Body}, driver, sparse_contacts};
use rapier3d_f64::{math::Vector, parry::bounding_volume::{Aabb, BoundingVolume}, prelude::ColliderHandle};
use sop_core::{city_identity::CityActorId, driving::Car};
const CAR_CAPACITY:usize=actors::contact_capacity::CARS+2;
// Store a 1x1 through 2x2 envelope once by its minimum corner.
// A single-cell probe checks that cell and its three possible predecessors.
// Larger solids keep a common chain. Multi-cell probes use the full oracle.
const SPANNING:usize=256;
const END:u16=u16::MAX;
const _:()=assert!(CAR_CAPACITY+super::NATIVE_R2_PROP_CAPACITY+1<END as usize);
fn cell(x:f64,z:f64)->(i32,i32){((x/16.).floor() as i32,(z/16.).floor() as i32)}
fn bucket(x0:f64,z0:f64,x1:f64,z1:f64)->usize {
    let (x,z)=cell(x0,z0);
    if (x,z)!=cell(x1,z1){return SPANNING;}
    (x as usize&15)|((z as usize&15)<<4)
}
fn origin(b: &Aabb) -> usize {
    let (x,z) = cell(b.mins.x,b.mins.z);
    let (end_x,end_z) = cell(b.maxs.x,b.maxs.z);
    if end_x > x.saturating_add(1) || end_z > z.saturating_add(1) {
        return SPANNING;
    }
    (x as usize&15)|((z as usize&15)<<4)
}
fn car_bucket(id:Option<CityActorId>)->usize {
    id.map_or(SPANNING, |id| id.slot() as usize & (SPANNING-1))
}
struct Query { next_car:u16, next:u16, car:Option<Option<CityActorId>>, collider:Option<ColliderHandle>, bounds:Aabb }
pub(super) struct Queries { car_heads:[u16;SPANNING+1], heads:[u16;SPANNING+1], values:Vec<Query>, stamp:Option<(u64,u64)>,prop_limit:usize,cars:usize,snapshots:usize }
impl Queries {
    pub fn new(prop_limit:usize)->Result<Self,Error>{
        if prop_limit==0||prop_limit>super::NATIVE_R2_PROP_CAPACITY{return Err(Error::Limit);}
        Ok(Self{car_heads:[END;SPANNING+1],heads:[END;SPANNING+1],values:Vec::with_capacity(CAR_CAPACITY+prop_limit+1),stamp:None,prop_limit,cars:0,snapshots:0})
    }
    pub fn capacity_bytes(prop_limit:usize)->usize { std::mem::size_of::<Self>()+2*std::mem::size_of::<usize>()+(CAR_CAPACITY+prop_limit+1)*std::mem::size_of::<Query>() }
    fn check(&self,epoch:u64,sequence:u64)->Result<(),Error>{if self.stamp==Some((epoch,sequence)){Ok(())}else{Err(Error::ForeignSource)}}
    fn push(&mut self,mut query:Query)->Result<(),Error>{
        if self.values.len()==CAR_CAPACITY+self.prop_limit+1{return Err(Error::Limit);}
        let key=origin(&query.bounds);
        if let Some(id) = query.car {
            query.next_car=std::mem::replace(&mut self.car_heads[car_bucket(id)],self.values.len() as u16);
        }
        query.next=std::mem::replace(&mut self.heads[key],self.values.len() as u16);
        self.values.push(query);
        Ok(())
    }
    fn any(&self,key:usize,previous:Option<ColliderHandle>,test:impl Fn(&Query)->bool)->bool{
        // A retained narrow-phase pair can matter outside the current sweep.
        if key==SPANNING||previous.is_some()||self.values.len()<16{
            return self.values.iter().any(test);
        }
        let west = (key & 240) | (key.wrapping_sub(1) & 15);
        for at in [key, west, (key+240)&255, (west+240)&255, SPANNING] {
            let mut cursor=self.heads[at];
            while cursor!=END {
                let q=&self.values[cursor as usize];
                if test(q){return true;}
                cursor=q.next;
            }
        }
        false
    }
    pub fn begin(&mut self,b:&Backend,dynamic:impl Iterator<Item=Result<(Option<CityActorId>,Body,Aabb),Error>>,props:impl Iterator<Item=Body>,epoch:u64,sequence:u64)->Result<(),Error>{
        self.stamp=None;self.car_heads.fill(END);self.heads.fill(END);self.values.clear();self.cars=0;self.snapshots=0;
        for value in dynamic {if self.cars==CAR_CAPACITY{return Err(Error::Limit);}let(id,body,rays)=value?;let mut bounds=sparse_contacts::collider_aabb(b,body,None,true)?;bounds.merge(&rays);
            self.push(Query{next_car:END,next:END,car:Some(id),collider:Some(body.collider),bounds})?;self.cars+=1;}
        for (i,body) in props.enumerate() {if i==self.prop_limit{return Err(Error::Limit);}let bounds=sparse_contacts::collider_aabb(b,body,None,false)?;
            self.push(Query{next_car:END,next:END,car:None,collider:Some(body.collider),bounds})?;}
        self.stamp=Some((epoch,sequence));Ok(())
    }
    pub fn car_present(&self,id:Option<CityActorId>,epoch:u64,sequence:u64)->Result<bool,Error>{
        self.check(epoch,sequence)?;
        let mut i=self.car_heads[car_bucket(id)];
        while i!=END {
            let query=&self.values[i as usize];
            if query.car==Some(id){return Ok(true);}
            i=query.next_car;
        }
        Ok(false)
    }
    /// A genuine Source car not installed yet. The same canonical conservative
    /// closure radius encloses its chassis, wheel rays, spin and fixed-step sweep.
    pub fn cold_car(&mut self,id:Option<CityActorId>,car:&Car,height:Option<f64>,epoch:u64,sequence:u64)->Result<(),Error>{
        if self.car_present(id,epoch,sequence)? {return Ok(());}
        let h=car.external_motion.map(|_|car.origin[2]).or(height).ok_or(Error::Invalid)?;
        let r=driver::contact_radius(car);if !h.is_finite()||!r.is_finite(){return Err(Error::Invalid);}
        let p=Vector::new(car.x,h,-car.y);
        if self.cars==CAR_CAPACITY{return Err(Error::Limit);}
        self.push(Query{next_car:END,next:END,car:Some(id),collider:None,bounds:Aabb::new(p-Vector::splat(r),p+Vector::splat(r))})?;self.cars+=1;Ok(())
    }
    pub fn snapshot(&mut self,b:&Backend,s:&actors::Snapshot,epoch:u64,sequence:u64)->Result<(),Error>{
        self.check(epoch,sequence)?;
        if self.snapshots==1{return Err(Error::Limit);}
        self.push(Query{next_car:END,next:END,car:None,collider:None,bounds:s.query_aabb(b.world.integration_parameters.prediction_distance())?})?;self.snapshots+=1;Ok(())
    }
    pub fn unknown_relevant(&self,b:&Backend,point:[f64;2],radius:f64,previous:Option<ColliderHandle>,epoch:u64,sequence:u64)->Result<bool,Error>{
        self.check(epoch,sequence)?;if !point.into_iter().chain([radius]).all(f64::is_finite)||radius<0.{return Err(Error::Invalid);}
        let key=bucket(point[0]-radius,-point[1]-radius,point[0]+radius,-point[1]+radius);
        Ok(self.any(key,previous,|q|(point[0]+radius>=q.bounds.mins.x&&point[0]-radius<=q.bounds.maxs.x&&-point[1]+radius>=q.bounds.mins.z&&-point[1]-radius<=q.bounds.maxs.z)
            ||q.collider.zip(previous).is_some_and(|(a,p)|b.world.narrow_phase.contact_pair(a,p).is_some())))
    }
    pub fn relevant(&self,b:&Backend,s:&actors::Snapshot,previous:Option<ColliderHandle>,epoch:u64,sequence:u64)->Result<bool,Error>{
        self.check(epoch,sequence)?;let bounds=s.query_aabb(b.world.integration_parameters.prediction_distance())?;
        Ok(self.intersects(b, bounds, previous))
    }
    pub fn civilian(&self, b: &Backend, p: &actors::PersonQuery, previous: Option<ColliderHandle>,
        epoch: u64, sequence: u64) -> Result<Option<actors::Snapshot>, Error>
    {
        self.check(epoch, sequence)?;
        let prediction = b.world.integration_parameters.prediction_distance();
        if let Some(bounds) = p.capsule_bounds(prediction)? {
            return Ok(self.intersects(b, bounds, previous).then(|| p.snapshot()));
        }
        let snapshot = p.snapshot();
        let bounds = snapshot.query_aabb(prediction)?;
        Ok(self.intersects(b, bounds, previous).then_some(snapshot))
    }
    fn intersects(&self, b: &Backend, bounds: Aabb, previous: Option<ColliderHandle>) -> bool {
        let key=bucket(bounds.mins.x,bounds.mins.z,bounds.maxs.x,bounds.maxs.z);
        self.any(key,previous,|q|q.bounds.intersects(&bounds)||q.collider.zip(previous).is_some_and(|(a,p)|b.world.narrow_phase.contact_pair(a,p).is_some()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use actors::{Key,Primitive,Snapshot};
    use sop_core::{city_identity::CityIds,network::{GraphBudget,GraphLimits}};
    #[test]
    fn civilian_preflight_matches_full_rigid_query_at_cell_edges_and_in_motion() {
        let budget = GraphBudget::new(GraphLimits::default());
        let ids = CityIds::new(&budget, 4).unwrap();
        let lease = ids.allocate().unwrap();
        let mut backend = Backend::new();
        let props: Vec<_> = (-8..8).map(|i| backend.insert_prop(
            [0.5, 1., 0.5], [f64::from(i) * 16., 1., 0.], [0., 0., 0., 1.], 8.,
        )).collect();
        let mut queries = Queries::new(super::super::BASE_PROP_CAPACITY).unwrap();
        queries.begin(&backend, std::iter::empty(), props.iter().copied(), 1, 1).unwrap();
        let prediction = backend.world.integration_parameters.prediction_distance();
        let capsule = Primitive::Capsule { radius: 0.3, half_segment: 0.5, offset: 0.8 };
        let fallen = Primitive::Box { half: [0.8, 0.3, 0.25], offset: [0.2, 0.3, 0.] };
        let mut person = actors::PersonQuery {
            id: lease.id(), primitive: capsule, position: [0.; 3], heading: 0., velocity: [0.; 3],
        };
        for primitive in [capsule, fallen] {
            person.primitive = primitive;
            for i in -160..=160 {
                person.position = [f64::from(i) / 8., 0.012, -0.5];
                person.heading = f64::from(i) * 0.37;
                person.velocity = [8., 0., -3.4];
                let full = person.snapshot();
                let fast = person.capsule_bounds(prediction).unwrap();
                assert_eq!(fast.is_some(), primitive == capsule);
                if let Some(bounds) = fast {
                    let original = full.query_aabb(prediction).unwrap();
                    assert_eq!(bounds.mins, original.mins);
                    assert_eq!(bounds.maxs, original.maxs);
                }
                let selected = queries.civilian(&backend, &person, None, 1, 1).unwrap();
                assert_eq!(selected.is_some(), queries.relevant(&backend, &full, None, 1, 1).unwrap());
                if let Some(snapshot) = selected {
                    assert_eq!(snapshot.key, full.key);
                    assert_eq!(snapshot.matrix, full.matrix);
                    assert_eq!(snapshot.velocity, full.velocity);
                }
            }
        }
        person.primitive = capsule;
        assert!(matches!(queries.civilian(&backend, &person, None, 1, 2), Err(Error::ForeignSource)));
        person.heading = f64::NAN;
        assert!(matches!(queries.civilian(&backend, &person, None, 1, 1), Err(Error::Invalid)));
        person.heading = 0.;
        person.primitive = Primitive::Capsule { radius: 0.3, half_segment: 4., offset: 0.8 };
        assert!(matches!(queries.civilian(&backend, &person, None, 1, 1), Err(Error::Invalid)));
    }
    #[test]
    fn frozen_car_chains_keep_generation_aliases_and_clear_on_next_step() {
        let budget=GraphBudget::new(GraphLimits::default());
        let ids=CityIds::new(&budget,1024).unwrap();
        let mut leases:Vec<_>=(0..514).map(|_|ids.allocate().unwrap()).collect();
        let backend=Backend::new();
        let mut queries=Queries::new(super::super::BASE_PROP_CAPACITY).unwrap();
        queries.begin(&backend,std::iter::empty(),std::iter::empty(),1,1).unwrap();
        let car=Car::new(0.,0.,0.);
        for id in leases.iter().map(|l| Some(l.id())).chain([None]) {
            queries.cold_car(id,&car,Some(0.),1,1).unwrap();
            queries.cold_car(id,&car,Some(0.),1,1).unwrap();
        }
        assert_eq!(queries.cars,515);
        for lease in &leases {assert!(queries.car_present(Some(lease.id()),1,1).unwrap());}
        let old=leases.pop().unwrap();
        let slot=old.id().slot();
        drop(old);
        let fresh=ids.allocate().unwrap();
        assert_eq!(fresh.id().slot(),slot);
        assert!(!queries.car_present(Some(fresh.id()),1,1).unwrap());
        queries.begin(&backend,std::iter::empty(),std::iter::empty(),1,2).unwrap();
        assert!(!queries.car_present(None,1,2).unwrap());
        assert!(!queries.car_present(Some(leases[0].id()),1,2).unwrap());
    }
    #[test]
    fn full_logical_roster_keeps_real_prop_and_walker_queries_without_nearest_clipping(){
        let budget=GraphBudget::new(GraphLimits::default());
        let ids=CityIds::new_with_crowd_pool(&budget,1024,1216).unwrap();
        let people=ids.crowd_pool().unwrap();
        let leases:Vec<_>=(0..1200).map(|_|people.allocate().unwrap()).collect();
        let mut backend=Backend::new();
        let body=backend.insert_prop([0.5,1.,0.5],[0.,1.,0.],[0.,0.,0.,1.],8.);
        let mut queries=Queries::new(super::super::BASE_PROP_CAPACITY).unwrap();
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
        assert_eq!(dense,50);
        let mut input = actors::Inputs::default();
        input.bind_city_namespace(&ids).unwrap();
        assert_eq!(input.crowd_query_limit(1024),48);
        assert_eq!(input.crowd_query_limit(1022),dense);
        assert_eq!(input.crowd_query_limit(0),512);
        for i in 0..512 {
            let p = person(i,0.);
            assert!(queries.relevant(&backend,&p,None,1,1).unwrap());
            input.push(p).unwrap();
        }
        assert_eq!(input.push(person(512,0.)), Err(Error::Limit));
        assert_eq!(input.iter().count(),512);
        for (i,p) in input.iter().enumerate() {
            assert_eq!(p.key,Key::Person(leases[i].id()));
        }
        input.push(walker).unwrap();
        assert_eq!(input.iter().count(),513);
        input.clear();
        assert_eq!(input.crowd_query_limit(0),48);
        assert_eq!(queries.relevant(&backend,&person(0,0.),None,1,2),Err(Error::ForeignSource));
        assert_eq!(ids.active(),0);assert_eq!(people.active(),1200);
        // Explicit primitive record-capacity proof; no logical gameplay actor
        // or Source identity is minted by these distinct backend boxes.
        let cars:Vec<_>=(0..CAR_CAPACITY).map(|i|backend.insert_prop([0.5,1.,0.5],[i as f64*4.,1.,0.],[0.,0.,0.,1.],8.)).collect();
        let props:Vec<_>=(0..super::super::NATIVE_R2_PROP_CAPACITY).map(|i|backend.insert_prop([0.5,1.,0.5],[i as f64*4.,1.,10.],[0.,0.,0.,1.],8.)).collect();
        let mut native=Queries::new(super::super::NATIVE_R2_PROP_CAPACITY).unwrap();
        let dynamic=||cars.iter().copied().map(|b|Ok((None,b,sparse_contacts::collider_aabb(&backend,b,None,true).unwrap())));
        native.begin(&backend,dynamic(),props.iter().copied(),2,1).unwrap();native.snapshot(&backend,&walker,2,1).unwrap();
        assert_eq!(native.values.len(),CAR_CAPACITY+super::super::NATIVE_R2_PROP_CAPACITY+1);
        assert_eq!(native.snapshot(&backend,&walker,2,1),Err(Error::Limit));
        assert!(std::mem::size_of::<Queries>()+2*std::mem::size_of::<usize>()+native.values.capacity()*std::mem::size_of::<Query>()<=Queries::capacity_bytes(super::super::NATIVE_R2_PROP_CAPACITY));
        // Exact scalar oracle at cell edges, negative coordinates, hash
        // aliases, solids crossing cells and real cold/hot shapes.
        for i in -80..1400 {
            let x=i as f64*0.25;
            for z in [0.,1.,10.,256.,-10.]{
                let mut candidate=person(0,x);
                candidate.matrix[3][2]=z;
                let b=candidate.query_aabb(backend.world.integration_parameters.prediction_distance()).unwrap();
                assert_eq!(native.relevant(&backend,&candidate,None,2,1).unwrap(),native.values.iter().any(|q|q.bounds.intersects(&b)));
                let r=0.3;
                let scalar=native.values.iter().any(|q|x+r>=q.bounds.mins.x&&x-r<=q.bounds.maxs.x&&z+r>=q.bounds.mins.z&&z-r<=q.bounds.maxs.z);
                assert_eq!(native.unknown_relevant(&backend,[x,-z],r,None,2,1).unwrap(),scalar);
            }
        }
        let capacity=native.values.capacity();
        native.begin(&backend,dynamic(),props.iter().copied(),2,2).unwrap();assert_eq!(native.values.capacity(),capacity);
        assert_eq!(native.unknown_relevant(&backend,[0.,-10.],0.3,None,2,1),Err(Error::ForeignSource));
        assert!(native.unknown_relevant(&backend,[0.,-10.],0.3,None,2,2).unwrap());
        assert_eq!(native.begin(&backend,std::iter::empty(),props.iter().copied().chain(props.first().copied()),2,3),Err(Error::Limit));
        assert_eq!(native.unknown_relevant(&backend,[0.,-10.],0.3,None,2,3),Err(Error::ForeignSource));
        let mut shared=Queries::new(super::super::BASE_PROP_CAPACITY).unwrap();
        assert_eq!(shared.begin(&backend,std::iter::empty(),props[..33].iter().copied(),2,1),Err(Error::Limit));
        assert!(matches!(Queries::new(super::super::NATIVE_R2_PROP_CAPACITY+1),Err(Error::Limit)));
        eprintln!("person query actual allocation Native{} / Shared{}; categorycar/prop/walker and stale/refusedstamp preserved",Queries::capacity_bytes(super::super::NATIVE_R2_PROP_CAPACITY),Queries::capacity_bytes(super::super::BASE_PROP_CAPACITY));
    }
}
