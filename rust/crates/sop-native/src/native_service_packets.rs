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
    pub fn new(graph:&DriveGraph)->Result<Self,NetworkError>{
        let memory=graph.budget().reserve_memory(Self::capacity_bytes())?;
        Ok(Self{owner:graph.identity(),entries:Vec::with_capacity(CAPACITY),_memory:memory})
    }
    pub fn owns(&self,graph:&DriveGraph)->bool{graph.owns_identity(&self.owner)}
    pub fn clear(&mut self){self.entries.clear();}
    #[cfg(any(target_arch="wasm32",test))]
    pub fn push(&mut self,id:CityActorId,packet:AvatarDrawPacket)->Result<(),NetworkError>{
        if self.entries.len()==self.entries.capacity(){return Err(NetworkError::Limit("actual shared service packet union"));}
        self.entries.push((id,packet));Ok(())
    }
}
