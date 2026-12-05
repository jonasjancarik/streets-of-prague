//! Candidate-only original Source overlays, derived from immutable recipes.
//! They never reset or borrow a live scene's mutable down-state as pristine.
use crate::{bounded::World,standing_trees::{NativeKnownTrunks,Prepared}};
use anyhow::{Result,ensure};
use std::{mem::size_of,sync::{Arc,Weak}};
pub(super) struct Pristine { epoch:u32,world:Weak<World>,pub trunks:NativeKnownTrunks }
impl Pristine {
    pub const BYTES:usize=size_of::<Self>()+Prepared::PRISTINE_PARKING_BYTES+2*size_of::<usize>();
    pub fn prepare(world:&Arc<World>,epoch:u32,available:usize)->Result<Self>{
        ensure!(epoch>0&&available>=Self::BYTES,"parking actual candidate epoch/pristine credit");
        let standing=world.standing.as_ref().ok_or_else(||anyhow::anyhow!("parking original standing recipe absent"))?;
        let trunks=standing.pristine_parking_occupancy(available-size_of::<Self>()-2*size_of::<usize>())?;
        Ok(Self{epoch,world:Arc::downgrade(world),trunks})
    }
    pub fn owns(&self,world:&Arc<World>)->bool{self.epoch>0&&self.world.ptr_eq(&Arc::downgrade(world))}
    pub fn epoch(&self)->u32{self.epoch}
    pub fn blocked(&self,world:&Arc<World>,x:f64,y:f64)->bool{
        world.parking_pristine_base_blocked(x,y)||self.trunks.blocked(x,y)||world.shelters.as_ref().is_some_and(|s|s.pristine_overlay_cell(0,x,y,0)==255)
    }
}
