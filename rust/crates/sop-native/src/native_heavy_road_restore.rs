//! Cold Source owned Truck/Artic/Garbage restore, using the same actual bank and owner.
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
    bank: &sop_world::models::heavy_road::PreparedHeavyRoad,
    memory: crate::native_motion::MotionStorage,
) -> Result<Candidate> {
    ensure!(
        resume
            .owned_four_wheel_class()
            .is_some_and(|c| c.heavy_road()),
        "actual saved heavy road class"
    );
    resume.qualify(&mvp.car_paint)?;
    player
        .prepare_original(&mut game, world)
        .map_err(|e| anyhow::anyhow!("heavy road original: {e:?}"))?;
    let original_transform = if player.original_present() {
        Some(
            car_transform(&game.car, &game.car_support, world)
                .map_err(|e| anyhow::anyhow!("heavy road original pose: {e:?}"))?,
        )
    } else {
        None
    };
    let saves::load::OwnedFourWheelPrepared {
        mut prepared,
        vehicle,
    } = saves::load::prepare_owned_four_wheel(resume, game, progress, foot, world)?;
    let dents = sop_render::near_city_cars::dents::Dents::from_car(&vehicle.car);
    dents.validate()?;
    let seat = bank
        .body(vehicle.car.four_wheel().unwrap().class)
        .and_then(|b| b.pages[1].driver_seat)
        .context("actual saved heavy seat")?;
    let root = car_transform(&vehicle.car, &vehicle.support, world)
        .map_err(|e| anyhow::anyhow!("saved heavy road root: {e:?}"))?;
    mvp.driver_seats
        .as_ref()
        .context("heavy road actual donor bounds")?
        .put_at(
            seat,
            0,
            false,
            root.render_matrix_f64(),
            Some(dents.seat(seat[0], seat[1], seat[2], seat[3])?),
        )?;
    let poses = presentation::ForegroundPoses::new(
        mvp,
        presentation::HatchInput::from_game(&prepared.game, prepared.progress.clock.night()),
    )?;
    ensure!(
        poses.avatar_packet(mvp)?.is_some(),
        "actual heavy road SELF rig"
    );
    let motion = native_motion::NativeMotion::with_storage(Default::default(), memory)
        .map_err(|e| anyhow::anyhow!("heavy road Motion: {e:?}"))?;
    let bridge = native_motion_bridge::NativeMotionBridge::new(graph.budget())
        .map_err(|e| anyhow::anyhow!("heavy road Bridge: {e:?}"))?;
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
        .map_err(|r| anyhow::anyhow!("saved heavy road return: {:?}", r.error))?;
    player
        .adopt_restored_four_wheel(
            &mut prepared.game,
            transfer,
            &motion,
            world,
            sop_core::crowd::Look::SOURCE_SELF,
        )
        .map_err(|r| anyhow::anyhow!("saved heavy road adoption: {:?}", r.error))?;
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
