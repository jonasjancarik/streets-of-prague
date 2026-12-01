//! Actual native mapped device reader. Source normalization lives in the parent.
use super::Raw;
use gilrs::{Axis, Button, Gilrs, GilrsBuilder, MappingSource};

pub struct Device {
    backend: Option<Gilrs>,
    error: Option<String>,
    pub saturated: bool,
}
impl Device {
    pub fn new(enabled: bool) -> Self {
        if !enabled {
            return Self {
                backend: None,
                error: None,
                saturated: false,
            };
        }
        match GilrsBuilder::new()
            .with_default_filters(false)
            .with_force_feedback(false)
            .build()
        {
            Ok(backend) => Self {
                backend: Some(backend),
                error: None,
                saturated: false,
            },
            Err(error) => {
                tracing::warn!(%error,"native gamepad reader unavailable");
                Self {
                    backend: None,
                    error: Some(error.to_string()),
                    saturated: false,
                }
            }
        }
    }
    pub fn error(&self) -> Option<&str> {
        self.error.as_deref()
    }
    pub fn enabled(&self) -> bool {
        self.backend.is_some()
    }
    pub fn poll(&mut self) -> Option<Raw> {
        let backend = self.backend.as_mut()?;
        self.saturated = false;
        // Bound native event drain. Backpressure releases gameplay rather than using stale axes.
        let mut drained = false;
        for _ in 0..1024 {
            if backend.next_event().is_none() {
                drained = true;
                break;
            }
        }
        if !drained {
            self.saturated = true;
            return None;
        }
        let (id, p) = backend
            .gamepads()
            .find(|(_, p)| p.is_connected() && p.mapping_source() != MappingSource::None)?;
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
