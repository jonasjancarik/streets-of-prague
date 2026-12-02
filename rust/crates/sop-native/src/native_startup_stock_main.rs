//! Cold startup-stock and existing metadata-union adapters. No tick or live mover.
use crate::*;
impl App {
    pub(super) fn startup_stock_ready(&mut self) -> Result<bool> {
        let Some(resume) = self
            .pending_restore
            .as_ref()
            .filter(|r| r.is_cycle() || r.is_owned_four_wheel())
        else {
            return Ok(true);
        };
        let target = resume.target;
        let epoch = u64::from(
            self.scene_epoch
                .checked_add(1)
                .context("startup scene lifetime exhausted")?,
        );
        let stream = self
            .streaming
            .as_ref()
            .context("geographic startup stock requires streaming")?;
        let mvp = self.mvp.as_ref().context("startup stock World absent")?;
        if self
            .startup_stock
            .as_ref()
            .is_none_or(|s| !s.matches(stream.index(), &stream.navigation, epoch, target))
        {
            self.startup_stock = Some(native_startup_stock::State::new(
                stream.index(),
                &stream.navigation,
                &stream.coverage,
                epoch,
                target,
            )?);
        }
        self.startup_stock.as_mut().unwrap().ready(
            stream.index(),
            &stream.navigation,
            epoch,
            target,
            &GroundView::new(&mvp.world, Some(stream)),
        )
    }
}
