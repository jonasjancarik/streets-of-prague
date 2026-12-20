//! Recomputed for the current queue. No ownership, demand or retained graph pins.
use super::{Coverage, TileId};
use sop_core::network::{DriveEdge, DriveGraph, level_on_lane, project};
use std::sync::Arc;

#[derive(Default)]
pub struct RoadAhead {
    tiles: [Option<(TileId, u16)>; 8],
}

impl RoadAhead {
    /// Travel time in milliseconds, with one second of uncertainty per turn.
    pub fn rank(&self, id: TileId) -> u16 {
        self.tiles
            .iter()
            .flatten()
            .find(|r| r.0 == id)
            .map_or(u16::MAX, |r| r.1)
    }

    fn note(&mut self, tile: TileId, ms: u16) {
        if let Some(row) = self.tiles.iter_mut().flatten().find(|r| r.0 == tile) {
            row.1 = row.1.min(ms);
        } else if let Some(slot) = self.tiles.iter_mut().find(|r| r.is_none()) {
            *slot = Some((tile, ms));
        }
    }

    pub fn predict(
        coverage: &Coverage,
        graph: &DriveGraph,
        local: &[Arc<DriveEdge>],
        point: [f64; 2],
        velocity: [f64; 2],
        level: Option<i32>,
    ) -> Self {
        Self::plan(|p| coverage.at(p), graph, local, point, velocity, level)
    }

    fn plan(
        at: impl Fn([f64; 2]) -> Option<TileId>,
        graph: &DriveGraph,
        local: &[Arc<DriveEdge>],
        [x, y]: [f64; 2],
        [vx, vy]: [f64; 2],
        level: Option<i32>,
    ) -> Self {
        let mut result = Self::default();
        let speed = vx.hypot(vy);
        if !speed.is_finite() || speed < 6. || !x.is_finite() || !y.is_finite() || local.len() > 512
        {
            return result;
        }
        let Some(home) = at([x, y]) else {
            return result;
        };
        let mut best = None;
        let mut score = f64::INFINITY;
        let mut remaining = 8192usize;
        for edge in local {
            let path = edge.path();
            let Some(left) = remaining.checked_sub(path.pts().len()) else {
                return result;
            };
            remaining = left;
            if !graph.owns_edge(edge)
                || edge.refs() == 0
                || edge
                    .lane_levels()
                    .or(edge.raw().levels.as_deref())
                    .is_some_and(|l| l.len() > 64)
            {
                continue;
            }
            let p = project(path, x, y, 0., path.length());
            if p.d > 12. || level.is_some_and(|l| level_on_lane(edge, p.s).unwrap_or(0) != l) {
                continue;
            }
            let align = (vx * p.ang.cos() + vy * p.ang.sin()) / speed;
            let cost = p.d + 10. * (1. - align);
            if align >= 0.65 && cost < score {
                score = cost;
                best = Some((edge.as_ref(), p.s));
            }
        }
        let Some((edge, s)) = best else { return result };
        // Breadth first, at most twelve edge visits even on short loops.
        let mut work = [(edge, s, 0., 0u16); 12];
        let mut len = 1;
        let reach = (speed * 6.).min(150.);
        for i in 0..work.len() {
            if i >= len {
                break;
            }
            let (edge, start, travel, penalty) = work[i];
            let path = edge.path();
            let span = (path.length() - start).min(reach - travel);
            let steps = (span / 10.).ceil() as usize;
            for k in 1..=steps {
                let d = (k as f64 * 10.).min(span);
                let p = path.at(start + d);
                if let Some(tile) = at([p.x, p.y])
                    && tile != home
                {
                    result.note(tile, penalty + ((travel + d) * 1000. / speed) as u16);
                }
            }
            let distance = travel + path.length() - start;
            if distance >= reach || len == work.len() {
                continue;
            }
            let exits = graph.outgoing(&edge.raw().v);
            if exits.len() > 16 {
                continue;
            }
            let heading = path.at(path.length()).ang;
            for next in exits {
                if len == work.len() {
                    break;
                }
                if next.raw().v == edge.raw().u || next.refs() == 0 {
                    continue;
                }
                let dot = (next.path().at(0.).ang - heading).cos();
                if dot < -0.5 {
                    continue;
                }
                let extra = if dot < 0.85 { 1000 } else { 0 };
                work[len] = (next.as_ref(), 0., distance, penalty + extra);
                len += 1;
            }
        }
        result
    }
}
