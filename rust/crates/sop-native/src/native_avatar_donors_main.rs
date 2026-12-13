//! Host-only cadence for the pure retained catalogue owner.
use crate::*;
impl App {
    /// Fresh play keeps genuine coarse figures while templates warm. Recovery
    /// of an already accepted full set holds presentation until its SAME models
    /// are uploaded; no partial roster or floor is consulted.
    pub(crate) fn prepare_civilian_donors(&mut self) -> Result<bool> {
        if !self.options.stream {
            return Ok(true);
        }
        // Even a held simulation or higher-priority actor can be waiting
        // on this upload's staging share. Poll before either admission gate.
        if let Some(gpu) = &mut self.gpu
            && !gpu.renderer.poll_background_avatar_upload()?
        {
            return Ok(self.crowd_visuals.as_ref().is_none_or(|v| v.donors.is_none()));
        }
        if self.population_picture_held()? || self.city_continuation.is_some() {
            return Ok(true);
        }
        let play_options = self.play_options();
        let (Some(view), Some(stream), Some(gpu)) =
            (&mut self.crowd_visuals, &mut self.streaming, &mut self.gpu)
        else {
            return Ok(true);
        };
        if !gpu.renderer.city_avatars_ready_for(&view.prepared.source) {
            return Ok(true);
        }
        if view.donors.as_ref().is_some_and(|sources| {
            sources
                .sources
                .iter()
                .all(|source| gpu.renderer.source_civilian_donor_ready_for(&source.source))
        }) {
            if let Some(cycles) = &mut self.cycle_visuals {
                cycles.retain_original_template(view.donors.as_ref().unwrap().original.clone())?;
                cycles.set_donor_models(view.donors.as_ref().unwrap().clone())?;
            }
            return Ok(true);
        }
        let recovery = view.donors.is_some();
        let start = recovery || self.avatar_donor_warm.is_some() || stream.fresh_catalogue_ready(|| {
            self.pending_restore.is_none() && self.cold_startup.is_none()
                && self.physics.ready() && stream.can_tick_with_options(&self.game, play_options)
        });
        let mut funding = stream.actor_funding();
        if !funding.background_ready(
            self.avatar_donor_warm
                .as_ref()
                .and_then(|warm| warm.pending_gpu()),
        ) {
            return Ok(!recovery);
        }
        if let Some(credit) = &gpu.city_people_credit {
            anyhow::ensure!(
                credit.acknowledged(),
                "actual initial M013 upload acknowledgement pending"
            );
            let original = &mut gpu.city_people_credit;
            gpu.renderer
                .adopt_source_civilian_immutable(funding.cache, &view.prepared, || {
                    original
                        .take()
                        .expect("actual adopted M013 loan")
                        .into_retained()
                })?;
        }
        if gpu
            .donor_credit
            .as_ref()
            .is_none_or(|credit| !credit.current(&gpu.renderer))
        {
            gpu.donor_credit = Some(native_avatar_donors::GpuCredit::new(
                &mut funding,
                &mut gpu.renderer,
            )?);
        }
        if view.original.is_none() {
            view.original = Some(crate::native_avatar_donor_data::Original::new(
                funding.cache,
                view.prepared.clone(),
            )?);
        }
        let original = view
            .original
            .as_ref()
            .expect("actual paid original template")
            .clone();
        if let Some(cycles) = &mut self.cycle_visuals {
            cycles.retain_original_template(original.clone())?;
        }
        if self.avatar_donor_warm.is_none() {
            if !start {
                return Ok(true);
            }
            self.avatar_donor_warm = Some(native_avatar_donors::Warm::new(
                &mut funding,
                original,
                view.donors.clone(),
            )?);
        }
        let assets = assets::Assets::new(&self.options.assets)?;
        let complete = self.runtime.block_on(
            self.avatar_donor_warm
                .as_mut()
                .expect("actual donor preparation")
                .advance(
                    &assets,
                    &mut funding,
                    &mut gpu.renderer,
                    gpu.donor_credit.as_mut().unwrap(),
                ),
        )?;
        if complete {
            let sources = self.avatar_donor_warm.take().unwrap().finish()?;
            if let Some(cycles) = &mut self.cycle_visuals {
                cycles.set_donor_models(sources.clone())?;
            }
            view.donors = Some(sources);
        }
        Ok(!recovery || complete)
    }
}
