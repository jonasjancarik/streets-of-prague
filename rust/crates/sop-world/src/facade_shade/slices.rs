//! Cooperative work slices for native rail, bed and contact shade workers.
//! The live stack owns the cursor, exact clipping scratch and loan across a
//! yield. The index has its own local work counter but shares this same total.
use super::{Error, Result};
use std::cell::Cell;

pub const SLICE_WORK: u64 = 1_000_000;
pub const MAX_SLICES: u64 = 40;

pub(crate) trait Control {
    fn charge(&self, n: u64, local: u64, limit: u64) -> Result<()>;
}
impl<F: Fn() -> bool> Control for F {
    fn charge(&self, _: u64, local: u64, limit: u64) -> Result<()> {
        if self() {
            return Err(Error::Cancelled);
        }
        if local > limit {
            return Err(Error::Limit);
        }
        Ok(())
    }
}

pub(super) struct Slices<'a> {
    cancelled: &'a dyn Fn() -> bool,
    suspend: &'a dyn Fn(u64),
    paid: Cell<u64>,
}
impl<'a> Slices<'a> {
    pub(super) fn new(cancelled: &'a dyn Fn() -> bool, suspend: &'a dyn Fn(u64)) -> Self {
        Self {
            cancelled,
            suspend,
            paid: Cell::new(0),
        }
    }
    pub(super) fn paid(&self) -> u64 {
        self.paid.get()
    }
}
impl Control for Slices<'_> {
    fn charge(&self, n: u64, local: u64, _: u64) -> Result<()> {
        if (self.cancelled)() {
            return Err(Error::Cancelled);
        }
        let before = self.paid.get();
        let next = before.checked_add(n).ok_or(Error::Limit)?;
        if next > SLICE_WORK * MAX_SLICES || local > next {
            return Err(Error::Limit);
        }
        // Never publish progress twice for a poll or a merged sub-meter.
        // Debit bulk reservations in bounded slices before entering the loop.
        let mut boundary = (before / SLICE_WORK + 1) * SLICE_WORK;
        while boundary <= next {
            self.paid.set(boundary);
            (self.suspend)(boundary);
            if (self.cancelled)() {
                return Err(Error::Cancelled);
            }
            if self.paid.get() != boundary {
                return Err(Error::Invalid);
            }
            boundary += SLICE_WORK;
        }
        self.paid.set(next);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn slices_resume_with_one_total_and_stop_at_cancellation_or_hard_limit() {
        let calls = Cell::new(0);
        let progress = |at| {
            assert_eq!(at, calls.get() + SLICE_WORK);
            calls.set(at);
        };
        let s = Slices::new(&|| false, &progress);
        for n in 1..=MAX_SLICES {
            s.charge(SLICE_WORK, n * SLICE_WORK, 0).unwrap();
            s.charge(0, n * SLICE_WORK, 0).unwrap();
            assert_eq!(calls.get(), s.paid());
        }
        assert_eq!(s.charge(1, 1, 0), Err(Error::Limit));
        let stopped = Cell::new(false);
        let cancel = || stopped.get();
        let suspend = |_| stopped.set(true);
        let s = Slices::new(&cancel, &suspend);
        assert_eq!(s.charge(2 * SLICE_WORK, 0, 0), Err(Error::Cancelled));
        assert_eq!(s.paid(), SLICE_WORK);
        assert_eq!(s.charge(0, 0, 0), Err(Error::Cancelled));
        assert_eq!((|| false).charge(1, 11, 10), Err(Error::Limit));
    }
}
