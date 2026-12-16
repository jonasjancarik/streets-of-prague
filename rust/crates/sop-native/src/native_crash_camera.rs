//! Source TileWorld.sightBlocked for crash shots. This is a read-only
//! presentation query. Unknown tile, fence or rim evidence blocks the angle.
use crate::{App, GroundView};
use sop_core::{crash_camera::Sight, physical::RimError, play::Ground, support::Support};
use sop_world::rims::RimWorld;

struct Ray<'a, G> {
    world: &'a G,
    support: &'a Support,
    deck: i32,
    trunk: &'a dyn Fn(f64, f64) -> bool,
}
pub(super) struct RimView<'a, G>(pub(super) &'a G);
impl<G: Ground> RimWorld for RimView<'_, G> {
    fn level_at(&mut self, x: f64, y: f64, l: i32) -> Result<f64, RimError> {
        if !self.0.ready(x, y) {
            return Err(RimError::Unready);
        }
        Ok(self.0.raw_level_height(x, y, l))
    }
    fn cell_at(&mut self, x: f64, y: f64, l: i32, z: f64) -> Result<u8, RimError> {
        if !self.0.ready(x, y) {
            return Err(RimError::Unready);
        }
        Ok(self.0.cell_at(x, y, l, z))
    }
    fn below_height(&mut self, x: f64, y: f64, z: f64) -> Result<f64, RimError> {
        Ok(sop_core::support::below(self.0, x, y, z).height)
    }
    fn rooftop_at(&mut self, x: f64, y: f64) -> Result<f64, RimError> {
        Ok(self.0.rooftop_at(x, y))
    }
}
impl<G: Ground> Sight for Ray<'_, G> {
    fn floor(&self, x: f64, y: f64) -> f64 {
        if !self.world.ready(x, y) {
            return f64::NAN;
        }
        self.support.view(self.world).height(x, y)
    }
    fn blocked(&self, [ax, ay, az]: [f64; 3], [bx, by, bz]: [f64; 3]) -> bool {
        let n = ((bx - ax).hypot(by - ay) / 0.4).ceil().max(1.);
        if !n.is_finite() || n > 4096. {
            return true;
        }
        let w = self.world;
        for i in 1..=n as usize {
            let k = i as f64 / n;
            let x = ax + (bx - ax) * k;
            let y = ay + (by - ay) * k;
            let z = az + (bz - az) * k;
            if !w.ready(x, y) {
                return true;
            }
            let roof = w.rooftop_at(x, y);
            if roof.is_nan() || roof > z {
                return true;
            }
            let g = w.terrain_height(x, y);
            let Some(water) = w.water_at(x, y) else {
                return true;
            };
            if !g.is_finite()
                || (!water && (g > z - 0.2 || (w.walker_cell_at(x, y, 0, g) != 0 && g + 2.5 > z)))
            {
                return true;
            }
            if w.crowd_fence(x, y, 0.15, z - g, &|_, _| true)
                .unwrap_or(true)
            {
                return true;
            }
            if z < g + 8. && (self.trunk)(x, y) {
                return true;
            }
            let mut other = false;
            w.each_level(x, y, &mut |level, h| {
                if level != 0
                    && level != self.deck
                    && (!h.is_finite() || z > h - 1.2 - 0.2 && z < h + 1.)
                {
                    other = true;
                }
            });
            if other {
                return true;
            }
            if self.deck > 0
                && sop_world::rims::blocks_sight(&mut RimView(w), x, y, self.deck, az, z)
                    .unwrap_or(true)
            {
                return true;
            }
        }
        false
    }
}
/// Source main.ts and crashCam.ts use Math.random rather than the seeded
/// constructor stream. Scripted pictures retain a separate reproducible source.
pub(super) enum CameraRandom {
    Live {
        seed: std::hash::RandomState,
        draws: u64,
    },
    Scripted(sop_core::random::SessionRandom),
}
impl CameraRandom {
    pub(super) fn new(scripted: bool) -> Self {
        if scripted {
            Self::Scripted(Default::default())
        } else {
            Self::Live {
                seed: Default::default(),
                draws: 0,
            }
        }
    }
    pub(super) fn draw(&mut self) -> f64 {
        use std::hash::BuildHasher;
        match self {
            Self::Scripted(r) => r.draw(),
            Self::Live { seed, draws } => {
                let value = seed.hash_one(*draws);
                *draws = draws.checked_add(1).expect("camera draw count");
                (value >> 11) as f64 / (1u64 << 53) as f64
            }
        }
    }
}

pub(super) fn frame(
    camera: &mut sop_core::Camera,
    cam: &mut sop_core::crash_camera::CrashCamera,
    world: &GroundView<'_>,
    game: &sop_core::play::Game,
    key: u64,
    dt: f64,
    rng: &mut CameraRandom,
) {
    if !cam.pending_cut() {
        return;
    }
    let car = &game.car;
    let support = &game.car_support;
    let observation = sop_core::source_cutaway::Observation::tracked(
        world,
        [car.x, car.y],
        support,
        false,
        false,
    );
    if observation.is_none_or(|o| o.covered || o.buried) {
        cam.cancel_cut();
        return;
    }
    let deck = car
        .bridge()
        .and_then(|b| b.snapshot().overboard)
        .map(|o| o.level)
        .or_else(|| support.overboard.map(|o| o.level))
        .unwrap_or_else(|| support.level.unwrap_or(0).max(0));
    let ray = Ray {
        world,
        support,
        deck,
        trunk: &|x, y| world.sight_trunk(x, y),
    };
    cam.frame(key, car, dt, camera, &ray, || rng.draw());
}
impl App {
    pub(super) fn crash_step(&mut self, dt: f64) -> f64 {
        let live = self.audio_preferences.crash_slow_mo()
            && self.game.driving
            && self.render_life_size()
            && !self.options.scripted
            && !self.police.active()
            && !self.game.boarding.active();
        self.crash_camera.step(dt, live)
    }
    pub(super) fn notice_crash(&mut self, dt: f64) {
        if self.options.scripted {
            return;
        }
        let Some(mvp) = &self.mvp else { return };
        let world = GroundView::new(&mvp.world, self.streaming.as_ref());
        let key = self.car_key();
        let driven = self.game.driving.then_some((key, &self.game.car));
        self.crash_camera
            .notice(driven, dt, &self.game.car_support.view(&world));
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[derive(Default)]
    struct Street {
        water: bool,
        cell: bool,
        pier: bool,
        fence: bool,
        missing: bool,
        roof: bool,
    }
    impl Ground for Street {
        fn ready(&self, x: f64, _: f64) -> bool {
            !self.missing || x < 3.
        }
        fn height(&self, _: f64, _: f64) -> f64 {
            0.
        }
        fn water_at(&self, _: f64, _: f64) -> Option<bool> {
            Some(self.water)
        }
        fn solid(&self, x: f64, _: f64) -> bool {
            self.cell && x > 3.
        }
        fn cell_at(&self, x: f64, y: f64, _: i32, _: f64) -> u8 {
            u8::from(self.solid(x, y))
        }
        fn rooftop_at(&self, x: f64, _: f64) -> f64 {
            if self.roof && x > 3. {
                4.
            } else {
                f64::NEG_INFINITY
            }
        }
        fn each_level(&self, x: f64, _: f64, visit: &mut dyn FnMut(i32, f64)) {
            if self.pier && x > 3. {
                visit(2, 2.);
            }
        }
        fn crowd_fence(
            &self,
            x: f64,
            _: f64,
            r: f64,
            up: f64,
            _: &dyn Fn(i32, i32) -> bool,
        ) -> Result<bool, sop_core::network::NetworkError> {
            assert_eq!(r, 0.15);
            Ok(self.fence && x > 3. && up < 2.)
        }
    }
    #[test]
    fn sight_checks_loaded_ground_roofs_other_decks_fences_and_trunks() {
        let support = Support::default();
        let blocked = |world: &Street, h: f64, trunk: bool| {
            let ray = Ray {
                world,
                support: &support,
                deck: 0,
                trunk: &|x, _| trunk && x >= 3.,
            };
            ray.blocked([0., 0., h], [6., 0., h])
        };
        let open = Street::default();
        assert!(!blocked(&open, 1., false));
        assert!(blocked(&open, 0.1, false));
        assert!(blocked(&open, 7.99, true));
        assert!(!blocked(&open, 8., true));
        for w in [
            Street {
                cell: true,
                ..Default::default()
            },
            Street {
                roof: true,
                ..Default::default()
            },
            Street {
                pier: true,
                ..Default::default()
            },
            Street {
                fence: true,
                ..Default::default()
            },
            Street {
                missing: true,
                ..Default::default()
            },
        ] {
            assert!(blocked(&w, 1., false));
            assert_eq!(blocked(&w, 5., false), w.missing);
        }
        let water = Street {
            cell: true,
            water: true,
            ..Default::default()
        };
        assert!(!blocked(&water, 0.1, false));
    }
}
