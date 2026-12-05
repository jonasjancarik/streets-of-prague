//! Cold owned cycle-load transaction, before exact-source auto persistence.
//! No storage, GPU operation, old scene reference or gameplay RNG is owned here.
use crate::{
    native_cycle_view,
    native_motion::{Key, NativeMotion},
    native_motion_bridge::NativeMotionBridge,
    native_player_vehicle::NativePlayerVehicle,
    presentation::{self, BodyContext, BodyFrame, ControlledAppearance, ForegroundPoses},
    saves::{load, restore::Resume},
};
use anyhow::{Context, Result, ensure};
use sop_app::{mvp::Mvp, progress::Progress};
use sop_core::{
    city_identity::{CityActorId, CityIds},
    crowd::Look,
    network::GraphBudget,
    play::{Game, Ground, native_car},
    presentation::{Transform, car_transform},
    traffic::CityVehicle,
};
use sop_world::models::cycles::{Detail, Key as CycleKey};

/// Copy only actual renderer readiness. Missing resources never become a ready
/// fallback. The host rechecks its device/generation before scene installation.
#[derive(Clone, Copy, Default)]
pub struct Ready {
    pub cycles: native_cycle_view::Ready,
    pub hatch: bool,
    pub self_avatar: bool,
}
impl Ready {
    pub fn from_renderer(renderer: &sop_render::Renderer) -> Self {
        Self {
            cycles: native_cycle_view::Ready::from_renderer(renderer),
            hatch: renderer.hatch_active(),
            self_avatar: renderer.detailed_avatar_active(),
        }
    }
    fn check(self) -> Result<()> {
        ensure!(
            self.cycles.basic() && self.cycles.detailed && self.hatch && self.self_avatar,
            "cycle load renderer resources are not ready"
        );
        Ok(())
    }
}
pub struct Inputs<'a, G, H> {
    pub mvp: &'a Mvp,
    pub cycles: &'a native_cycle_view::CycleAssets,
    pub ground: &'a G,
    /// Actual original-hatch seed/resident provider, independent of the saved
    /// cycle destination. It must qualify the original pose before adoption.
    pub original_ground: &'a H,
    pub ready: Ready,
}
pub struct Candidate {
    pub prepared: load::Prepared,
    pub player: NativePlayerVehicle,
    pub motion: NativeMotion,
    pub bridge: NativeMotionBridge,
    pub appearance: ControlledAppearance,
    pub poses: ForegroundPoses,
    pub bodies: BodyFrame,
    pub original_transform: Option<Transform>,
    pub city_id: CityActorId,
}
impl Candidate {
    pub fn car_key(&self) -> u64 {
        self.city_id.encoded()
    }
}
/// Caller supplies fresh state, a real destination/seed world and the SAME host
/// graph budget/CityIds used for city ownership. Every failure drops only this
/// unpublished candidate. The original source document remains authoritative.
#[allow(dead_code,reason="Standalone actual-source scene carriers retain the default-original entry point")]
pub fn prepare<G: Ground,H: Ground>(resume:Resume,game:Game,progress:Progress,foot:[f64;2],input:Inputs<'_,G,H>,budget: &GraphBudget,ids:&CityIds)->Result<Candidate>{
    prepare_with_original(resume,game,progress,foot,input,budget,ids,NativePlayerVehicle::default(), crate::native_motion::MotionStorage::graph(budget,Default::default()).map_err(|e|anyhow::anyhow!("Motion CPU credit: {e:?}"))?)
}
#[allow(clippy::too_many_arguments)]
pub fn prepare_with_original<G: Ground, H: Ground>(
    resume: Resume,
    mut game: Game,
    progress: Progress,
    foot: [f64; 2],
    input: Inputs<'_, G, H>,
    budget: &GraphBudget,
    ids: &CityIds,
    mut player:NativePlayerVehicle,
    memory: crate::native_motion::MotionStorage,
) -> Result<Candidate> {
    input.ready.check()?;
    ensure!(
        resume.is_cycle(),
        "cycle scene requires a prepared Bike/Moto save"
    );
    resume.qualify(&input.mvp.car_paint)?;
    ensure!(
        !game.driving && !game.boarding.active() && game.walker.flight.is_none(),
        "cycle load requires caller-owned fresh on-foot Game"
    );
    ensure!(
        !player.original_present() || native_car::ready(&game.car, input.original_ground, 0.),
        "original hatch support is not ready"
    );
    ensure!(
        input.cycles.owns(&input.mvp.avatar),
        "cycle CPU resources belong to another simple model"
    );
    ensure!(
        input.mvp.formed_hatch.is_some(),
        "original formed hatch resource absent"
    );
    let detailed = input
        .mvp
        .detailed_avatar
        .as_ref()
        .context("actual SELF rig absent")?;
    ensure!(
        detailed.clips.owns(&detailed.source),
        "SELF clips belong to another rig"
    );
    player
        .prepare_original(&mut game, input.original_ground)
        .map_err(|e| anyhow::anyhow!("original hatch pose: {e:?}"))?;
    let original_transform = if player.original_present(){Some(car_transform(&game.car, &game.car_support, input.original_ground)
        .map_err(|e| anyhow::anyhow!("original hatch transform: {e:?}"))?)}else{None};
    let load::CyclePrepared {
        mut prepared,
        cycle,
    } = load::prepare_cycle(resume, game, progress, foot, input.ground)?;
    let sop_core::driving::VehicleKind::TwoWheel(kind) = cycle.car.kind() else {
        anyhow::bail!("prepared cycle body kind differs")
    };
    let action = match kind {
        sop_core::two_wheel::Kind::Bike => "bike",
        sop_core::two_wheel::Kind::Moto => "moto",
    };
    ensure!(
        detailed.clips.index(action).is_some(),
        "SELF riding clip absent"
    );
    let _ = input
        .mvp
        .avatar
        .action_sample(sop_world::models::ActionSample {
            clip: action,
            time: 0.,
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
        "SELF rig packet absent"
    );
    // Both genuine body LODs and the immutable crank source are retained. The
    // later picture packet uses the actual source ride, never an NPC pose.
    for detail in [Detail::Fitted, Detail::Overhead] {
        let mesh = input.cycles.bodies.mesh(CycleKey {
            kind,
            courier: cycle.car.courier,
            detail,
        });
        ensure!(
            !mesh.vertices().is_empty() && !mesh.indices().is_empty(),
            "cycle body resource absent"
        );
    }
    let _ = input.cycles.parts.crank_vertices();
    let _ = input.cycles.parts.crank_indices();
    let motion = NativeMotion::with_storage(Default::default(), memory)
        .map_err(|e| anyhow::anyhow!("cycle Motion allocation: {e:?}"))?;
    let bridge =
        NativeMotionBridge::new(budget).map_err(|e| anyhow::anyhow!("cycle bridge allocation: {e:?}"))?;
    let vehicle =
        CityVehicle::from_restored_cycle(budget, ids, cycle.car, cycle.support, &cycle.paint)?;
    let city_id = vehicle.id();
    let transfer = motion
        .reserve_control_return(vehicle)
        .map_err(|r| anyhow::anyhow!("cycle return reservation: {:?}", r.error))?;
    player
        .adopt_restored(
            &mut prepared.game,
            transfer,
            &motion,
            input.ground,
            Look::SOURCE_SELF,
        )
        .map_err(|r| anyhow::anyhow!("cycle source adoption: {:?}", r.error))?;
    prepared
        .game
        .car
        .advance_cycle_lean(0.)
        .and_then(|_| prepared.game.car.advance_cycle_rider(0., true).map(|_| ()))
        .map_err(|e| anyhow::anyhow!("SELF source clock preparation: {e:?}"))?;
    let appearance = ControlledAppearance::from_owner(&prepared.game, &player)?;
    let bodies = BodyContext::from_owner(
        &prepared.game,
        &player,
        Some(appearance),
        original_transform.map(|t|(Key::Foreground,t)),
    )?
    .extract(input.ground, prepared.progress.clock.night())?;
    let mounted = bodies.cycle.context("adopted SELF cycle packet absent")?;
    let _ = mounted.simple_instance(&input.mvp.avatar, true)?;
    let _ = mounted.cycle_instance(true, prepared.progress.clock.night())?;
    // Poser is for the ORIGINAL hatch, not the Game.car cycle. Its normal Main
    // refresh later evaluates actual camera-specific detailed SELF corrections.
    Ok(Candidate {
        prepared,
        player,
        motion,
        bridge,
        appearance,
        poses,
        bodies,
        original_transform,
        city_id,
    })
}
