//! One Source-prefix target view, with sealed damage-only publication. No
//! position, velocity, controller or actor lease is copied into another mover.
use crate::{
    native_fire, native_fires,
    native_motion::{HostBodies, Key as CarKey, NativeMotion},
    native_traffic::NativeTraffic,
};
use sop_core::{
    brigade::Target,
    driving::{Car, VehicleKind},
    fire::{self, Key},
    network::{DriveGraph, GraphMemory, NetworkError},
    support::Support,
    traffic::CityVehicle,
    two_wheel::Kind as TwoWheelKind,
};
const BYTES: usize = 2 * 1024 * 1024;
pub(crate) type Retirement<'a> = crate::native_traffic::SourceRetirement<'a>;
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Phase {
    PlayerAir,
    Brigade,
    Cannon,
    Fires,
}
struct Entry {
    body: native_fires::Body,
    level: i32,
    kind: &'static str,
    canonical: Option<u16>,
    baseline: f64,
    reserved: bool,
    source_live: bool,
}
pub(crate) struct Sources {
    stamp: Option<(u32, u64, Phase)>,
    complete: bool,
    near: Vec<Key>,
    entries: Vec<Entry>,
    // JS fire/call references retain the same actual retired Source object.
    // These are not loose actors and never receive a movement phase.
    retired: Vec<CityVehicle>,
    retired_driven: Vec<bool>,
    _memory: GraphMemory,
}
impl Sources {
    pub const fn capacity_bytes(population: usize) -> usize {
        std::mem::size_of::<Self>()
            + (population + 1) * (std::mem::size_of::<Entry>() + std::mem::size_of::<Key>())
            + population * (std::mem::size_of::<CityVehicle>()+std::mem::size_of::<bool>())
    }
    pub fn new(graph: &DriveGraph, population: usize) -> Result<Self, NetworkError> {
        if population == 0 || population > 1024 {
            return Err(NetworkError::Limit("Fire actual Source population"));
        }
        let bytes = Self::capacity_bytes(population);
        if bytes > BYTES {
            return Err(NetworkError::Limit(
                "Fire target and retained-object invoice",
            ));
        }
        let memory = graph.budget().reserve_memory(bytes)?;
        Ok(Self {
            stamp: None,
            complete: false,
            near: Vec::with_capacity(population + 1),
            entries: Vec::with_capacity(population + 1),
            retired: Vec::with_capacity(population),
            retired_driven: Vec::with_capacity(population),
            _memory: memory,
        })
    }
    pub fn begin(&mut self, epoch: u32, stamp: u64, phase: Phase) -> Result<bool, NetworkError> {
        if epoch == 0 || stamp == 0 {
            return Err(NetworkError::Invalid("Fire actual Source prefix"));
        }
        if self.stamp == Some((epoch, stamp, phase)) && self.complete {
            return Ok(false);
        }
        if self
            .entries
            .iter()
            .any(|e| e.body.state.damage != e.baseline)
        {
            return Err(NetworkError::Invalid("Fire unflushed Source damage"));
        }
        self.entries.clear();
        self.complete = false;
        self.stamp = Some((epoch, stamp, phase));
        Ok(true)
    }
    pub fn insert(
        &mut self,
        key: Key,
        car: &Car,
        support: &Support,
        driven: bool,
        reserved: bool,
    ) -> Result<(), NetworkError> {
        if self.stamp.is_none() {
            return Err(NetworkError::Invalid("Fire target without Source prefix"));
        }
        self.push(Self::entry(key, car, support, driven, reserved)?)
    }
    fn insert_reference(&mut self,key:Key,car:&Car,support:&Support,reserved:bool)->Result<(),NetworkError>{
        let mut entry=Self::entry(key,car,support,false,reserved)?;
        entry.source_live=false;self.push(entry)
    }
    pub(crate) fn checked_body(key:Key,car:&Car,support:&Support)->Result<native_fires::Body,NetworkError>{Ok(Self::entry(key,car,support,false,true)?.body)}
    pub(crate) fn preflight_retire_count(&self,count:usize)->Result<(),NetworkError>{if count>self.retired.capacity()-self.retired.len(){return Err(NetworkError::Limit("actual Source retained retirement cohort"));}Ok(())}
    pub(crate) fn preflight_retire_actual(&self,id:sop_core::city_identity::CityActorId)->Result<(),NetworkError>{if self.retired.iter().any(|v|v.id()==id)||self.retired.len()>=self.retired.capacity(){return Err(NetworkError::Limit("actual Source retirement destination"));}Ok(())}
    fn entry(
        key: Key,
        car: &Car,
        support: &Support,
        driven: bool,
        reserved: bool,
    ) -> Result<Entry, NetworkError> {
        let dimensions = car.dimensions();
        let height = support
            .height
            .filter(|h| h.is_finite())
            .ok_or(NetworkError::Invalid("Fire target actual support"))?;
        let level = support
            .level
            .ok_or(NetworkError::Invalid("Fire target actual level"))?;
        let body = native_fires::Body {
            key,
            point: [car.x, car.y],
            ground: height,
            heading: car.h,
            length: dimensions.length,
            width: dimensions.width,
            height: dimensions.height,
            state: fire::Body {
                damage: car.damage,
                burnt: car.burnt == Some(true),
                pedal_bike: matches!(car.kind(), VehicleKind::TwoWheel(TwoWheelKind::Bike)),
                driven,
            },
        };
        if !body
            .point
            .into_iter()
            .chain([
                body.ground,
                body.heading,
                body.length,
                body.width,
                body.height,
                car.damage,
            ])
            .all(f64::is_finite)
        {
            return Err(NetworkError::Invalid("Fire target finite Source fields"));
        }
        Ok(Entry {
            body,
            level,
            kind: car.logical_key(),
            canonical: sop_core::vehicle::canonical_profile_stamp(car),
            baseline: car.damage,
            reserved,
            source_live: true,
        })
    }
    fn push(&mut self, entry: Entry) -> Result<(), NetworkError> {
        if let Some(old) = self
            .entries
            .iter_mut()
            .find(|e| e.body.key == entry.body.key)
        {
            if old.kind != entry.kind
                || old.canonical != entry.canonical
                || old.body.point != entry.body.point
                || old.body.ground != entry.body.ground
                || old.body.heading != entry.body.heading
                || old.baseline != entry.baseline
                || old.body.state.burnt != entry.body.state.burnt
            {
                return Err(NetworkError::Invalid("Fire duplicate Source target owner"));
            }
            old.reserved |= entry.reserved;
            old.source_live |= entry.source_live;
            return Ok(());
        }
        if self.entries.len() == self.entries.capacity() {
            return Err(NetworkError::Limit("Fire complete Source target union"));
        }
        self.entries.push(entry);
        Ok(())
    }
    #[allow(
        clippy::too_many_arguments,
        reason = "Actual linear Source body owners remain separately borrowed"
    )]
    pub fn collect(
        &mut self,
        epoch: u32,
        stamp: u64,
        phase: Phase,
        host: &impl HostBodies,
        traffic: &NativeTraffic,
        motion: &NativeMotion,
        driven: impl Fn(CarKey) -> bool,
        reserved: impl Fn(CarKey) -> bool,
    ) -> Result<(), NetworkError> {
        if !self.begin(epoch, stamp, phase)? {
            return Ok(());
        }
        for key in host
            .keys()
            .into_iter()
            .flatten()
            .chain((0..host.external_count()).filter_map(|i| host.external_key(i)))
        {
            let b = host
                .body(key)
                .ok_or(NetworkError::Invalid("Fire actual hosted Source body"))?;
            self.insert(
                source_key(key),
                b.car,
                b.support,
                driven(key),
                reserved(key),
            )?;
        }
        for a in traffic.agents() {
            let v = a.vehicle();
            let key = CarKey::City(v.id());
            self.insert(source_key(key), &v.car, &v.support, false, reserved(key))?;
        }
        host.visit_source_storage(&mut |key,car,support|self.insert_reference(source_key(key),car,support,reserved(key)))?;
        for loose in motion.loose() {
            let v = loose.vehicle();
            let key = CarKey::City(v.id());
            self.insert(
                source_key(key),
                &v.car,
                &v.support,
                driven(key),
                reserved(key),
            )?;
        }
        for i in 0..self.retired.len() {
            let v = &self.retired[i];
            let key = CarKey::City(v.id());
            let mut entry = Self::entry(source_key(key), &v.car, &v.support, self.retired_driven[i], reserved(key))?;
            entry.source_live=false;
            self.push(entry)?;
        }
        self.complete = true;
        Ok(())
    }
    pub fn retire_unreferenced(&mut self, key: Key, referenced: bool)->bool {
        if !referenced && let Key::City(id) = key
            && let Some(i)=self.retired.iter().position(|v|v.id()==id){
                self.retired.remove(i);
                self.retired_driven.remove(i);
            return true;
        }
        false
    }
    pub fn prune_retired(&mut self,fires:&mut native_fires::State,referenced:impl FnMut(Key)->bool)->Result<(),NetworkError>{self.prune_source_retired(Some(fires),referenced)}
    pub fn prune_source_retired(&mut self,mut fires:Option<&mut native_fires::State>,mut referenced:impl FnMut(Key)->bool)->Result<(),NetworkError>{
        for i in (0..self.retired.len()).rev(){
            let key=Key::City(self.retired[i].id());
            if !fires.as_ref().is_some_and(|f|f.contains(key))&&!referenced(key){
                if let Some(fires)=fires.as_deref_mut(){fires.forget_retired(key)?;}
                self.retired.remove(i);
                self.retired_driven.remove(i);
            }
        }
        Ok(())
    }
    pub fn retired(&self) -> &[CityVehicle] {
        &self.retired
    }
    pub fn retired_mut(&mut self) -> &mut [CityVehicle] {
        &mut self.retired
    }
    pub fn driven(&self,key:Key)->bool{self.entries.iter().find(|e|e.body.key==key).is_some_and(|e|e.body.state.driven)}
    /// Actual owner's synchronous retirement, before a City refill may reuse
    /// its slot. Only strong Source references keep this SAME leased object.
    pub fn retire_actual(&mut self,vehicle:CityVehicle,fires:&mut native_fires::State,referenced:bool,driven:bool)->Result<(),NetworkError>{
        let key=Key::City(vehicle.id());
        if fires.contains(key)||referenced{
            native_fire::Targets::retain_retired(self,vehicle,true,driven)
        }else{
            fires.forget_retired(key)?;
            drop(vehicle);
            Ok(())
        }
    }
    /// Same inert leased object, including a real mission reference with Fire
    /// disabled. Capacity was paid before this actual Source removal.
    pub fn retire_source(&mut self,vehicle:CityVehicle,mut fires:Option<&mut native_fires::State>,referenced:bool,driven:bool)->Result<(),NetworkError>{
        let key=Key::City(vehicle.id());
        if referenced||fires.as_ref().is_some_and(|f|f.contains(key)){
            native_fire::Targets::retain_retired(self,vehicle,true,driven)
        }else{
            if let Some(fires)=fires.as_deref_mut(){fires.forget_retired(key)?;}
            drop(vehicle);Ok(())
        }
    }
    pub fn pending_damage(&self) -> impl Iterator<Item = (Key, f64)> + '_ {
        self.entries
            .iter()
            .filter(|e| e.baseline != e.body.state.damage)
            .map(|e| (e.body.key, e.body.state.damage))
    }
    pub fn flush_one(
        &mut self,
        epoch: u32,
        stamp: u64,
        phase: Phase,
        key: Key,
        car: &mut Car,
    ) -> Result<(), NetworkError> {
        if self.stamp != Some((epoch, stamp, phase)) {
            return Err(NetworkError::Invalid("Fire stale Source damage flush"));
        }
        let entry = self
            .entries
            .iter_mut()
            .find(|e| e.body.key == key)
            .ok_or(NetworkError::Invalid("Fire damage target full ID"))?;
        Self::apply(entry, car)
    }
    fn apply(entry: &mut Entry, car: &mut Car) -> Result<(), NetworkError> {
        Self::validate(entry, car)?;
        car.damage = entry.body.state.damage;
        entry.baseline = car.damage;
        Ok(())
    }
    fn validate(entry: &Entry, car: &Car) -> Result<(), NetworkError> {
        let d = car.dimensions();
        let b = entry.body;
        if car.logical_key() != entry.kind
            || sop_core::vehicle::canonical_profile_stamp(car) != entry.canonical
            || [d.length, d.width, d.height] != [b.length, b.width, b.height]
            || car.damage != entry.baseline
            || (car.burnt == Some(true)) != b.state.burnt
            || [car.x, car.y] != b.point
            || car.h != b.heading
        {
            return Err(NetworkError::Invalid(
                "Fire changed Source damage baseline/profile",
            ));
        }
        Ok(())
    }
    pub fn flush(
        &mut self,
        epoch: u32,
        stamp: u64,
        phase: Phase,
        host: &mut impl HostBodies,
        traffic: &mut NativeTraffic,
        motion: &mut NativeMotion,
    ) -> Result<(), NetworkError> {
        if self.stamp != Some((epoch, stamp, phase)) {
            return Err(NetworkError::Invalid("Fire stale Source damage flush"));
        }
        // Validate ALL actual baselines before writing the first callback
        // result; the complete Source prefix remains linear while held.
        for entry in self
            .entries
            .iter()
            .filter(|e| e.baseline != e.body.state.damage)
        {
            let key = car_key(entry.body.key);
            let car = host
                .body(key)
                .map(|b| b.car)
                .or_else(||host.source_storage(key).map(|b|b.0))
                .or_else(|| match key {
                    CarKey::City(id) => traffic
                        .vehicle(id)
                        .or_else(|| motion.vehicle(id))
                        .or_else(|| self.retired.iter().find(|v| v.id() == id))
                        .map(|v| &v.car),
                    _ => None,
                })
                .ok_or(NetworkError::Invalid("Fire Source flush body disappeared"))?;
            Self::validate(entry, car)?;
        }
        for i in 0..self.entries.len() {
            if self.entries[i].baseline == self.entries[i].body.state.damage {
                continue;
            }
            let key = car_key(self.entries[i].body.key);
            if host.body(key).is_some()||host.source_storage(key).is_some() {
                Self::apply(
                    &mut self.entries[i],
                    if host.body(key).is_some(){host.car_mut(key)}else{host.source_storage_car_mut(key)}
                        .ok_or(NetworkError::Invalid("Fire hosted damage body"))?,
                )?;
            } else if let CarKey::City(id) = key {
                let v = if traffic.vehicle(id).is_some() {
                    traffic.vehicle_mut(id)
                } else if motion.vehicle(id).is_some() {
                    motion.vehicle_mut(id)
                } else {
                    self.retired.iter_mut().find(|v| v.id() == id)
                }
                .ok_or(NetworkError::Invalid("Fire actual damage body"))?;
                Self::apply(&mut self.entries[i], &mut v.car)?;
            } else {
                return Err(NetworkError::Invalid("Fire Original Source storage absent"));
            }
        }
        Ok(())
    }
    pub fn near(
        &mut self,
        traffic: &NativeTraffic,
        point: [f64; 2],
        radius: f64,
    ) -> Result<(), NetworkError> {
        self.near.clear();
        traffic.frozen_cars_near(point, radius, &mut |k| {
            let key = match k {
                crate::native_traffic::BodyKey::Foreground => Key::Original,
                crate::native_traffic::BodyKey::City(id) => Key::City(id),
            };
            if self.entries.iter().any(|e| e.body.key == key) {
                if self.near.len() == self.near.capacity() {
                    return Err(NetworkError::Limit("Fire actual frozen candidate union"));
                }
                self.near.push(key);
            }
            Ok(())
        })
    }
    pub fn near_key(&self, i: usize) -> Option<Key> {
        self.near.get(i).copied()
    }
    pub fn car<'a>(
        &'a self,
        key: Key,
        host: &'a impl HostBodies,
        traffic: &'a NativeTraffic,
        motion: &'a NativeMotion,
    ) -> Option<&'a Car> {
        let k = car_key(key);
        host.body(k).map(|b| b.car).or_else(||host.source_storage(k).map(|b|b.0)).or_else(|| {
            if let CarKey::City(id) = k {
                traffic
                    .vehicle(id)
                    .or_else(|| motion.vehicle(id))
                    .or_else(|| self.retired.iter().find(|v| v.id() == id))
                    .map(|v| &v.car)
            } else {
                None
            }
        })
    }
    pub fn source_live_at(&self,i:usize)->bool{self.entries.get(i).is_some_and(|e|e.source_live)}
    pub fn body_at(&self, i: usize) -> Option<native_fires::Body> {
        self.entries.get(i).map(|e| e.body)
    }
    pub fn body(&self, key: Key) -> Option<native_fires::Body> {
        self.entries
            .iter()
            .find(|e| e.body.key == key)
            .map(|e| e.body)
    }
    pub fn bodies(&self) -> impl Iterator<Item = native_fires::Body> + '_ {
        self.entries.iter().filter(|e|e.source_live).map(|e| e.body)
    }
    pub fn level(&self, key: Key) -> Option<i32> {
        self.entries
            .iter()
            .find(|e| e.body.key == key)
            .map(|e| e.level)
    }
    /// Refresh only after a synchronous Source callback on this same actual
    /// object. The initial collection/flush still validates every baseline.
    pub fn refresh(&mut self, key: Key, car: &Car) -> Result<(), NetworkError> {
        let e = self
            .entries
            .iter_mut()
            .find(|e| e.body.key == key)
            .ok_or(NetworkError::Invalid("Fire callback target full ID"))?;
        if car.logical_key() != e.kind
            || sop_core::vehicle::canonical_profile_stamp(car) != e.canonical
            || [car.x, car.y] != e.body.point
            || car.h != e.body.heading
        {
            return Err(NetworkError::Invalid(
                "Fire callback changed actual body profile/pose",
            ));
        }
        e.body.state.damage = car.damage;
        e.body.state.burnt = car.burnt == Some(true);
        e.baseline = car.damage;
        Ok(())
    }
    pub fn mutate<R>(
        &mut self,
        key: Key,
        host: &mut impl HostBodies,
        traffic: &mut NativeTraffic,
        motion: &mut NativeMotion,
        callback: impl FnOnce(&mut Car) -> Result<R, NetworkError>,
    ) -> Result<R, NetworkError> {
        let k = car_key(key);
        let car = if host.body(k).is_some() {
            host.car_mut(k)
        }else if host.source_storage(k).is_some(){
            host.source_storage_car_mut(k)
        } else if let CarKey::City(id) = k {
            if traffic.vehicle(id).is_some() {
                traffic.vehicle_mut(id)
            } else if motion.vehicle(id).is_some() {
                motion.vehicle_mut(id)
            } else {
                self.retired.iter_mut().find(|v| v.id() == id)
            }
            .map(|v| &mut v.car)
        } else {
            None
        }
        .ok_or(NetworkError::Invalid(
            "Fire callback actual Source owner absent",
        ))?;
        let result = callback(car)?;
        // Split fields: a retained car and its DTO never represent two movers.
        let e = self
            .entries
            .iter_mut()
            .find(|e| e.body.key == key)
            .ok_or(NetworkError::Invalid("Fire callback target absent"))?;
        if car.logical_key() != e.kind
            || sop_core::vehicle::canonical_profile_stamp(car) != e.canonical
            || [car.x, car.y] != e.body.point
            || car.h != e.body.heading
        {
            return Err(NetworkError::Invalid("Fire callback changed profile/pose"));
        }
        e.body.state.damage = car.damage;
        e.body.state.burnt = car.burnt == Some(true);
        e.baseline = car.damage;
        Ok(result)
    }
    pub fn actual_bytes(&self) -> usize {
        std::mem::size_of::<Self>()
            + self.near.capacity() * std::mem::size_of::<Key>()
            + self.entries.capacity() * std::mem::size_of::<Entry>()
            + self.retired.capacity() * std::mem::size_of::<CityVehicle>()
            + self.retired_driven.capacity()*std::mem::size_of::<bool>()
    }
    pub fn is_reserved(&self, key: Key) -> bool {
        self.entries.iter().any(|e| e.body.key == key && e.reserved)
    }
}
pub(crate) fn source_key(key: CarKey) -> Key {
    match key {
        CarKey::Foreground => Key::Original,
        CarKey::City(id) => Key::City(id),
    }
}
pub(crate) fn car_key(key: Key) -> CarKey {
    match key {
        Key::Original => CarKey::Foreground,
        Key::City(id) => CarKey::City(id),
    }
}
impl native_fire::Targets for Sources {
    fn target(&self, key: Key) -> Result<Option<(Target, fire::Body)>, NetworkError> {
        Ok(self.entries.iter().find(|e| e.body.key == key).map(|e| {
            let b = e.body;
            (
                Target {
                    key,
                    point: b.point,
                    ground: b.ground,
                    level: e.level,
                    length: b.length,
                    height: b.height,
                    on_fire: false,
                    smouldering: false,
                },
                b.state,
            )
        }))
    }
    fn reserved(&self, key: Key) -> bool {
        self.is_reserved(key)
    }
    fn douse(
        &mut self,
        fires: &mut native_fires::State,
        key: Key,
        amount: f64,
    ) -> Result<(), NetworkError> {
        let e =
            self.entries
                .iter_mut()
                .find(|e| e.body.key == key)
                .ok_or(NetworkError::Invalid(
                    "Fire hose target actual Source owner",
                ))?;
        if let Some(damage) = fires.douse(key, e.body.state, amount)? {
            if !damage.is_finite() {
                return Err(NetworkError::Invalid("Fire nonfinite Source douse damage"));
            }
            e.body.state.damage = damage;
        }
        Ok(())
    }
    fn retain_retired(
        &mut self,
        vehicle: CityVehicle,
        referenced: bool,
        driven: bool,
    ) -> Result<(), NetworkError> {
        if referenced {
            if self.retired.len() == self.retired.capacity()
                || self.retired.iter().any(|v| v.id() == vehicle.id())
            {
                return Err(NetworkError::Limit(
                    "Fire real retained Source object union",
                ));
            }
            self.retired.push(vehicle);
            self.retired_driven.push(driven);
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use sop_core::{city_identity::CityIds, vehicle::{self,FourWheelClass}};
    #[test]
    fn actual_retirement_keeps_one_lease_only_for_real_source_references() {
        let graph=DriveGraph::default();let ids=CityIds::new(graph.budget(),1).unwrap();
        let mut sources=Sources::new(&graph,1).unwrap();let mut fires=native_fires::State::new(&graph,1).unwrap();
        let mut previous=None;
        for generation in 1..=8 {
            let car=Car::from_profile(vehicle::profile(FourWheelClass::Van,None).unwrap(),1.,2.,0.).unwrap();
            let vehicle=CityVehicle::from_restored_four_wheel(graph.budget(),&ids,car,Support::default(),"#123456").unwrap();
            let id=vehicle.id();assert_eq!(id.generation(),generation);if let Some(old)=previous {assert_ne!(id,old);}
            fires.blame(Key::City(id)).unwrap();
            sources.retire_actual(vehicle,&mut fires,generation%2==0,false).unwrap();
            if generation%2==0 {
                assert!(ids.is_live(id));assert_eq!(sources.retired().len(),1);assert_eq!(sources.retired()[0].id(),id);
                sources.prune_retired(&mut fires,|_|true).unwrap();assert!(ids.is_live(id));
                sources.prune_retired(&mut fires,|_|false).unwrap();
            }
            assert!(!ids.is_live(id));assert!(sources.retired().is_empty());previous=Some(id);
        }
        assert!(sources.actual_bytes()<=Sources::capacity_bytes(1));
    }
    #[test]
    fn complete_primary_reference_store_and_candidate_are_prepaid() {
        let graph=DriveGraph::default();let quoted=Sources::capacity_bytes(1024);
        assert!(quoted<=BYTES);
        let current=Sources::new(&graph,1024).unwrap();
        let candidate=Sources::new(&graph,1024).unwrap();
        assert!(current.actual_bytes()<=quoted&&candidate.actual_bytes()<=quoted);
        eprintln!("Source retained-reference Entry={}B align={} live_offset={} full={}B current+candidate={}B",std::mem::size_of::<Entry>(),std::mem::align_of::<Entry>(),std::mem::offset_of!(Entry,source_live),quoted,2*quoted);
    }
    #[test]
    fn retained_source_data_is_lookup_only_until_genuine_live_membership() {
        let graph=DriveGraph::default();let ids=CityIds::new(graph.budget(),1).unwrap();
        let mut sources=Sources::new(&graph,1).unwrap();sources.begin(1,1,Phase::Fires).unwrap();
        let support=Support{height:Some(0.),level:Some(0),..Default::default()};
        let car=Car::new(1.,2.,0.);
        sources.insert_reference(Key::Original,&car,&support,true).unwrap();
        assert!(sources.body(Key::Original).is_some());assert_eq!(sources.bodies().count(),0);
        assert!(!sources.source_live_at(0));assert!(sources.body_at(0).is_some());
        let car=Car::from_profile(vehicle::profile(FourWheelClass::Van,None).unwrap(),5.,2.,0.).unwrap();
        let v=CityVehicle::from_restored_four_wheel(graph.budget(),&ids,car,support,"#123456").unwrap();
        sources.insert(Key::City(v.id()),&v.car,&v.support,false,false).unwrap();
        assert_eq!(sources.bodies().count(),1);assert!(sources.source_live_at(1));
        assert!(sources.body(Key::Original).is_some());
        assert!(sources.actual_bytes()<=Sources::capacity_bytes(1));
    }

}
