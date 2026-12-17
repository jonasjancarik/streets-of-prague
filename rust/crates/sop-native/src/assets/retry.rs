//! Native bounded transport recovery for raw assets and range requests.
use std::time::Duration;

pub(crate) fn transport(error: &anyhow::Error) -> bool {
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

// Some auxiliary inputs (including passages, shells and relief) retain a
// feature-local diagnostic instead of failing the tile. Retry at the read
// boundary while the transport error is still typed. Share the two delays
// across the entire job, including concurrent neighbour reads.
#[derive(Default)]
pub(crate) struct Attempts(std::sync::atomic::AtomicU8);

impl Attempts {
    pub(crate) fn input<'a, T: sop_world::AssetSource>(&'a self, source: &'a T) -> Input<'a, T> {
        Input(self, source)
    }

    fn delay(&self, error: &anyhow::Error) -> Option<Duration> {
        use std::sync::atomic::Ordering::Relaxed;
        if !transport(error) || super::missing(error, true) {
            return None;
        }
        let prior = self.0.try_update(Relaxed, Relaxed, |n| (n < 2).then_some(n + 1)).ok()?;
        Some(Duration::from_millis(300 << prior))
    }

    pub(crate) async fn read<T, F: Future<Output = anyhow::Result<T>>>(
        &self, mut request: impl FnMut() -> F,
    ) -> anyhow::Result<T> {
        loop {
            let error = match request().await {
                Ok(value) => return Ok(value),
                Err(error) => error,
            };
            let Some(delay) = self.delay(&error) else { return Err(error) };
            drop(error);
            tokio::time::sleep(delay).await;
        }
    }
}

pub(crate) struct Input<'a, T>(&'a Attempts, &'a T);

impl<T: sop_world::AssetSource> sop_world::AssetSource for Input<'_, T> {
    fn countryside(&self) -> Option<std::sync::Arc<sop_world::countryside::Extent>> {
        self.1.countryside()
    }
    async fn read(&self, path: &str) -> anyhow::Result<Vec<u8>> {
        self.0.read(|| self.1.read(path)).await
    }
    async fn read_optional(&self, path: &str) -> anyhow::Result<Option<Vec<u8>>> {
        self.0.read(|| self.1.read_optional(path)).await
    }
}

#[test]
fn auxiliary_failures_share_one_ticket_budget() {
    use std::io::ErrorKind;
    let attempts = Attempts::default();
    let next = |kind| attempts.delay(&std::io::Error::from(kind).into());
    assert_eq!(next(ErrorKind::NotFound), None);
    assert_eq!(next(ErrorKind::TimedOut), Some(Duration::from_millis(300)));
    assert_eq!(next(ErrorKind::InvalidData), None);
    assert_eq!(next(ErrorKind::ConnectionReset), Some(Duration::from_millis(600)));
    assert_eq!(next(ErrorKind::UnexpectedEof), None);
}
