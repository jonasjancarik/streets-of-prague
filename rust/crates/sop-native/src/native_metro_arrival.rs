//! Source on-foot teleportTo arrival, driven only by the actual Metro callback.
//! No Travel reset, new body, scene epoch, wallet or mission step is introduced.
use crate::{
    native_crowd::NativeCrowd,
    native_metro_trip::{Phase, State},
    native_traffic::NativeTraffic,
    navigation::Navigation,
};
use anyhow::{Context, Result, ensure};
use sop_core::{
    network::{GraphMemory, WalkEdge},
    play::{Game, Ground},
};
use sop_world::streaming::{Coverage, NearbyTiles};
use std::{mem::size_of, sync::Arc};
#[allow(clippy::too_many_arguments)]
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
    ensure!(
        !game.driving && !game.boarding.active(),
        "Metro arrival body role changed"
    );
    if !at.began {
        ensure!(
            crowd.preflight_arrival(&nav.walk)? && traffic.preflight_arrival_release()?,
            "Metro pending population changed during hold"
        );
        game.walker.end_flight();
        game.walker_support.invalidate_teleport_position();
        [game.walker.x, game.walker.y] = at.target;
        game.walker.vx = 0.;
        game.walker.vy = 0.;
        at.began = true;
    }
    if !at.placed {
        // All broad reads are real existing NativeKnown collision cells. Refuse on
        // first unready query; no missing cell becomes empty or a guessed height.
        let mut work = 0usize;
        let point = sop_world::placement::nearest_walkable(
            |x, y| {
                work += 1;
                ensure!(work <= 100_000, "Metro arrival placement work cap");
                ensure!(ground.ready(x, y), "Metro arrival collision is preparing");
                Ok(ground.base_cell(x, y))
            },
            game.walker.x,
            game.walker.y,
            150.,
        );
        let point = match point {
            Ok(p) => p,
            Err(e) if e.to_string() == "Metro arrival collision is preparing" => {
                state.hold = Some("The arrival pavement is preparing");
                return Ok(false);
            }
            Err(e) => return Err(e),
        };
        [game.walker.x, game.walker.y] = point;
        game.walker_support.track(ground, point[0], point[1]);
        ensure!(
            game.walker_support.height.is_some_and(f64::is_finite),
            "Metro arrival support invalid"
        );
        at.placed = true;
    }
    if at.crowd.is_none() {
        // Fresh destination district in actual TileWorld.around receipt order. Never
        // graph.edges(), a remembered origin list, or a reconstructed graph owner.
        let mut nearby = NearbyTiles::new(49)?;
        coverage.around([game.walker.x, game.walker.y], 180., &mut nearby)?;
        let near = match nav.near(&nearby) {
            Ok(n) => n,
            Err(_) => {
                state.hold = Some("The destination walk graph is preparing");
                return Ok(false);
            }
        };
        let centre = coverage
            .at([game.walker.x, game.walker.y])
            .context("Metro arrival outside actual map coverage")?;
        for dx in [-188., 0., 188.] {
            for dy in [-188., 0., 188.] {
                let point = [game.walker.x + dx, game.walker.y + dy];
                if coverage
                    .at(point)
                    .is_none_or(|t| t.0.abs_diff(centre.0) > 1 || t.1.abs_diff(centre.1) > 1)
                    || !ground.ready(point[0], point[1])
                {
                    state.hold = Some("The actual destination district is preparing");
                    return Ok(false);
                }
            }
        }
        let count = near.walk_shared().count();
        ensure!(
            count <= sop_core::footfall::MAX_EDGES,
            "Metro destination sampler cap"
        );
        let _stage: GraphMemory = nav
            .walk
            .budget()
            .reserve_memory(count * size_of::<Arc<WalkEdge>>() + 64)?;
        let mut edges = Vec::new();
        edges.try_reserve_exact(count)?;
        edges.extend(near.walk_shared().cloned());
        ensure!(
            edges.capacity() == count,
            "Metro destination sampler capacity"
        );
        crowd.sync_graph(&nav.walk, nav.revision())?;
        let sampler = p.footfall.sampler(p.catalogue.index(), &nav.walk, &edges)?;
        // Geometry/graph/budget preflight is complete before Source releases agents
        // or consumes placement RNG. The actual kept person remains on its own route.
        at.traffic_released = traffic.release_agents_for_arrival()?;
        at.crowd = Some(crowd.relocate_for_arrival(&sampler, ground, random)?);
    }
    if !crowd.arrival_support_ready(at.crowd.as_ref().unwrap(), ground)? {
        state.hold = Some("Relocated people's actual support is preparing");
        return Ok(false);
    }
    state.hold = None;
    state.complete_arrival();
    game.camera.fresh = true;
    Ok(true)
}
