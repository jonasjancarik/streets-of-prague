//! Actual synchronous Source onShot path through the SAME civilian owners.
use super::*;
impl NativeCrowd{
    pub(crate) fn police_shot(&mut self,shot:sop_core::police::Shot,random:&mut dyn FnMut()->f64)->Result<(),NetworkError>{
        if shot.from.into_iter().chain(shot.to).any(|v|!v.is_finite()){return Err(NetworkError::Invalid("police crowd shot"));}
        let d=[shot.to[0]-shot.from[0],shot.to[1]-shot.from[1]];
        let length=d[0]*d[0]+d[1]*d[1];let denominator=if length==0.{1.}else{length};
        // Snapshot only full IDs in current Source actor order. No second
        // person, impulse, route or mutable borrow crosses the real callback.
        let mut ids=[None;MAX_CIVILIANS];let mut len=0;
        for actual in self.core.people(){let p=actual.person();if p.state==crowd::State::Down{continue;}
            let t=(((p.x-shot.from[0])*d[0]+(p.y-shot.from[1])*d[1])/denominator).clamp(0.,1.);
            if (shot.from[0]+d[0]*t-p.x).hypot(shot.from[1]+d[1]*t-p.y)<0.8{
                *ids.get_mut(len).ok_or(NetworkError::Limit("police actual civilian union"))?=Some(actual.id());len+=1;
            }
        }
        for id in ids[..len].iter().flatten(){self.core.knock(*id,[d[0]*0.01,d[1]*0.01],2,random)?;}
        self.prepared=false;
        self.people_dirty = true;
        Ok(())
    }
}
