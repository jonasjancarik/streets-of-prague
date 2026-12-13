//! Installed Metro street inspector, sharing real city/Wallet/model owners.
use crate::*;
impl App {
    pub(super) fn inspector_pay(&mut self) -> Result<bool> {
        if self
            .police
            .inspector
            .as_ref()
            .is_none_or(|i| i.core.phase != sop_core::inspector::Phase::Decide)
            || self.metro_trip.active()
            || self.game.paused
            || self.menu_loading
            || self.startup_pending()
            || self.photo.active()
            || self.navigation_map.active()
            || self.controls_help.is_open()
            || self.audio_settings.is_open()
            || self.first_person_settings.is_open()
            || self.transfer.is_open()
            || self.missions.as_ref().is_some_and(|m| m.dialog_active())
        {
            return Ok(false);
        }
        self.inspector_step(0., true)
    }
    pub(super) fn inspector_step(&mut self, dt: f64, pay: bool) -> Result<bool> {
        self.inspector_step_transit(dt, pay, false)
    }
    pub(super) fn inspector_step_transit(
        &mut self,
        dt: f64,
        pay: bool,
        run_now: bool,
    ) -> Result<bool> {
        if self
            .police
            .inspector
            .as_ref()
            .is_none_or(|i| i.core.phase == sop_core::inspector::Phase::Off)
        {
            if let (Some(i), Some(p)) = (&mut self.police.inspector, &self.police.owner) {
                i.forgive_debt_if_clear(p.wanted.stars());
            }
            return Ok(false);
        }
        let (
            Some(mvp),
            Some(stream),
            Some(camera),
            Some(traffic),
            Some(crowd),
            Some(owner),
            Some(inspector),
            Some(nearby),
        ) = (
            &self.mvp,
            &self.streaming,
            self.camera,
            &self.city_traffic,
            &self.city_crowd,
            &mut self.police.owner,
            &mut self.police.inspector,
            &self.police.nearby,
        )
        else {
            anyhow::bail!("inspector actual owners unavailable")
        };
        let figures = self
            .people_visuals
            .as_ref()
            .map(|p| &p.assets.figures)
            .or_else(|| self.cycle_visuals.as_ref().map(|p| &p.assets.figures))
            .context("actual inspector figures unavailable")?;
        let world = GroundView::new(&mvp.world, Some(stream));
        let bodies = self.player_vehicle.bodies(&mut self.game).with_player_air(self.player_air.player_context());
        let environment = native_police_main::Environment {
            world: &world,
            stream,
            signals: self.signal_head_placement.as_ref(),
            clock: self.progress.clock.t,
            camera,
            radius: self.overhead_zoom.offscreen_radius(
                camera.fov,
                self.window.as_ref().map_or(1., |w| {
                    let s = w.inner_size();
                    s.width.max(1) as f64 / s.height.max(1) as f64
                }),
            )?,
            nearby: Some(nearby),
        tracks:self.police.tracks.as_ref(),
        };
        let season =
            sop_core::season::Season::at(self.progress.season_day).context("inspector season")?;
        inspector.update_with_context(
            u64::from(self.scene_epoch),
            dt,
            &bodies,
            owner,
            traffic,
            crowd,
            &stream.navigation,
            &stream.coverage,
            &environment,
            self.lighting_state.map_or(0., |s| s.dark),
            sop_core::crowd::Wardrobe {
                cold: season.cold,
                warm: season.shares()[1],
            },
            &mvp.avatar,
            figures,
            &mut || self.random.draw(),
            &mut self.progress.wallet,
            pay,
            native_police::inspector::PlayerContext{riding:self.tram_service.active()||self.bus_service.active(),suppress_foot:self.taxi.riding()||self.player_air.active()||self.tram_service.active()||self.bus_service.active()||self.funicular.active()||self.ferries.active()||self.boats.active(),in_vehicle:self.taxi.riding()||bodies.game().driving||self.bus_service.active()||self.boats.active()||self.player_air.active(),air:self.player_air.inspector_observer(&world)?},
            run_now,
        )?;
        inspector.forgive_debt_if_clear(owner.wanted.stars());
        if !pay {
            self.police.inspector_updated = true;
        }
        Ok(true)
    }
    pub(super) fn inspector_no_ticket(&mut self) -> Result<bool> {
        let Some(permit) = self.reserve_inspector_trip()? else {
            return Ok(false);
        };
        self.metro_trip.authorize_without(
            permit,
            self.police.inspector.as_mut().context("inspector owner")?,
        )?;
        Ok(true)
    }
    pub(super) fn reserve_inspector_trip(
        &mut self,
    ) -> Result<Option<native_police::inspector::NoTicketPermit>> {
        let (Some(inspector), Some(mvp), Some(gpu), Some(traffic), Some((motion, _)), Some(crowd)) = (
            &mut self.police.inspector,
            &self.mvp,
            &self.gpu,
            &self.city_traffic,
            &self.city_motion,
            &self.city_crowd,
        ) else {
            return Ok(None);
        };
        let Some(figures) = self
            .people_visuals
            .as_ref()
            .map(|p| &p.assets.figures)
            .or_else(|| self.cycle_visuals.as_ref().map(|p| &p.assets.figures))
        else {
            return Ok(None);
        };
        let (Some(civilian), Some(stream)) = (&mut self.crowd_visuals, &self.streaming) else {
            return Ok(None);
        };
        if civilian.inspector.is_none() {
            civilian.inspector = Some(crate::native_inspector_view::View::prepare(
                civilian.prepared.clone(),
                stream.navigation.walk.budget(),
            )?);
        }
        if !civilian
            .inspector
            .as_ref()
            .is_some_and(|v| v.owns(&civilian.prepared) && v.ready(&gpu.renderer))
        {
            return Ok(None);
        }
        let protected = traffic
            .mounted_riders()
            .checked_add(motion.mounted_riders())
            .and_then(|n| n.checked_add(crowd.future_actor_obligations()))
            .context("inspector protected actor count")?;
        let permit = match inspector.reserve_trip(
            &mvp.avatar,
            figures,
            &gpu.renderer,
            protected,
            native_cycle_view::simple_capacity_with_inspector(),
        ) {
            Ok(permit) => permit,
            Err(error) => {
                tracing::debug!(?error, "inspector admission preparing");
                return Ok(None);
            }
        };
        Ok(Some(permit))
    }
}

/// Same actual owner on logical ticks and zero-dt camera/scale refreshes.
pub(super) fn picture(
    civilian: Option<&mut native_crowd_view::CivilianView>,
    inspector: Option<&native_police::inspector::Inspector>,
    camera: Option<Camera>,
    dt: f64,
    life_size: bool,
    detail: bool,
) -> Result<()> {
    let (Some(civilian), Some(camera)) = (civilian, camera) else {
        return Ok(());
    };
    let Some(view) = &mut civilian.inspector else {
        return Ok(());
    };
    let person = inspector
        .map(|i| i.visual())
        .transpose()?
        .flatten()
        .map(|p| native_inspector_view::Person {
            id: p.id,
            look: p.look,
            animation: p.animation,
            transform: p.transform,
        });
    view.update(person, camera, dt, life_size, detail)
}
