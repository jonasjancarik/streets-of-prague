//! The audio thread's bounded lock-free command slots (64 x 12 words), moved
//! verbatim from mixer.rs so producers outside the device mixer (the browser
//! host's Source WeatherSound) share them unchanged.
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};
pub(super) const CAP: usize = 64;
pub(super) const WORDS: usize = 12;
struct Slot {
    sequence: AtomicUsize,
    words: [AtomicU64; WORDS],
}
pub(in super::super) struct Queue {
    slots: [Slot; CAP],
    head: AtomicUsize,
    tail: AtomicUsize,
}
impl Queue {
    pub(in super::super) fn new() -> Self {
        Self::at(0)
    }
    pub(super) fn at(start: usize) -> Self {
        Self {
            slots: std::array::from_fn(|i| {
                let offset = i.wrapping_sub(start % CAP) % CAP;
                Slot {
                    sequence: AtomicUsize::new(start.wrapping_add(offset)),
                    words: std::array::from_fn(|_| AtomicU64::new(0)),
                }
            }),
            head: AtomicUsize::new(start),
            tail: AtomicUsize::new(start),
        }
    }
    // Browser WeatherSound reserves through push_with before drawing randomness.
    #[cfg(not(target_arch = "wasm32"))]
    pub(in super::super) fn push(&self, words: [u64; WORDS]) -> bool {
        self.push_with(|| words)
    }
    /// Reserve before preparing event randomness. The infallible producer must
    /// publish an inert packet if validation of injected randomness fails.
    pub(in super::super) fn push_with(&self, prepare: impl FnOnce() -> [u64; WORDS]) -> bool {
        // Bounded CAS attempts. A stalled producer cannot make the callback wait.
        for _ in 0..CAP {
            let at = self.tail.load(Ordering::Relaxed);
            let slot = &self.slots[at % CAP];
            let seq = slot.sequence.load(Ordering::Acquire);
            let diff = seq.wrapping_sub(at) as isize;
            if diff < 0 {
                return false;
            }
            if diff != 0 {
                continue;
            }
            if self
                .tail
                .compare_exchange_weak(at, at.wrapping_add(1), Ordering::Relaxed, Ordering::Relaxed)
                .is_err()
            {
                continue;
            }
            for (p, w) in slot.words.iter().zip(prepare()) {
                p.store(w, Ordering::Relaxed);
            }
            slot.sequence.store(at.wrapping_add(1), Ordering::Release);
            return true;
        }
        false
    }
    pub(in super::super) fn pop(&self) -> Option<[u64; WORDS]> {
        let at = self.head.load(Ordering::Relaxed);
        let slot = &self.slots[at % CAP];
        if slot.sequence.load(Ordering::Acquire) != at.wrapping_add(1) {
            return None;
        }
        let out = slot.words.each_ref().map(|v| v.load(Ordering::Relaxed));
        slot.sequence.store(at.wrapping_add(CAP), Ordering::Release);
        self.head.store(at.wrapping_add(1), Ordering::Relaxed);
        Some(out)
    }
}
