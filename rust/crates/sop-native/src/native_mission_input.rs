//! A retained city tick already owns its sampled controls, random stream and
//! mission callbacks. Deliver later edges at the next complete frame boundary.
use crate::{
    App,
    native_mission_dialog::{Key, PictureKey},
};
use sop_app::mvp::MissionAction;
use sop_core::taxi_mission::State;

enum Edge {
    Card(MissionAction, (u64, State, bool)),
    Line(Key, PictureKey),
}
#[derive(Default)]
pub(super) struct Pending {
    epoch: u32,
    edges: [Option<Edge>; 8],
}
impl Pending {
    fn push(&mut self, epoch: u32, edge: Edge) -> anyhow::Result<bool> {
        if self.epoch != epoch {
            *self = Self::default();
            self.epoch = epoch;
        }
        let slot = self
            .edges
            .iter_mut()
            .find(|e| e.is_none())
            .ok_or_else(|| anyhow::anyhow!("job input queue full during city preparation"))?;
        *slot = Some(edge);
        Ok(true)
    }
}

impl App {
    pub(super) fn retain_job(&mut self, action: MissionAction) -> anyhow::Result<bool> {
        let Some(runtime) = &self.missions else {
            return Ok(false);
        };
        if runtime.dialog_active() {
            return Ok(false);
        }
        self.mission_edges
            .push(self.scene_epoch, Edge::Card(action, runtime.input_card()))
    }

    pub(super) fn retain_line(&mut self, key: Key) -> anyhow::Result<bool> {
        let Some(line) = self.missions.as_ref().and_then(|m| m.picture_key()) else {
            return Ok(false);
        };
        if key == Key::Other {
            return Ok(true);
        }
        self.mission_edges
            .push(self.scene_epoch, Edge::Line(key, line))
    }

    pub(super) fn finish_mission_input(&mut self) {
        if self.mission_edges.edges[0].is_none() || self.profile_frame_pending() {
            return;
        }
        let pending = std::mem::take(&mut self.mission_edges);
        if pending.epoch != self.scene_epoch
            || self.fixed_frame_held()
            || self.exit_requested
            || self.exit_after_source.is_some()
            || self.photo.active()
            || self.navigation_map.active()
            || self.metro_trip.active()
        {
            return;
        }
        for edge in pending.edges.into_iter().flatten() {
            let Some(m) = &self.missions else { break };
            let result = match edge {
                Edge::Card(action, (id, state, confirming)) if !m.dialog_active() => {
                    let current = m.input_card();
                    // A second deliberate J may confirm the first J in this
                    // batch. An expired confirmation cannot start a new one.
                    if (current.0, current.1) != (id, state) || confirming && !current.2 {
                        continue;
                    }
                    self.mission_input(action)
                }
                Edge::Line(key, line) if m.picture_matches(&line) => self.mission_dialog_key(key),
                _ => continue,
            };
            if let Err(error) = result {
                tracing::warn!(%error, "retained mission input refused");
                break;
            }
        }
    }
}
