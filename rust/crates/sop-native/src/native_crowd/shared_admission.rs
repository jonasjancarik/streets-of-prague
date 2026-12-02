//! Count-only admission over actual shared civilians. No ID, RNG or constructor.
use super::*;
#[derive(Clone,Copy,PartialEq,Eq)]
pub(super) enum Role{Stop,BusDriver}
#[derive(Clone,Copy,Default,serde::Serialize)]
pub(super) struct Snapshot{
    spare_people:usize,protected_mounted:usize,stop_circulation:usize,bus_driver:usize,
    owned_stop:usize,owned_driver:usize,reserved_people:usize,reservation_shortfall:usize,
    mounted_limit:usize,mounted_backpressure:bool,reason:&'static str,
}

impl NativeCrowd{
    fn shared_role_live(&self,role:Role)->bool{
        self.shared_people.iter().flatten().any(|&(id,kind)|kind==role&&self.core.people().iter().any(|p|p.id()==id))
    }
    pub(super) fn note_shared_person(&mut self,id:CityActorId,role:Role)->Result<(),NetworkError>{
        let at=self.shared_people.iter().position(|p|p.is_none_or(|(old,_)|!self.core.people().iter().any(|a|a.id()==old)))
            .ok_or(NetworkError::Limit("shared civilian role records"))?;
        self.shared_people[at]=Some((id,role));Ok(())
    }
    fn stop_credit(&self,requested:bool)->usize{usize::from(requested&&!self.shared_role_live(Role::Stop))}
    fn driver_credit(&self,requested:bool)->usize{usize::from(requested&&!self.driver_reserved&&!self.shared_role_live(Role::BusDriver))}
    /// Reserve missing real roles before a future mounted actor is admitted.
    /// Existing people/mission/constructor/ejection reservations remain charged.
    pub(crate) fn shared_rider_admission(&mut self,stop:bool,driver:bool,mounted:usize)->usize{
        let spare=self.spare_ejections();let stop_circulation=self.stop_credit(stop);let bus_driver=self.driver_credit(driver);
        let requested=stop_circulation+bus_driver;let mounted_limit=spare.saturating_sub(requested).min(7);
        let after_existing=spare.saturating_sub(mounted.saturating_sub(self.r2_ejection_count()));
        let reserved_people=requested.min(after_existing);
        self.shared_admission=Snapshot{spare_people:spare,protected_mounted:mounted,stop_circulation,bus_driver,
            owned_stop:usize::from(self.shared_role_live(Role::Stop)),owned_driver:usize::from(self.driver_reserved||self.shared_role_live(Role::BusDriver)),
            reserved_people,reservation_shortfall:requested-reserved_people,mounted_limit,mounted_backpressure:mounted>=mounted_limit,
            reason:if stop&&driver{"stop_circulation_and_source_bus_driver"}else if stop{"stop_circulation"}else if driver{"source_bus_driver"}else{"mounted_ejections"}};
        mounted_limit
    }
    /// Alighters preserve the driver's opportunity, and vice versa. A real live
    /// person already owns its role; it is never counted a second time.
    pub(crate) fn waiting_protected(&self,mounted:usize,driver:bool)->usize{
        mounted.saturating_sub(self.r2_ejection_count())+self.driver_credit(driver)
    }
    pub(super) fn bus_driver_protected(&self,mounted:usize,stop:bool)->usize{
        mounted.saturating_sub(self.r2_ejection_count())+self.stop_credit(stop)
    }
}

#[cfg(test)]
mod tests{
    use super::*;
    struct Clear;
    impl Ground for Clear{fn height(&self,_:f64,_:f64)->f64{0.}fn solid(&self,_:f64,_:f64)->bool{false}fn road_at(&self,_:f64,_:f64)->Option<bool>{Some(false)}}
    #[test]
    fn actual_seven_spares_keep_stop_and_bus_driver_before_future_mounts(){
        let fixture:serde_json::Value=serde_json::from_slice(include_bytes!("../../../../tests/fixtures/crowd.json")).unwrap();
        let mut graph=WalkGraph::default();let _batch=graph.add_batch(serde_json::from_value(fixture["cases"][0]["definition"]["edges"].clone()).unwrap()).unwrap();
        let ids=CityIds::new(graph.budget(),16).unwrap();let mut c=NativeCrowd::new_with_capacity(&graph,ids.clone(),1,8).unwrap();
        let p=graph.edges()[0].path().at(2.);c.prepare_first(&graph,&Clear,[p.x,p.y],Wardrobe::default(),&mut||0.4).unwrap();
        let ambient=c.admit(&Clear,&mut|_|true).unwrap().unwrap();let before=ids.available();
        assert_eq!(c.spare_ejections(),7);assert_eq!(c.shared_rider_admission(true,true,0),5);
        assert_eq!(ids.available(),before);assert!(c.core.people().iter().any(|a|a.id()==ambient));assert!(c.pending().is_none());
        assert_eq!(c.shared_admission.reserved_people,2);assert_eq!(c.shared_admission.reservation_shortfall,0);
        assert_eq!(c.shared_rider_admission(true,true,7),5);assert!(c.shared_admission.mounted_backpressure);assert_eq!(c.shared_admission.reservation_shortfall,2);
        assert_eq!(ids.available(),before); // Already admitted obligations are not removed.
        let protected=c.waiting_protected(5,true);assert_eq!(protected,6);assert!(c.waiting_available(protected));
        let alighter=c.waiting_spawn(&graph,&Clear,[p.x,p.y],[0.,1.],Wardrobe::default(),protected,&mut||0.4,&mut|_|true).unwrap().unwrap();
        assert_ne!(alighter,ambient);assert!(c.shared_role_live(Role::Stop));assert_eq!(c.shared_rider_admission(true,true,5),5);
        assert!(!c.waiting_available(c.waiting_protected(5,true)),"second alighter cannot consume driver's real credit");
        let driver=c.reserve_bus_driver(&graph,5,true).unwrap();assert_eq!(c.spare_ejections(),5);
        assert_eq!(c.shared_rider_admission(true,true,5),5);assert_eq!(c.shared_admission.owned_driver,1);
        assert!(!c.waiting_available(c.waiting_protected(5,true)));
        c.cancel_bus_driver_reservation(driver);assert_eq!(c.spare_ejections(),6);
        assert!(c.retire(alighter));assert!(!c.shared_role_live(Role::Stop));assert_eq!(c.shared_rider_admission(true,true,0),5);
        assert!(c.core.people().iter().any(|a|a.id()==ambient));assert_eq!(c.capacity,8);
    }
}
