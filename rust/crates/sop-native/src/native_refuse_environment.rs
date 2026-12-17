//! Existing Source Ground, frozen traffic obstacles and actual residency demand.
use super::*;
use sop_core::traffic::{CarKey, ObstacleKind};
pub(crate) trait Environment {
    type World: Ground;
    fn world(&self) -> &Self::World;
    fn retained_cart(&self,_id:CityActorId)->Result<Option<Cart>,NetworkError>{Ok(None)}
    fn offscreen(&self, point: Point) -> bool;
    /// Real Ground residency only; this does not request another Scene cook.
    fn scope(&self, point: Point, padding: f64) -> Result<bool, NetworkError>;
    fn tram_near(&self, point: Point, radius: f64) -> Result<bool, NetworkError>;
}
pub(super) struct Feet<'a, E> {
    pub environment: &'a E,
    pub traffic: &'a NativeTraffic,
}
impl<E: Environment> refuse::Environment for Feet<'_, E> {
    fn cell(&mut self, [x, y]: Point) -> Result<bool, NetworkError> {
        if self.environment.world().outside_coverage(x, y) { return Ok(true); }
        if !self.environment.world().ready(x, y) {
            return Err(NetworkError::Invalid(
                "Refuse certified Source grid unavailable",
            ));
        }
        Ok(self.environment.world().grid_at(x, y) != 0)
    }
    fn body_at(
        &mut self,
        point: Point,
        radius: f64,
        skip: Option<CityActorId>,
    ) -> Result<bool, NetworkError> {
        let mut blocked = false;
        self.traffic
            .frozen_obstacles(point, radius + 3., &mut |o| {
                if o.kind != ObstacleKind::Person
                    && !skip.is_some_and(|id| o.car_key == Some(CarKey(id.encoded())))
                    && (point[0] - o.x).hypot(point[1] - o.y) < o.r + radius
                {
                    blocked = true;
                }
                Ok(())
            })?;
        Ok(blocked)
    }
    fn offscreen(&self, point: Point) -> bool {
        self.environment.offscreen(point)
    }
}
