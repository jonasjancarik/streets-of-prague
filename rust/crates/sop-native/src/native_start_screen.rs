//! Native host state for the shared Source start screen (sop_app::start).
//! The screen is the pause/clock/input owner from launch until the chosen game
//! is live: a fresh cold startup is held unpublished, Continue converts it into
//! the established startup restore of the Source `auto` slot, and a new game
//! applies its Source choices before the held scene publishes; its Place
//! re-aims the held cold startup (native_start_place). No second Game, Scene,
//! clock, map or save path exists here.
use sop_app::start::{Choice, Screen};

/// Ordinary interactive launches show the start screen. Scripted correctness,
/// test-API, capture, benchmark and explicit `--resume` runs keep their
/// established direct start unless a scenario asks for it with `on`.
#[derive(Clone, Copy, Debug, Default)]
pub struct Launch {
    pub scripted: bool,
    pub test_api: bool,
    pub frames: bool,
    pub capture: bool,
    pub benchmark: bool,
    pub metrics: bool,
    pub lifecycle: bool,
    pub foundation: bool,
    pub resume: bool,
}
pub fn wanted(request: &str, l: Launch) -> Result<bool, &'static str> {
    match request {
        "off" => Ok(false),
        "on" if l.foundation || l.resume || l.benchmark || l.lifecycle => Err(
            "--start-screen on needs the playable MVP without --resume, benchmarks or lifecycle smoke",
        ),
        "on" => Ok(true),
        _ => Ok(!(l.scripted
            || l.test_api
            || l.frames
            || l.capture
            || l.benchmark
            || l.metrics
            || l.lifecycle
            || l.foundation
            || l.resume)),
    }
}
#[derive(Default)]
pub struct Flow {
    pub next_departure: Option<sop_core::trams::line9::Departure>,
    pub poster: crate::native_start_poster::State,
    pub screen: Screen,
    /// Quit was chosen on the home page.
    pub quit: bool,
    pub weather_requested: bool,
    /// The pressed choice, until the host has applied it.
    pub pending: Option<Choice>,
    /// The choice is applied (new game) or converted into the startup restore
    /// (Continue): the held scene may publish; the screen waits for play.
    pub released: bool,
    /// Continue's slot read in flight (serial).
    pub reading: Option<u64>,
    pub serial: u64,
    /// Why the host is still waiting after the button (status only).
    pub wait: Option<&'static str>,
    /// Paid fresh-held preview/candidate storage until its real cold Scene publishes.
    pub fresh_credit: Option<sop_core::network::GraphMemory>,
    /// Source Character: which actual body dresses SELF (native_character).
    pub character: crate::native_character::Host,
    /// Source picker pictures (native_character_portraits) and this frame's
    /// poster quads (retained storage).
    pub portraits: crate::native_character_portraits::Portraits<
        crate::native_character_portraits_main::Credit,
    >,
    pub portrait_quads: Vec<sop_render::portraits::Quad>,
    /// Source Place: this launch's random street, the link, the picked spot
    /// and the start map's state (native_start_place).
    pub place: crate::native_start_place::State,
}
impl Flow {
    /// The screen owns the pause and holds the unpublished startup scene.
    pub fn holds(&self) -> bool {
        self.screen.is_open() && !self.released
    }
    /// What the poster shows beside the menu.
    pub fn poster_side(&self) -> sop_render::start_poster::Side {
        use sop_render::start_poster::Side;
        if self.screen.departure().is_some() {
            Side::Timetable
        } else {
            self.screen.camera_cards().map_or(Side::People, Side::Cameras)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn ordinary_launch_shows_it_and_harnesses_keep_direct_start() {
        assert_eq!(wanted("auto", Launch::default()), Ok(true));
        for l in [
            Launch {
                scripted: true,
                ..Default::default()
            },
            Launch {
                test_api: true,
                ..Default::default()
            },
            Launch {
                frames: true,
                ..Default::default()
            },
            Launch {
                capture: true,
                ..Default::default()
            },
            Launch {
                metrics: true,
                ..Default::default()
            },
            Launch {
                resume: true,
                ..Default::default()
            },
        ] {
            assert_eq!(wanted("auto", l), Ok(false), "{l:?}");
        }
        let scenario = Launch {
            scripted: true,
            test_api: true,
            ..Default::default()
        };
        assert_eq!(wanted("on", scenario), Ok(true), "opt-in scenario");
        assert!(
            wanted(
                "on",
                Launch {
                    resume: true,
                    ..Default::default()
                }
            )
            .is_err()
        );
        assert_eq!(wanted("off", Launch::default()), Ok(false));
        let mut flow = Flow::default();
        assert!(!flow.holds());
        flow.screen.open(
            sop_app::start::Open {
                lang: sop_app::persistence::preferences::Lang::En,
                now: [9, 0],
                today: 100.,
                place: sop_app::start::Place::Default,
                view: sop_app::persistence::preferences::SourceView::Third,
                sound: true,
                character: None,
                supports: sop_app::start::Supports {
                    time: true,
                    season: true,
                    weather: false,
                    view: true,
                    character: true,
                    place: false,
                },
            },
            sop_app::start::Saved::Off,
        );
        assert!(flow.holds());
        flow.released = true;
        assert!(!flow.holds(), "released: the scene may publish");
    }
}

/// Native equivalent of graphicswarning.ts isSoftware. Some fallback Vulkan
/// implementations do not identify themselves as a CPU device.
pub fn software_adapter(kind: wgpu::DeviceType, name: &str) -> bool {
    if kind == wgpu::DeviceType::Cpu { return true; }
    let lower = name.to_ascii_lowercase();
    ["basic render", "swiftshader", "llvmpipe", "softpipe", "lavapipe", "software"]
        .iter().any(|needle| lower.contains(needle))
}

#[test]
fn software_detection_uses_driver_identity_and_not_low_power_or_virtual_alone() {
    use wgpu::DeviceType::*;
    assert!(software_adapter(Cpu, "unknown"));
    for name in ["Microsoft Basic Render Driver", "SwiftShader Device", "llvmpipe", "softpipe", "Lavapipe", "Apple Software Renderer"] {
        assert!(software_adapter(Other, name));
    }
    assert!(!software_adapter(IntegratedGpu, "Intel Iris Xe"));
    assert!(!software_adapter(VirtualGpu, "virtio"));
}
