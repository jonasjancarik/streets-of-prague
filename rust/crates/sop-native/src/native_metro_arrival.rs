//! Actual Metro callback into shared Source on-foot teleportTo.
use crate::{
    native_crowd::NativeCrowd,
    native_metro_trip::{Phase, State},
    native_onfoot_arrival,
    native_traffic::NativeTraffic,
    navigation::Navigation,
};
use anyhow::{Context, Result};
use sop_core::play::{Game, Ground};
use sop_world::streaming::Coverage;
#[allow(clippy::too_many_arguments)]
#[allow(dead_code,reason="Legacy no-responder wrapper retains exact default behavior")]
pub fn step(
    state: &mut State,
    game: &mut Game,
    nav: &Navigation,
    coverage: &Coverage,
    ground: &impl Ground,
    crowd: &mut NativeCrowd,
    traffic: &mut NativeTraffic,
    random: &mut dyn FnMut() -> f64,
) -> Result<bool> {
    step_with_reset(state,game,nav,coverage,ground,crowd,traffic,random,&mut|traffic|Ok(traffic.release_agents_for_arrival()?))
}
#[allow(clippy::too_many_arguments)]
pub fn step_with_reset(state:&mut State,game:&mut Game,nav:&Navigation,coverage:&Coverage,ground:&impl Ground,crowd:&mut NativeCrowd,traffic:&mut NativeTraffic,random:&mut dyn FnMut()->f64,release_and_reset:&mut dyn FnMut(&mut NativeTraffic) -> Result<usize>)->Result<bool>{
    step_with_services(state,game,nav,coverage,ground,None,crowd,traffic,random,&mut |traffic,_|release_and_reset(traffic))
}
#[allow(clippy::too_many_arguments)]
pub fn step_with_services(state:&mut State,game:&mut Game,nav:&Navigation,coverage:&Coverage,ground:&impl Ground,district:Option<&dyn native_onfoot_arrival::District>,crowd:&mut NativeCrowd,traffic:&mut NativeTraffic,random:&mut dyn FnMut()->f64,release_and_reset:&mut dyn FnMut(&mut NativeTraffic, &mut Game) -> Result<usize>)->Result<bool>{
    if state.phase() != Some(Phase::Arriving) {
        return Ok(false);
    }
    let p = state
        .prepared
        .clone()
        .context("Metro arrival owner absent")?;
    let at = state
        .arrival
        .as_mut()
        .context("Metro arrival request absent")?;
    #[cfg(not(target_arch = "wasm32"))]
    {
        at.station_arrival = true;
    }
    let ready = native_onfoot_arrival::step_with_density(
        at,
        &mut state.hold,
        &p.footfall,
        district,
        p.catalogue.index(),
        game,
        nav,
        coverage,
        ground,
        crowd,
        traffic,
        random,
        release_and_reset,
    )?;
    if ready {
        state.complete_arrival();
    }
    Ok(ready)
}
