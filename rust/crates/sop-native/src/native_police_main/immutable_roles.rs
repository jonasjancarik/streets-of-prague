//! Admission policy only. The caller obtains both proofs from the existing
//! exact-source/capacity/device/Scene renderer getter, before this exclusive
//! preparation borrow. No new cache, owner or resource quote lives here.
use anyhow::Result;
use sop_world::models::avatar::PreparedAvatar;

pub(super) async fn prepare<'a>(
    roles: [&'a PreparedAvatar; 2],
    current: [bool; 2],
    mut prepare: impl AsyncFnMut(&'a PreparedAvatar) -> Result<bool>,
) -> Result<bool> {
    for (role, current) in roles.into_iter().zip(current) {
        if !current && !prepare(role).await? {
            return Ok(false);
        }
    }
    Ok(true)
}
