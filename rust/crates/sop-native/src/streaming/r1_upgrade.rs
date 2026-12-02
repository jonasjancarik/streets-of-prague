//! Native captured-neighbor transaction. Actor motion/clock/RNG remain owned by
//! Game; the old resident stays usable until all candidate consumers are ready.
#[cfg(feature = "rapier-physics")]
mod enabled;
#[cfg(feature = "rapier-physics")]
pub(crate) use enabled::{Finished, State};
#[cfg(not(feature = "rapier-physics"))]
#[derive(Default)]
pub(super) struct State;
#[cfg(not(feature = "rapier-physics"))]
impl State {
    pub fn active(&self) -> bool {
        false
    }
    pub fn cancel_worker(&mut self) {}
}
#[cfg(not(feature = "rapier-physics"))]
pub(crate) enum Finished {}
#[cfg(not(feature = "rapier-physics"))]
impl super::Streaming {
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn plan_r1_upgrade(
        &mut self,
        physics: &mut crate::native_physics_main::State,
        _external: usize,
        _eye: [f64; 2],
        _renderer: &mut sop_render::Renderer,
        _runtime: &tokio::runtime::Runtime,
        _proxy: &winit::event_loop::EventLoopProxy<crate::Event>,
    ) -> anyhow::Result<()> {
        anyhow::ensure!(!physics.requested(), "R1 upgrade requires rapier-physics");
        Ok(())
    }
    pub(crate) fn update_r1_upgrade(
        &mut self,
        physics: &mut crate::native_physics_main::State,
        _renderer: &mut sop_render::Renderer,
        _left: &mut usize,
        _eye: [f64;2],
    ) -> anyhow::Result<()> {
        anyhow::ensure!(!physics.requested(), "R1 upgrade requires rapier-physics");
        Ok(())
    }
    pub(crate) fn complete_r1_upgrade(
        &mut self,
        _physics: &mut crate::native_physics_main::State,
        done: Finished,
    ) -> anyhow::Result<()> {
        match done {}
    }
    pub(crate) fn r1_upgrade_status(&self) -> serde_json::Value {
        serde_json::json!({"compiled":false,"preparing":false})
    }
}
