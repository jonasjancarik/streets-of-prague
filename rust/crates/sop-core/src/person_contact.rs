//! Source main.ts person/car rounded-box probe and car.ts topAt. Cars are
//! read-only in this pass; the caller retains actual actor identity/order.
use crate::{
    driving::Car,
    interaction::distance,
    network::{NetworkError, clamp},
};
#[derive(Clone, Copy, Debug)]
pub struct Capsule {
    pub position: [f64; 2],
    pub heading: f64,
    pub height: Option<f64>,
    pub velocity: [f64; 2],
    pub speed: f64,
    pub mass: f64,
    pub radius: f64,
    pub two_wheel: bool,
    fx: f64,
    fy: f64,
    end: f64,
    roof: f64,
    cabin: [f64; 2],
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Hit {
    pub distance: f64,
    pub normal: [f64; 2],
    pub center: [f64; 2],
    pub target: [f64; 2],
}
impl Capsule {
    pub fn from_car(car: &Car, height: Option<f64>) -> Result<Self, NetworkError> {
        let shape = car.dimensions();
        let radius = car.collision_radius();
        let cabin = car
            .four_wheel()
            .map_or([-shape.length / 2., shape.length / 2.], |c| {
                c.physical_spec.cabin
            });
        let values = [
            car.x,
            car.y,
            car.h,
            car.vx,
            car.vy,
            shape.length,
            shape.width,
            shape.height,
            car.mass(),
            radius,
            cabin[0],
            cabin[1],
        ];
        if !values.into_iter().all(f64::is_finite)
            || height.is_some_and(|v| !v.is_finite())
            || shape.length <= 0.
            || shape.width <= 0.
            || shape.height <= 0.
            || car.mass() <= 0.
            || radius <= 0.
            || shape.length / 2. < radius
            || cabin[0] > cabin[1]
        {
            return Err(NetworkError::Invalid("person contact car"));
        }
        Ok(Self {
            position: [car.x, car.y],
            heading: car.h,
            height,
            velocity: [car.vx, car.vy],
            speed: distance(car.vx, car.vy),
            mass: car.mass(),
            radius,
            two_wheel: car.two_wheel().is_some(),
            fx: car.h.cos(),
            fy: car.h.sin(),
            end: shape.length / 2. - radius,
            roof: shape.height,
            cabin,
        })
    }
    pub fn hit(
        self,
        who: [f64; 2],
        height: Option<f64>,
        radius: f64,
    ) -> Result<Option<Hit>, NetworkError> {
        if !who.into_iter().chain([radius]).all(f64::is_finite)
            || radius <= 0.
            || height.is_some_and(|v| !v.is_finite())
        {
            return Err(NetworkError::Invalid("person contact input"));
        }
        if (who[0] - self.position[0]).abs() >= 4.
            || (who[1] - self.position[1]).abs() >= 4.
            || height
                .zip(self.height)
                .is_some_and(|(a, b)| (a - b).abs() > 3.)
        {
            return Ok(None);
        }
        let along = clamp(
            (who[0] - self.position[0]) * self.fx + (who[1] - self.position[1]) * self.fy,
            -self.end,
            self.end,
        );
        let center = [
            self.position[0] + self.fx * along,
            self.position[1] + self.fy * along,
        ];
        let d = distance(who[0] - center[0], who[1] - center[1]);
        let min = self.radius + radius;
        if d >= min {
            return Ok(None);
        }
        let normal = if d > 1e-6 {
            [(who[0] - center[0]) / d, (who[1] - center[1]) / d]
        } else {
            [-self.fy, self.fx]
        };
        Ok(Some(Hit {
            distance: d,
            normal,
            center,
            target: [center[0] + normal[0] * min, center[1] + normal[1] * min],
        }))
    }
    pub fn top_at(self, point: [f64; 2]) -> Result<f64, NetworkError> {
        if !point.into_iter().all(f64::is_finite) {
            return Err(NetworkError::Invalid("car top point"));
        }
        let u = (point[0] - self.position[0]) * self.fx + (point[1] - self.position[1]) * self.fy;
        let low = 0.9f64.min(self.roof * 0.62);
        let beyond = (self.cabin[0] - u).max(u - self.cabin[1]).max(0.);
        Ok(self.roof - (self.roof - low) * (beyond / 0.6).min(1.))
    }
}
