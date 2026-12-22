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
            owner.city_kind() == Some(game.car.kind()),
            "controlled body kind mismatch"
        );
        let source_look = if game.car.two_wheel().is_some() {
            ensure!(
                owner.controls(game, Key::City(id)),
                "SELF cycle not controlled"
            );
            let rider = game.car.cycle_rider().context("SELF rider Look absent")?;
            ensure!(rider.seed.is_none(), "SELF must not inherit NPC rider seed");
            rider.look
        } else {
            ensure!(
                (supported_four_wheel(&game.car)||(sop_core::traffic::CityVehicle::supported_bus_body(&game.car)||sop_core::traffic::CityVehicle::supported_ambulance_body(&game.car)||sop_core::traffic::CityVehicle::supported_fire_body(&game.car)||sop_core::traffic::CityVehicle::supported_police_body(&game.car)||sop_core::traffic::CityVehicle::supported_heavy_road_body(&game.car))),
                "controlled four-wheel body unsupported"
            );
            let profile = game.car.four_wheel().unwrap();
            let actual = sop_core::vehicle::profile(
                profile.class,
                profile.variant.as_ref().map(|v| v.name.as_str()),
            )
            .context("actual controlled variant absent from source catalogue")?;
            ensure!(
                actual.variant == profile.variant,
                "actual controlled variant identity mismatch"
            );
            // Car SELF continues its original foreground controller/wardrobe.
            owner
                .controlled_look()
                .context("genuine controlled SELF appearance absent")?
        };
        let [r, g, b] =
            HatchAppearance::from_hex(owner.city_paint().context("actual city paint absent")?, 0)?
                .linear;
        Ok(Self {
            id,
            paint: [r, g, b, 1.],
            source_look,
            look: AvatarLook::from_hex(source_look.hex, source_look.sleeves)?,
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
    original_present: bool,
    original_omitted: bool,
}
impl<'a> BodyContext<'a> {
    pub fn from_owner(
        game: &'a Game,
        owner: &'a NativePlayerVehicle,
        appearance: Option<ControlledAppearance>,
        held_parked: Option<(Key, Transform)>,
    ) -> Result<Self> {
        let (hatch, support) = owner.original_storage(game);
        let original_present = owner.original_present();
        let original_omitted = owner.original_omitted();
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
        let held = if original_omitted {
            ensure!(held.is_none(), "omitted original cannot have a held body pose");
            None
        } else if original_present {
            held
        } else {
            Some(
                owner
                    .retired_original_pose()
                    .context("actual retired original pose absent")?,
            )
        };
        if let Some(id) = owner.city_id() {
            ensure!(
                owner.city_kind() == Some(game.car.kind())
                    && (game.car.two_wheel().is_some() || (supported_four_wheel(&game.car)||(sop_core::traffic::CityVehicle::supported_bus_body(&game.car)||sop_core::traffic::CityVehicle::supported_ambulance_body(&game.car)||sop_core::traffic::CityVehicle::supported_fire_body(&game.car)||sop_core::traffic::CityVehicle::supported_police_body(&game.car)||sop_core::traffic::CityVehicle::supported_heavy_road_body(&game.car)))),
                "unsupported controlled body role"
            );
            let a = appearance.context("cold SELF appearance absent")?;
            ensure!(a.id == id, "SELF appearance lease mismatch");
            if game.car.two_wheel().is_some() {
                let rider = game.car.cycle_rider().context("actual SELF rider absent")?;
                ensure!(
                    owner.controls(game, Key::City(id))
                        && a.source_look == rider.look
                        && rider.seed.is_none(),
                    "SELF appearance/lease/Look mismatch"
                );
            } else {
                ensure!(
                    owner.controlled_look() == Some(a.source_look),
                    "controlled SELF appearance changed"
                );
            }
        }
        Ok(Self {
            game,
            owner,
            hatch,
            support,
            appearance,
            held,
            original_present,
            original_omitted,
        })
    }
    pub fn extract(&self, world: &impl Ground, night: bool) -> Result<BodyFrame> {
        let extract_held=if self.owner.original_paint().is_some()&&sop_core::vehicle::matches_car(self.hatch){presentation::try_extract_with_source_hatch_poses}else{presentation::try_extract_with_body_poses};
        let Some(id) = self.owner.city_id() else {
            // Only a direct car_transform success is the driven body's actual
            // pose; a held/retired fallback is never published as authenticated.
            let mut controlled = None;
            let frame = if self.original_omitted {
                presentation::try_extract_without_hatch(self.game, None, world)
                    .map_err(|e| anyhow::anyhow!("Source omitted original foreground: {e:?}"))?
            } else if !self.original_present {
                let mut frame=extract_held(
                    self.game,
                    self.hatch,
                    self.support,
                    self.held.context("actual retired pose absent")?,
                    None,
                    world,
                )
                .map_err(|e| anyhow::anyhow!("retired original foreground: {e:?}"))?;
                frame.actors[1].visible=false;frame
            } else {
                match presentation::try_extract(self.game, world) {
                    Ok(frame) => {
                        // actors[1] is the exact car_transform the Hatch draws.
                        if self.game.driving {
                            controlled = Some(frame.actors[1].transform);
                        }
                        frame
                    }
                    Err(presentation::ExtractError::Unready) if self.held.is_some() => {
                        extract_held(
                            self.game,
                            self.hatch,
                            self.support,
                            self.held.unwrap(),
                            None,
                            world,
                        )
                        .map_err(|e| anyhow::anyhow!("held original hatch after dismount: {e:?}"))?
                    }
                    Err(e) => anyhow::bail!("ordinary foreground pose: {e:?}"),
                }
            };
            return Ok(BodyFrame {
                detailed_view: frame.view != sop_core::play::View::Overhead,
                frame,
                hatch: HatchInput::from_game(self.game, night).with_source_paint(self.owner.original_paint())?,
                cycle: None,
                city_four_wheel: None,
                bus_seat:None,no_source_driver:false,
                controlled,
            });
        };
        let pose = if self.original_omitted {
            None
        } else if !self.original_present {
            Some(self.held.context("actual retired pose absent")?)
        } else {
            Some(match presentation::car_transform(self.hatch, self.support, world) {
                Ok(p) => p,
                Err(presentation::ExtractError::Unready) => self
                    .held
                    .context("unresident parked hatch needs its genuine retained transform")?,
                Err(e) => anyhow::bail!("invalid parked hatch pose: {e:?}"),
            })
        };
        let active = presentation::car_transform(&self.game.car, &self.game.car_support, world)
            .map_err(|e| anyhow::anyhow!("actual controlled body pose: {e:?}"))?;
        let source_original=self.owner.original_paint().is_some()&&sop_core::vehicle::matches_car(self.hatch);
        let extract = if source_original {
            presentation::try_extract_with_source_hatch_poses
        } else if self.original_present {
            presentation::try_extract_with_body_poses
        } else {
            presentation::try_extract_with_retired_hatch
        };
        let mut frame = if self.original_omitted {
            presentation::try_extract_without_hatch(self.game, Some(active), world)
        } else { extract(
            self.game,
            self.hatch,
            self.support,
            pose.context("actual original pose absent")?,
            Some(active),
            world,
        ) }
        .map_err(|e| anyhow::anyhow!("explicit foreground pose: {e:?}"))?;
        if !self.original_present{frame.actors[1].visible=false;}
        // The one controlled-body car_transform of this extraction: the same
        // value city_four_wheel.transform and the mounted SELF frame carry.
        let controlled = self.game.driving.then_some(active);
        let c = &self.game.car;
        if sop_core::traffic::CityVehicle::supported_ambulance_body(c)||sop_core::traffic::CityVehicle::supported_fire_body(c) {
            frame.actors[0].visible &= !self.game.driving;
            return Ok(BodyFrame{detailed_view:frame.view!=sop_core::play::View::Overhead,frame,hatch:HatchInput::from_body(self.hatch,false,night).with_source_paint(self.owner.original_paint())?,cycle:None,city_four_wheel:None,bus_seat:None,no_source_driver:true,controlled});
        }
        if sop_core::traffic::CityVehicle::supported_bus_body(c)||sop_core::traffic::CityVehicle::supported_police_body(c)||sop_core::traffic::CityVehicle::supported_heavy_road_body(c) {
            return Ok(BodyFrame{detailed_view:frame.view!=sop_core::play::View::Overhead,frame,hatch:HatchInput::from_body(self.hatch,false,night).with_source_paint(self.owner.original_paint())?,cycle:None,city_four_wheel:None,bus_seat:None,no_source_driver:false,controlled});
        }
        if supported_four_wheel(c) {
            let role = match self.game.boarding.play {
                Some(sop_core::boarding::Play::In { .. }) => ControlledRole::Entering,
                Some(sop_core::boarding::Play::Out { .. }) => ControlledRole::Exiting,
                None if self.game.driving => ControlledRole::Seated,
                None => anyhow::bail!("city four-wheel target has no genuine player phase"),
            };
            let on = night && (self.game.driving || c.speed() >= 0.5);
            return Ok(BodyFrame {
                detailed_view: frame.view != sop_core::play::View::Overhead,
                frame,
                hatch: HatchInput::from_body(self.hatch, false, night).with_source_paint(self.owner.original_paint())?,
                cycle: None,
                bus_seat:None,no_source_driver:false,
                city_four_wheel: Some(ControlledFourWheel {
                    dents:sop_render::near_city_cars::dents::Dents::from_car(c),
                    external:c.external_motion,
                    accepted_phase: None,
                    id,
                    class: c.four_wheel().unwrap().class,
                    transform: active,
                    paint: self.appearance.unwrap().paint,
                    position: [c.x, c.y],
                    heading: c.h,
                    steering: c.steer,
                    occupied: self.game.driving,
                    forward_speed: c.vx * c.h.cos() + c.vy * c.h.sin(),
                    travel: c.travel,
                    doors: c.door.map_or([0.; 4], |d| [d[0], d[1], d[2], d[3]]),
                    lamps: if c.burnt==Some(true){128}else{0}+u32::from(c.damage_state().map_or(0, |d| d.broken()))
                        + if on { 16 } else { 0 }
                        + if c.braking && self.game.driving {
                            64
                        } else if on {
                            32
                        } else {
                            0
                        },
                    role,
                }),
                controlled,
            });
        }
        // Cycle SELF is emitted by its detailed controller or actual Look/VAT bank.
        frame.actors[0].visible = false;
        let ride = c
            .cycle_animation()
            .context("actual driven SELF clock unprepared")?;
        ensure!(
            c.kind() == sop_core::driving::VehicleKind::TwoWheel(ride.kind),
            "SELF body/ride kind mismatch"
        );
        let mounted = MountedSelf {
            shared:None,
            id,
            frame: frame.actors[0].transform,
            ride,
            phase: c.cycle_crank_phase(),
            courier: c.courier,
            appearance: self.appearance.unwrap(),
            braking: c.braking,
            wheels:c.external_cycle_wheels(),
        };
        Ok(BodyFrame {
            detailed_view: frame.view != sop_core::play::View::Overhead,
            frame,
            hatch: HatchInput::from_body(self.hatch, false, night).with_source_paint(self.owner.original_paint())?,
            cycle: Some(mounted),
            city_four_wheel: None,
            bus_seat:None,no_source_driver:false,
            controlled,
        })
    }
}
#[derive(Clone, Copy)]
pub struct MountedSelf {
    pub shared:Option<sop_render::city_cycles::SharedBike>,
    pub id: CityActorId,
    pub frame: Transform,
    pub ride: Ride,
    phase: f64,
    courier: Option<sop_core::driving::cycle::bags::BagColour>,
    appearance: ControlledAppearance,
    braking: bool,
    wheels:Option<sop_core::driving::CycleWheels>,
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
        self.cycle_instance_with_policy(street, street, night)
    }
    pub fn cycle_instance_with_policy(
        self,
        street: bool,
        life_size: bool,
        night: bool,
    ) -> Result<CycleInstance> {
        let size = if life_size { 1. } else { 1.35 };
        Ok(CycleInstance {
            registration:sop_render::hatch::registration_number([self.frame.origin[0],self.frame.origin[1]]),
            shared:self.shared,stand:None,
            wheels:self.wheels,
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
                    sop_core::driving::cycle::pedal_matrices(
                        self.frame.render_matrix_f64(),
                        self.phase,
                        f64::from(size),self.ride.foot_down,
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
    pub detailed_view: bool,
    pub no_source_driver:bool,
    pub frame: ForegroundFrame,
    pub hatch: HatchInput,
    pub cycle: Option<MountedSelf>,
    pub city_four_wheel: Option<ControlledFourWheel>,
    pub bus_seat:Option<sop_world::models::avatar::AvatarSeat>,
    /// The driven body's authenticated car_transform from this extraction
    /// (None when not driving, or when only a held/retired pose was drawn).
    pub controlled: Option<Transform>,
}
impl BodyFrame {
    /// Source walker.fig.self follows the model selection, independent
    /// of the lens. A metro journey temporarily replaces the player view.
    pub fn select_player_model(&mut self, above: bool, underway: bool) {
        self.detailed_view = !underway && (self.frame.view != sop_core::play::View::Overhead || above);
    }
    /// A hidden walker has no independent standing figure in a passenger
    /// cabin. Drivers and mounted riders instead use their actual seat pose.
    pub fn detailed_subject(&self, game: &Game) -> bool {
        game.driving || self.frame.actors[0].visible
    }
    /// No Original stock/body exists while the ordinary start menu holds its
    /// cold target. Keep the hidden fixed model slot, never a provisional pose.
    pub fn unpublished_start(game: &Game, ground: &impl Ground) -> Result<Self> {
        ensure!(game.paused && !game.driving && game.boarding.play.is_none(),
            "unpublished SELF preview must stay paused on foot");
        ensure!(ground.ready(game.walker.x,game.walker.y), "unpublished SELF ground preparing");
        let frame = presentation::try_extract_without_hatch(game, None, ground)
            .map_err(|e| anyhow::anyhow!("unpublished SELF support: {e:?}"))?;
        Ok(Self { detailed_view: game.view != sop_core::play::View::Overhead, frame, hatch: HatchInput::from_game(game, false), cycle: None,
            city_four_wheel: None, bus_seat: None, no_source_driver: false, controlled: None })
    }
}
fn supported_four_wheel(c: &Car) -> bool {sop_core::traffic::CityVehicle::supported_player_four_wheel(c)}

#[derive(Clone, Copy, Debug, serde::Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ControlledRole {
    Entering,
    Seated,
    Exiting,
}
#[derive(Clone, Copy)]
pub struct ControlledFourWheel {
    pub accepted_phase: Option<f64>,
    pub dents:sop_render::near_city_cars::dents::Dents,
    pub external:Option<sop_core::driving::ExternalMotion>,
    pub id: CityActorId,
    pub class: sop_core::vehicle::FourWheelClass,
    pub transform: Transform,
    pub paint: [f32; 4],
    pub lamps: u32,
    pub position: [f64; 2],
    pub heading: f64,
    pub steering: f64,
    pub occupied: bool,
    pub forward_speed: f64,
    pub travel: [f64; 4],
    pub doors: [f32; 4],
    pub role: ControlledRole,
}
impl ControlledFourWheel {
    pub fn driven_input(self) -> sop_render::near_city_cars::player::DrivenInput {
        sop_render::near_city_cars::player::DrivenInput {
            dents:self.dents,            external:self.external,
            occupied: self.occupied,
            seated: matches!(self.role, ControlledRole::Seated),
            forward_speed: self.forward_speed,
            id: self.id,
            class: self.class,
            model: self.transform.render_matrix_f64(),
            paint: self.paint,
            lamps: self.lamps,
            position: self.position,
            heading: self.heading,
            steering: self.steering,
            travel: self.travel,
            doors: self.doors,
        }
    }
}
pub struct VisualInput<'a> {
    pub camera: sop_core::Camera,
    pub dt: f64,
    pub bodies: &'a BodyFrame,
}

#[cfg(test)]
mod tests {
    use super::*;
    use sop_core::vehicle::{self, FourWheelClass};
    #[test]
    fn source_scope_keeps_actual_base_van_and_existing_sedan_variants() {
        let car = |class, name| {
            Car::from_profile(vehicle::profile(class, name).unwrap(), 0., 0., 0.).unwrap()
        };
        assert!(supported_four_wheel(&car(FourWheelClass::Van, None)));
        assert!(supported_four_wheel(&car(
            FourWheelClass::Sedan,
            Some("Schade|Avanta|1.4 T")
        )));
        assert!(supported_four_wheel(&car(FourWheelClass::Sedan, None)));
        assert!(supported_four_wheel(&car(
            FourWheelClass::Sedan,
            Some("Schade|Avanta|1.9 D")
        )));
        assert!(!supported_four_wheel(&car(FourWheelClass::Suv, None)));
        for p in vehicle::profiles().filter(|p| p.class == FourWheelClass::Suv) {
            let allowed = p.body_style == sop_core::vehicle::BodyStyle::Default
                && p.variant.is_some();
            assert_eq!(
                supported_four_wheel(&Car::from_profile(p, 0., 0., 0.).unwrap()),
                allowed
            );
        }
        for p in vehicle::profiles().filter(|p| p.class == FourWheelClass::Estate) {
            let allowed = p.body_style == sop_core::vehicle::BodyStyle::Default
                && p.variant.is_some();
            assert_eq!(
                supported_four_wheel(&Car::from_profile(p, 0., 0., 0.).unwrap()),
                allowed
            );
        }
        for p in vehicle::profiles().filter(|p| p.class == FourWheelClass::Coupe) {
            let allowed = p.body_style == sop_core::vehicle::BodyStyle::Default
                && p.variant.is_some();
            assert_eq!(
                supported_four_wheel(&Car::from_profile(p, 0., 0., 0.).unwrap()),
                allowed
            );
        }
        for p in vehicle::profiles().filter(|p| p.class == FourWheelClass::Pickup) {
            let allowed = p.body_style == sop_core::vehicle::BodyStyle::Default
                && p.variant.is_some();
            assert_eq!(
                supported_four_wheel(&Car::from_profile(p, 0., 0., 0.).unwrap()),
                allowed
            );
        }
        assert!(supported_four_wheel(&Car::new(0., 0., 0.))); // Accepted explicit Native base Hatch.
        for p in vehicle::profiles().filter(|p| p.class == FourWheelClass::Taxi) {
            let allowed = p.body_style == sop_core::vehicle::BodyStyle::Default
                && p.variant.is_some();
            assert_eq!(
                supported_four_wheel(&Car::from_profile(p, 0., 0., 0.).unwrap()),
                allowed
            );
        }
        let vans: Vec<_> = vehicle::profiles()
            .filter(|p| p.class == FourWheelClass::Van)
            .collect();
        assert_eq!(vans.len(), 1);
        assert!(
            vans[0].variant.is_none(),
            "source Van has no VARIANTS entry"
        );
    }
}
