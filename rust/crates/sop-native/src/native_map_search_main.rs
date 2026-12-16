//! Native ordinary map adapter. The existing map/Satnav alone accept a choice.
use crate::{
    App, Event,
    native_map_search::{self, Submission},
};
use anyhow::{Context, Result, ensure};
use sop_app::mvp::MapSearchInput as Input;
use std::time::Duration;
use winit::{
    event::{ElementState, Ime, WindowEvent},
    keyboard::{KeyCode, PhysicalKey},
};
impl App {
    fn begin_map_paste(&mut self) {
        if !self.input_focused || self.suspended || self.occluded || self.exit_requested {
            return;
        }
        let Some(request) = self.navigation_map.search_mut().and_then(|s| s.begin_paste()) else {
            return;
        };
        if cfg!(windows) {
            self.finish_map_paste(request, super::native_map_search_clipboard::read().ok());
        } else {
            let proxy = self.proxy.clone();
            self.runtime.spawn_blocking(move || {
                if request.valid() {
                    let value = super::native_map_search_clipboard::read().ok();
                    let _ = proxy.send_event(Event::MapPaste(request, value));
                }
            });
        }
    }

    pub(super) fn finish_map_paste(&mut self, request: native_map_search::Paste, text: Option<String>) {
        if !self.input_focused || self.suspended || self.occluded || self.exit_requested
            || !self.navigation_map.search_active()
            || !self.navigation_map.search().is_some_and(|s| s.accepts_paste(&request))
        {
            return;
        }
        if let Some(value) = text {
            if let Err(error) = self.map_search_action(Input::Text { value }) {
                tracing::debug!(%error,"search paste refused");
            }
        } else {
            self.navigation_map.search_mut().unwrap().paste_failed();
            self.refresh(0.);
            if let Some(window) = &self.window {
                window.request_redraw();
            }
        }
    }

    pub(super) fn map_search_action(&mut self, input: Input) -> Result<()> {
        ensure!(
            self.navigation_map.active() && !self.start_map_up(),
            "open the navigation map first"
        );
        if let Some(search) = self.navigation_map.search_mut() {
            search.cancel_paste();
        }
        let stream = self
            .streaming
            .as_ref()
            .context("search map streaming absent")?;
        let index = self
            .mvp
            .as_ref()
            .context("search map owner absent")?
            .world
            .index
            .clone();
        let budget = stream.navigation.drive.budget().clone();
        if self.map_search_rate.is_none() {
            self.map_search_rate = Some(native_map_search::Rate::new(&budget)?);
        }
        let rate = self.map_search_rate.as_ref().unwrap().clone();
        let mut chosen = None;
        match input {
            Input::Open => {
                let configured = self
                    .options
                    .geocoding_endpoint
                    .as_deref()
                    .unwrap_or(native_map_search::DEFAULT_ENDPOINT);
                let search = self
                    .navigation_map
                    .search_mut()
                    .context("search map preparation absent")?;
                search.open(&index, u64::from(self.scene_epoch), &budget, configured)?;
                if let Some(window) = &self.window {
                    window.set_ime_allowed(true);
                }
                if let Some(work) = match search.prepare_names(&budget) {
                    Ok(work) => work,
                    Err(error) if resource_limit(&error) => {
                        search.memory_wait();
                        None
                    }
                    Err(error) => return Err(error),
                } {
                    let key = work.key();
                    let source = stream.service_source();
                    let proxy = self.proxy.clone();
                    let task = self.runtime.spawn(async move {
                        let raw = source.read_bounded("names.json", work.read_limit()).await;
                        let done = work.finish(raw);
                        let _ = proxy.send_event(Event::MapSearch(Box::new(done)));
                    });
                    search.bind(key, task.abort_handle())?;
                }
            }
            Input::Close => self
                .navigation_map
                .search_mut()
                .context("search map absent")?
                .close(),
            other => {
                let search = self
                    .navigation_map
                    .search_mut()
                    .context("search map absent")?;
                ensure!(search.active(), "place search is closed");
                match other {
                    Input::Text { value } => search.text(&value)?,
                    Input::Backspace => search.backspace()?,
                    Input::Clear => search.clear()?,
                    Input::Next => search.step_selection(true),
                    Input::Previous => search.step_selection(false),
                    Input::Choose { index } => chosen = Some(search.choose(index)?),
                    Input::Submit => match match search.prepare_submit(&index, &budget, &rate) {
                        Ok(work) => work,
                        Err(error) if resource_limit(&error) => {
                            search.memory_wait();
                            Submission::None
                        }
                        Err(error) => return Err(error),
                    } {
                        Submission::None => {}
                        Submission::Picked(hit) => chosen = Some(hit),
                        Submission::Work(work) => {
                            let key = work.key();
                            let proxy = self.proxy.clone();
                            let task = self.runtime.spawn(async move {
                                let raw = read_address(&work).await;
                                let done = work.finish(raw);
                                let _ = proxy.send_event(Event::MapSearch(Box::new(done)));
                            });
                            search.bind(key, task.abort_handle())?;
                        }
                    },
                    Input::Open | Input::Close => unreachable!(),
                }
            }
        }
        if let Some(hit) = chosen {
            self.navigation_map.search_pick(
                hit,
                &stream.coverage,
                &stream.navigation,
                self.pause_menu.status().language,
            )?;
            if self.navigation_map.search_active() {
                self.navigation_map.search_mut().unwrap().outside();
            }
        }
        if !self.navigation_map.search_active()
            && let Some(window) = &self.window
        {
            window.set_ime_allowed(false);
        }
        self.pointer.invalidate();
        self.clear_play_input();
        self.physics.discard_wall_debt();
        self.refresh(0.);
        if let Some(window) = &self.window {
            window.request_redraw();
        }
        Ok(())
    }
    pub(super) fn map_search_key(
        &mut self,
        key: KeyCode,
        state: ElementState,
        repeat: bool,
        from_pad: bool,
    ) -> bool {
        if !self.navigation_map.search_active() || key == KeyCode::F5 {
            return false;
        }
        if state != ElementState::Pressed {
            return true;
        }
        let search = self.navigation_map.search_mut().unwrap();
        if search.composing() {
            return true;
        }
        if from_pad {
            let shift = match key {
                KeyCode::ArrowLeft => -1,
                KeyCode::ArrowRight => 1,
                KeyCode::PageUp => -6,
                KeyCode::PageDown => 6,
                _ => 0,
            };
            if shift != 0 {
                search.pad_shift(shift);
                self.refresh(0.);
                if let Some(window) = &self.window {
                    window.request_redraw();
                }
                return true;
            }
        }
        let input = match key {
            KeyCode::Insert if from_pad && !repeat => Some(Input::Text {
                value: search.pad_char().to_string(),
            }),
            KeyCode::Escape if !repeat => Some(Input::Close),
            KeyCode::Enter if !repeat => Some(Input::Submit),
            KeyCode::ArrowDown => Some(Input::Next),
            KeyCode::ArrowUp => Some(Input::Previous),
            KeyCode::Backspace => Some(Input::Backspace),
            _ => None,
        };
        if let Some(input) = input
            && let Err(error) = self.map_search_action(input)
        {
            tracing::debug!(%error,"map search action refused");
        }
        true
    }
    pub(super) fn map_search_window(&mut self, event: &WindowEvent) -> bool {
        if !self.navigation_map.search_active() {
            return false;
        }
        match event {
            WindowEvent::Focused(false) => {
                if let Some(search) = self.navigation_map.search_mut() {
                    search.set_control(false);
                    let _ = search.preedit("");
                }
                false
            }
            WindowEvent::ModifiersChanged(modifiers) => {
                self.navigation_map
                    .search_mut()
                    .unwrap()
                    .set_control(modifiers.state().control_key()
                        || (cfg!(target_os="macos") && modifiers.state().super_key()));
                true
            }
            WindowEvent::Ime(Ime::Preedit(text, _)) => {
                if let Err(error) = self.navigation_map.search_mut().unwrap().preedit(text) {
                    tracing::debug!(%error,"search composition refused");
                }
                self.refresh(0.);
                true
            }
            WindowEvent::Ime(Ime::Commit(text)) => {
                self.pad.keyboard_used();
                if text.len() > native_map_search::QUERY_LIMIT {
                    self.navigation_map.search_mut().unwrap().input_limit();
                    self.refresh(0.);
                    return true;
                }
                if let Some(search) = self.navigation_map.search_mut() {
                    let _ = search.preedit("");
                }
                if let Err(error) = self.map_search_action(Input::Text {
                    value: text.clone(),
                }) {
                    tracing::debug!(%error,"search text refused");
                }
                true
            }
            WindowEvent::KeyboardInput { event, .. } => {
                if event.state == ElementState::Pressed { self.pad.keyboard_used(); }
                if let PhysicalKey::Code(key) = event.physical_key {
                    if key == KeyCode::F5 {
                        return false;
                    }
                    // IME owns its composition keys; only the real Commit
                    // event appends text or makes Enter a search action.
                    if self.navigation_map.search().unwrap().composing() {
                        return true;
                    }
                    if matches!(
                        key,
                        KeyCode::Escape
                            | KeyCode::Enter
                            | KeyCode::ArrowUp
                            | KeyCode::ArrowDown
                            | KeyCode::Backspace
                    ) {
                        return self.map_search_key(key, event.state, event.repeat, false);
                    }
                    if event.state == ElementState::Pressed
                        && !self.navigation_map.search().unwrap().composing()
                    {
                        if self.navigation_map.search().unwrap().control() {
                            if key == KeyCode::KeyV && !event.repeat {
                                self.begin_map_paste();
                            }
                        } else if let Some(text) = event.text.as_deref().filter(|s| {
                            s.len() <= native_map_search::QUERY_LIMIT
                                && !s.chars().any(char::is_control)
                        }) && let Err(error) = self.map_search_action(Input::Text {
                            value: text.to_owned(),
                        }) {
                            tracing::debug!(%error,"search text refused");
                        }
                    }
                }
                true
            }
            WindowEvent::MouseWheel { .. } => true,
            _ => false,
        }
    }
}
async fn read_address(work: &native_map_search::AddressWork) -> Result<Vec<u8>> {
    let client = reqwest::Client::builder()
        .user_agent(concat!(
            "StreetsOfPrague-Native/",
            env!("CARGO_PKG_VERSION"),
            " (+https://github.com/jonasjancarik/streets-of-prague)"
        ))
        .http1_only()
        .pool_max_idle_per_host(0)
        .redirect(reqwest::redirect::Policy::none())
        .timeout(Duration::from_secs(20))
        .build()?;
    let mut response = client
        .get(work.url())
        .header(reqwest::header::ACCEPT_LANGUAGE, native_map_search::ACCEPT_LANGUAGE)
        .send()
        .await?;
    ensure!(response.status().is_success(), "geocoding status {}", response.status());
    let limit = work.read_limit();
    ensure!(
        response.content_length().is_none_or(|n| n <= limit as u64),
        "geocoding reply length"
    );
    let mut raw = Vec::with_capacity(limit);
    while let Some(part) = response.chunk().await? {
        ensure!(
            raw.len()
                .checked_add(part.len())
                .is_some_and(|n| n <= limit),
            "geocoding reply bound"
        );
        raw.extend_from_slice(&part);
    }
    Ok(raw)
}

fn resource_limit(error: &anyhow::Error) -> bool {
    error
        .downcast_ref::<sop_core::network::NetworkError>()
        .is_some_and(|e| matches!(e, sop_core::network::NetworkError::Limit(_)))
}
