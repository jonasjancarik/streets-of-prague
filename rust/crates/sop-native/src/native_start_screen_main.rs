//! App wiring for the Source start screen (native_start_screen, sop_app::start).
//! Ownership: while it holds, the screen owns the pause, play input and the
//! unpublished fresh cold startup. Continue becomes the established startup
//! restore of the Source `auto` slot (the `--resume=auto` path); a new game
//! applies Source clock/season/weather choices before the held scene publishes.
use crate::*;
use sop_app::start::{self, Card, Key, Notice, Saved};

/// Fallible dependencies are prepared while a live New still owns its scene.
pub(super) struct PreparedOpen {
    now: [u8; 2],
    today: f64,
    read: Option<(u64, std::path::PathBuf, assets::Assets)>,
}

/// Worker-only, read-only Source `readSave('auto')`/`unreadable('auto')` with
/// the saved-games card text (save.ts describe) in both languages. No write,
/// no restore qualification, no directory creation for an absent profile.
pub(super) fn read_card(root: &std::path::Path, area: &str) -> Saved {
    use sop_app::persistence::{self, Check, FileStorage, Storage, preferences::Lang};
    match std::fs::metadata(root) {
        Ok(meta) if meta.is_dir() => {}
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Saved::None,
        _ => return Saved::Unavailable,
    }
    let Ok(store) = FileStorage::open(root) else {
        return Saved::Unavailable;
    };
    // One read owns both classification and presentation. A second read
    // could see a replacement slot and suppress its Continue card.
    let raw = match store.get_item(&persistence::key("auto")) {
        Ok(Some(raw)) => raw,
        Ok(None) => return Saved::None,
        Err(_) => return Saved::Unavailable,
    };
    match persistence::check(&raw, area) {
        Check::Ok(data) => {
            let look = start::SavedLook::from_save(&data);
            let card = |lang| {
                let s = saves::catalog::summary::Formatting::with_language(lang).describe(&data);
                Card {
                    look,
                    place: s.place,
                    info: s.facts,
                }
            };
            Saved::Found(Box::new([card(Lang::En), card(Lang::Cs)]))
        }
        Check::Unreadable => Saved::Lost,
        Check::OtherArea => Saved::None,
    }
}

impl App {
    // Only the unpublished launch can change constructor factors without
    // updating live owners. Never treat a partial restore as an empty city.
    pub(crate) fn start_quality_boundary(&self) -> bool {
        self.held_start_preview() && self.city_crowd.is_none()
            && self.start.screen.phase() == start::Phase::Choosing
            && !self.start_map_up() && !self.exit_requested
    }

    fn sync_start_quality(&mut self) {
        if self.options.stream && self.options.source_atmosphere {
            let prefs = self.audio_preferences.graphics();
            self.start.screen.graphics_status(prefs.choice, prefs.tier(),
                self.manual_quality_pending() || self.auto_quality_pending());
        }
    }

    /// The ordinary menu previews SELF before stock/Scene publication. A live,
    /// restored or released owner must use the normal gameplay extraction.
    pub(crate) fn held_start_preview(&self) -> bool {
        self.start.holds() && self.cold_startup.is_some_and(|at|
            at == [self.game.walker.x,self.game.walker.y] && at.into_iter().all(f64::is_finite))
            && self.pending_restore.is_none() && self.menu_candidate.is_none()
            && !self.menu_loading && self.game.paused && !self.game.driving
            && self.game.boarding.play.is_none() && self.player_vehicle.city_id().is_none()
            && self.city_motion.is_none() && self.city_traffic.is_none()
            && self.city_continuation.is_none() && !self.physics.has_scene()
    }
    /// What this run can apply before its first scene publishes.
    fn start_supports(&self) -> start::Supports {
        start::Supports {
            time: true,
            season: true,
            // Every Source kind needs the streamed atmosphere weather picture.
            weather: self.options.stream && self.options.source_atmosphere,
            view: true,
            // Source Character: the actual 14 Rocketbox bodies on SELF.
            character: self.character_supported(),
            // Source Place: this launch's random street and the map pick,
            // re-aiming the held cold startup (native_start_place_main).
            place: self.place_supported(),
        }
    }
    /// Source startScreen() at launch. The slot read follows asynchronously.
    pub(super) fn open_start_screen(&mut self) -> Result<()> {
        let prepared = self.prepare_start_screen()?;
        self.open_prepared_start_screen(prepared);
        Ok(())
    }
    pub(super) fn prepare_start_screen(&self) -> Result<PreparedOpen> {
        let now = if let Some(ms)=self.options.test_initial_time_ms {self.civil_clock.at_millis(ms)?} else {self.civil_clock.now()?};
        let seconds = now.time.seconds as u32;
        let saving = self.options.save_dir.is_some() && self.saves.enabled();
        let read = if saving {
            Some((self.start.serial.checked_add(1).context("start card lifetime exhausted")?,
                self.options.save_dir.clone().context("save profile")?, assets::Assets::new(&self.options.data)?))
        } else {None};
        Ok(PreparedOpen {now: [(seconds / 3600 % 24) as u8, (seconds / 60 % 60) as u8], today: f64::from(now.season_day), read})
    }
    pub(super) fn open_prepared_start_screen(&mut self, prepared: PreparedOpen) {
        let saving=prepared.read.is_some();
        self.live_weather.cancel();
        self.start.weather_requested=false;
        self.start.screen.open(
            start::Open {
                lang: self.pause_menu.status().language,
                now: prepared.now,
                today: prepared.today,
                place: self.start_open_place(),
                view: sop_app::persistence::preferences::SourceView::from_native(self.game.view),
                sound: self.audio_preferences.audio().on,
                character: self.start.character.chosen(),
                supports: self.start_supports(),
            },
            if saving { Saved::Reading } else { Saved::Off },
        );
        self.options.launch.screen(&mut self.start.screen);
        if self.options.stream && !self.options.foundation && self.options.trams && self.options.crowd {
            self.start.screen.offer_line9();
            if let Some(dep)=self.start.next_departure.take(){self.start.screen.open_line9(Some(dep));}
        }
        self.start.screen.enable_native_links(self.update_notice.differs());
        if !self.audio_preferences.beta_seen(){self.start.screen.offer_beta();}
        self.game.paused = true;
        self.sync_start_quality();
        // Source: your avatar loads with the map, in the stored pick (or anyone).
        if self.character_supported() {
            self.start.character.begin();
        }
        if let Some((serial,root,data))=prepared.read {
            self.start.serial=serial;let epoch=self.scene_epoch;
            let proxy = self.proxy.clone();
            self.runtime.spawn(async move {
                let saved = match data
                    .read_bounded("index.json", 64 * 1024 * 1024)
                    .await
                    .and_then(|bytes| sop_world::MapIndex::decode(&bytes))
                {
                    Ok(index) => tokio::task::spawn_blocking(move || read_card(&root, &index.area))
                        .await
                        .unwrap_or(Saved::Unavailable),
                    Err(error) => {
                        tracing::warn!(%error, "start screen map area unavailable");
                        Saved::Unavailable
                    }
                };
                let _ = proxy.send_event(Event::StartSaveRead(serial,epoch,saved));
            });
        }
    }
    /// One start-screen key (keyboard, controller panel keys or test API).
    pub(super) fn start_link(&mut self, destination: sop_app::credits::Destination) {
        if !self.start_map_up() && self.start.screen.offers_link(destination) {
            self.pointer.invalidate();
            let result = self.source_links.open(destination);
            self.start.screen.report_link(destination, result.is_ok());
        }
    }
    pub(super) fn start_screen_action(
        &mut self,
        action: sop_app::mvp::StartScreenAction,
    ) -> Result<()> {
        self.pointer.invalidate();
        use sop_app::mvp::StartScreenAction as A;
        anyhow::ensure!(self.start.screen.is_open(), "start screen is not open");
        if self.start.screen.graphics_pending() {
            if matches!(action, A::Back) { self.cancel_start_quality(); }
            return Ok(());
        }
        // Source pickStart is modal over the screen.
        if self.start_map_up() {
            return self.start_map_panel(action);
        }
        let key = match action {
            A::Up => Key::Up,
            A::Down => Key::Down,
            A::Left => Key::Left,
            A::Right => Key::Right,
            A::Activate => Key::Activate,
            A::Back => Key::Back,
            A::Language => {
                if self.start.screen.phase() == start::Phase::Choosing {
                    self.switch_language();
                }
                return Ok(());
            }
        };
        let today = f64::from(self.civil_clock.now()?.season_day);
        let action=self.start.screen.input(key,today);
        self.apply_start_choice(action)
    }

    pub(super) fn pointer_start_choice(&mut self, item:usize)->Result<bool>{
        if self.start_map_up(){return Ok(false);}
        let today=f64::from(self.civil_clock.now()?.season_day);
        let Some(action)=self.start.screen.pointer_choice(item,today) else{return Ok(false);};
        self.pointer.invalidate();
        self.apply_start_choice(action)?;
        Ok(true)
    }

    fn apply_start_choice(&mut self,action:start::Action)->Result<()> {
        match action {
            start::Action::BetaShown => self.audio_preferences.beta_shown(),
            start::Action::Newsletter => {
                let result=self.source_links.open(sop_app::credits::Destination::Newsletter);
                self.start.screen.beta_browser(result.is_ok());
            }
            start::Action::Graphics(choice) => {
                if self.start_quality_boundary()
                    && let Some(receipt) = self.graphics_edit(sop_app::settings::Edit::ManualQuality(choice))
                {
                    self.settings_receipt = Some(receipt);
                }
                self.sync_start_quality();
            }
            start::Action::Start(choice) => self.start_pressed(choice)?,
            start::Action::Language => self.switch_language(),
            start::Action::Character(c) => self.character_pick(c),
            start::Action::Place(a) => self.start_place_action(a),
            start::Action::Quit => self.start.quit = true,
            start::Action::Ignored | start::Action::Consumed => {}
        }
        Ok(())
    }
    /// Source: the View is kept for next time as the settings' Camera view is,
    /// and the sound toggle applies with the press, for either game.
    fn start_pressed(&mut self, choice: start::Choice) -> Result<()> {
        self.statistics.milestone(crate::native_statistics::Milestone::Click);
        self.stop_poster_preparation();
        let view = choice
            .view
            .native_view()
            .context("start screen offered VR")?;
        self.game.view = view;
        self.game.camera.fresh = true;
        // A cab is a trip-local camera. Keep the usual street preference.
        if choice.departure.is_none() {
            self.settings_receipt = Some(self.audio_preferences.set_view(choice.view));
        }
        if self.audio_preferences.audio().on != choice.sound {
            self.set_audio_on(choice.sound)?;
        }
        self.start.pending = Some(choice);
        self.start.wait = Some("world");
        Ok(())
    }
    /// Per frame, after the restore/cold-startup step: hold, begin or finish.
    pub(super) fn start_screen_frame(&mut self) {
        if !self.start.screen.is_open() {
            return;
        }
        if self.start.screen.phase()==start::Phase::Starting{
            self.starting_poster_frame();
        }
        if self.start.holds() {
            // The clock stays where it is until the chosen game is live.
            self.game.paused = true;
            self.sync_start_quality();
            self.start_poster_frame();
            self.character_frame();
            self.portraits_frame();
            // Source locationPicked: the held start follows the Place row.
            self.start_place_frame();
            if let Some(choice) = self.start.pending
                && let Err(error) = self.start_begin(choice)
            {
                tracing::warn!(%error, "start screen choice unavailable");
                if choice.resume {
                    self.start_continue_failed(Notice::Unsupported);
                } else {
                    self.failure = Some(format!("start screen: {error:#}"));
                }
            }
            return;
        }
        // Released: the established owner publishes the chosen scene.
        if self.started.is_some()
            && !self.startup_pending()
            && self.menu_candidate.is_none()
            && !self.menu_loading
        {
            let resumed = self.start.pending.is_some_and(|c| c.resume);
            self.start.screen.close();
            self.release_start_poster();
            self.portraits_release();
            self.start_place_release();
            self.start.pending = None;
            self.start.wait = None;
            self.start.fresh_credit = None;
            if !resumed {
                // A restored game owns its own pause; a new game begins now.
                self.game.paused = false;
            }
            self.clear_play_input();
            self.sync_audio_state();
        }
    }
    fn start_begin(&mut self, choice: start::Choice) -> Result<()> {
        if self.mvp.is_none() || self.gpu.is_none() || self.started.is_none() {
            self.start.wait = Some("world");
            return Ok(());
        }
        anyhow::ensure!(
            self.pending_restore.is_none() && self.menu_candidate.is_none() && !self.menu_loading,
            "start screen scene changed while held"
        );
        // Source waits for your own avatar before the game opens in the street.
        if !self.start.character.settled() {
            self.start.wait = Some("character");
            return Ok(());
        }
        if choice.resume {
            if self.start.reading.is_some() {
                return Ok(());
            }
            let root = self.options.save_dir.clone().context("saving is off")?;
            let mvp = self.mvp.as_ref().context("game is preparing")?;
            let (index, paint) = (mvp.world.index.clone(), mvp.car_paint.clone());
            let (police, police_r2) = (self.options.police, self.options.rapier_r2);
            self.start.serial = self
                .start
                .serial
                .checked_add(1)
                .context("start read lifetime")?;
            let serial = self.start.serial;
            self.start.reading = Some(serial);
            self.start.wait = Some("saved game");
            let proxy = self.proxy.clone();
            // The same worker read/migration/admission as the in-game Load.
            self.runtime.spawn_blocking(move || {
                let result = saves::load::read_with_police_backend(
                    &root, "auto", &index, &paint, police, police_r2,
                )
                .map(Box::new);
                let _ = proxy.send_event(Event::StartContinueRead(serial, result));
            });
            return Ok(());
        }
        // Source main.ts: the game begins at the chosen place, so the held
        // start must already be there (start_place_frame re-aims it).
        if let Some(dep)=choice.departure {
            use sop_core::trams::line9::Unavailable;
            if self.tram_service.error.is_some() || self.tram_service.gpu_error.is_some() {
                self.reject_departure(Unavailable::NoService);
                return Ok(());
            }
            if !self.tram_cold_ready() {
                self.start.wait=Some("tram fleet");
                return Ok(());
            }
            let mut clock=self.progress.clock;
            clock.set_time(dep.clock_start());
            let target=match self.tram_service.departure_point(dep,&clock){
                Ok(p)=>p,
                Err(reason)=>{self.reject_departure(reason);return Ok(())}
            };
            if self.cold_startup!=Some(target) {
                if let Err(e)=self.start_retarget(target) {
                    tracing::warn!(%e,"line 9 platform unavailable");
                    self.reject_departure(Unavailable::Diagram);
                }
                return Ok(());
            }
        } else if !self.start_place_settled() {
            self.start.wait = Some("place");
            return Ok(());
        }
        if choice.weather != sop_core::weather::Kind::Clear
            && self.require_weather_picture().is_err()
        {
            self.start.wait = Some("weather picture");
            return Ok(());
        }
        self.start_apply_new(choice)?;
        self.start.released = true;
        self.start.wait = Some("publishing");
        Ok(())
    }
    /// Source main.ts after the button, for a new game: the clock ("Now" is the
    /// time now), season.set and weather.begin, before the held scene publishes
    /// (its trams, crowd and lighting then read the chosen clock and season).
    fn start_apply_new(&mut self, c: start::Choice) -> Result<()> {
        anyhow::ensure!(
            sop_core::season::Season::at(c.season_day).is_some(),
            "start season day"
        );
        let now = self.civil_clock.now()?;
        let initial = if let Some(ms) = self.options.test_initial_time_ms {
            self.civil_clock.at_millis(ms)?
        } else { now };
        self.options.launch.choose_time(&mut self.progress, c.time, initial);
        self.progress.season_day = c.season_day;
        if self.start_supports().weather {
            self.progress
                .weather
                .begin(
                    c.weather,
                    self.progress.clock.t,
                    c.live,
                    now.at_millis as f64,
                )
                .map_err(|e| anyhow::anyhow!("start weather: {e:?}"))?;
            if c.live {
                self.progress.weather.fixed=false;
                self.live_weather.after_start_report();
            }
            // Beta mist can only reach this choice through an explicit selection.
            if c.weather == sop_core::weather::Kind::Mist {
                self.progress.weather.fixed = true;
            }
        }
        Ok(())
    }
    /// Continue's slot read finished: convert the held fresh scene into the
    /// established startup restore, exactly as Loaded does for `--resume`.
    pub(super) fn start_continue_read(
        &mut self,
        serial: u64,
        result: Result<Box<saves::restore::Resume>, saves::load::Error>,
    ) {
        if self.start.reading != Some(serial) || !self.start.holds() {
            return;
        }
        self.start.reading = None;
        let resume = match result {
            Ok(resume) => *resume,
            Err(error) => {
                tracing::warn!(%error, "start screen Continue unavailable; saved game retained");
                self.start_continue_failed(match error.kind() {
                    saves::load::Kind::Read | saves::load::Kind::NoSave => Notice::ReadFailed,
                    _ => Notice::Unsupported,
                });
                return;
            }
        };
        // Same admission as the startup loader.
        if resume.weather_requires_picture()
            && !(self.options.stream && self.options.source_atmosphere)
        {
            self.start_continue_failed(Notice::Unsupported);
            return;
        }
        if self.pending_restore.is_some() || self.menu_candidate.is_some() || self.menu_loading {
            self.start_continue_failed(Notice::Unsupported);
            return;
        }
        let at = resume.target;
        // Continue stages the saved position while the menu still owns the
        // scene. At commit the staged and final points can already be equal,
        // so discard the old street's camera before moving the placeholder.
        self.overhead_zoom.rebind_player(
            self.scene_epoch,
            [self.game.walker.x, self.game.walker.y],
            at,
        );
        self.game.walker.x = at[0];
        self.game.walker.y = at[1];
        if !resume.is_cycle() {
            self.game.car = sop_core::driving::Car::new(at[0] - 2., at[1] + 5., self.game.walker.h);
        }
        // The fresh scene was never published: no stock, constructor or Scene
        // owner was started for it while held. Its target is simply replaced.
        self.cold_startup = None;
        self.startup_stock = None;
        self.game.paused = true;
        self.pending_restore = Some(resume);
        if let Some(stream) = &mut self.streaming {
            stream.invalidate();
        }
        self.start.released = true;
        self.start.wait = Some("restoring");
    }
    fn reject_departure(&mut self,error:sop_core::trams::line9::Unavailable) {
        self.start.screen.departure_unavailable(error);
        self.start.pending=None;
        self.start.wait=None;
        if let Some(view)=self.start.screen.view().native_view(){self.game.view=view;}
    }
    fn start_continue_failed(&mut self, notice: Notice) {
        self.start.screen.continue_failed(notice);
        self.start.pending = None;
        self.start.reading = None;
        self.start.wait = None;
    }
    /// Source language toggle (pause menu L, start screen Language): every
    /// panel relabels in memory, then the independent `lang` preference write.
    pub(super) fn switch_language(&mut self) {
        use native_pause_menu::language::{Lang, Receipt, next};
        let language = next(self.pause_menu.status().language);
        self.statistics.setting("Language",if language==Lang::Cs{"cs"}else{"en"});
        self.pause_menu.set_language(language);
        self.saved_games.set_language(language);
        self.audio_settings.set_language(language);
        self.first_person_settings.set_language(language);
        self.settings_panel.set_language(language);
        self.transfer.set_language(language);
        self.start.screen.set_language(language);
        if let Some(runtime) = &mut self.missions
            && let Err(error) = runtime.set_language(u64::from(self.scene_epoch), language)
        {
            tracing::warn!(%error, "phone language update unavailable");
        }
        // Source language selection applies in memory even when
        // its independent canonical preference cannot be written.
        let receipt = match self.audio_preferences.profile_mode() {
            native_audio_preferences::ProfileMode::Disabled => Receipt::SessionOnly,
            native_audio_preferences::ProfileMode::Unavailable => Receipt::WriteFailed,
            native_audio_preferences::ProfileMode::Ready => {
                let value = match language {
                    Lang::En => "en",
                    Lang::Cs => "cs",
                };
                match sop_app::persistence::Storage::set_item(
                    self.audio_preferences.radio_store(),
                    "lang",
                    value,
                ) {
                    Ok(()) => Receipt::Stored,
                    Err(_) => Receipt::WriteFailed,
                }
            }
        };
        self.pause_menu.report_language(receipt);
    }
    pub(super) fn start_screen_status(&self) -> serde_json::Value {
        let s = &self.start.screen;
        let ready = self.mvp.is_some() && self.started.is_some();
        serde_json::json!({
            "mode": self.options.start_screen,
            "open": s.is_open(),
            "holds": self.start.holds(),
            "released": self.start.released,
            "phase": s.phase(),
            "poster": self.gpu.as_ref().and_then(|gpu|gpu.renderer.start_poster_status()),
            "choice_rows":s.choice_rows(),
            "resuming": s.resuming(),
            "departure": s.departure(),
            "saved": match s.saved() {
                Saved::Off => "off",
                Saved::Reading => "reading",
                Saved::None => "none",
                Saved::Found(_) => "found",
                Saved::Lost => "lost",
                Saved::Unavailable => "unavailable",
            },
            "notice": s.notice(),
            "selected": s.selected(),
            "view": s.view().as_str(),
            "pending": self.start.pending,
            "reading": self.start.reading,
            "wait": self.start.wait,
            "screen": s.items(ready),
            "character": self.character_status(),
            "portraits": self.portraits_status(),
            "place": self.start_place_status(),
            "revision": s.revision(),
        })
    }
}
