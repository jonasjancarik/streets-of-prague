//! Full-mode Source constructors keep their exact linear ownership while the
//! already-solved frame waits for authentic Scene geometry. No second solve.
use super::*;
impl State{
    #[cfg(any(target_arch="wasm32",test))]
    pub(crate) fn source_births_pending(&self)->bool{self.cars.iter().any(|c|c.source_birth.is_some())}
    #[cfg(any(target_arch="wasm32",feature="rapier-physics"))]
    pub(crate) fn birth_regions(&self)->impl Iterator<Item=Result<[[f64;2];2],NetworkError>>+'_ {
        self.source_storage.iter().filter_map(|s|s.staged_patrol.as_ref().map(|p|&p.vehicle().car))
            .chain(self.source_storage.iter().filter_map(|s|s.staged_block.as_ref()).flat_map(|b|b.vehicles()).map(|v|&v.car))
            .chain(self.pending_chaser.iter().map(|(p,_)|p.car()))
            .chain(self.cars.iter().filter(|c|c.source_birth.is_some()).map(|c|&c.vehicle.car))
            .map(|car|sop_core::play::native_car::readiness_region(car,0.).map_err(|_|NetworkError::Invalid("Police actual constructor source bounds")))
    }
    #[cfg(target_arch="wasm32")]
    pub(crate) fn support_regions(&self)->impl Iterator<Item=Result<[[f64;2];2],NetworkError>>+'_ {
        self.cars.iter().map(|c|&c.vehicle.car)
            .map(|car|sop_core::play::native_car::readiness_region(car,1./60.).map_err(|_|NetworkError::Invalid("Police actual car source bounds")))
            .chain(self.birth_regions())
            .chain(self.officers.iter().map(|o|Ok([[o.actor.point[0]-8.,o.actor.point[1]-8.],[o.actor.point[0]+8.,o.actor.point[1]+8.]])))
            .chain(self.pending.iter().map(|candidate|{let p=candidate.edge().path().at(candidate.station());Ok([[p.x-8.,p.y-8.],[p.x+8.,p.y+8.]])}))
            .chain(self.response_demand.iter().map(|p|Ok([[p[0]-8.,p[1]-8.],[p[0]+8.,p[1]+8.]])))
            .chain(self.air.iter().filter_map(|air|air.demand()).map(|p|Ok([[p[0]-8.,p[1]-8.],[p[0]+8.,p[1]+8.]])))
    }
    /// Only the next real pre-solve boundary may release constructor poses.
    /// Current Source birth controls are already retained on the same Chase.
    #[cfg(feature="rapier-physics")]
    pub(crate) fn release_source_births(&mut self,world:&impl Ground,epoch:u32,next_sequence:u64)->Result<Option<Point>,NetworkError>{
        for chase in &mut self.cars{
            let Some((born_epoch,born_sequence))=chase.source_birth else{continue};
            if born_epoch!=epoch||born_sequence>=next_sequence{return Err(NetworkError::Invalid("Police next sole source birth boundary"));}
            if !crate::native_traffic::traffic_footprint_ready(world,&chase.vehicle.car){return Ok(Some([chase.vehicle.car.x,chase.vehicle.car.y]));}
            chase.vehicle.support.track(world,chase.vehicle.car.x,chase.vehicle.car.y);
            if chase.vehicle.support.height.is_none_or(|h|!h.is_finite()){return Err(NetworkError::Invalid("Police actual source birth support"));}
            chase.source_birth=None;chase.held=false;
        }
        Ok(None)
    }
    #[allow(clippy::too_many_arguments,reason="Borrow the same Source frame/providers/pictures and linear chosen constructor")]
    pub(super) fn stage_source_patrol<E:Environment,H:HostBodies>(&mut self,frame:&Frame<'_,E,H>,traffic:&mut NativeTraffic,motion:&native_motion::NativeMotion,pictures:&impl Pictures,candidate:SpawnCandidate,random:&mut impl FnMut()->f64)->Result<(),NetworkError>{
        use crate::native_traffic::police_birth::Construction;
        let physical=frame.environment.birth_frame((frame.epoch,frame.stamp))?;
        match traffic.stage_source_police(&frame.navigation.drive,candidate,physical.scope(),&mut||pictures.preflight(&self.assets,1).is_ok(),random)?{
            Construction::Blocked{candidate,gate}=>{
                self.pending=Some(candidate);
                self.hold=Some(match gate{sop_core::traffic::AdmissionGate::BodySelectionUnavailable=>NetworkError::Invalid("Police genuine patrol pictures unavailable"),_=>NetworkError::Limit("Police patrol actual constructor resources")});
                return Ok(());
            },
            Construction::Ready(mut staged)=>{
                let vehicle=staged.vehicle_mut();
                vehicle.support.track(frame.environment.world(),vehicle.car.x,vehicle.car.y);
                if vehicle.support.height.is_none_or(|h|!h.is_finite()){return Err(NetworkError::Invalid("Police staged patrol actual support"));}
                // This is Source's one post-constructor armour draw. A held
                // retry sees this SAME car, paint, Route, lease and decision.
                if sample(random)?<0.15{vehicle.car.armour_police().map_err(|_|NetworkError::Invalid("Police patrol actual ram"))?;}
                self.source_storage.as_mut().unwrap().staged_patrol=Some(staged);
            },
        }
        self.finish_source_patrol(frame,traffic,motion)
    }
    pub(super) fn finish_source_patrol<E:Environment,H:HostBodies>(&mut self,frame:&Frame<'_,E,H>,traffic:&mut NativeTraffic,motion:&native_motion::NativeMotion)->Result<(),NetworkError>{
        let staged=self.source_storage.as_mut().unwrap().staged_patrol.take().ok_or(NetworkError::Invalid("Police actual staged patrol absent"))?;
        let vehicle=staged.vehicle();
        match frame.environment.source_birth(&vehicle.car,&vehicle.support,Some(vehicle.id()),(frame.epoch,frame.stamp),BirthPeers{traffic,motion,bodies:&*frame.bodies,police:&self.cars,staged:&[]})?{
            BirthReady::Missing(point)=>{
                self.response_demand=Some(point);
                self.source_storage.as_mut().unwrap().staged_patrol=Some(staged);
                self.hold=Some(NetworkError::Invalid("Police actual sealed birth geometry pending"));
                Ok(())
            },
            BirthReady::Blocked=>{
                // Occupied solved geometry cannot clear while this exact
                // Source phase is frozen. Cancel only this unpublished owner;
                // the existing two-second patrol timer retries naturally.
                drop(staged);self.hold=None;self.response_demand=None;Ok(())
            },
            BirthReady::Ready=>match traffic.publish_source_police(&frame.navigation.drive,staged){
                Ok(car)=>{self.reserve_crew(car)?;self.emit(Event::Patrol{car})?;self.hold=None;self.response_demand=None;Ok(())},
                Err(error)=>{self.source_storage.as_mut().unwrap().staged_patrol=Some(error.staged);Err(error.error)},
            },
        }
    }
}
