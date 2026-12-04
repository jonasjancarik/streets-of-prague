//! One retained Source bailout request on the existing Walker/Scene authority.
use super::*;
use crate::native_physics::actors::{Key as ActorKey, Primitive, Snapshot as Body};
use sop_core::{
    driving::Controls,
    flight::PlayerOutcomes,
    network::{GraphBudget, GraphMemory},
    play::{Game, Ground},
    player::Walker,
    support::Support,
};
pub(crate) struct Request {
    pub epoch: u32,
    pub sequence: u64,
    pub dt: f64,
    pub controls: Controls,
    pub primitive: Primitive,
    pub canopy: bool,
}
pub(super) struct Frame {
    epoch: u32,
    sequence: u64,
    dt: f64,
    geometry: u64,
    controls: Controls,
    before: Walker,
    before_support: Support,
    after: Walker,
    support: Support,
    outcomes: PlayerOutcomes,
    body: Option<Body>,
    bank: Option<([f64; 2], i32)>,
    _memory: GraphMemory,
}
impl Frame {
    pub(super) fn target(&self) -> Option<[f64; 2]> {
        self.body.map(|_| [self.after.x, self.after.y])
    }
}
fn signature(w: &Walker) -> [f64; 10] {
    [
        w.x,
        w.y,
        w.h,
        w.z,
        w.vx,
        w.vy,
        w.down,
        w.perch,
        w.phase,
        w.base_scale,
    ]
}
fn absolute(w: &Walker, s: &Support) -> Result<f64> {
    w.flight
        .map(|f| f.height)
        .or_else(|| s.height.map(|h| h + w.visual_offset()))
        .filter(|h| h.is_finite())
        .context("actual bailout actor height")
}
fn body(w: &Walker, s: &Support, primitive: Primitive) -> Result<Body> {
    Ok(Body {
        key: ActorKey::Walker,
        primitive,
        matrix: glam::DMat4::from_rotation_translation(
            glam::DQuat::from_rotation_y(w.h),
            glam::DVec3::new(w.x, absolute(w, s)?, -w.y),
        )
        .to_cols_array_2d(),
        velocity: [0.; 3],
        angular_velocity: [0.; 3],
        mass: 0.,
    })
}
fn same_controls(a: Controls, b: Controls) -> bool {
    a.throttle == b.throttle
        && a.steer == b.steer
        && a.handbrake == b.handbrake
        && a.run == b.run
        && a.jump == b.jump
        && a.strafe == b.strafe
        && a.cap == b.cap
        && a.aim.map(|a| (a.h, a.mag)) == b.aim.map(|a| (a.h, a.mag))
}
impl State {
    pub(crate) fn prepare_flight(
        &mut self,
        game: &Game,
        world: &impl Ground,
        physics: &native_physics_main::State,
        budget: &GraphBudget,
        request: Request,
    ) -> Result<bool> {
        if !game.walker.flight.is_some_and(|f| f.helicopter) {
            anyhow::ensure!(
                self.flight.is_none(),
                "bailout actor changed during held credit"
            );
            return Ok(true);
        }
        let Request {
            epoch,
            sequence,
            dt,
            controls,
            primitive,
            canopy,
        } = request;
        let geometry = physics
            .player_air_geometry_revision()
            .context("actual bailout static owner")?;
        if self.flight.is_none() {
            let memory = match budget
                .reserve_memory(std::mem::size_of::<Frame>() + 2 * std::mem::size_of::<usize>())
            {
                Ok(m) => m,
                Err(sop_core::network::NetworkError::Limit(_)) => return Ok(false),
                Err(e) => return Err(e.into()),
            };
            self.flight = Some(Box::new(Frame {
                epoch,
                sequence,
                dt,
                geometry,
                controls,
                before: game.walker.clone(),
                before_support: game.walker_support.clone(),
                after: game.walker.clone(),
                support: game.walker_support.clone(),
                outcomes: Default::default(),
                body: None,
                bank: None,
                _memory: memory,
            }));
        }
        let f = self.flight.as_mut().unwrap();
        anyhow::ensure!(
            f.epoch == epoch
                && f.sequence == sequence
                && f.dt == dt
                && same_controls(f.controls, controls)
                && signature(&f.before) == signature(&game.walker)
                && f.before.flight == game.walker.flight
                && f.before_support.level == game.walker_support.level
                && f.before_support.height == game.walker_support.height,
            "same retained Source bailout credit"
        );
        if f.geometry == geometry && f.body.is_some() {
            return Ok(true);
        }
        let mut after = f.before.clone();
        let mut support = f.before_support.clone();
        let mut outcomes = match after.try_update_world(
            dt,
            controls,
            &mut support,
            world,
            |x, y| sop_core::play::foot_blocked(world, x, y),
            sop_core::flight::MotionOptions {
                figure_size: 1.,
                allow_deploy: canopy,
            },
        ) {
            Ok(o) => o,
            Err(point) => {
                self.interaction_needed = Some(point);
                return Ok(false);
            }
        };
        let from = body(&f.before, &f.before_support, primitive)?;
        let landing = outcomes.helicopter_landing;
        let mut to = body(&after, &support, primitive).or_else(|e| {
            if let Some(l) = landing {
                let mut candidate = from;
                candidate.matrix = glam::DMat4::from_rotation_translation(
                    glam::DQuat::from_rotation_y(after.h),
                    glam::DVec3::new(l.point[0], l.point[2], -l.point[1]),
                )
                .to_cols_array_2d();
                Ok(candidate)
            } else {
                Err(e)
            }
        })?;
        if let Some(l) = landing {
            to.matrix = glam::DMat4::from_rotation_translation(
                glam::DQuat::from_rotation_y(after.h),
                glam::DVec3::new(l.point[0], l.point[2], -l.point[1]),
            )
            .to_cols_array_2d();
        }
        let permit = (outcomes.landed && !outcomes.splash).then_some(to.matrix[3][1]);
        match physics.cast_flight_person(&from, &to, permit) {
            Ok(Some(hit)) => {
                let a = glam::DVec3::from_array(from.matrix[3][..3].try_into().unwrap());
                let b = glam::DVec3::from_array(to.matrix[3][..3].try_into().unwrap());
                let p = a.lerp(b, hit.fraction.max(0.));
                if let Some(l) = landing {
                    after.flight = Some(l.flight);
                    after.flight_pose = l.pose;
                    [after.vx, after.vy] = l.velocity;
                    after.animation = f.before.animation;
                    support = f.before_support.clone();
                    outcomes = Default::default();
                }
                after.x = p.x;
                after.y = -p.z;
                if let Some(mut flight) = after.flight {
                    flight.height = p.y;
                    after.flight = Some(flight);
                    let floor = sop_core::support::landing(world, after.x, after.y, flight.height);
                    if hit.normal[2] > 0.6
                        && flight.height - floor.height <= 0.3
                        && world.water_at(after.x, after.y) == Some(false)
                    {
                        outcomes = after
                            .land_flight_from_static(world, &mut support)
                            .map_err(|_| anyhow::anyhow!("actual bailout static landing"))?;
                    } else {
                        if hit.normal[2] > 0.6 {
                            flight.vz = 0.;
                            after.flight = Some(flight);
                        }
                        let ground = support.view(world).height(after.x, after.y);
                        after.z = flight.height - ground;
                        after.vx = 0.;
                        after.vy = 0.;
                    }
                }
                to = body(&after, &support, primitive)?;
            }
            Ok(None) => {}
            Err(sop_core::helicopter::Error::Waiting(p)) => {
                self.interaction_needed = Some(p);
                return Ok(false);
            }
            Err(e) => anyhow::bail!("actual bailout static sweep: {e:?}"),
        }
        if let Some(splash) = outcomes.helicopter_landing.filter(|l| l.water) {
            let origin = f
                .before
                .flight
                .context("actual helicopter bailout origin")?;
            let (point, level) = if let Some(bank) = f.bank {
                bank
            } else {
                let bank = sop_world::placement::nearest_helicopter_bank(
                    |x, y| {
                        Ok(
                            if world.ready(x, y) && world.water_at(x, y) == Some(false) {
                                world.base_cell(x, y)
                            } else {
                                255
                            },
                        )
                    },
                    splash.search[0],
                    splash.search[1],
                )?;
                let bank = if world.water_at(bank[0], bank[1]) == Some(false) {
                    (bank, 0)
                } else {
                    ([origin.from_x, origin.from_y], origin.deck)
                };
                f.bank = Some(bank);
                bank
            };
            if !world.ready(point[0], point[1]) {
                self.interaction_needed = Some(point);
                return Ok(false);
            }
            [after.x, after.y] = point;
            support.place(world, point[0], point[1], level);
            anyhow::ensure!(
                support.height.is_some_and(f64::is_finite),
                "actual Source dry-bank/fallback support"
            );
            // Source instantly places the SAME Walker at its chosen bank. The
            // preceding fall was cast above; this is not a 200m physical sweep.
            to = body(&after, &support, primitive)?;
        } else {
            to.matrix = from.matrix;
            let end = body(&after, &support, primitive)?;
            to.velocity = [
                (end.matrix[3][0] - from.matrix[3][0]) / dt,
                (end.matrix[3][1] - from.matrix[3][1]) / dt,
                (end.matrix[3][2] - from.matrix[3][2]) / dt,
            ];
            to.angular_velocity = [0., sop_core::network::turn_of(f.before.h, after.h) / dt, 0.];
        }
        outcomes.helicopter_landing = None;
        f.after = after;
        f.support = support;
        f.outcomes = outcomes;
        f.body = Some(to);
        f.geometry = geometry;
        self.interaction_needed = None;
        Ok(true)
    }
    pub(crate) fn flight_body(&self) -> Option<Body> {
        self.flight.as_ref().and_then(|f| f.body)
    }
    pub(crate) fn flight_geometry_current(&self, revision: u64) -> bool {
        self.flight
            .as_ref()
            .is_none_or(|f| f.geometry == revision && f.body.is_some())
    }
    pub(crate) fn commit_flight(
        &mut self,
        game: &mut Game,
        physics: &native_physics_main::State,
        epoch: u32,
        sequence: u64,
    ) -> Result<()> {
        let Some(f) = self.flight.as_ref() else {
            return Ok(());
        };
        anyhow::ensure!(
            f.epoch == epoch
                && f.sequence == sequence
                && signature(&f.before) == signature(&game.walker)
                && f.before.flight == game.walker.flight,
            "bailout same actual Walker before publication"
        );
        let expected = body(
            &f.after,
            &f.support,
            f.body.context("bailout requested body")?.primitive,
        )?;
        anyhow::ensure!(
            physics.flight_person_readback(&expected),
            "bailout actual same Scene body readback"
        );
        let f = self.flight.take().unwrap();
        game.walker = f.after;
        game.walker_support = f.support;
        game.player_outcomes = f.outcomes;
        Ok(())
    }
}
