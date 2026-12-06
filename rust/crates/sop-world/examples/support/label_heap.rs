//! Single-threaded CPU-tool measurement only; never linked into the game.
use std::{
    alloc::{GlobalAlloc, Layout, System},
    cell::Cell,
};
#[derive(Clone, Copy, serde::Serialize)]
pub struct Counts {
    pub retained: usize,
    pub peak: usize,
    pub valid: bool,
}
thread_local! { static ACTIVE: Cell<Option<Counts>> = const { Cell::new(None) }; }
pub struct Heap;
fn add(n: usize) {
    let _ = ACTIVE.try_with(|slot| {
        if let Some(mut c) = slot.get() {
            c.retained += n;
            c.peak = c.peak.max(c.retained);
            slot.set(Some(c));
        }
    });
}
fn remove(n: usize) {
    let _ = ACTIVE.try_with(|slot| {
        if let Some(mut c) = slot.get() {
            if let Some(left) = c.retained.checked_sub(n) {
                c.retained = left;
            } else {
                c.valid = false;
            }
            slot.set(Some(c));
        }
    });
}
unsafe impl GlobalAlloc for Heap {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 {
        let p = unsafe { System.alloc(l) };
        if !p.is_null() {
            add(l.size());
        }
        p
    }
    unsafe fn alloc_zeroed(&self, l: Layout) -> *mut u8 {
        let p = unsafe { System.alloc_zeroed(l) };
        if !p.is_null() {
            add(l.size());
        }
        p
    }
    unsafe fn dealloc(&self, p: *mut u8, l: Layout) {
        remove(l.size());
        unsafe { System.dealloc(p, l) }
    }
    unsafe fn realloc(&self, p: *mut u8, l: Layout, n: usize) -> *mut u8 {
        // Conservative real old/new requested storage overlap, even when System can grow in place.
        add(n);
        let q = unsafe { System.realloc(p, l, n) };
        if q.is_null() {
            remove(n);
        } else {
            remove(l.size());
        }
        q
    }
}
pub fn measure<T>(f: impl FnOnce() -> anyhow::Result<T>) -> anyhow::Result<(T, Counts)> {
    ACTIVE.with(|s| {
        assert!(s.get().is_none());
        s.set(Some(Counts {
            retained: 0,
            peak: 0,
            valid: true,
        }));
    });
    let result = f();
    let counts = ACTIVE.with(|s| s.take().unwrap());
    anyhow::ensure!(
        counts.valid,
        "measurement scope dropped an external allocation"
    );
    result.map(|value| (value, counts))
}
