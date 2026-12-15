//! Borrowed union of actual player/reserved bodies and responder-owned cars.
//! No CityVehicle or actor lease is cloned, and no car is also Source loose.
use super::*;
use native_motion::{Body, Error, Key};
use sop_core::play::Game;
pub struct Bodies<'a, H: HostBodies> {
    pub base: &'a mut H,
    pub police: Option<&'a mut State>,
    pub medical: Option<&'a mut crate::native_medical::State>,
    pub fire: Option<&'a mut crate::native_fire::State>,
    pub refuse: Option<&'a mut dyn crate::native_person_contacts::ExternalPeople>,
}
impl<'a, H: HostBodies> Bodies<'a, H> {
    pub fn new(base: &'a mut H, police: &'a mut State) -> Result<Self, NetworkError> {
        if base.external_count() + police.cars.len() > 1024 {
            return Err(NetworkError::Limit("police aggregate body table"));
        }
        for car in &police.cars {
            if base.body(Key::City(car.vehicle.id())).is_some() {
                return Err(NetworkError::Invalid("duplicate actual police/player body"));
            }
        }
        Ok(Self {
            base,
            police: Some(police),
            medical: None,
            fire: None,
            refuse: None,
        })
    }
    pub fn optional(base: &'a mut H, police: Option<&'a mut State>) -> Result<Self, NetworkError> {
        match police {
            Some(police) => Self::new(base, police),
            None => Ok(Self { base, police: None, medical: None, fire: None, refuse: None }),
        }
    }
    #[allow(dead_code,reason="Whole ambulance Main adapter is assembled in this feature lane")]
    pub fn with_medical(mut self, medical:Option<&'a mut crate::native_medical::State>)->Result<Self,NetworkError>{
        if let Some(m)=medical.as_deref(){
            if self.external_count()+m.rigs().len()>1024{return Err(NetworkError::Limit("medical aggregate body table"));}
            for r in m.rigs(){if self.body(Key::City(r.vehicle.id())).is_some(){return Err(NetworkError::Invalid("duplicate actual medical body"));}}
        }
        self.medical=medical;Ok(self)
    }
    /// Service membership follows Car.mode independently of the crew picture.
    pub fn service_driven(&self, key: Key) -> bool {
        self.index(key).is_some_and(|i| self.cars()[i].driven())
            || self.medical.as_deref().is_some_and(|m| m.rigs().iter().any(|r| Key::City(r.vehicle.id()) == key && r.driven()))
            || self.fire.as_deref().is_some_and(|f| f.rigs().iter().any(|r| Key::City(r.vehicle.id()) == key && r.driven()))
    }
    fn medical_index(&self,key:Key)->Option<usize>{match key{Key::City(id)=>self.medical.as_deref()?.rigs().iter().position(|r|r.vehicle.id()==id),_=>None}}
    pub fn with_fire(mut self,fire:Option<&'a mut crate::native_fire::State>)->Result<Self,NetworkError>{
        if let Some(f)=fire.as_deref(){
            if self.external_count()+f.rigs().len()>1024{return Err(NetworkError::Limit("fire aggregate body table"));}
            for r in f.rigs(){if self.body(Key::City(r.vehicle.id())).is_some(){return Err(NetworkError::Invalid("duplicate actual Fire body"));}}
        }
        self.fire=fire;Ok(self)
    }
    fn fire_index(&self,key:Key)->Option<usize>{match key{Key::City(id)=>self.fire.as_deref()?.rigs().iter().position(|r|r.vehicle.id()==id),_=>None}}
    pub fn with_refuse(mut self, refuse:Option<&'a mut dyn crate::native_person_contacts::ExternalPeople>)->Result<Self,NetworkError>{
        if let Some(people)=refuse.as_deref(){
            let ids=people.namespace().ok_or(NetworkError::Invalid("actual Refuse namespace absent"))?;
            if self.police.as_deref().is_none_or(|police|!police.ids.same_pool(ids)){return Err(NetworkError::Invalid("foreign Refuse/Police namespace"));}
            people.visit(&mut |key| {
                if key.owner!=crate::native_person_contacts::ExternalOwner::Dustman || !ids.contains(key.id) || !ids.is_live(key.id)
                    || self.body(Key::City(key.id)).is_some(){return Err(NetworkError::Invalid("duplicate/foreign actual Dustman"));}
                Ok(())
            })?;
        }
        self.refuse=refuse;Ok(self)
    }
    pub(crate) fn references_source_car(&self,key:Key)->bool{
        self.fire.as_deref().is_some_and(|f|f.references(match key{Key::Foreground=>sop_core::fire::Key::Original,Key::City(id)=>sop_core::fire::Key::City(id)}))
            ||match key{Key::Foreground=>false,Key::City(id)=>self.police.as_deref().is_some_and(|p|p.references_source_car(id))
                ||self.medical.as_deref().is_some_and(|m|m.references_source_car(id))
                ||self.refuse.as_deref().is_some_and(|r|r.references_source_car(id))}
    }
    fn cars(&self) -> &[Chase] {
        self.police.as_deref().map_or(&[], |p| p.cars.as_slice())
    }
    fn cars_mut(&mut self) -> &mut [Chase] {
        match self.police.as_deref_mut() {
            Some(p) => p.cars.as_mut_slice(),
            None => &mut [],
        }
    }
    fn index(&self, key: Key) -> Option<usize> {
        match key {
            Key::City(id) => self.cars().iter().position(|c| c.vehicle.id() == id),
            _ => None,
        }
    }
}
impl<H: HostBodies> HostBodies for Bodies<'_, H> {
    fn mission_stars(&self)->Option<u8>{self.police.as_deref().map(|p|p.wanted.stars())}
    fn mission_wanted(&mut self,stars:u8)->Result<(),Error>{self.police.as_deref_mut().ok_or(Error::Unready)?.wanted.want_at_least(stars).map_err(|_|Error::Invalid)}
    fn player_air(&self)->Option<(sop_core::helicopter::Key,[f64;2])>{self.base.player_air()}
    fn retired_original_storage(&self)->Option<(&Car,&Support)>{self.base.retired_original_storage()}
    fn retired_original_storage_mut(&mut self)->Option<&mut Car>{self.base.retired_original_storage_mut()}
    fn source_storage(&self,key:Key)->Option<(&Car,&Support)>{
        self.base.source_storage(key).or_else(||self.police.as_deref()?.retired_logical.iter().find_map(|r|match r{
            crate::native_player_vehicle::Retired::City(c) if c.key()==key=>Some((&c.vehicle().car,&c.vehicle().support)),_=>None,
        }))
    }
    fn source_storage_car_mut(&mut self,key:Key)->Option<&mut Car>{
        if self.base.source_storage(key).is_some(){return self.base.source_storage_car_mut(key);}
        self.police.as_deref_mut()?.retired_logical.iter_mut().find_map(|r|match r{
            crate::native_player_vehicle::Retired::City(c) if c.key()==key=>Some(&mut c.vehicle_mut().car),_=>None,
        })
    }
    fn visit_source_storage(&self,visit:&mut dyn FnMut(Key,&Car,&Support)->Result<(),NetworkError>)->Result<(),NetworkError>{
        self.base.visit_source_storage(visit)?;
        if let Some(police)=self.police.as_deref(){for r in &police.retired_logical{if let crate::native_player_vehicle::Retired::City(c)=r{visit(c.key(),&c.vehicle().car,&c.vehicle().support)?;}}}
        Ok(())
    }
    fn retired_before_contacts(&self,id:CityActorId)->bool{self.base.retired_before_contacts(id)||self.police.as_ref().is_some_and(|p|p.retired_before_contacts(id))||self.medical.as_ref().is_some_and(|p|p.retired_before_contacts(id))||self.fire.as_ref().is_some_and(|p|p.retired_before_contacts(id))}
    fn game(&self) -> &Game {
        self.base.game()
    }
    fn game_mut(&mut self) -> &mut Game {
        self.base.game_mut()
    }
    fn body_paint(&self,key:Key)->Option<&str>{
        self.base.body_paint(key).or_else(|| {
            let Key::City(id)=key else{return None};
            self.police.as_deref().and_then(|p|p.vehicle(id))
                .or_else(||self.medical.as_deref().and_then(|m|m.vehicle(id)))
                .or_else(||self.fire.as_deref().and_then(|f|f.vehicle(id)))
                .map(|v|v.paint())
        })
    }
    fn controlled_key(&self) -> Key {
        self.base.controlled_key()
    }
    fn player_scripted(&self) -> bool {
        self.police.as_ref().is_some_and(|p| p.arresting) || self.base.player_scripted()
    }
    fn keys(&self) -> [Option<Key>; 2] {
        self.base.keys()
    }
    fn active_keys(&self) -> [Option<Key>; 2] {
        self.base.active_keys()
    }
    fn borrowed_loose_index(&self, key: Key) -> Option<usize> {
        self.base.borrowed_loose_index(key)
    }
    fn external_count(&self) -> usize {
        self.base.external_count() + self.cars().len()+self.medical.as_deref().map_or(0,|m|m.rigs().len())+self.fire.as_deref().map_or(0,|f|f.rigs().len())
    }
    fn external_key(&self, index: usize) -> Option<Key> {
        let n = self.base.external_count();
        if index < n {
            self.base.external_key(index)
        } else if index-n<self.cars().len() {
            self.cars()
                .get(index - n)
                .map(|c| Key::City(c.vehicle.id()))
        } else {
            let i=index-n-self.cars().len();let medical=self.medical.as_deref().map_or(&[][..],|m|m.rigs());
            if i<medical.len(){Some(Key::City(medical[i].vehicle.id()))}
            else{self.fire.as_deref()?.rigs().get(i-medical.len()).map(|r|Key::City(r.vehicle.id()))}
        }
    }
    fn crowd_responder_key(&self, index: usize) -> Option<Key> {
        let n = self.base.external_count();
        if index < n { return self.base.crowd_responder_key(index); }
        let i = index - n;
        if let Some(car) = self.cars().get(i) { return Some(Key::City(car.vehicle.id())); }
        let i = i - self.cars().len();
        let fire = self.fire.as_deref().map_or(&[][..], |f| f.rigs());
        if let Some(rig) = fire.get(i) { return Some(Key::City(rig.vehicle.id())); }
        self.medical.as_deref()?.rigs().get(i-fire.len()).map(|r| Key::City(r.vehicle.id()))
    }
    fn external_active(&self, key: Key) -> bool {
        if self.fire_index(key).is_some(){return true;}
        if self.medical_index(key).is_some(){return true;}
        self.index(key)
            .map_or_else(|| self.base.external_active(key), |i| !self.cars()[i].held || self.cars()[i].vehicle.car.external_motion.is_some())
    }
    fn external_emergency(&self, key: Key) -> bool {
        if let Some(i)=self.fire_index(key){let p=&self.fire.as_deref().unwrap().rigs()[i].policy;return !p.wrecked&&p.phase==sop_core::brigade::Phase::Go;}
        if let Some(i)=self.medical_index(key){let p=&self.medical.as_deref().unwrap().rigs()[i].policy;return !p.wrecked&&p.phase==sop_core::ambulance::Phase::Go;}
        self.index(key).map_or_else(
            || self.base.external_emergency(key),
            |i| {
                let c = &self.cars()[i];
                !c.calm && !c.wrecked && self.police.as_ref().is_some_and(|p| p.wanted.heat() > 0.)
            },
        )
    }
    fn road_peer_owned(&self,key:Key,primary:&CityIds)->bool{
        if let Some(i)=self.fire_index(key){return self.fire.as_deref().unwrap().rigs()[i].vehicle.has_road_peer_owner(primary);}
        if let Some(i)=self.medical_index(key){return self.medical.as_deref().unwrap().rigs()[i].vehicle.has_road_peer_owner(primary);}
        if let Some(i)=self.index(key){return self.cars()[i].vehicle.has_road_peer_owner(primary);}
        self.base.road_peer_owned(key,primary)
    }
    fn body(&self, key: Key) -> Option<Body<'_>> {
        if let Some(i)=self.fire_index(key){let r=&self.fire.as_deref()?.rigs()[i];return Some(Body{car:&r.vehicle.car,support:&r.vehicle.support,held:false,transform:Some(r.transform)});}
        if let Some(i)=self.medical_index(key){let r=&self.medical.as_deref()?.rigs()[i];return Some(Body{car:&r.vehicle.car,support:&r.vehicle.support,held:false,transform:Some(r.transform)});}
        if let Some(i) = self.index(key) {
            let c = &self.cars()[i];
            Some(Body {
                car: &c.vehicle.car,
                support: &c.vehicle.support,
                held: c.held && c.vehicle.car.external_motion.is_none(),
                transform: Some(c.transform),
            })
        } else {
            self.base.body(key)
        }
    }
    fn logical_car(&self, key: Key) -> Option<&Car> {
        self.body(key)
            .map(|b| b.car)
            .or_else(|| {
                self.police.as_deref().and_then(|p| {
                    p.retired_logical.iter().find_map(|r| match r {
                        crate::native_player_vehicle::Retired::City(c) if c.key() == key => {
                            Some(&c.vehicle().car)
                        }
                        _ => None,
                    })
                })
            })
            .or_else(|| self.base.logical_car(key))
    }
    fn car_mut(&mut self, key: Key) -> Option<&mut Car> {
        if let Some(i)=self.fire_index(key){return Some(&mut self.fire.as_deref_mut()?.rigs_mut()[i].vehicle.car);}
        if let Some(i)=self.medical_index(key){return Some(&mut self.medical.as_deref_mut()?.rigs_mut()[i].vehicle.car);}
        if let Some(i) = self.index(key) {
            Some(&mut self.cars_mut()[i].vehicle.car)
        } else {
            self.base.car_mut(key)
        }
    }
    fn pair_mut(&mut self, a: Key, b: Key) -> Option<(&mut Car, &mut Car)> {
        if a == b {
            return None;
        }
        match(self.fire_index(a),self.fire_index(b)){
            (Some(i),Some(j))=>{let cars=self.fire.as_deref_mut()?.rigs_mut();return if i<j{let(l,r)=cars.split_at_mut(j);Some((&mut l[i].vehicle.car,&mut r[0].vehicle.car))}else{let(l,r)=cars.split_at_mut(i);Some((&mut r[0].vehicle.car,&mut l[j].vehicle.car))};}
            (Some(i),None)=>{let mi=self.medical_index(b);let pi=self.index(b);let fire=&mut self.fire.as_deref_mut()?.rigs_mut()[i].vehicle.car;
                let other=if let Some(j)=mi{&mut self.medical.as_deref_mut()?.rigs_mut()[j].vehicle.car}else if let Some(j)=pi{&mut self.police.as_deref_mut()?.cars[j].vehicle.car}else{self.base.car_mut(b)?};return Some((fire,other));}
            (None,Some(j))=>{let mi=self.medical_index(a);let pi=self.index(a);let fire=&mut self.fire.as_deref_mut()?.rigs_mut()[j].vehicle.car;
                let other=if let Some(i)=mi{&mut self.medical.as_deref_mut()?.rigs_mut()[i].vehicle.car}else if let Some(i)=pi{&mut self.police.as_deref_mut()?.cars[i].vehicle.car}else{self.base.car_mut(a)?};return Some((other,fire));}
            (None,None)=>{}
        }
        match (self.medical_index(a),self.medical_index(b)){
            (Some(i),Some(j))=>{let cars=self.medical.as_deref_mut()?.rigs_mut();return if i<j{let(l,r)=cars.split_at_mut(j);Some((&mut l[i].vehicle.car,&mut r[0].vehicle.car))}else{let(l,r)=cars.split_at_mut(i);Some((&mut r[0].vehicle.car,&mut l[j].vehicle.car))};}
            (Some(i),None)=>{let j=self.index(b);let medical=&mut self.medical.as_deref_mut()?.rigs_mut()[i].vehicle.car;
                let other=if let Some(j)=j{&mut self.police.as_deref_mut()?.cars[j].vehicle.car}else{self.base.car_mut(b)?};return Some((medical,other));}
            (None,Some(j))=>{let i=self.index(a);let medical=&mut self.medical.as_deref_mut()?.rigs_mut()[j].vehicle.car;
                let other=if let Some(i)=i{&mut self.police.as_deref_mut()?.cars[i].vehicle.car}else{self.base.car_mut(a)?};return Some((other,medical));}
            (None,None)=>{}
        }
        match (self.index(a), self.index(b)) {
            (Some(i), Some(j)) => {
                if i < j {
                    let (l, r) = self.cars_mut().split_at_mut(j);
                    Some((&mut l[i].vehicle.car, &mut r[0].vehicle.car))
                } else {
                    let (l, r) = self.cars_mut().split_at_mut(i);
                    Some((&mut r[0].vehicle.car, &mut l[j].vehicle.car))
                }
            }
            (Some(i), None) => Some((
                &mut self.police.as_deref_mut()?.cars[i].vehicle.car,
                self.base.car_mut(b)?,
            )),
            (None, Some(j)) => Some((
                self.base.car_mut(a)?,
                &mut self.police.as_deref_mut()?.cars[j].vehicle.car,
            )),
            (None, None) => self.base.pair_mut(a, b),
        }
    }
    fn resume_contact_support(&mut self,key:Key,world:&impl Ground)->Result<(),Error>{
        if let Some(i)=self.fire_index(key){
            let r=&self.fire.as_deref().unwrap().rigs()[i];
            if !sop_core::play::native_car::ready(&r.vehicle.car,world,0.05){return Err(Error::Unready);}
            presentation::car_transform(&r.vehicle.car,&r.vehicle.support,world).map_err(|_|Error::MissingBody)?;return Ok(());
        }
        if let Some(i)=self.medical_index(key){
            let r=&self.medical.as_deref().unwrap().rigs()[i];
            if !sop_core::play::native_car::ready(&r.vehicle.car,world,0.05){return Err(Error::Unready);}
            presentation::car_transform(&r.vehicle.car,&r.vehicle.support,world).map_err(|_|Error::MissingBody)?;return Ok(());
        }
        if let Some(i)=self.index(key){
            let c=&mut self.cars_mut()[i];
            if !sop_core::play::native_car::ready(&c.vehicle.car,world,0.05){return Err(Error::Unready);}
            let pose=presentation::car_transform(&c.vehicle.car,&c.vehicle.support,world).map_err(|_|Error::MissingBody)?;
            c.held=false;c.transform=pose;Ok(())
        }else{self.base.resume_contact_support(key,world)}
    }
    fn refresh_transform(&mut self, key: Key, world: &impl Ground) -> Result<(), Error> {
        if let Some(i)=self.fire_index(key){let r=&mut self.fire.as_deref_mut().unwrap().rigs_mut()[i];r.transform=presentation::car_transform(&r.vehicle.car,&r.vehicle.support,world).map_err(|_|Error::Unready)?;return Ok(());}
        if let Some(i)=self.medical_index(key){let r=&mut self.medical.as_deref_mut().unwrap().rigs_mut()[i];r.transform=presentation::car_transform(&r.vehicle.car,&r.vehicle.support,world).map_err(|_|Error::Unready)?;return Ok(());}
        if let Some(i) = self.index(key) {
            let c = &mut self.cars_mut()[i];
            if !c.held {
                c.transform =
                    presentation::car_transform(&c.vehicle.car, &c.vehicle.support, world)
                        .map_err(|_| Error::Unready)?;
            }
            Ok(())
        } else {
            self.base.refresh_transform(key, world)
        }
    }
    fn record_impact(&mut self, a: Key, b: Key, hit: f64) {
        self.base.record_impact(a, b, hit)
    }
}
