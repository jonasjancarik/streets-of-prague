//! App wiring for the Source Character (native_character, sop_app::character).
//! The start screen's pick is stored as Source saveCharacter does and the
//! actual Rocketbox body is prepared on a worker through the agreed shared
//! helper `sop_app::mvp::prepare_character` (dressed as Source dresses the
//! player: Walker look `Look::SOURCE_SELF`, colourway avatarDyes.outfit(body,
//! look); the same clips/actions as the canonical foreground; no appearance
//! preference exists in Source). It is installed while the start
//! screen holds the paused, unpublished scene, atomically: the renderer's GPU
//! preparation first (failure keeps the current body), then the renderer
//! install, the `Mvp.detailed_avatar` swap and the one SELF controller
//! together. Every SELF consumer (walk, seat, door, eye, third person, cycles,
//! city cars, buses) reads that same prepared body and controller; overhead
//! keeps the simple kit. No second controller, mover or physics body exists.
use crate::*;
use sop_world::models::avatar::{MAX_FOREGROUND_AVATAR_CPU_BYTES, PreparedAvatar};

/// A worker-prepared body awaiting install.
pub(super) struct Prepared {
    pub serial: u64,
    pub avatar: Box<PreparedAvatar>,
    /// Old + new: the incoming body's CPU stays charged to the streaming cache
    /// until it has replaced the old one (dropped with this value).
    pub credit: Option<sop_world::streaming::TemporaryCpu>,
}

impl App {
    /// Launch: Source savedCharacter() and this launch's `anyone` draw. Only a
    /// run that opens the start screen dresses SELF from them (begin()).
    pub(super) fn character_launch(&mut self) {
        self.start.character = native_character::Host::new(
            self.audio_preferences.character(),
            native_character::draw_anyone(),
        );
    }
    /// Whether this run can dress SELF in another actual body: the streamed
    /// foreground always prepares the detailed Rocketbox player.
    pub(super) fn character_supported(&self) -> bool {
        self.options.stream && !self.options.foundation
    }
    /// Start-screen Character row / picker: Source `character.pick(c)` is
    /// saveCharacter(c) then pickCharacter(c) (the player re-dresses at once).
    pub(super) fn character_pick(&mut self, c: sop_app::character::Character) {
        self.settings_receipt = Some(self.audio_preferences.set_character(c));
        self.start.character.pick(c);
    }
    /// Per frame while the start screen holds: install a prepared body, then
    /// start the next preparation if the pick changed.
    pub(super) fn character_frame(&mut self) {
        if let Err(error) = self.character_commit() {
            tracing::warn!(%error, "character install unavailable; current body kept");
        }
        self.character_request();
    }
    fn character_request(&mut self) {
        // The canonical body is prepared with the map; picks wait for it.
        if self.mvp.is_none() {
            return;
        }
        let Some(request) = self.start.character.request() else {
            return;
        };
        // Funded before the worker starts, from the same streaming cache as
        // other temporary CPU work; unavailable credit retries next frame.
        let credit = match &self.streaming {
            Some(stream) => {
                match stream
                    .cache
                    .reserve_temporary_cpu(MAX_FOREGROUND_AVATAR_CPU_BYTES)
                {
                    Some(credit) => Some(credit),
                    None => {
                        self.start.character.defer(request.serial);
                        return;
                    }
                }
            }
            None => None,
        };
        let assets = match assets::Assets::new(&self.options.assets) {
            Ok(assets) => assets,
            Err(error) => {
                let _ = self
                    .start
                    .character
                    .prepared(request.serial, Err(format!("{error:#}")));
                return;
            }
        };
        let proxy = self.proxy.clone();
        self.runtime.spawn(async move {
            let result = sop_app::mvp::prepare_character(&assets, request.body)
                .await
                .map(|avatar| Prepared {
                    serial: request.serial,
                    avatar: Box::new(avatar),
                    credit,
                })
                .map_err(|error| format!("{error:#}"));
            let _ = proxy.send_event(Event::CharacterPrepared(request.serial, result));
        });
    }
    /// The worker finished: keep the latest pick's body for install, drop the rest.
    pub(super) fn character_prepared(&mut self, serial: u64, result: Result<Prepared, String>) {
        let (outcome, prepared) = match result {
            Ok(prepared) => (Ok(()), Some(prepared)),
            Err(error) => (Err(error), None),
        };
        match self.start.character.prepared(serial, outcome) {
            // The worker must have prepared the body that was asked for.
            native_character::Disposition::Commit(body) => match prepared {
                Some(p) if p.avatar.source.choice.index() == usize::from(body) => {
                    self.character_ready = Some(p)
                }
                _ => self
                    .start
                    .character
                    .abandon(serial, Some("prepared body differs from the pick".into())),
            },
            native_character::Disposition::Drop => {}
        }
        if let Some(window) = &self.window {
            window.request_redraw();
        }
    }
    fn character_commit(&mut self) -> Result<()> {
        let Some(request) = self.start.character.awaiting() else {
            return Ok(());
        };
        if self.start.character.superseded() || !self.start.holds() {
            self.character_ready = None;
            self.start.character.abandon(request.serial, None);
            return Ok(());
        }
        // No other holder may share the Mvp while it is swapped, and a GPU
        // initialization in flight reads it: wait for either to finish.
        if self.initializing
            || self.poses.is_none()
            || !self.mvp.as_mut().is_some_and(|m| Arc::get_mut(m).is_some())
        {
            return Ok(());
        }
        let Some(prepared) = self.character_ready.take() else {
            self.start
                .character
                .abandon(request.serial, Some("prepared body lost".into()));
            return Ok(());
        };
        anyhow::ensure!(
            prepared.serial == request.serial,
            "character install serial"
        );
        match self.character_install(prepared) {
            Ok(()) => {
                self.start.character.committed(request.serial);
                Ok(())
            }
            Err(error) => {
                self.start
                    .character
                    .abandon(request.serial, Some(format!("{error:#}")));
                Err(error)
            }
        }
    }
    fn character_install(&mut self, prepared: Prepared) -> Result<()> {
        let Prepared { avatar, credit, .. } = prepared;
        let controller = avatar.controller(0, 0)?;
        let packet = avatar.pose(&controller)?;
        // Without a renderer yet, its initialization prepares the swapped body
        // itself (presentation reads Mvp.detailed_avatar there): CPU swap only.
        if let Some(gpu) = self.gpu.as_mut() {
            // The same old owner survives until all incoming writes really ACK.
            // No catalogue alias discount is made without its retained real loan.
            anyhow::ensure!(gpu.foreground_candidate_credit.is_none(),"failed SELF candidate remains paid until device retirement");
            if let Some(stream)=&self.streaming{
                gpu.foreground_candidate_credit=Some(native_service_gpu::Credit::reserve_cache(&stream.cache,native_service_gpu::Quote::foreground(&gpu.renderer,&avatar)?)?);
                gpu.foreground_candidate_credit.as_mut().unwrap().begin(&gpu.renderer.device);
            }
            // A live Source scene keeps its exact layouts/generation and every
            // other material owner. Its compatible candidate includes the real
            // initial-pose ACK before the visible body/controller publication.
            let compatible=gpu.renderer.source_scene().is_some();
            let ready=if compatible {
                self.runtime.block_on(gpu.renderer.prepare_avatar_replacement(&avatar,&packet))?
            }else{
                let ready=self.runtime.block_on(gpu.renderer.prepare_avatar(&avatar))?;
                self.runtime.block_on(gpu.renderer.wait_source_preparation())?;
                ready
            };
            let actual=ready.retained_bytes();
            anyhow::ensure!(
                self.mvp.as_mut().is_some_and(|m| Arc::get_mut(m).is_some()),
                "Mvp shared during character install"
            );
            if compatible {
                // Contracting acknowledged upload credit can still refuse; do
                // it while both old body and new candidate remain untouched.
                if let Some(credit)=&mut gpu.foreground_candidate_credit{credit.acknowledged(actual)?;}
                gpu.renderer.install_avatar_replacement(ready,&avatar.source)?;
            }else{
                gpu.renderer.install_avatar(ready,&avatar.source,&packet)?;
                self.runtime.block_on(gpu.renderer.wait_source_preparation())?;
                if let Some(credit)=&mut gpu.foreground_candidate_credit{credit.acknowledged(actual)?;}
            }
            if self.streaming.is_some(){gpu.foreground_credit=gpu.foreground_candidate_credit.take();}
        }
        let mvp = Arc::get_mut(self.mvp.as_mut().context("Mvp absent")?)
            .context("Mvp shared during character install")?;
        let poses = self.poses.as_mut().context("foreground poses absent")?;
        // Infallible from here: the renderer, Mvp and SELF controller agree.
        let old = mvp.detailed_avatar.replace(*avatar);
        poses.replace_detailed(controller);
        drop(old);
        drop(credit);
        tracing::info!(
            body = ?mvp.detailed_avatar.as_ref().map(|a| a.source.choice.id()),
            "start screen character on the player"
        );
        Ok(())
    }
    pub(super) fn character_status(&self) -> serde_json::Value {
        let mut status = self.start.character.status();
        status["supported"] = self.character_supported().into();
        status["prepared_body"] = self
            .mvp
            .as_ref()
            .and_then(|m| m.detailed_avatar.as_ref())
            .map(|a| a.source.choice.id())
            .into();
        status["ready_to_install"] = self.character_ready.is_some().into();
        status
    }
}
