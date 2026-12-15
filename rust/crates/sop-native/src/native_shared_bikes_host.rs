//! Narrow application binding. Root owns the surrounding tick/R1/input order.
use crate::*;
impl App {
    pub(super) fn request_shared_bikes(&mut self) {
        if !self.options.cycles || self.shared_bikes_loading || self.shared_bikes_loaded {
            return;
        }
        let (Some(mvp), Some(stream)) = (&self.mvp, &self.streaming) else {
            return;
        };
        self.shared_bikes_loading = true;
        let index = mvp.world.index.clone();
        let budget = stream.navigation.drive.budget().clone();
        let location = self.options.data.clone();
        let cancel = self.shared_bikes_cancel.clone();
        let proxy = self.proxy.clone();
        self.runtime.spawn(async move {
            let result = match assets::Assets::new(&location) {
                Ok(source) => native_shared_bikes_io::load(&source, index, budget, cancel)
                    .await
                    .map_err(|e| format!("{e}")),
                Err(_) => Err("invalid shared-bike source location".into()),
            };
            let _ = proxy.send_event(Event::SharedBikesPrepared(result));
        });
    }
    pub(super) fn ensure_shared_book(&mut self) {
        if !self.options.cycles || self.shared_bikes.is_some() {
            return;
        }
        let (Some(source), Some(mvp), Some(stream)) =
            (&self.shared_bikes_source, &self.mvp, &self.streaming)
        else {
            return;
        };
        let budget = stream.navigation.drive.budget();
        if self.city_ids.is_none() {
            match sop_core::city_identity::CityIds::new(budget, 1024) {
                Ok(ids) => self.city_ids = Some(ids),
                Err(error) => {
                    self.shared_bikes_error = Some(format!("{error}"));
                    return;
                }
            }
        }
        let bytes = budget.usage().bytes;
        if self.shared_bikes_budget_attempt == Some(bytes) {
            return;
        }
        self.shared_bikes_budget_attempt = Some(bytes);
        match native_shared_bikes::NativeSharedBikes::new(
            source.clone(),
            &mvp.world.index,
            budget,
            self.city_ids.as_ref().unwrap().clone(),
        ) {
            Ok(book) => {
                self.shared_bikes = Some(Box::new(book));
                self.shared_bikes_error = None;
                self.shared_bikes_budget_attempt = None;
            }
            Err(error) => self.shared_bikes_error = Some(format!("{error}")),
        }
    }
    pub(super) fn fresh_shared_book(
        &self,
        candidate_ids:Option<&sop_core::city_identity::CityIds>,
    ) -> Result<Option<Box<native_shared_bikes::NativeSharedBikes>>> {
        if !self.options.cycles {
            return Ok(None);
        }
        let Some(source) = &self.shared_bikes_source else {
            return Ok(None);
        };
        let mvp = self.mvp.as_ref().context("shared-bike map owner absent")?;
        let stream = self
            .streaming
            .as_ref()
            .context("shared-bike graph owner absent")?;
        let budget = stream.navigation.drive.budget();
        let ids=candidate_ids.context("shared-bike candidate city identity owner absent")?;
        Ok(Some(Box::new(native_shared_bikes::NativeSharedBikes::new(
            source.clone(),
            &mvp.world.index,
            budget,
            ids.clone(),
        )?)))
    }
    pub(super) fn shared_bikes_status(&self) -> serde_json::Value {
        let pictures = self
            .gpu
            .as_ref()
            .zip(self.cycle_visuals.as_ref())
            .zip(self.mvp.as_ref())
            .map(|((gpu, cycles), mvp)| {
                native_shared_bikes_ready::Pictures {
                    renderer: Some(&gpu.renderer),
                    assets: &cycles.assets,
                    model: &mvp.avatar,
                }
                .ready()
                .is_ok()
            })
            .unwrap_or(false);
        serde_json::json!({"requested":self.options.cycles,"loading":self.shared_bikes_loading,"source_ready":self.shared_bikes_source.is_some(),"identity_current":self.shared_bikes.as_ref().zip(self.city_ids.as_ref()).is_some_and(|(book,ids)|book.owns_city(ids)),"source_absent":self.shared_bikes_loaded&&self.shared_bikes_source.is_none()&&self.shared_bikes_error.is_none(),"source_error":self.shared_bikes_error,"render_ready":pictures,"ready":pictures&&self.shared_bikes.is_some(),"source_sha256":self.shared_bikes_source.as_ref().map(|s|s.digest().iter().map(|b|format!("{b:02x}")).collect::<String>()),"source_cpu_bytes":self.shared_bikes_source.as_ref().map(|s|s.retained_bytes()),"runtime":self.shared_bikes.as_ref().zip(self.city_motion.as_ref()).map(|(book,(motion,_))|book.status_owned(motion,&self.player_vehicle,&self.game))})
    }
}
pub(super) fn left(
    book: &mut Option<Box<native_shared_bikes::NativeSharedBikes>>,
    ui: &mut native_ticket_notice::TicketNotice,
    key: sop_core::city_identity::CityActorId,
    motion: &mut native_motion::NativeMotion,
    clock: f64,
    language: sop_app::persistence::preferences::Lang,
    wallet: &mut sop_core::money::Wallet,
) -> Result<()> {
    let body = motion
        .vehicle_mut(key)
        .context("actual returned bike body absent")?;
    if let Some(book) = book {
        if body.car.share.is_some() {
            anyhow::ensure!(
                body.is_source_shared_bike(),
                "actual shared-bike provenance absent"
            )
        }
        let before = book.event_sequence();
        let result = book.leave(key, &mut body.car, clock, wallet);
        if book.event_sequence() != before {
            ui.bike_events(book, language)
                .map_err(|e| anyhow::anyhow!("shared-bike notice: {e:?}"))?;
        }
        result?;
    } else {
        anyhow::ensure!(
            body.car.share.is_none(),
            "actual shared-bike rental owner absent"
        )
    }
    Ok(())
}
