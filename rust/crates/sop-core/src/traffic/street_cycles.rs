//! main.ts parkTwoWheelers. Hold the sampled constructor across CPU support
//! waits. Rejected footprints spend paint but never receive a city identity.
use super::*;
use crate::{network::WalkEdge, two_wheel::Kind};

pub const TARGET: usize = 10;
pub const ATTEMPTS: usize = 30;
pub const RADIUS: f64 = 330.;

#[derive(Debug)]
pub struct Choice {
    point: [f64; 2],
    heading: f64,
    kind: Kind,
    paint: &'static str,
}

impl Choice {
    pub fn draw<'a>(
        edges: usize,
        edge: impl FnOnce(usize) -> Option<&'a WalkEdge>,
        random: &mut dyn FnMut() -> f64,
        reject: impl FnOnce([f64; 2]) -> bool,
    ) -> Result<Option<Self>, NetworkError> {
        if edges == 0 {
            return Ok(None);
        }
        let index = (sample(random)? * edges as f64) as usize;
        let edge = edge(index).ok_or(NetworkError::Invalid("street cycle walk occurrence"))?;
        let q = edge.path().at(sample(random)? * edge.path().length());
        let side = if edge.side() == 0. { 1.4 } else { edge.side() };
        let off = side * if sample(random)? < 0.5 { 1. } else { -1. };
        let point = [q.x + q.ang.sin() * off, q.y - q.ang.cos() * off];
        if reject(point) {
            return Ok(None);
        }
        let kind = if sample(random)? < 0.6 {
            Kind::Bike
        } else {
            Kind::Moto
        };
        let heading = q.ang
            + if sample(random)? < 0.5 {
                std::f64::consts::PI
            } else {
                0.
            };
        let paint = source_cycle_paint(kind, random)?;
        Ok(Some(Self {
            point,
            heading,
            kind,
            paint,
        }))
    }
    pub fn bounds(&self) -> [[f64; 2]; 2] {
        let [x, y] = self.point;
        // The canonical native_car readiness stencil for a stationary cycle.
        [[x - 8., y - 8.], [x + 8., y + 8.]]
    }
    pub fn construct(&self) -> Result<Car, NetworkError> {
        Car::from_two_wheel(self.kind, self.point[0], self.point[1], self.heading)
            .ok_or(NetworkError::Invalid("street cycle constructor"))
    }
    pub fn admit(
        &self,
        budget: &GraphBudget,
        ids: &CityIds,
        car: Car,
        support: Support,
    ) -> Result<CityVehicle, NetworkError> {
        if car.kind() != VehicleKind::TwoWheel(self.kind)
            || [car.x, car.y] != self.point
            || car.h != self.heading
            || car.share.is_some()
            || support.height.is_none()
            || support.level.is_none()
        {
            return Err(NetworkError::Invalid("street cycle body/support"));
        }
        CityVehicle::validate_restored_cycle(&car, &support, self.paint)?;
        ids.source_loose_append_room(1)?;
        let allocation = budget.reserve_owned(0, 8192)?;
        let identity = ids.allocate()?;
        Ok(CityVehicle {
            identity,
            car,
            support,
            paint: Cow::Borrowed(self.paint),
            cabin: CabinProvenance::SourceStreetCycle,
            _allocation: allocation,
        })
    }
}
impl CityVehicle {
    pub fn is_source_street_cycle(&self) -> bool {
        matches!(self.cabin, CabinProvenance::SourceStreetCycle)
            && self.car.two_wheel().is_some()
            && self.car.share.is_none()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::network::WalkGraph;
    #[test]
    fn street_cycles_spend_three_or_six_draws_and_only_accepted_bodies_issue_ids() {
        let mut graph = WalkGraph::default();
        let raw = serde_json::from_str(
            r#"{"id":"a","u":"u","v":"v","hw":"footway","pts":[[0,0],[12,0]],"width":3}"#,
        )
        .unwrap();
        let batch = graph.add_batch(vec![raw]).unwrap();
        let edge = |_: usize| Some(batch.edges()[0].as_ref());
        let ids = CityIds::new(graph.budget(), 2).unwrap();
        let mut values = [0., 0.25, 0., 0., 0.75, 0.8, 0.6, 0.1, 0.5].into_iter();
        let mut rng = || values.next().unwrap();
        assert!(
            Choice::draw(1, edge, &mut rng, |p| {
                assert_eq!(p, [3., -1.4]);
                true
            })
            .unwrap()
            .is_none()
        );
        let choice = Choice::draw(1, edge, &mut rng, |_| false).unwrap().unwrap();
        assert_eq!(choice.point, [9., 1.4]);
        assert_eq!(choice.kind, Kind::Moto);
        assert_eq!(choice.heading, std::f64::consts::PI);
        assert_eq!(ids.active(), 0);
        let mut support = Support::default();
        support.level = Some(0);
        support.height = Some(1.);
        let body = choice
            .admit(graph.budget(), &ids, choice.construct().unwrap(), support)
            .unwrap();
        assert!(body.is_source_street_cycle());
        assert!(!body.is_source_startup_bike() && !body.is_source_shared_bike());
        assert_eq!(ids.active(), 1);
        assert_eq!(values.next(), None);
    }
}
