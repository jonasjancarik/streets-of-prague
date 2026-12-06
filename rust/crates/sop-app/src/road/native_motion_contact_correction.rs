//! Completed actual Source car/standing/tram corrections on the same Physical.
use super::*;
use sop_core::city_identity::CityIds;
const _:()=assert!(std::mem::size_of::<Option<(u64,u64,u64)>>()==32);
impl NativeMotion{
    /// Called only at the shared bridge's successful whole contact boundary,
    /// before life/retirement. Existing Source and sole-solve stamps stay distinct.
    /// The32B receipt is paid by preparation_bytes' actual sizeof(Self), for
    /// each current/candidate owner. Scratch already belongs to this Motion.
    pub fn reconcile_completed_source_contacts(&mut self,host:&mut impl HostBodies,traffic:&mut impl TrafficAccess,ids:&CityIds)->Result<bool,Error>{
        let Some((epoch,sequence))=self.last_external else{return Ok(false);};
        if self.fatal.is_some()||self.phase_generation==0||epoch==0||sequence==0
            ||self.advanced||self.standing_pending||self.car_cursor.is_some()||self.standing_cursor.is_some()||self.tram_cursor.is_some()
            ||self.external_contacts.iter().any(Option::is_some)||self.external_falls.iter().any(Option::is_some){return Err(Error::Sequence);}
        let receipt=(self.phase_generation,epoch,sequence);
        if self.contact_reconciled.is_some_and(|(source,e,s)|source>=receipt.0||e>epoch||e==epoch&&s>=sequence){return Err(Error::Sequence);}
        let count=self.events.len().checked_mul(2).and_then(|n|n.checked_add(self.tram_events.len())).ok_or(Error::Limit)?;
        // Preflight the complete ordered touched union before changing ANY old
        // solver. No callback, RNG, clock or actor transfer runs between passes.
        for commit in [false,true]{
            self.seen.clear();let mut foreground=false;
            for i in 0..count{
                let key=if i<self.events.len()*2{let e=&self.events[i/2];if i.is_multiple_of(2){e.a}else{e.b}}
                    else{self.tram_events[i-self.events.len()*2].car};
                match key{
                    Key::Foreground=>{if foreground{continue;}foreground=true;},
                    Key::City(id)=>{
                        if self.seen.contains(&id){continue;}
                        if self.seen.len()==self.limits.slots{return Err(Error::Limit);}
                        self.seen.insert(id);
                    },
                }
                let body=self.actual_body(host,traffic,key)?;
                if body.car.physical.is_none(){continue;}
                if let Key::City(id)=key{
                    let owned=if host.body(key).is_some(){host.road_peer_owned(key,ids)}
                        else if let Some(v)=self.vehicle(id){v.has_road_peer_owner(ids)}
                        else{traffic.vehicle(id).is_some_and(|v|v.has_road_peer_owner(ids))};
                    if !owned{return Err(Error::Provider);}
                }
                if !commit{body.car.validate_source_contact_correction().map_err(|_|Error::Invalid)?;}
                else{
                    let car=if host.body(key).is_some(){host.car_mut(key).ok_or(Error::Provider)?}
                        else if let Key::City(id)=key{
                            if let Some(i)=self.index(id){&mut self.loose[i].vehicle.car}
                            else{&mut traffic.vehicle_mut(id).ok_or(Error::Provider)?.car}
                        }else{return Err(Error::Provider);};
                    if !car.commit_source_contact_correction().map_err(|_|Error::Invalid)?{return Err(Error::Provider);}
                }
            }
        }
        self.contact_reconciled=Some(receipt);Ok(true)
    }
}

#[cfg(test)]
mod tests{
    use super::*;
    use sop_core::driving::Car;
    struct Flat;
    impl Ground for Flat{fn height(&self,_:f64,_:f64)->f64{0.}fn solid(&self,_:f64,_:f64)->bool{false}}
    struct Cars(Vec<CityVehicle>);
    impl TrafficAccess for Cars{
        fn candidates(&self,_:[f64;2],_:f64,out:&mut Candidates)->Result<(),Error>{for v in &self.0{out.push(Key::City(v.id()))?;}Ok(())}
        fn vehicle(&self,id:CityActorId)->Option<&CityVehicle>{self.0.iter().find(|v|v.id()==id)}
        fn vehicle_mut(&mut self,id:CityActorId)->Option<&mut CityVehicle>{self.0.iter_mut().find(|v|v.id()==id)}
        fn take_for_shunt(&mut self,id:CityActorId)->Option<CityVehicle>{let i=self.0.iter().position(|v|v.id()==id)?;Some(self.0.remove(i))}
    }
    impl StandingTrafficAccess for Cars{
        fn traffic_actors(&self,out:&mut Candidates)->Result<(),Error>{for v in &self.0{out.push(Key::City(v.id()))?;}Ok(())}
        fn resting_circles(&self,_:[f64;2],_:f64,_:&mut StandingCircles)->Result<(),Error>{Ok(())}
    }
    #[test]
    fn completed_actual_source_contact_union_reconciles_once_without_ticking_or_replacing_owner(){
        let budget=sop_core::network::GraphBudget::new(Default::default());let ids=CityIds::new(&budget,8).unwrap();
        let mut traffic=Cars((0..8).map(|_|CityVehicle::from_restored_four_wheel(&budget,&ids,Car::new(0.,-0.1,0.),Default::default(),"#123456").unwrap()).collect());
        let mut game=Game::default();game.car=Car::new(0.,0.,0.);game.driving=true;
        let old=sop_core::physical::Physics::new(&mut game.car,&Flat).unwrap();game.car.physical=Some(Box::new(old));
        let pointer=std::ptr::from_ref(game.car.physical.as_deref().unwrap());
        let mut motion=NativeMotion::with_graph(Default::default(),&budget).unwrap();
        let credit=motion.retained_credit_bytes();let capacity=motion.seen.capacity();
        motion.queue_car_contacts_iter(11,7,std::iter::empty()).unwrap();
        motion.advance_loose(&Flat,1./60.,false).unwrap();
        motion.collide_owned_without_cycles(&mut game,&mut traffic,&Flat).unwrap();
        // Actual Source freezes A's circles for this outer actor; this bounded
        // pile-up executes the real pair kernel and produces >4m separation.
        assert_eq!(motion.events.len(),8);assert!(game.car.y>4.);
        assert!(game.car.physical.as_ref().unwrap().handoff(&game.car).is_err());
        assert_eq!(motion.reconcile_completed_source_contacts(&mut game,&mut traffic,&ids),Err(Error::Sequence));
        motion.collide_standing_owned_without_cycles(&mut game,&mut traffic,&Flat).unwrap();
        let pose=(game.car.x,game.car.y,game.car.h,game.car.vx,game.car.vy,game.car.w,game.car.origin,game.car.axes,game.elapsed);
        let bad=&mut traffic.0[0].car;
        let old=sop_core::physical::Physics::new(bad,&Flat).unwrap();bad.physical=Some(Box::new(old));
        let vx=bad.vx;bad.vx=f64::NAN;
        assert_eq!(motion.reconcile_completed_source_contacts(&mut game,&mut traffic,&ids),Err(Error::Invalid));
        assert!(game.car.physical.as_ref().unwrap().handoff(&game.car).is_err(),"a later invalid peer must not partially reconcile the earlier Original");
        assert_eq!(std::ptr::from_ref(game.car.physical.as_deref().unwrap()),pointer);
        traffic.0[0].car.vx=vx;traffic.0[0].car.physical=None;
        assert!(motion.reconcile_completed_source_contacts(&mut game,&mut traffic,&ids).unwrap());
        assert_eq!(std::ptr::from_ref(game.car.physical.as_deref().unwrap()),pointer);
        assert_eq!((game.car.x,game.car.y,game.car.h,game.car.vx,game.car.vy,game.car.w,game.car.origin,game.car.axes,game.elapsed),pose);
        assert!(game.car.physical.as_ref().unwrap().handoff(&game.car).is_ok());
        assert_eq!(motion.reconcile_completed_source_contacts(&mut game,&mut traffic,&ids),Err(Error::Sequence));
        assert_eq!((motion.retained_credit_bytes(),motion.seen.capacity()),(credit,capacity));
        // A later unknown translation cannot inherit the consumed contact grant.
        game.car.x+=5.;assert!(game.car.physical.as_ref().unwrap().handoff(&game.car).is_err());
        assert_eq!(motion.reconcile_completed_source_contacts(&mut game,&mut traffic,&ids),Err(Error::Sequence));
    }
}
