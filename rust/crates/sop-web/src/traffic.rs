//! Browser adapter to the exact shared Native traffic implementation.
//! No constructor, controller, vehicle selection or population policy is copied.
use anyhow::{Result,ensure};
use sop_core::{city_identity::CityIds,network::DriveGraph,play::Ground,random::SessionRandom,traffic::VehicleNeed};
// Native-only service entry points remain available to their current owner;
// the browser uses the same complete module rather than maintaining a fork.
#[allow(dead_code,reason="The unchanged shared Native module also exposes genuine later transit/service adapters")]
#[path="../../sop-native/src/native_traffic.rs"]
pub(crate) mod shared;

pub(super) mod roads;

pub(crate) struct Runtime {
    pub traffic:shared::NativeTraffic,
    initial:bool,
}
impl Runtime {
    /// Both graph and issuer are supplied by the actual Scene-city owner.
    /// This adapter never constructs another allocator or a substitute body.
    pub fn new(graph:&DriveGraph,ids:&CityIds)->Result<Self>{
        ensure!(ids.capacity()==1024,"shared primary City capacity");
        Ok(Self{traffic:shared::NativeTraffic::new(graph,ids.clone(),shared::Limits::default())?,initial:false})
    }
    pub fn initialized(&self)->bool{self.traffic.initial_complete()}
    pub fn support_region(&self)->Option<[[f64;2];2]>{self.traffic.population_support_region()}
    /// Resume the actual retained initial cursor; no World/clock/step advances
    /// while a chosen constructor awaits real support or its complete picture.
    #[allow(clippy::too_many_arguments,reason="Borrowed existing Native initial-frame contract")]
    pub fn initialize(&mut self,graph:&DriveGraph,ground:&impl Ground,frame:&mut shared::Frame<'_>,random:&mut SessionRandom,admission:shared::VehicleAdmission,ready:&mut impl FnMut(VehicleNeed)->bool,support:&mut impl FnMut([[f64;2];2])->bool)->Result<bool>{
        let readiness=shared::InitialReadiness{admission,ready,support};
        if self.initial{self.traffic.resume_supported_initial_vehicles(graph,ground,frame,&mut||random.draw(),readiness)?;}else{
            self.traffic.initialize_supported_vehicles(graph,ground,frame,&mut||random.draw(),readiness)?;
            self.initial=self.traffic.initialized();
        }
        Ok(self.initialized())
    }
    pub fn status(&self)->serde_json::Value{self.traffic.status()}
}
