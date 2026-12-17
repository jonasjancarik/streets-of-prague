//! Anonymous, bounded native equivalents of startup.ts and telemetry.ts.
//! No URLs, filenames, driver messages, raw errors or save fields on the wire.
use super::{Session, Statistics};
use serde_json::{Value, json};
use std::time::Instant;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Milestone {
    Begun,
    Menu,
    Click,
    Playable,
    Failed,
    Left,
}
#[derive(Clone, Copy)]
pub(crate) enum Fault {
    Startup,
    Device,
    Runtime,
}

#[derive(Default)]
pub(super) struct Lifecycle {
    launched: Option<Instant>,
    menu: Option<u64>,
    click: Option<u64>,
    ended: bool,
    faults: u8,
    pub(super) packets: Vec<(&'static str, Value)>,
}
impl Lifecycle {
    fn milestone(&mut self, step: Milestone, ms: u64) -> Option<Value> {
        use Milestone::*;
        if self.ended {
            return None;
        }
        let (name, stage) = match step {
            Begun => ("begun", "boot"),
            Menu if self.menu.is_none() => {
                self.menu = Some(ms);
                ("menu-ready", "menu")
            }
            Click if self.click.is_none() => {
                self.click = Some(ms);
                ("start-clicked", "menu")
            }
            Menu | Click => return None,
            Playable => ("playable", "play"),
            Failed | Left => (
                if step == Failed {
                    "failed"
                } else {
                    "left-before-play"
                },
                if self.click.is_some() {
                    "move"
                } else if self.menu.is_some() {
                    "menu"
                } else {
                    "boot"
                },
            ),
        };
        self.ended = matches!(step, Playable | Failed | Left);
        Some(json!({"milestone":name,"stage":stage,"elapsedMs":ms,
            "menuReadyMs":self.menu.unwrap_or(0),"startClickMs":self.click.unwrap_or(0),
            "afterClickMs":self.click.map_or(0,|t|ms.saturating_sub(t))}))
    }
    fn fault(&mut self, f: Fault) -> Option<Value> {
        let bit = 1 << f as u8;
        if self.faults & bit != 0 || self.faults.count_ones() >= 5 {
            return None;
        }
        self.faults |= bit;
        let (kind, message, place) = match f {
            Fault::Device => ("graphics lost", "wgpu device lost", "renderer"),
            Fault::Startup => ("startup", "native initialization failed", "startup"),
            Fault::Runtime => ("error", "native session stopped", "game"),
        };
        Some(json!({"kind":kind,"message":message,"where":place,"renderer":"wgpu"}))
    }
}
impl Session {
    fn queue(&mut self, event: &'static str, fields: Value) {
        if self.life.packets.len() < 32 {
            self.life.packets.push((event, fields));
            self.pending = true;
        }
    }
}
impl Statistics {
    pub fn launched(&mut self, at: Instant) {
        if let Some(s) = self.session.as_mut() {
            s.life.launched = Some(at);
        }
        self.milestone(Milestone::Begun);
    }
    pub fn milestone(&mut self, step: Milestone) {
        if let Some(s) = self.session.as_mut()
            && !s.life.ended
            && let Some(start) = s.life.launched
            && let Some(fields) = s
                .life
                .milestone(step, (start.elapsed().as_secs_f64() * 1000.).round() as u64)
        {
            s.queue("startup", fields);
        }
    }
    pub fn fault(&mut self, f: Fault) {
        if let Some(s) = self.session.as_mut()
            && let Some(fields) = s.life.fault(f)
        {
            s.queue("error", fields);
        }
    }
    pub fn camera(&mut self, view: sop_core::play::View, initial: bool) {
        if let Some(s) = self.session.as_mut() {
            let name = if initial {
                "Camera view at start"
            } else {
                "Camera view"
            };
            let value = match view {
                sop_core::play::View::Overhead => "overhead",
                sop_core::play::View::Eye => "first",
                sop_core::play::View::Third => "third",
            };
            s.queue("setting", json!({"name":name,"value":value}));
        }
    }
    pub fn knocked(&mut self, n: u64) {
        if let Some(s) = self.session.as_mut() {
            s.totals.knocked = s.totals.knocked.saturating_add(n);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn click_once_and_terminal_steps_are_exclusive() {
        use Milestone::*;
        let mut life = Lifecycle::default();
        assert!(life.milestone(Menu, 1500).is_some());
        assert!(life.milestone(Click, 2100).is_some());
        assert!(life.milestone(Click, 2200).is_none());
        let end = life.milestone(Playable, 2400).unwrap();
        assert_eq!(end["afterClickMs"], 300);
        assert!(life.milestone(Left, 2500).is_none());
        assert!(life.fault(Fault::Device).is_some());
        assert!(life.fault(Fault::Device).is_none());
    }
}
