//! Source fire.ts policy. Native retains actual body/lease ownership and applies
//! the returned effects once in its sealed post-contact Source continuation.
//! This module neither moves a body nor invents another collision authority.
use crate::{city_identity::CityActorId, network::NetworkError};
pub const SMOKING: f64 = 50.;
pub const BURNING: f64 = 90.;
pub const DOUSE: f64 = 10.;
pub const BLAST: f64 = 9.;
pub const BLAST_IGNITION_GAP: f64 = 2.;
pub const FLAME_GAP: f64 = 1.5;
const SMOULDER: f64 = 25.;
const WAIT: f64 = 60.;
const LAST: f64 = 8.;
const SPREAD_INTERVAL: f64 = 2.;

/// Native's Source epoch scopes Original; a City key retains EVERY lease bit.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, serde::Serialize)]
pub enum Key {
    Original,
    City(CityActorId),
}
#[derive(Clone, Copy, Debug)]
pub struct Body {
    pub damage: f64,
    pub burnt: bool,
    pub pedal_bike: bool,
    /// Source Car.driven: player, police or fire (including ambulances on call).
    pub driven: bool,
}
impl Body {
    pub fn needs_check(self) -> bool {
        !self.burnt && !self.pedal_bike && self.damage >= SMOKING
    }
}
#[derive(Debug, serde::Serialize)]
pub struct Blaze {
    pub fuse: f64,
    pub time: f64,
    pub emit: f64,
    pub flame: f64,
    pub wet: f64,
    pub steam: f64,
    pub rate: f64,
    pub held: f64,
    pub spread: f64,
    #[serde(skip)]
    burn_issued:bool,
    #[serde(skip)]
    explosion_spin:Option<f64>,
}
impl Default for Blaze {
    fn default() -> Self {
        Self {
            fuse: -1.,
            time: 0.,
            emit: 0.,
            flame: 0.,
            wet: 0.,
            steam: 0.,
            rate: 1.,
            held: 0.,
            spread: SPREAD_INTERVAL,
            burn_issued:false,
            explosion_spin:None,
        }
    }
}
#[derive(Clone, Copy, Debug)]
pub struct Emission {
    pub fire: f64,
    pub thick: f64,
}
#[derive(Clone, Copy, Debug, Default)]
pub struct Step {
    pub retire: bool,
    pub ignite: bool,
    /// Apply actual burn(), clear the actual rider, then this spin delta, then
    /// the once-only blast callbacks and visible Source fireball, in that order.
    pub explode: bool,
    pub spin: f64,
    pub spread: bool,
    pub emission: Option<Emission>,
    pub steam: bool,
}
impl Blaze {
    /// Linear authority for one actual explode transition. Native retains it
    /// across required-support holds and checks its full key/Scene sequence
    /// before touching the one existing controller. It is not Source save data.
    pub fn take_burn(&mut self,epoch:u32,key:Key,stamp:u64)->Result<Burn,NetworkError>{
        if epoch==0||self.burn_issued||self.explosion_spin.is_none(){
            return Err(NetworkError::Invalid("fire burn transition not pending"));
        }
        self.burn_issued=true;
        Ok(Burn{epoch,key,stamp,spin:self.explosion_spin.take().unwrap()})
    }
    pub fn on_fire(&self, burnt: bool) -> bool {
        if burnt {
            self.time < SMOULDER / 2. && self.wet < DOUSE / 2.
        } else {
            self.fuse >= 0.
        }
    }
    pub fn smouldering(&self, burnt: bool) -> bool {
        burnt && !self.on_fire(true)
    }
    fn hold(&mut self, dt: f64, awaited: bool) -> bool {
        if self.held >= WAIT || !awaited {
            return false;
        }
        self.held += dt;
        true
    }
    /// Required geometry, real body/driver birth and effect delivery are Native
    /// cursor boundaries. A retry MUST retain this Step instead of calling
    /// advance again; otherwise fuse/RNG/source timers would be replayed.
    pub fn advance(
        &mut self,
        body: Body,
        dt: f64,
        distance: f64,
        seen: bool,
        awaited: bool,
        random: &mut impl FnMut() -> f64,
    ) -> Result<Step, NetworkError> {
        if !dt.is_finite()
            || !(0. ..=0.05).contains(&dt)
            || !distance.is_finite()
            || distance < 0.
            || !body.damage.is_finite()
        {
            return Err(NetworkError::Invalid("actual fire Source frame"));
        }
        let mut out = Step::default();
        if distance > 700. {
            out.retire = true;
            return Ok(out);
        }
        self.time += dt;
        if body.burnt {
            let dying = self.time > SMOULDER / 2. - 2.
                && self.time < SMOULDER / 2.
                && self.wet < DOUSE / 2.;
            if dying && self.hold(dt, awaited) {
                self.time -= dt;
            }
            if self.time > SMOULDER {
                out.retire = true;
                return Ok(out);
            }
            if seen {
                out.emission = Some(Emission {
                    fire: if self.time < SMOULDER / 2. { 0.5 } else { 0. },
                    thick: 1. - self.time / SMOULDER,
                });
            }
            out.steam = seen && self.steam > 0.;
            self.steam = (self.steam - dt).max(0.);
            return Ok(out);
        }
        if body.damage >= BURNING {
            if self.fuse < 0. {
                let r = unit(random)?;
                self.fuse = if body.driven {
                    4. + r * 2.
                } else {
                    45. + r * 30.
                };
                self.rate = if body.driven { 1. } else { 0.55 };
                self.spread = SPREAD_INTERVAL;
                out.ignite = true;
            }
            if !(self.rate < 1. && self.fuse < LAST && self.hold(dt, awaited)) {
                self.fuse -= dt;
            }
            if self.fuse <= 0. {
                out.explode = true;
                out.spin = (unit(random)? - 0.5) * 3.;
                self.explosion_spin=Some(out.spin);
                self.time = 0.;
                return Ok(out);
            }
            self.spread -= dt;
            if self.spread <= 0. {
                self.spread += SPREAD_INTERVAL;
                out.spread = true;
            }
            if seen {
                out.emission = Some(Emission {
                    fire: 1. - self.wet / DOUSE,
                    thick: 1.,
                });
            }
        } else if seen {
            out.emission = Some(Emission {
                fire: 0.,
                thick: (body.damage - SMOKING) / (BURNING - SMOKING),
            });
        }
        out.steam = seen && self.steam > 0.;
        self.steam = (self.steam - dt).max(0.);
        Ok(out)
    }
    /// Returns only the actual Source damage change. Wreck flame/smoulder
    /// state remains owned by this same Blaze; no replacement car is created.
    pub fn douse(&mut self, body: Body, amount: f64) -> Result<Option<f64>, NetworkError> {
        if !amount.is_finite() || amount < 0. || !body.damage.is_finite() {
            return Err(NetworkError::Invalid("actual fire water amount"));
        }
        self.wet += amount;
        self.steam = self.steam.max(3.);
        if body.burnt {
            if self.wet >= DOUSE / 2. {
                self.time = self.time.max(SMOULDER / 2.);
            }
            if self.wet >= DOUSE {
                self.time = SMOULDER;
            }
        } else if self.fuse >= 0. && self.wet >= DOUSE {
            self.fuse = -1.;
            self.wet = 0.;
            self.rate = 1.;
            self.steam = 6.;
            return Ok(Some(body.damage.min(BURNING - 1.)));
        }
        Ok(None)
    }
}
/// Not Clone: an actual Source callback can consume its transition only once.
#[derive(Debug)]
pub struct Burn{epoch:u32,key:Key,stamp:u64,spin:f64}
#[derive(Clone,Copy,Debug)]
pub(crate) struct BurnIdentity{epoch:u32,key:Key,shape:u16}
impl Burn{
    pub fn epoch(&self)->u32{self.epoch}
    pub fn key(&self)->Key{self.key}
    pub fn stamp(&self)->u64{self.stamp}
    pub fn spin(&self)->f64{self.spin}
    pub fn accepts(&self,car:&crate::driving::Car)->bool{car.burnt!=Some(true)&&shape(car).is_some()}
    pub(crate) fn bind(self,car:&crate::driving::Car)->Result<BurnIdentity,NetworkError>{
        if car.burnt==Some(true){return Err(NetworkError::Invalid("Source body already burned"));}
        Ok(BurnIdentity{epoch:self.epoch,key:self.key,shape:shape(car).ok_or(NetworkError::Invalid("Source burn canonical body"))?})
    }
}
impl BurnIdentity{
    pub(crate) fn rebind(mut self,car:&crate::driving::Car,old:u32,next:u32,key:Key)->Result<Self,NetworkError>{if !self.matches(car,old,key)||old.checked_add(1)!=Some(next){return Err(NetworkError::Invalid("stopped Source burn owner"));}self.epoch=next;Ok(self)}
    pub(crate) fn owner(self,car:&crate::driving::Car)->Option<(u32,Key)>{self.matches(car,self.epoch,self.key).then_some((self.epoch,self.key))}
    pub(crate) fn matches(self,car:&crate::driving::Car,epoch:u32,key:Key)->bool{
        self.epoch==epoch&&self.key==key&&car.burnt==Some(true)&&shape(car)==Some(self.shape)
    }
}
fn shape(car:&crate::driving::Car)->Option<u16>{
    match car.kind(){
        crate::driving::VehicleKind::TwoWheel(crate::two_wheel::Kind::Moto)=>{
            let d=crate::two_wheel::profile(crate::two_wheel::Kind::Moto).dimensions();
            (car.interaction_geometry.length==d.length&&car.interaction_geometry.width==d.width&&car.interaction_geometry.doors.is_empty()).then_some(u16::MAX)
        }
        crate::driving::VehicleKind::TwoWheel(_)=>None,
        crate::driving::VehicleKind::FourWheel(_)=>crate::vehicle::canonical_index(car),
    }
}
fn unit(random: &mut impl FnMut() -> f64) -> Result<f64, NetworkError> {
    let r = random();
    if r.is_finite() && (0. ..1.).contains(&r) {
        Ok(r)
    } else {
        Err(NetworkError::Invalid("fire shared Source random"))
    }
}
