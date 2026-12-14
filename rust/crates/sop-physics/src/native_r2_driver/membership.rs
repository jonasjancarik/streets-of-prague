//! Full-ID lookup for one immutable roster or one contact closure.
//! A successful contact callback rebuilds all slots before another lookup.
use super::{CAPACITY,CityActorId,Plan};
const TABLE:usize=2*CAPACITY;
const _:()=assert!(TABLE.is_power_of_two()&&CAPACITY<u16::MAX as usize);
pub(super) struct Membership([u16;TABLE]);
const _:()=assert!(std::mem::size_of::<Membership>()==4096);
impl Membership{
    pub(super) const ZERO:Self=Self([0;TABLE]);
    fn hash(id:CityActorId)->usize{
        let mut x=(u64::from(id.generation())<<32)|u64::from(id.slot());
        x=(x^(x>>30)).wrapping_mul(0xbf58476d1ce4e5b9);
        x=(x^(x>>27)).wrapping_mul(0x94d049bb133111eb);
        (x^(x>>31))as usize&(TABLE-1)
    }
    pub(super) fn rebuild(&mut self,plan:&Plan){self.rebuild_with(plan,Self::hash)}
    fn rebuild_with(&mut self,plan:&Plan,hash:impl Fn(CityActorId)->usize){
        self.0.fill(0);
        for(i,p)in plan.values.iter().enumerate(){
            let Some(p)=p else{continue};let mut at=hash(p.id)&(TABLE-1);let mut inserted=false;
            for _ in 0..TABLE{
                let slot=self.0[at];
                if slot==0{self.0[at]=(i+1)as u16;inserted=true;break;}
                if plan.values[usize::from(slot)-1].is_some_and(|old|old.id==p.id){inserted=true;break;}
                at=(at+1)&(TABLE-1);
            }
            assert!(inserted,"contact membership exceeds its complete fixed table");
        }
    }
    pub(super) fn contains(&self,plan:&Plan,id:CityActorId)->bool{self.slot(plan,id).is_some()}
    pub(super) fn slot(&self,plan:&Plan,id:CityActorId)->Option<usize>{self.slot_with(plan,id,Self::hash)}
    fn slot_with(&self,plan:&Plan,id:CityActorId,hash:impl Fn(CityActorId)->usize)->Option<usize>{
        let mut at=hash(id)&(TABLE-1);
        for _ in 0..TABLE{
            let slot=self.0[at];if slot==0{return None;}
            let i=usize::from(slot)-1;
            if plan.values[i].as_ref().is_some_and(|p|p.id==id){return Some(i);}
            at=(at+1)&(TABLE-1);
        }
        unreachable!("contact membership has no empty terminator at half capacity")
    }
}

#[cfg(test)]
mod tests{
    use super::*;
    use sop_core::{city_identity::CityIds,network::{GraphBudget,GraphLimits}};
    #[test]
    fn all_public_slots_full_ids_and_adversarial_collisions_match_linear_membership(){
        let graph=GraphBudget::new(GraphLimits::default());let ids=CityIds::new(&graph,4534).unwrap();
        let mut leases=(0..4534).map(|_|Some(ids.allocate().unwrap())).collect::<Vec<_>>();
        let keys=leases.iter().map(|l|l.as_ref().unwrap().id()).collect::<Vec<_>>();
        let mut plan=Plan::default();let mut index=Membership::ZERO;index.rebuild(&plan);
        for &id in &keys{assert_eq!(index.contains(&plan,id),plan.contains(id));}
        plan.values[1023]=Some(super::super::Planned{id:keys[4533],intent:None});
        plan.values[7]=Some(super::super::Planned{id:keys[7],intent:None});
        plan.values[301]=plan.values[7];index.rebuild(&plan);
        for &id in &keys{assert_eq!(index.contains(&plan,id),plan.contains(id));}
        {
            let slot=plan.slot_lookup();
            assert_eq!(slot(keys[7]),Some(7));
            assert_eq!(slot(keys[4533]),Some(1023));
            assert_eq!(slot(keys[8]),None);
        }
        drop(leases[7].take());let replacement=ids.allocate().unwrap();assert_eq!(replacement.id().slot(),7);assert_ne!(replacement.id(),keys[7]);
        assert!(!index.contains(&plan,replacement.id()),"generation reuse is not the former full ID");
        for(i,&id)in keys.iter().take(CAPACITY).enumerate(){plan.values[i]=Some(super::super::Planned{id,intent:None});}
        index.rebuild_with(&plan,|_|0);
        for &id in keys.iter().chain(std::iter::once(&replacement.id())){assert_eq!(index.slot_with(&plan,id,|_|0),plan.values.iter().position(|p|p.as_ref().is_some_and(|p|p.id==id)));}
        assert_eq!(super::super::CONTACT_MEMBERSHIP_SCRATCH_BYTES,8192 + super::super::roster::SCRATCH);
    }
}
