//! Cold actual player-owned four-wheel transaction. No storage, old live scene,
//! invented driver/vacancy, simulation RNG or device operation is owned here.
use crate::{
    native_motion::{Key, NativeMotion},
    native_motion_bridge::NativeMotionBridge,
    native_player_vehicle::NativePlayerVehicle,
    native_traffic::NativeTraffic,
    presentation::{self, BodyContext, BodyFrame, ControlledAppearance, ForegroundPoses},
    saves::{load, restore::Resume},
};
use anyhow::{Context, Result, ensure};
use sop_app::{mvp::Mvp, progress::Progress};
use sop_core::{
    city_identity::{CityActorId, CityIds},
    crowd::Look,
    network::DriveGraph,
    play::{Game, Ground, native_car},
    presentation::{Transform, car_transform},
    traffic::CityVehicle,
    vehicle::FourWheelClass,
};
use sop_render::near_city_cars::player::{ControlledMotion, preflight_seat};
use sop_world::models::{ModelIdentity, near_traffic::PreparedNearTraffic};
use std::sync::Arc;
#[derive(Clone, Default)]
pub struct Ready {
    hatch: bool,
    self_avatar: bool,
    city_bodies: bool,
    near_bodies: bool,
    source: Option<ModelIdentity>,
}
impl Ready {
    pub fn from_renderer(r: &sop_render::Renderer, near: &PreparedNearTraffic) -> Result<Self> {
        r.check_near_city_source(near)?;
        Ok(Self {
            hatch: r.hatch_active(),
            self_avatar: r.detailed_avatar_active(),
            city_bodies: r.city_cars_ready(),
            near_bodies: r.near_city_cars_ready(),
            source: Some(near.identity()),
        })
    }
    #[cfg(test)]
    #[allow(
        dead_code,
        reason = "Used by the explicit actual-asset scene carrier; the main test target has no prepared scene fixture"
    )]
    pub fn cpu_only(near: &PreparedNearTraffic) -> Self {
        Self {
            hatch: true,
            self_avatar: true,
            city_bodies: true,
            near_bodies: true,
            source: Some(near.identity()),
        }
    }
    fn check(&self, near: &PreparedNearTraffic) -> Result<()> {
        ensure!(
            self.hatch && self.self_avatar && self.city_bodies && self.near_bodies,
            "owned four-wheel renderer resources are not ready"
        );
        ensure!(
            self.source.as_ref().is_some_and(|id| near.owns(id)),
            "owned four-wheel near source identity differs"
        );
        Ok(())
    }
}
pub struct Inputs<'a, G, H> {
    pub mvp: &'a Mvp,
    pub near: &'a Arc<PreparedNearTraffic>,
    pub ground: &'a G,
    pub original_ground: &'a H,
    pub ready: Ready,
}
pub struct Candidate {
    pub prepared: load::Prepared,
    pub player: NativePlayerVehicle,
    pub traffic: NativeTraffic,
    pub motion: NativeMotion,
    pub bridge: NativeMotionBridge,
    pub appearance: ControlledAppearance,
    pub poses: ForegroundPoses,
    pub bodies: BodyFrame,
    pub original_transform: Option<Transform>,
    pub city_id: CityActorId,
    pub controlled_motion: ControlledMotion,
    pub near_source: Arc<PreparedNearTraffic>,
}
impl Candidate {
    pub fn car_key(&self) -> u64 {
        self.city_id.encoded()
    }
}
/// Fresh Game retains its real original Hatch. The supplied graph and IDs are
/// actual host owners; Traffic and the restored body use this SAME graph budget.
#[allow(dead_code,reason="Standalone actual-source scene carriers retain the default-original entry point")]
pub fn prepare<G: Ground,H: Ground>(resume:Resume,game:Game,progress:Progress,foot:[f64;2],input:Inputs<'_,G,H>,graph: &DriveGraph,ids:&CityIds)->Result<Candidate>{
    prepare_with_original(resume,game,progress,foot,input,graph,ids,NativePlayerVehicle::default(), crate::native_motion::MotionStorage::graph(graph.budget(),Default::default()).map_err(|e|anyhow::anyhow!("Motion CPU credit: {e:?}"))?)
}
#[allow(clippy::too_many_arguments)]
pub fn prepare_with_original<G: Ground, H: Ground>(
    resume: Resume,
    mut game: Game,
    progress: Progress,
    foot: [f64; 2],
    input: Inputs<'_, G, H>,
    graph: &DriveGraph,
    ids: &CityIds,
    mut player:NativePlayerVehicle,
    memory: crate::native_motion::MotionStorage,
) -> Result<Candidate> {
    input.ready.check(input.near)?;
    let requested_class = resume
        .owned_four_wheel_class()
        .context("owned four-wheel scene requires its prepared source save")?;
    ensure!(
        matches!(
            requested_class,
            FourWheelClass::Hatch | FourWheelClass::Sedan
                | FourWheelClass::Van
                | FourWheelClass::Suv
                | FourWheelClass::Estate
                | FourWheelClass::Mini | FourWheelClass::Mpv | FourWheelClass::Smallvan | FourWheelClass::Classic
                | FourWheelClass::Coupe
                | FourWheelClass::Pickup
                | FourWheelClass::Taxi
        ),
        "owned four-wheel class is not admitted"
    );
    resume.qualify(&input.mvp.car_paint)?;
    ensure!(
        !game.driving && !game.boarding.active() && game.walker.flight.is_none(),
        "owned four-wheel load requires fresh on-foot Game"
    );
    ensure!(
        !player.original_present() || native_car::ready(&game.car, input.original_ground, 0.),
        "original Hatch support is not ready"
    );
    ensure!(
        input.mvp.formed_hatch.is_some(),
        "actual original Hatch resource absent"
    );
    let detailed = input
        .mvp
        .detailed_avatar
        .as_ref()
        .context("actual SELF rig absent")?;
    ensure!(
        detailed.clips.owns(&detailed.source) && detailed.clips.index("getin").is_some(),
        "actual SELF rig/getin clip absent"
    );
    let seats = input
        .mvp
        .driver_seats
        .as_ref()
        .context("actual source driver donor bounds absent")?;
    player
        .prepare_original(&mut game, input.original_ground)
        .map_err(|e| anyhow::anyhow!("original Hatch pose: {e:?}"))?;
    let original_transform = if player.original_present(){Some(car_transform(&game.car, &game.car_support, input.original_ground)
        .map_err(|e| anyhow::anyhow!("original Hatch transform: {e:?}"))?)}else{None};
    let load::OwnedFourWheelPrepared {
        mut prepared,
        vehicle,
    } = load::prepare_owned_four_wheel(resume, game, progress, foot, input.ground)?;
    let class = vehicle
        .car
        .four_wheel()
        .context("actual restored four-wheel body absent")?
        .class;
    ensure!(
        class == requested_class,
        "restored body differs from the prepared source class"
    );
    ensure!(
        vehicle
            .car
            .damage_state()
            .is_some_and(|d| !d.ram() && (class.ordinary() || d.blows().is_empty())),
        "saved four-wheel dent fitting/deformation is not prepared; original retained"
    );
    sop_render::near_city_cars::dents::Dents::from_car(&vehicle.car).validate()?;
    CityVehicle::validate_restored_four_wheel(&vehicle.car, &vehicle.support, &vehicle.paint)?;
    let far = input
        .mvp
        .traffic_bodies
        .as_ref()
        .and_then(|b| b.get(class))
        .context("actual source far four-wheel body absent")?;
    let near = input
        .near
        .get(class)
        .context("actual source preformed four-wheel body absent")?;
    ensure!(
        !far.vertices.is_empty()
            && !far.indices.is_empty()
            && !near.vertices.is_empty()
            && !near.indices.is_empty(),
        "actual four-wheel body geometry absent"
    );
    let transform = car_transform(&vehicle.car, &vehicle.support, input.ground)
        .map_err(|e| anyhow::anyhow!("actual four-wheel transform: {e:?}"))?;
    // Both genuine source donor parities, without inventing a camera or claiming
    // visual registration. Actual frame preparation chooses its real parity.
    preflight_seat(input.near, seats, class, transform.render_matrix_f64())?;
    let _ = input
        .mvp
        .avatar
        .action_sample(sop_world::models::ActionSample {
            clip: "getin",
            time: sop_core::player::Clip::Getin.duration(),
            from: None,
            from_time: 0.,
            weight: 0.,
        })?;
    let poses = ForegroundPoses::new(
        input.mvp,
        presentation::HatchInput::from_game(&prepared.game, prepared.progress.clock.night()),
    )?;
    ensure!(
        poses.avatar_packet(input.mvp)?.is_some(),
        "actual SELF rig packet absent"
    );
    let motion = NativeMotion::with_storage(Default::default(), memory)
        .map_err(|e| anyhow::anyhow!("four-wheel Motion allocation: {e:?}"))?;
    let bridge = NativeMotionBridge::new(graph.budget())
        .map_err(|e| anyhow::anyhow!("four-wheel Bridge allocation: {e:?}"))?;
    let traffic = NativeTraffic::new(graph, ids.clone(), Default::default())?;
    let city = CityVehicle::from_restored_four_wheel(
        graph.budget(),
        ids,
        vehicle.car,
        vehicle.support,
        &vehicle.paint,
    )?;
    let city_id = city.id();
    let controlled_motion = ControlledMotion::new(input.near, city_id, class)?;
    let transfer = motion
        .reserve_control_return(city)
        .map_err(|r| anyhow::anyhow!("four-wheel return reservation: {:?}", r.error))?;
    player
        .adopt_restored_four_wheel(
            &mut prepared.game,
            transfer,
            &motion,
            input.ground,
            Look::SOURCE_SELF,
        )
        .map_err(|r| anyhow::anyhow!("four-wheel source quick adoption: {:?}", r.error))?;
    let appearance = ControlledAppearance::from_owner(&prepared.game, &player)?;
    let bodies = BodyContext::from_owner(
        &prepared.game,
        &player,
        Some(appearance),
        original_transform.map(|t|(Key::Foreground,t)),
    )?
    .extract(input.ground, prepared.progress.clock.night())?;
    ensure!(
        bodies.city_four_wheel.is_some(),
        "owned four-wheel presentation packet absent"
    );
    Ok(Candidate {
        prepared,
        player,
        traffic,
        motion,
        bridge,
        appearance,
        poses,
        bodies,
        original_transform,
        city_id,
        controlled_motion,
        near_source: input.near.clone(),
    })
}
