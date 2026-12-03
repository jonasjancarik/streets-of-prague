//! Actual authored GLBs are fetched only while the existing Source-worker
//! permit is alive. Bound encoded IO before allocation, including HTTP bodies.
use crate::profiling::TrackedAssets;
use anyhow::Result;
use sop_world::AssetSource;
pub(super) struct Capped<'a>(pub &'a TrackedAssets);
impl AssetSource for Capped<'_> {
    async fn read(&self, path: &str) -> Result<Vec<u8>> {
        let began = std::time::Instant::now();
        let result = self.0.inner.read_bounded(path, 16 * 1024 * 1024).await;
        self.0.trace.span(
            format!("landmark:{path}"),
            began,
            result.as_ref().ok().map(Vec::len),
        );
        result
    }
}
