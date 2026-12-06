//! Main-owned frame scratch for the SAME global City person union. Medical
//! and Fire upload their actual role packets sequentially before this storage
//! is reused. No packet reference or animation/person authority escapes it.
use sop_core::{city_identity::CityActorId,network::{DriveGraph,DriveGraphIdentity,GraphMemory,NetworkError}};
use sop_world::models::avatar::AvatarDrawPacket;
pub(crate) const CAPACITY:usize=1024;
pub(crate) struct Packets {
    owner:DriveGraphIdentity,
    pub entries:Vec<(CityActorId,AvatarDrawPacket)>,
    _memory:GraphMemory,
}
impl Packets {
    pub const fn capacity_bytes()->usize{std::mem::size_of::<Self>()+CAPACITY*std::mem::size_of::<(CityActorId,AvatarDrawPacket)>()}
    pub fn new(graph:&DriveGraph)->Result<Self,NetworkError>{Self::new_room(graph,CAPACITY)}
    fn new_room(graph:&DriveGraph,capacity:usize)->Result<Self,NetworkError>{
        let bytes=if capacity==CAPACITY{Self::capacity_bytes()}else{std::mem::size_of::<Self>()+capacity*std::mem::size_of::<(CityActorId,AvatarDrawPacket)>()};
        let memory=graph.budget().reserve_memory(bytes)?;
        let mut entries=Vec::new();entries.try_reserve_exact(capacity).map_err(|_|NetworkError::Limit("actual service packet allocation"))?;
        if entries.capacity()!=capacity{return Err(NetworkError::Limit("actual service packet paid capacity"));}
        Ok(Self{owner:graph.identity(),entries,_memory:memory})
    }
    #[cfg(not(target_arch="wasm32"))]
    pub fn new_source(graph:&DriveGraph,claims:&sop_core::presentation::avatar_claims::Selection)->Result<Self,NetworkError>{
        validate_claims(claims)?;Self::new_room(graph,48)
    }
    #[cfg(not(target_arch="wasm32"))]
    pub fn prepare_room(current:&mut Option<Self>,graph:&DriveGraph,claims:Option<&sop_core::presentation::avatar_claims::Selection>,source_pending:bool)->Result<bool,NetworkError>{
        if let Some(claims)=claims{validate_claims(claims)?;}
        let capacity=if claims.is_some(){48}else if source_pending{0}else{CAPACITY};
        if current.as_ref().is_some_and(|p|p.owns(graph)&&p.entries.capacity()==capacity){return Ok(true);}
        // Old scratch is empty and no reference escapes a role upload, but keep
        // it fully paid until the funded candidate succeeds and is published.
        let candidate=match if let Some(claims)=claims{Self::new_source(graph,claims)}else if source_pending{Self::new_room(graph,0)}else{Self::new(graph)}{
            Ok(value)=>value,Err(NetworkError::Limit(_))=>return Ok(false),Err(error)=>return Err(error),
        };
        *current=Some(candidate);Ok(true)
    }
    pub fn owns(&self,graph:&DriveGraph)->bool{graph.owns_identity(&self.owner)}
    pub fn clear(&mut self){self.entries.clear();}
    #[cfg(any(target_arch="wasm32",test))]
    pub fn push(&mut self,id:CityActorId,packet:AvatarDrawPacket)->Result<(),NetworkError>{
        if self.entries.len()==self.entries.capacity(){return Err(NetworkError::Limit("actual shared service packet union"));}
        self.entries.push((id,packet));Ok(())
    }
}

#[cfg(not(target_arch="wasm32"))]
fn validate_claims(claims:&sop_core::presentation::avatar_claims::Selection)->Result<(),NetworkError>{
    let selected=claims.keys.iter().flatten().count();
    if selected+usize::from(claims.foreground)>48{return Err(NetworkError::Limit("actual global full-avatar claims including foreground"));}
    for (i,key) in claims.keys.iter().enumerate(){if let Some(key)=key&&claims.keys[..i].iter().flatten().any(|other|other.id==key.id){return Err(NetworkError::Invalid("duplicate global avatar identity"));}}
    Ok(())
}

#[cfg(all(test,not(target_arch="wasm32")))]
mod source_room_tests {
    use super::*;
    use sop_core::{city_identity::CityIds,network::{GraphBudget,GraphLimits},presentation::avatar_claims::{Key,Revision,Selection}};
    #[test]
    fn actual_global_selected_room_funds_overlap_and_preserves_pending_on_refusal(){
        let budget=GraphBudget::new(GraphLimits{bytes:8*1024*1024,..Default::default()});
        let graph=DriveGraph::with_budget(budget.clone());
        let foreign=DriveGraph::with_budget(budget.clone());
        let ids=CityIds::new(&budget,1024).unwrap();
        let leases:Vec<_>=(0..48).map(|_|ids.allocate().unwrap()).collect();
        let mut claims=Selection{keys:[None;48],foreground:true};
        // All genuine priority kinds plus civilians/Inspector/mounted figures
        // share one selection; foreground reserves the remaining48th slot.
        for (i,key) in claims.keys[..47].iter_mut().enumerate(){
            let id=leases[i].id();
            *key=Some(match i%7{
                0=>Key::role(id,Revision::Police(i as u64),i%2),
                1=>Key::role(id,Revision::Fire(i as u64),i%2),
                2=>Key::role(id,Revision::Medical(i as u64),i%2),
                3=>Key::role(id,Revision::Refuse(i as u64),i%2),
                4=>Key::inspector(id),5=>Key::mounted(id),
                _=>Key::person(id,Default::default(),9),
            });
        }
        let historical=Packets::new(&graph).unwrap();
        assert_eq!(historical.entries.capacity(),1024);
        let historical_bytes=historical._memory.bytes();drop(historical);
        let mut current=None;
        assert!(Packets::prepare_room(&mut current,&graph,None,true).unwrap());
        assert_eq!(current.as_ref().unwrap().entries.capacity(),0);
        let source_bytes=std::mem::size_of::<Packets>()+48*std::mem::size_of::<(CityActorId,AvatarDrawPacket)>();
        let spare=budget.limits().bytes-budget.usage().bytes;
        let held=budget.reserve_memory(spare-source_bytes+1).unwrap();
        let before=budget.usage().bytes;
        assert!(!Packets::prepare_room(&mut current,&graph,Some(&claims),true).unwrap());
        assert_eq!(budget.usage().bytes,before);
        assert_eq!(current.as_ref().unwrap().entries.capacity(),0);
        assert!(current.as_ref().unwrap().owns(&graph));
        drop(held);
        assert!(Packets::prepare_room(&mut current,&graph,Some(&claims),true).unwrap());
        let packets=current.as_ref().unwrap();
        assert_eq!(packets.entries.capacity(),48);
        assert_eq!(packets._memory.bytes(),source_bytes);
        assert!(!packets.owns(&foreign));
        let before=budget.usage().bytes;
        claims.keys[47]=Some(Key::mounted(leases[47].id()));
        assert!(Packets::prepare_room(&mut current,&graph,Some(&claims),true).is_err());
        assert_eq!(budget.usage().bytes,before);
        assert_eq!(current.as_ref().unwrap().entries.capacity(),48);
        claims.foreground=false;
        validate_claims(&claims).unwrap();
        claims.keys[47]=claims.keys[0];
        assert!(validate_claims(&claims).is_err());
        drop(current);
        assert_eq!(budget.usage().bytes,before-source_bytes);
        println!("service scratch historical={historical_bytes} Source={source_bytes} saved={}B; all actor/coarse banks unchanged",historical_bytes-source_bytes);
    }
}
