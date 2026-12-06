//! Paired immutable wood geometry/loan; incoming Cache publication never leaves
//! a retained Renderer holding an asset funded only by the retired Cache.
use anyhow::{Context, Result, ensure};
use sop_world::{
    models::standing_trees::wood::PreparedWood,
    streaming::{Cache, TemporaryCpu},
};
use std::{mem::size_of, sync::Arc};
pub struct PaidWood {
    pub(super) data: Arc<PreparedWood>,
    pub(super) credit: TemporaryCpu,
}
pub type Wood = Arc<PaidWood>;
pub const COLD_BYTES: usize = sop_world::models::standing_trees::wood::COLD_BYTES
    + size_of::<PaidWood>()
    + 4 * size_of::<usize>();
pub const NATIVE_HEADERS: usize = 2 * size_of::<Option<Wood>>()
    + size_of::<Option<TemporaryCpu>>()
    + size_of::<Option<CacheHandoff>>();
pub(super) fn retained_bytes(data: &PreparedWood) -> usize {
    data.retained_bytes() + size_of::<PaidWood>() + 4 * size_of::<usize>()
}
impl PaidWood {
    pub fn bytes(&self) -> usize {
        self.credit.bytes()
    }
    pub(crate) fn owned<T>(&self, cache: &Cache<T>) -> bool {
        cache.owns_temporary_cpu(&self.credit) && self.credit.bytes() >= retained_bytes(&self.data)
    }
}
fn rebind<T>(cache: &Cache<T>, s: &Wood) -> Result<Wood> {
    ensure!(
        s.credit.bytes() >= retained_bytes(&s.data),
        "Source treeWood existing retained loan"
    );
    if s.owned(cache) {
        return Ok(s.clone());
    }
    let credit = cache
        .reserve_temporary_cpu(retained_bytes(&s.data))
        .context("Source treeWood incoming Cache retained prepayment")?;
    Ok(Arc::new(PaidWood {
        data: s.data.clone(),
        credit,
    }))
}
pub(crate) fn adopt<T>(
    cache: &Cache<T>,
    gpu: &mut crate::Gpu,
    source: &mut Option<Wood>,
) -> Result<()> {
    // Called only after generation/suspend rejection. A late old-Cache task
    // cannot seed the current App with an unfunded canonical asset.
    ensure!(
        gpu.standing_wood
            .as_ref()
            .is_none_or(|s| gpu.renderer.standing_tree_wood_owns(&s.data)),
        "Source treeWood accepted Renderer asset"
    );
    let next = gpu
        .standing_wood
        .as_ref()
        .map(|s| rebind(cache, s))
        .transpose()?;
    *source = next.clone();
    gpu.standing_wood = next;
    Ok(())
}
pub(crate) struct CacheHandoff(Option<Wood>);
impl CacheHandoff {
    pub(crate) fn prepare<T>(
        cache: &Cache<T>,
        source: Option<&Wood>,
        gpu: Option<&crate::Gpu>,
    ) -> Result<Self> {
        ensure!(
            gpu.and_then(|g| g.standing_wood.as_ref())
                .is_none_or(|g| source.is_some_and(|s| Arc::ptr_eq(g, s))),
            "Source treeWood current App/Gpu owner"
        );
        ensure!(
            gpu.is_none_or(|g| g
                .standing_wood
                .as_ref()
                .is_none_or(|s| g.renderer.standing_tree_wood_owns(&s.data))),
            "Source treeWood retained Renderer asset"
        );
        let next = source.map(|s| rebind(cache, s)).transpose()?;
        Ok(Self(next))
    }
    pub(crate) fn publish(self, app: &mut crate::App) {
        app.standing_wood = self.0;
        if let Some(gpu) = app.gpu.as_mut() {
            gpu.standing_wood = app.standing_wood.clone();
        }
    }
}
