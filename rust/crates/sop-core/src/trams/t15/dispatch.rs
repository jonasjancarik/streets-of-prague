//! Local simulation of the request and channel assignment on DORIS.
//! No microphone, network or real dispatch. See docs/tram-15t-references.md.
use super::{Panel, Supply};

#[derive(Clone, Copy, Default, PartialEq, Eq, Debug, serde::Serialize)]
#[repr(u8)]
pub enum Channel {
    #[default]
    Idle,
    Traffic,
    Vehicle,
    Operations,
    Priority,
}

#[derive(Clone, Copy, Debug, Default, serde::Serialize)]
pub struct Radio {
    pub channel: Channel,
    pub connected: bool,
    age: f32,
}

// Game timings. A routine request goes through allocation. A priority
// call supersedes it and does not wait in the ordinary queue.
const ALLOCATION: f32 = 1.5;
const SESSION: f32 = 45.;

impl Radio {
    pub fn code(self) -> u32 {
        self.channel as u32 | (u32::from(self.connected) << 3)
    }

    pub(super) fn tick(&mut self, dt: f32) {
        if self.channel == Channel::Idle {
            return;
        }
        self.age += dt;
        if self.age >= SESSION {
            *self = Self::default();
        } else if self.age >= ALLOCATION {
            self.connected = true;
        }
    }
}

impl Panel {
    pub fn apex_powered(&self) -> bool {
        matches!(self.supply, Supply::Standby | Supply::Traction) && self.equipment.reboot == 0.
    }

    pub fn end_radio(&mut self) {
        self.radio = Radio::default();
    }

    pub fn dispatch_menu(&mut self) {
        if !self.apex_powered() {
            return;
        }
        if self.terminal != 2 {
            self.terminal = 2;
        } else if self.radio.channel != Channel::Idle {
            self.end_radio();
        } else {
            self.terminal = 0;
        }
    }

    pub fn request_channel(&mut self, channel: Channel) {
        if !self.apex_powered() || channel == Channel::Idle {
            return;
        }
        let priority = channel == Channel::Priority;
        if !priority && (self.terminal != 2 || self.radio.channel != Channel::Idle) {
            return;
        }
        self.terminal = 2;
        if self.radio.channel != channel {
            self.radio = Radio {
                channel,
                connected: priority,
                age: 0.,
            };
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn allocation_preemption_and_cancellation_are_separate_from_braking() {
        let mut p = Panel::default();
        p.request_channel(Channel::Vehicle);
        assert_eq!(p.radio.code(), 0, "glass key hidden");
        p.dispatch_menu();
        p.request_channel(Channel::Vehicle);
        p.tick(1.);
        assert_eq!(p.radio.code(), 2);
        p.tick(0.6);
        assert_eq!(p.radio.code(), 10);
        p.terminal = 1;
        p.request_channel(Channel::Priority);
        assert_eq!(p.radio.code(), 12);
        assert_eq!(p.terminal, 2);
        assert!(!p.interlocked());
        p.request_channel(Channel::Operations);
        assert_eq!(p.radio.code(), 12);
        p.dispatch_menu();
        assert_eq!(p.radio.code(), 0);
        p.request_channel(Channel::Traffic);
        p.tick(46.);
        assert_eq!(p.radio.code(), 0);
        p.dispatch_menu();
        assert_eq!(p.terminal, 0);
    }

    #[test]
    fn no_stale_connection_on_restart() {
        let mut p = Panel::default();
        p.request_channel(Channel::Priority);
        p.power(Supply::Off, 0.);
        p.request_channel(Channel::Priority);
        assert_eq!(p.radio.code(), 0);
        assert_eq!(p.terminal, 0);
        p.power(Supply::Standby, 0.);
        p.equipment.reboot = 1.;
        p.dispatch_menu();
        p.request_channel(Channel::Priority);
        assert_eq!(p.radio.code(), 0);
        assert_eq!(p.terminal, 0);
    }
}
