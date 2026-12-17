//! Session-only equivalents of the Source dev.ts controls. Nothing here
//! changes pose, physical ownership, collision damage, or simulation time.
use crate::{App, native_statistics::Event};
use sop_app::persistence::preferences::Lang;
use winit::keyboard::KeyCode;

impl App {
    pub(super) fn developer_key(&mut self, key: KeyCode) -> bool {
        if !matches!(key, KeyCode::F6 | KeyCode::F7 | KeyCode::F8) {
            return false;
        }
        // Never change a damage decision between admission and publication.
        if self.game.paused
            || self.city_continuation.is_some()
            || self.recovery.pending.is_some()
            || self.recovery.state.wasted_t > 0.
            || self.progress.health.dead()
        {
            return true;
        }
        let (event, en, cs) = match key {
            KeyCode::F6 => {
                // testkit.set({health:100}) leaves the flash and quiet timers alone.
                self.progress.health.resume_value(100.);
                (
                    Event::DeveloperHeal,
                    "Health restored",
                    "Zdrav\u{ed} obnoveno",
                )
            }
            KeyCode::F7 => {
                self.recovery.unhurt = !self.recovery.unhurt;
                if self.recovery.unhurt {
                    (
                        Event::DeveloperUnhurt,
                        "Invincibility on",
                        "Nesmrtelnost zapnuta",
                    )
                } else {
                    (
                        Event::DeveloperUnhurt,
                        "Invincibility off",
                        "Nesmrtelnost vypnuta",
                    )
                }
            }
            KeyCode::F8 => {
                self.options.heading_up = !self.options.heading_up;
                if self.options.heading_up {
                    (
                        Event::DeveloperHeading,
                        "Heading up",
                        "Sm\u{11b}r j\u{ed}zdy nahoru",
                    )
                } else {
                    (Event::DeveloperHeading, "North up", "Sever nahoru")
                }
            }
            _ => return false,
        };
        self.statistics.did(event);
        self.ticket_notice
            .show(if self.pause_menu.status().language == Lang::Cs {
                cs
            } else {
                en
            });
        true
    }
}
