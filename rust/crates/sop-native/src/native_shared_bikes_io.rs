//! Optional cold feed with a smaller real reader cap and the SAME graph budget.
use crate::{
    assets::Assets,
    native_shared_bikes_data::{self, Catalogue},
};
use sop_core::network::{GraphBudget, NetworkError};
use sop_world::MapIndex;
use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
};
#[derive(Debug)]
pub enum Error {
    Cancelled,
    Read,
    Capacity,
    Prepare(native_shared_bikes_data::Error),
    Budget(NetworkError),
    Worker,
}
impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Prepare(e) => write!(f, "shared-bike feed: {e}"),
            Self::Budget(e) => write!(f, "shared-bike feed budget: {e}"),
            other => write!(f, "shared-bike feed: {other:?}"),
        }
    }
}
impl std::error::Error for Error {}
pub async fn load(
    source: &Assets,
    index: Arc<MapIndex>,
    budget: GraphBudget,
    cancel: Arc<AtomicBool>,
) -> Result<Option<Arc<Catalogue>>, Error> {
    if cancel.load(Ordering::Acquire) {
        return Err(Error::Cancelled);
    }
    // Covers bounded reader old/new capacity and input. Decode's independent
    // reservation overlaps this permit, then only the catalogue charge survives.
    let io = budget
        .reserve_memory(4 * 1024 * 1024)
        .map_err(Error::Budget)?;
    let raw = match source
        .read_bounded("bikes.json", native_shared_bikes_data::MAX_BYTES)
        .await
    {
        Ok(raw) => raw,
        Err(error)
            if error.chain().any(|e| {
                e.downcast_ref::<std::io::Error>()
                    .is_some_and(|e| e.kind() == std::io::ErrorKind::NotFound)
                    || e.downcast_ref::<reqwest::Error>()
                        .is_some_and(|e| e.status() == Some(reqwest::StatusCode::NOT_FOUND))
            }) =>
        {
            return Ok(None);
        }
        Err(_) => return Err(Error::Read),
    };
    if cancel.load(Ordering::Acquire) {
        return Err(Error::Cancelled);
    }
    if raw.capacity() > 2 * native_shared_bikes_data::MAX_BYTES + 1024 {
        return Err(Error::Capacity);
    }
    tokio::task::spawn_blocking(move || {
        let _io = io;
        Catalogue::prepare(&index, &raw, &budget, &mut || {
            cancel.load(Ordering::Acquire)
        })
        .map(Some)
        .map_err(Error::Prepare)
    })
    .await
    .map_err(|_| Error::Worker)?
}
