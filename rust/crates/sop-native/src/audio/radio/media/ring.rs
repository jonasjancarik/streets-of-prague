//! Safe numeric SPSC rings. Unique producer/consumer handles are owned by media.
use std::sync::atomic::{AtomicU8, AtomicU64, AtomicUsize, Ordering};
pub trait Word: Default {
    type Value: Copy;
    fn put(&self, v: Self::Value);
    fn get(&self) -> Self::Value;
}
impl Word for AtomicU8 {
    type Value = u8;
    fn put(&self, v: u8) {
        self.store(v, Ordering::Relaxed)
    }
    fn get(&self) -> u8 {
        self.load(Ordering::Relaxed)
    }
}
impl Word for AtomicU64 {
    type Value = u64;
    fn put(&self, v: u64) {
        self.store(v, Ordering::Relaxed)
    }
    fn get(&self) -> u64 {
        self.load(Ordering::Relaxed)
    }
}
pub struct Ring<W: Word> {
    data: Box<[W]>,
    head: AtomicUsize,
    tail: AtomicUsize,
}
impl<W: Word> Ring<W> {
    pub fn new(cap: usize) -> Self {
        assert!(cap.is_power_of_two());
        Self {
            data: (0..cap).map(|_| W::default()).collect(),
            head: AtomicUsize::new(0),
            tail: AtomicUsize::new(0),
        }
    }
    pub fn len(&self) -> usize {
        self.tail
            .load(Ordering::Acquire)
            .wrapping_sub(self.head.load(Ordering::Acquire))
    }
    pub fn free(&self) -> usize {
        self.data.len() - self.len()
    }
    pub fn push(&self, data: &[W::Value]) -> bool {
        let tail = self.tail.load(Ordering::Relaxed);
        if data.len() > self.data.len() - tail.wrapping_sub(self.head.load(Ordering::Acquire)) {
            return false;
        }
        for (i, &v) in data.iter().enumerate() {
            self.data[tail.wrapping_add(i) & (self.data.len() - 1)].put(v);
        }
        self.tail
            .store(tail.wrapping_add(data.len()), Ordering::Release);
        true
    }
    pub fn peek(&self) -> Option<(usize, W::Value)> {
        let h = self.head.load(Ordering::Relaxed);
        (h != self.tail.load(Ordering::Acquire))
            .then(|| (h, self.data[h & (self.data.len() - 1)].get()))
    }
    pub fn look(&self, offset: usize) -> Option<W::Value> {
        let h = self.head.load(Ordering::Relaxed);
        (offset < self.tail.load(Ordering::Acquire).wrapping_sub(h))
            .then(|| self.data[h.wrapping_add(offset) & (self.data.len() - 1)].get())
    }
    pub fn consume(&self, head: usize) -> bool {
        self.head
            .compare_exchange(
                head,
                head.wrapping_add(1),
                Ordering::Release,
                Ordering::Relaxed,
            )
            .is_ok()
    }
    pub fn pop_into(&self, out: &mut [W::Value]) -> usize {
        let mut n = 0;
        while n < out.len() {
            let Some((h, v)) = self.peek() else {
                break;
            };
            out[n] = v;
            assert!(self.consume(h));
            n += 1;
        }
        n
    }
    // Only after both unique worker and callback have released this generation.
    pub fn reset(&self) {
        self.head.store(0, Ordering::Relaxed);
        self.tail.store(0, Ordering::Relaxed);
    }
    #[cfg(test)]
    pub fn near_wrap(&self) {
        self.head.store(usize::MAX - 3, Ordering::Relaxed);
        self.tail.store(usize::MAX - 3, Ordering::Relaxed);
    }
}
