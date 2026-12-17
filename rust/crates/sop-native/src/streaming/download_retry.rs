//! src/tiles.ts failed/update. A deadline owns no world, worker or CPU
//! loan. Only the exact failed ticket can return to normal admission.
use super::{CPU_WORLDS, Cache, Duration, Instant, Readiness, Ticket};

pub(super) fn transport(error: &anyhow::Error) -> bool {
    error.chain().any(|e| {
        if let Some(http) = e.downcast_ref::<reqwest::Error>() {
            return http.is_connect()
                || http.is_timeout()
                || http.is_body()
                || http.is_decode()
                || http.is_request()
                || http.is_status();
        }
        if let Some(json) = e.downcast_ref::<serde_json::Error>() {
            return json.is_eof();
        }
        use std::io::ErrorKind::*;
        e.downcast_ref::<std::io::Error>().is_some_and(|io| {
            matches!(
                io.kind(),
                UnexpectedEof
                    | NotFound
                    | TimedOut
                    | Interrupted
                    | WouldBlock
                    | ConnectionRefused
                    | ConnectionAborted
                    | ConnectionReset
                    | BrokenPipe
                    | NetworkDown
                    | HostUnreachable
                    | NetworkUnreachable
                    | NotConnected
            )
        })
    })
}

#[derive(Default)]
pub(super) struct Pending(Vec<(Ticket, Instant)>);
pub(super) const CPU_BYTES: usize =
    std::mem::size_of::<Pending>() + CPU_WORLDS * std::mem::size_of::<(Ticket, Instant)>();

fn failed<T>(cache: &Cache<T>, ticket: Ticket) -> bool {
    cache.resident(ticket.tile).is_some_and(|row| {
        row.ticket == ticket && row.readiness == Readiness::Failed && row.cpu_rejection.is_none()
    })
}

impl Pending {
    pub(super) fn record<T>(&mut self, cache: &Cache<T>, ticket: Ticket, now: Instant) {
        if !failed(cache, ticket) {
            return;
        }
        self.0
            .retain(|(old, _)| old.tile != ticket.tile && failed(cache, *old));
        if self.0.is_empty() && self.0.capacity() == 0 {
            self.0.reserve_exact(CPU_WORLDS);
        }
        if self.0.len() < CPU_WORLDS {
            self.0.push((ticket, now + Duration::from_secs(2)));
        }
    }

    pub(super) fn poll<T>(&mut self, cache: &mut Cache<T>, now: Instant) {
        self.0.retain(|&(ticket, deadline)| {
            if !failed(cache, ticket) {
                return false;
            }
            if now < deadline {
                return true;
            }
            cache.retry(ticket.tile);
            false
        });
    }
}
impl super::Streaming {
    pub(crate) fn track_tile_result(
        &mut self,
        ticket: Ticket,
        retry: bool,
        statistics: &mut crate::native_statistics::Statistics,
    ) {
        if failed(&self.cache, ticket) {
            statistics.tile_failure();
            if retry {
                self.downloads.record(&self.cache, ticket, Instant::now());
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn deadlines_keep_exact_generation_and_wait_for_two_seconds() {
        use sop_world::streaming::{Budget, Demand, TileId};
        let mut cache = Cache::<()>::new(Budget {
            tiles: 1,
            jobs: 1,
            cpu_bytes: 32,
            gpu_bytes: 32,
        })
        .unwrap();
        let tile = TileId(0, 0);
        let demand = || {
            [Demand {
                tile,
                priority: 0,
                required: true,
                cpu_required: false,
                gpu_requested: true,
            }]
        };
        cache.reconcile(demand()).unwrap();
        let ticket = cache.requests()[0];
        let now = Instant::now();
        let mut pending = Pending::default();
        assert!(cache.finish(ticket, Err(anyhow::anyhow!("transport"))));
        pending.record(&cache, ticket, now);
        pending.poll(&mut cache, now + Duration::from_millis(1999));
        assert!(cache.requests().is_empty());
        pending.poll(&mut cache, now + Duration::from_secs(2));
        assert_eq!(cache.requests(), [ticket]);
        assert!(cache.finish(ticket, Err(anyhow::anyhow!("transport"))));
        pending.record(&cache, ticket, now);
        cache.reconcile([]).unwrap();
        cache.reconcile(demand()).unwrap();
        let fresh = cache.requests()[0];
        assert_ne!(fresh, ticket);
        assert!(cache.finish(fresh, Err(anyhow::anyhow!("invalid geometry"))));
        pending.poll(&mut cache, now + Duration::from_secs(3));
        assert!(failed(&cache, fresh));
        assert!(pending.0.is_empty());
    }
    #[test]
    fn only_transport_failures_are_eligible() {
        assert!(transport(
            &anyhow::Error::from(std::io::Error::from(std::io::ErrorKind::ConnectionReset))
                .context("tile")
        ));
        assert!(!transport(&anyhow::anyhow!(
            "CPU residency budget exhausted"
        )));
        assert!(!transport(&anyhow::anyhow!("invalid tile geometry")));
    }
}
