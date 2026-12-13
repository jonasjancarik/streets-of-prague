//! Source WEATHER_DETAIL follows accepted Look, including Custom. Only the
//! named picture effects use it. Sky, precipitation and driving keep real weather.
use sop_core::weather::Conditions;

#[derive(Clone, Copy)]
pub(super) struct Detail {
    pub precipitation: Conditions,
    pub spray_rain: f64,
    enabled: bool,
}

impl Detail {
    pub fn new(weather: Conditions, enabled: bool) -> Self {
        Self {
            precipitation: Conditions {
                mist: if enabled { weather.mist } else { 0. },
                ..weather
            },
            spray_rain: weather.rain * f64::from(enabled),
            enabled,
        }
    }

    pub fn smoke(self, cold: f64) -> f64 {
        if self.enabled {
            cold.max(self.precipitation.cover)
        } else {
            0.
        }
    }

    pub fn spray_visible(self, age: f64) -> bool {
        self.precipitation.wet * (0.5 + 0.5 * self.spray_rain) > 0.05
            || age < sop_world::spray::LIFE
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use sop_world::spray::{Emitter, LIFE, State};

    #[test]
    fn look_controls_banks_and_smoke_without_drying_the_street() {
        let w = Conditions {
            wet: 1.,
            rain: 1.,
            mist: 0.3,
            snow: 0.4,
            cover: 0.6,
            ..Default::default()
        };
        for enabled in [false, true] {
            let d = Detail::new(w, enabled);
            assert_eq!(d.precipitation.mist, if enabled { w.mist } else { 0. });
            assert_eq!(d.precipitation.rain, w.rain);
            assert_eq!(d.precipitation.snow, w.snow);
            assert_eq!(d.smoke(0.1), if enabled { w.cover } else { 0. });
            assert_eq!(d.smoke(0.8), if enabled { 0.8 } else { 0. });
            let mut ring = State::new(1, 7).unwrap();
            let car = Emitter {
                key: 1u64,
                point: [10., 20.],
                heading: 0.,
                ground: 3.,
                velocity: [12., 0.],
                dimensions: [4., 2.],
                two: false,
                bike: false,
            };
            ring.update(0.1, d.precipitation.wet, d.spray_rain, &[car])
                .unwrap();
            assert_eq!(ring.emitted, if enabled { 6 } else { 3 });
        }
    }

    #[test]
    fn dry_transition_retains_only_the_source_lifetime() {
        let w = Conditions {
            wet: 0.1,
            rain: 1.,
            ..Default::default()
        };
        assert!(Detail::new(w, true).spray_visible(LIFE));
        assert!(!Detail::new(w, false).spray_visible(LIFE));
        let dry = Detail::new(Conditions::default(), true);
        assert!(dry.spray_visible(LIFE - 0.001));
        assert!(!dry.spray_visible(LIFE));
    }
}
