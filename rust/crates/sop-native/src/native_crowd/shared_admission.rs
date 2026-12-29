//! Count-only admission over actual shared civilians. No ID, RNG or constructor.
use super::*;
#[derive(Clone,Copy,PartialEq,Eq)]
pub(super) enum Role{Stop,BusDriver,TramDriver,TramAlighter,FireDriver}
#[derive(Clone,Copy,Default,serde::Serialize)]
pub(super) struct Snapshot{
    spare_people:usize,protected_mounted:usize,stop_circulation:usize,bus_driver:usize,
    owned_stop:usize,owned_driver:usize,reserved_people:usize,reservation_shortfall:usize,
    mounted_limit:usize,mounted_backpressure:bool,reason:&'static str,
}

impl NativeCrowd{
    /// Only obligations issued from the same pool can consume a primary car
    /// slot. Full Source civilians/ejections own the separate Crowd pool;
    /// legacy callers still protect their genuinely shared primary slots.
    pub(crate) fn primary_actor_protection(&self,primary:&CityIds,people:usize)->Result<usize,NetworkError>{
        if self.ids.same_pool(primary){
            if people>primary.capacity(){return Err(NetworkError::Limit("primary civilian obligations"));}
            return Ok(people);
        }
        if primary.crowd_pool().is_some_and(|pool|pool.same_pool(&self.ids)){return Ok(0);}
        Err(NetworkError::Invalid("civilian primary identity namespace"))
    }
    pub(super) fn tram_extra_live(&self)->usize{self.shared_people.iter().flatten().filter(|&&(id,role)|matches!(role,Role::TramDriver|Role::TramAlighter)&&self.contact_person(id).is_some()).count()}
    pub(super) fn ordinary_available(&self)->usize{if self.source_population.is_some(){return if self.core.source_reuses(){self.ids.available()}else{self.core.source_vacancies().min(self.ids.available())};}self.base_capacity.saturating_sub(self.core.people().len().saturating_sub(self.tram_extra_live()+self.fire_driver_live()+if self.source_population.is_some(){self.ambient_actors.len()}else{0})).min(self.core.available())}
    pub(crate) fn tram_available(&self)->usize{self.callback_capacity.saturating_sub(self.base_capacity).min(super::TRAM_PEOPLE).saturating_sub(self.tram_extra_live()+self.tram_reserved+usize::from(self.tram_driver_reserved)).min(self.ids.available())}
    pub(crate) fn reserve_tram_wave(&mut self,n:usize)->bool{if self.tram_reserved!=0||n>self.tram_available(){return false;}let Ok(credit)=self.ids.reserve_capacity(n)else{return false;};self.tram_wave=Some(credit);self.tram_reserved=n;true}
    pub(crate) fn cancel_tram_wave(&mut self){self.tram_reserved=0;self.tram_wave=None;}

    pub(super) fn fire_driver_live(&self)->usize{self.shared_people.iter().flatten().filter(|&&(id,role)|role==Role::FireDriver&&self.contact_person(id).is_some()).count()}
    pub(crate) fn fire_driver_available(&self)->usize{self.callback_capacity.saturating_sub(self.base_capacity+super::TRAM_PEOPLE).min(super::FIRE_DRIVER_PEOPLE).saturating_sub(self.fire_driver_live()+usize::from(self.source_birth_kind()==Some(SourceBirthKind::FireDriver))).min(self.ids.available())}
    fn shared_role_live(&self,role:Role)->bool{
        self.shared_people.iter().flatten().any(|&(id,kind)|kind==role&&self.contact_person(id).is_some())
    }
    pub(super) fn note_shared_person(&mut self,id:CityActorId,role:Role)->Result<(),NetworkError>{
        // In the full city, passengers.ts and main.ts publish through
        // Crowd.spawnAt. Once published the walker owns a Crowd slot and
        // lease. The door callback must be reusable at the next stop even
        // if everyone from the previous stop is still in view. A reused
        // Source slot can also have an old role under the same full ID.
        if self.source_population.is_some() && matches!(role, Role::TramDriver | Role::TramAlighter) {
            for row in &mut self.shared_people {
                if row.is_some_and(|(old,_)| old==id) { *row=None; }
            }
            return Ok(());
        }
        // A busy interchange can have more live alighters than the 48
        // physical contact slots. Bound role ownership by the pre-paid
        // logical population. Only scan the high-water mark, not the
        // thousands of empty slots in the full city.
        let at = self.shared_people.iter().position(|p| p.is_some_and(|(old, _)| old == id))
            .or_else(|| self.shared_people.iter()
                .position(|p| p.is_none_or(|(old, _)| self.contact_person(old).is_none())));
        if let Some(i) = at {
            self.shared_people[i] = Some((id, role));
        } else if self.shared_people.len() < self.capacity {
            self.shared_people.push(Some((id, role)));
        } else {
            return Err(NetworkError::Limit("shared civilian role records"));
        }
        Ok(())
    }
    fn stop_credit(&self,requested:bool)->usize{usize::from(requested&&!self.shared_role_live(Role::Stop))}
    fn driver_credit(&self,requested:bool)->usize{usize::from(requested&&!self.driver_reserved&&!self.shared_role_live(Role::BusDriver))}
    /// Reserve missing real roles before a future mounted actor is admitted.
    /// Existing people/mission/constructor/ejection reservations remain charged.
    pub(crate) fn shared_rider_admission(&mut self,stop:bool,driver:bool,mounted:usize)->usize{
        let spare = self.spare_ejections();
        let owned_stop = self.shared_role_live(Role::Stop);
        let owned_driver = self.driver_reserved || self.shared_role_live(Role::BusDriver);
        let stop_circulation = usize::from(stop && !owned_stop);
        let bus_driver = usize::from(driver && !owned_driver);
        let requested=stop_circulation+bus_driver;let mounted_limit=1024;
        let after_existing=spare;
        let reserved_people=requested.min(after_existing);
        self.shared_admission=Snapshot{spare_people:spare,protected_mounted:mounted,stop_circulation,bus_driver,
            owned_stop:usize::from(owned_stop),owned_driver:usize::from(owned_driver),
            reserved_people,reservation_shortfall:requested-reserved_people,mounted_limit,mounted_backpressure:false,
            reason:if stop&&driver{"stop_circulation_and_source_bus_driver"}else if stop{"stop_circulation"}else if driver{"source_bus_driver"}else{"mounted_ejections"}};
        mounted_limit
    }
    /// Alighters preserve the driver's opportunity, and vice versa. A real live
    /// person already owns its role; it is never counted a second time.
    pub(crate) fn waiting_protected(&self,_mounted:usize,driver:bool)->usize{
        self.driver_credit(driver)
    }
    pub(super) fn bus_driver_protected(&self,_mounted:usize,stop:bool)->usize{
        self.stop_credit(stop)
    }
    pub(super) fn ordinary_driver_protected(&self,mounted:usize,stop:bool,buses:bool)->usize{
        self.bus_driver_protected(mounted,stop)+self.driver_credit(buses)
    }
}

#[cfg(test)]
mod tests{
    use super::*;
    struct Clear;
    impl Ground for Clear{fn height(&self,_:f64,_:f64)->f64{0.}fn solid(&self,_:f64,_:f64)->bool{false}fn road_at(&self,_:f64,_:f64)->Option<bool>{Some(false)}}
    #[test]
    fn primary_stock_protects_actual_identity_pool_instead_of_seven_visual_riders(){
        let graph=WalkGraph::default();let settings=crowd::population::Settings::default();
        let ids=CityIds::new_with_crowd_pool(graph.budget(),1024,settings.capacity()).unwrap();
        let source=NativeCrowd::new_source(&graph,ids.clone(),8,settings).unwrap();
        let legacy=NativeCrowd::new_with_capacity(&graph,ids.clone(),0,8).unwrap();
        let foreign=CityIds::new_with_crowd_pool(graph.budget(),1024,settings.capacity()).unwrap();
        let before=(ids.available(),ids.crowd_pool().unwrap().available(),graph.budget().usage().bytes);
        for riders in [0,7,8,48,1024]{
            assert_eq!(source.primary_actor_protection(&ids,riders).unwrap(),0);
            assert_eq!(legacy.primary_actor_protection(&ids,riders).unwrap(),riders);
        }
        assert!(source.primary_actor_protection(&foreign,8).is_err());
        assert!(legacy.primary_actor_protection(&ids,1025).is_err());
        assert_eq!((ids.available(),ids.crowd_pool().unwrap().available(),graph.budget().usage().bytes),before);
    }
    #[test]
    fn busy_interchange_keeps_alighters_beyond_the_physical_contact_limit() {
        let f: serde_json::Value = serde_json::from_slice(
            include_bytes!("../../../../tests/fixtures/crowd.json")
        ).unwrap();
        let mut graph = WalkGraph::default();
        let _batch = graph.add_batch(serde_json::from_value(
            f["cases"][0]["definition"]["edges"].clone()
        ).unwrap()).unwrap();
        let settings = crowd::population::Settings::default();
        let ids = CityIds::new_with_crowd_pool(graph.budget(), 1024, settings.capacity()).unwrap();
        let mut c = NativeCrowd::new_source(&graph, ids, MAX_CIVILIANS, settings).unwrap();
        let p = graph.edges()[0].path().at(2.);
        let spawn = |c: &mut NativeCrowd| {
            c.waiting_spawn(&graph, &Clear, [p.x, p.y], [0., 1.], Wardrobe::default(),
                1, &mut || 0.4, &mut |_| true).unwrap().unwrap()
        };
        let room = c.shared_people.capacity();
        let n = 2 * MAX_CIVILIANS + 1;
        let users: Vec<_> = (0..n).map(|_| spawn(&mut c)).collect();
        assert_eq!(c.shared_people.len(), n);
        for id in &users {
            assert!(c.contact_person(*id).is_some());
        }
        assert!(c.retire(users[7]));
        let next = spawn(&mut c);
        assert!(c.contact_person(users[7]).is_none());
        assert!(c.contact_person(next).is_some());
        assert_eq!(c.shared_people.len(), n);
        assert_eq!(c.shared_people.capacity(), room);
        assert_eq!(c.waiting_protected(0, true), 1);
        assert_eq!(c.tram_available(), TRAM_PEOPLE);
        assert_eq!(c.fire_driver_available(), FIRE_DRIVER_PEOPLE);
    }
    #[test]
    fn actual_stop_and_driver_credits_do_not_reserve_all_far_logical_mounts(){
        let fixture:serde_json::Value=serde_json::from_slice(include_bytes!("../../../../tests/fixtures/crowd.json")).unwrap();
        let mut graph=WalkGraph::default();let _batch=graph.add_batch(serde_json::from_value(fixture["cases"][0]["definition"]["edges"].clone()).unwrap()).unwrap();
        let ids=CityIds::new(graph.budget(),16).unwrap();let mut c=NativeCrowd::new_with_capacity(&graph,ids.clone(),1,8).unwrap();
        let p=graph.edges()[0].path().at(2.);c.prepare_first(&graph,&Clear,[p.x,p.y],Wardrobe::default(),&mut||0.4).unwrap();
        let ambient=c.admit(&Clear,&mut|_|true).unwrap().unwrap();let before=ids.available();
        assert_eq!(c.spare_ejections(),7);assert_eq!(c.shared_rider_admission(true,true,0),1024);
        assert_eq!(ids.available(),before);assert!(c.core.people().iter().any(|a|a.id()==ambient));assert!(c.pending().is_none());
        assert_eq!(c.shared_admission.reserved_people,2);assert_eq!(c.shared_admission.reservation_shortfall,0);
        assert_eq!(c.shared_rider_admission(true,true,7),1024);assert!(!c.shared_admission.mounted_backpressure);assert_eq!(c.shared_admission.reservation_shortfall,0);
        assert_eq!(ids.available(),before); // Already admitted obligations are not removed.
        let protected=c.waiting_protected(5,true);assert_eq!(protected,1);assert!(c.waiting_available(protected));
        let alighter=c.waiting_spawn(&graph,&Clear,[p.x,p.y],[0.,1.],Wardrobe::default(),protected,&mut||0.4,&mut|_|true).unwrap().unwrap();
        assert_ne!(alighter,ambient);assert!(c.shared_role_live(Role::Stop));assert_eq!(c.shared_rider_admission(true,true,5),1024);
        assert!(c.waiting_available(c.waiting_protected(5,true)),"far logical riders do not consume actual vacant people");
        let driver=c.reserve_bus_driver(&graph,5,true).unwrap();assert_eq!(c.spare_ejections(),5);
        assert_eq!(c.shared_rider_admission(true,true,5),1024);assert_eq!(c.shared_admission.owned_driver,1);
        assert!(c.waiting_available(c.waiting_protected(5,true)));
        c.cancel_bus_driver_reservation(driver);assert_eq!(c.spare_ejections(),6);
        assert!(c.retire(alighter));assert!(!c.shared_role_live(Role::Stop));assert_eq!(c.shared_rider_admission(true,true,0),1024);
        assert!(c.core.people().iter().any(|a|a.id()==ambient));assert_eq!(c.capacity,8);
    }
    #[cfg(feature="rapier-physics")]
    #[test]
    fn existing_pending_ambient_admits_before_same_five_rider_reservations(){
        let fixture:serde_json::Value=serde_json::from_slice(include_bytes!("../../../../tests/fixtures/crowd.json")).unwrap();
        let mut graph=WalkGraph::default();let _batch=graph.add_batch(serde_json::from_value(fixture["cases"][0]["definition"]["edges"].clone()).unwrap()).unwrap();
        let ids=CityIds::new(graph.budget(),32).unwrap();let base_graph=graph.budget().usage().bytes;
        let mut c=NativeCrowd::new_with_capacity(&graph,ids.clone(),1,8).unwrap();
        let p=graph.edges()[0].path().at(2.);
        let stop=c.waiting_spawn(&graph,&Clear,[p.x,p.y],[0.,1.],Wardrobe::default(),6,&mut||0.4,&mut|_|true).unwrap().unwrap();
        let mut draws=0;c.prepare_first(&graph,&Clear,[p.x,p.y],Wardrobe::default(),&mut||{draws+=1;0.4}).unwrap();
        let drawn=draws;let candidate=c.pending().unwrap().clone();let before=ids.available();
        let leases:Vec<_>=(0..5).map(|_|ids.allocate().unwrap()).collect();
        let mut car=Car::from_two_wheel(sop_core::two_wheel::Kind::Bike,p.x,p.y,0.).unwrap();car.seat_cycle(crowd::Look::SOURCE_SELF).unwrap();
        let requests:[Option<rider_reservation::Request>;8]=std::array::from_fn(|i|leases.get(i).map(|lease|rider_reservation::Request{id:lease.id(),rider:car.cycle_rider().unwrap(),region:[[p.x-0.1,p.y-0.1],[p.x+0.1,p.y+0.1]],bag:false}));
        assert_eq!(c.spare_ejections(),0);
        assert!(c.reserve_r2_ejections((7,1),&graph,&Clear,&requests,&mut|_|panic!("pending capacity refuses before support queries")).is_err());
        c.prepare_r2_pending(&Clear,&mut|_|false).unwrap();
        assert_eq!(c.pending().unwrap().appearance,candidate.appearance);assert_eq!(ids.available(),before-5);
        let before_park=graph.budget().usage().bytes;
        c.prepare_r2_pending(&Clear,&mut|p|{assert_eq!(p.appearance,candidate.appearance);true}).unwrap();
        assert_eq!(graph.budget().usage().bytes,before_park+std::mem::size_of::<crowd::ParkedPerson>()+64);
        assert_eq!(draws,drawn);assert!(c.core.pending().is_none()&&c.ambient_pending.is_some());
        assert_eq!(ids.available(),before-5);assert_eq!(c.core.people().len(),1);assert_eq!(c.future_actor_obligations(),1);
        assert_eq!(c.spare_ejections(),6);assert_eq!(c.shared_rider_admission(true,true,5),1024);
        let (token,_)=c.reserve_r2_ejections((7,1),&graph,&Clear,&requests,&mut|_|true).unwrap();
        assert_eq!(c.spare_ejections(),1);assert!(c.core.people().iter().any(|p|p.id()==stop));
        c.prepare_first(&graph,&Clear,[p.x,p.y],Wardrobe::default(),&mut||panic!("restoring a ready constructor cannot draw again")).unwrap();
        assert!(c.ambient_pending.is_none());
        assert_eq!(graph.budget().usage().bytes,before_park);
        let ambient=c.admit(&Clear,&mut|p|{assert_eq!(p.appearance,candidate.appearance);true}).unwrap().unwrap();
        assert_ne!(ambient,stop);assert_eq!(ids.available(),before-6-5);
        c.release_r2_ejections(token).unwrap();assert_eq!(c.spare_ejections(),6);
        assert!(c.retire(ambient));c.prepare_first(&graph,&Clear,[p.x,p.y],Wardrobe::default(),&mut||0.4).unwrap();
        c.prepare_r2_pending(&Clear,&mut|_|true).unwrap();assert!(c.ambient_pending.is_some());
        drop(c);assert_eq!(ids.available(),32-leases.len());assert_eq!(graph.budget().usage().bytes,base_graph);
    }
}
