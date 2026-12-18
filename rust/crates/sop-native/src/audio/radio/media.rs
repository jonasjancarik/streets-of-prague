//! Private injected media lifecycle/handoff. No HTTP/decoder/Playing policy.
#[path = "media/icy.rs"]
pub(super) mod icy;
#[path = "media/ports.rs"]
pub(super) mod ports;
#[path = "media/ring.rs"]
mod ring;
#[cfg(test)]
#[path = "media/tests.rs"]
mod tests;
use super::{DecodedFrame, DecodedMedia, MediaKey, Plan, source, transport::{CAPACITY,Queue}};
use sop_app::persistence::radio_preferences::ResourceError;
use std::{
    cell::Cell,
    marker::PhantomData,
    rc::Rc,
    sync::{
        Arc,
        atomic::{AtomicBool, AtomicU8, AtomicU64, AtomicUsize, Ordering},
    },
};
const SLOTS: usize = 4;
const ENCODED: usize = 131_072;
const PCM: usize = 65_536;
const MAX_CHUNK: usize = 16_384;
const MAX_FRAMES: usize = 2_048;
const MEMORY_CAP: usize = 3 * 1024 * 1024;
const FREE: u8 = 0;
const RESERVED: u8 = 1;
const LIVE: u8 = 2;
const CLOSING: u8 = 3;
struct Slot {
    state: AtomicU8,
    context: AtomicUsize,
    generation: AtomicU64,
    index: AtomicU8,
    paused: AtomicBool,
    cancel: AtomicBool,
    worker_done: AtomicBool,
    retired_parts: AtomicU8,
    input_end: AtomicU8,
    wake: std::sync::Condvar,
    wait: std::sync::Mutex<()>,
    callback_done: AtomicBool,
    profile: AtomicU8,
    failed: AtomicBool,
    consumed: AtomicU64,
    source_assigned: AtomicBool,
    listeners: AtomicBool,
    connected: AtomicBool,
    encoded: ring::Ring<AtomicU8>,
    pcm: ring::Ring<AtomicU64>,
    notices: ring::Ring<AtomicU64>,
}
impl Slot {
    fn new() -> Self {
        Self {
            state: AtomicU8::new(FREE),
            context: AtomicUsize::new(0),
            generation: AtomicU64::new(0),
            index: AtomicU8::new(0),
            paused: AtomicBool::new(true),
            cancel: AtomicBool::new(false),
            worker_done: AtomicBool::new(false),
            retired_parts: AtomicU8::new(0),
            input_end: AtomicU8::new(0),
            wake: std::sync::Condvar::new(),
            wait: std::sync::Mutex::new(()),
            callback_done: AtomicBool::new(false),
            profile: AtomicU8::new(0),
            failed: AtomicBool::new(false),
            consumed: AtomicU64::new(0),
            source_assigned: AtomicBool::new(false),
            listeners: AtomicBool::new(false),
            connected: AtomicBool::new(false),
            encoded: ring::Ring::new(ENCODED),
            pcm: ring::Ring::new(PCM),
            notices: ring::Ring::new(4 * 8),
        }
    }
    fn key(&self) -> MediaKey {
        MediaKey {
            context: self.context.load(Ordering::Acquire),
            generation: self.generation.load(Ordering::Acquire),
            index: usize::from(self.index.load(Ordering::Acquire)),
        }
    }
    fn matches(&self, key: MediaKey) -> bool {
        self.key() == key && self.state.load(Ordering::Acquire) != FREE
    }
    fn reset(&self, key: MediaKey) {
        self.encoded.reset();
        self.pcm.reset();
        self.notices.reset();
        self.paused.store(true, Ordering::Relaxed);
        self.cancel.store(false, Ordering::Relaxed);
        self.worker_done.store(false, Ordering::Relaxed);
        self.retired_parts.store(0, Ordering::Relaxed);
        self.input_end.store(0, Ordering::Relaxed);
        self.callback_done.store(false, Ordering::Relaxed);
        self.profile.store(0, Ordering::Relaxed);
        self.failed.store(false, Ordering::Relaxed);
        self.consumed.store(0, Ordering::Relaxed);
        self.source_assigned.store(false, Ordering::Relaxed);
        self.listeners.store(false, Ordering::Relaxed);
        self.connected.store(false, Ordering::Relaxed);
        self.context.store(key.context, Ordering::Relaxed);
        self.index.store(key.index as u8, Ordering::Relaxed);
        self.generation.store(key.generation, Ordering::Release);
    }
}
struct Shared {
    slots: [Slot; SLOTS],
    queue: Queue,
    reserved: AtomicUsize,
    next_notice: AtomicU64,
    callback_alive: AtomicBool,
}
#[derive(Clone, Copy, Debug)]
pub struct Memory {
    pub ring_payload: usize,
    pub fixed_and_headers: usize,
    pub total: usize,
}
#[derive(Clone, Copy)]
struct Logical {
    token: source::StreamToken,
    slot: usize,
}
pub struct Owner {
    shared: Arc<Shared>,
    logical: [Option<Logical>; 2],
    taken: [bool; SLOTS],
    next_notice: u64,
    _producer: PhantomData<Rc<()>>,
}
pub struct Reader {
    shared: Arc<Shared>,
    routes: [Option<MediaKey>; SLOTS],
    pending: Option<(usize, MediaKey, usize)>,
    consumed: [u64; SLOTS],
    _consumer: PhantomData<Cell<()>>,
}
/// Retain this actual owner through callback shutdown. No per-frame cloning.
pub struct Retained(Arc<Shared>);
pub struct Worker {
    shared: Arc<Shared>,
    slot: usize,
    key: MediaKey,
    retired: bool,
    done_bit: u8,
    _worker: PhantomData<Cell<()>>,
}
#[derive(Clone)]
pub(super) struct Cancellation {
    shared: Arc<Shared>,
    slot: usize,
    key: MediaKey,
}
impl Cancellation {
    pub fn cancel(&self) {
        let s = &self.shared.slots[self.slot];
        if s.matches(self.key) {
            s.cancel.store(true, Ordering::Release);
            s.paused.store(true, Ordering::Release);
            s.wake.notify_all();
        }
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Push {
    Accepted,
    Full,
    Cancelled,
    Invalid,
    Unsupported,
    Generation,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u64)]
pub enum Kind {
    Profile = 1,
    PcmAvailable = 2,
    End = 3,
    Failure = 4,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Notice {
    pub sequence: u64,
    pub stream: MediaKey,
    pub kind: Kind,
    pub value: u64,
    slot: usize,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u64)]
pub enum Step {
    Connected = 1,
    Disconnected = 2,
    New = 10,
    Anonymous = 11,
    Source = 12,
    ErrorListener = 13,
    PlayingListener = 14,
    MapInsert = 15,
    Play = 16,
    PausedFalse = 17,
    PausedTrue = 18,
    Pause = 20,
    ClearSource = 21,
    CancelLoad = 22,
    MapRemove = 23,
}
impl Step {
    fn from(v: u64) -> Self {
        match v {
            1 => Self::Connected,
            2 => Self::Disconnected,
            10 => Self::New,
            11 => Self::Anonymous,
            12 => Self::Source,
            13 => Self::ErrorListener,
            14 => Self::PlayingListener,
            15 => Self::MapInsert,
            16 => Self::Play,
            17 => Self::PausedFalse,
            18 => Self::PausedTrue,
            20 => Self::Pause,
            21 => Self::ClearSource,
            22 => Self::CancelLoad,
            23 => Self::MapRemove,
            _ => unreachable!("private source media step"),
        }
    }
}
#[derive(Clone, Copy, Debug)]
pub struct Snapshot {
    pub paused: bool,
    pub source: Option<&'static str>,
    pub anonymous: bool,
    pub captured_listeners: bool,
    pub connected: bool,
    pub cancelled: bool,
}
fn record(lease: &mut Lease, step: Step, slot: usize, key: MediaKey) {
    assert!(
        lease.plan.count < super::MAX_OPS,
        "complete source media plan bound"
    );
    lease.plan.ops[lease.plan.count] = [
        step as u64,
        slot as u64,
        key.context as u64,
        key.generation,
        key.index as u64,
        0,
        0,
        0,
    ];
    lease.plan.count += 1;
}
impl Owner {
    pub fn snapshot(&self, key: MediaKey) -> Option<Snapshot> {
        let s = self.shared.slots.iter().find(|s| s.matches(key))?;
        Some(Snapshot {
            paused: s.paused.load(Ordering::Acquire),
            source: s
                .source_assigned
                .load(Ordering::Acquire)
                .then_some(source::STATIONS[key.index].url),
            anonymous: true,
            captured_listeners: s.listeners.load(Ordering::Acquire),
            connected: s.connected.load(Ordering::Acquire),
            cancelled: s.cancel.load(Ordering::Acquire),
        })
    }
    pub fn new() -> Result<(Self, Reader, Retained), ResourceError> {
        let memory = Self::memory();
        if memory.total > MEMORY_CAP {
            return Err(ResourceError::Bytes);
        }
        let shared = Arc::new(Shared {
            slots: std::array::from_fn(|_| Slot::new()),
            queue: Queue::new(),
            reserved: AtomicUsize::new(0),
            next_notice: AtomicU64::new(1),
            callback_alive: AtomicBool::new(true),
        });
        Ok((
            Self {
                shared: shared.clone(),
                logical: [None; 2],
                taken: [false; SLOTS],
                next_notice: 1,
                _producer: PhantomData,
            },
            Reader {
                shared: shared.clone(),
                routes: [None; SLOTS],
                pending: None,
                consumed: [0; SLOTS],
                _consumer: PhantomData,
            },
            Retained(shared),
        ))
    }
    /// Actual callback-consumed frames, published at connection-poll cadence.
    /// Queueing/decode readiness alone never reports Playing.
    pub fn playback(&self) -> impl Iterator<Item = (source::StreamToken, u64)> + '_ {
        self.logical
            .iter()
            .flatten()
            .filter(|l| !self.shared.slots[l.slot].failed.load(Ordering::Acquire))
            .map(|l| {
                (
                    l.token,
                    self.shared.slots[l.slot].consumed.load(Ordering::Acquire),
                )
            })
    }
    pub fn pcm_bytes() -> usize {
        SLOTS * PCM * 8
    }
    /// Actual native media failure. Later source play() requests remain rejected
    /// for this generation, as a failed media resource does, until source reopen.
    pub fn failed(&mut self, token: source::StreamToken) {
        if let Some(l) = self.logical.iter().flatten().find(|l| l.token == token) {
            let s = &self.shared.slots[l.slot];
            s.failed.store(true, Ordering::Release);
            s.paused.store(true, Ordering::Release);
        }
    }
    pub fn memory() -> Memory {
        let ring_payload = SLOTS * (ENCODED + PCM * 8);
        // Box data allocations, Shared layout, x64 Arc strong/weak header, all fixed
        // live handles, and one complete preflight lease/local batch scratch.
        let fixed_and_headers = 3 * std::mem::size_of::<Shared>()
            + SLOTS * 4 * 8 * 8
            + 4 * std::mem::size_of::<usize>()
            + std::mem::size_of::<Self>()
            + std::mem::size_of::<Reader>()
            + std::mem::size_of::<Retained>()
            + SLOTS
                * (3 * std::mem::size_of::<Worker>() + std::mem::size_of::<ports::DecoderPorts>())
            + 4 * std::mem::size_of::<Lease>()
            + 2 * std::mem::size_of::<Plan>()
            + SLOTS * (MAX_FRAMES * 8 + MAX_CHUNK);
        Memory {
            ring_payload,
            fixed_and_headers,
            total: ring_payload + fixed_and_headers,
        }
    }
    pub fn reap(&mut self) -> usize {
        let mut n = 0;
        for (i, s) in self.shared.slots.iter().enumerate() {
            if s.state.load(Ordering::Acquire) == CLOSING
                && s.worker_done.load(Ordering::Acquire)
                && s.callback_done.load(Ordering::Acquire)
                && s.notices.len() == 0
            {
                s.state.store(FREE, Ordering::Release);
                self.taken[i] = false;
                n += 1;
            }
        }
        n
    }
    pub fn worker(&mut self, token: source::StreamToken) -> Option<Worker> {
        let l = self.logical.iter().flatten().find(|l| l.token == token)?;
        if self.taken[l.slot] {
            return None;
        }
        self.taken[l.slot] = true;
        Some(Worker {
            shared: self.shared.clone(),
            slot: l.slot,
            key: token.into(),
            retired: false,
            done_bit: 7,
            _worker: PhantomData,
        })
    }
    pub fn peek_notice(&self) -> Option<Notice> {
        for (slot, s) in self.shared.slots.iter().enumerate() {
            if s.notices.look(0) == Some(self.next_notice) {
                let v: [u64; 8] =
                    std::array::from_fn(|i| s.notices.look(i).expect("whole published notice"));
                return Some(Notice {
                    sequence: v[0],
                    stream: MediaKey {
                        context: v[1] as usize,
                        generation: v[2],
                        index: v[3] as usize,
                    },
                    kind: match v[4] {
                        1 => Kind::Profile,
                        2 => Kind::PcmAvailable,
                        3 => Kind::End,
                        4 => Kind::Failure,
                        _ => unreachable!("private notice kind"),
                    },
                    value: v[5],
                    slot,
                });
            }
        }
        None
    }
    pub fn current(&self, n: Notice) -> bool {
        self.logical
            .iter()
            .flatten()
            .any(|l| MediaKey::from(l.token) == n.stream)
    }
    pub fn acknowledge(&mut self, n: Notice) {
        assert_eq!(
            self.peek_notice(),
            Some(n),
            "notice must remain pending until successful delivery or explicit stale retirement"
        );
        let mut words = [0; 8];
        assert_eq!(self.shared.slots[n.slot].notices.pop_into(&mut words), 8);
        self.next_notice = self
            .next_notice
            .checked_add(1)
            .expect("validated notice generation");
    }
    pub fn effects<'a, E: source::Effects>(&'a mut self, host: &'a mut E) -> Adapter<'a, E> {
        Adapter { owner: self, host }
    }
    fn reserve(&mut self, b: source::Budget) -> Result<Option<Lease>, ResourceError> {
        if b.effects == 0 {
            return Ok(None);
        }
        self.reap();
        if (b.opens > 0 && !self.shared.callback_alive.load(Ordering::Acquire))
            || self.shared.queue.len() + self.shared.reserved.load(Ordering::Acquire) >= CAPACITY
        {
            return Err(ResourceError::Full);
        }
        let slot = if b.opens > 0 {
            let i = self
                .shared
                .slots
                .iter()
                .position(|s| s.state.load(Ordering::Acquire) == FREE)
                .ok_or(ResourceError::Full)?;
            self.shared.slots[i]
                .state
                .store(RESERVED, Ordering::Release);
            Some(i)
        } else {
            None
        };
        self.shared.reserved.fetch_add(1, Ordering::AcqRel);
        Ok(Some(Lease {
            shared: self.shared.clone(),
            slot,
            opened: false,
            plan: Plan::default(),
            _producer: PhantomData,
        }))
    }
}
struct Lease {
    shared: Arc<Shared>,
    slot: Option<usize>,
    opened: bool,
    plan: Plan,
    _producer: PhantomData<Rc<()>>,
}
impl Drop for Lease {
    fn drop(&mut self) {
        let publish = !std::thread::panicking() && self.plan.count > 0;
        if let Some(i) = self.slot
            && !self.opened
        {
            self.shared.slots[i].state.store(FREE, Ordering::Release);
        }
        if publish {
            self.shared.queue.publish(self.plan);
        }
        self.shared.reserved.fetch_sub(1, Ordering::AcqRel);
    }
}
pub struct Permit<P> {
    host: P,
    media: Option<Lease>,
}
pub struct Adapter<'a, E> {
    owner: &'a mut Owner,
    host: &'a mut E,
}
impl<E: source::Effects> source::Effects for Adapter<'_, E> {
    type Permit = Permit<E::Permit>;
    fn reserve(&mut self, b: source::Budget) -> Result<Self::Permit, ResourceError> {
        let media = self.owner.reserve(b)?;
        let host = self.host.reserve(b)?;
        Ok(Permit { host, media })
    }
    fn clock(&mut self, p: &mut Self::Permit) -> source::ContextFrame {
        self.host.clock(&mut p.host)
    }
    fn random(&mut self, p: &mut Self::Permit) -> source::UnitRandom {
        self.host.random(&mut p.host)
    }
    fn save_intent(&mut self, p: &mut Self::Permit, v: bool) -> bool {
        self.host.save_intent(&mut p.host, v)
    }
    fn radio_intent(&mut self, p: &mut Self::Permit) -> bool {
        self.host.radio_intent(&mut p.host)
    }
    fn paused(&mut self, p: &mut Self::Permit, t: source::StreamToken) -> bool {
        let l = self
            .owner
            .logical
            .iter()
            .flatten()
            .find(|l| l.token == t)
            .expect("source current media");
        let paused = self.owner.shared.slots[l.slot]
            .paused
            .load(Ordering::Acquire);
        record(
            p.media.as_mut().expect("reserved media query"),
            if paused {
                Step::PausedTrue
            } else {
                Step::PausedFalse
            },
            l.slot,
            t.into(),
        );
        paused
    }
    fn emit(&mut self, p: &mut Self::Permit, e: source::Effect) {
        use source::Effect as E;
        let lease = p.media.as_mut().expect("reserved source media action");
        assert!(Arc::ptr_eq(&lease.shared, &self.owner.shared));
        match e {
            E::Open { stream } => {
                let slot = lease.slot.expect("whole open was reserved");
                assert!(!lease.opened);
                let key = MediaKey::from(stream);
                let s = &self.owner.shared.slots[slot];
                s.reset(key);
                record(lease, Step::New, slot, key);
                record(lease, Step::Anonymous, slot, key);
                s.source_assigned.store(true, Ordering::Release);
                record(lease, Step::Source, slot, key);
                s.listeners.store(true, Ordering::Release);
                record(lease, Step::ErrorListener, slot, key);
                record(lease, Step::PlayingListener, slot, key);
                s.connected.store(true, Ordering::Release);
                record(lease, Step::Connected, slot, key);
                let entry = self
                    .owner
                    .logical
                    .iter_mut()
                    .find(|l| l.is_none())
                    .expect("two logical source streams");
                *entry = Some(Logical {
                    token: stream,
                    slot,
                });
                lease.opened = true;
                self.owner.shared.slots[slot]
                    .state
                    .store(LIVE, Ordering::Release);
                record(lease, Step::MapInsert, slot, key);
            }
            E::Close { stream } => {
                let i = self
                    .owner
                    .logical
                    .iter()
                    .position(|l| l.is_some_and(|l| l.token == stream))
                    .expect("actual source close");
                let l = self.owner.logical[i].take().unwrap();
                let s = &self.owner.shared.slots[l.slot];
                let key = MediaKey::from(stream);
                s.paused.store(true, Ordering::Release);
                record(lease, Step::Pause, l.slot, key);
                s.source_assigned.store(false, Ordering::Release);
                record(lease, Step::ClearSource, l.slot, key);
                s.cancel.store(true, Ordering::Release);
                s.wake.notify_all();
                record(lease, Step::CancelLoad, l.slot, key);
                s.connected.store(false, Ordering::Release);
                record(lease, Step::Disconnected, l.slot, key);
                self.owner.logical[i..].rotate_left(1);
                self.owner.logical[1] = None;
                record(lease, Step::MapRemove, l.slot, key);
                s.state.store(CLOSING, Ordering::Release);
                if !self.owner.taken[l.slot] {
                    s.worker_done.store(true, Ordering::Release);
                }
            }
            E::Play { stream } => {
                let l = self
                    .owner
                    .logical
                    .iter()
                    .flatten()
                    .find(|l| l.token == stream)
                    .expect("actual source play");
                let slot = &self.owner.shared.slots[l.slot];
                slot.paused
                    .store(slot.failed.load(Ordering::Acquire), Ordering::Release);
                record(lease, Step::Play, l.slot, stream.into());
            }
            _ => {}
        }
        self.host.emit(&mut p.host, e);
    }
}
impl Reader {
    /// Connection metadata only: call even when audio is held or has no streams.
    /// This acknowledges disconnection without advancing clock/PCM/filter time.
    pub fn poll(&mut self) {
        self.poll_with(|_, _| {});
    }
    pub fn poll_with(&mut self, mut observe: impl FnMut(Step, MediaKey)) {
        self.pending = None;
        for (i, route) in self.routes.iter().enumerate() {
            if route.is_some_and(|key| self.shared.slots[i].matches(key)) {
                self.shared.slots[i]
                    .consumed
                    .store(self.consumed[i], Ordering::Release);
            }
        }
        for _ in 0..CAPACITY {
            let Some(p) = self.shared.queue.pop() else {
                break;
            };
            for op in &p.ops[..p.count] {
                let i = op[1] as usize;
                let key = MediaKey {
                    context: op[2] as usize,
                    generation: op[3],
                    index: op[4] as usize,
                };
                match op[0] {
                    1 => {
                        assert!(self.routes[i].is_none());
                        self.consumed[i] = 0;
                        self.routes[i] = Some(key);
                    }
                    2 => {
                        assert_eq!(self.routes[i], Some(key));
                        self.routes[i] = None;
                        self.shared.slots[i]
                            .callback_done
                            .store(true, Ordering::Release);
                    }
                    _ => {}
                }
                observe(Step::from(op[0]), key);
            }
        }
    }
}
impl DecodedMedia for Reader {
    fn poll(&mut self) {
        Reader::poll(self);
    }
    fn peek(&mut self, key: MediaKey) -> DecodedFrame {
        self.pending = None;
        let Some(i) = self.routes.iter().position(|k| *k == Some(key)) else {
            return DecodedFrame::Unavailable {
                stream: key,
                sample_rate: 44100,
                channels: 0,
            };
        };
        let s = &self.shared.slots[i];
        let ch = s.profile.load(Ordering::Acquire);
        if s.matches(key)
            && !s.paused.load(Ordering::Acquire)
            && matches!(ch, 1 | 2)
            && let Some((h, v)) = s.pcm.peek()
        {
            self.pending = Some((i, key, h));
            return DecodedFrame::Pcm {
                stream: key,
                sample_rate: 44100,
                channels: ch,
                samples: [f32::from_bits(v as u32), f32::from_bits((v >> 32) as u32)],
            };
        }
        DecodedFrame::Unavailable {
            stream: key,
            sample_rate: 44100,
            channels: ch,
        }
    }
    fn consume(&mut self, key: MediaKey) {
        if let Some((i, k, h)) = self.pending.take()
            && k == key
            && self.shared.slots[i].matches(key)
        {
            assert!(self.shared.slots[i].pcm.consume(h), "unique PCM consumer");
            self.consumed[i] = self.consumed[i].saturating_add(1);
        }
    }
}
impl Drop for Reader {
    fn drop(&mut self) {
        self.shared.callback_alive.store(false, Ordering::Release);
        for s in &self.shared.slots {
            s.callback_done.store(true, Ordering::Release);
        }
    }
}
impl Drop for Owner {
    fn drop(&mut self) {
        for s in &self.shared.slots {
            s.paused.store(true, Ordering::Release);
            s.cancel.store(true, Ordering::Release);
            s.wake.notify_all();
        }
    }
}
impl Worker {
    pub fn cancellation(&self) -> Cancellation {
        Cancellation {
            shared: self.shared.clone(),
            slot: self.slot,
            key: self.key,
        }
    }
    fn active(&self) -> bool {
        !self.retired
            && self.shared.slots[self.slot].matches(self.key)
            && !self.shared.slots[self.slot].cancel.load(Ordering::Acquire)
    }
    pub fn cancelled(&self) -> bool {
        !self.active()
    }
    pub fn encoded(&mut self, data: &[u8]) -> Push {
        if !self.active() {
            return Push::Cancelled;
        }
        if data.len() > MAX_CHUNK {
            return Push::Invalid;
        }
        if self.shared.slots[self.slot].encoded.push(data) {
            Push::Accepted
        } else {
            Push::Full
        }
    }
    /// Zero means temporarily empty, never a fabricated EOF. A future blocking
    /// Read adapter must wait for data/real EOF/cancellation outside callback.
    pub fn read_encoded(&mut self, out: &mut [u8]) -> Result<usize, Push> {
        if !self.active() {
            return Err(Push::Cancelled);
        }
        if out.len() > MAX_CHUNK {
            return Err(Push::Invalid);
        }
        Ok(self.shared.slots[self.slot].encoded.pop_into(out))
    }
    pub fn profile(&mut self, rate: u32, channels: u8) -> Push {
        if !self.active() {
            return Push::Cancelled;
        }
        if rate != 44100 || !matches!(channels, 1 | 2) {
            return Push::Unsupported;
        }
        let s = &self.shared.slots[self.slot];
        let old = s.profile.load(Ordering::Acquire);
        if old != 0 && old != channels {
            return Push::Unsupported;
        }
        let words = match self.prepare_notice(Kind::Profile, u64::from(channels)) {
            Ok(words) => words,
            Err(e) => return e,
        };
        // A published Profile notice must observe already-published metadata,
        // including when the main consumer races this unique worker.
        s.profile.store(channels, Ordering::Release);
        self.publish_notice(words);
        Push::Accepted
    }
    pub fn pcm(&mut self, frames: &[[f32; 2]]) -> Push {
        if !self.active() {
            return Push::Cancelled;
        }
        let s = &self.shared.slots[self.slot];
        let channels = s.profile.load(Ordering::Acquire);
        if channels == 0 {
            return Push::Unsupported;
        }
        if frames.len() > MAX_FRAMES
            || frames.iter().any(|f| {
                f[..usize::from(channels)]
                    .iter()
                    .any(|v| !v.is_finite() || v.abs() > 16.)
            })
        {
            return Push::Invalid;
        }
        if s.pcm.free() < frames.len() {
            return Push::Full;
        }
        let mut packed = [0; MAX_FRAMES];
        for (p, f) in packed.iter_mut().zip(frames) {
            *p = u64::from(f[0].to_bits())
                | (u64::from(if channels == 1 { f[0] } else { f[1] }.to_bits()) << 32);
        }
        assert!(s.pcm.push(&packed[..frames.len()]));
        Push::Accepted
    }
    /// Informational worker notices only. No implicit Source MediaEvent conversion.
    pub fn notice(&mut self, kind: Kind, value: u64) -> Push {
        let words = match self.prepare_notice(kind, value) {
            Ok(words) => words,
            Err(e) => return e,
        };
        self.publish_notice(words);
        Push::Accepted
    }
    fn prepare_notice(&self, kind: Kind, value: u64) -> Result<[u64; 8], Push> {
        if !self.active() {
            return Err(Push::Cancelled);
        }
        let q = &self.shared.slots[self.slot].notices;
        if q.free() < 8 {
            return Err(Push::Full);
        }
        let Ok(seq) =
            self.shared
                .next_notice
                .try_update(Ordering::Relaxed, Ordering::Relaxed, |v| {
                    (v < u64::MAX - 1).then(|| v + 1)
                })
        else {
            return Err(Push::Generation);
        };
        Ok([
            seq,
            self.key.context as u64,
            self.key.generation,
            self.key.index as u64,
            kind as u64,
            value,
            0,
            0,
        ])
    }
    fn publish_notice(&self, words: [u64; 8]) {
        // No user callback, fallible operation or cancellation early return
        // after claiming global sequence: no unpublished ticket can strand it.
        assert!(self.shared.slots[self.slot].notices.push(&words));
    }
    pub fn retire(&mut self) {
        if !self.retired {
            self.retired = true;
            if self.shared.slots[self.slot].matches(self.key) {
                let s = &self.shared.slots[self.slot];
                if s.retired_parts.fetch_or(self.done_bit, Ordering::AcqRel) | self.done_bit == 7 {
                    s.worker_done.store(true, Ordering::Release);
                }
                s.wake.notify_all();
            }
        }
    }
}
impl Drop for Worker {
    fn drop(&mut self) {
        self.retire();
    }
}
