//! Actual Source evict/spawnAt in the same Crowd and eight-person budget.
use super::*;
use sop_core::{city_identity::ActorLease, interaction::Door};
#[path = "driver_picture.rs"]
mod picture;
pub(super) use picture::Picture;
pub(crate) struct Driver {
    visual: Option<Box<picture::Visual>>,
    service: Option<Box<ServicePrep>>,
    lease: Option<ActorLease>,
    parked: Option<crowd::ParkedPerson>,
    exit: Option<DriverExit>,
}
struct ServicePrep {
    cursor: Option<crowd::SpawnAtCursor>,
    region: Option<[[f64;2];2]>,
    #[cfg(not(target_arch="wasm32"))]
    cancel: bool,
    _credit: sop_core::network::GraphMemory,
}
impl Driver {
    pub(crate) fn service_region(&self) -> Option<[[f64;2];2]> {
        self.service.as_ref().and_then(|s|s.region)
    }
    #[cfg(not(target_arch="wasm32"))]
    pub(crate) fn service_cancelling(&self) -> bool {
        self.service.as_ref().is_some_and(|s|s.cancel)
    }
    #[cfg(not(target_arch="wasm32"))]
    pub(crate) fn request_cancel(&mut self) {
        if let Some(s) = &mut self.service {s.cancel=true;}
    }
    #[cfg(not(target_arch="wasm32"))]
    pub(crate) fn wait_for_exit(&mut self, [x,y]:[f64;2]) {
        if let Some(s) = &mut self.service {s.region=Some([[x-8.,y-8.],[x+8.,y+8.]]);}
    }
    pub(crate) fn discard_door_picture(&mut self){ self.visual = None; }
pub(crate) fn pending(&self)->Option<&Person>{self.parked.as_ref().map(|p|p.person())}}
#[derive(Clone, Copy)]
pub(crate) struct DriverExit {
    pub point: [f64; 2],
    pub side: [f64; 2],
    pub forward: [f64; 2],
    pub shared: bool,
    pub pulled: bool,
}
pub(crate) enum DriverPlacement { Ready(DriverExit), Support([f64;2]) }
impl DriverExit {
    #[cfg(test)]
    pub fn source(
        car: &Car,
        door: Door,
        pulled: bool,
        world: &impl Ground,
    ) -> Result<Self, NetworkError> {
        match Self::source_ready(car,door,pulled,world,&Default::default(),&Default::default())? {
            DriverPlacement::Ready(exit)=>Ok(exit),
            DriverPlacement::Support(_)=>Err(NetworkError::Invalid("driver actual exit support preparing")),
        }
    }
    pub fn source_ready(car:&Car,door:impl Into<Option<Door>>,pulled:bool,world:&impl Ground,walker:&sop_core::player::Walker,support:&sop_core::support::Support)->Result<DriverPlacement,NetworkError>{
        let door = door.into();
        let mut side = [-car.h.sin(), car.h.cos()];
        let forward = [car.h.cos(), car.h.sin()];
        let own = car
            .interaction_geometry
            .doors
            .iter()
            .find(|d| d.n == 1)
            .copied();
        let (mut off, mut back) = (1.6, 0.);
        if door.is_some() && let Some(own) = own {
            off = car.dimensions().width / 2. + if pulled { 1.25 } else { 0.6 };
            back = (own.front + own.back) / 2. - if pulled { 1.3 } else { 0.25 };
        }
        let mut point = [
            car.x + forward[0] * back + side[0] * off,
            car.y + forward[1] * back + side[1] * off,
        ];
        if !world.ready(point[0], point[1]) {
            return Ok(DriverPlacement::Support(point));
        }
        let view = support.view(world);
        for [dx,dy] in [[0.3,0.],[-0.3,0.],[0.,0.3],[0.,-0.3]] {
            let at=[point[0]+dx,point[1]+dy];
            if !world.ready(at[0],at[1]) { return Ok(DriverPlacement::Support(at)); }
        }
        if view.walker_stencil(point[0],point[1]) ||
            walker.fence_blocked_at(world,view.level==sop_core::support::ROOFTOP,point[0],point[1],Some(view.height))? {
            side = [-side[0], -side[1]];
            if door.is_some() {
                back -= 1.1;
            }
            point = [
                car.x + forward[0] * back + side[0] * off,
                car.y + forward[1] * back + side[1] * off,
            ];
        }
        if !world.ready(point[0], point[1]) {
            return Ok(DriverPlacement::Support(point));
        }
        let original_side = if side[0] * (-car.h.sin()) + side[1] * car.h.cos() > 0. {
            1.
        } else {
            -1.
        };
        Ok(DriverPlacement::Ready(Self {
            point,
            side,
            forward,
            shared: door.is_some_and(|d| d.side == original_side),
            pulled,
        }))
    }
}
impl NativeCrowd {
    pub(crate) fn reserve_ordinary_driver(&mut self,graph:&WalkGraph,mounted:usize,stop_waiting:bool,buses:bool)->Result<Driver,NetworkError>{
        if self.spare_ejections()<=self.ordinary_driver_protected(mounted,stop_waiting,buses){return Err(NetworkError::Limit("actual ordinary driver shared person capacity"));}
        #[cfg(not(target_arch="wasm32"))]
        let visual = picture::Visual::reserve(graph)?;
        #[allow(unused_mut)]
        let mut driver = self.reserve_road_driver(graph,mounted,stop_waiting,None)?;
        #[cfg(not(target_arch="wasm32"))]
        { driver.visual = Some(visual); }
        Ok(driver)
    }
    /// Exact chosen Source spawnAt, resumed before the eviction callback can
    /// publish a person/knock/crime. No speculative side/fallback preloading.
    #[allow(clippy::too_many_arguments,reason="Actual linear driver, chosen cursor, support and picture providers")]
    pub(crate) fn prepare_ordinary_driver(&mut self,d:&mut Driver,cursor:&mut Option<crowd::SpawnAtCursor>,region:&mut Option<[[f64;2];2]>,exit:DriverExit,graph:&WalkGraph,world:&impl Ground,wardrobe:Wardrobe,random:&mut dyn FnMut()->f64,ready:&mut dyn FnMut(&Person)->bool)->Result<bool,NetworkError>{
        if !self.driver_reserved||self.tram_driver_reserved||d.lease.is_none(){return Err(NetworkError::Invalid("ordinary driver reservation owner"));}
        if d.parked.is_some(){self.core.restore_parked(&mut d.parked)?;}
        if self.core.pending().is_none(){
            let env=NativeEnvironment{ground:world,traffic:None,velocities:None,foreground:None};
            if cursor.is_none(){*cursor=Some(self.core.begin_spawn_at_cursor(graph,exit.point,None)?);}
            match self.core.advance_spawn_at_cursor(cursor.as_mut().unwrap(),&env,wardrobe,random,&mut|b|world.ready_region(b))?{
                crowd::SpawnProgress::Support(b)=>{*region=Some(b);return Ok(false);}
                crowd::SpawnProgress::Ready=>{*cursor=None;*region=None;d.exit=Some(exit);}
            }
        }
        let p=self.core.pending().ok_or(NetworkError::Invalid("actual ordinary driver constructor absent"))?;
        let supported=support(world,p)?.is_some();let ok=supported&&ready(p);
        *region=(!supported).then_some([[p.x-8.,p.y-8.],[p.x+8.,p.y+8.]]);
        d.parked=self.core.park_pending()?;Ok(ok)
    }
    pub(crate) fn reserve_tram_driver(&mut self,graph:&WalkGraph)->Result<Driver,NetworkError>{
        if self.driver_reserved||self.pending().is_some()||self.tram_available()==0{return Err(NetworkError::Limit("actual tram driver circulation capacity"));}
        self.core.preflight_spawn_at(graph,&self.ids)?;let lease=self.ids.allocate()?;self.driver_reserved=true;self.tram_driver_reserved=true;
        Ok(Driver{visual:None,service:None,lease:Some(lease),parked:None,exit:None})
    }
    #[allow(clippy::too_many_arguments,reason="Actual linear Source tram driver constructor and support cursor")]
    pub(crate) fn prepare_tram_driver(&mut self,d:&mut Driver,cursor:&mut Option<crowd::SpawnAtCursor>,region:&mut Option<[[f64;2];2]>,exit:DriverExit,graph:&WalkGraph,world:&impl Ground,wardrobe:Wardrobe,random:&mut dyn FnMut()->f64,ready:&mut dyn FnMut(&Person)->bool)->Result<bool,NetworkError>{
        if !self.driver_reserved||!self.tram_driver_reserved||d.lease.is_none(){return Err(NetworkError::Invalid("tram driver reservation owner"));}
        if d.parked.is_some(){self.core.restore_parked(&mut d.parked)?;}
        if self.core.pending().is_none(){
            let env=NativeEnvironment{ground:world,traffic:None,velocities:None,foreground:None};
            if cursor.is_none(){*cursor=Some(self.core.begin_spawn_at_cursor(graph,exit.point,Some(sop_core::driving::cycle::RiderLook{look:crowd::Look{hex:[0x9fb7cf,0x1f2a3d,0xe3b99a,0x3a2b20],sleeves:false},seed:None}))?);}
            match self.core.advance_spawn_at_cursor(cursor.as_mut().unwrap(),&env,wardrobe,random,&mut|b|world.ready_region(b))?{
                crowd::SpawnProgress::Support(b)=>{*region=Some(b);return Ok(false);}
                crowd::SpawnProgress::Ready=>{*cursor=None;*region=None;d.exit=Some(exit);}
            }
        }
        let p=self.core.pending().ok_or(NetworkError::Invalid("actual tram driver constructor absent"))?;
        let supported=support(world,p)?.is_some();let ok=supported&&ready(p);
        if !supported{*region=Some([[p.x-8.,p.y-8.],[p.x+8.,p.y+8.]]);}
        d.parked=self.core.park_pending()?;Ok(ok)
    }
    pub(crate) fn reserve_bus_driver(&mut self, graph: &WalkGraph,mounted:usize,stop_waiting:bool) -> Result<Driver, NetworkError> {
        let credit=graph.budget().reserve_memory(std::mem::size_of::<ServicePrep>())?;
        let prep=ServicePrep {
            cursor:None,region:None,
            #[cfg(not(target_arch="wasm32"))]
            cancel:false,
            _credit:credit,
        };
        self.reserve_road_driver(graph,mounted,stop_waiting,Some(Box::new(prep)))
    }
    fn reserve_road_driver(&mut self, graph:&WalkGraph, mounted:usize, stop_waiting:bool, service:Option<Box<ServicePrep>>) -> Result<Driver,NetworkError> {
        if self.driver_reserved || self.pending().is_some() || self.spare_ejections() <= self.bus_driver_protected(mounted,stop_waiting) {
            return Err(NetworkError::Limit(
                "actual bus driver shared person capacity",
            ));
        }
        self.core.preflight_spawn_at(graph, &self.ids)?;
        let lease = self.ids.allocate()?;
        self.driver_reserved = true;
        Ok(Driver {
            service,
            visual: None,
            lease: Some(lease),
            parked: None,
            exit: None,
        })
    }
    #[allow(
        clippy::too_many_arguments,
        reason = "Actual shared constructor providers and the existing driver reservation"
    )]
    pub(crate) fn prepare_bus_driver(
        &mut self,
        d: &mut Driver,
        exit: DriverExit,
        graph: &WalkGraph,
        world: &impl Ground,
        wardrobe: Wardrobe,
        random: &mut dyn FnMut() -> f64,
        ready: &mut dyn FnMut(&Person) -> bool,
    ) -> Result<bool, NetworkError> {
        // Same spawnAt transaction as ordinary traffic. Preserve every
        // consumed draw when the selected walking support is still loading.
        let mut prep=d.service.take().ok_or(NetworkError::Invalid("service driver preparation"))?;
        let result=self.prepare_ordinary_driver(d,&mut prep.cursor,&mut prep.region,exit,graph,world,wardrobe,random,ready);
        d.service=Some(prep);
        result
    }
    pub(crate) fn publish_bus_driver(
        &mut self,
        d: &mut Driver,
        world: &impl Ground,
        random: &mut dyn FnMut() -> f64,
    ) -> Result<(CityActorId, bool), NetworkError> {
        let role=if self.tram_driver_reserved{super::shared_admission::Role::TramDriver}else{super::shared_admission::Role::BusDriver};
        self.publish_driver(d,world,random,Some(role))
    }
    pub(crate) fn publish_ordinary_driver(&mut self,d:&mut Driver,world:&impl Ground,random:&mut dyn FnMut()->f64)->Result<(CityActorId,bool),NetworkError>{
        self.publish_driver(d,world,random,None)
    }
    fn publish_driver(&mut self,d:&mut Driver,world:&impl Ground,random:&mut dyn FnMut()->f64,role:Option<super::shared_admission::Role>)->Result<(CityActorId,bool),NetworkError>{
        let exit = d
            .exit
            .ok_or(NetworkError::Invalid("actual driver phase not prepared"))?;
        self.core.restore_parked(&mut d.parked)?;
        let support = support(
            world,
            self.core
                .pending()
                .ok_or(NetworkError::Invalid("actual driver pending absent"))?,
        )?
        .ok_or(NetworkError::Invalid("actual driver support changed"))?;
        let id = self
            .core
            .admit_reserved(&self.ids, &mut d.lease, &mut |_| true)?
            .ok_or(NetworkError::Invalid("actual driver publish absent"))?;
        if exit.pulled {
            self.core.knock(
                id,
                [
                    exit.side[0] * 2.2 - exit.forward[0] * 1.6,
                    exit.side[1] * 2.2 - exit.forward[1] * 1.6,
                ],
                0,
                random,
            )?;
            self.core.run_after_getup(
                id,
                [
                    exit.side[0] * 4. - exit.forward[0] * 3.,
                    exit.side[1] * 4. - exit.forward[1] * 3.,
                ],
            )?;
        } else {
            self.core
                .alighter(id, [exit.side[0] * 5., exit.side[1] * 5.], 2.)?;
        }
        let i = self
            .core
            .people()
            .iter()
            .position(|p| p.id() == id)
            .unwrap();
        *self.core.people_mut()[i].support_mut() = support;
        self.held[i] = false;
        // Contacts run before the deferred pose refresh in this same phase.
        self.indices[id.slot() as usize] = i as u32;
        self.publish_driver_picture(d, id, i);
        if let Some(role)=role{self.note_shared_person(id,role)?;}else{for row in &mut self.shared_people{if row.is_some_and(|(old,_)|old==id){*row=None;}}}self.tram_driver_reserved=false;
        self.driver_reserved = false;
        self.prepared = false;
        Ok((id, exit.shared))
    }
    pub(crate) fn cancel_bus_driver_reservation(&mut self, driver: Driver) {
        drop(driver);
        self.driver_reserved = false;self.tram_driver_reserved=false;
    }
    pub(crate) fn publish_tram_driver(&mut self,d:&mut Driver,speed:f64,world:&impl Ground,random:&mut dyn FnMut()->f64)->Result<CityActorId,NetworkError>{
        let exit=d.exit.ok_or(NetworkError::Invalid("actual tram driver exit"))?;
        let (id,_)=self.publish_bus_driver(d,world,random)?;
        if speed>2.{self.core.knock(id,[exit.forward[0]*speed*0.6+exit.side[0]*2.,exit.forward[1]*speed*0.6+exit.side[1]*2.],0,random)?;self.core.run_after_getup(id,[exit.side[0]*5.,exit.side[1]*5.])?;}
        else{self.core.alighter(id,[exit.side[0]*5.,exit.side[1]*5.],3.)?;}Ok(id)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn ordinary_driver_reuses_source_person_once_across_picture_hold_without_a_role_bank() {
        let f:serde_json::Value=serde_json::from_slice(include_bytes!("../../../../tests/fixtures/crowd.json")).unwrap();
        let mut graph=WalkGraph::default();
        let _batch=graph.add_batch(serde_json::from_value(f["cases"][0]["definition"]["edges"].clone()).unwrap()).unwrap();
        let ids=CityIds::new(graph.budget(),16).unwrap();
        let mut c=NativeCrowd::new_with_capacity(&graph,ids.clone(),1,8).unwrap();
        c.core.set_source_room(1).unwrap();
        c.sync_graph(&graph,1).unwrap();
        let at=graph.edges()[0].path().at(2.);
        c.prepare_first(&graph,&Clear,[at.x,at.y],Wardrobe::default(),&mut||0.4).unwrap();
        let original=c.admit(&Clear,&mut |_|true).unwrap().unwrap();
        c.note_shared_person(original,super::super::shared_admission::Role::Stop).unwrap();
        let before=ids.available();let revision=c.core.people()[0].pose_revision();
        let car=Car::from_profile(sop_core::vehicle::profile(sop_core::vehicle::FourWheelClass::Hatch,None).unwrap(),at.x,at.y,at.ang).unwrap();
        let exit=DriverExit::source(&car,car.interaction_geometry.doors[0],false,&Clear).unwrap();
        let bytes = c.retained_bytes();
        let mut d=c.reserve_ordinary_driver(&graph,1024,false,false).unwrap();
        let seat = glam::DMat4::from_translation(glam::dvec3(3., 1., 5.));
        d.remember_seat(1, seat);
        let door = car.interaction_geometry.doors[0];
        d.prepare_door(&car, door, exit);
        let (mut cursor,mut region)=(None,None);let mut draws=0;
        assert!(!c.prepare_ordinary_driver(&mut d,&mut cursor,&mut region,exit,&graph,&Clear,Wardrobe::default(),&mut||{draws+=1;0.4},&mut |_|false).unwrap());
        assert!(draws>0);assert_eq!(c.core.people()[0].pose_revision(),revision);
        assert!(c.prepare_ordinary_driver(&mut d,&mut cursor,&mut region,exit,&graph,&Clear,Wardrobe::default(),&mut||panic!("held driver rerolled"),&mut |_|true).unwrap());
        let (id,_)=c.publish_ordinary_driver(&mut d,&Clear,&mut||panic!("nonpulled driver consumes no knock draw")).unwrap();
        assert_eq!(id,original);assert_eq!(c.core.people().len(),1);
        assert_ne!(c.core.people()[0].pose_revision(),revision);
        assert!(c.shared_people.iter().all(|row|row.is_none()));
        assert_eq!(c.core.people()[0].person().time,2.);
        assert!(c.publish_ordinary_driver(&mut d,&Clear,&mut||0.4).is_err());
        drop(d);assert_eq!(ids.available(),before,"unused reserved ID returns on same-person publication");
        assert!(c.driver_picture(id,revision).is_none());
        let next = c.core.people()[0].pose_revision();
        let (choice, start) = c.driver_picture(id,next).unwrap();
        assert_eq!(choice, 2);
        let start = start.unwrap();
        assert_eq!(start.seat, seat);
        assert_eq!(start.door, car.interaction_vehicle().beside(door,0.06));
        assert_eq!(start.duration, 0.62);
        c.held_generations[id.slot() as usize] = id.generation();
        c.advance_driver_pictures(0.1);
        assert_eq!(c.driver_picture(id,next).unwrap().1.unwrap().elapsed,0.);
        c.held_generations[id.slot() as usize] = id.generation() + 1;
        for _ in 0..37 { c.advance_driver_pictures(1./60.); }
        assert!(c.driver_picture(id,next).unwrap().1.is_some());
        c.advance_driver_pictures(1./60.);
        assert!(matches!(c.driver_picture(id,next), Some((2,None))));
        assert!(c.retire(id));
        assert!(c.driver_picture(id,next).is_none());
        assert_eq!(c.retained_bytes(),bytes);
    }
    #[test]
    fn driver_side_uses_live_walker_fence_clearance_before_the_door_path() {
        struct Fence;
        impl Ground for Fence {
            fn height(&self,_:f64,_:f64)->f64{0.}
            fn solid(&self,_:f64,_:f64)->bool{false}
            fn crowd_fence(&self,_:f64,y:f64,r:f64,up:f64,_:&dyn Fn(i32,i32)->bool)->Result<bool,NetworkError>{
                assert_eq!(r,0.15);
                Ok(y>1. && up<1.)
            }
        }
        let car=Car::from_profile(sop_core::vehicle::profile(sop_core::vehicle::FourWheelClass::Hatch,None).unwrap(),0.,0.,0.).unwrap();
        let door=car.interaction_geometry.doors[0];
        let DriverPlacement::Ready(direct)=DriverExit::source_ready(&car,None,false,&Fence,&sop_core::player::Walker{x:0.,y:0.,z:0.,..Default::default()},&Default::default()).unwrap() else {panic!("missing direct support")};
        assert_eq!(direct.point,[0.,-1.6]);
        assert!(!direct.shared && !direct.pulled);
        let probe=|y,z|{
            let walker=sop_core::player::Walker{x:0.,y,z,..Default::default()};
            let DriverPlacement::Ready(exit)=DriverExit::source_ready(&car,door,true,&Fence,&walker,&Default::default()).unwrap() else {panic!("missing support")};
            exit.point
        };
        let open=probe(0.,1.1);
        assert!(open[1]>1.);
        assert_eq!(probe(0.,0.),[open[0]-1.1,-open[1]]);
        assert_eq!(probe(1.5,0.),open);
    }
    struct Clear;
    impl Ground for Clear {
        fn ready_region(&self, bounds: [[f64; 2]; 2]) -> bool {
            bounds.into_iter().flatten().all(f64::is_finite)
        }
        fn height(&self, _: f64, _: f64) -> f64 {
            0.
        }
        fn solid(&self, _: f64, _: f64) -> bool {
            false
        }
        fn road_at(&self, _: f64, _: f64) -> Option<bool> {
            Some(false)
        }
    }
    #[test]
    fn actual_driver_constructor_waits_once_then_publishes_reserved_identity() {
        let f: serde_json::Value =
            serde_json::from_slice(include_bytes!("../../../../tests/fixtures/crowd.json"))
                .unwrap();
        let mut graph = WalkGraph::default();
        let _batch = graph
            .add_batch(
                serde_json::from_value(f["cases"][0]["definition"]["edges"].clone()).unwrap(),
            )
            .unwrap();
        let ids = CityIds::new(graph.budget(), 16).unwrap();
        let mut c = NativeCrowd::new_with_capacity(&graph, ids.clone(), 0, 8).unwrap();
        c.sync_graph(&graph, 1).unwrap();
        let at = graph.edges()[0].path().at(2.);
        let mut car = Car::from_profile(
            sop_core::vehicle::profile(sop_core::vehicle::FourWheelClass::Bus, None).unwrap(),
            at.x,
            at.y,
            at.ang,
        )
        .unwrap();
        let door = car.interaction_geometry.doors[1];
        let exit = DriverExit::source(&car, door, false, &Clear).unwrap();
        let mut d = c.reserve_bus_driver(&graph,0,false).unwrap();
        let id = d.lease.as_ref().unwrap().id();
        assert_eq!(c.future_actor_obligations(), 1);
        let mut draws = 0;
        let mut r = || {
            draws += 1;
            0.4
        };
        assert!(
            !c.prepare_bus_driver(
                &mut d,
                exit,
                &graph,
                &Clear,
                Wardrobe::default(),
                &mut r,
                &mut |_| false
            )
            .unwrap()
        );
        let before = draws;
        assert!(c.core.people().is_empty());
        let mut retry_draws = 0;
        assert!(
            c.prepare_bus_driver(
                &mut d,
                exit,
                &graph,
                &Clear,
                Wardrobe::default(),
                &mut || {
                    retry_draws += 1;
                    0.4
                },
                &mut |_| true
            )
            .unwrap()
        );
        assert_eq!(retry_draws, 0);
        assert!(before > 0);
        let (published, shared) = c
            .publish_bus_driver(&mut d, &Clear, &mut || {
                panic!("Source non-pulled flee consumes no knock draw")
            })
            .unwrap();
        assert_eq!(published, id);
        assert!(!shared);
        let (contact, held) = c.contact_person(id).expect("published driver is immediately contact-owned");
        assert_eq!([contact.x, contact.y], exit.point);
        assert!(!held);
        assert!(c.contact_revision(id).is_some());
        assert_eq!(c.future_actor_obligations(), 0);
        let p = c
            .core
            .people()
            .iter()
            .find(|p| p.id() == id)
            .unwrap()
            .person();
        assert_eq!([p.x, p.y], exit.point);
        assert_eq!(p.state, crowd::State::Flee);
        assert_eq!(p.time, 2.);
        assert_eq!([p.vx, p.vy], [exit.side[0] * 5., exit.side[1] * 5.]);
        assert!(ids.is_live(id));
        assert!(c.publish_bus_driver(&mut d, &Clear, &mut || 0.4).is_err());
        assert!(c.retire(id));
        assert!(!ids.is_live(id));
        car.passenger_doors(true);
        assert!(car.door.is_some());
    }
}
