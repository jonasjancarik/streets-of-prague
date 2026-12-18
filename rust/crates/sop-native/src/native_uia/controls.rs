//! One immutable description per published row. The UI thread is the only
//! writer of the picture. COM methods can only request a validated action.
use crate::native_pointer::Panel;
use sop_app::persistence::preferences::Bus;

#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) enum Kind {
    Button,
    Choice,
    Switch(bool),
    Slider {
        value: i32,
        min: i32,
        max: i32,
        step: i32,
    },
}

#[derive(Clone, PartialEq, Debug)]
pub(super) struct Control {
    pub item: usize,
    // Optional radio controls shift the same bus to a different item.
    pub bus: Option<Bus>,
    pub name: String,
    pub value: String,
    pub kind: Kind,
    pub enabled: bool,
    pub focused: bool,
    pub rect: [f64; 4],
}

#[derive(Clone, PartialEq, Default)]
pub(super) struct Picture {
    pub panel: Panel,
    pub page: u8,
    pub bounds: [f64; 4],
    pub controls: Vec<Control>,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) enum Action {
    Focus,
    Activate,
    Set(i32),
}

#[derive(Default)]
pub(super) struct Tree {
    pub picture: Picture,
    pub generation: u64,
    pending: Option<(usize, Action)>,
}

impl Tree {
    // A changed focus or reading doesn't replace the accessible element.
    // Leaving the page (even temporarily) or scrolling a different mixer
    // item into the same row must retire the previous runtime IDs.
    pub fn publish(&mut self, next: Picture) -> (bool, Option<usize>) {
        let old = &self.picture;
        let changed = old.panel != next.panel
            || old.page != next.page
            || old.controls.len() != next.controls.len()
            || old.controls.iter().zip(&next.controls).any(|(a, b)| {
                a.item != b.item
                    || a.bus != b.bus
                    || a.name != b.name
                    || std::mem::discriminant(&a.kind) != std::mem::discriminant(&b.kind)
            });
        if changed {
            self.generation = self.generation.wrapping_add(1);
            self.pending = None;
        }
        let focused = next.controls.iter().position(|c| c.focused);
        let announce = changed || focused != old.controls.iter().position(|c| c.focused);
        if let Some((i, _)) = self.pending
            && (announce || old.controls.get(i) != next.controls.get(i))
        {
            self.pending = None;
        }
        self.picture = next;
        (changed, focused.filter(|_| announce))
    }
    pub fn enqueue(&mut self, index: usize, action: Action) -> bool {
        // Screen readers can focus and immediately invoke the same control.
        // Every action focuses its target. Never merge two activations.
        if let Some((i, queued)) = self.pending
            && (i != index
                || !matches!(
                    (queued, action),
                    (Action::Focus, _) | (Action::Set(_), Action::Set(_))
                ))
        {
            return false;
        }
        self.pending = Some((index, action));
        true
    }
    pub fn take(&mut self) -> Option<(Control, Action)> {
        let (index, action) = self.pending.take()?;
        Some((self.picture.controls.get(index)?.clone(), action))
    }
}

pub(super) fn boolean(value: &str) -> Option<bool> {
    match value {
        "ON" | "On" | "Zapnuto" | "Zapnutý" => Some(true),
        "OFF" | "Off" | "Vypnuto" | "Vypnutý" => Some(false),
        _ => None,
    }
}

// Read the exact snapped values that the panel is displaying. The station
// labels can be longer than the mixer column and can contain whitespace.
pub(super) fn mixer(
    panel: Panel,
    item: usize,
    bus: Option<Bus>,
    line: &str,
) -> Option<(String, String, Kind)> {
    let core = line.strip_suffix(" [<] [>]").unwrap_or(line).trim();
    let (min, max, step) = match (panel, item) {
        (Panel::Audio, _) if bus.is_some() => (0, 200, 5),
        (Panel::Camera, 0) => (45, 80, 1),
        (Panel::Camera, 1) => (25, 200, 5),
        (Panel::Camera, 2) => {
            let (name, value) = core.split_at_checked(core.char_indices().nth(20)?.0)?;
            return (!value.trim().is_empty())
                .then(|| (name.trim().into(), value.trim().into(), Kind::Choice));
        }
        (Panel::Audio, _) => {
            // The writer separates even long translated labels from their value
            // with two spaces. Only the station distribution has a choice value.
            let (name, value) = core.rsplit_once("  ")?;
            let kind = match value {
                "EQUAL CHANCE" | "BY AUDIENCE" | "Stejná šance" | "Dle posluchačů" => {
                    Kind::Choice
                }
                _ => Kind::Switch(boolean(value)?),
            };
            return Some((name.trim().into(), value.into(), kind));
        }
        _ => return None,
    };
    let (label, unit) = core.rsplit_once(' ')?;
    let (name, number) = label.trim_end().rsplit_once(' ')?;
    let value = number.parse::<i32>().ok()?;
    if !(min..=max).contains(&value)
        || (value - min) % step != 0
        || if min == 45 {
            !matches!(unit, "degrees" | "stupňů")
        } else {
            unit != "%"
        }
    {
        return None;
    }
    Some((
        name.trim().into(),
        format!("{value} {unit}"),
        Kind::Slider {
            value,
            min,
            max,
            step,
        },
    ))
}
