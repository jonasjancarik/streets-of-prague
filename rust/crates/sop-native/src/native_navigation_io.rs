//! One metadata-only worker. The Navigation work token owns its shared-budget
//! reservation through read, preparation, event delivery and main-thread admission.
use crate::{Event, navigation::Navigation, profiling::TrackedAssets};
use anyhow::Result;
use std::sync::{Arc, atomic::Ordering};
use std::time::Instant;
use tokio::runtime::Runtime;
use winit::event_loop::EventLoopProxy;

fn bounded_error(error: impl std::fmt::Display) -> String {
    let mut text = error.to_string();
    if text.len() > 4096 {
        let mut end = 4096;
        while !text.is_char_boundary(end) {
            end -= 1;
        }
        text.truncate(end);
    }
    text
}

pub fn start(
    navigation: &mut Navigation,
    source: Arc<TrackedAssets>,
    runtime: &Runtime,
    proxy: &EventLoopProxy<Event>,
) -> Result<bool> {
    let Some(work) = navigation.next_metadata_work()? else {
        return Ok(false);
    };
    let key = work.key();
    let cancel = work.cancel_flag();
    let proxy = proxy.clone();
    runtime.spawn(async move {
        let read_started = Instant::now();
        // Keep one reservation and cancellation identity through retries.
        // Each attempt drops its country scope before the backoff.
        let raw = crate::native_urgent::read(|| async {
            if cancel.load(Ordering::Acquire) {
                return Ok(Vec::new());
            }
            if source.inner.dynamic_country().is_some() {
                let scope = source.inner.scoped_country(work.country_index(), work.tile(),
                    cancel.clone(), crate::assets::dynamic_country::Credit::Metadata(work.country_generation_credit()))?;
                scope.read_bounded(work.path(), work.read_limit()).await
            } else {
                source.inner.read_bounded(work.path(), work.read_limit()).await
            }
        }).await.map_err(bounded_error);
        let bytes = raw.as_ref().ok().map(Vec::len);
        source
            .trace
            .span("navigation_metadata_read", read_started, bytes);
        let result = tokio::task::spawn_blocking(move || {
            let started = Instant::now();
            let finished = match raw {
                Ok(bytes) => work.prepare(bytes),
                Err(error) => work.fetch_failed(error),
            };
            source
                .trace
                .span("navigation_metadata_prepare", started, bytes);
            finished
        })
        .await;
        let event = match result {
            Ok(finished) => Event::NavigationMetadata(Box::new(finished)),
            Err(error) => Event::NavigationMetadataFailed(key, bounded_error(error)),
        };
        // A stopped event loop drops Finished and its reservation. No graph
        // mutation or next worker can occur on this background task.
        let _ = proxy.send_event(event);
    });
    Ok(true)
}
