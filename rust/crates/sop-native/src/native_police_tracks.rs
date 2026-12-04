//! Read-only Source Trams.trackNear data. Never creates a scheduled actor.
use crate::*;
use sop_core::network::{NetworkError, Point};
use sop_world::{MapIndex, streaming::TemporaryCpu, tram_service::PreparedService};
use std::{
    mem::size_of,
    sync::{Arc, Weak},
};
pub(super) const STAGING: usize = sop_world::police_tracks::PREPARATION_BYTES;
use sop_world::police_tracks::PreparedTracks;
pub(crate) enum Source {
    Shared(Arc<PreparedService>),
    Owned(PreparedTracks, TemporaryCpu),
}
pub struct Completed {
    pub(super) serial: u64,
    map: Weak<MapIndex>,
    result: Result<PreparedTracks, String>,
    permit: TemporaryCpu,
}
impl Source {
    pub(super) fn shared(prepared: Arc<PreparedService>, map: &Arc<MapIndex>) -> Result<Self> {
        anyhow::ensure!(prepared.owns_map(map), "police actual tram-line map owner");
        Ok(Self::Shared(prepared))
    }
    pub(crate) fn owns(&self, map: &Arc<MapIndex>) -> bool {
        match self {
            Self::Shared(p) => p.owns_map(map),
            Self::Owned(bank, _) => bank.owns_map(map),
        }
    }
    pub(crate) fn near(&self, point: Point, radius: f64) -> Result<bool, NetworkError> {
        if !point.into_iter().chain([radius]).all(f64::is_finite) || radius < 0. || radius > 16. {
            return Err(NetworkError::Invalid("police Source track query"));
        }
        // Source's20m hash only accelerates this SAME complete segment predicate.
        // A block makes <=18 cold queries, <=20M segment tests under the file bound.
        Ok(match self {
            Self::Shared(p) => p.lines.iter().any(|l| {
                l.points
                    .windows(2)
                    .any(|s| sop_world::police_tracks::near_segment(point, radius, s[0], s[1]))
            }),
            Self::Owned(bank, _) => bank
                .near(point, radius)
                .map_err(|_| NetworkError::Invalid("Source track query"))?,
        })
    }
    pub(super) fn source_hash(&self) -> [u8; 32] {
        match self {
            Self::Shared(p) => p.source_sha256,
            Self::Owned(p, _) => p.source_hash(),
        }
    }
    pub(super) fn status(&self) -> serde_json::Value {
        match self {
            Self::Shared(p) => {
                serde_json::json!({"shared_scheduled_source":true,"hash":p.source_sha256,"segments":p.lines.iter().map(|l|l.points.len().saturating_sub(1)).sum::<usize>()})
            }
            Self::Owned(p, permit) => {
                serde_json::json!({"shared_scheduled_source":false,"hash":p.source_hash(),"segments":p.segments(),"cpu_credit":permit.bytes()})
            }
        }
    }
}
impl Completed {
    pub(super) fn finish(self, stream: &Streaming) -> Result<Option<Source>> {
        if !stream.cache.owns_temporary_cpu(&self.permit)
            || self
                .map
                .upgrade()
                .is_none_or(|m| !Arc::ptr_eq(&m, stream.index()))
        {
            return Ok(None);
        }
        let bank = self.result.map_err(anyhow::Error::msg)?;
        let mut permit = self.permit;
        permit.shrink_to(size_of::<Source>() + bank.retained_bytes())?;
        Ok(Some(Source::Owned(bank, permit)))
    }
}
pub(super) fn launch(app: &App, permit: TemporaryCpu, serial: u64) {
    let map = app.streaming.as_ref().unwrap().index().clone();
    let weak = Arc::downgrade(&map);
    let data = app.options.data.clone();
    let handle = app.runtime.handle().clone();
    let proxy = app.proxy.clone();
    app.runtime.spawn_blocking(move || {
        let result: Result<PreparedTracks> = handle.block_on(async {
            let data = assets::Assets::new(&data)?;
            let bytes = data
                .read_bounded("lines.json", sop_world::police_tracks::READ_BYTES)
                .await?;
            anyhow::ensure!(
                bytes.capacity() <= sop_world::police_tracks::READ_BYTES * 2 + 1024,
                "Source track input allocation"
            );
            PreparedTracks::prepare(&map, &bytes)
        });
        let _ = proxy.send_event(Event::PoliceTracksReady(Box::new(Completed {
            serial,
            map: weak,
            result: result.map_err(|e| format!("{e:#}")),
            permit,
        })));
    });
}
