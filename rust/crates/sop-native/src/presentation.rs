//! Host-owned retained evaluation. Shared extraction contains no asset/GPU state.
#[path = "presentation/bodies.rs"]
mod bodies;
use anyhow::{Context, Result};
#[allow(
    unused_imports,
    reason = "Additive host packet types; Main wiring is integration-owned"
)]
pub use bodies::{
    BodyContext, BodyFrame, ControlledAppearance, ControlledFourWheel, ControlledRole, VisualInput,
};
use sop_app::mvp::Mvp;
use sop_core::presentation::{ForegroundFrame, ModelId};
use sop_core::{
    Camera,
    play::{Game, Ground, View},
};
use sop_render::hatch::{HatchAppearance, HatchMotion, HatchPose};
use sop_render::{Renderer, actors::Pose};
use sop_world::models::avatar::{
    AvatarController, AvatarDrawPacket, AvatarSeat, AvatarVisualInput,
};
use sop_world::models::{ActionSample, BakedSample, BonePalette, PoseEvaluator};
pub struct CityBodyVisual<'a> {
    pub source: &'a sop_world::models::near_traffic::PreparedNearTraffic,
    pub packet: &'a sop_render::near_city_cars::player::DrivenInstance,
}
const IDENTITY: BonePalette = [[
    [1., 0., 0., 0.],
    [0., 1., 0., 0.],
    [0., 0., 1., 0.],
    [0., 0., 0., 1.],
]; 64];
/// Bags.back is a child of the source walker's unscaled body, not the avatar's
/// size-adjusted Figure mesh or detailed skeleton. The actual extracted root
/// already contains support, jump/fall offsets and the flight harness transform.
pub fn carried_bag_instance(
    game: &Game,
    carried: &sop_core::driving::cycle::bags::Carried,
    frame: &ForegroundFrame,
    actual_life_size: bool,
) -> Result<Option<sop_render::ground_bags::CarriedInstance>> {
    let actor = &frame.actors[0];
    let Some(colour) = carried.back().filter(|_| actor.visible && !game.driving) else {
        return Ok(None);
    };
    anyhow::ensure!(
        actor.model == ModelId::Avatar,
        "carried bag needs the actual walker root"
    );
    let scale = game.walker.base_scale / 1.35;
    anyhow::ensure!(
        scale.is_finite() && scale > 0.,
        "invalid source walker base scale"
    );
    let mut body = actor.transform.render_matrix_f64();
    body.x_axis /= scale;
    body.y_axis /= scale;
    body.z_axis /= scale;
    anyhow::ensure!(body.is_finite(), "nonfinite source walker body");
    body = crate::native_bag_placement::source_unit_matrix(body, actual_life_size)?;
    Ok(Some(sop_render::ground_bags::CarriedInstance {
        colour,
        model: body.as_mat4().to_cols_array_2d(),
    }))
}
pub struct ForegroundPoses {
    pub source_hatch:Option<(sop_core::city_identity::CityActorId,u32)>,
    pub transit_floor: Option<sop_world::models::funicular::Standing>,
    pub hidden_transit_avatar:bool,
    avatar: PoseEvaluator,
    car: PoseEvaluator,
    hatch: Option<HatchState>,
    detailed: Option<AvatarController>,
    /// Independent visual choices never consume the shared simulation stream.
    idle_random: sop_core::random::SessionRandom,
}
struct HatchState {
    motion: HatchMotion,
    evaluator: PoseEvaluator,
    appearance: HatchAppearance,
    pose: Option<HatchPose>,
    external:Option<sop_render::hatch::ExternalWheels>,
    dents:sop_render::near_city_cars::dents::Dents,
}
/// Copy logical inputs before extraction. Wheel phase does not derive from the
/// Physical render-origin shift, nor does it mutate the simulation Car.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct HatchInput {
    position: [f64; 2],
    heading: f64,
    steering: f64,
    travel: [f64; 4],
    lamps: u32,
    source_paint:Option<[f32;3]>,
    dents:sop_render::near_city_cars::dents::Dents,
    external:Option<sop_core::driving::ExternalMotion>,
}
impl HatchInput {
    pub fn with_source_paint(mut self,paint:Option<&str>)->Result<Self>{self.source_paint=paint.map(|p|HatchAppearance::from_hex(p,self.lamps).map(|p|p.linear)).transpose()?;Ok(self)}
    pub fn damage_picture(self)->sop_render::near_city_cars::dents::Dents{self.dents}
    /// Where the Original Hatch is and its lamp flags (Source CarPool.areaOf input).
    pub fn area_input(self) -> ([f64; 2], u32) {
        (self.position, self.lamps)
    }
    /// The same flags with the body's kind of area packed above them.
    pub fn with_packed_lamps(mut self, packed: u32) -> Result<Self> {
        let (flags, _) = sop_render::car_environment::frame::unpack_area(packed);
        anyhow::ensure!(
            packed < sop_render::car_environment::frame::PACKED_LIMIT && flags == self.lamps % sop_render::car_environment::frame::AREA_STEP,
            "Original Hatch area packing"
        );
        self.lamps = packed;
        Ok(self)
    }
    fn appearance(self,mvp:&Mvp)->Result<HatchAppearance>{Ok(match self.source_paint{Some(linear)=>HatchAppearance{linear,lamps:self.lamps},None=>HatchAppearance::from_hex(&mvp.car_paint,self.lamps)?})}

    pub fn from_game(game: &sop_core::play::Game, night: bool) -> Self {
        Self::from_body(&game.car, game.driving, night)
    }
    pub fn from_body(car: &sop_core::driving::Car, driven: bool, night: bool) -> Self {
        let on = car.burnt!=Some(true)&&night && (driven || car.speed() >= 0.5);
        Self {
            position: [car.x, car.y],
            heading: car.h,
            steering: car.steer,
            travel: car.travel,
            external:car.external_motion,source_paint:None,dents:sop_render::near_city_cars::dents::Dents::from_car(car),
            lamps: if car.burnt==Some(true){128}else{0}+u32::from(car.damage_state().map_or(0,|d|d.broken())) + if on { 16 } else { 0 }
                + if car.braking && driven {
                    64
                } else if on {
                    32
                } else {
                    0
                },
        }
    }
}
pub fn initial_hatch_picture(
    mvp: &Mvp,
    input: HatchInput,
    frame: ForegroundFrame,
) -> Result<(HatchPose,Option<sop_render::hatch::ExternalWheels>)> {
    let source = mvp
        .formed_hatch
        .as_ref()
        .context("formed CPU model absent")?;
    let mut motion = HatchMotion::new(&source.fittings, input.position)?;
    let wheels = if let Some(external)=input.external{motion.external(input.position,input.steering,external.wheel_rotation[0])?}else{motion.update(input.position, input.heading, input.steering, input.travel)?};
    let pose=HatchPose::new(
        frame.actors[1].transform.render_matrix(),
        input.appearance(mvp)?,
        frame.actors[1].animation.door_angles,
        wheels,
    )?;
    let external=input.external.map(|e|sop_render::hatch::ExternalWheels::from_readback(e.wheel_rotation.map(|r|r-motion.external_offset().unwrap_or(0.)),input.travel,e.wheel_steering)).transpose()?;
    Ok((pose,external))
}
impl ForegroundPoses {
    pub fn hatch_pose_status(&self) -> Option<serde_json::Value> {
        self.hatch.as_ref().and_then(|h|h.pose.map(|p|serde_json::json!({"roll":p.roll,"level":p.level,"shift":p.shift,"doors":p.doors,"paint":p.paint,"model":p.model,"external_wheels":h.external.map(|e|e.values),"cold_phase":h.motion.external_offset(),"dents":h.dents})))
    }
    pub fn hatch_registration(&self) -> Option<u32> {
        self.hatch.as_ref().map(|h| h.motion.registration())
    }
    pub fn new(mvp: &Mvp, input: HatchInput) -> Result<Self> {
        let mut poses = Self {
            source_hatch:None,
            transit_floor: None,
            hidden_transit_avatar:false,
            avatar: mvp.avatar.evaluator(),
            car: mvp.car.evaluator(),
            hatch: None,
            detailed: mvp
                .detailed_avatar
                .as_ref()
                .map(|p| p.controller(0, 0))
                .transpose()?,
            idle_random: Default::default(),
        };
        poses.reset_car(mvp, input)?;
        Ok(poses)
    }
    pub fn reset_car(&mut self, mvp: &Mvp, input: HatchInput) -> Result<()> {
        if let Some((source, controller)) = mvp.detailed_avatar.as_ref().zip(self.detailed.as_mut())
        {
            controller.release(&source.source)?;
        }
        self.hatch = mvp
            .formed_hatch
            .as_ref()
            .map(|source| -> Result<_> {
                Ok(HatchState {
                    motion: HatchMotion::new(&source.fittings, input.position)?,
                    evaluator: source.model.evaluator(),
                    appearance: HatchAppearance::from_hex(&mvp.car_paint, input.lamps)?,
                    pose: None,
                    external:None,dents:Default::default(),
                })
            })
            .transpose()?;
        Ok(())
    }
    pub fn retained_bytes(&self) -> usize {
        self.avatar.retained_bytes()
            + self.car.retained_bytes()
            + self
                .detailed
                .as_ref()
                .map_or(0, AvatarController::retained_bytes)
            + self.hatch.as_ref().map_or(0, |h| {
                std::mem::size_of::<HatchState>() + h.evaluator.retained_bytes()
            })
    }
    /// Start-screen Character (native_character_main): the SELF controller for
    /// the body that just replaced `Mvp.detailed_avatar` and the renderer's
    /// avatar. The old body's controller goes with it; this stays the one SELF
    /// controller, never a second mover.
    pub fn replace_detailed(&mut self, controller: AvatarController) {
        self.detailed = Some(controller);
    }
    pub fn avatar_packet(&self, mvp: &Mvp) -> Result<Option<AvatarDrawPacket>> {
        mvp.detailed_avatar
            .as_ref()
            .zip(self.detailed.as_ref())
            .map(|(p, c)| p.pose(c))
            .transpose()
    }
    pub fn detailed_status(&self) -> Option<serde_json::Value> {
        self.detailed.as_ref().map(|c| {
            let s = c.state();
            serde_json::json!({"root":s.root.to_cols_array(),"phase":s.phase,"speed":s.speed,"rest":s.rest,"phone":s.phone_visible,"idle_draws":self.idle_random.draws()})
        })
    }
    #[allow(
        dead_code,
        reason = "Compatibility entry for standalone probes; native supplies actual body context"
    )]
    pub fn update_detailed(
        &mut self,
        renderer: &mut Renderer,
        mvp: &Mvp,
        game: &Game,
        ground: &impl Ground,
        camera: Camera,
        dt: f64,
    ) -> Result<()> {
        self.update_detailed_body(renderer, mvp, game, ground, camera, dt, None, None)
    }
    pub fn update_detailed_with_bodies(
        &mut self,
        renderer: &mut Renderer,
        mvp: &Mvp,
        game: &Game,
        ground: &impl Ground,
        input: VisualInput<'_>,
    ) -> Result<()> {
        self.update_detailed_body(
            renderer,
            mvp,
            game,
            ground,
            input.camera,
            input.dt,
            Some(input.bodies),
            None,
        )
    }
    #[allow(
        dead_code,
        reason = "Additive host entry; Main integration is owned by root"
    )]
    pub fn update_detailed_with_city_body(
        &mut self,
        renderer: &mut Renderer,
        mvp: &Mvp,
        game: &Game,
        ground: &impl Ground,
        input: VisualInput<'_>,
        city: CityBodyVisual<'_>,
    ) -> Result<()> {
        self.update_detailed_body(
            renderer,
            mvp,
            game,
            ground,
            input.camera,
            input.dt,
            Some(input.bodies),
            Some(city),
        )
    }
    #[allow(
        clippy::too_many_arguments,
        reason = "Private common implementation preserves the old public entry and explicit body-context entry"
    )]
    fn update_detailed_body(
        &mut self,
        renderer: &mut Renderer,
        mvp: &Mvp,
        game: &Game,
        ground: &impl Ground,
        camera: Camera,
        dt: f64,
        bodies: Option<&BodyFrame>,
        city: Option<CityBodyVisual<'_>>,
    ) -> Result<()> {
        let Some(prepared) = &mvp.detailed_avatar else {
            return Ok(());
        };
        let controller = self
            .detailed
            .as_mut()
            .context("detailed controller absent")?;
        if self.hidden_transit_avatar {renderer.detailed_avatar_visible(false)?;controller.release(&prepared.source)?;return Ok(());}
        if game.view == View::Overhead {
            renderer.detailed_avatar_visible(false)?;
            controller.release(&prepared.source)?;
            return Ok(());
        }
        let frame = bodies.map_or_else(
            || sop_core::presentation::extract(game, ground),
            |b| b.frame,
        );
        let mounted = bodies.and_then(|b| b.cycle);
        let four_wheel = bodies.and_then(|b| b.city_four_wheel);
        let source_hatch=self.source_hatch.filter(|(id,_)|four_wheel.is_some_and(|b|b.id==*id)&&renderer.source_hatch_id()==Some(*id)&&mvp.formed_hatch.as_ref().is_some_and(|m|m.supports_car(&game.car)));
        if game.driving&&bodies.is_some_and(|b|b.no_source_driver){
            // Authentic procedural ambulance pages have no Source driver seat.
            // Retain SELF ownership/clock without drawing a fabricated cabin.
            renderer.detailed_avatar_visible(false)?;controller.release(&prepared.source)?;return Ok(());
        }
        if let Some(body) = four_wheel.filter(|_|source_hatch.is_none()) {
            let picture = city
                .as_ref()
                .context("actual city body picture required for SELF")?;
            anyhow::ensure!(
                picture
                    .packet
                    .matches_body(body.id, body.class, body.driven_input()),
                "SELF city picture body/lease mismatch"
            );
            if matches!(body.role, ControlledRole::Seated) {
                anyhow::ensure!(game.driving, "seated city body has no controlled occupant");
            }
            if matches!(body.role, ControlledRole::Exiting) {
                anyhow::ensure!(
                    matches!(
                        game.boarding.play,
                        Some(sop_core::boarding::Play::Out { .. })
                    ),
                    "exiting city body has no actual boarding transition"
                );
            }
            if game.driving && !picture.packet.near() {
                renderer.detailed_avatar_visible(false)?;
                controller.release(&prepared.source)?;
                return Ok(());
            }
        }
        let bus_seat=bodies.and_then(|b|b.bus_seat);
        if game.driving&&game.view==View::Eye&&bus_seat.is_some(){
            renderer.detailed_avatar_visible(false)?;controller.release(&prepared.source)?;return Ok(());
        }
        let seat = if game.driving && bus_seat.is_some(){bus_seat}else if game.driving && four_wheel.is_some() && source_hatch.is_none() {
            let picture = city.as_ref().context("actual city cabin picture absent")?;
            picture.packet.seat(
                picture.source,
                mvp.driver_seats
                    .as_ref()
                    .context("source donor bounds absent")?,
            )?
        } else if game.driving && mounted.is_none() {
            let formed = mvp
                .formed_hatch
                .as_ref()
                .context("detailed driver requires actual cabin")?;
            let seats = mvp
                .driver_seats
                .as_ref()
                .context("source donor bounds absent")?;
            let registration = source_hatch.map(|(_,r)|r).unwrap_or(self
                .hatch
                .as_ref()
                .context("actual hatch motion absent")?
                .motion
                .registration());
            Some(AvatarSeat {
                seat: seats.seat(
                    &formed.fittings,
                    registration,
                    false,
                    four_wheel.filter(|_|source_hatch.is_some()).map_or(frame.actors[1].transform,|b|b.transform).render_matrix_f64(),
                    Some(sop_render::near_city_cars::dents::Dents::from_car(&game.car).seat(formed.fittings.cabin_layout[9]-0.14,formed.fittings.cabin_layout[3]+0.205,-formed.fittings.cabin_layout[10],formed.fittings.cabin_layout[5])?),
                )?,
                door: [0.; 2],
                elapsed: 0.,
                duration: 0.62,
            })
        } else {
            None
        };
        let action = if let Some(cycle) = mounted {
            cycle.action()
        } else {
            sop_app::player_visual::action(game)
        };
        let forward = (glam::DVec3::from_array(camera.target)
            - glam::DVec3::from_array(camera.eye))
        .normalize();
        let view = if mounted.is_some() || ((four_wheel.is_some()||bus_seat.is_some()) && game.driving) {
            game.car_support.view(ground)
        } else {
            game.walker_support.view(ground)
        };
        let mut floor = |x: f64, z: f64| {
            if let Some(floor)=self.transit_floor{return floor.height_at(x,-z).unwrap_or(f64::NAN);}
            if ground.ready(x, -z) {
                view.height(x, -z)
            } else {
                f64::NAN
            }
        };
        controller.update_with_idle_choice(
            &prepared.source,
            &prepared.clips,
            AvatarVisualInput {
                target: frame.actors[0].transform.render_matrix_f64(),
                action,
                seat,
                dt,
                camera_forward: forward.to_array(),
                idle_choice: 0.,
            },
            Some(&mut floor),
            &mut || {
                sop_world::models::avatar::AvatarIdleDraw::new(self.idle_random.draw())
                    .expect("unit independent visual RNG")
            },
        )?;
        renderer.avatar_pose(&prepared.source, &prepared.pose(controller)?)?;
        renderer.detailed_avatar_visible(true)?;
        Ok(())
    }
    pub fn update_with_bodies(
        &mut self,
        renderer: &mut Renderer,
        mvp: &Mvp,
        bodies: &BodyFrame,
    ) -> Result<()> {
        self.update(renderer, mvp, bodies.frame, bodies.hatch)
    }
    pub fn update(
        &mut self,
        renderer: &mut Renderer,
        mvp: &Mvp,
        frame: ForegroundFrame,
        input: HatchInput,
    ) -> Result<()> {
        renderer.original_hatch_visible(frame.actors[1].visible);
        for actor in frame.actors {
            if actor.model==ModelId::Hatchback && !actor.visible {continue;}
            if actor.model == ModelId::Avatar
                && frame.view != View::Overhead
                && mvp.detailed_avatar.is_some()
            {
                continue;
            }
            let a = actor.animation;
            if actor.model == ModelId::Hatchback && renderer.hatch_active() {
                let source = mvp
                    .formed_hatch
                    .as_ref()
                    .context("active formed model absent")?;
                let state = self.hatch.as_mut().context("formed motion owner absent")?;
                let wheels = if let Some(external)=input.external{state.motion.external(input.position,input.steering,external.wheel_rotation[0])?}else{state.motion.update(
                    input.position,
                    input.heading,
                    input.steering,
                    input.travel,
                )?};
                let mut appearance = state.appearance;
                appearance.lamps = input.lamps;
                if let Some(linear)=input.source_paint{appearance.linear=linear;}
                let pose = HatchPose::new(
                    actor.transform.render_matrix(),
                    appearance,
                    a.door_angles,
                    wheels,
                )?;
                let external=input.external.map(|e|sop_render::hatch::ExternalWheels::from_readback(e.wheel_rotation.map(|r|r-state.motion.external_offset().unwrap_or(0.)),input.travel,e.wheel_steering)).transpose()?;
                renderer.hatch_pose_with_damage(&source.model, &pose,external,input.dents)?;
                state.dents=input.dents;
                state.pose = Some(pose);
                state.external=external;
                continue;
            }
            let mut sample = BakedSample::default();
            let (slot, bones) = match (actor.model, a.action) {
                (ModelId::Avatar, Some(action)) => {
                    sample = mvp.avatar.action_sample(ActionSample {
                        clip: action.name.as_str(),
                        time: action.t,
                        from: action.from.map(|c| c.as_str()),
                        from_time: action.ft,
                        weight: action.w,
                    })?;
                    (0, &IDENTITY)
                }
                (ModelId::Avatar, None) => (
                    0,
                    mvp.avatar
                        .evaluate(&mut self.avatar, a.elapsed, a.gait_phase, a.walk_blend)?,
                ),
                (ModelId::Hatchback, _) => {
                    (1, mvp.car.evaluate_doors(&mut self.car, a.door_angles)?)
                }
            };
            renderer.pose(
                slot,
                &Pose {
                    model: actor.transform.render_matrix(),
                    bones: *bones,
                    sample,
                },
            );
        }
        renderer.avatar_visible(frame.actors[0].visible);
        renderer.canopy_pose(frame.canopy)?;
        Ok(())
    }
}
