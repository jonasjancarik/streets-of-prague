//! Source CarPool presentation rules for dedicated fleet renderers.
//! Movement authority and the presence of a driver mesh do not define Car.mode.
use sop_core::driving::Car;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    Service,
    Player,
    Loose,
}

impl Mode {
    pub fn owned(driving: bool) -> Self {
        if driving { Self::Player } else { Self::Loose }
    }

    /// The low seven bits precede each page's own burnt, area and dent fields.
    pub fn lamps(self, car: &Car, night: bool) -> u32 {
        let on = night && car.burnt != Some(true) && (self != Self::Loose || car.speed() >= 0.5);
        let brake = car.braking && self != Self::Loose;
        u32::from(car.damage_state().map_or(0, |d| d.broken()))
            + u32::from(on) * 16
            + if brake { 64 } else { u32::from(on) * 32 }
    }
}

#[derive(Clone, Copy)]
pub struct View {
    pub eye: [f64; 3],
    pub detail: bool,
    pub reach: f64,
}

impl View {
    /// Fire and streetFleet use closeBefore from the preceding picture.
    /// Ambulances instead use CarPool.renderKey for the whole detailed view.
    pub fn close(self, car: &Car, mode: Mode, previous: bool, cockpit: bool) -> bool {
        if car.burnt == Some(true) {
            return false;
        }
        let reach = if mode == Mode::Player {
            self.reach.max(24.)
        } else {
            self.reach
        };
        let dx = car.x - self.eye[0];
        let dy = car.y + self.eye[2];
        cockpit || self.detail && super::near::selected_at(dx * dx + dy * dy, reach, || previous)
    }
}

#[cfg(test)]
mod tests {
    use super::{Mode::*, *};
    use sop_core::vehicle::{FourWheelClass::*, profile};

    #[test]
    fn fleet_entry_exit_camera_and_player_floor_match_car_pool() {
        for class in [Truck, Artic, Garbage, Fire, Bus, Minibus] {
            let mut car = Car::from_profile(profile(class, None).unwrap(), 10., 20., 0.).unwrap();
            for reach in [12_f64, 16., 20., 30., 40., 60., 95., 140.] {
                let mut view = View {
                    eye: [10., 5., -20.],
                    reach,
                    detail: true,
                };
                for mode in [Player, Loose, Service] {
                    let threshold = if mode == Player {
                        reach.max(24.)
                    } else {
                        reach
                    };
                    car.x = 10. + threshold;
                    assert!(!view.close(&car, mode, false, false));
                    assert!(view.close(&car, mode, true, false));
                    car.x += threshold * 0.16;
                    assert!(!view.close(&car, mode, true, false));
                    car.x = 10. + threshold - 0.01;
                    assert!(view.close(&car, mode, false, false));
                    view.detail = false;
                    assert!(!view.close(&car, mode, true, false));
                    view.detail = true;
                }
            }
        }
    }

    #[test]
    fn stopped_service_and_player_lights_do_not_depend_on_motion_or_cabin() {
        for class in [Truck, Artic, Garbage, Ambulance, Fire, Bus, Minibus] {
            let mut car = Car::from_profile(profile(class, None).unwrap(), 10., 20., 0.).unwrap();
            for mode in [Service, Player, Loose] {
                car.braking = false;
                assert_eq!(mode.lamps(&car, true), if mode == Loose { 0 } else { 48 });
                car.braking = true;
                assert_eq!(mode.lamps(&car, true), if mode == Loose { 0 } else { 80 });
                assert_eq!(mode.lamps(&car, false), if mode == Loose { 0 } else { 64 });
            }
        }
    }
}
