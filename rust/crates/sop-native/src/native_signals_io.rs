//! One cold read for the actual streamed map and graph owner, independent of GPU.
use crate::{Event, assets::Assets, native_traffic};
use sop_core::network::GraphBudget;
use sop_world::{MapIndex, signals::Source};
use std::sync::Arc;
use winit::event_loop::EventLoopProxy;

pub struct Completed {
    index: Arc<MapIndex>,
    result: Result<Arc<Source>, String>,
}
#[derive(Default)]
pub struct State {
    requested: Option<Arc<MapIndex>>,
    job: Option<tokio::task::JoinHandle<()>>,
    source: Option<Arc<Source>>,
    error: Option<String>,
}
impl State {
    pub fn request(
        &mut self,
        location: String,
        index: Arc<MapIndex>,
        budget: GraphBudget,
        runtime: &tokio::runtime::Runtime,
        proxy: EventLoopProxy<Event>,
    ) {
        // A failed/unavailable table is retained, never silently replaced or retried.
        if self.requested.is_some() {
            return;
        }
        self.requested = Some(index.clone());
        let handle = runtime.handle().clone();
        self.job = Some(runtime.spawn_blocking(move || {
            let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                handle.block_on(async {
                    let source = Assets::new(&location)?;
                    let bytes = source.read_bounded("signals.json", 4 * 1024 * 1024).await?;
                    native_traffic::signals::prepare(index.clone(), &budget, &bytes)
                })
            }))
            .map_err(|_| "signal source worker panicked".to_owned())
            .and_then(|result: anyhow::Result<_>| result.map_err(|error| format!("{error:#}")));
            let _ = proxy.send_event(Event::SignalsReady(Completed { index, result }));
        }));
    }
    pub fn complete(&mut self, completed: Completed, current: Option<&Arc<MapIndex>>) {
        let expected = self
            .requested
            .as_ref()
            .is_some_and(|index| Arc::ptr_eq(index, &completed.index));
        if !expected {
            return;
        }
        drop(self.job.take());
        if !current.is_some_and(|index| Arc::ptr_eq(index, &completed.index)) {
            self.error = Some("signal source belongs to a retired map".into());
            return;
        }
        match completed.result {
            Ok(source) => self.source = Some(source),
            Err(error) => {
                tracing::warn!(%error, "requested traffic signals unavailable; traffic held");
                self.error = Some(error);
            }
        }
    }
    pub fn source(&self) -> Option<&Arc<Source>> {
        self.source.as_ref()
    }
    pub fn status(&self) -> serde_json::Value {
        serde_json::json!({"requested":self.requested.is_some(),"pending":self.job.is_some(),
            "ready":self.source.is_some(),"error":self.error,
            "source_hash":self.source.as_ref().map(|source|source.source_hash()),
            "cpu_bytes":self.source.as_ref().map(|source|source.retained_bytes()),
            "preparation_bytes":self.source.as_ref().map(|source|source.preparation_bytes()),
            "counts":self.source.as_ref().map(|source|source.catalogue().counts()),
            "heads_rendered":false})
    }
}
