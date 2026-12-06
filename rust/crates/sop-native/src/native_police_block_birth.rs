//! Full-mode roadblock constructors retain their real car/crew leases until
//! every actual canonical body clears the same sealed Scene and swept peers.
use super::*;
struct CarBirth { vehicle:CityVehicle, crew:Crew }
pub(in super::super) struct BlockBirth {
    epoch:u32,stamp:u64,block:roadblock::Block,
    cars:[Option<CarBirth>;4],
    _memory:sop_core::network::GraphMemory,
}
impl BlockBirth {
    #[cfg(any(target_arch="wasm32",feature="rapier-physics"))]
    pub(in super::super) fn vehicles(&self)->impl Iterator<Item=&CityVehicle>{self.cars.iter().flatten().map(|c|&c.vehicle)}
}
impl State {
    pub(in super::super) fn stage_source_block<E:Environment,H:HostBodies>(&mut self,frame:&Frame<'_,E,H>,pictures:&impl Pictures,spot:Spot,layout:&Layout,random:&mut impl FnMut()->f64)->Result<bool,NetworkError>{
        let count=layout.len();
        if self.source_storage.as_ref().is_none_or(|s|s.staged_block.is_some()){return Err(NetworkError::Invalid("one actual Source staged block"));}
        self.reserve_source_room(count)?;
        if self.ids.available()<frame.protected_ids+2*count{return Ok(false);}
        pictures.preflight(&self.assets,count)?;
        let memory=frame.navigation.drive.budget().reserve_memory(std::mem::size_of::<BlockBirth>())?;
        let mut credits=sop_core::traffic::RoadblockConstructors::reserve(&frame.navigation.drive,count)?;
        let mut ids=self.ids.reserve_capacity(2*count)?;
        let serial=self.block_serial.checked_add(1).ok_or(NetworkError::Limit("Source roadblock serial"))?;
        let key=roadblock::Key{epoch:frame.epoch,serial};
        let block=roadblock::Block::new(key,spot)?;
        let mut pending=Box::new(BlockBirth{epoch:frame.epoch,stamp:frame.stamp,block,cars:std::array::from_fn(|_|None),_memory:memory});
        for(slot,q)in pending.cars.iter_mut().zip(layout.cars()){
            let constructor=credits.construct(&frame.navigation.drive,*q,random)?;
            let mut support=Support::default();support.track(frame.environment.world(),q.point[0],q.point[1]);
            let mut vehicle=constructor.adopt_reserved(&frame.navigation.drive,&self.ids,support,&mut ids)?;
            if sample(random)?<[0.15,0.2,0.35,0.5,0.7,0.85][usize::from(self.wanted.stars())]{vehicle.car.armour_police().map_err(|_|NetworkError::Invalid("Source staged block authentic ram"))?;}
            // Preserve Source's alternating car/crew full-ID allocation order.
            let crew=Crew{car:vehicle.id(),lease:self.ids.allocate_reserved(&mut ids)?};
            *slot=Some(CarBirth{vehicle,crew});
        }
        self.block_serial=serial;
        self.source_storage.as_mut().unwrap().staged_block=Some(pending);
        Ok(true)
    }
    pub(in super::super) fn finish_source_block<E:Environment,H:HostBodies>(&mut self,frame:&mut Frame<'_,E,H>,traffic:&NativeTraffic,motion:&native_motion::NativeMotion,random:&mut impl FnMut()->f64)->Result<bool,NetworkError>{
        let mut pending=self.source_storage.as_mut().unwrap().staged_block.take().ok_or(NetworkError::Invalid("same actual staged block absent"))?;
        if pending.epoch!=frame.epoch||pending.stamp!=frame.stamp{return Err(NetworkError::Invalid("same actual staged block Source phase"));}
        let staged:[Option<&CityVehicle>;4]=std::array::from_fn(|i|pending.cars[i].as_ref().map(|c|&c.vehicle));
        for vehicle in staged.iter().flatten(){
            match frame.environment.source_birth(&vehicle.car,&vehicle.support,Some(vehicle.id()),(frame.epoch,frame.stamp),BirthPeers{traffic,motion,bodies:&*frame.bodies,police:&self.cars,staged:&staged})?{
                BirthReady::Missing(point)=>{
                    self.response_demand=Some(point);self.response_wait=Some("roadblock_actual_sealed_birth_geometry");
                    self.hold=Some(NetworkError::Invalid("roadblock actual sealed birth geometry pending"));
                    self.source_storage.as_mut().unwrap().staged_block=Some(pending);return Ok(false);
                },
                BirthReady::Blocked=>{
                    // This exact point cannot clear while its peers are frozen.
                    // Nothing was published: ordinary Source timer retries later.
                    drop(pending);self.hold=None;self.response_demand=None;return Ok(true);
                },
                BirthReady::Ready=>{},
            }
        }
        for car in &mut pending.cars{
            if let Some(car)=car.take(){self.publish_block_car(frame,traffic,&mut pending.block,car.vehicle,Some(car.crew),None)?;}
        }
        self.block=Some(pending.block);
        self.block_t=roadblock::tier(self.wanted.stars())?.rest+sample(random)?*8.;
        self.hold=None;self.response_demand=None;Ok(true)
    }
}
