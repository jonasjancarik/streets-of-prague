//! Linear mission target identity; movement, fire and leases stay with their
//! existing owners. No parked-car snapshot is retained here.
use crate::native_motion::{Key, NativeMotion};
use sop_core::{driving::Car, support::Support, taxi_mission::Error};
/// An authenticated real-effects borrow for one synchronous mission callback.
pub trait FireJobs {
    fn prepare_source_union(&mut self,_ids:&sop_core::city_identity::CityIds)->Result<(),Error>{Ok(())}
    fn retained_body(&self,key:Key)->Option<(&Car,&Support)>{match key{Key::City(id)=>self.retired_cars().iter().find(|v|v.id()==id).map(|v|(&v.car,&v.support)),_=>None}}
    fn ignite_retired(&mut self,_epoch:u64,_proof:&Ignition)->Result<bool,Error>{Ok(false)}
    fn retired_cars(&self)->&[sop_core::traffic::CityVehicle]{&[]}
    fn ready(&self, epoch: u64) -> Result<(), Error>;
    fn contains(&self, key: Key) -> bool;
    fn spawn_ready(&self, epoch: u64) -> Result<(), Error>;
    fn preflight_remove(
        &self,
        epoch: u64,
        key: Key,
        motion: &NativeMotion,
        traffic: &crate::native_traffic::NativeTraffic,
    ) -> Result<(), Error>;
    fn preflight(&self, epoch: u64, key: Key, car: &Car, support: &Support) -> Result<(), Error>;
    fn check(&mut self, epoch: u64, key: Key, car: &Car, support: &Support) -> Result<(), Error>;
    fn offscreen(&self, point: [f64; 2]) -> bool;
    fn remove(
        &mut self,
        epoch: u64,
        key: Key,
        motion: &mut NativeMotion,
        traffic: &mut crate::native_traffic::NativeTraffic,
    ) -> Result<(), Error>;
}
pub const CREDIT_BYTES: usize = 1024;
pub struct Credit {
    _memory: sop_core::network::GraphMemory,
}
impl Credit {
    pub fn prepare(budget: &sop_core::network::GraphBudget) -> Result<std::sync::Arc<Self>, Error> {
        if std::mem::size_of::<NativeMissionFire>()
            + std::mem::size_of::<Ignition>()
            + 16 * 12
            + 16
            + 128
            > CREDIT_BYTES
        {
            return Err(Error::Limit("Fire job record/phase invoice"));
        }
        let memory = budget
            .reserve_memory(CREDIT_BYTES)
            .map_err(|_| Error::Unready("Fire job record credit"))?;
        Ok(std::sync::Arc::new(Self { _memory: memory }))
    }
}
#[derive(Default)]
pub struct NativeMissionFire {
    pub(crate) credit: Option<std::sync::Arc<Credit>>,
    pub(crate) run: Option<u64>,
    pub(crate) mark: Option<Key>,
    pub(crate) at: Option<[f64; 2]>,
    pub(crate) made: bool,
    pub(crate) hold: Option<&'static str>,
}
impl NativeMissionFire {
    pub fn owns(&self, key: Key) -> bool {
        self.mark == Some(key)
    }
    pub fn target(&self) -> Option<[f64; 2]> {
        self.at
    }
    pub fn reset(&mut self) {
        let credit = self.credit.take();
        *self = Self::default();
        self.credit = credit;
    }
    pub fn bind(&mut self, run: u64) -> Result<(), Error> {
        if run == 0 || self.run.is_some_and(|r| r != run) {
            return Err(Error::Invalid("foreign Fire call run"));
        }
        self.run = Some(run);
        self.hold = None;
        Ok(())
    }
    pub fn status(&self) -> serde_json::Value {
        serde_json::json!({"run":self.run,"mark":self.mark,"target":self.at,"made":self.made,"hold":self.hold,"record_credit":self.credit.is_some(),"record_bytes":CREDIT_BYTES})
    }
}
/// Built from an actual borrowed car; the immutable borrow ends before commit.
/// The host validates every field again before changing only real damage.
pub struct Ignition {
    pub key: Key,
    pub raise: bool,
    pub baseline: f64,
    pub canonical: Option<u16>,
    pub kind: &'static str,
    pub point: [f64; 2],
    pub heading: f64,
}
impl Ignition {
    pub fn new(key: Key, car: &Car) -> Self {
        Self {
            key,
            raise: true,
            baseline: car.damage,
            canonical: sop_core::vehicle::canonical_profile_stamp(car),
            kind: car.logical_key(),
            point: [car.x, car.y],
            heading: car.h,
        }
    }
    pub fn validate(&self, car: &Car) -> Result<(), Error> {
        if self.baseline != car.damage
            || self.canonical != sop_core::vehicle::canonical_profile_stamp(car)
            || self.kind != car.logical_key()
            || self.point != [car.x, car.y]
            || self.heading != car.h
            || car.burnt == Some(true)
        {
            return Err(Error::Invalid("changed Fire job actual target"));
        }
        Ok(())
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn fire_job_credit_survives_target_reset_and_remains_paid_until_last_owner() {
        let graph = sop_core::network::DriveGraph::default();
        let before = graph.budget().usage().bytes;
        let credit = Credit::prepare(graph.budget()).unwrap();
        assert_eq!(graph.budget().usage().bytes - before, CREDIT_BYTES);
        let escaped = credit.clone();
        let mut target = NativeMissionFire {
            credit: Some(credit),
            ..Default::default()
        };
        target.bind(1).unwrap();
        target.reset();
        assert!(target.credit.is_some() && target.mark.is_none());
        drop(target);
        assert_eq!(graph.budget().usage().bytes - before, CREDIT_BYTES);
        drop(escaped);
        assert_eq!(graph.budget().usage().bytes, before);
    }
}
