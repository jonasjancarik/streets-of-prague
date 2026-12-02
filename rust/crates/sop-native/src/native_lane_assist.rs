//! Graph-owned Source input assistance; Game/Physics (later Rapier) remains the
//! sole movement owner. No I/O, RNG, Satnav mutation, clock or saved state.
use crate::navigation::Navigation;
use sop_core::{
    driving::Controls,
    lane_assist::{self, Driver, Output},
    network::{GraphMemory, NetworkError},
    play::Game,
};
use sop_world::streaming::{Coverage, NearbyTiles, TileId};
const TILES: usize = 49;
const HEADER_BYTES: usize = 4096;
struct Resources {
    core: lane_assist::State,
    nearby: NearbyTiles,
    _memory: GraphMemory,
}
#[derive(Clone, Copy, Debug, serde::Serialize)]
#[serde(rename_all = "snake_case")]
enum Hold {
    Navigation,
    OutsideMap,
    MissingTile(TileId),
    Budget,
    UnsupportedBody,
    Invalid(&'static str),
    Limit(&'static str),
}
#[derive(Clone, Copy, serde::Serialize)]
struct Filtered {
    body: u64,
    requested: Controls,
    filtered: Controls,
}
#[derive(Default)]
pub struct State {
    body: Option<u64>,
    resources: Option<Resources>,
    output: Option<Output>,
    hold: Option<Hold>,
    steps: u64,
    last: Option<Filtered>,
    aim: lane_assist::AimSteer,
    satnav_preference: bool,
}
impl State {
    pub fn reset(&mut self) {
        self.release();
        self.aim = Default::default();
        self.last = None;
        self.satnav_preference=false;
    }
    fn release(&mut self) {
        self.body = None;
        self.resources = None;
        self.output = None;
        self.hold = None;
    }
    /// Called only on the real controller path, after actual readiness/recovery
    /// and before Game.tick. Unready assistance returns unchanged manual input.
    #[allow(
        dead_code,
        reason = "Legacy no-destination input wrapper remains exact for existing callers"
    )]
    pub fn filter(
        &mut self,
        source: Option<(&Navigation, &Coverage)>,
        game: &Game,
        body: u64,
        controls: Controls,
    ) -> Controls {
        self.filter_with_satnav(source, game, body, controls, None)
    }
    pub fn filter_with_satnav(
        &mut self,
        source: Option<(&Navigation, &Coverage)>,
        game: &Game,
        body: u64,
        controls: Controls,
        satnav: Option<&crate::native_satnav::State>,
    ) -> Controls {
        self.satnav_preference = source
            .zip(satnav)
            .is_some_and(|((nav, _), s)| s.preference_ready(nav));
        let filtered = self.filter_inner(source, game, body, controls, satnav);
        self.last = Some(Filtered {
            body,
            requested: controls,
            filtered,
        });
        filtered
    }
    fn filter_inner(
        &mut self,
        source: Option<(&Navigation, &Coverage)>,
        game: &Game,
        body: u64,
        mut controls: Controls,
        satnav: Option<&crate::native_satnav::State>,
    ) -> Controls {
        if game.paused {
            return controls;
        }
        self.steps = self.steps.saturating_add(1);
        self.output = None;
        self.hold = None;
        if !game.driving || game.boarding.active() {
            self.release();
            return controls;
        }
        // Source main2548 normalizes directional stick input BEFORE assist
        // intent. The SAME ordinary mover receives only the resulting steer.
        if let Some(aim) = controls.aim {
            let car = &game.car;
            let forward = car.vx * car.h.cos() + car.vy * car.h.sin();
            match self.aim.steer(car.h, forward, aim.h, controls.throttle) {
                Ok(steer) => {
                    controls.steer = steer;
                    controls.aim = None;
                }
                Err(NetworkError::Invalid(reason)) => {
                    self.hold = Some(Hold::Invalid(reason));
                    return controls;
                }
                Err(NetworkError::Limit(reason)) => {
                    self.hold = Some(Hold::Limit(reason));
                    return controls;
                }
            }
        }
        if !controls.run {
            self.release();
            return controls;
        }
        if self.body != Some(body) {
            self.release();
            self.body = Some(body);
        }
        let Some(chassis) = game.car.four_wheel() else {
            self.hold = Some(Hold::UnsupportedBody);
            return controls;
        };
        let Some((nav, coverage)) = source else {
            self.hold = Some(Hold::Navigation);
            return controls;
        };
        if self
            .resources
            .as_ref()
            .is_some_and(|r| !r.core.belongs_to(&nav.drive))
        {
            self.resources = None;
        }
        if self.resources.is_none() {
            let prepared = (|| -> Result<Resources, NetworkError> {
                let memory = nav.drive.budget().reserve_memory(HEADER_BYTES)?;
                let nearby = NearbyTiles::new(TILES)
                    .map_err(|_| NetworkError::Limit("lane nearby allocation"))?;
                if nearby.retained_bytes() + std::mem::size_of::<Resources>() > HEADER_BYTES {
                    return Err(NetworkError::Limit("lane nearby header"));
                }
                Ok(Resources {
                    core: lane_assist::State::new(&nav.drive)?,
                    nearby,
                    _memory: memory,
                })
            })();
            match prepared {
                Ok(r) => self.resources = Some(r),
                Err(e) => {
                    self.hold = Some(match e {
                        NetworkError::Limit("retained graph budget") => Hold::Budget,
                        NetworkError::Limit(s) => Hold::Limit(s),
                        NetworkError::Invalid(s) => Hold::Invalid(s),
                    });
                    return controls;
                }
            }
        }
        let car = &game.car;
        let driver = Driver {
            x: car.x,
            y: car.y,
            h: car.h,
            forward_speed: car.vx * car.h.cos() + car.vy * car.h.sin(),
            wheelbase: chassis.axles.front - chassis.axles.rear,
            radius: chassis.physical_spec.radius,
        };
        let r = self.resources.as_mut().unwrap();
        let mut hold = None;
        let result = r.core.steer_with_preference(
            &nav.drive,
            driver,
            controls.steer,
            &mut |visit| {
                if coverage.at([car.x, car.y]).is_none() {
                    hold = Some(Hold::OutsideMap);
                    return Err(NetworkError::Invalid("lane map coverage"));
                }
                coverage
                    .around([car.x, car.y], lane_assist::ACQUIRE_RADIUS, &mut r.nearby)
                    .map_err(|_| NetworkError::Limit("lane nearby tiles"))?;
                let near = nav.near(&r.nearby).map_err(|tile| {
                    hold = Some(Hold::MissingTile(tile));
                    NetworkError::Invalid("lane graph receipt unavailable")
                })?;
                for edge in near.drive_shared() {
                    visit(edge)?;
                }
                Ok(())
            },
            &mut |edge| satnav.and_then(|s| s.next(nav, edge)).cloned(),
        );
        match result {
            Ok(Some(out)) => {
                controls.steer = out.steer;
                controls.cap = Some(out.cap);
                controls.aim = None;
                self.output = Some(out);
            }
            Ok(None) => {}
            Err(e) => {
                self.hold = hold.or(Some(match e {
                    NetworkError::Invalid(reason) => Hold::Invalid(reason),
                    NetworkError::Limit(reason) => Hold::Limit(reason),
                }))
            }
        }
        controls
    }
    pub fn hint(&self) -> Option<(f64, i8)> {
        self.output.map(|o| (o.limit_kmh, o.intent as i8))
    }
    pub fn status(&self) -> serde_json::Value {
        serde_json::json!({"profile":"source_physical_lane_assist","active":self.output.is_some(),"body":self.body,"steps":self.steps,"controls":self.last,"output":self.output,"hold":self.hold,
        "edge":self.resources.as_ref().and_then(|r|r.core.edge()).map(|e|serde_json::json!({"id":e.raw().id,"serial":e.serial(),"name":e.raw().name})),
        "next":self.resources.as_ref().and_then(|r|r.core.next()).map(|e|serde_json::json!({"id":e.raw().id,"serial":e.serial(),"name":e.raw().name})),
        "retained_bytes":self.resources.as_ref().map_or(0,|r|HEADER_BYTES+r.core.retained_bytes()),"satnav_preference":self.satnav_preference})
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use sop_core::driving::Aim;
    #[test]
    fn mixed_keyboard_stick_release_and_missing_graph_preserve_source_input_order() {
        let mut game = Game::default();
        game.driving = true;
        game.car.h = 0.;
        let mut s = State::default();
        let controls = Controls {
            throttle: 0.4,
            steer: -0.25,
            aim: Some(Aim {
                h: std::f64::consts::PI,
                mag: 1.,
            }),
            run: true,
            ..Default::default()
        };
        let out = s.filter(None, &game, 2, controls);
        assert_eq!(out.steer, 1.);
        assert!(out.aim.is_none());
        assert_eq!(out.throttle, 0.4);
        assert!(out.cap.is_none());
        assert!(matches!(s.hold, Some(Hold::Navigation)));
        assert!(s.output.is_none());
        // Shift release returns manual control, but Source stickTurn.off remains
        // retained; the almost-behind opposite sign must not flip direction.
        let out = s.filter(
            None,
            &game,
            2,
            Controls {
                run: false,
                aim: Some(Aim {
                    h: -std::f64::consts::PI + 0.01,
                    mag: 1.,
                }),
                ..controls
            },
        );
        assert_eq!(out.steer, 1.);
        assert!(out.aim.is_none());
        assert!(s.resources.is_none() && s.body.is_none());
        let raw = Controls {
            steer: -0.25,
            throttle: 0.3,
            ..Default::default()
        };
        let out = s.filter(None, &game, 2, raw);
        assert_eq!(out.steer, raw.steer);
        assert_eq!(out.throttle, raw.throttle);
        assert!(out.cap.is_none());
        game.driving = false;
        let out = s.filter(None, &game, 2, controls);
        assert_eq!(out.steer, controls.steer);
        assert!(out.aim.is_some());
        assert!(s.hint().is_none());
    }
}
