//! Source passenger bookings. Traffic keeps its car, route, actor ID and movement authority.
use super::{Agent, CityActorId, DriveGraph, NetworkError, Point, RouteChoice, Traffic, sample};
use crate::{
    interaction::distance,
    routing::{
        SearchLimits,
        taxi::{Pickup, Stop, plan},
    },
    vehicle::{self, FourWheelClass},
};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Firm {
    Street,
    Zipp,
    Hopla,
}
impl Firm {
    pub fn app(self) -> bool {
        self != Self::Street
    }
    pub fn start(self) -> u32 {
        match self {
            Self::Street => 60,
            Self::Zipp => 45,
            Self::Hopla => 40,
        }
    }
    pub fn fare(self, metres: f64) -> Result<u32, NetworkError> {
        let rate = match self {
            Self::Street => 36.,
            Self::Zipp => 24.,
            Self::Hopla => 26.,
        };
        let fare = ((f64::from(self.start()) + metres / 1000. * rate) / 5.).round() * 5.;
        if metres < 0. || !fare.is_finite() || fare > f64::from(u32::MAX) {
            return Err(NetworkError::Invalid("taxi meter"));
        }
        Ok(fare as u32)
    }
}

#[derive(Debug)]
pub struct Order {
    pub firm: Firm,
    pub stop: Stop,
    pub final_stop: bool,
}
impl Agent {
    /// Read all arrival conditions from one accepted order and its route.
    /// A partial stop can be replaced during the same passenger frame.
    pub fn taxi_approach(&self) -> Option<(f64, bool)> {
        let order = self.taxi_order()?;
        let left = order.stop.left(self.route());
        let car = &self.vehicle().car;
        Some((left, order.final_stop && left < 2. && car.vx.hypot(car.vy) < 0.5))
    }

    pub fn taxi_order(&self) -> Option<&Order> {
        self.controller.taxi.as_ref()
    }
}

pub struct Booking {
    issuer: super::CityIds,
    id: CityActorId,
    firm: Firm,
    pickup: Stop,
}
impl Booking {
    pub fn firm(&self) -> Firm {
        self.firm
    }
    pub fn id(&self) -> CityActorId {
        self.id
    }
    pub fn pickup(&self) -> &Stop {
        &self.pickup
    }
}

impl Pickup<'_> {
    /// A valid explicit spawn can be farther than 500 m on a long edge.
    /// Keep its actual identity instead of repeating the nearest-car search.
    pub fn spawned(
        &self, traffic: &Traffic, firm: Firm, id: CityActorId, walker: Point, height: Option<f64>,
    ) -> Result<Option<Booking>, NetworkError> {
        let a = traffic.agents().last().filter(|a| a.vehicle().id() == id && firm.app())
            .ok_or(NetworkError::Invalid("taxi spawn identity"))?;
        Ok(self.for_agent(a, walker, height)?.map(|pickup| Booking {
            issuer: traffic.ids.clone(), id, firm, pickup,
        }))
    }

    /// Match in Traffic insertion order. Equal-distance candidates keep the first ID.
    pub fn nearest_free(
        &self,
        traffic: &Traffic,
        firm: Firm,
        walker: Point,
        height: Option<f64>,
    ) -> Result<Option<Booking>, NetworkError> {
        if !walker.iter().all(|v| v.is_finite()) || height.is_some_and(|h| !h.is_finite()) {
            return Err(NetworkError::Invalid("taxi walker"));
        }
        let mut reach = if firm.app() { 500. } else { 80. };
        let mut best = None;
        for a in traffic.agents() {
            let c = &a.vehicle.car;
            let d = distance(c.x - walker[0], c.y - walker[1]);
            if d < reach && !c.overturned()
                && let Some(pickup) = self.for_agent(a, walker, height)?
            {
                reach = d;
                best = Some(Booking {
                    issuer: traffic.ids.clone(),
                    id: a.vehicle.id(),
                    firm,
                    pickup,
                });
            }
        }
        Ok(best)
    }
}

// src/car.ts refit(app). One roll across the positive app weights in Source order.
fn app_profile(r: &mut dyn FnMut() -> f64) -> Result<vehicle::Profile, NetworkError> {
    const OPTIONS: [(&str, f64); 14] = [
        ("Schade|Avanta|1.5 T", 0.04),
        ("Sakura|Hana|1.8 Hybrid", 0.03),
        ("Voltar|Axion|Elektro", 0.02),
        ("Schade|Regia|2.0 D", 0.05),
        ("Nordwerk|Corvan|2.0 D", 0.1),
        ("Schade|Avanta|2.0 D", 0.2),
        ("Schade|Avanta|1.9 D", 0.16),
        ("Schade|Avanta|1.6 D", 0.12),
        ("Schade|Tavo|1.6 D", 0.1),
        ("Carpatia|Lemo|1.5 D", 0.07),
        ("Prairie|Cadro|2.0 D", 0.07),
        ("Blitzen|Zenta|1.7 D", 0.06),
        ("Schade|Vima|1.2", 0.05),
        ("Sakura|Nami|1.6", 0.03),
    ];
    let mut x = sample(r)? * OPTIONS.iter().map(|v| v.1).sum::<f64>();
    let variant = OPTIONS
        .iter()
        .find(|v| {
            x -= v.1;
            x < 0.
        })
        .unwrap_or(&OPTIONS[0])
        .0;
    vehicle::profile(FourWheelClass::Taxi, Some(variant))
        .ok_or(NetworkError::Invalid("taxi app profile"))
}

impl Traffic {
    fn taxi_mut(&mut self, g: &DriveGraph, id: CityActorId) -> Result<&mut Agent, NetworkError> {
        if !self.owns_graph(g) {
            return Err(NetworkError::Invalid("taxi graph"));
        }
        self.agents
            .iter_mut()
            .find(|a| {
                a.vehicle.id() == id
                    && a.vehicle.car.logical_key() == "taxi"
                    && a.bus.is_none()
                    && a.kerb.is_none()
                    && a.hired == a.taxi_order().is_some()
            })
            .ok_or(NetworkError::Invalid("taxi actor"))
    }
    pub fn hire_taxi(
        &mut self,
        g: &DriveGraph,
        booking: Booking,
        r: &mut dyn FnMut() -> f64,
    ) -> Result<bool, NetworkError> {
        self.bind_taxi(
            g,
            booking,
            r,
            None::<fn(&vehicle::Profile) -> Result<fn(), NetworkError>>,
        )
    }

    /// Validate a live body's refit before route publication. The returned
    /// commit holds that same body exclusively until the plan is installed.
    pub fn bind_taxi<F: FnOnce()>(
        &mut self,
        g: &DriveGraph,
        booking: Booking,
        r: &mut dyn FnMut() -> f64,
        prepare: Option<impl FnOnce(&vehicle::Profile) -> Result<F, NetworkError>>,
    ) -> Result<bool, NetworkError> {
        if !self.ids.same_pool(&booking.issuer) {
            return Err(NetworkError::Invalid("foreign taxi issuer"));
        }
        let a = self.taxi_mut(g, booking.id)?;
        if a.hired {
            return Err(NetworkError::Invalid("taxi already hired"));
        }
        let car = &a.vehicle.car;
        if car.overturned() {
            return Ok(false);
        }
        if booking.firm.app()
            && (car.external_motion.is_some() != prepare.is_some() || car.physical.is_some())
        {
            return Ok(false);
        }
        let Some(p) = plan(
            g,
            &a.route,
            a.speed,
            Some(booking.pickup),
            [0.; 2],
            SearchLimits::default(),
        )?
        else {
            return Ok(false);
        };
        let profile = if booking.firm.app() {
            Some(app_profile(r)?)
        } else {
            None
        };
        let commit = if let Some(p) = &profile {
            let current = car
                .four_wheel()
                .ok_or(NetworkError::Invalid("taxi chassis"))?;
            if !vehicle::matches_car(car)
                || !p.valid()
                || p.class != current.class
                || p.body_style != current.body_style
                || p.axles != current.axles
                || p.dimensions() != car.dimensions()
                || p.geometry.doors != car.interaction_geometry.doors
            {
                return Err(NetworkError::Invalid("taxi refit geometry"));
            }
            prepare.map(|bind| bind(p)).transpose()?
        } else {
            None
        };
        let (stop, final_stop) = p.follow(
            g,
            &mut a.route,
            &mut RouteChoice {
                random: r,
                pick: None,
            },
        )?;
        if let Some(profile) = profile {
            if let Some(commit) = commit {
                commit();
            }
            a.vehicle.car.apply_taxi_variant(profile);
        }
        a.hired = true;
        a.controller.taxi = Some(Order {
            firm: booking.firm,
            stop,
            final_stop,
        });
        Ok(true)
    }
    pub fn route_taxi(
        &mut self,
        g: &DriveGraph,
        id: CityActorId,
        stop: Option<Stop>,
        goal: Point,
        r: &mut dyn FnMut() -> f64,
    ) -> Result<bool, NetworkError> {
        let a = self.taxi_mut(g, id)?;
        let order = a
            .controller
            .taxi
            .as_mut()
            .ok_or(NetworkError::Invalid("unhired taxi"))?;
        let Some(p) = plan(g, &a.route, a.speed, stop, goal, SearchLimits::default())? else {
            return Ok(false);
        };
        (order.stop, order.final_stop) = p.follow(
            g,
            &mut a.route,
            &mut RouteChoice {
                random: r,
                pick: None,
            },
        )?;
        Ok(true)
    }
    pub fn cancel_taxi(
        &mut self,
        g: &DriveGraph,
        id: CityActorId,
        r: &mut dyn FnMut() -> f64,
    ) -> Result<(), NetworkError> {
        let a = self.taxi_mut(g, id)?;
        if !a.hired {
            return Err(NetworkError::Invalid("unhired taxi"));
        }
        a.route.follow(
            g,
            None,
            &mut RouteChoice {
                random: r,
                pick: None,
            },
        )?;
        a.hired = false;
        a.controller.taxi = None;
        Ok(())
    }
}

#[cfg(test)]
mod tests;
