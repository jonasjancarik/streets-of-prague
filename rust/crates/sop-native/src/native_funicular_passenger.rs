//! Opaque active-ride credential shared by the real owner and contact consumers.
//! This module has no App, renderer, model or observer dependencies. The sole
//! production constructors are the actual active funicular/ferry State owners.
use std::sync::Arc;
enum Domain {
    Funicular,
    Ferry,
    Boat,
}
pub struct Passenger {
    _scope: Arc<()>,
    epoch: u32,
    car: usize,
    domain: Domain,
}
impl Passenger {
    pub(crate) fn for_active_car(scope: Arc<()>, epoch: u32, rider: Option<usize>) -> Option<Self> {
        let car = rider?;
        (epoch > 0 && car < 3).then_some(Self {
            _scope: scope,
            epoch,
            car,
            domain: Domain::Funicular,
        })
    }
    pub(crate) fn for_active_ferry(
        scope: Arc<()>,
        epoch: u32,
        rider: Option<usize>,
    ) -> Option<Self> {
        let car = rider?;
        (epoch > 0 && car < 64).then_some(Self {
            _scope: scope,
            epoch,
            car,
            domain: Domain::Ferry,
        })
    }
    pub(crate) fn for_active_boat(scope:Arc<()>,epoch:u32,rider:Option<usize>)->Option<Self>{let car=rider?;(epoch>0&&car<13).then_some(Self{_scope:scope,epoch,car,domain:Domain::Boat})}
    pub fn current(&self, epoch: u32) -> bool {
        self.epoch == epoch
            && self.car
                < match self.domain {
                    Domain::Funicular => 3,
                    Domain::Ferry => 64,
                    Domain::Boat => 13,
                }
    }
}
