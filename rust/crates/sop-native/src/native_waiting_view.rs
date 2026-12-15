//! Source developer switch for watching the first live vehicle to this
//! platform while waiting. The camera never takes ownership of the rider.
use crate::App;
use sop_app::overhead_zoom::{Error, State, Subject};
use sop_core::play::{Ground, View};

#[derive(Default, Clone, Copy)]
pub(crate) struct Watch {
    pub platform: Option<[f64; 2]>,
    pub missing: Option<[f64; 2]>,
    pub target: Option<[f64; 2]>,
}

impl App {
    pub(super) fn approaching(&self) -> Option<[f64; 2]> {
        if !self.options.watch_transit
            || self.game.view != View::Overhead
            || !self.platform_eligible()
            || self.metro_trip.active()
            || self.photo.active()
            || self.game.paused
            || self.missions.as_ref().is_some_and(|m| m.dialog_active())
            || !crate::native_transit_input::wait_held(
                self.input.handbrake,
                self.keys.contains(&winit::keyboard::KeyCode::Space),
                false,
            )
            || self.input.throttle != 0.
            || self.input.steer != 0.
            || self.input.aim.is_some_and(|a| a.mag > 0.)
        {
            return None;
        }
        // StopBoard.show chooses the first row for this side, before
        // truncating the visible list. Tram boards have priority.
        if let Some(t) = self
            .tram_service
            .owner
            .as_ref()
            .filter(|o| o.board.selected().is_some())
        {
            let row = t.board.rows().iter().find(|r| r.mine)?;
            let v = t.service.actor(row.tram)?;
            let p = t.service.line_for(v).at(v.station);
            return Some([p.x, p.y]);
        }
        let board = &self.bus_service.owner.as_ref()?.board;
        board.selected?;
        let row = board.due.iter().find(|r| r.mine)?;
        let a = self
            .city_traffic
            .as_ref()?
            .agents()
            .iter()
            .find(|a| a.vehicle().id() == row.id)?;
        let car = &a.vehicle().car;
        Some([car.x, car.y])
    }
}
pub(crate) struct Follow {
    pub subject: Subject,
    pub point: [f64; 2],
    pub velocity: [f64; 2],
    pub target: Option<[f64; 2]>,
}
impl Watch {
    pub fn step(
        &mut self,
        zoom: &mut State,
        epoch: u32,
        follow: Follow,
        dt: f64,
        world: &impl Ground,
        floor: impl Fn(f64, f64) -> Option<f64>,
    ) -> Result<(), Error> {
        let Follow {
            subject,
            point: player,
            velocity,
            target,
        } = follow;
        self.target = target;
        if target.is_some() {
            self.platform.get_or_insert(player);
        }
        let missing = std::cell::Cell::new(None);
        let sample = |x, y| {
            if world.ready(x, y) {
                true
            } else {
                missing.set(Some([x, y]));
                false
            }
        };
        let motion = target.map_or([player, velocity], |p| [p, [0.; 2]]);
        let result = zoom.advance_waiting(
            epoch,
            subject,
            motion,
            dt,
            |x, y| sample(x, y).then(|| world.terrain_height(x, y)),
            |x, y| {
                if target.is_some() {
                    sample(x, y).then(|| sop_core::support::guess(world, x, y).1)
                } else {
                    floor(x, y).or_else(|| {
                        missing.set(Some([x, y]));
                        None
                    })
                }
            },
        );
        self.missing = missing.get();
        if result? && target.is_none() {
            self.platform = None;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    struct Street(bool);
    impl Ground for Street {
        fn ready(&self, x: f64, _: f64) -> bool {
            self.0 || x < 250.
        }
        fn height(&self, _: f64, _: f64) -> f64 {
            30.
        }
        fn terrain_height(&self, _: f64, _: f64) -> f64 {
            20.
        }
        fn solid(&self, _: f64, _: f64) -> bool {
            false
        }
        fn each_level(&self, _: f64, _: f64, f: &mut dyn FnMut(i32, f64)) {
            f(1, 21.);
        }
    }
    #[test]
    fn unavailable_approach_is_atomic_then_cut_pan_and_return_keep_original_stop() {
        let mut zoom = State::default();
        let mut watch = Watch::default();
        let platform = [0., 0.];
        let follow = |target| Follow {
            subject: Subject::Foot,
            point: platform,
            velocity: [0.; 2],
            target,
        };
        zoom.advance_scene(1, Subject::Foot, platform, [0.; 2], 0.1, |_, _| Some(30.))
            .unwrap();
        let actor = Some([400., 0.]);
        assert!(
            watch
                .step(&mut zoom, 1, follow(actor), 0.1, &Street(false), |_, _| {
                    None
                })
                .is_err()
        );
        assert_eq!(zoom.viewpoint(1).unwrap().0, platform);
        assert_eq!(watch.missing, actor);
        watch
            .step(&mut zoom, 1, follow(actor), 0.1, &Street(true), |_, _| None)
            .unwrap();
        assert_eq!(zoom.viewpoint(1).unwrap().0, [400., 0.]);
        assert_eq!(zoom.view_ground(1), Some(20.3));
        assert_eq!(watch.missing, None);
        watch
            .step(
                &mut zoom,
                1,
                follow(Some([150., 0.])),
                0.1,
                &Street(true),
                |_, _| None,
            )
            .unwrap();
        assert_eq!(zoom.viewpoint(1).unwrap().0, [300., 0.]);
        assert_eq!(watch.platform, Some(platform));
        let returning = Follow {
            velocity: [10., 0.],
            ..follow(None)
        };
        watch
            .step(&mut zoom, 1, returning, 0.1, &Street(true), |_, _| {
                Some(30.)
            })
            .unwrap();
        assert_eq!(zoom.viewpoint(1).unwrap().0, [3., 0.]);
        assert_eq!(zoom.view_ground(1), Some(23.));
        assert_eq!(watch.platform, None);
    }
    #[test]
    fn short_approach_retains_platform_until_camera_is_within_five_metres() {
        let mut zoom = State::default();
        let mut watch = Watch::default();
        zoom.advance_scene(1, Subject::Foot, [0.; 2], [0.; 2], 0.1, |_, _| Some(20.))
            .unwrap();
        for (x, dt, expected) in [
            (Some(50.), 0.05, true),
            (None, 0.125, true),
            (None, 0.01, false),
        ] {
            let follow = Follow {
                subject: Subject::Foot,
                point: [0.; 2],
                velocity: [0.; 2],
                target: x.map(|x| [x, 0.]),
            };
            watch
                .step(&mut zoom, 1, follow, dt, &Street(true), |_, _| Some(20.))
                .unwrap();
            assert_eq!(watch.platform.is_some(), expected);
        }
    }
}
