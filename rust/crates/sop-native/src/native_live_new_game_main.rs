//! Fresh held entry into the established scene-candidate publication path.
use crate::*;
use sop_core::network::GraphMemory;

pub(super) struct FreshHeldStart {
    pub game: Game,
    pub progress: sop_app::progress::Progress,
    pub place: native_start_place::State,
    pub target: [f64; 2],
    pub stamp: native_live_new_game::Stamp,
    pub intent: native_live_new_game::Intent,
    pub completed: bool,
    pub memory: GraphMemory,
    pub open: native_start_screen_main::PreparedOpen,
    pub sources: Option<Box<native_fire_sources::Sources>>,
    pub anyone: u32,
}
#[allow(
    clippy::large_enum_variant,
    reason = "Both sessions occupy the existing single MenuCandidate Box; the fresh reservation funds its exact inline size without a second heap owner"
)]
pub(super) enum Session {
    Restored(saves::load::Prepared),
    FreshHeldStart(FreshHeldStart),
}
impl Session {
    pub fn keeps_auto(&self) -> bool {
        matches!(self, Self::FreshHeldStart(p) if p.intent == native_live_new_game::Intent::KeepAuto)
    }

    pub fn game(&self) -> &Game {
        match self {
            Self::Restored(p) => &p.game,
            Self::FreshHeldStart(p) => &p.game,
        }
    }
    pub fn progress(&self) -> &sop_app::progress::Progress {
        match self {
            Self::Restored(p) => &p.progress,
            Self::FreshHeldStart(p) => &p.progress,
        }
    }
}
impl App {
    pub(super) fn begin_live_new_game(&mut self) -> Result<()> {
        if self.line9_session(){return self.begin_return_to_menu();}
        self.begin_held_menu(native_live_new_game::Intent::New)
    }
    pub(super) fn begin_return_to_menu(&mut self) -> Result<()> {
        self.begin_held_menu(native_live_new_game::Intent::return_to_menu(self.player_air.active(), self.options.go || self.line9_session()))
    }
    fn begin_held_menu(&mut self, intent: native_live_new_game::Intent) -> Result<()> {
        anyhow::ensure!(
            self.options.stream && !self.options.foundation,
            "Main menu requires the ordinary streamed game"
        );
        anyhow::ensure!(
            (self.pause_menu.is_open() || self.tram_service.debrief.visible()) && self.game.paused && !self.start.screen.is_open(),
            "Main menu requires the ordinary pause menu"
        );
        anyhow::ensure!(
            !self.profile_frame_pending() && self.player_settled()
                && (intent == native_live_new_game::Intent::New
                    || intent == native_live_new_game::Intent::return_to_menu(self.player_air.active(), self.options.go || self.line9_session()))
                && self.tram_service.takeover.is_none(),
            "finish the current Source phase first"
        );
        anyhow::ensure!(
            !self.menu_loading
                && self.menu_candidate.is_none()
                && self.pending_restore.is_none()
                && self.cold_startup.is_none()
                && !self.saves.busy()
                && self.saved_io.is_none()
                && !self.transfer.is_open()
                && !self.transfer.busy()
                && !self.exit_requested,
            "profile operation is busy"
        );
        let root = self.options.save_dir.clone();
        anyhow::ensure!(root.is_some() || intent==native_live_new_game::Intent::KeepAuto, "saving is off");
        let stream = self
            .streaming
            .as_ref()
            .context("Main menu map is preparing")?;
        let mvp = self.mvp.as_ref().context("Main menu models are preparing")?;
        let epoch = self
            .scene_epoch
            .checked_add(1)
            .context("scene lifetime exhausted")?;
        let serial = self
            .menu_load_serial
            .checked_add(1)
            .context("menu lifetime exhausted")?;
        // Same model's existing live controllers bound this fresh preview. The
        // actual candidate is checked before either auto transaction begins.
        let pose_bound = self
            .poses
            .as_ref()
            .context("Main menu poses are preparing")?
            .retained_bytes();
        let bytes = std::mem::size_of::<MenuCandidate>()
            .checked_add(pose_bound)
            .and_then(|n| n.checked_add(1024))
            .context("fresh held candidate bytes")?;
        let memory = stream.navigation.drive.budget().reserve_memory(bytes)?;
        let mut place = native_start_place::State::default();
        place.launch(
            Some(native_start_place::draw_entropy()),
            startup_position(&self.options.at, None),
        );
        place.resolve_locations(self.options.location.resolve(Some(&mvp.world.index))?);
        place.resolve_random(mvp.world.index.bbox_wgs84)?;
        let choice = if place.link().is_some() {
            sop_app::start::Place::Link
        } else {
            sop_app::start::Place::Random
        };
        let target = place
            .target(choice)
            .context("New game start place is unavailable")?;
        anyhow::ensure!(
            stream.coverage.at(target).is_some(),
            "New game start has no indexed ground"
        );
        let now = self.civil_clock.now()?;
        let progress = self.options.launch.new_game(now, self.options.source_atmosphere)?;
        let mut game = Game::default();
        // The duty sets Eye for this cab without changing the saved street
        // camera. Opening the normal menu again must honour that preference.
        game.view = if self.line9_session() {
            self.audio_preferences.startup_view().unwrap_or(game.view)
        } else {
            self.game.view
        };
        game.paused = true;
        game.walker.x = target[0];
        game.walker.y = target[1];
        game.car = sop_core::driving::Car::new(target[0] - 2., target[1] + 5., game.walker.h);
        let poses = presentation::ForegroundPoses::new(
            mvp,
            presentation::HatchInput::from_game(&game, progress.clock.night()),
        )?;
        anyhow::ensure!(
            poses.retained_bytes() <= pose_bound,
            "fresh held controllers exceed prepaid current model"
        );
        let open = self.prepare_start_screen()?;
        // LoadedMvp normally pays this owner before initial cold construction.
        // A live menu entry keeps its map, so pay the same future primary room here;
        // the retiring scene's CityIds must not supply its source namespace.
        let sources = self.prepare_mission_sources_for(
            u64::from(epoch),
            true,
            native_traffic::Limits::default().agents,
            None,
        )?;
        let anyone = native_character::draw_anyone();
        let fresh = FreshHeldStart {
            game,
            progress,
            place,
            target,
            stamp: native_live_new_game::Stamp {
                serial,
                scene: self.scene_epoch,
            },
            intent,
            completed: intent == native_live_new_game::Intent::KeepAuto,
            memory,
            open,
            sources,
            anyone,
        };
        let candidate = Box::new(MenuCandidate {
            semantic_sources:Default::default(),
            prepared: Session::FreshHeldStart(fresh),
            mission_seed: Ok(saves::mission::Seed::fresh()),
            poses,
            epoch,
            ids: None,
            buses: None,
            player: Default::default(),
            traffic: None,
            motion: None,
            appearance: None,
            bodies: None,
            original_transform: None,
            controlled_view: Default::default(),
            source_hatch: None,
            car_key: None,
            cycles: None,
            startup_contacts: None,
            startup_random: None,
            trams: None,
            shared_bikes: None,
            startup: false,
            written: false,
            write_started: intent != native_live_new_game::Intent::KeepAuto,
        });
        let stamp = native_live_new_game::Stamp { serial, scene: self.scene_epoch };
        // All candidate dependencies and funding are complete before the real
        // Source capture/write starts. This must precede menu_loading, which
        // correctly refuses unrelated saves throughout scene replacement.
        if intent == native_live_new_game::Intent::Return {
            self.request_save_for_menu(Some("auto".into()), Some(stamp))?;
        }
        self.menu_candidate = Some(candidate);
        self.menu_load_serial = serial;
        self.menu_loading = true;
        self.clear_play_input();
        if intent == native_live_new_game::Intent::New {
            let root=root.expect("New requires a profile");
            let proxy = self.proxy.clone();
            self.runtime.spawn_blocking(move || {
                let result = native_live_new_game::clear_auto(&root).map_err(|e| e.to_string());
                let _ = proxy.send_event(Event::NewGameAutoCleared(stamp, result));
            });
        }
        Ok(())
    }
    pub(super) fn live_new_game_cleared(
        &mut self,
        stamp: native_live_new_game::Stamp,
        result: Result<(), String>,
    ) -> Result<()> {
        if !stamp.current(self.menu_load_serial, self.scene_epoch) || !self.menu_loading {
            return Ok(());
        }
        let Some(candidate) = &mut self.menu_candidate else {
            return Ok(());
        };
        let Session::FreshHeldStart(fresh) = &mut candidate.prepared else {
            return Ok(());
        };
        if fresh.stamp != stamp || fresh.intent != native_live_new_game::Intent::New {
            return Ok(());
        }
        match result {
            Ok(()) => {
                fresh.completed = true;
                candidate.written = true;
            }
            Err(error) => self.menu_load_failed(saves::load::Kind::Write, error),
        }
        Ok(())
    }
    pub(super) fn return_menu_saved(&mut self, receipt: Option<native_live_new_game::Stamp>, slot: &str, saved: bool) {
        if !self.menu_loading { return; }
        let Some(candidate) = &mut self.menu_candidate else { return; };
        let Session::FreshHeldStart(fresh) = &mut candidate.prepared else { return; };
        if !fresh.intent.accepts_auto(fresh.stamp, receipt, self.menu_load_serial, self.scene_epoch, slot) { return; }
        if saved {
            fresh.completed = true;
            candidate.written = true;
        } else {
            self.menu_load_failed(saves::load::Kind::Write, "return to menu autosave failed; current game retained");
        }
    }
}
