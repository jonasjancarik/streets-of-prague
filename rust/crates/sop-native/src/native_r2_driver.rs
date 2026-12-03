//! Existing Source AI phases feed the same finite controller.
//! No new policy, movement, step or synthetic actor is introduced here.
use sop_core::{city_identity::CityActorId, driving::Controls, traffic::MotionIntent};
pub const CAPACITY: usize = super::actors::contact_capacity::CARS;
#[derive(Clone, Copy, Debug)]
pub enum Intent {
    Traffic(MotionIntent),
    Police(Option<Controls>),
    Medical(Option<Controls>),
    Fire(Option<Controls>),
}
#[derive(Clone, Copy)]
pub struct Planned {
    pub id: CityActorId,
    pub intent: Option<Intent>,
}
/// Exact local32-road +16-chase owner table, within the already charged
/// local66 actor envelope. Global city density remains a separate required gate.
pub struct Plan {
    pub values: [Option<Planned>; CAPACITY],
    pub retired: [Option<CityActorId>; CAPACITY],
}
impl Default for Plan {
    fn default() -> Self {
        Self {
            values: [None; CAPACITY],
            retired: [None; CAPACITY],
        }
    }
}
impl Plan {
    pub fn contains(&self, id: CityActorId) -> bool {
        self.values.iter().flatten().any(|p| p.id == id)
    }
    pub fn ids(&self) -> impl Iterator<Item = CityActorId> + '_ {
        self.values.iter().flatten().map(|p| p.id)
    }
    pub fn len(&self) -> usize {
        self.values.iter().flatten().count()
    }
}
