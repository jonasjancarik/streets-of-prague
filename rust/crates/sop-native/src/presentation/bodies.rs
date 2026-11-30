//! Explicit native body identity. Main resolves genuine owners and advances
//! Core's driven rider clock; this adapter only copies ready picture inputs.
use super::HatchInput;
use crate::{native_motion::Key, native_player_vehicle::NativePlayerVehicle};
use anyhow::{Context, Result, ensure};
use sop_core::{
    city_identity::CityActorId,
    crowd::Look,
    driving::{Car, cycle::Ride},
    play::{Game, Ground},
    presentation::{self, ForegroundFrame, Transform},
    support::Support,
};
use sop_render::{city_cycles::CycleInstance, hatch::HatchAppearance, simple_people};
use sop_world::models::{
    ActionSample, Model,
    avatar::{AvatarAction, AvatarLook},
    cycles::{Detail, Key as CycleKey},
};

/// Cold, same-lease appearance. Parsing sRGB/Look never happens on a frame.
#[derive(Clone, Copy)]
pub struct ControlledAppearance {
    id: CityActorId,
    paint: [f32; 4],
    source_look: Look,
    look: AvatarLook,
}
impl ControlledAppearance {
    pub fn from_owner(game: &Game, owner: &NativePlayerVehicle) -> Result<Self> {
        let id = owner
            .city_id()
            .context("SELF cycle requires actual city owner")?;
        ensure!(
            owner.controls(game, Key::City(id)) && game.car.two_wheel().is_some(),
            "SELF appearance requires actual controlled cycle"
        );
        let rider = game.car.cycle_rider().context("SELF rider Look absent")?;
        ensure!(rider.seed.is_none(), "SELF must not inherit NPC rider seed");
        let [r, g, b] =
            HatchAppearance::from_hex(owner.city_paint().context("actual city paint absent")?, 0)?
                .linear;
        Ok(Self {
            id,
            paint: [r, g, b, 1.],
            source_look: rider.look,
            look: AvatarLook::from_hex(rider.look.hex, rider.look.sleeves)?,
        })
    }
}
pub struct BodyContext<'a> {
    game: &'a Game,
    owner: &'a NativePlayerVehicle,
    hatch: &'a Car,
    support: &'a Support,
    appearance: Option<ControlledAppearance>,
    held: Option<Transform>,
}
impl<'a> BodyContext<'a> {
    pub fn from_owner(
        game: &'a Game,
        owner: &'a NativePlayerVehicle,
        appearance: Option<ControlledAppearance>,
        held_parked: Option<(Key, Transform)>,
    ) -> Result<Self> {
        let (hatch, support) = owner
            .body(game, Key::Foreground)
            .context("original hatch owner absent")?;
        let held = held_parked
            .map(|(key, pose)| {
                ensure!(
                    key == Key::Foreground,
                    "held hatch pose belongs to different body"
                );
                ensure!(
                    pose.origin
                        .into_iter()
                        .chain(pose.axes.into_iter().flatten())
                        .all(f64::is_finite),
                    "nonfinite held hatch pose"
                );
                Ok(pose)
            })
            .transpose()?;
        if let Some(id) = owner.city_id() {
            ensure!(
                owner.controls(game, Key::City(id)) && game.car.two_wheel().is_some(),
                "unsupported controlled body role"
            );
            let a = appearance.context("cold SELF appearance absent")?;
            let rider = game.car.cycle_rider().context("actual SELF rider absent")?;
            ensure!(
                a.id == id && a.source_look == rider.look && rider.seed.is_none(),
                "SELF appearance/lease/Look mismatch"
            );
        }
        Ok(Self {
            game,
            owner,
            hatch,
            support,
            appearance,
            held,
        })
    }
    pub fn extract(&self, world: &impl Ground, night: bool) -> Result<BodyFrame> {
        let Some(id) = self.owner.city_id() else {
            let frame = match presentation::try_extract(self.game, world) {
                Ok(frame) => frame,
                Err(presentation::ExtractError::Unready) if self.held.is_some() => {
                    presentation::try_extract_with_hatch_pose(
                        self.game,
                        self.hatch,
                        self.support,
                        self.held.unwrap(),
                        world,
                    )
                    .map_err(|e| anyhow::anyhow!("held original hatch after dismount: {e:?}"))?
                }
                Err(e) => anyhow::bail!("ordinary foreground pose: {e:?}"),
            };
            return Ok(BodyFrame {
                frame,
                hatch: HatchInput::from_game(self.game, night),
                cycle: None,
            });
        };
        let pose = match presentation::car_transform(self.hatch, self.support, world) {
            Ok(p) => p,
            Err(presentation::ExtractError::Unready) => self
                .held
                .context("unresident parked hatch needs its genuine retained transform")?,
            Err(e) => anyhow::bail!("invalid parked hatch pose: {e:?}"),
        };
        let mut frame = presentation::try_extract_with_hatch_pose(
            self.game,
            self.hatch,
            self.support,
            pose,
            world,
        )
        .map_err(|e| anyhow::anyhow!("explicit foreground pose: {e:?}"))?;
        // SELF is emitted by its detailed controller or actual Look/VAT bank.
        frame.actors[0].visible = false;
        let c = &self.game.car;
        let ride = c
            .cycle_animation()
            .context("actual driven SELF clock unprepared")?;
        ensure!(
            c.kind() == sop_core::driving::VehicleKind::TwoWheel(ride.kind),
            "SELF body/ride kind mismatch"
        );
        let mounted = MountedSelf {
            id,
            frame: frame.actors[0].transform,
            ride,
            phase: c.cycle_crank_phase(),
            courier: c.courier,
            appearance: self.appearance.unwrap(),
            braking: c.braking,
        };
        Ok(BodyFrame {
            frame,
            hatch: HatchInput::from_body(self.hatch, false, night),
            cycle: Some(mounted),
        })
    }
}
#[derive(Clone, Copy)]
pub struct MountedSelf {
    pub id: CityActorId,
    pub frame: Transform,
    pub ride: Ride,
    phase: f64,
    courier: Option<sop_core::driving::CourierColour>,
    appearance: ControlledAppearance,
    braking: bool,
}
impl MountedSelf {
    pub fn action(self) -> AvatarAction<'static> {
        AvatarAction {
            name: self.ride.name(),
            time: self.ride.time,
            from: None,
            from_time: 0.,
            from_weight: 0.,
            looped: true,
            from_looped: false,
            blend: false,
            gait: 0.,
            phase: 0.,
            foot_down: self.ride.foot_down,
        }
    }
    pub fn cycle_instance(self, street: bool, night: bool) -> Result<CycleInstance> {
        let size = if street { 1. } else { 1.35 };
        Ok(CycleInstance {
            id: self.id,
            key: CycleKey {
                kind: self.ride.kind,
                courier: self.courier,
                detail: if street {
                    Detail::Fitted
                } else {
                    Detail::Overhead
                },
            },
            frame: self.frame.render_matrix(),
            paint: self.appearance.paint,
            lamps: if night { 16 } else { 0 }
                + if self.braking {
                    64
                } else if night {
                    32
                } else {
                    0
                },
            figure_size: size,
            cranks: if street && self.ride.kind == sop_core::two_wheel::Kind::Bike {
                Some(
                    sop_core::driving::cycle::crank_matrices(
                        self.frame.render_matrix_f64(),
                        self.phase,
                        f64::from(size),
                    )
                    .map_err(|e| anyhow::anyhow!("actual SELF crank packet: {e:?}"))?,
                )
            } else {
                None
            },
        })
    }
    pub fn simple_instance(self, model: &Model, street: bool) -> Result<simple_people::Instance> {
        Ok(simple_people::Instance {
            id: self.id,
            frame: self.frame.render_matrix(),
            look: self.appearance.look,
            figure_size: if street { 1. } else { 1.35 },
            sample: model.action_sample(ActionSample {
                clip: self.ride.name(),
                time: self.ride.time,
                from: None,
                from_time: 0.,
                weight: 0.,
            })?,
        })
    }
}
#[derive(Clone, Copy)]
pub struct BodyFrame {
    pub frame: ForegroundFrame,
    pub hatch: HatchInput,
    pub cycle: Option<MountedSelf>,
}
pub struct VisualInput<'a> {
    pub camera: sop_core::Camera,
    pub dt: f64,
    pub bodies: &'a BodyFrame,
}
