//! Bounded anonymous HTTP1 byte feed. Owned-loopback tests preserve their narrow
//! profile; live source stations use cancellable Windows DNS and normal TLS.
use super::media::{
    Push,
    ports::{EncodedProducer, InputEnd},
};
use reqwest::{
    Client, Response, Url,
    header::{HeaderMap, HeaderName},
};
use std::{
    future::Future,
    net::{Ipv4Addr, SocketAddr},
    sync::{
        Arc,
        atomic::{AtomicU8, Ordering},
    },
    time::Duration,
};
const URL_CAP: usize = 2048;
const HEADER_CAP: usize = 16384;
const CHUNK_CAP: usize = 1024 * 1024;
const SLICE: usize = 16384;
const JOBS: u8 = 4;
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Reason {
    Url,
    Scope,
    Credentials,
    Headers,
    Cors,
    Redirect,
    Mime,
    Encoding,
    Icy,
    Range,
    BodyChunk,
    Runtime,
    Client,
    Jobs,
    Counter,
    Platform,
    Dns,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Phase {
    Header,
    Body,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Outcome {
    Eof,
    Cancelled,
    Network(Phase),
    HttpStatus(u16),
    Unsupported(Reason),
    Limit(Reason),
    Stall(Phase),
}
#[derive(Clone, Copy, Debug)]
pub struct Receipt {
    pub outcome: Outcome,
    pub bytes: u64,
    pub max_chunk: usize,
    pub redirects: u8,
}
#[derive(Clone, Copy)]
pub struct Timing {
    pub connect: Duration,
    pub header: Duration,
    pub chain: Duration,
    pub body: Duration,
    pub cancel_poll: Duration,
}
impl Default for Timing {
    fn default() -> Self {
        Self {
            connect: Duration::from_secs(3),
            header: Duration::from_secs(15),
            chain: Duration::from_secs(60),
            body: Duration::from_secs(15),
            cancel_poll: Duration::from_millis(10),
        }
    }
}
struct Shared {
    endpoints: [Option<SocketAddr>; 4],
    active: AtomicU8,
    live: bool,
    #[cfg(windows)]
    dns: Option<Arc<super::windows_dns::Resolver>>,
}
pub struct Pool(Arc<Shared>);
struct Permit(Arc<Shared>);
impl Drop for Permit {
    fn drop(&mut self) {
        self.0.active.fetch_sub(1, Ordering::Release);
    }
}
pub struct Job {
    producer: EncodedProducer,
    request: Url,
    origin: String,
    permit: Permit,
    timing: Timing,
    body_live: bool,
}
impl Pool {
    pub fn owned_loopback(endpoints: &[SocketAddr]) -> Result<Self, Outcome> {
        if endpoints.is_empty()
            || endpoints.len() > 4
            || endpoints
                .iter()
                .any(|a| a.ip() != Ipv4Addr::LOCALHOST || a.port() == 0)
        {
            return Err(Outcome::Unsupported(Reason::Scope));
        }
        let mut slots = [None; 4];
        for (i, a) in endpoints.iter().enumerate() {
            slots[i] = Some(*a);
        }
        Ok(Self(Arc::new(Shared {
            endpoints: slots,
            active: AtomicU8::new(0),
            live: false,
            #[cfg(windows)]
            dns: None,
        })))
    }
    /// Only actual source station URLs initiate live requests. Redirects remain
    /// HTTPS and anonymous, with source CORS checks and a five-hop cap.
    #[cfg(windows)]
    pub fn stations() -> Result<Self, Outcome> {
        Ok(Self(Arc::new(Shared {
            endpoints: [None; 4],
            active: AtomicU8::new(0),
            live: true,
            dns: Some(Arc::new(super::windows_dns::Resolver::new())),
        })))
    }
    #[cfg(not(windows))]
    pub fn stations() -> Result<Self, Outcome> {
        Err(Outcome::Unsupported(Reason::Platform))
    }
    #[cfg(windows)]
    pub fn dns_stats(&self) -> Option<super::windows_dns::Stats> {
        self.0.dns.as_ref().map(|r| r.stats())
    }
    pub fn prepare(
        &self,
        url: &str,
        origin: &str,
        producer: EncodedProducer,
    ) -> Result<Job, Outcome> {
        let request = parse(url)?;
        if self.0.live
            && !super::source::STATIONS
                .iter()
                .any(|s| s.url == request.as_str())
        {
            return Err(Outcome::Unsupported(Reason::Scope));
        }
        self.0.admit(&request)?;
        let origin_url = parse(origin)?;
        if origin_url.path() != "/" || origin_url.query().is_some() {
            return Err(Outcome::Unsupported(Reason::Url));
        }
        let origin = origin_url.origin().ascii_serialization();
        if request.origin() == origin_url.origin() {
            return Err(Outcome::Unsupported(Reason::Credentials));
        }
        self.0
            .active
            .try_update(Ordering::AcqRel, Ordering::Relaxed, |n| {
                (n < JOBS).then(|| n + 1)
            })
            .map_err(|_| Outcome::Limit(Reason::Jobs))?;
        Ok(Job {
            producer,
            request,
            origin,
            permit: Permit(self.0.clone()),
            timing: Timing::default(),
            body_live: self.0.live,
        })
    }
    pub fn active(&self) -> u8 {
        self.0.active.load(Ordering::Acquire)
    }
}
impl Shared {
    fn admit(&self, url: &Url) -> Result<(), Outcome> {
        if self.live {
            return if url.scheme() == "https" && url.port_or_known_default() == Some(443) {
                Ok(())
            } else {
                Err(Outcome::Unsupported(Reason::Scope))
            };
        }
        if url.scheme() != "http" || url.host_str() != Some("127.0.0.1") {
            return Err(Outcome::Unsupported(Reason::Scope));
        }
        let addr = SocketAddr::from((
            Ipv4Addr::LOCALHOST,
            url.port_or_known_default()
                .ok_or(Outcome::Unsupported(Reason::Url))?,
        ));
        if !self.endpoints.contains(&Some(addr)) {
            return Err(Outcome::Unsupported(Reason::Scope));
        }
        Ok(())
    }
}
fn parse(value: &str) -> Result<Url, Outcome> {
    if value.len() > URL_CAP {
        return Err(Outcome::Limit(Reason::Url));
    }
    let url = Url::parse(value).map_err(|_| Outcome::Unsupported(Reason::Url))?;
    if url.as_str().len() > URL_CAP {
        return Err(Outcome::Limit(Reason::Url));
    }
    if !matches!(url.scheme(), "http" | "https")
        || !url.username().is_empty()
        || url.password().is_some()
        || url.fragment().is_some()
        || url.host().is_none()
    {
        return Err(Outcome::Unsupported(Reason::Url));
    }
    Ok(url)
}
impl Job {
    #[cfg(test)]
    pub(super) fn with_source_body(mut self) -> Self {
        self.body_live = true;
        self
    }
    /// Call on the reserved dedicated HTTP worker, never inside another runtime.
    pub fn run(self) -> Receipt {
        self.run_with(|_| {})
    }
    pub(super) fn test_timing(mut self, timeout: Duration) -> Self {
        assert!(timeout > Duration::ZERO && timeout <= Duration::from_secs(15));
        self.timing.header = timeout;
        self.timing.body = timeout;
        self
    }
    pub(super) fn run_with(mut self, hook: impl FnOnce(&tokio::runtime::Runtime)) -> Receipt {
        let mut receipt = Receipt {
            outcome: Outcome::Cancelled,
            bytes: 0,
            max_chunk: 0,
            redirects: 0,
        };
        // self/producer predates runtime. Both normal return and unwind drop all
        // async connection tasks before the producer retirement bit/permit.
        let runtime = match tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
        {
            Ok(r) => r,
            Err(_) => {
                receipt.outcome = Outcome::Limit(Reason::Runtime);
                return receipt;
            }
        };
        hook(&runtime);
        let builder = Client::builder()
            .http1_only()
            .redirect(reqwest::redirect::Policy::none())
            .retry(reqwest::retry::never())
            .referer(false)
            .no_proxy()
            .pool_max_idle_per_host(0)
            .connect_timeout(self.timing.connect);
        #[cfg(windows)]
        let builder = if let Some(dns) = &self.permit.0.dns {
            builder.dns_resolver(dns.clone())
        } else {
            builder
        };
        let client = match builder.build() {
            Ok(c) => c,
            Err(_) => {
                receipt.outcome = Outcome::Limit(Reason::Client);
                return receipt;
            }
        };
        receipt.outcome = runtime.block_on(self.feed(&client, &mut receipt));
        drop(client);
        drop(runtime); // no shutdown_timeout/background: those could leak tasks.
        let end = match receipt.outcome {
            Outcome::Eof => InputEnd::Eof,
            Outcome::Network(_) | Outcome::HttpStatus(_) => InputEnd::TransportFailure,
            _ => InputEnd::Cancelled,
        };
        let _ = self.producer.finish(end);
        receipt
    }
    async fn feed(&mut self, client: &Client, receipt: &mut Receipt) -> Outcome {
        let mut url = self.request.clone();
        let mut origin = self.origin.clone();
        let mut visited: [Option<Url>; 6] = std::array::from_fn(|_| None);
        let chain = tokio::time::Instant::now() + self.timing.chain;
        for hop in 0..=5 {
            visited[hop] = Some(url.clone());
            let send = client
                .get(url.clone())
                .header("Accept", "*/*")
                .header("Range", "bytes=0-")
                .header("Accept-Encoding", "identity")
                .header("Origin", &origin)
                .send();
            let deadline = (tokio::time::Instant::now() + self.timing.header).min(chain);
            let mut response = match wait(
                send,
                &self.producer,
                deadline,
                self.timing.cancel_poll,
                Phase::Header,
            )
            .await
            {
                Ok(Ok(r)) => r,
                Ok(Err(e)) if e.is_timeout() => return Outcome::Stall(Phase::Header),
                Ok(Err(e)) => return network_error(&e, Phase::Header),
                Err(e) => return e,
            };
            if let Err(e) = headers(response.headers(), &origin) {
                return e;
            }
            if response.status().is_redirection() {
                if !matches!(response.status().as_u16(), 301 | 302 | 303 | 307 | 308) {
                    return Outcome::Unsupported(Reason::Redirect);
                }
                if hop == 5 {
                    return Outcome::Limit(Reason::Redirect);
                }
                let location = match one(response.headers(), "location") {
                    Ok(Some(v)) => v,
                    _ => return Outcome::Unsupported(Reason::Redirect),
                };
                if location.len() > URL_CAP {
                    return Outcome::Limit(Reason::Url);
                }
                let next = match url.join(location) {
                    Ok(v) => v,
                    Err(_) => return Outcome::Unsupported(Reason::Url),
                };
                if let Err(e) = parse(next.as_str()).and_then(|u| self.permit.0.admit(&u)) {
                    return e;
                }
                if visited.iter().flatten().any(|v| v == &next) {
                    return Outcome::Limit(Reason::Redirect);
                }
                if url.origin() != next.origin() {
                    origin = "null".into();
                }
                url = next;
                receipt.redirects += 1;
                continue;
            }
            let (length, interval) = match body_headers(&response, self.body_live) {
                Ok(n) => n,
                Err(e) => return e,
            };
            let mut deframer = match super::media::icy::Icy::new(interval) {
                Ok(v) => v,
                Err(_) => return Outcome::Unsupported(Reason::Icy),
            };
            let mut audio = [0; SLICE];
            let mut empty = 0;
            loop {
                let deadline = tokio::time::Instant::now() + self.timing.body;
                let chunk = match wait(
                    response.chunk(),
                    &self.producer,
                    deadline,
                    self.timing.cancel_poll,
                    Phase::Body,
                )
                .await
                {
                    Ok(Ok(Some(b))) => b,
                    Ok(Ok(None)) => {
                        if deframer.finish().is_err() {
                            return Outcome::Unsupported(Reason::Icy);
                        }
                        return if length.is_some_and(|n| n != receipt.bytes) {
                            Outcome::Network(Phase::Body)
                        } else {
                            Outcome::Eof
                        };
                    }
                    Ok(Err(e)) if e.is_timeout() => return Outcome::Stall(Phase::Body),
                    Ok(Err(_)) => return Outcome::Network(Phase::Body),
                    Err(e) => return e,
                };
                receipt.max_chunk = receipt.max_chunk.max(chunk.len());
                if chunk.len() > CHUNK_CAP {
                    return Outcome::Limit(Reason::BodyChunk);
                }
                if length.is_some_and(|n| receipt.bytes.saturating_add(chunk.len() as u64) > n) {
                    return Outcome::Network(Phase::Body);
                }
                if chunk.is_empty() {
                    empty += 1;
                    if empty == 64 {
                        empty = 0;
                        tokio::task::yield_now().await;
                    }
                    continue;
                }
                empty = 0;
                for (i, slice) in chunk.chunks(SLICE).enumerate() {
                    let next_bytes = match receipt.bytes.checked_add(slice.len() as u64) {
                        Some(n) => n,
                        None => return Outcome::Limit(Reason::Counter),
                    };
                    let n = match deframer.push(slice, &mut audio) {
                        Ok(n) => n,
                        Err(_) => return Outcome::Unsupported(Reason::Icy),
                    };
                    loop {
                        if n == 0 {
                            break;
                        }
                        match self.producer.push(&audio[..n]) {
                            Push::Accepted => break,
                            Push::Full => {
                                if self.producer.cancelled() {
                                    return Outcome::Cancelled;
                                }
                                tokio::time::sleep(self.timing.cancel_poll).await;
                            }
                            _ => return Outcome::Cancelled,
                        }
                    }
                    receipt.bytes = next_bytes;
                    if i % 8 == 7 {
                        tokio::task::yield_now().await;
                    }
                }
            }
        }
        unreachable!("six-URL redirect cap")
    }
}
pub(super) fn network_error(error: &reqwest::Error, phase: Phase) -> Outcome {
    #[cfg(windows)]
    {
        let mut cause: Option<&(dyn std::error::Error + 'static)> = Some(error);
        for _ in 0..16 {
            let Some(current) = cause else {
                break;
            };
            if current.is::<super::windows_dns::Capacity>()
                || current.downcast_ref::<std::io::Error>().is_some_and(|e| {
                    e.get_ref()
                        .is_some_and(|v| v.is::<super::windows_dns::Capacity>())
                })
            {
                return Outcome::Limit(Reason::Dns);
            }
            cause = current.source();
        }
    }
    Outcome::Network(phase)
}
async fn wait<F: Future>(
    future: F,
    producer: &EncodedProducer,
    deadline: tokio::time::Instant,
    poll: Duration,
    phase: Phase,
) -> Result<F::Output, Outcome> {
    tokio::pin!(future);
    loop {
        if producer.cancelled() {
            return Err(Outcome::Cancelled);
        }
        if tokio::time::Instant::now() >= deadline {
            return Err(Outcome::Stall(phase));
        }
        tokio::select! {
            result=&mut future=>return Ok(result),
            _=tokio::time::sleep_until((tokio::time::Instant::now()+poll).min(deadline))=>{},
        }
    }
}
fn one<'a>(headers: &'a HeaderMap, name: &'static str) -> Result<Option<&'a str>, Outcome> {
    let mut values = headers.get_all(HeaderName::from_static(name)).iter();
    let first = values.next();
    if values.next().is_some() {
        return Err(Outcome::Unsupported(Reason::Headers));
    }
    first
        .map(|v| {
            v.to_str()
                .map_err(|_| Outcome::Unsupported(Reason::Headers))
        })
        .transpose()
}
fn headers(h: &HeaderMap, origin: &str) -> Result<(), Outcome> {
    if h.len() > 32
        || h.iter()
            .map(|(k, v)| k.as_str().len() + v.len())
            .sum::<usize>()
            > HEADER_CAP
    {
        return Err(Outcome::Limit(Reason::Headers));
    }
    if h.iter().any(|(_, v)| v.len() > URL_CAP) {
        return Err(Outcome::Limit(Reason::Headers));
    }
    match one(h, "access-control-allow-origin")? {
        Some("*") => Ok(()),
        Some(v) if v == origin => Ok(()),
        _ => Err(Outcome::Unsupported(Reason::Cors)),
    }
}
fn body_headers(r: &Response, live: bool) -> Result<(Option<u64>, Option<usize>), Outcome> {
    if !matches!(
        r.version(),
        reqwest::Version::HTTP_10 | reqwest::Version::HTTP_11
    ) {
        return Err(Outcome::Unsupported(Reason::Headers));
    }
    if !matches!(r.status().as_u16(), 200 | 206) {
        return Err(Outcome::HttpStatus(r.status().as_u16()));
    }
    let h = r.headers();
    if one(h, "transfer-encoding")?.is_some_and(|v| !v.eq_ignore_ascii_case("chunked")) {
        return Err(Outcome::Unsupported(Reason::Encoding));
    }
    if one(h, "content-encoding")?.is_some_and(|v| !v.eq_ignore_ascii_case("identity")) {
        return Err(Outcome::Unsupported(Reason::Encoding));
    }
    let interval = match one(h, "icy-metaint")? {
        None => None,
        Some(v) if live => Some(
            v.parse::<usize>()
                .ok()
                .filter(|n| (1..=1_048_576).contains(n))
                .ok_or(Outcome::Unsupported(Reason::Icy))?,
        ),
        Some(_) => return Err(Outcome::Unsupported(Reason::Icy)),
    };
    if !one(h, "content-type")?.is_some_and(|v| {
        let mime = v.split(';').next().unwrap_or("").trim();
        if live
            && ["audio/mp3", "application/octet-stream", "text/plain"]
                .iter()
                .any(|v| mime.eq_ignore_ascii_case(v))
        {
            return true;
        }
        v.split(';')
            .next()
            .unwrap_or("")
            .trim()
            .eq_ignore_ascii_case("audio/mpeg")
    }) {
        return Err(Outcome::Unsupported(Reason::Mime));
    }
    if r.status().as_u16() == 206 {
        let value = one(h, "content-range")?.ok_or(Outcome::Unsupported(Reason::Range))?;
        let (range, total) = value
            .strip_prefix("bytes ")
            .and_then(|s| s.split_once('/'))
            .ok_or(Outcome::Unsupported(Reason::Range))?;
        let (start, end) = range
            .split_once('-')
            .ok_or(Outcome::Unsupported(Reason::Range))?;
        let number = |s: &str| {
            if !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit()) {
                s.parse::<u64>().ok()
            } else {
                None
            }
        };
        let end = number(end).ok_or(Outcome::Unsupported(Reason::Range))?;
        if number(start) != Some(0)
            || end == u64::MAX
            || r.content_length().is_some_and(|n| n != end + 1)
            || total != "*" && number(total).is_none_or(|n| n <= end)
        {
            return Err(Outcome::Unsupported(Reason::Range));
        }
        return Ok((Some(end + 1), interval));
    } else if one(h, "content-range")?.is_some() {
        return Err(Outcome::Unsupported(Reason::Range));
    }
    Ok((r.content_length(), interval))
}
