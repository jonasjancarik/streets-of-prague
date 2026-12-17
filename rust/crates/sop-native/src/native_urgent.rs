//! src/tiles.ts loadAround recovery. The initial physical home must
//! actually exist, so after three attempts its real error reaches startup.
//! Re-read only the failed input, never a partially published simulation.
use anyhow::Result;
use sop_world::AssetSource;
use std::{sync::Arc, time::Duration};

pub(crate) async fn read<T, F: Future<Output = Result<T>>>(
    mut request: impl FnMut() -> F,
) -> Result<T> {
    for delay in [300, 600] {
        match request().await {
            Err(error) if crate::streaming::transport(&error) => {
                drop(error);
                tokio::time::sleep(Duration::from_millis(delay)).await;
            }
            result => return result,
        }
    }
    request().await
}

pub(crate) struct Urgent<'a, T>(pub &'a T);
impl<T: AssetSource> AssetSource for Urgent<'_, T> {
    fn countryside(&self) -> Option<Arc<sop_world::countryside::Extent>> {
        self.0.countryside()
    }
    async fn read(&self, path: &str) -> Result<Vec<u8>> {
        read(|| self.0.read(path)).await
    }
    async fn read_optional(&self, path: &str) -> Result<Option<Vec<u8>>> {
        read(|| self.0.read_optional(path)).await
    }
}
