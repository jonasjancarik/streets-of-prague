//! Optional REAL Scene consumer of the common Source-world transaction. The
//! regular path has no cooked object, Scene token or fabricated physics owner.
use super::*;
#[cfg(feature = "rapier-physics")]
pub(super) use crate::native_physics::{Cooked, UnchangedCook};
#[cfg(not(feature = "rapier-physics"))]
pub(super) enum Cooked {}
#[cfg(not(feature = "rapier-physics"))]
pub(super) enum UnchangedCook {}
pub(super) fn epoch(p: &Physics, regular: u64) -> u64 {
    #[cfg(feature = "rapier-physics")]
    if p.requested() {
        return p.epoch();
    }
    let _ = p;
    regular
}
pub(super) fn expect(p: &mut Physics, epoch: u64, next: Ticket, capture: bool) -> Result<()> {
    #[cfg(feature = "rapier-physics")]
    if capture {
        return p.expect_upgrade(epoch, next);
    }
    ensure!(
        !capture,
        "captured Source replacement requires actual Rapier Scene"
    );
    let _ = (p, epoch, next);
    Ok(())
}
pub(super) fn cancel(p: &mut Physics, epoch: u64, next: Ticket, capture: bool) -> Result<()> {
    #[cfg(feature = "rapier-physics")]
    if capture {
        return p.cancel_upgrade(epoch, next);
    }
    ensure!(
        !capture,
        "captured replacement cancellation requires actual Scene"
    );
    let _ = (p, epoch, next);
    Ok(())
}
pub(super) fn cook(
    tile: &PreparedTile,
    capture: bool,
    cancel: &AtomicBool,
    worker_bytes: usize,
    pin_bytes: usize,
) -> Result<Option<Cooked>> {
    if !capture {
        return Ok(None);
    }
    #[cfg(feature = "rapier-physics")]
    {
        let source = tile
            .physics
            .as_ref()
            .map_err(|e| anyhow::anyhow!("{e}"))?
            .as_ref()
            .context("actual Source IR required")?;
        // Use the same sealed profile and conversion credit as direct R1
        // cooks. The replacement worker already owns both allocations.
        let limits = crate::native_physics::CookLimits::for_source(source);
        let conversion = Cooked::conversion_bytes(source)
            .map_err(|e| anyhow::anyhow!("R1 upgrade conversion: {e:?}"))?;
        let peak = sop_world::streaming::checked_bytes([
            tile.cpu_budget_bytes,
            pin_bytes,
            conversion,
            limits.reservation_bytes,
        ])?;
        ensure!(
            peak <= worker_bytes,
            "R1 upgrade cook phase exceeds admitted worker"
        );
        Cooked::prepare_with_conversion(
            source,
            limits,
            conversion,
            || cancel.load(Ordering::Acquire),
        )
        .map(Some)
        .map_err(|e| anyhow::anyhow!("Source replacement cook: {e:?}"))
    }
    #[cfg(not(feature = "rapier-physics"))]
    {
        let _ = (tile, cancel, worker_bytes, pin_bytes);
        anyhow::bail!("actual Source capture requires compiled Rapier")
    }
}
pub(super) fn shape_supplement(p:&Physics,next:Ticket,cooked:Option<&Cooked>,
    backing:&sop_world::streaming::ReplacementBacking<'_,PreparedTile>,continuation:Option<(u64,u64)>)->Result<usize>{
    #[cfg(feature="rapier-physics")]
    if let Some(cooked)=cooked{return p.staged_shape_supplement(next,cooked,backing,continuation);}
    let _=(p,next,cooked,backing,continuation);Ok(0)
}
pub(super) fn staging_spare(cooked:Option<&Cooked>,backing:&sop_world::streaming::ReplacementBacking<'_,PreparedTile>)->Result<usize>{
    #[cfg(feature="rapier-physics")]
    if let Some(cooked)=cooked{
        // Same complete converted-input + cold construction floor checked by
        // Scene installation. Candidate and OLD retained pages are already
        // excluded by this authentic backing, before any private transfer.
        let floor=cooked.staging_floor().context("R1 staged construction invoice overflow")?;
        return backing.remaining_bytes().checked_sub(floor).context("R1 staged construction invoice exceeds backing");
    }
    let _=(cooked,backing);Ok(0)
}
pub(super) fn check(
    p: &Physics,
    epoch: u64,
    next: Ticket,
    cooked: Option<&Cooked>,
    backing: &sop_world::streaming::ReplacementBacking<'_, PreparedTile>,
    continuation:Option<(u64,u64)>,
    shape_credit:Option<&TemporaryCpu>,
) -> Result<()> {
    #[cfg(feature = "rapier-physics")]
    if let Some(cooked) = cooked {
        return p.check_staged_upgrade(epoch, next, cooked, backing,continuation,shape_credit);
    }
    #[cfg(not(feature = "rapier-physics"))]
    if let Some(never) = cooked {
        match *never {}
    }
    let _ = (p, epoch, next, backing,continuation,shape_credit);
    Ok(())
}
#[cfg(feature = "rapier-physics")]
pub(super) struct Install<'a>(crate::native_physics::PreparedInstall<'a>);
#[cfg(not(feature = "rapier-physics"))]
pub(super) struct Install<'a> {
    never: std::convert::Infallible,
    _borrow: std::marker::PhantomData<&'a ()>,
}
impl Install<'_> {
    pub(super) fn publish(self, cache: &Cache<PreparedTile>, tile: &PreparedTile) {
        #[cfg(feature = "rapier-physics")]
        match &tile.physics {
            Ok(Some(source)) => self.0.publish_preserving(cache, source, None),
            _ => self.0.publish(),
        }
        #[cfg(not(feature = "rapier-physics"))]
        { let _ = (cache, tile); match self.never {} }
    }
}
pub(super) fn install<'a>(
    p: &'a mut Physics,
    epoch: u64,
    next: Ticket,
    cooked: Option<Cooked>,
    backing: sop_world::streaming::ReplacementBacking<'a, PreparedTile>,
    continuation:Option<(u64,u64)>,
    shape_credit:Option<TemporaryCpu>,
) -> Result<Option<Install<'a>>> {
    #[cfg(feature = "rapier-physics")]
    if let Some(cooked) = cooked {
        return p
            .prepare_staged_upgrade(epoch, next, cooked, backing,continuation,shape_credit)
            .map(|p| Some(Install(p)));
    }
    #[cfg(not(feature = "rapier-physics"))]
    if let Some(never) = cooked {
        match never {}
    }
    let _ = (p, epoch, next, backing,continuation,shape_credit);
    Ok(None)
}

#[allow(clippy::too_many_arguments,reason="Actual current/candidate Cache backing and optional same-step continuation remain separate proofs")]
pub(super) fn preparation_after_upgrade(
    p: &Physics,
    cache: &Cache<PreparedTile>,
    next: Ticket,
    cooked: Option<&Cooked>,
    budget: sop_world::tile_job::physics_budget::WorkerBudget,
    backing: &sop_world::streaming::ReplacementBacking<'_, PreparedTile>,
    continuation:Option<(u64,u64)>,
    shape_credit:Option<&TemporaryCpu>,
) -> Result<usize> {
    #[cfg(feature = "rapier-physics")]
    if let Some(cooked) = cooked {
        return p.preparation_after_staged_upgrade(cache, next, cooked, budget, backing,continuation,shape_credit);
    }
    #[cfg(not(feature = "rapier-physics"))]
    if let Some(never) = cooked {
        match *never {}
    }
    let _ = (p, cache, next, budget, backing,continuation,shape_credit);
    Ok(0)
}
