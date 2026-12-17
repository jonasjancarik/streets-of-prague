//! dev.ts vehicle menu and testkit.drive search. Only a freshly constructed
//! candidate can use this path. Never repurpose an occupied traffic cabin.
use super::*;
use crate::two_wheel::Kind;

pub const MENU: [&str; 13] = [
    "hatch", "sedan", "coupe", "suv", "van", "taxi", "police", "pickup", "truck", "bus", "minibus",
    "moto", "bike",
];

pub struct Candidate {
    car: Car,
    paint: &'static str,
}

impl Candidate {
    pub fn car(&self) -> &Car {
        &self.car
    }

    pub fn publish(
        self,
        permit: SourceLooseReservation,
        support: Support,
    ) -> Result<CityVehicle, NetworkError> {
        let Self { car, paint } = self;
        let cabin = if car.four_wheel().is_some() {
            CityVehicle::validate_restored_four_wheel(&car, &support, paint)?;
            if CityVehicle::supported_bus_body(&car) {
                CabinProvenance::SourceBusDriverReleased
            } else {
                // In particular a newly made police car has not been taken.
                CabinProvenance::SourcePlaced
            }
        } else {
            CityVehicle::validate_restored_cycle(&car, &support, paint)?;
            CabinProvenance::Unknown
        };
        permit.issue(car, support, paint, cabin)
    }
}

/// A failed clearance query aborts the transaction. The caller stages its
/// session stream and commits it only on a result (including exhaustion).
pub fn search<E: From<NetworkError>>(
    name: &str,
    [x, y]: [f64; 2],
    h: f64,
    random: &mut dyn FnMut() -> f64,
    mut clear: impl FnMut(&Car) -> Result<bool, E>,
) -> Result<Option<Candidate>, E> {
    use FourWheelClass::*;
    let kind = match name {
        "hatch" => Ok(Hatch),
        "sedan" => Ok(Sedan),
        "coupe" => Ok(Coupe),
        "suv" => Ok(Suv),
        "van" => Ok(Van),
        "taxi" => Ok(Taxi),
        "police" => Ok(Police),
        "pickup" => Ok(Pickup),
        "truck" => Ok(Truck),
        "bus" => Ok(Bus),
        "minibus" => Ok(Minibus),
        "moto" => Err(Kind::Moto),
        "bike" => Err(Kind::Bike),
        _ => return Err(NetworkError::Invalid("developer vehicle").into()),
    };
    let (sin, cos) = h.sin_cos();
    for step in 0..38 {
        let d = 3. + f64::from(step) * 1.5;
        for side in [0., 2.5, -2.5, 5., -5.] {
            let px = x + cos * d - sin * side;
            let py = y + sin * d + cos * side;
            let (car, paint) = match kind {
                Err(k) => source_cycle_constructor(k, [px, py], h, random)?,
                Ok(class) => {
                    let (profile, paint) = match class {
                        Police => {
                            let (profile, livery) = source_police_profile(None, random)?;
                            (profile, livery.paint())
                        }
                        Bus | Minibus => {
                            sample(random)?;
                            (
                                crate::vehicle::profile(class, None)
                                    .ok_or(NetworkError::Invalid("developer bus profile"))?,
                                CityVehicle::SOURCE_BUS_PAINT,
                            )
                        }
                        _ => source_constructor_profile(class, random)?,
                    };
                    (
                        Car::from_profile(profile, px, py, h)
                            .ok_or(NetworkError::Invalid("developer vehicle pose"))?,
                        paint,
                    )
                }
            };
            if clear(&car)? {
                return Ok(Some(Candidate { car, paint }));
            }
        }
    }
    Ok(None)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn developer_menu_preserves_search_draws_and_one_real_owner() {
        let budget = GraphBudget::new(Default::default());
        let ids = CityIds::new(&budget, 1).unwrap();
        for name in MENU {
            let permit = CityVehicle::reserve_source_loose(&budget, &ids).unwrap();
            let mut visits = 0;
            let candidate = search::<NetworkError>(name, [2., 3.], 0., &mut || 0.75, |car| {
                assert_eq!(ids.active(), 0);
                assert_eq!(car.x, if visits < 5 { 5. } else { 6.5 });
                assert_eq!(car.y, [3., 5.5, 0.5, 8., -2., 3.][visits]);
                visits += 1;
                Ok(visits == 6)
            })
            .unwrap()
            .unwrap();
            let v = candidate.publish(permit, Support::default()).unwrap();
            assert!(v.has_city_owner(&ids));
            assert_eq!(ids.active(), 1);
            assert_eq!(v.car.speed(), 0.);
        }
        let mut draws = 0;
        assert!(
            search::<NetworkError>(
                "bus",
                [0., 0.],
                1.,
                &mut || {
                    draws += 1;
                    0.4
                },
                |_| Ok(false)
            )
            .unwrap()
            .is_none()
        );
        assert_eq!(draws, 190);
        assert_eq!(ids.active(), 0);
    }
}
