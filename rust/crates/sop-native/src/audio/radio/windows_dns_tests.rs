use super::*;
#[test]
fn repeated_contexts_share_host_budget_and_cancelled_tickets_do_not_disappear_on_context_drop() {
    let first = Resolver::new();
    let second = Resolver::new();
    assert!(
        Arc::ptr_eq(&first.pool, &second.pool),
        "production contexts reset the host budget"
    );
    let api = Mock::delayed();
    let host = Resolver::with_api(api.clone());
    for _ in 0..2 {
        let context = host.clone();
        let queries = context.begin("reload.example").unwrap();
        drop(queries);
        drop(context);
    }
    assert_eq!(host.stats().pending, MAX_PENDING);
    assert!(host.clone().begin("third.example").is_err());
    // The real reqwest error chain must retain the native budget distinction.
    // Full mock DNS refuses locally, before any DNS packet or TCP request.
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap();
    let client = reqwest::Client::builder()
        .no_proxy()
        .dns_resolver(Arc::new(host.clone()))
        .build()
        .unwrap();
    let error = runtime
        .block_on(client.get("https://reload.example/").send())
        .unwrap_err();
    assert_eq!(
        super::super::http::network_error(&error, super::super::http::Phase::Header),
        super::super::http::Outcome::Limit(super::super::http::Reason::Dns)
    );
    drop(client);
    drop(runtime);
    for _ in 0..MAX_PENDING {
        api.complete_next();
    }
    assert_eq!(host.stats().pending, 0);
}
#[derive(Clone, Copy)]
struct Call {
    context: usize,
    result: usize,
    cancel: usize,
    name: usize,
    kind: u16,
}
struct Mock {
    pending: Mutex<Vec<Call>>,
    sync: bool,
    inline: bool,
    cancel_inline: bool,
    cancels: AtomicUsize,
    freed: AtomicUsize,
}
impl Mock {
    fn delayed() -> Arc<Self> {
        Arc::new(Self {
            pending: Mutex::new(Vec::new()),
            sync: false,
            inline: false,
            cancel_inline: false,
            cancels: AtomicUsize::new(0),
            freed: AtomicUsize::new(0),
        })
    }
    fn finish(&self, call: Call) {
        // Actual A/AAAA record layout with asymmetric octets catches native
        // network byte order; all mock lists have one owned record.
        let mut record = Box::new(DNS_RECORDA::default());
        record.wType = call.kind;
        unsafe {
            if call.kind == DNS_TYPE_A {
                record.wDataLength = size_of::<DNS_A_DATA>() as u16;
                record.Data.A.IpAddress = u32::from_ne_bytes([203, 0, 113, 17]);
            } else {
                record.wDataLength = size_of::<DNS_AAAA_DATA>() as u16;
                record.Data.AAAA.Ip6Address.IP6Byte =
                    [0x20, 1, 0x0d, 0xb8, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 17];
            }
            let result = &mut *(call.result as *mut DNS_QUERY_RESULT);
            result.QueryStatus = 0;
            result.pQueryRecords = Box::into_raw(record);
        }
    }
    fn complete_next(&self) {
        let call = self.pending.lock().unwrap().remove(0);
        self.finish(call);
        unsafe {
            completed(
                call.context as *const c_void,
                call.result as *mut DNS_QUERY_RESULT,
            );
        }
    }
}
impl Api for Mock {
    unsafe fn start(
        &self,
        request: *const DNS_QUERY_REQUEST,
        result: *mut DNS_QUERY_RESULT,
        cancel: *mut DNS_QUERY_CANCEL,
    ) -> i32 {
        let r = unsafe { &*request };
        let call = Call {
            context: r.pQueryContext as usize,
            result: result as usize,
            cancel: cancel as usize,
            name: r.QueryName as usize,
            kind: r.QueryType,
        };
        assert_eq!(r.Version, DNS_QUERY_REQUEST_VERSION1);
        assert_eq!(unsafe { (*result).Version }, DNS_QUERY_RESULTS_VERSION1);
        if self.sync {
            self.finish(call);
            return 0;
        }
        if self.inline {
            self.finish(call);
            unsafe {
                completed(call.context as *const c_void, result);
            }
        } else {
            self.pending.lock().unwrap().push(call);
        }
        DNS_REQUEST_PENDING
    }
    unsafe fn cancel(&self, cancel: *const DNS_QUERY_CANCEL) {
        self.cancels.fetch_add(1, Ordering::Relaxed);
        if self.cancel_inline {
            let call = {
                let mut p = self.pending.lock().unwrap();
                let at = p.iter().position(|p| p.cancel == cancel as usize).unwrap();
                p.remove(at)
            };
            self.finish(call);
            unsafe {
                completed(
                    call.context as *const c_void,
                    call.result as *mut DNS_QUERY_RESULT,
                );
            }
        }
    }
    unsafe fn free(&self, record: *mut DNS_RECORDA) {
        self.freed.fetch_add(1, Ordering::Relaxed);
        unsafe {
            drop(Box::from_raw(record));
        }
    }
}
#[test]
fn cancelled_queries_keep_pinned_names_results_and_pool_leases_until_real_completion() {
    let api = Mock::delayed();
    let resolver = Resolver::with_api(api.clone());
    let pending = resolver.begin("wave.example").unwrap();
    let calls = api.pending.lock().unwrap().clone();
    assert_eq!(resolver.stats().pending, 2);
    drop(pending);
    assert_eq!(api.cancels.load(Ordering::Relaxed), 2);
    assert_eq!(resolver.stats().pending, 2, "cancel is not completion");
    for call in calls {
        let name = unsafe { std::slice::from_raw_parts(call.name as *const u16, 13) };
        assert_eq!(String::from_utf16(&name[..12]).unwrap(), "wave.example");
        assert_eq!(name[12], 0);
        assert_eq!(
            unsafe { (*(call.result as *const DNS_QUERY_RESULT)).Version },
            1
        );
    }
    api.complete_next();
    assert_eq!(resolver.stats().pending, 1);
    api.complete_next();
    assert_eq!(resolver.stats().pending, 0);
    assert_eq!(api.freed.load(Ordering::Relaxed), 2);
    assert_eq!(resolver.stats().completed, 2);
}
#[test]
fn full_pool_refuses_before_query_and_late_completion_releases_actual_capacity() {
    let api = Mock::delayed();
    let r = Resolver::with_api(api.clone());
    let a = r.begin("first.example").unwrap();
    let b = r.begin("second.example").unwrap();
    assert_eq!(
        r.begin("third.example").err().unwrap().kind(),
        io::ErrorKind::WouldBlock
    );
    assert_eq!(api.pending.lock().unwrap().len(), 4);
    drop(a);
    drop(b);
    assert_eq!(r.stats().pending, 4);
    for _ in 0..4 {
        api.complete_next();
    }
    assert_eq!(r.stats().pending, 0);
    assert_eq!(r.stats().refused, 1);
    assert!(r.begin("bad@host").is_err());
    assert!(r.begin(&"x".repeat(MAX_NAME + 1)).is_err());
}
#[test]
fn synchronous_and_inline_query_and_cancel_complete_without_deadlock_or_double_retirement() {
    for mode in 0..3 {
        let api = Arc::new(Mock {
            pending: Mutex::new(Vec::new()),
            sync: mode == 0,
            inline: mode == 1,
            cancel_inline: mode == 2,
            cancels: AtomicUsize::new(0),
            freed: AtomicUsize::new(0),
        });
        let r = Resolver::with_api(api.clone());
        let pair = r.begin("ready.example").unwrap();
        if mode == 2 {
            drop(pair);
        } else {
            let runtime = tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()
                .unwrap();
            let (a, b) = runtime.block_on(async {
                let [a, b] = pair;
                tokio::join!(a, b)
            });
            assert_eq!(a.unwrap().values[0], "203.0.113.17:0".parse().unwrap());
            assert_eq!(b.unwrap().values[0], "[2001:db8::11]:0".parse().unwrap());
        }
        assert_eq!(r.stats().pending, 0);
        assert_eq!(r.stats().completed, 2);
        assert_eq!(api.freed.load(Ordering::Relaxed), 2);
    }
}
#[test]
fn dropping_runtime_does_not_wait_for_a_cancelled_os_query_or_drop_its_storage() {
    let api = Mock::delayed();
    let r = Resolver::with_api(api.clone());
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap();
    runtime.block_on(async {
        let future = r.resolve("pending.example".parse().unwrap());
        assert!(
            tokio::time::timeout(std::time::Duration::from_millis(1), future)
                .await
                .is_err()
        );
    });
    drop(runtime);
    assert_eq!(r.stats().pending, 2);
    // Actual completion can occur later on any Windows callback thread, after
    // the request future/runtime have gone. It owns no Sound or PCM references.
    let callback = api.clone();
    std::thread::spawn(move || {
        callback.complete_next();
        callback.complete_next();
    })
    .join()
    .unwrap();
    assert_eq!(r.stats().pending, 0);
}
