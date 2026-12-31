//! Silent diagnostic pacing only. A successful comparison still needs real
//! equal tickets, publication counts, poses, controls and draw histories.
//! Never service two requests together or substitute a stored Status.
use crate::{App, Command, Event};
use std::time::{Duration, Instant};
use winit::event_loop::{ActiveEventLoop, ControlFlow};

// The first accepted step consumes the startup count. The scene
// remains under observation until its epoch changes. Use this same
// boundary for streamed demand and the per-credit motion trace.
pub(super) fn observes_scene(pending: Option<u16>, replay: Option<u32>, scene: u32) -> bool {
    pending.is_some() || replay == Some(scene)
}

#[derive(Default)]
pub(super) struct Pump {
    draw: bool,
    waiting: Option<(Instant, Box<Event>)>,
}

impl Pump {
    pub(super) fn idle(&self) -> bool {
        !self.draw && self.waiting.is_none()
    }
}

impl App {
    fn replay_running(&self) -> bool {
        self.replay_epoch == Some(self.scene_epoch) && !self.exit_requested
    }

    pub(super) fn replay_busy(&self) -> bool {
        self.physics.pending_jobs() != 0
            // A live bus birth and its random draws wait for the real
            // destination display. Settle the decoder before publication.
            || self.bus_service.owner.as_ref().is_some_and(|b|b.pool.decoding())
            || self.streaming.as_ref().is_some_and(|s| s.replay_workers_busy())
    }

    pub(super) fn replay_command(
        &mut self,
        command: Command,
        reply: tokio::sync::oneshot::Sender<serde_json::Value>,
        event_loop: &ActiveEventLoop,
    ) {
        let closing = matches!(&command, Command::Shutdown);
        if !closing && self.replay_running() {
            if self.replay_pump.waiting.is_some() {
                let _ = reply.send(serde_json::json!({"error":"overlapping replay request"}));
                return;
            }
            if self.replay_pump.draw || self.replay_busy() {
                self.replay_pump.waiting = Some((Instant::now(),Box::new(Event::Command(command,reply))));
                return;
            }
        }
        let value = self.command(command,event_loop);
        if !closing && self.replay_running() {
            self.replay_pump.draw = true;
        }
        let _ = reply.send(value);
    }

    // One ordinary redraw per command, including attempts that retain a frame.
    // The Winit queue may coalesce requests or issue unsolicited redraws.
    pub(super) fn admit_replay_draw(&mut self) -> bool {
        if self.replay_running() {
            if self.replay_busy() { return false; }
            return std::mem::take(&mut self.replay_pump.draw);
        }
        true
    }

    pub(super) fn wait_replay_draw(&mut self, event_loop: &ActiveEventLoop) -> bool {
        if !self.replay_running() {
            // A saved-game commit can replace the epoch while the next
            // observer request is queued behind the previous scene's draw.
            // Retire that draw, but answer the request from the new scene.
            self.replay_pump.draw = false;
            if !self.exit_requested && let Some((_,event)) = self.replay_pump.waiting.take() {
                let Event::Command(cmd,reply) = *event else { unreachable!() };
                self.replay_command(cmd,reply,event_loop);
            }
            return false;
        }
        if self.replay_pump.waiting.as_ref().is_some_and(|(at,_)| at.elapsed()>Duration::from_secs(12)) {
            self.fail(event_loop,"diagnostic replay worker or redraw deadline".into());
            return true;
        }
        if self.replay_busy() {
            event_loop.set_control_flow(ControlFlow::WaitUntil(Instant::now()+Duration::from_millis(2)));
            return true;
        }
        if !self.replay_pump.draw {
            if let Some((_,event)) = self.replay_pump.waiting.take() {
                let Event::Command(cmd,reply) = *event else { unreachable!() };
                self.replay_command(cmd,reply,event_loop);
            } else {
                event_loop.set_control_flow(ControlFlow::WaitUntil(Instant::now()+Duration::from_millis(16)));
                return true;
            }
        }
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn first_and_subsequent_credits_observe_the_same_scene_after_publication() {
        assert!(!observes_scene(None, None, 1));
        assert!(observes_scene(Some(96), None, 1));
        assert!(observes_scene(None, Some(1), 1));
        assert!(!observes_scene(None, Some(1), 2));
        assert!(observes_scene(Some(96), None, 2));
        assert!(observes_scene(None, Some(2), 2));
    }

    #[test]
    fn buffered_request_keeps_the_windowless_pump_awake_after_publication() {
        let mut pump = Pump::default();
        assert!(pump.idle());
        pump.draw = true;
        assert!(!pump.idle());
        let (tx, _rx) = tokio::sync::oneshot::channel();
        pump.waiting = Some((Instant::now(), Box::new(Event::Command(Command::Status, tx))));
        pump.draw = false;
        assert!(!pump.idle());
        pump.waiting = None;
        assert!(pump.idle());
    }
}
