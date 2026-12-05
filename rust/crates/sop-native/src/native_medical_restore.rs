//! Cold Source owned ambulance restore. The real model has no driverSeat;
//! no donor SELF or hidden crew is manufactured when loading the saved body.
use crate::*;
use anyhow::ensure;
use sop_core::{
    city_identity::CityIds, network::DriveGraph, play::Ground, presentation::car_transform,
    traffic::CityVehicle,
};
pub(crate) struct Candidate {
    pub prepared: saves::load::Prepared,
    pub player: native_player_vehicle::NativePlayerVehicle,
    pub motion: native_motion::NativeMotion,
    pub bridge: native_motion_bridge::NativeMotionBridge,
    pub traffic: native_traffic::NativeTraffic,
    pub appearance: presentation::ControlledAppearance,
    pub poses: presentation::ForegroundPoses,
    pub bodies: presentation::BodyFrame,
    pub original_transform: Option<sop_core::presentation::Transform>,
    pub key: u64,
}
#[allow(clippy::too_many_arguments)]
pub(crate) fn prepare(
    resume: saves::restore::Resume,
    mut game: Game,
    progress: sop_app::progress::Progress,
    foot: [f64; 2],
    mvp: &sop_app::mvp::Mvp,
    world: &impl Ground,
    graph: &DriveGraph,
    ids: &CityIds,
    mut player: native_player_vehicle::NativePlayerVehicle,
    bank: &sop_world::models::ambulance_service::PreparedAmbulance,
    memory: crate::native_motion::MotionStorage,
) -> Result<Candidate> {
    ensure!(
        resume.owned_four_wheel_class() == Some(sop_core::vehicle::FourWheelClass::Ambulance),
        "actual saved ambulance class"
    );
    ensure!(
        bank.metadata.pages.iter().all(|p| p.driver_seat.is_none()),
        "actual Source ambulance has no driver seat"
    );
    resume.qualify(&mvp.car_paint)?;
    player
        .prepare_original(&mut game, world)
        .map_err(|e| anyhow::anyhow!("ambulance original: {e:?}"))?;
    let original_transform = if player.original_present() {
        Some(
            car_transform(&game.car, &game.car_support, world)
                .map_err(|e| anyhow::anyhow!("ambulance original pose: {e:?}"))?,
        )
    } else {
        None
    };
    let saves::load::OwnedFourWheelPrepared {
        mut prepared,
        vehicle,
    } = saves::load::prepare_owned_four_wheel(resume, game, progress, foot, world)?;
    let dents=sop_render::near_city_cars::dents::Dents::from_car(&vehicle.car);
    dents.validate()?;
    let poses = presentation::ForegroundPoses::new(
        mvp,
        presentation::HatchInput::from_game(&prepared.game, prepared.progress.clock.night()),
    )?;
    ensure!(
        poses.avatar_packet(mvp)?.is_some(),
        "actual ambulance SELF rig"
    );
    let motion = native_motion::NativeMotion::with_storage(Default::default(), memory)
        .map_err(|e| anyhow::anyhow!("ambulance Motion: {e:?}"))?;
    let bridge = native_motion_bridge::NativeMotionBridge::new(graph.budget())
        .map_err(|e| anyhow::anyhow!("ambulance Bridge: {e:?}"))?;
    let traffic = native_traffic::NativeTraffic::new(graph, ids.clone(), Default::default())?;
    let city = CityVehicle::from_restored_four_wheel(
        graph.budget(),
        ids,
        vehicle.car,
        vehicle.support,
        &vehicle.paint,
    )?;
    let id = city.id();
    let transfer = motion
        .reserve_control_return(city)
        .map_err(|r| anyhow::anyhow!("saved ambulance return: {:?}", r.error))?;
    player
        .adopt_restored_four_wheel(
            &mut prepared.game,
            transfer,
            &motion,
            world,
            sop_core::crowd::Look::SOURCE_SELF,
        )
        .map_err(|r| anyhow::anyhow!("saved ambulance adoption: {:?}", r.error))?;
    let appearance = presentation::ControlledAppearance::from_owner(&prepared.game, &player)?;
    let bodies = presentation::BodyContext::from_owner(
        &prepared.game,
        &player,
        Some(appearance),
        original_transform.map(|t| (native_motion::Key::Foreground, t)),
    )?
    .extract(world, prepared.progress.clock.night())?;
    Ok(Candidate {
        prepared,
        player,
        motion,
        bridge,
        traffic,
        appearance,
        poses,
        bodies,
        original_transform,
        key: id.encoded(),
    })
}
