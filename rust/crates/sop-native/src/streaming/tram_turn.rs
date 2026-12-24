//! When tram tracks get a turn among the tiles that load around the player.
use super::*;

/// Tracks this close to the player's way go ahead of map tiles in the distance.
pub(super) const TRAM_REACH: f64 = 90.;
/// How far ahead of the player tracks are looked for, in seconds and metres.
const TRAM_AHEAD: (f64, f64) = (10., 250.);
/// From the player to where the current movement leads.
pub(super) fn tram_way(player: [f64; 2], velocity: Option<[f64; 2]>) -> [[f64; 2]; 2] {
    let [vx, vy] = velocity.filter(|v| v.iter().all(|v| v.is_finite())).unwrap_or_default();
    let speed = vx.hypot(vy);
    let time = if speed > 0. { TRAM_AHEAD.0.min(TRAM_AHEAD.1 / speed) } else { 0. };
    [player, [player[0] + vx * time, player[1] + vy * time]]
}

impl Streaming {
    /// Tracks may load beside one map tile, but never ahead of the ground under
    /// the player or of anything the player's own page or vehicle waits for.
    /// A page being replaced by a finer one doesn't hold them up: that takes ten
    /// seconds and more after a start, and its tracks are laid again in an instant.
    pub(super) fn tram_turn(&self, physics: Option<&crate::native_physics_main::State>) -> bool {
        !self.memory.pressure() && self.required_gpu.complete && !self.actor_gpu_waiting()
            && self.parking_wire_priority().is_none() && !self.worker_pool.priority() && self.overlay_ground.current(&self.cache)
            && physics.is_none_or(|p| !p.needs_cpu_preparation(&self.cache))
            && self.cache.residents().all(|r| !r.required() || r.readiness != Readiness::Queued)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn the_way_leads_ahead_by_time_and_stays_within_a_tile() {
        assert_eq!(tram_way([3., 4.], None), [[3., 4.]; 2]);
        assert_eq!(tram_way([3., 4.], Some([0., 0.])), [[3., 4.]; 2]);
        assert_eq!(tram_way([3., 4.], Some([f64::NAN, 1.])), [[3., 4.]; 2]);
        assert_eq!(tram_way([0., 0.], Some([0., 10.])), [[0., 0.], [0., 100.]]);
        let [_, fast] = tram_way([0., 0.], Some([30., 40.]));
        assert!((fast[0] - 150.).abs() < 1e-9 && (fast[1] - 200.).abs() < 1e-9);
    }
}
