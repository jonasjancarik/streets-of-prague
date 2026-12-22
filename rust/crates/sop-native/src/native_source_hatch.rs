//! The one genuine restored Hatch beside Source startup stock. No Car, lease,
//! simulation clock or model geometry is copied into this picture owner.
use crate::{
    native_motion::{Key, NativeMotion},
    native_motion_bridge::NativeMotionBridge,
    native_player_vehicle::NativePlayerVehicle,
    native_traffic::NativeTraffic,
    presentation,
    saves::{load, restore::Resume},
};
use anyhow::{Context, Result, ensure};
use sop_app::{mvp::Mvp, progress::Progress};
use sop_core::{
    city_identity::{CityActorId, CityIds},
    crowd::Look,
    network::{DriveGraph, GraphMemory},
    play::{Game, Ground},
    presentation::{Transform, car_transform},
    traffic::CityVehicle,
    vehicle::FourWheelClass,
};
use sop_render::{
    Renderer,
    hatch::{ExternalWheels, HatchAppearance, HatchMotion, HatchPose},
};
use sop_world::models::{ModelIdentity, PreparedHatch};

pub struct State {
    epoch: u32,
    id: CityActorId,
    model: ModelIdentity,
    motion: HatchMotion,
    _memory: GraphMemory,
}
impl State {
    /// Heap state plus the two explicit App/candidate pointer slots. The
    /// candidate's credit remains live until atomic publication/retirement.
    pub const fn bytes() -> usize {
        std::mem::size_of::<Self>() + 2 * std::mem::size_of::<Option<Box<Self>>>()
    }
    pub fn id(&self) -> CityActorId {
        self.id
    }
    pub fn rebind_epoch(&mut self,old:u32,next:u32)->Result<()>{ensure!(self.epoch==old&&old.checked_add(1)==Some(next),"Source Hatch stopped picture owner");self.epoch=next;Ok(())}
    pub fn registration(&self) -> u32 {
        self.motion.registration()
    }
    pub fn owns(&self, epoch: u32, id: CityActorId) -> bool {
        self.epoch == epoch && self.id == id
    }
    pub fn owns_model(&self, model: &PreparedHatch) -> bool {
        model.model.owns(&self.model)
    }
    fn new(
        epoch: u32,
        id: CityActorId,
        model: &PreparedHatch,
        car: &sop_core::driving::Car,
        graph: &DriveGraph,
    ) -> Result<Box<Self>> {
        ensure!(
            epoch != 0 && model.supports_car(car),
            "actual Source Hatch profile/model"
        );
        let memory = graph.budget().reserve_memory(Self::bytes())?;
        Ok(Box::new(Self {
            epoch,
            id,
            model: model.model.identity(),
            motion: HatchMotion::new(&model.fittings, [car.x, car.y])?,
            _memory: memory,
        }))
    }
    pub fn picture(
        &mut self,
        (epoch, night): (u32, bool),
        model: &PreparedHatch,
        (game, player): (&Game, &NativePlayerVehicle),
        picture: Option<(Transform, crate::native_presentation_motion::Wheels)>,
        motion: &NativeMotion,
        ground: &impl Ground,
        (renderer, areas): (&mut Renderer, &mut crate::native_car_environment::CarAreas),
    ) -> Result<()> {
        ensure!(
            self.epoch == epoch && self.owns_model(model),
            "Source Hatch picture epoch/model"
        );
        let (car, support, paint, driven) = if player.city_id() == Some(self.id) {
            (
                &game.car,
                &game.car_support,
                player.city_paint().context("Source Hatch paint")?,
                game.driving,
            )
        } else if let Some(v) = motion.vehicle(self.id) {
            (&v.car, &v.support, v.paint(), false)
        } else {
            renderer.clear_source_hatch();
            return Ok(());
        };
        ensure!(
            model.supports_car(car),
            "Source Hatch changed canonical body"
        );
        let transform = match car_transform(car, support, ground) {
            Ok(pose) => pose,
            Err(sop_core::presentation::ExtractError::Unready) => motion
                .loose()
                .iter()
                .find(|body| body.vehicle().id() == self.id && body.held())
                .and_then(|body| body.retained_transform())
                .context("held Source Hatch requires its actual retained Motion pose")?,
            Err(e) => anyhow::bail!("Source Hatch actual pose: {e:?}"),
        };
        let sample = picture.filter(|_| driven && car.external_motion.is_some());
        let wheels = if let Some(e) = car.external_motion {
            let accepted = self.motion.external([car.x, car.y], car.steer, e.wheel_rotation[0])?;
            if let Some((pose, w)) = sample {
                // Preserve the actual roll and registration history for a
                // handoff to a distance-driven vehicle on the next step.
                let mut display = self.motion;
                display.external([pose.origin[0], pose.origin[1]], w.steer, w.phase[0])?
            } else { accepted }
        } else {
            self.motion
                .update([car.x, car.y], car.h, car.steer, car.travel)?
        };
        let on = car.burnt != Some(true) && night && (driven || car.speed() >= 0.5);
        let lamps = if car.burnt == Some(true) { 128 } else { 0 }
            + u32::from(car.damage_state().map_or(0, |d| d.broken()))
            + if on { 16 } else { 0 }
            + if car.braking && driven {
                64
            } else if on {
                32
            } else {
                0
            };
        // Source CarPool.areaOf: this body's kind of area rides in paint.w.
        let lamps = areas.pack(self.id.encoded(), [car.x, car.y], lamps, ground)?;
        let pose = HatchPose::new(
            sample.map_or(transform, |(t, _)| t).render_matrix(),
            HatchAppearance::from_hex(paint, lamps)?,
            car.door.map_or([0.; 4], |d| [d[0], d[1], d[2], d[3]]),
            wheels,
        )?;
        let external = car
            .external_motion
            .map(|e| {
                let (phase, travel, steering) = sample.map_or(
                    (e.wheel_rotation, car.travel, e.wheel_steering),
                    |(_, w)| (w.phase, w.travel, w.steering),
                );
                ExternalWheels::from_readback(
                    phase.map(|r| r - self.motion.external_offset().unwrap_or(0.)),
                    travel,
                    steering,
                )
            })
            .transpose()?;
        renderer.source_hatch_pose(
            &model.model,
            self.id,
            &pose,
            external,
            sop_render::near_city_cars::dents::Dents::from_car(car),
        )
    }
}
pub struct Candidate {
    pub prepared: load::Prepared,
    pub poses: presentation::ForegroundPoses,
    pub player: NativePlayerVehicle,
    pub motion: NativeMotion,
    pub bridge: NativeMotionBridge,
    pub traffic: NativeTraffic,
    pub appearance: presentation::ControlledAppearance,
    pub bodies: presentation::BodyFrame,
    pub original_transform: Option<Transform>,
    pub view: Box<State>,
}
#[allow(
    clippy::too_many_arguments,
    reason = "Existing cold Source transaction owners, with no live scene mutation"
)]
pub fn prepare(
    resume: Resume,
    mut game: Game,
    progress: Progress,
    foot: [f64; 2],
    mvp: &Mvp,
    ground: &impl Ground,
    graph: &DriveGraph,
    ids: &CityIds,
    mut player: NativePlayerVehicle,
    epoch: u32,
    memory: crate::native_motion::MotionStorage,
) -> Result<Candidate> {
    ensure!(
        resume.owned_four_wheel_class() == Some(FourWheelClass::Hatch),
        "Source Hatch-only restore"
    );
    let model = mvp
        .formed_hatch
        .as_ref()
        .context("formed Source Hatch absent")?;
    model.validate()?;
    let detailed = mvp.detailed_avatar.as_ref().context("Source SELF absent")?;
    ensure!(
        detailed.clips.owns(&detailed.source)
            && detailed.clips.index("getin").is_some()
            && mvp.driver_seats.is_some(),
        "actual Hatch cabin/SELF donor absent"
    );
    resume.qualify(&mvp.car_paint)?;
    player
        .prepare_original(&mut game, ground)
        .map_err(|e| anyhow::anyhow!("startup Hatch support: {e:?}"))?;
    let original_transform = if player.original_present() {
        Some(
            car_transform(&game.car, &game.car_support, ground)
                .map_err(|e| anyhow::anyhow!("startup Hatch pose: {e:?}"))?,
        )
    } else {
        None
    };
    let load::OwnedFourWheelPrepared {
        mut prepared,
        vehicle,
    } = load::prepare_owned_four_wheel(resume, game, progress, foot, ground)?;
    ensure!(
        model.supports_car(&vehicle.car),
        "saved Hatch does not match prepared Source body"
    );
    CityVehicle::validate_restored_four_wheel(&vehicle.car, &vehicle.support, &vehicle.paint)?;
    sop_render::near_city_cars::dents::Dents::from_car(&vehicle.car).validate()?;
    let poses = presentation::ForegroundPoses::new(
        mvp,
        presentation::HatchInput::from_game(&prepared.game, prepared.progress.clock.night()),
    )?;
    ensure!(
        poses.avatar_packet(mvp)?.is_some(),
        "Source SELF packet absent"
    );
    let motion = NativeMotion::with_storage(Default::default(), memory)
        .map_err(|e| anyhow::anyhow!("Hatch Motion: {e:?}"))?;
    let bridge = NativeMotionBridge::new(graph.budget()).map_err(|e| anyhow::anyhow!("Hatch Bridge: {e:?}"))?;
    let traffic = NativeTraffic::new(graph, ids.clone(), Default::default())?;
    let city = CityVehicle::from_restored_four_wheel(
        graph.budget(),
        ids,
        vehicle.car,
        vehicle.support,
        &vehicle.paint,
    )?;
    let view = State::new(epoch, city.id(), model, &city.car, graph)?;
    let transfer = motion
        .reserve_control_return(city)
        .map_err(|r| anyhow::anyhow!("Hatch return reservation: {:?}", r.error))?;
    player
        .adopt_restored_four_wheel(
            &mut prepared.game,
            transfer,
            &motion,
            ground,
            Look::SOURCE_SELF,
        )
        .map_err(|r| anyhow::anyhow!("Source Hatch quick enter: {:?}", r.error))?;
    let appearance = presentation::ControlledAppearance::from_owner(&prepared.game, &player)?;
    let bodies = presentation::BodyContext::from_owner(
        &prepared.game,
        &player,
        Some(appearance),
        original_transform.map(|t| (Key::Foreground, t)),
    )?
    .extract(ground, prepared.progress.clock.night())?;
    Ok(Candidate {
        prepared,
        poses,
        player,
        motion,
        bridge,
        traffic,
        appearance,
        bodies,
        original_transform,
        view,
    })
}
