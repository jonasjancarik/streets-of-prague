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

// src/settings.ts sends row ids and the original English Custom option
// names. Only fixed labels and bounded numeric choices may reach this path.
fn setting(edit: sop_app::settings::Edit) -> Option<(&'static str, &'static str)> {
    use sop_app::{
        persistence::graphics::{RoofEdit::*, ShadowEdit::*},
        settings::Edit::*,
    };
    let switch = |on: bool| if on { "on" } else { "off" };
    Some(match edit {
        ManualQuality(choice) => ("Graphics", choice.as_str()),
        Reflections(v) => ("Wet streets", v.as_str()),
        Water(on) => ("Water", if on { "waves" } else { "plain" }),
        Tunnels(v) => ("Tunnels", v.as_str()),
        TouchDrive(on) => ("Driving", if on { "stick" } else { "pedals" }),
        CrashSlowMo(on) => ("Crash slow motion", switch(on)),
        MotionBlur(on) => ("Motion blur when driving", switch(on)),
        Minimap(on) => ("Minimap", switch(on)),
        View(_) | Statistics(_) | StreamingMemory(_) | Population(_) => return None,
        Sharpness(i) => (
            "Custom: Sharpness",
            *[
                "Up to 0.75×",
                "Up to 1×",
                "Up to 1.5×",
                "Up to 2×",
                "The screen’s own, up to 3× (demanding)",
            ]
            .get(usize::from(i))?,
        ),
        StreetDistance(i) => (
            "Custom: View distance from the street",
            *[
                "250 m",
                "300 m",
                "400 m",
                "500 m",
                "700 m (demanding)",
                "1000 m (demanding)",
            ]
            .get(usize::from(i))?,
        ),
        Filtering(i) => (
            "Custom: Texture filtering",
            *["Off", "Half", "As made", "Double", "Most (16×)"].get(usize::from(i))?,
        ),
        Textures(half) => (
            "Custom: Texture resolution (from the next start)",
            *["Half", "Full"].get(usize::from(!half))?,
        ),
        GroundFine(n) => (
            "Custom: Ground mesh in new tiles",
            *["Coarse (4 m)", "Normal (2 m)", "Fine (1 m, demanding)"]
                .get([4, 2, 1].iter().position(|v| *v == n)?)?,
        ),
        Above(on) => (
            "Custom: Street models from above",
            *["Off", "When zoomed in (demanding)"].get(usize::from(on))?,
        ),
        Samples(n) => (
            "Custom: Smooth edges (MSAA)",
            *["Off", "4×"].get(usize::from(n == 4))?,
        ),
        Shadows(SunSize(n)) => (
            "Custom: Sun shadows",
            *[
                "Very coarse (512)",
                "Coarse (1024)",
                "Normal (2048)",
                "Sharp (4096)",
                "Sharpest (8192, demanding)",
            ]
            .get([512, 1024, 2048, 4096, 8192].iter().position(|v| *v == n)?)?,
        ),
        Shadows(Edges { blur, soft }) => (
            "Custom: Shadow edges",
            *["Crisp", "Soft", "Softer further off"].get(if soft {
                2
            } else {
                usize::from(blur == 2)
            })?,
        ),
        Shadows(EveryFrame(on)) => (
            "Custom: Sun shadow updates",
            *["About 40 times a second", "Every frame (demanding)"].get(usize::from(on))?,
        ),
        PeopleShadows(simple) => (
            "Custom: People’s shadows",
            *["Their own shape", "Simple"].get(usize::from(simple))?,
        ),
        Shadows(LampLevel(i)) => (
            "Custom: Shadows in lamplight",
            *[
                "None",
                "Soft under cars",
                "Cars",
                "Cars, people, trams and posts",
            ]
            .get(usize::from(i))?,
        ),
        Shadows(LampSize(n)) => (
            "Custom: Lamp shadow detail",
            *["Normal (1024)", "Sharp (2048)"].get(usize::from(n == 2048))?,
        ),
        LightFx(on) => (
            "Custom: Light beams and glints",
            if on { "On" } else { "Off" },
        ),
        Glow(on) => (
            "Custom: Glow round bright lights",
            if on { "On" } else { "Off" },
        ),
        Ambient(i) => (
            "Custom: AO (shade in corners and under cars)",
            *["Off", "Light", "Medium", "Strong"].get(usize::from(i))?,
        ),
        Probe(on) => (
            "Custom: Cars mirror the street",
            if on { "On" } else { "Off" },
        ),
        Look(on) => (
            "Custom: Grime, leaves and weathering",
            if on { "On" } else { "Off" },
        ),
        Roof(Detail(on)) => ("Custom: Detailed roofs", if on { "On" } else { "Off" }),
        Roof(Clutter(on)) => (
            "Custom: Chimneys and roof clutter",
            if on { "On" } else { "Off" },
        ),
        Canopy(on) => (
            "Custom: Leaves on tree crowns",
            if on { "On" } else { "Off" },
        ),
        StreetDetail(on) => (
            "Custom: Hedges and grass up close",
            if on { "On" } else { "Off" },
        ),
        CloseRelief(on) => (
            "Custom: Relief on kerbs, steps and rails",
            if on { "On" } else { "Off" },
        ),
        StreetModels(i) => (
            "Custom: Detailed models up close",
            *[
                "Lowest",
                "Low",
                "Medium",
                "High",
                "Ultra",
                "Furthest (demanding)",
            ]
            .get(usize::from(i))?,
        ),
    })
}
impl Statistics {
    pub fn setting(&mut self, name: &'static str, value: &'static str) {
        if let Some(s) = self.session.as_mut() {
            s.queue("setting", json!({"name":name,"value":value}));
        }
    }
    pub fn switch(&mut self, name: &'static str, on: bool) {
        self.setting(name, if on { "on" } else { "off" });
    }
    pub fn edit(&mut self, edit: sop_app::settings::Edit) {
        use sop_app::persistence::graphics::{POPULATION_CHIPS, PopulationKind};
        if self.session.is_none() {
            return;
        }
        if let Some((name, value)) = setting(edit) {
            self.setting(name, value);
        } else if let sop_app::settings::Edit::Population(p) = edit
            && p.valid()
        {
            let name = match p.kind {
                PopulationKind::Crowd => "Custom: People in the streets",
                PopulationKind::Traffic => "Custom: Moving cars",
            };
            if let Some(i) = POPULATION_CHIPS.iter().position(|n| *n == p.hundredths) {
                self.setting(
                    name,
                    [
                        "A quarter",
                        "Half",
                        "Three quarters",
                        "As usual",
                        "1.5× (demanding)",
                        "Double (demanding)",
                    ][i],
                );
            } else if let Some(s) = self.session.as_mut() {
                s.queue(
                    "setting",
                    json!({"name":name,"value":format!("{}×",p.factor())}),
                );
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn settings_exclude_statistics_and_native_memory() {
        use sop_app::settings::Edit;
        assert!(setting(Edit::Statistics(true)).is_none());
        assert!(setting(Edit::StreamingMemory(2)).is_none());
        assert_eq!(setting(Edit::Water(true)), Some(("Water", "waves")));
        assert_eq!(
            setting(Edit::StreetDistance(2)),
            Some(("Custom: View distance from the street", "400 m"))
        );
    }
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
