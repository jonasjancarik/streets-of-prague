//! Async Windows DNS for the bounded native radio feed. No blocking resolver
//! tasks survive a reqwest timeout or hold Runtime::drop. Windows completion,
//! rather than cancellation submission, owns the final pending-query reference.
use reqwest::dns::{Addrs, Name, Resolve, Resolving};
use std::{
    cell::{Cell, UnsafeCell},
    ffi::c_void,
    future::Future,
    io,
    net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr},
    pin::Pin,
    sync::{
        Arc, Mutex, OnceLock,
        atomic::{AtomicUsize, Ordering},
    },
    task::{Context, Poll},
};
use tokio::sync::oneshot;
use windows_sys::Win32::{Foundation::DNS_REQUEST_PENDING, NetworkManagement::Dns::*};
const MAX_PENDING: usize = 4;
const MAX_NAME: usize = 253;
const MAX_ADDRESSES: usize = 16;
const MAX_RECORDS: usize = 256;
static HOST_POOL: OnceLock<Arc<Pool>> = OnceLock::new();
#[derive(Debug)]
pub(super) struct Capacity;
impl std::fmt::Display for Capacity {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("host service DNS pending limit")
    }
}
impl std::error::Error for Capacity {}
thread_local! {
    // Windows can complete inline during query/cancel. That exact callback must
    // not recursively lock the gate held by its own call. Other-thread callbacks
    // take the gate, so the cancel handle cannot expire before cancel enters.
    static IN_API: Cell<*const Query> = const { Cell::new(std::ptr::null()) };
}
#[derive(Clone, Copy, Debug, Default, serde::Serialize)]
pub struct Stats {
    pub pending: usize,
    pub completed: usize,
    pub cancelled: usize,
    pub refused: usize,
}
struct Pool {
    active: AtomicUsize,
    complete: AtomicUsize,
    cancel: AtomicUsize,
    refused: AtomicUsize,
    api: Arc<dyn Api>,
}
#[derive(Clone)]
pub struct Resolver {
    pool: Arc<Pool>,
}
impl Default for Resolver {
    fn default() -> Self {
        Self::new()
    }
}
impl Resolver {
    pub fn new() -> Self {
        Self {
            pool: HOST_POOL
                .get_or_init(|| Self::with_api(Arc::new(Windows)).pool)
                .clone(),
        }
    }
    pub fn data() -> Self {
        static DATA: OnceLock<Resolver> = OnceLock::new();
        DATA.get_or_init(|| Self::with_api(Arc::new(Windows))).clone()
    }
    fn with_api(api: Arc<dyn Api>) -> Self {
        Self {
            pool: Arc::new(Pool {
                active: AtomicUsize::new(0),
                complete: AtomicUsize::new(0),
                cancel: AtomicUsize::new(0),
                refused: AtomicUsize::new(0),
                api,
            }),
        }
    }
    pub fn stats(&self) -> Stats {
        Stats {
            pending: self.pool.active.load(Ordering::Acquire),
            completed: self.pool.complete.load(Ordering::Relaxed),
            cancelled: self.pool.cancel.load(Ordering::Relaxed),
            refused: self.pool.refused.load(Ordering::Relaxed),
        }
    }
    fn begin(&self, name: &str) -> io::Result<[Pending; 2]> {
        if name.is_empty()
            || name.len() > MAX_NAME
            || !name.is_ascii()
            || !name
                .bytes()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, b'.' | b'-'))
        {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "service DNS hostname",
            ));
        }
        if self
            .pool
            .active
            .try_update(Ordering::AcqRel, Ordering::Acquire, |n| {
                (n <= MAX_PENDING - 2).then_some(n + 2)
            })
            .is_err()
        {
            self.pool.refused.fetch_add(1, Ordering::Relaxed);
            return Err(io::Error::new(io::ErrorKind::WouldBlock, Capacity));
        }
        let a = Query::pending(self.pool.clone(), name, DNS_TYPE_A);
        let aaaa = Query::pending(self.pool.clone(), name, DNS_TYPE_AAAA);
        a.query.start();
        aaaa.query.start();
        Ok([a, aaaa])
    }
}
impl Resolve for Resolver {
    fn resolve(&self, name: Name) -> Resolving {
        let owner = self.clone();
        Box::pin(async move {
            let [a, aaaa] = owner.begin(name.as_str())?;
            let (a, aaaa) = tokio::join!(a, aaaa);
            let mut addresses = Vec::with_capacity(MAX_ADDRESSES * 2);
            let mut last_error = None;
            for result in [a, aaaa] {
                match result {
                    Ok(result) => addresses.extend(result.values[..result.len].iter().copied()),
                    Err(error) => last_error = Some(error),
                }
            }
            if addresses.is_empty() {
                return Err(last_error
                    .unwrap_or_else(|| {
                        io::Error::new(io::ErrorKind::NotFound, "service DNS has no addresses")
                    })
                    .into());
            }
            Ok(Box::new(addresses.into_iter()) as Addrs)
        })
    }
}
struct Addresses {
    values: [SocketAddr; MAX_ADDRESSES],
    len: usize,
}
impl Default for Addresses {
    fn default() -> Self {
        Self {
            values: [SocketAddr::from(([0, 0, 0, 0], 0)); MAX_ADDRESSES],
            len: 0,
        }
    }
}
trait Api: Send + Sync {
    unsafe fn start(
        &self,
        request: *const DNS_QUERY_REQUEST,
        result: *mut DNS_QUERY_RESULT,
        cancel: *mut DNS_QUERY_CANCEL,
    ) -> i32;
    unsafe fn cancel(&self, cancel: *const DNS_QUERY_CANCEL);
    unsafe fn free(&self, records: *mut DNS_RECORDA);
}
struct Windows;
impl Api for Windows {
    unsafe fn start(
        &self,
        request: *const DNS_QUERY_REQUEST,
        result: *mut DNS_QUERY_RESULT,
        cancel: *mut DNS_QUERY_CANCEL,
    ) -> i32 {
        unsafe { DnsQueryEx(request, result, cancel) }
    }
    unsafe fn cancel(&self, cancel: *const DNS_QUERY_CANCEL) {
        unsafe {
            DnsCancelQuery(cancel);
        }
    }
    unsafe fn free(&self, records: *mut DNS_RECORDA) {
        unsafe {
            DnsFree(records.cast(), DnsFreeRecordList);
        }
    }
}
struct Query {
    pool: Arc<Pool>,
    name: Box<[u16]>,
    request: UnsafeCell<DNS_QUERY_REQUEST>,
    result: UnsafeCell<DNS_QUERY_RESULT>,
    cancel: UnsafeCell<DNS_QUERY_CANCEL>,
    gate: Mutex<()>,
    sender: Mutex<Option<oneshot::Sender<io::Result<Addresses>>>>,
    complete: std::sync::atomic::AtomicBool,
}
// SAFETY: Arc pins all OS-visible fields and hostname for the whole operation.
// Windows alone writes result/cancel while pending. Rust reads result only after
// completion. The gate serializes API cancel with completion on other
// threads; the TLS exemption handles only this same operation's inline callback.
// No mutable Rust reference to any OS-written field is formed while pending.
unsafe impl Send for Query {}
unsafe impl Sync for Query {}
struct ApiScope(*const Query);
impl ApiScope {
    fn enter(q: *const Query) -> Self {
        Self(IN_API.with(|v| v.replace(q)))
    }
}
impl Drop for ApiScope {
    fn drop(&mut self) {
        IN_API.with(|v| v.set(self.0));
    }
}
impl Query {
    fn pending(pool: Arc<Pool>, name: &str, kind: u16) -> Pending {
        let (sender, receiver) = oneshot::channel();
        let query = Arc::new(Self {
            pool,
            name: name.encode_utf16().chain(Some(0)).collect(),
            request: UnsafeCell::new(DNS_QUERY_REQUEST::default()),
            result: UnsafeCell::new(DNS_QUERY_RESULT::default()),
            cancel: UnsafeCell::new(DNS_QUERY_CANCEL::default()),
            gate: Mutex::new(()),
            sender: Mutex::new(Some(sender)),
            complete: std::sync::atomic::AtomicBool::new(false),
        });
        // SAFETY: not published to Windows yet; heap address and name are stable.
        unsafe {
            *query.request.get() = DNS_QUERY_REQUEST {
                Version: DNS_QUERY_REQUEST_VERSION1,
                QueryName: query.name.as_ptr(),
                QueryType: kind,
                pQueryCompletionCallback: Some(completed),
                pQueryContext: Arc::as_ptr(&query).cast_mut().cast(),
                ..Default::default()
            };
            (*query.result.get()).Version = DNS_QUERY_RESULTS_VERSION1;
        }
        Pending { query, receiver }
    }
    fn start(self: &Arc<Self>) {
        // Pending is not exposed until both starts have returned; no consumer
        // can cancel this query during start. A callback may already complete.
        let _scope = ApiScope::enter(Arc::as_ptr(self));
        // One reference belongs to Windows until its actual callback. A
        // synchronous return guarantees no callback and consumes it here instead.
        let ticket = Arc::into_raw(self.clone());
        let status = unsafe {
            self.pool
                .api
                .start(self.request.get(), self.result.get(), self.cancel.get())
        };
        if status != DNS_REQUEST_PENDING {
            let ticket = unsafe { Arc::from_raw(ticket) };
            // A synchronous failure returns its status directly and schedules
            // no callback, even if Windows did not populate result.QueryStatus.
            if status != 0 {
                unsafe {
                    (*self.result.get()).QueryStatus = status;
                }
            }
            ticket.finish(self.result.get());
        }
    }
    fn cancel(&self) {
        if self.complete.load(Ordering::Acquire) {
            return;
        }
        let _gate = self.gate.lock().unwrap_or_else(|e| e.into_inner());
        if self.complete.load(Ordering::Acquire) {
            return;
        }
        let _scope = ApiScope::enter(self);
        self.pool.cancel.fetch_add(1, Ordering::Relaxed);
        // Cancellation is a request, never completion or permission to free.
        unsafe {
            self.pool.api.cancel(self.cancel.get());
        }
    }
    fn finish(&self, result: *mut DNS_QUERY_RESULT) {
        // Windows guarantees result storage on actual completion. All list
        // reads occur here; the matching API allocator frees it exactly once.
        let result = unsafe { &*result };
        let output = if result.QueryStatus != 0 {
            Err(io::Error::from_raw_os_error(result.QueryStatus))
        } else {
            unsafe { addresses(result.pQueryRecords) }
        };
        if !result.pQueryRecords.is_null() {
            unsafe {
                self.pool.api.free(result.pQueryRecords);
            }
        }
        self.complete.store(true, Ordering::Release);
        self.pool.complete.fetch_add(1, Ordering::Relaxed);
        if let Some(sender) = self.sender.lock().unwrap_or_else(|e| e.into_inner()).take() {
            let _ = sender.send(output);
        }
    }
}
impl Drop for Query {
    fn drop(&mut self) {
        self.pool.active.fetch_sub(1, Ordering::AcqRel);
    }
}
unsafe extern "system" fn completed(context: *const c_void, result: *mut DNS_QUERY_RESULT) {
    // SAFETY: exactly the OS-owned Arc ticket installed before DnsQueryEx. The
    // API guarantees one callback for pending operations, none for sync returns.
    let query = unsafe { Arc::from_raw(context.cast::<Query>()) };
    if IN_API.with(|v| v.get() == Arc::as_ptr(&query)) {
        query.finish(result);
    } else {
        let _gate = query.gate.lock().unwrap_or_else(|e| e.into_inner());
        query.finish(result);
    }
}
unsafe fn addresses(mut record: *mut DNS_RECORDA) -> io::Result<Addresses> {
    let mut out = Addresses::default();
    for _ in 0..MAX_RECORDS {
        if record.is_null() {
            return Ok(out);
        }
        let r = unsafe { &*record };
        let address = match r.wType {
            DNS_TYPE_A if usize::from(r.wDataLength) >= size_of::<DNS_A_DATA>() => Some(
                IpAddr::V4(Ipv4Addr::from(unsafe { r.Data.A.IpAddress }.to_ne_bytes())),
            ),
            DNS_TYPE_AAAA if usize::from(r.wDataLength) >= size_of::<DNS_AAAA_DATA>() => {
                Some(IpAddr::V6(Ipv6Addr::from(unsafe {
                    r.Data.AAAA.Ip6Address.IP6Byte
                })))
            }
            _ => None,
        };
        if let Some(address) = address {
            if out.len == MAX_ADDRESSES {
                return Err(io::Error::new(
                    io::ErrorKind::InvalidData,
                    "service DNS address limit",
                ));
            }
            out.values[out.len] = SocketAddr::new(address, 0);
            out.len += 1;
        }
        record = r.pNext;
    }
    Err(io::Error::new(
        io::ErrorKind::InvalidData,
        "service DNS record limit",
    ))
}
struct Pending {
    query: Arc<Query>,
    receiver: oneshot::Receiver<io::Result<Addresses>>,
}
impl Future for Pending {
    type Output = io::Result<Addresses>;
    fn poll(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Self::Output> {
        Pin::new(&mut self.receiver)
            .poll(cx)
            .map(|v| v.unwrap_or_else(|_| Err(io::Error::other("service DNS completion closed"))))
    }
}
impl Drop for Pending {
    fn drop(&mut self) {
        self.query.cancel();
    }
}

#[cfg(test)]
#[path = "windows_dns_tests.rs"]
mod tests;
