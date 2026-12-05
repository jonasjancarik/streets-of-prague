//! Borrowed actual accepted weather/rig inputs of the existing Source cohort.
use anyhow::{Context,Result};
use sop_core::city_identity::CityActorId;
pub(crate) struct Input<'a>{pub current:&'a crate::umbrella_picture::State,pub cover:&'a crate::weather::State,pub rain:f64,pub pending:bool}
impl Input<'_>{
    pub fn rig(&self,crowd:&crate::native_crowd::NativeCrowd,view:&crate::native_cycle_view::CycleView)->Result<Option<CityActorId>>{
        if self.pending{return Ok(self.current.rig());}
        for p in crowd.poses(){
            if view.umbrella_candidate(p){
                let serial=crowd.umbrella_serial(p.id).context("actual umbrella Crowd serial absent")?;
                if sop_world::models::umbrellas::eligible(p.state,serial,self.rain,true,||self.cover.umbrella_sheltered(p.x,p.y,p.transform.origin[2]+1.8))?{return Ok(Some(p.id));}
            }
        }
        Ok(None)
    }
}
