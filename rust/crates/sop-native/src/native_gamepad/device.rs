//! Actual native mapped device reader. Source normalization lives in the parent.
//! The selected controller (first connected mapped pad) is also the one
//! vibration target; see the sibling haptics module.
use super::Raw;
use super::haptics::{Kind, Rumble, RumbleStatus};
use gilrs::{Axis, Button, EventType, Gilrs, GilrsBuilder, MappingSource};

pub struct Device {
    backend: Option<Gilrs>,
    error: Option<String>,
    rumble: Rumble,
    pub saturated: bool,
}
impl Device {
    pub fn new(enabled: bool) -> Self {
        let off = |error: Option<String>| Self {
            backend: None,
            error,
            rumble: Rumble::new(false),
            saturated: false,
        };
        if !enabled {
            return off(None);
        }
        // gilrs 0.11.2 GilrsBuilder::build: force feedback (its default) only
        // starts the one 50 ms effect thread; no build error depends on it, so
        // a failed build is a failed reader. Per-pad support is decided later.
        match GilrsBuilder::new()
            .with_default_filters(false)
            .with_force_feedback(true)
            .build()
        {
            Ok(backend) => Self {
                backend: Some(backend),
                error: None,
                rumble: Rumble::new(true),
                saturated: false,
            },
            Err(error) => {
                tracing::warn!(%error,"native gamepad reader unavailable");
                off(Some(error.to_string()))
            }
        }
    }
    pub fn error(&self) -> Option<&str> {
        self.error.as_deref()
    }
    pub fn enabled(&self) -> bool {
        self.backend.is_some()
    }
    /// One bounded pulse on the selected controller; false when none accepts it.
    pub fn rumble(&mut self, kind: Kind) -> bool {
        self.backend.is_some() && self.rumble.play(kind)
    }
    /// No reader, no force feedback, or a selected controller without it.
    /// With no controller selected the preference alone is reported.
    pub fn rumble_unsupported(&self) -> bool {
        self.backend.is_none() || self.rumble.unsupported()
    }
    /// Cancel any pulse in progress on the selected controller.
    pub fn stop_rumble(&mut self) {
        self.rumble.stop();
    }
    pub fn rumble_status(&self) -> serde_json::Value {
        let RumbleStatus {
            support,
            controller,
            active,
            played,
            errors,
            last_error,
            tick_ms,
        } = self.rumble.status();
        // last_kind: the pulse a stop would cancel (it may already have ended).
        serde_json::json!({"support":support,"controller":controller,"last_kind":active,
            "backend_played":played,"errors":errors,"last_error":last_error,
            "tick_ms":tick_ms,"hardware_qualified":false})
    }
    pub fn poll(&mut self) -> Option<Raw> {
        let backend = self.backend.as_mut()?;
        self.saturated = false;
        // Bound native event drain. Backpressure releases gameplay rather than using stale axes.
        let mut drained = false;
        for _ in 0..1024 {
            let Some(event) = backend.next_event() else {
                drained = true;
                break;
            };
            // A replug can reuse the same slot before the queue is empty.
            // Publish one release sample and drop effects bound to the old pad.
            if matches!(event.event, EventType::Disconnected)
                && self.rumble.selected() == Some(event.id)
            {
                self.rumble.select(backend, None);
                return None;
            }
        }
        if !drained {
            self.saturated = true;
            self.rumble.select(backend, None);
            return None;
        }
        let selected = backend
            .gamepads()
            .find(|(_, p)| p.is_connected() && p.mapping_source() != MappingSource::None)
            .map(|(id, _)| id);
        // Same identity for vibration; a disconnect or change releases effects.
        self.rumble.select(backend, selected);
        let id = selected?;
        let p = backend.gamepad(id);
        let mut buttons = 0;
        for (i, b) in [
            Button::South,
            Button::East,
            Button::West,
            Button::North,
            Button::LeftTrigger,
            Button::RightTrigger,
            Button::LeftTrigger2,
            Button::RightTrigger2,
            Button::Select,
            Button::Start,
            Button::LeftThumb,
            Button::RightThumb,
            Button::DPadUp,
            Button::DPadDown,
            Button::DPadLeft,
            Button::DPadRight,
        ]
        .into_iter()
        .enumerate()
        {
            if p.is_pressed(b) {
                buttons |= 1 << i;
            }
        }
        // Axis-to-D-pad filtering was disabled along with hardware dead zones.
        for (axis, positive, negative) in [(Axis::DPadX, 15, 14), (Axis::DPadY, 12, 13)] {
            let v = p.value(axis);
            if v > 0.5 {
                buttons |= 1 << positive;
            } else if v < -0.5 {
                buttons |= 1 << negative;
            }
        }
        let triggers = [Button::LeftTrigger2, Button::RightTrigger2]
            .map(|b| p.button_data(b).map_or(0., |v| f64::from(v.value())));
        Some(Raw {
            id: id.into(),
            axes: [
                f64::from(p.value(Axis::LeftStickX)),
                -f64::from(p.value(Axis::LeftStickY)),
                f64::from(p.value(Axis::RightStickX)),
                -f64::from(p.value(Axis::RightStickY)),
            ],
            buttons,
            triggers,
        })
    }
}
