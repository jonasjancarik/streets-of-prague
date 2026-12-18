use super::{AUTOMATION, MAX_OPS, Packet, Plan, STATIC_SLOTS, WIDTH, dsp::Dsp, source};
use sop_app::persistence::radio_preferences::ResourceError;
use std::sync::{
    Arc,
    atomic::{AtomicBool, AtomicU8, AtomicU32, AtomicU64, AtomicUsize, Ordering},
};
use std::{marker::PhantomData, rc::Rc};
// An accelerated transit frame may enqueue six Warm synchronizations
// before the device drains its next quantum. Keep ordered, atomic plans
// for two such bursts plus the existing four command slots.
pub(super) const CAPACITY: usize = 16;
pub(super) const FREE: u8 = 0;
const RESERVED: u8 = 1;
const LIVE: u8 = 2;
const WORDS: usize = 1 + MAX_OPS * WIDTH;
struct Batch {
    words: [AtomicU64; WORDS],
}
pub(super) struct Queue {
    slots: [Batch; CAPACITY],
    head: AtomicUsize,
    tail: AtomicUsize,
}
impl Queue {
    pub(super) fn new() -> Self {
        Self {
            slots: std::array::from_fn(|_| Batch {
                words: std::array::from_fn(|_| AtomicU64::new(0)),
            }),
            head: AtomicUsize::new(0),
            tail: AtomicUsize::new(0),
        }
    }
    pub(super) fn len(&self) -> usize {
        self.tail
            .load(Ordering::Acquire)
            .wrapping_sub(self.head.load(Ordering::Acquire))
    }
    pub(super) fn publish(&self, p: Plan) {
        let tail = self.tail.load(Ordering::Relaxed);
        let slot = &self.slots[tail % CAPACITY];
        slot.words[0].store(p.count as u64, Ordering::Relaxed);
        for (i, w) in p.ops[..p.count].iter().enumerate() {
            for (j, &v) in w.iter().enumerate() {
                slot.words[1 + i * WIDTH + j].store(v, Ordering::Relaxed);
            }
        }
        self.tail.store(tail.wrapping_add(1), Ordering::Release);
    }
    pub fn pop(&self) -> Option<Plan> {
        let head = self.head.load(Ordering::Relaxed);
        if head == self.tail.load(Ordering::Acquire) {
            return None;
        }
        let slot = &self.slots[head % CAPACITY];
        let count = slot.words[0].load(Ordering::Relaxed) as usize;
        let mut p = Plan {
            count,
            ..Plan::default()
        };
        for (i, w) in p.ops[..count].iter_mut().enumerate() {
            *w = std::array::from_fn(|j| slot.words[1 + i * WIDTH + j].load(Ordering::Relaxed));
        }
        self.head.store(head.wrapping_add(1), Ordering::Release);
        Some(p)
    }
}
pub(super) struct Observation {
    pub state: AtomicU8,
    pub generation: AtomicU64,
    pub value: AtomicU32,
}
pub(super) struct Shared {
    pub queue: Queue,
    pub context: AtomicUsize,
    pub running: AtomicBool,
    pub frames: AtomicU64,
    reserved: AtomicUsize,
    pub automation: AtomicUsize,
    pub slots: [Observation; STATIC_SLOTS],
    full: AtomicU64,
    static_full: AtomicU64,
    automation_full: AtomicU64,
    pub retired: AtomicU64,
}
#[derive(Clone, Copy, Debug, Default)]
pub struct Stats {
    pub queue_full: u64,
    pub static_full: u64,
    pub automation_full: u64,
    pub retired: u64,
    pub pending_automation: usize,
}
pub struct Control {
    shared: Arc<Shared>,
    _noise: Arc<[f32]>,
    statics: [Option<source::StaticToken>; STATIC_SLOTS],
    _producer: PhantomData<Rc<()>>,
}
/// This is a flags-only observer, never a second numeric queue producer.
pub(in crate::audio) struct Link(Arc<Shared>);
impl Link {
    pub fn set_running(&self, running: bool) {
        self.0.running.store(running, Ordering::Release);
    }
    pub fn context(&self) -> usize {
        self.0.context.load(Ordering::Acquire)
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum InitError {
    InvalidNoise,
}
impl Control {
    #[cfg(test)]
    pub(super) fn fill_test_queue(&self) {
        for _ in 0..CAPACITY {
            self.shared.queue.publish(Plan::default());
        }
    }
    pub(super) fn link(&self) -> Link {
        Link(self.shared.clone())
    }
    #[cfg(test)]
    pub(super) fn noise_references(&self) -> usize {
        Arc::strong_count(&self._noise)
    }
    pub fn new(noise: Arc<[f32]>) -> Result<(Self, Dsp), InitError> {
        if noise.len() != 88200 || noise.iter().any(|v| !v.is_finite() || v.abs() > 1.) {
            return Err(InitError::InvalidNoise);
        }
        let shared = Arc::new(Shared {
            queue: Queue::new(),
            context: AtomicUsize::new(0),
            running: AtomicBool::new(false),
            frames: AtomicU64::new(0),
            reserved: AtomicUsize::new(0),
            automation: AtomicUsize::new(0),
            slots: std::array::from_fn(|_| Observation {
                state: AtomicU8::new(FREE),
                generation: AtomicU64::new(0),
                value: AtomicU32::new(1f32.to_bits()),
            }),
            full: AtomicU64::new(0),
            static_full: AtomicU64::new(0),
            automation_full: AtomicU64::new(0),
            retired: AtomicU64::new(0),
        });
        let dsp = Dsp::new(shared.clone(), noise.clone());
        Ok((
            Self {
                shared,
                _noise: noise,
                statics: [None; STATIC_SLOTS],
                _producer: PhantomData,
            },
            dsp,
        ))
    }
    pub fn bind_context(&self, context: usize) -> bool {
        context != 0
            && self
                .shared
                .context
                .compare_exchange(0, context, Ordering::AcqRel, Ordering::Acquire)
                .is_ok()
    }
    pub fn set_running(&self, running: bool) {
        self.shared.running.store(running, Ordering::Release);
    }
    pub fn begin_epoch(&mut self, _epoch: u64) {}
    pub fn effects<'a, E: source::Effects>(&'a mut self, host: &'a mut E) -> Adapter<'a, E> {
        Adapter {
            control: self,
            host,
        }
    }
    pub fn stats(&self) -> Stats {
        Stats {
            queue_full: self.shared.full.load(Ordering::Relaxed),
            static_full: self.shared.static_full.load(Ordering::Relaxed),
            automation_full: self.shared.automation_full.load(Ordering::Relaxed),
            retired: self.shared.retired.load(Ordering::Relaxed),
            pending_automation: self.shared.automation.load(Ordering::Acquire),
        }
    }
    pub(super) fn observe(&self, voice: source::StaticToken) -> Option<f32> {
        if voice.context() != self.shared.context.load(Ordering::Acquire) {
            return None;
        }
        let slot = self.statics.iter().position(|v| *v == Some(voice))?;
        let obs = &self.shared.slots[slot];
        if obs.state.load(Ordering::Acquire) == FREE {
            return None;
        }
        let generation = obs.generation.load(Ordering::Acquire);
        let value = obs.value.load(Ordering::Acquire);
        (generation == voice.generation() && obs.generation.load(Ordering::Acquire) == generation)
            .then(|| f32::from_bits(value))
    }
    fn reserve(&mut self, b: source::Budget) -> Result<Option<Lease>, ResourceError> {
        if b.effects == 0 {
            return Ok(None);
        }
        assert_ne!(
            self.shared.context.load(Ordering::Acquire),
            0,
            "bind source controller before audio effects"
        );
        if self.shared.queue.len() + self.shared.reserved.load(Ordering::Acquire) >= CAPACITY {
            self.shared.full.fetch_add(1, Ordering::Relaxed);
            return Err(ResourceError::Full);
        }
        self.shared.reserved.fetch_add(1, Ordering::AcqRel);
        let mut lease = Lease {
            shared: self.shared.clone(),
            plan: Plan::default(),
            slot: None,
            started: false,
            automation_reserved: 0,
            automation_used: 0,
            _producer: PhantomData,
        };
        // Source sync emits <=1 output target and <=2 stream targets. Capacity stays
        // reserved while future automation is retained inside the callback.
        if self
            .shared
            .automation
            .try_update(Ordering::AcqRel, Ordering::Acquire, |n| {
                (n + 3 <= AUTOMATION).then_some(n + 3)
            })
            .is_err()
        {
            self.shared.automation_full.fetch_add(1, Ordering::Relaxed);
            return Err(ResourceError::Full);
        }
        lease.automation_reserved = 3;
        if b.static_starts > 0 {
            for (i, s) in self.shared.slots.iter().enumerate() {
                if s.state
                    .compare_exchange(FREE, RESERVED, Ordering::AcqRel, Ordering::Acquire)
                    .is_ok()
                {
                    self.statics[i] = None;
                    s.value.store(1f32.to_bits(), Ordering::Release);
                    lease.slot = Some(i);
                    break;
                }
            }
            if lease.slot.is_none() {
                self.shared.static_full.fetch_add(1, Ordering::Relaxed);
                return Err(ResourceError::Full);
            }
        }
        Ok(Some(lease))
    }
}
pub struct Lease {
    shared: Arc<Shared>,
    plan: Plan,
    slot: Option<usize>,
    started: bool,
    automation_reserved: usize,
    automation_used: usize,
    _producer: PhantomData<Rc<()>>,
}
impl Lease {
    fn push(&mut self, w: Packet) {
        assert!(
            self.plan.count < MAX_OPS,
            "complete reserved batch exceeded"
        );
        self.plan.ops[self.plan.count] = w;
        self.plan.count += 1;
    }
}
impl Drop for Lease {
    fn drop(&mut self) {
        let publish = !std::thread::panicking() && self.plan.count > 0;
        if let Some(slot) = self.slot {
            if publish && self.started {
                self.shared.slots[slot].state.store(LIVE, Ordering::Release);
            } else {
                self.shared.slots[slot].state.store(FREE, Ordering::Release);
            }
        }
        let keep = if publish { self.automation_used } else { 0 };
        self.shared
            .automation
            .fetch_sub(self.automation_reserved - keep, Ordering::AcqRel);
        if publish {
            self.shared.queue.publish(self.plan);
        }
        self.shared.reserved.fetch_sub(1, Ordering::AcqRel);
    }
}
pub struct Permit<P> {
    host: P,
    audio: Option<Lease>,
}
pub struct Adapter<'a, E: source::Effects> {
    control: &'a mut Control,
    host: &'a mut E,
}
impl<E: source::Effects> source::Effects for Adapter<'_, E> {
    type Permit = Permit<E::Permit>;
    fn reserve(&mut self, b: source::Budget) -> Result<Self::Permit, ResourceError> {
        let audio = self.control.reserve(b)?;
        let host = self.host.reserve(b)?;
        Ok(Permit { host, audio })
    }
    fn clock(&mut self, p: &mut Self::Permit) -> source::ContextFrame {
        self.host.clock(&mut p.host)
    }
    fn random(&mut self, p: &mut Self::Permit) -> source::UnitRandom {
        self.host.random(&mut p.host)
    }
    fn save_intent(&mut self, p: &mut Self::Permit, on: bool) -> bool {
        self.host.save_intent(&mut p.host, on)
    }
    fn radio_intent(&mut self, p: &mut Self::Permit) -> bool {
        self.host.radio_intent(&mut p.host)
    }
    fn paused(&mut self, p: &mut Self::Permit, s: source::StreamToken) -> bool {
        self.host.paused(&mut p.host, s)
    }
    fn emit(&mut self, p: &mut Self::Permit, e: source::Effect) {
        use source::Effect as F;
        let context = self.control.shared.context.load(Ordering::Acquire);
        let lease = p.audio.as_mut().expect("audio action has complete lease");
        assert!(
            Arc::ptr_eq(&lease.shared, &self.control.shared),
            "foreign source effect permit"
        );
        let mut w = [0; WIDTH];
        match e {
            F::Open { stream } | F::Close { stream } => {
                assert_eq!(stream.context(), context);
                w[0] = if matches!(e, F::Open { .. }) { 1 } else { 2 };
                w[1] = context as u64;
                w[2] = stream.generation();
                w[3] = stream.index() as u64;
            }
            F::Output { at, level } => {
                w[0] = 3;
                w[1] = at.frames();
                w[2] = level.to_bits();
                lease.automation_used += 1;
            }
            F::StreamGain { stream, at, level } => {
                assert_eq!(stream.context(), context);
                w[0] = 4;
                w[1] = context as u64;
                w[2] = stream.generation();
                w[3] = stream.index() as u64;
                w[4] = at.frames();
                w[5] = level.to_bits();
                lease.automation_used += 1;
            }
            F::StaticStart { voice, at } => {
                assert_eq!(voice.context(), context);
                let slot = lease.slot.expect("new static was preflighted");
                assert!(!lease.started);
                lease.started = true;
                self.control.statics[slot] = Some(voice);
                let obs = &self.control.shared.slots[slot];
                obs.value.store(1f32.to_bits(), Ordering::Relaxed);
                obs.generation.store(voice.generation(), Ordering::Release);
                w[0] = 5;
                w[1] = slot as u64;
                w[2] = context as u64;
                w[3] = voice.generation();
                w[4] = at.frames();
            }
            F::StaticStop { voice, at } => {
                assert_eq!(voice.context(), context);
                let slot = self
                    .control
                    .statics
                    .iter()
                    .position(|v| *v == Some(voice))
                    .expect("current source static observation");
                let obs = &self.control.shared.slots[slot];
                let generation = obs.generation.load(Ordering::Acquire);
                let value = obs.value.load(Ordering::Acquire);
                assert_eq!(generation, voice.generation());
                assert_eq!(
                    obs.generation.load(Ordering::Acquire),
                    generation,
                    "static observation reused while source active"
                );
                w[0] = 6;
                w[1] = slot as u64;
                w[2] = context as u64;
                w[3] = voice.generation();
                w[4] = at.frames();
                w[5] = u64::from(value);
            }
            _ => {}
        }
        assert!(
            lease.automation_used <= lease.automation_reserved,
            "source target bound exceeded"
        );
        self.host.emit(&mut p.host, e);
        if w[0] != 0 {
            lease.push(w);
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn invalid_noise_rejected_before_retained_context_creation() {
        for n in [vec![0.; 88201], vec![f32::NAN; 88200], vec![1.01; 88200]] {
            assert!(matches!(
                Control::new(n.into()),
                Err(InitError::InvalidNoise)
            ));
        }
    }
    #[test]
    fn complete_numeric_batches_wrap_and_publish_across_threads() {
        let q = Queue::new();
        q.head.store(usize::MAX - 2, Ordering::Relaxed);
        q.tail.store(usize::MAX - 2, Ordering::Relaxed);
        for i in 0..CAPACITY {
            let mut p = Plan {
                count: MAX_OPS,
                ..Plan::default()
            };
            for w in &mut p.ops {
                w[0] = i as u64;
                w[7] = !(i as u64);
            }
            q.publish(p);
        }
        for i in 0..CAPACITY {
            let p = q.pop().unwrap();
            assert_eq!(p.count, MAX_OPS);
            for w in p.ops {
                assert_eq!(w[0], i as u64);
                assert_eq!(w[7], !(i as u64));
            }
        }
        assert!(q.pop().is_none());
        let q = Arc::new(Queue::new());
        let producer = q.clone();
        let thread = std::thread::spawn(move || {
            for i in 0..4000 {
                while producer.len() >= CAPACITY {
                    std::thread::yield_now();
                }
                let mut p = Plan {
                    count: MAX_OPS,
                    ..Plan::default()
                };
                for w in &mut p.ops {
                    w[0] = i;
                    w[7] = !i;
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
            assert_eq!(p.count, MAX_OPS);
            for w in p.ops {
                assert_eq!(w[0], i);
                assert_eq!(w[7], !i);
            }
        }
        thread.join().unwrap();
    }
}
