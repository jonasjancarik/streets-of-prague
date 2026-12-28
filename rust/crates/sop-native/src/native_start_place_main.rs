//! App wiring for the Source Place row (native_start_place, sop_app::start).
//! Ownership: only while the start screen HOLDS an unpublished fresh cold
//! startup may its target move, exactly as Continue replaces it: the walker and
//! parked car move, the cold target is replaced, the target-keyed startup stock
//! is dropped and the stream re-plans round the new spot. Publication stays with
//! the established maybe_commit_cold_startup, which waits for actual indexed
//! ground at the target. The pick uses the one existing map
//! (native_navigation_map), never the satnav's goal.
use crate::native_start_place::{Map, Note, Spot};
use crate::*;
use native_navigation_map::Action as MapAction;
use sop_app::start::{Place, PlaceAction};

/// The start map's HUD rows (Source startmap.ts dialog), from fields only so
/// the render step can call it beside its live GPU borrow.
pub(super) fn map_rows<'a>(
    place: &'a mut crate::native_start_place::State,
    map: &native_navigation_map::State,
    lang: sop_app::persistence::preferences::Lang,
    pad: bool,
) -> &'a [String] {
    let note = Note::from_map(map.note(), map.selected().is_some(), map.pending());
    place.rows(lang, pad, note, map.selected().map(|g| g.name()))
}

impl App {
    /// Source Place chips this run can apply.
    pub(super) fn place_supported(&self) -> bool {
        self.options.stream && !self.options.foundation && self.start.place.offered()
    }
    /// The screen's opening place: the link, else a random street (a gate on
    /// the host's own start when places cannot be offered).
    pub(super) fn start_open_place(&self) -> Place {
        if self.start.place.link().is_some() || self.options.location.linked() {
            Place::Link
        } else if self.place_supported() {
            Place::Random
        } else {
            Place::Default
        }
    }
    pub(super) fn start_place_action(&mut self, action: PlaceAction) {
        match action {
            // The screen already moved its chip; the held start follows in
            // start_place_frame (latest wins). Source: spot = null.
            PlaceAction::Link | PlaceAction::Random => self.start.place.clear_spot(),
            PlaceAction::OpenMap => {
                self.start.place.set_map(Map::Waiting);
                self.start.place.error = None;
                if let Err(error) = self.start_map_open() {
                    self.start.place.error = Some(format!("{error:#}"));
                }
            }
        }
    }
    /// Source pickStart: the map over the screen, round the current spot (or
    /// the whole city when none was picked). Waits while the city loads.
    fn start_map_open(&mut self) -> Result<bool> {
        if self.start.place.map() != Map::Waiting || self.navigation_map.active() {
            return Ok(false);
        }
        let (Some(mvp), Some(stream), Some(gpu)) = (&self.mvp, &self.streaming, &mut self.gpu)
        else {
            return Ok(false);
        };
        if gpu.renderer.source_scene().is_none() {
            return Ok(false);
        }
        gpu.renderer.prepare_navigation_map()?;
        let current = match self.start.place.spot() {
            Some(s) => Some(sop_core::satnav::Goal::new(s.point, s.name.clone())?),
            None => None,
        };
        let centre = current
            .as_ref()
            .map_or([self.game.walker.x, self.game.walker.y], |g| g.point());
        self.navigation_map.open(
            &mvp.world.index,
            &stream.navigation,
            centre,
            current.as_ref(),
            true,
        )?;
        self.navigation_map.for_start(current.is_none());
        self.start.place.set_map(Map::Open);
        self.clear_play_input();
        Ok(true)
    }
    pub(super) fn start_map_up(&self) -> bool {
        self.start.screen.is_open() && self.start.place.map_up()
    }
    /// One map key while the start map is up (keyboard, controller panel,
    /// wheel or test API). Confirm takes a named spot; with none picked it
    /// picks the middle. Moving the map moves the pick with it.
    pub(super) fn start_map_action(&mut self, action: MapAction) -> Result<()> {
        anyhow::ensure!(self.start_map_up(), "the start map is closed");
        if self.start.place.map() == Map::Waiting {
            if matches!(action, MapAction::Close) {
                self.start.place.set_map(Map::Closed);
            }
            return Ok(());
        }
        let lang = self.pause_menu.status().language;
        let stream = self
            .streaming
            .as_ref()
            .context("start map navigation owner absent")?;
        match action {
            MapAction::Open | MapAction::Stop => {}
            MapAction::Close => {
                self.navigation_map.action(MapAction::Close)?;
                self.start.place.set_map(Map::Closed);
            }
            MapAction::Confirm if self.navigation_map.selected().is_some() => {
                let goal = self
                    .navigation_map
                    .action(MapAction::Confirm)?
                    .goal
                    .context("start map selection")?;
                anyhow::ensure!(
                    stream.coverage.at(goal.point()).is_some(),
                    "picked spot has no indexed ground"
                );
                let spot = Spot {
                    point: goal.point(),
                    name: goal.name().to_owned(),
                };
                self.start.screen.set_spot(&spot.name);
                self.start.place.set_spot(spot);
                self.start.place.set_map(Map::Closed);
            }
            MapAction::Confirm if self.navigation_map.pending() => {
                // Its street's name is still loading: the note says so.
                self.navigation_map.action(MapAction::Confirm)?;
            }
            MapAction::Confirm => {
                self.navigation_map
                    .pick_centre(&stream.coverage, &stream.navigation, lang)?;
            }
            MapAction::Left | MapAction::Right | MapAction::Up | MapAction::Down => {
                self.navigation_map.action(action)?;
                self.navigation_map
                    .pick_centre(&stream.coverage, &stream.navigation, lang)?;
            }
            MapAction::ZoomIn | MapAction::ZoomOut => {
                self.navigation_map.action(action)?;
            }
        }
        self.game.paused = true;
        self.refresh(0.);
        if let Some(window) = &self.window {
            window.request_redraw();
        }
        Ok(())
    }
    /// Keyboard and controller keys while the start map is up. Everything is
    /// consumed: nothing under the map acts.
    pub(super) fn start_map_key(
        &mut self,
        key: KeyCode,
        state: ElementState,
        repeat: bool,
        from_pad: bool,
    ) {
        if state != ElementState::Pressed {
            return;
        }
        let action = match key {
            KeyCode::Escape | KeyCode::Backspace if !repeat => Some(MapAction::Close),
            KeyCode::Enter | KeyCode::Space | KeyCode::KeyE if !repeat => Some(MapAction::Confirm),
            KeyCode::ArrowLeft => Some(MapAction::Left),
            KeyCode::ArrowRight => Some(MapAction::Right),
            KeyCode::ArrowUp => Some(MapAction::Up),
            KeyCode::ArrowDown => Some(MapAction::Down),
            KeyCode::Equal | KeyCode::NumpadAdd => Some(MapAction::ZoomIn),
            KeyCode::Minus | KeyCode::NumpadSubtract => Some(MapAction::ZoomOut),
            // Controller RB / LB (sop_app::gamepad panel keys).
            KeyCode::KeyF if from_pad => Some(MapAction::ZoomIn),
            KeyCode::ShiftLeft if from_pad => Some(MapAction::ZoomOut),
            _ => None,
        };
        if let Some(action) = action
            && let Err(error) = self.start_map_action(action)
        {
            tracing::debug!(%error, "start map input unavailable");
        }
    }
    /// Start-screen panel actions (test API, and keys already mapped to them)
    /// reach the map while it is up.
    pub(super) fn start_map_panel(
        &mut self,
        action: sop_app::mvp::StartScreenAction,
    ) -> Result<()> {
        use sop_app::mvp::StartScreenAction as A;
        let action = match action {
            A::Up => MapAction::Up,
            A::Down => MapAction::Down,
            A::Left => MapAction::Left,
            A::Right => MapAction::Right,
            A::Activate => MapAction::Confirm,
            A::Back => MapAction::Close,
            A::Language => return Ok(()),
        };
        self.start_map_action(action)
    }
    /// Per held frame, before the press is applied: open a waiting map,
    /// resolve this launch's random street, and move the held start to the
    /// chosen place (latest wins). Never after release or during Continue.
    pub(super) fn start_place_frame(&mut self) {
        // The shared map was reset under us (a scene replacement): the
        // dialog closes with it instead of staying modal over nothing.
        if self.start.place.map() == Map::Open && !self.navigation_map.active() {
            self.start.place.set_map(Map::Closed);
        }
        if self.start.place.map() == Map::Waiting
            && let Err(error) = self.start_map_open()
        {
            self.start.place.error = Some(format!("{error:#}"));
            self.start.place.set_map(Map::Closed);
        }
        if !self.start.place.resolved()
            && let Some(mvp) = &self.mvp
            && let Err(error) = self.start.place.resolve_random(mvp.world.index.bbox_wgs84)
        {
            self.start.place.error = Some(format!("{error:#}"));
            self.start.place.withdraw();
        }
        // No map bounds to project with: the row is the gate on the real
        // start (idempotent once withdrawn).
        if !self.start.place.offered() {
            self.start.screen.withdraw_place();
        }
        if let Some(target) = self.start_place_move_wanted()
            && let Err(error) = self.start_retarget(target)
        {
            // Never a made-up floor: the row becomes the gate on the start
            // the run really holds, said in status, and the press can go on.
            tracing::warn!(%error, "start place unavailable; the held start stays");
            self.start.place.error = Some(format!("{error:#}"));
            self.start.place.refused = Some(target);
            self.start.place.clear_spot();
            self.start.screen.withdraw_place();
        }
    }
    /// The target the held start should move to, when it may move now.
    fn start_place_move_wanted(&self) -> Option<[f64; 2]> {
        if !self.start.holds()
            || self.start.pending.is_some_and(|c|c.departure.is_some())
            || self.start.screen.resuming()
            || self.start.reading.is_some()
            || self.pending_restore.is_some()
            || self.menu_candidate.is_some()
            || self.menu_loading
        {
            return None;
        }
        let held = self.cold_startup?;
        let target = self.start.place.target(self.start.screen.place())?;
        // A refused target is said once in status, not retried every frame.
        (target != held && self.start.place.refused != Some(target)).then_some(target)
    }
    /// The new game's place is where the held start is (start_begin waits).
    pub(super) fn start_place_settled(&self) -> bool {
        self.start
            .place
            .target(self.start.screen.place())
            .is_none_or(|t| self.cold_startup == Some(t))
    }
    /// The Continue pattern for a fresh game: the unpublished cold startup is
    /// simply re-aimed. Its stock is target-keyed and rebuilt by
    /// startup_stock_ready at the new spot, which loads actual indexed ground
    /// (or holds) before maybe_commit_cold_startup may publish.
    pub(super) fn start_retarget(&mut self, at: [f64; 2]) -> Result<()> {
        anyhow::ensure!(
            self.start.holds() && self.cold_startup.is_some() && self.pending_restore.is_none(),
            "only the held, unpublished start can move"
        );
        let stream = self
            .streaming
            .as_mut()
            .context("start place needs the streamed map")?;
        anyhow::ensure!(
            stream.coverage.at(at).is_some(),
            "start place has no indexed ground"
        );
        // The held preview has zero camera dt. Its street-page demand must
        // start at the new spot rather than easing from the old street.
        self.overhead_zoom.rebind_player(
            self.scene_epoch,
            [self.game.walker.x, self.game.walker.y],
            at,
        );
        self.game.walker.x = at[0];
        self.game.walker.y = at[1];
        self.game.car = sop_core::driving::Car::new(at[0] - 2., at[1] + 5., self.game.walker.h);
        self.cold_startup = Some(at);
        self.startup_stock = None;
        self.game.paused = true;
        self.game.camera.fresh = true;
        stream.invalidate();
        self.start.place.moved_to = Some(at);
        self.start.place.retargets = self.start.place.retargets.saturating_add(1);
        self.start.place.error = None;
        self.start.place.refused = None;
        Ok(())
    }
    /// The screen closed: the map goes with it (never left to the satnav).
    pub(super) fn start_place_release(&mut self) {
        if self.start.place.map_up() {
            if self.navigation_map.active() {
                self.navigation_map.reset();
            }
            self.start.place.set_map(Map::Closed);
        }
    }
    pub(super) fn start_place_status(&self) -> serde_json::Value {
        let mut v = self.start.place.status();
        v["place"] = serde_json::json!(self.start.screen.place());
        v["held"] = serde_json::json!(self.cold_startup);
        v["settled"] = self.start_place_settled().into();
        v["walker"] = serde_json::json!([self.game.walker.x, self.game.walker.y]);
        if self.start.place.map_up() {
            v["map_view"] = serde_json::json!({
                "selected": self.navigation_map.selected(),
                "pending": self.navigation_map.pending(),
                "note": self.navigation_map.note(),
                "interest": self.navigation_map.interest(),
            });
        }
        v
    }
}
