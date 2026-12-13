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

    // src/weather.ts Weather.update and src/spray.ts Spray.update, rain to
    // Clear at start, rain again after 500 s. The digest includes the cumulative
    // launch count, wet threshold and picture visibility at every fixed tick.
    #[test]
    fn estate_spray_drains_and_restarts_at_source_ticks() {
        use sop_core::{
            season::Season,
            weather::{Kind, Weather},
        };
        let season = Season::at(150.).unwrap();
        let dt = 1. / 60.;
        for (enabled, drained, restart, before, total, expected) in [
            (true, 27052, 32016, 8047, 10836, 3001379313u32),
            (false, 27044, 32159, 7672, 9066, 2722397386u32),
        ] {
            let mut weather = Weather::new(Some(Kind::Rain), 36000., season, 7).unwrap();
            weather.set(Kind::Clear, false);
            let mut ring = State::new(1, 7).unwrap();
            let mut steps = sop_world::spray::PictureSteps::default();
            let mut estate = Emitter {
                key: 1u64,
                point: [0., 0.],
                heading: 0.,
                ground: 3.,
                velocity: [12., 0.],
                dimensions: [4.7, 1.82],
                two: false,
                bike: false,
            };
            let mut now = 0.;
            let mut digest = 2166136261u32;
            for tick in 1..=36000 {
                if tick == 30001 {
                    weather.set(Kind::Rain, false);
                }
                now += dt;
                steps.record(now, dt).unwrap();
                weather
                    .update(dt, 36000. + now, dt, 0., season, || {
                        panic!("unexpected strike")
                    })
                    .unwrap();
                let w = weather.conditions();
                let detail = Detail::new(w, enabled);
                estate.point[0] += 12. * dt;
                ring.update_steps(&mut steps, now, w.wet, detail.spray_rain, &[estate])
                    .unwrap();
                let eligible = w.wet * (0.5 + 0.5 * detail.spray_rain) > 0.05;
                let visible = detail.spray_visible(now - ring.last);
                assert_eq!(
                    eligible,
                    !(27010..restart).contains(&tick),
                    "threshold {tick}"
                );
                assert_eq!(
                    visible,
                    !(drained..restart).contains(&tick),
                    "visibility {tick}"
                );
                assert_eq!(w.wet == 0., (29890..31649).contains(&tick), "dry {tick}");
                if !eligible {
                    assert_eq!(ring.emitted, before, "emission {tick}");
                }
                if tick == drained {
                    assert_eq!(ring.live(), 0);
                }
                let row = ring.emitted as u32 * 4 + u32::from(eligible) * 2 + u32::from(visible);
                digest = (digest ^ row).wrapping_mul(16777619);
            }
            assert_eq!(ring.emitted, total);
            assert_eq!(digest, expected);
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
