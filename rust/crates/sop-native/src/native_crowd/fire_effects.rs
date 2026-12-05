//! Fire/cannon callbacks mutate the SAME actual Crowd full IDs. They neither
//! publish births nor replace the patient/retirement/animation owners.
use super::*;
impl NativeCrowd{
    pub(crate) fn horn_scare(&mut self,point:[f64;2],radius:f64,random:&mut dyn FnMut()->f64)->Result<usize,NetworkError>{
        let count=self.core.source_scare_count(point,radius,random)?;self.prepared=false;Ok(count)
    }
    pub(crate) fn fire_knock(&mut self,id:CityActorId,velocity:[f64;2],hurt:u8,random:&mut dyn FnMut()->f64)->Result<(),NetworkError>{
        self.core.knock(id,velocity,hurt,random)?;self.prepared=false;Ok(())
    }
    pub(crate) fn fire_scare(&mut self,point:[f64;2],radius:f64,random:&mut dyn FnMut()->f64)->Result<(),NetworkError>{
        self.core.source_scare(point,radius,random)?;self.prepared=false;Ok(())
    }
}
