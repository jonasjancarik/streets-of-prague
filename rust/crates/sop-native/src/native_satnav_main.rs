//! Narrow live map/directions composition; the existing Game remains the mover.
use crate::{App, GroundView, native_navigation_map::Action};
use anyhow::{Context, Result, ensure};
use sop_core::satnav::Contact;
use winit::{event::ElementState, keyboard::KeyCode};
/// Only special actions on the visible map. Stick, D-pad, A and B already
/// arrive through the shared panel path. Search owns its own editing keys.
pub(super) fn pad_map_shortcut(button: u32, start: bool, search: bool) -> Option<KeyCode> {
    if search {
        return match button {
            2 => Some(KeyCode::Insert),
            3 => Some(KeyCode::Backspace),
            4 => Some(KeyCode::PageUp),
            5 => Some(KeyCode::PageDown),
            _ => None,
        };
    }
    match button {
        4 => Some(KeyCode::Minus),
        5 => Some(KeyCode::Equal),
        2 if !start => Some(KeyCode::Space),
        3 if !start => Some(KeyCode::KeyK),
        8 if !start => Some(KeyCode::KeyF),
        _ => None,
    }
}
impl App {
    pub(super) fn navigation_actor(&self)->crate::native_satnav::Actor<'_> {
        crate::native_satnav::Actor::sample(&self.game,self.navigation_air(),self.navigation_passenger())
    }
    fn navigation_air(&self)->Option<([f64;2],f64)>{
        self.player_air.current().map(|(_,a)|(a.point,a.heading))
    }
    pub(super) fn map_walking(&self)->bool { self.game.view==sop_core::play::View::Eye && !self.game.driving && !self.player_air.active() && !self.navigation_passenger() }
    pub(super) fn navigation_passenger(&self)->bool {
        self.surface_ride() || self.metro_trip.active()
    }
    pub(super) fn surface_ride(&self)->bool {
        self.tram_service.active() || self.bus_service.active() || self.taxi.riding()
                || self.boats.active() || self.funicular.active() || self.ferries.active()
    }
    pub(super) fn map_available(&self) -> bool {
        self.overhead_input_available() && !self.game.paused && self.map_activity_ready()
    }
    fn map_activity_ready(&self) -> bool {
        !self.photo.active()
            && !self.metro_trip.active()
            && !self.missions.as_ref().is_some_and(|m| m.dialog_active())
            && self.recovery.pending.is_none()
            && self.recovery.state.frozen <= 0.
            && self.streaming.is_some()
            && self
                .gpu
                .as_ref()
                .is_some_and(|g| g.renderer.source_scene().is_some())
    }
    pub(super) fn map_action(&mut self, action: Action) -> Result<()> {
        self.apply_map_action(action, false)
    }
    fn apply_map_action(&mut self, action: Action, pause_key: bool) -> Result<()> {
        if self.navigation_map.search_active() {
            ensure!(matches!(action, Action::Close), "close place search first");
        }
        // The start screen's place pick shares this map, never the satnav goal.
        if self.start_map_up() {
            return self.start_map_action(action);
        }
        self.pointer.invalidate();
        if matches!(action, Action::Open) && !self.navigation_map.active() {
            ensure!(
                self.map_available() || pause_key,
                "Map is unavailable during the current view or activity"
            );
            let stream = self.streaming.as_ref().unwrap();
            let mvp = self.mvp.as_ref().unwrap();
            self.satnav
                .prepare(&mvp.world.index, &stream.navigation)
                .map_err(|e| anyhow::anyhow!("map directions: {e:?}"))?;
            self.gpu
                .as_mut()
                .unwrap()
                .renderer
                .prepare_navigation_map()?;
            let me=self.navigation_actor().point;
            self.navigation_map.open(
                &mvp.world.index,
                &stream.navigation,
                me,
                self.satnav.goal(),
                self.game.paused,
            )?;
            self.statistics.did(crate::native_statistics::Event::Map);
            self.game.paused = true;
            self.clear_play_input();
            self.physics.discard_wall_debt();
        } else {
            let paused = self.navigation_map.was_paused();
            let out = self.navigation_map.action(action)?;
            if let Some(goal) = out.goal {
                let stream = self
                    .streaming
                    .as_ref()
                    .context("map navigation owner absent")?;
                let mvp = self.mvp.as_ref().context("map world owner absent")?;
                self.satnav
                    .pick(&mvp.world.index, &stream.navigation, goal)
                    .map_err(|e| anyhow::anyhow!("map selection: {e:?}"))?;
                use crate::native_statistics::Event;
                self.statistics.did(if self.map_walking(){Event::Walk}else{Event::Drive});
            } else if out.clear {
                self.satnav.clear();
            }
            if out.closed {
                if let Some(window) = &self.window {
                    window.set_ime_allowed(false);
                }
                self.game.paused = paused;
                self.clear_play_input();
                self.physics.discard_wall_debt();
            }
        }
        self.refresh(0.);
        if let Some(window) = &self.window {
            window.request_redraw();
        }
        Ok(())
    }
    pub(super) fn map_pointer(&mut self, x: f64, y: f64) -> Result<bool> {
        ensure!(self.navigation_map.active(), "Map is closed");
        ensure!(
            !self.navigation_map.search_active(),
            "close place search first"
        );
        let stream = self
            .streaming
            .as_ref()
            .context("map navigation owner absent")?;
        let accepted = self.navigation_map.pointer(
            [x, y],
            &stream.coverage,
            &stream.navigation,
            self.pause_menu.status().language,
        )?;
        self.refresh(0.);
        if let Some(window) = &self.window {
            window.request_redraw();
        }
        Ok(accepted)
    }
    pub(super) fn map_key(&mut self, key: KeyCode, state: ElementState, repeat: bool, from_pad: bool) -> bool {
        if self.navigation_map.search_active() {
            return self.map_search_key(key, state, repeat, from_pad);
        }
        if self.navigation_map.active()
            && !self.start_map_up()
            && key == KeyCode::KeyF
            && state == ElementState::Pressed
            && !repeat
        {
            if let Err(error) = self.map_search_action(sop_app::mvp::MapSearchInput::Open) {
                tracing::debug!(%error,"map search unavailable");
            }
            return true;
        }
        if !self.navigation_map.active() {
            if key != KeyCode::KeyN || state != ElementState::Pressed || repeat {
                return false;
            }
            // A pad shortcut already passed the focused visible-panel check.
            let pause_key = self.pause_menu.is_open()
                && self.map_from_pause_available(from_pad || self.input_focused);
            if let Err(error) = self.apply_map_action(Action::Open, pause_key) {
                tracing::debug!(%error,"map opening refused");
            }
            return true;
        }
        if key == KeyCode::Space && state == ElementState::Pressed && !repeat {
            if let Err(error) = self.pick_map_centre() {
                tracing::debug!(%error, "map centre selection unavailable");
            }
            return true;
        }
        if key == KeyCode::F5 {
            return false;
        } // The same ordinary source save action.
        if state == ElementState::Pressed {
            let action = match key {
                KeyCode::Escape if !repeat => Some(Action::Close),
                KeyCode::Enter | KeyCode::KeyE if !repeat => Some(Action::Confirm),
                KeyCode::KeyK if !repeat => Some(Action::Stop),
                KeyCode::ArrowLeft => Some(Action::Left),
                KeyCode::ArrowRight => Some(Action::Right),
                KeyCode::ArrowUp => Some(Action::Up),
                KeyCode::ArrowDown => Some(Action::Down),
                KeyCode::Equal | KeyCode::NumpadAdd => Some(Action::ZoomIn),
                KeyCode::Minus | KeyCode::NumpadSubtract => Some(Action::ZoomOut),
                _ => None,
            };
            if let Some(action) = action
                && let Err(error) = self.map_action(action)
            {
                tracing::debug!(%error,"map input unavailable");
            }
        }
        true
    }
    fn map_from_pause_available(&self, focused: bool) -> bool {
        use crate::native_pause_menu::{Notice, Operation};
        self.game.paused && self.visible_panel(focused) == crate::native_pointer::Panel::Pause
            && !self.suspended && !self.occluded && self.mvp.is_some()
            && self.pause_snapshot().operation != Operation::Loading
            && !matches!(self.pause_menu.status().notice, Notice::ConfirmNew | Notice::ConfirmReturn | Notice::ConfirmQuitUnsaved)
            && !self.transfer.is_open() && !self.transfer.busy()
            && self.map_activity_ready()
    }
    fn pick_map_centre(&mut self) -> Result<()> {
        let stream = self.streaming.as_ref().context("map navigation owner absent")?;
        self.navigation_map.pick_centre(
            &stream.coverage, &stream.navigation, self.pause_menu.status().language,
        )?;
        self.refresh(0.);
        if let Some(window) = &self.window {
            window.request_redraw();
        }
        Ok(())
    }
    pub(super) fn satnav_status(&self) -> serde_json::Value {
        let mut status = self.satnav.status();
        // Keep the original deadline at issue for existing receipts. Only
        // the unscaled banner clock decides remaining visibility during rides.
        status["arrival_notice"] = self.ticket_notice.arrival.map_or(serde_json::Value::Null,
            |(arrival,until)| serde_json::json!({"arrival":arrival,"until":until,"remaining":self.ticket_notice.left}));
        status
    }

    pub(super) fn update_satnav(&mut self, dt: f64) {
        // Source still updates the pin and route clock under the Metro UI.
        // Never sample the provisional walker during a streamed arrival.
        if self.metro_trip.arrival.is_some() || self.city_continuation.is_some() || self.tram_service.frame_pending() {
            return;
        }
        let (Some(mvp), Some(stream)) = (&self.mvp, &self.streaming) else {
            return;
        };
        let ground = GroundView::new(&mvp.world, Some(stream));
        let job = self.missions.as_ref().filter(|_| !self.metro_trip.active()).and_then(|m| m.target());
        let contact = match self
            .missions
            .as_ref()
            .and_then(|m| m.navigation_handoff_ready())
        {
            Some(true) => Contact::Exchange,
            Some(false) => Contact::Approach,
            None => Contact::None,
        };
        let actor=crate::native_satnav::Actor::sample(&self.game,self.navigation_air(),self.surface_ride() || self.metro_trip.trip.is_some());
        self.satnav.update(
            if self.game.paused { 0. } else { dt },
            &mvp.world.index,
            &stream.navigation,
            &stream.coverage,
            &ground,
            actor,
            job,
            contact,
        );
        if let Some((text,arrival,until)) = self.satnav.take_arrival(self.pause_menu.status().language,self.game.elapsed) {
            self.ticket_notice.show(text);
            self.ticket_notice.arrival = Some((arrival,until));
        }
    }
    pub(super) fn refresh_navigation_line(&mut self) {
        let (Some(mvp), Some(stream)) = (&self.mvp, &self.streaming) else {
            return;
        };
        let ground = GroundView::new(&mvp.world, Some(stream));
        self.navigation_line_error = self
            .navigation_line
            .update(
                stream.navigation.drive.budget(),
                u64::from(self.scene_epoch),
                self.satnav.plan_serial(),
                stream.joined(),
                self.satnav.drawn(),
                &ground,
                crate::native_navigation_line::Tiles {
                    at: &|p| stream.coverage.at(p),
                    resident: &|id| stream.cache.resident(id).is_some_and(|r| r.payload.is_some()),
                },
            )
            .err()
            .map(|e| format!("{e:#}"));
        if let Some(gpu) = &mut self.gpu {
            let frame =
                (!self.metro_trip.active()).then_some(sop_render::navigation_route::Frame {
                    station: self.satnav.station(),
                    arrow_offset: self.satnav.arrow_offset(),
                    job: self.satnav.job(),
                });
            if let Err(e) = gpu
                .renderer
                .update_navigation_route(self.navigation_line.geometry(), frame)
            {
                self.navigation_line_error = Some(format!("{e:#}"));
            }
        }
    }
    pub(super) fn refresh_navigation_map(&mut self) -> Result<()> {
        let actor=self.navigation_actor();
        let (me,h)=(actor.point,actor.heading);
        let (Some(stream), Some(gpu), Some(window)) =
            (&self.streaming, &mut self.gpu, &self.window)
        else {
            return Ok(());
        };
        if self.navigation_map.active() {
            gpu.renderer.prepare_navigation_map()?;
            let size = window.inner_size();
            self.navigation_map.update(
                u64::from(self.scene_epoch),
                &stream.navigation,
                &stream.coverage,
                me,
                h,
                size.width,
                size.height,
                window.scale_factor() as f32,
                self.pause_menu.status().language,
            )?;
            self.navigation_map.refresh_poster(&self.runtime,&stream.cache)?;
        }
        gpu.renderer
            .update_navigation_map(self.navigation_map.picture(),&stream.cache)?;
        Ok(())
    }
    pub(super) fn navigation_map_status(&self) -> serde_json::Value {
        let mut v = self.navigation_map.status();
        v["available"] = self.map_available().into();
        v["render"] = serde_json::json!(
            self.gpu
                .as_ref()
                .and_then(|g| g.renderer.navigation_map_status())
        );
        v
    }
}

#[cfg(test)]
mod pad_tests {
    use super::*;
    #[test]
    fn search_start_and_live_map_own_disjoint_pad_actions() {
        for button in 0..16 {
            assert_eq!(pad_map_shortcut(button, false, true), match button {
                2 => Some(KeyCode::Insert),
                3 => Some(KeyCode::Backspace),
                4 => Some(KeyCode::PageUp),
                5 => Some(KeyCode::PageDown),
                _ => None,
            });
            let start = pad_map_shortcut(button, true, false);
            let live = pad_map_shortcut(button, false, false);
            match button {
                4 => assert_eq!((start, live), (Some(KeyCode::Minus), Some(KeyCode::Minus))),
                5 => assert_eq!((start, live), (Some(KeyCode::Equal), Some(KeyCode::Equal))),
                2 => assert_eq!((start, live), (None, Some(KeyCode::Space))),
                3 => assert_eq!((start, live), (None, Some(KeyCode::KeyK))),
                8 => assert_eq!((start, live), (None, Some(KeyCode::KeyF))),
                _ => assert_eq!((start, live), (None, None)),
            }
        }
        let mut map = crate::native_navigation_map::State::default();
        for lang in [sop_app::persistence::preferences::Lang::En, sop_app::persistence::preferences::Lang::Cs] {
            let pad = map.rows(lang, true, true, false);
            assert!(pad[3].starts_with("X ") && pad[4].contains("Y ") && pad[5].contains("LB/RB"));
            let keys = map.rows(lang, false, false, false);
            assert!(keys[4].contains("ENTER") && !keys[5].contains("LB/RB"));
        }
    }
}
