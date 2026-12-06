use super::{
    Error, Frame, OPS, Op, Plan,
    controller::Model,
    dsp::{Dsp, Prepared},
};
use sop_app::sound::Gate;
use std::sync::{
    Arc,
    atomic::{AtomicU32, AtomicU64, AtomicUsize, Ordering},
};
pub(super) const RUN: u32 = 1;
const ON: u32 = 2;
pub(super) const CAPACITY: usize = 4;
const WIDTH: usize = 12;
const WORDS: usize = 1 + OPS * WIDTH;
struct Slot {
    words: [AtomicU64; WORDS],
}
pub(super) struct Queue {
    slots: [Slot; CAPACITY],
    head: AtomicUsize,
    tail: AtomicUsize,
}
impl Queue {
    fn new() -> Self {
        Self {
            slots: std::array::from_fn(|_| Slot {
                words: std::array::from_fn(|_| AtomicU64::new(0)),
            }),
            head: AtomicUsize::new(0),
            tail: AtomicUsize::new(0),
        }
    }
    fn available(&self) -> bool {
        self.tail
            .load(Ordering::Relaxed)
            .wrapping_sub(self.head.load(Ordering::Acquire))
            < CAPACITY
    }
    fn publish(&self, p: Plan) {
        debug_assert!(self.available());
        let tail = self.tail.load(Ordering::Relaxed);
        let s = &self.slots[tail % CAPACITY];
        s.words[0].store(p.count as u64, Ordering::Relaxed);
        for (i, o) in p.ops[..p.count].iter().enumerate() {
            let mut w = [0; WIDTH];
            w[0] = o.slot as u64;
            w[1] = o.at;
            w[2] = u64::from(o.release);
            w[3] = u64::from(o.fresh);
            for (n, v) in o.values.into_iter().enumerate() {
                w[4 + n] = v.to_bits();
            }
            for (n, v) in w.into_iter().enumerate() {
                s.words[1 + i * WIDTH + n].store(v, Ordering::Relaxed);
            }
        }
        self.tail.store(tail.wrapping_add(1), Ordering::Release);
    }
    pub fn pop(&self) -> Option<Plan> {
        let head = self.head.load(Ordering::Relaxed);
        if head == self.tail.load(Ordering::Acquire) {
            return None;
        }
        let s = &self.slots[head % CAPACITY];
        let count = s.words[0].load(Ordering::Relaxed) as usize;
        let mut p = Plan {
            count,
            ..Plan::default()
        };
        for (i, o) in p.ops[..count].iter_mut().enumerate() {
            let w: [u64; WIDTH] =
                std::array::from_fn(|n| s.words[1 + i * WIDTH + n].load(Ordering::Relaxed));
            *o = Op {
                slot: w[0] as usize,
                at: w[1],
                release: w[2] != 0,
                fresh: w[3] != 0,
                values: std::array::from_fn(|n| f64::from_bits(w[4 + n])),
            };
        }
        self.head.store(head.wrapping_add(1), Ordering::Release);
        Some(p)
    }
}
pub(super) struct Shared {
    pub queue: Queue,
    pub state: AtomicU32,
    pub wake: AtomicU64,
    full: AtomicU64,
    invalid: AtomicU64,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Submit {
    Queued { heard: u8 },
    Held,
    Rejected(Error),
}
#[derive(Clone, Copy, Debug, Default)]
pub struct Stats {
    pub queue_full: u64,
    pub invalid: u64,
}
pub struct Control {
    shared: Arc<Shared>,
    _prepared: Arc<Prepared>,
    pub(super) model: Model,
    last: u64,
}
impl Control {
    #[allow(dead_code,reason="Shared browser preallocation pays the same graph, excluding already-paid shared noise")]
    pub fn retained_bytes_bound()->usize{std::mem::size_of::<Shared>()+std::mem::size_of::<Prepared>()+4*std::mem::size_of::<usize>()+Prepared::table_bytes_bound()}
    #[allow(dead_code,reason="Shared browser verifies the actual same retained Source graph")]
    pub fn retained_bytes(&self)->usize{std::mem::size_of::<Shared>()+std::mem::size_of::<Prepared>()+4*std::mem::size_of::<usize>()+self.retained_table_bytes()}

    pub fn new(noise: Arc<[f32]>) -> Result<(Self, Dsp), Error> {
        if noise.len() != 88200 || noise.iter().any(|v| !v.is_finite()) {
            return Err(Error::Invalid);
        }
        let prepared = Arc::new(Prepared::new(noise));
        let shared = Arc::new(Shared {
            queue: Queue::new(),
            state: AtomicU32::new(0),
            wake: AtomicU64::new(0),
            full: AtomicU64::new(0),
            invalid: AtomicU64::new(0),
        });
        let dsp = Dsp::new(shared.clone(), prepared.clone());
        Ok((
            Self {
                shared,
                _prepared: prepared,
                model: Model::default(),
                last: 0,
            },
            dsp,
        ))
    }
    pub fn set_state(&self, g: Gate) {
        let s = u32::from(g.running) | (u32::from(g.on) << 1);
        let old = self.shared.state.swap(s, Ordering::AcqRel);
        if old & RUN == 0 && s & RUN != 0 {
            self.shared.wake.fetch_add(1, Ordering::Release);
        }
    }
    pub fn begin_epoch(&mut self, _epoch: u64) {} // Source Sound retains these nodes.
    pub fn submit(&mut self, f: Frame<'_>, mut clock: impl FnMut() -> u64) -> Submit {
        if self.shared.state.load(Ordering::Acquire) & (RUN | ON) != (RUN | ON) {
            return Submit::Held;
        }
        let mut next = self.model;
        let mut p = match next.plan(f) {
            Ok(p) => p,
            Err(e) => {
                self.shared.invalid.fetch_add(1, Ordering::Relaxed);
                return Submit::Rejected(e);
            }
        };
        // Exclusive producer: after this check only the consumer can improve capacity.
        if !self.shared.queue.available() {
            self.shared.full.fetch_add(1, Ordering::Relaxed);
            return Submit::Rejected(Error::Full);
        }
        let mut last = self.last;
        for o in &mut p.ops[..p.count] {
            let at = clock();
            if at < last || at > 1u64 << 53 {
                self.shared.invalid.fetch_add(1, Ordering::Relaxed);
                return Submit::Rejected(Error::Clock);
            }
            o.at = at;
            last = at;
        }
        self.shared.queue.publish(p);
        self.model = next;
        self.last = last;
        Submit::Queued { heard: p.heard }
    }
    pub fn stats(&self) -> Stats {
        Stats {
            queue_full: self.shared.full.load(Ordering::Relaxed),
            invalid: self.shared.invalid.load(Ordering::Relaxed),
        }
    }
    pub fn retained_pcm_bytes(&self) -> usize {
        self._prepared.pcm_bytes()
    }
    pub fn retained_table_bytes(&self) -> usize {
        self._prepared.table_bytes()
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn atomic_whole_batches_wrap_and_cross_threads() {
        eprintln!(
            "rotor queue={} model={} plan={} dsp={}",
            std::mem::size_of::<Queue>(),
            std::mem::size_of::<Model>(),
            std::mem::size_of::<Plan>(),
            std::mem::size_of::<Dsp>()
        );
        let q = Queue::new();
        q.head.store(usize::MAX - 1, Ordering::Relaxed);
        q.tail.store(usize::MAX - 1, Ordering::Relaxed);
        for i in 0..CAPACITY {
            let mut p = Plan {
                count: OPS,
                ..Plan::default()
            };
            for o in &mut p.ops {
                o.at = i as u64;
            }
            q.publish(p);
        }
        assert!(!q.available());
        for i in 0..CAPACITY {
            assert_eq!(q.pop().unwrap().ops[3].at, i as u64);
        }
        assert!(q.pop().is_none());
        let q = Arc::new(Queue::new());
        let producer = q.clone();
        let thread = std::thread::spawn(move || {
            for i in 0..4000 {
                while !producer.available() {
                    std::thread::yield_now();
                }
                let mut p = Plan {
                    count: OPS,
                    ..Plan::default()
                };
                for o in &mut p.ops {
                    o.at = i;
                }
                producer.publish(p);
            }
        });
        for i in 0..4000 {
            let p = loop {
                if let Some(p) = q.pop() {
                    break p;
                }
                std::thread::yield_now();
            };
            assert_eq!(p.count, OPS);
            for o in p.ops {
                assert_eq!(o.at, i);
            }
        }
        thread.join().unwrap();
    }
}
