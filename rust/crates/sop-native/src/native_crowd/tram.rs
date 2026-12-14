//! Actual passengers.ts spawnAt and flee intents over the SAME Crowd and IDs.
use super::*;
use sop_core::city_identity::ActorLease;
pub(super) struct Spawn {
    lease: Option<ActorLease>,
    parked: Option<crowd::ParkedPerson>,
    point: [f64; 2],
    angle: f64,
    seconds: Option<f64>,
    cursor: Option<crowd::SpawnAtCursor>,
    region: Option<[[f64;2];2]>,
}

impl NativeCrowd {
    pub(crate) fn tram_pending(&self) -> Option<&Person> {
        self.tram_spawn
            .as_ref()
            .and_then(|s| s.parked.as_ref())
            .map(|p| p.person())
    }
    pub(crate) fn tram_candidates(
        &self,
    ) -> impl Iterator<Item = (CityActorId, [f64; 2], crowd::State, bool)> + '_ {
        self.core.people().iter().enumerate().map(|(i, a)| {
            let p = a.person();
            (
                a.id(),
                [p.x, p.y],
                p.state,
                !self.held[i] && !p.kept && self.mission.as_ref().and_then(|r| r.active) != Some(a.id()),
            )
        })
    }
    pub(crate) fn tram_flee(
        &mut self,
        id: CityActorId,
        velocity: [f64; 2],
        seconds: f64,
    ) -> Result<(), NetworkError> {
        self.core.alighter(id, velocity, seconds)?;
        self.prepared = false;
        Ok(())
    }
    pub(crate) fn tram_release(&mut self, id: CityActorId) -> Result<(), NetworkError> {
        self.core.source_passenger_release(id)?;
        self.prepared = false;
        Ok(())
    }
    pub(crate) fn tram_scare(
        &mut self,
        point: [f64; 2],
        random: &mut dyn FnMut() -> f64,
    ) -> Result<(), NetworkError> {
        // people.ts visits the entire logical population in insertion order.
        self.core.source_scare(point, 10., random)?;
        self.prepared = false;
        Ok(())
    }
    pub(crate) fn tram_cancel_spawn(&mut self) {
        self.tram_spawn = None;self.cancel_tram_wave();
    }
    pub(crate) fn tram_support_region(&self)->Option<[[f64;2];2]>{self.tram_spawn.as_ref().and_then(|s|s.region)}
    #[allow(
        clippy::too_many_arguments,
        reason = "Actual shared spawnAt providers and a retained Source constructor"
    )]
    pub(crate) fn tram_alighter(
        &mut self,
        graph: &WalkGraph,
        world: &impl Ground,
        point: [f64; 2],
        angle: f64,
        wardrobe: Wardrobe,
        protected: usize,
        random: &mut dyn FnMut() -> f64,
        ready: &mut dyn FnMut(&Person) -> bool,
    ) -> Result<Option<CityActorId>, NetworkError> {
        if self.core.pending().is_some() {
            return Ok(None);
        }
        if self.tram_spawn.is_none() {
            if self.pending().is_some()
                || self.tram_reserved==0
                || !world.ready(point[0], point[1])
            {
                return Ok(None);
            }
            let credit=self.tram_wave.as_mut().ok_or(NetworkError::Invalid("actual tram wave lease credit"))?;
            self.core.preflight_spawn_at_with_capacity(graph, &self.ids,credit)?;
            self.tram_spawn = Some(Spawn {
                lease: Some(self.ids.allocate_reserved(credit)?),
                parked: None,
                point,
                angle,
                seconds: None,cursor:None,region:None,
            });
        }
        let s = self.tram_spawn.as_mut().unwrap();
        if s.point != point || s.angle != angle {
            return Err(NetworkError::Invalid("tram alighter constructor identity"));
        }
        if s.parked.is_some() {
            self.core.restore_parked(&mut s.parked)?;
        }
        let env = NativeEnvironment {
            ground: world,
            traffic: None,
            velocities: None,
            foreground: None,
        };
        let _=protected;
        if self.core.pending().is_none(){
            if s.cursor.is_none(){s.cursor=Some(self.core.begin_spawn_at_cursor(graph,point,None)?);}
            match self.core.advance_spawn_at_cursor(s.cursor.as_mut().unwrap(),&env,wardrobe,random,&mut|bounds|world.ready_region(bounds))?{
                crowd::SpawnProgress::Support(bounds)=>{s.region=Some(bounds);return Ok(None);}
                crowd::SpawnProgress::Ready=>{s.cursor=None;s.region=None;}
            }
        }
        if s.seconds.is_none() {
            s.seconds = Some(2. + random());
        }
        let Some(support) = support(world, self.core.pending().unwrap())? else {
            let p=self.core.pending().unwrap();s.region=Some([[p.x-8.,p.y-8.],[p.x+8.,p.y+8.]]);
            s.parked = self.core.park_pending()?;
            return Ok(None);
        };
        let Some(id) = self.core.admit_reserved(&self.ids, &mut s.lease, ready)? else {
            s.parked = self.core.park_pending()?;
            return Ok(None);
        };
        let seconds = s.seconds.unwrap();
        self.core
            .alighter(id, [angle.sin() * 1.5, -angle.cos() * 1.5], seconds)?;
        let i = self
            .core
            .people()
            .iter()
            .position(|a| a.id() == id)
            .unwrap();
        *self.core.people_mut()[i].support_mut() = support;
        self.held[i] = false;
        self.indices[id.slot() as usize] = i as u32;
        self.note_shared_person(id, super::shared_admission::Role::TramAlighter)?;
        self.tram_spawn = None;
        self.tram_reserved=self.tram_reserved.checked_sub(1).ok_or(NetworkError::Invalid("tram wave credit"))?;
        self.prepared = false;
        Ok(Some(id))
    }
}

#[cfg(test)]
mod driving_tests {
    use super::*;
    use std::cell::Cell;
    struct Flat { region: Cell<bool> }
    impl Ground for Flat {
        fn height(&self,_:f64,_:f64)->f64{0.}
        fn solid(&self,_:f64,_:f64)->bool{false}
        fn road_at(&self,_:f64,_:f64)->Option<bool>{Some(false)}
        fn ready_region(&self,_:[[f64;2];2])->bool{self.region.get()}
    }
    #[test]
    fn source_successive_stops_keep_published_walkers_and_reuse_only_callback_credit() {
        let mut graph = WalkGraph::default();
        let _batch = graph.add_batch(serde_json::from_value(serde_json::json!([
            {"id":"foot","u":"a","v":"b","hw":"footway","width":4,"pts":[[0,-2],[100,-2]]}
        ])).unwrap()).unwrap();
        let settings = crowd::population::Settings::default();
        let ids = CityIds::new_with_crowd_pool(graph.budget(),1024,settings.capacity()).unwrap();
        let pool = ids.crowd_pool().unwrap();
        let mut c = NativeCrowd::new_source(&graph,ids.clone(),16,settings).unwrap();
        let world = Flat { region: Cell::new(true) };
        let point = [10., -2.];
        let mut live = vec![];
        let mut driver = c.reserve_tram_driver(&graph).unwrap();
        let exit = super::super::bus_driver::DriverExit {
            point, side:[0.,1.], forward:[1.,0.], shared:false, pulled:false,
        };
        assert!(c.prepare_tram_driver(&mut driver, &mut None, &mut None, exit, &graph,
            &world, Wardrobe::default(), &mut ||0.4, &mut |_|true).unwrap());
        live.push(c.publish_tram_driver(&mut driver,0.,&world,&mut ||0.4).unwrap());
        for wave in [4,7,3,7,7,7,7,7] {
            assert!(c.reserve_tram_wave(wave));
            assert!(!c.reserve_tram_wave(1));
            let left = pool.available();
            for _ in 0..wave {
                let id = c.tram_alighter(&graph,&world,point,0.,Wardrobe::default(),7,
                    &mut ||0.4,&mut |_|true).unwrap().unwrap();
                live.push(id);
                assert_eq!(pool.available(),left);
                assert!(c.contact_person(id).is_some());
            }
            assert_eq!(c.tram_reserved,0);
            assert_eq!(c.core.people().iter().map(|p|p.id()).collect::<Vec<_>>(),live);
            assert_eq!(left,settings.capacity()-live.len());
            assert_eq!(ids.available(),1024);
        }
        assert!(live.len()>MAX_CIVILIANS);
        let env = NativeEnvironment { ground:&world,traffic:None,velocities:None,foreground:None };
        let spot = c.core.nearest(&env,point[0],point[1]).unwrap().unwrap();
        c.core.prepare_at(&graph,&env,spot,Wardrobe::default(),&mut ||0.4).unwrap();
        let last = c.core.admit(&pool,&mut |_|true).unwrap().unwrap();
        let mut draws = 0;
        c.tram_scare(point,&mut || {draws+=1;0.4}).unwrap();
        assert_eq!(draws,3);
        let p = c.core.people().last().unwrap();
        assert_eq!(p.id(),last);
        assert_eq!(p.person().state,crowd::State::Flee);
        assert!(c.reserve_tram_wave(7));
        c.tram_cancel_spawn();
        assert_eq!(pool.available(),settings.capacity()-live.len()-1);
        drop(c);
        assert_eq!(pool.available(),settings.capacity());
    }

    #[test]
    fn driver_and_seven_alighters_keep_ordinary_eight_and_once_only_choices() {
        let fixture:serde_json::Value=serde_json::from_slice(include_bytes!("../../../../tests/fixtures/crowd.json")).unwrap();
        let mut graph=WalkGraph::default();let _batch=graph.add_batch(serde_json::from_value(fixture["cases"][0]["definition"]["edges"].clone()).unwrap()).unwrap();
        let ids=CityIds::new(graph.budget(),64).unwrap();let baseline=graph.budget().usage().bytes;
        let world=Flat{region:Cell::new(true)};let mut c=NativeCrowd::new_with_capacity(&graph,ids.clone(),8,16).unwrap();
        let p=graph.edges()[0].path().at(2.);let point=[p.x,p.y];
        for _ in 0..8{assert!(c.prepare_first(&graph,&world,point,Wardrobe::default(),&mut||0.4).unwrap());assert!(c.admit(&world,&mut|_|true).unwrap().is_some());}
        let primary=c.core.people().iter().map(|p|p.id()).collect::<Vec<_>>();assert_eq!(c.spare_ejections(),0);
        let mut driver=c.reserve_tram_driver(&graph).unwrap();let mut cursor=None;let mut region=None;
        let exit=super::super::bus_driver::DriverExit{point,side:[0.,1.],forward:[1.,0.],shared:false,pulled:false};
        let mut draws=0;assert!(c.prepare_tram_driver(&mut driver,&mut cursor,&mut region,exit,&graph,&world,Wardrobe::default(),&mut||{draws+=1;0.4},&mut|_|true).unwrap());
        let driver_id=c.publish_tram_driver(&mut driver,0.,&world,&mut||{draws+=1;0.4}).unwrap();
        assert_eq!(c.tram_available(),7);assert_eq!(c.spare_ejections(),0);assert!(c.reserve_tram_wave(7));
        let mut extra=vec![driver_id];
        for n in 0..7{
            world.region.set(false);let available=ids.available();
            assert!(c.tram_alighter(&graph,&world,point,0.,Wardrobe::default(),7,&mut||{draws+=1;0.4},&mut|_|true).unwrap().is_none());
            let before=draws;let held_credit=ids.available();assert_eq!(available,held_credit,"the real count-only credit becomes the same lease");
            for _ in 0..3{assert!(c.tram_alighter(&graph,&world,point,0.,Wardrobe::default(),7,&mut||{draws+=1;0.4},&mut|_|true).unwrap().is_none());}
            assert_eq!(draws,before);assert_eq!(ids.available(),held_credit);
            world.region.set(true);
            assert!(c.tram_alighter(&graph,&world,point,0.,Wardrobe::default(),7,&mut||{draws+=1;0.4},&mut|_|false).unwrap().is_none());
            let prepared=draws;
            let id=c.tram_alighter(&graph,&world,point,0.,Wardrobe::default(),7,&mut||panic!("prepared actual birth cannot draw again"),&mut|_|true).unwrap().unwrap();
            assert_eq!(draws,prepared);extra.push(id);assert_eq!(c.tram_reserved,6-n);assert_eq!(c.spare_ejections(),0);
        }
        assert_eq!(c.core.people().len(),16);assert_eq!(c.tram_extra_live(),8);assert_eq!(c.tram_available(),0);
        for id in &primary{assert!(c.core.people().iter().any(|p|p.id()==*id));}
        assert!(!c.reserve_tram_wave(1));assert_eq!(c.core.people().len(),16);
        for id in extra.iter().copied().skip(1){assert!(c.retire(id));}
        assert_eq!(c.tram_available(),7);assert_eq!(c.spare_ejections(),0,"retiring extras never raises ordinary admission");
        assert!(c.reserve_tram_wave(7));c.tram_cancel_spawn();assert_eq!(c.tram_available(),7);
        assert!(c.retire(primary[0]));assert_eq!(c.ordinary_available(),1);assert_eq!(c.spare_ejections(),0,"the original ambient refill keeps its credit");
        eprintln!("same8 ordinary + actualF driver +7 alighters: live16, draws{draws}, Graph{}B, Native{}B",graph.budget().usage().bytes-baseline,c.retained_bytes());
        drop(c);assert_eq!(ids.available(),64);assert_eq!(graph.budget().usage().bytes,baseline);
    }
}
