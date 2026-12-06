//! Exact chosen ordinary E pose, retained before any crew/RNG/lease mutation.
use sop_core::{city_identity::CityActorId,play::Game,traffic::CityVehicle};
pub struct TakeChoice{pub epoch:u64,pub id:CityActorId,pub car:[f64;3],pub walker:[f64;3]}
impl TakeChoice{pub fn new(epoch:u64,vehicle:&CityVehicle,game:&Game)->Self{Self{epoch,id:vehicle.id(),car:[vehicle.car.x,vehicle.car.y,vehicle.car.h],walker:[game.walker.x,game.walker.y,game.walker.h]}}}
