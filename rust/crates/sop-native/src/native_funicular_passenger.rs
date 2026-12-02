//! Opaque active-ride credential shared by the real owner and contact consumers.
//! This module has no App, renderer, model or observer dependencies. The sole
//! production constructor consumer is native_funicular::State::passenger.
use std::sync::Arc;
pub struct Passenger {
    _scope: Arc<()>,
    epoch: u32,
    car: usize,
}
impl Passenger {
    pub(crate) fn for_active_car(scope: Arc<()>, epoch: u32, rider: Option<usize>) -> Option<Self> {
        let car = rider?;
        (epoch > 0 && car < 3).then_some(Self { _scope: scope, epoch, car })
    }
    pub fn current(&self, epoch: u32) -> bool {
        self.epoch == epoch && self.car < 3
    }
}
