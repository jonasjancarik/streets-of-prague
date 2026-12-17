//! HTTP transport shared by the player, asset readers and native map workers.
//! Standalone readers do not run the player's resolver subprocess entry point.
use reqwest::dns::{Addrs, Name, Resolve, Resolving};
use std::{
    io,
    net::SocketAddr,
    sync::{Arc, Mutex, OnceLock, Weak},
    time::Duration,
};
use tokio::sync::{OnceCell, Semaphore};

static DATA: OnceLock<Arc<Requests>> = OnceLock::new();

/// Installed once before any player tasks start. Keep a separate host budget
/// for radio and weather, whose live requests have their own refusal policy.
pub fn install_data_dns(host: impl Resolve + 'static) {
    assert!(DATA.set(Arc::new(Requests::new(Arc::new(host)))).is_ok());
}

pub fn http_client() -> reqwest::ClientBuilder {
    let builder = reqwest::Client::builder();
    match DATA.get() {
        Some(data) => builder.dns_resolver(data.clone()),
        None => builder,
    }
}

// Store no completed cache. A caller joining a current lookup receives its
// own iterator. Cancelling the leader drops the host query and allows a
// waiting caller to initialize the cell again, without a detached task.
type Answer = Result<Vec<SocketAddr>, io::ErrorKind>;
type Flight = OnceCell<Answer>;
struct Requests {
    host: Arc<dyn Resolve>,
    active: Mutex<Vec<(String, Weak<Flight>)>>,
    slots: Arc<Semaphore>,
}
impl Requests {
    fn new(host: Arc<dyn Resolve>) -> Self {
        Self {
            host,
            active: Mutex::new(Vec::new()),
            slots: Arc::new(Semaphore::new(2)),
        }
    }
    fn join(&self, name: &str) -> io::Result<Arc<Flight>> {
        if name.is_empty() || name.len() > 253 {
            return Err(io::ErrorKind::InvalidInput.into());
        }
        let mut active = self.active.lock().unwrap_or_else(|e| e.into_inner());
        active.retain(|(_, weak)| weak.strong_count() != 0);
        if let Some(cell) = active.iter().find_map(|(key, weak)| {
            key.eq_ignore_ascii_case(name)
                .then(|| weak.upgrade())
                .flatten()
        }) {
            return Ok(cell);
        }
        if active.len() >= 32 {
            return Err(io::ErrorKind::WouldBlock.into());
        }
        let cell = Arc::new(OnceCell::new());
        active.push((name.into(), Arc::downgrade(&cell)));
        Ok(cell)
    }
}
impl Resolve for Requests {
    fn resolve(&self, name: Name) -> Resolving {
        let flight = self.join(name.as_str());
        let host = self.host.clone();
        let slots = self.slots.clone();
        Box::pin(async move {
            let flight = flight?;
            let result = flight
                .get_or_init(|| async {
                    let _permit = slots
                        .acquire()
                        .await
                        .map_err(|_| io::ErrorKind::Interrupted)?;
                    let addrs = tokio::time::timeout(Duration::from_secs(10), host.resolve(name))
                        .await
                        .map_err(|_| io::ErrorKind::TimedOut)?
                        .map_err(|error| {
                            error
                                .downcast_ref::<io::Error>()
                                .map_or(io::ErrorKind::Other, io::Error::kind)
                        })?;
                    let list: Vec<_> = addrs.take(33).collect();
                    match list.len() {
                        0 => Err(io::ErrorKind::NotFound),
                        1..=32 => Ok(list),
                        _ => Err(io::ErrorKind::InvalidData),
                    }
                })
                .await;
            let list = result.as_ref().map_err(|kind| io::Error::from(*kind))?;
            Ok(Box::new(list.clone().into_iter()) as Addrs)
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};
    #[derive(Default)]
    struct Local(AtomicUsize);
    impl Resolve for Local {
        fn resolve(&self, _: Name) -> Resolving {
            self.0.fetch_add(1, Ordering::Relaxed);
            Box::pin(async {
                Ok(Box::new(std::iter::once(SocketAddr::from(([127, 0, 0, 1], 0)))) as Addrs)
            })
        }
    }
    #[tokio::test]
    async fn cancelling_leader_releases_slot_and_allows_waiter_to_retry() {
        struct SlowFirst(Local);
        impl Resolve for SlowFirst {
            fn resolve(&self, name: Name) -> Resolving {
                if self.0.0.fetch_add(1, Ordering::Relaxed) == 0 {
                    return Box::pin(std::future::pending());
                }
                self.0.resolve(name)
            }
        }
        let data = Requests::new(Arc::new(SlowFirst(Local::default())));
        let query = || data.resolve("example.invalid".parse().unwrap());
        let mut first = query();
        let mut second = query();
        tokio::select! {
            biased;
            _ = &mut first => panic!("leader completed"),
            _ = &mut second => panic!("waiter bypassed active lookup"),
            _ = std::future::ready(()) => {}
        }
        assert_eq!(data.slots.available_permits(), 1);
        drop(first);
        assert_eq!(data.slots.available_permits(), 2);
        assert_eq!(second.await.unwrap().count(), 1);
    }

    #[tokio::test]
    async fn concurrent_joins_share_results_but_do_not_cache() {
        let local = Arc::new(Local::default());
        let data = Requests::new(local.clone());
        let query = || data.resolve("example.invalid".parse().unwrap());
        let a = query();
        let b = query();
        assert_eq!(a.await.unwrap().count(), 1);
        assert_eq!(b.await.unwrap().count(), 1);
        assert_eq!(local.0.load(Ordering::Relaxed), 1);
        assert_eq!(query().await.unwrap().count(), 1);
        assert_eq!(local.0.load(Ordering::Relaxed), 2);
        let held: Vec<_> = (0..32)
            .map(|i| data.join(&format!("{i}.invalid")).unwrap())
            .collect();
        assert!(data.join("busy.invalid").is_err());
        drop(held);
        assert!(data.join("ready.invalid").is_ok());
    }
}
