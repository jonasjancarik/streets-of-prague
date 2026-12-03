//! Safe bounded SPSC handoff and fixed recorded-sound voices. No unsafe code,
//! locks, allocation or clip ownership changes occur in the sample callback.
use super::Clip;
use sop_app::sound::{
    self, DoorSpatial, EventStamp, FootfallInput, FootfallPicker, Gate, NotPlayed, Recipe, SampleId,
};
use std::sync::{
    Arc,
    atomic::{AtomicBool, AtomicU32, AtomicU64, AtomicUsize, Ordering},
};
pub const DOOR: usize = 6;
pub const FEET: usize = 4;
pub const CAPACITY: usize = 64;
const VOICES: usize = 16;
const BLOCK: usize = 128;
const RATE: f64 = 44_100.0;

#[derive(Clone, Copy)]
struct Packet {
    generation: u64,
    recipe: Recipe,
    send: f64,
}
struct Slot {
    words: [AtomicU64; 9],
}
struct Queue {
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
    fn push(&self, p: Packet) -> bool {
        let tail = self.tail.load(Ordering::Relaxed);
        if tail.wrapping_sub(self.head.load(Ordering::Acquire)) >= CAPACITY {
            return false;
        }
        let r = p.recipe;
        let flags = u64::from(r.sample == SampleId::Footfalls)
            | (u64::from(r.pan.is_some()) << 8)
            | (u64::from(r.lowpass.is_some()) << 9);
        let data = [
            p.generation,
            flags,
            r.offset.to_bits(),
            r.duration.to_bits(),
            r.rate.to_bits(),
            r.gain.to_bits(),
            r.pan.unwrap_or(0.0).to_bits(),
            r.lowpass.unwrap_or(0.0).to_bits(),
            p.send.to_bits(),
        ];
        for (dst, value) in self.slots[tail % CAPACITY].words.iter().zip(data) {
            dst.store(value, Ordering::Relaxed);
        }
        self.tail.store(tail.wrapping_add(1), Ordering::Release);
        true
    }
    fn pop(&self) -> Option<Packet> {
        let head = self.head.load(Ordering::Relaxed);
        if head == self.tail.load(Ordering::Acquire) {
            return None;
        }
        let w = self.slots[head % CAPACITY]
            .words
            .each_ref()
            .map(|w| w.load(Ordering::Relaxed));
        self.head.store(head.wrapping_add(1), Ordering::Release);
        Some(Packet {
            generation: w[0],
            send: f64::from_bits(w[8]),
            recipe: Recipe {
                sample: if w[1] & 1 == 0 {
                    SampleId::Door
                } else {
                    SampleId::Footfalls
                },
                offset: f64::from_bits(w[2]),
                duration: f64::from_bits(w[3]),
                rate: f64::from_bits(w[4]),
                gain: f64::from_bits(w[5]),
                pan: (w[1] & 256 != 0).then(|| f64::from_bits(w[6])),
                lowpass: (w[1] & 512 != 0).then(|| f64::from_bits(w[7])),
                q_db: 0.7,
            },
        })
    }
}
pub(super) struct Shared {
    queue: Queue,
    generation: AtomicU64,
    running: AtomicBool,
    playing: AtomicBool,
    on: AtomicBool,
    paused: AtomicBool,
    active: AtomicBool,
    quiet: AtomicBool,
    bangs: AtomicU32,
    city: AtomicU32,
    anc: AtomicBool,
    full: AtomicU64,
    voice_full: AtomicU64,
    stale: AtomicU64,
    duplicate: AtomicU64,
    unready: AtomicU64,
    lifecycle_drop: AtomicU64,
}
impl Shared {
    fn new() -> Self {
        Self {
            queue: Queue::new(),
            generation: AtomicU64::new(1),
            running: AtomicBool::new(false),
            playing: AtomicBool::new(false),
            on: AtomicBool::new(true),
            paused: AtomicBool::new(false),
            active: AtomicBool::new(false),
            quiet: AtomicBool::new(false),
            bangs: AtomicU32::new(1.0f32.to_bits()),
            city: AtomicU32::new(1.0f32.to_bits()),
            anc: AtomicBool::new(false),
            full: AtomicU64::new(0),
            voice_full: AtomicU64::new(0),
            stale: AtomicU64::new(0),
            duplicate: AtomicU64::new(0),
            unready: AtomicU64::new(0),
            lifecycle_drop: AtomicU64::new(0),
        }
    }
    fn reconcile(&self) {
        let active = self.running.load(Ordering::Relaxed)
            && self.playing.load(Ordering::Relaxed)
            && self.on.load(Ordering::Relaxed)
            && !self.paused.load(Ordering::Relaxed);
        self.active.store(active, Ordering::Release);
    }
}
#[derive(Clone, Copy, Debug)]
pub enum Submit {
    Queued(Recipe),
    Dropped(NotPlayed),
    Duplicate,
    StaleEpoch,
    Full,
}
#[derive(Clone, Copy, Debug, Default)]
pub struct Stats {
    pub queue_full: u64,
    pub voice_full: u64,
    pub stale: u64,
    pub duplicate: u64,
    pub unready: u64,
    pub lifecycle_drop: u64,
}
/// Single event-thread producer; not Clone. Callback owns the only consumer.
pub struct OneShots {
    pub(super) shared: Arc<Shared>,
    epoch: u64,
    last: Option<u64>,
    door: Option<f64>,
    feet: Option<f64>,
    feet_mono: bool,
    picker: FootfallPicker,
    mix: Option<Arc<super::mixer::Shared>>,
}
impl OneShots {
    #[cfg(test)]
    pub(super) fn last_step(&self) -> i32 {
        self.picker.last_step
    }
    pub fn new(clips: &[Clip]) -> Self {
        let duration = |i: usize| {
            clips
                .get(i)
                .filter(|c| c.ready())
                .map(|c| c.samples.len() as f64 / f64::from(c.rate))
        };
        Self {
            shared: Arc::new(Shared::new()),
            epoch: 0,
            last: None,
            door: duration(DOOR),
            feet: duration(FEET).filter(|s| *s >= 1.75),
            feet_mono: clips.get(FEET).is_some_and(|c| c.channels == 1),
            picker: FootfallPicker::default(),
            mix: None,
        }
    }
    pub(super) fn attach_mix(&mut self, mix: Arc<super::mixer::Shared>) {
        self.mix = Some(mix);
    }
    pub fn ready(&self) -> (bool, bool) {
        (self.door.is_some(), self.feet.is_some())
    }
    pub fn reflections_ready(&self) -> bool {
        self.feet.is_some() && self.feet_mono
    }
    pub fn set_state(&self, gate: Gate, paused: bool, quiet: bool) {
        self.shared.running.store(gate.running, Ordering::Relaxed);
        self.shared.playing.store(gate.playing, Ordering::Relaxed);
        self.shared.on.store(gate.on, Ordering::Relaxed);
        self.shared.paused.store(paused, Ordering::Relaxed);
        self.shared.quiet.store(quiet, Ordering::Relaxed);
        self.shared.reconcile();
    }
    pub fn set_paused(&self, paused: bool) {
        self.shared.paused.store(paused, Ordering::Relaxed);
        self.shared.reconcile();
    }
    pub fn begin_epoch(&mut self, epoch: u64) {
        if epoch != self.epoch {
            self.epoch = epoch;
            self.last = None;
            self.picker = FootfallPicker::default();
            self.shared.generation.fetch_add(1, Ordering::Release);
        }
    }
    pub fn set_bus_volumes(&self, bangs: f32, city: f32, anc: bool) -> bool {
        if !bangs.is_finite()
            || !city.is_finite()
            || !(0.0..=2.0).contains(&bangs)
            || !(0.0..=2.0).contains(&city)
        {
            return false;
        }
        if self
            .mix
            .as_ref()
            .is_some_and(|mix| mix.bangs_city(bangs, city, anc) != super::mixer::Submit::Queued)
        {
            return false;
        }
        self.shared.bangs.store(bangs.to_bits(), Ordering::Relaxed);
        self.shared.city.store(city.to_bits(), Ordering::Relaxed);
        self.shared.anc.store(anc, Ordering::Relaxed);
        true
    }
    fn stamp(&mut self, s: EventStamp) -> Result<(), Submit> {
        if s.epoch != self.epoch {
            self.shared.stale.fetch_add(1, Ordering::Relaxed);
            return Err(Submit::StaleEpoch);
        }
        if self.last.is_some_and(|last| s.sequence <= last) {
            self.shared.duplicate.fetch_add(1, Ordering::Relaxed);
            return Err(Submit::Duplicate);
        }
        self.last = Some(s.sequence);
        Ok(())
    }
    fn gate(&self) -> Gate {
        Gate {
            running: self.shared.active.load(Ordering::Acquire),
            on: true,
            playing: true,
        }
    }
    fn enqueue(&self, recipe: Result<Recipe, NotPlayed>, send: f64) -> Submit {
        match recipe {
            Err(e) => {
                if matches!(
                    e,
                    NotPlayed::NotReady
                        | NotPlayed::MissingFooting
                        | NotPlayed::MissingShelter
                        | NotPlayed::ReflectionsNotReady
                ) {
                    self.shared.unready.fetch_add(1, Ordering::Relaxed);
                }
                Submit::Dropped(e)
            }
            Ok(recipe) => {
                if !recipe.offset.is_finite()
                    || recipe.offset < 0.0
                    || !recipe.duration.is_finite()
                    || !(0.0..=30.0).contains(&recipe.duration)
                    || recipe.duration == 0.0
                    || !recipe.rate.is_finite()
                    || !(0.0..=8.0).contains(&recipe.rate)
                    || recipe.rate == 0.0
                    || !recipe.gain.is_finite()
                    || !(0.0..=8.0).contains(&recipe.gain)
                    || recipe
                        .pan
                        .is_some_and(|p| !p.is_finite() || !(-1.0..=1.0).contains(&p))
                    || recipe
                        .lowpass
                        .is_some_and(|f| !f.is_finite() || !(0.0..=RATE / 2.0).contains(&f))
                    || recipe.q_db != 0.7
                {
                    return Submit::Dropped(NotPlayed::Invalid);
                }
                if self.shared.queue.push(Packet {
                    generation: self.shared.generation.load(Ordering::Acquire),
                    recipe,
                    send,
                }) {
                    Submit::Queued(recipe)
                } else {
                    self.shared.full.fetch_add(1, Ordering::Relaxed);
                    Submit::Full
                }
            }
        }
    }
    pub fn door(
        &mut self,
        stamp: EventStamp,
        spatial: DoorSpatial,
        random: impl FnMut() -> f64,
    ) -> Submit {
        if let Err(e) = self.stamp(stamp) {
            return e;
        }
        self.enqueue(
            sound::door_recipe(self.gate(), self.door, spatial, random),
            0.0,
        )
    }
    pub fn footfall(
        &mut self,
        stamp: EventStamp,
        mut input: FootfallInput,
        random: impl FnMut() -> f64,
    ) -> Submit {
        if let Err(e) = self.stamp(stamp) {
            return e;
        }
        input.reflections_ready &= self.reflections_ready();
        // Source Sound.update clamps its actual shelter latch to [0,1].
        // Require that admitted latch, rather than feeding unbounded DSP gains.
        if input
            .shelter
            .is_some_and(|s| s.is_finite() && !(0.0..=1.0).contains(&s))
        {
            return self.enqueue(Err(NotPlayed::Invalid), 0.0);
        }
        let recipe = self.picker.recipe(self.gate(), self.feet, input, random);
        self.enqueue(recipe, input.shelter.filter(|s| *s > 0.01).unwrap_or(0.0))
    }
    pub fn stats(&self) -> Stats {
        let s = &self.shared;
        Stats {
            queue_full: s.full.load(Ordering::Relaxed),
            voice_full: s.voice_full.load(Ordering::Relaxed),
            stale: s.stale.load(Ordering::Relaxed),
            duplicate: s.duplicate.load(Ordering::Relaxed),
            unready: s.unready.load(Ordering::Relaxed),
            lifecycle_drop: s.lifecycle_drop.load(Ordering::Relaxed),
        }
    }
}

#[derive(Clone, Copy, Default)]
pub(super) struct Filter {
    b: [f64; 3],
    a: [f64; 2],
    z: [f64; 2],
}
impl Filter {
    pub(super) fn lowpass(hz: f64, q_db: f64) -> Self {
        // Web Audio low/highpass interpret Q in decibels, not linear Q.
        // https://www.w3.org/TR/webaudio/#filters-characteristics
        let w = 2.0 * std::f64::consts::PI * hz.clamp(0.0, RATE / 2.0) / RATE;
        let alpha = w.sin() / (2.0 * 10.0f64.powf(q_db / 20.0));
        let a0 = 1.0 + alpha;
        let b = (1.0 - w.cos()) / 2.0 / a0;
        Self {
            b: [b, 2.0 * b, b],
            a: [-2.0 * w.cos() / a0, (1.0 - alpha) / a0],
            z: [0.0; 2],
        }
    }
    pub(super) fn retune_lowpass(&mut self,hz:f64,q_db:f64){let f=Self::lowpass(hz,q_db);self.b=f.b;self.a=f.a;}
    pub(super) fn clear(&mut self) {
        self.z = [0.0; 2];
    }
    pub(super) fn sample(&mut self, x: f64) -> f64 {
        let y = self.b[0] * x + self.z[0];
        self.z[0] = self.b[1] * x - self.a[0] * y + self.z[1];
        self.z[1] = self.b[2] * x - self.a[1] * y;
        y
    }
}
#[derive(Clone, Copy)]
struct Playing {
    recipe: Recipe,
    send: f32,
    at: f64,
    end: f64,
    filter: [Filter; 2],
    pan: [f64; 4],
}
impl Playing {
    fn new(recipe: Recipe, clip: &Clip) -> Self {
        let at = recipe.offset * f64::from(clip.rate);
        let end = ((recipe.offset + recipe.duration) * f64::from(clip.rate))
            .min(clip.samples.len() as f64);
        let filter = recipe
            .lowpass
            .map(|hz| Filter::lowpass(hz, recipe.q_db))
            .unwrap_or_default();
        let pan = match recipe.pan {
            None => [1.0, 0.0, 0.0, 1.0],
            Some(p) if clip.channels == 1 => {
                let a = (p + 1.0) * std::f64::consts::FRAC_PI_4;
                [a.cos(), 0.0, a.sin(), 0.0]
            }
            Some(p) if p <= 0.0 => {
                let a = (p + 1.0) * std::f64::consts::FRAC_PI_2;
                [1.0, a.cos(), 0.0, a.sin()]
            }
            Some(p) => {
                let a = p * std::f64::consts::FRAC_PI_2;
                [a.cos(), 0.0, a.sin(), 1.0]
            }
        };
        Self {
            recipe,
            send: 0.0,
            at,
            end,
            filter: [filter; 2],
            pan,
        }
    }
    fn sample(&mut self, clip: &Clip) -> Option<[f32; 2]> {
        if self.at >= self.end {
            return None;
        }
        let index = self.at as usize;
        let k = self.at - index as f64;
        let next = (index + 1).min(clip.samples.len().saturating_sub(1));
        let mut x = std::array::from_fn::<_, 2, _>(|c| {
            if index == next && index > 0 {
                // Web Audio extrapolates from the last two PCM frames at the
                // physical end of a nonintegral-rate buffer; it does not clamp.
                let a = f64::from(clip.stereo[index - 1][c]);
                let b = f64::from(clip.stereo[index][c]);
                b + (b - a) * k
            } else {
                f64::from(clip.stereo[index][c]) * (1.0 - k) + f64::from(clip.stereo[next][c]) * k
            }
        });
        self.at += f64::from(clip.rate) / RATE * f64::from(self.recipe.rate as f32);
        if self.recipe.lowpass.is_some() {
            for (c, x) in x.iter_mut().enumerate() {
                *x = self.filter[c].sample(*x);
            }
        }
        x = [
            x[0] * self.pan[0] + x[1] * self.pan[1],
            x[0] * self.pan[2] + x[1] * self.pan[3],
        ];
        Some(x.map(|v| (v * f64::from(self.recipe.gain as f32)) as f32))
    }
}
pub(super) struct Mixer {
    shared: Arc<Shared>,
    voices: [Option<Playing>; VOICES],
    reflections: super::reflections::Reflections,
    generation: u64,
    block: usize,
    #[cfg(test)]
    bus: [f32; 2],
    #[cfg(test)]
    master: f32,
    #[cfg(test)]
    bus_smooth: f32,
    #[cfg(test)]
    master_smooth: f32,
}
impl Mixer {
    #[cfg(test)]
    fn normalized_master(&self) -> f32 {
        self.master / 0.8
    }
    pub fn new(shared: Arc<Shared>) -> Self {
        Self {
            shared,
            voices: [None; VOICES],
            reflections: super::reflections::Reflections::new(),
            generation: 0,
            block: 0,
            #[cfg(test)]
            bus: [1.0; 2],
            #[cfg(test)]
            master: 0.8,
            #[cfg(test)]
            bus_smooth: (1.0 - (-1.0 / (0.05 * RATE)).exp()) as f32,
            #[cfg(test)]
            master_smooth: (1.0 - (-1.0 / (0.2 * RATE)).exp()) as f32,
        }
    }
    /// Raw bangs/city voices; the shared graph owns bus/master gains.
    pub fn buses(&mut self, clips: &[Clip]) -> [[f32; 2]; 2] {
        let generation = self.shared.generation.load(Ordering::Acquire);
        if generation != self.generation {
            self.shared.lifecycle_drop.fetch_add(
                self.voices.iter().filter(|v| v.is_some()).count() as u64,
                Ordering::Relaxed,
            );
            self.voices.fill(None);
            self.reflections.retire();
            self.generation = generation;
            self.block = 0;
        }
        if !self.shared.running.load(Ordering::Relaxed)
            || self.shared.paused.load(Ordering::Relaxed)
        {
            return [[0.0; 2]; 2];
        }
        if self.block == 0 {
            for _ in 0..CAPACITY {
                let Some(p) = self.shared.queue.pop() else {
                    break;
                };
                if p.generation != generation {
                    self.shared.lifecycle_drop.fetch_add(1, Ordering::Relaxed);
                    continue;
                }
                let i = if p.recipe.sample == SampleId::Door {
                    DOOR
                } else {
                    FEET
                };
                let Some(clip) = clips.get(i).filter(|c| c.ready()) else {
                    continue;
                };
                if let Some(slot) = self.voices.iter_mut().find(|v| v.is_none()) {
                    let mut voice = Playing::new(p.recipe, clip);
                    voice.send = p.send as f32;
                    *slot = Some(voice);
                } else {
                    self.shared.voice_full.fetch_add(1, Ordering::Relaxed);
                }
            }
        }
        self.block = (self.block + 1) % BLOCK;
        let mut sum = [[0.0; 2]; 2];
        let mut send = [0.0f32; 2];
        for slot in &mut self.voices {
            if let Some(voice) = slot {
                let i = if voice.recipe.sample == SampleId::Door {
                    DOOR
                } else {
                    FEET
                };
                if let Some(x) = voice.sample(&clips[i]) {
                    let bus = usize::from(voice.recipe.sample == SampleId::Footfalls);
                    sum[bus][0] += x[0];
                    sum[bus][1] += x[1];
                    send[0] += x[0] * voice.send;
                    send[1] += x[1] * voice.send;
                } else {
                    *slot = None;
                }
            }
        }
        let echoes = self
            .reflections
            .frame(send, clips.get(FEET).is_none_or(|c| c.channels == 1));
        sum[1][0] += echoes[0];
        sum[1][1] += echoes[1];
        sum
    }
    #[cfg(test)]
    pub fn frame(&mut self, clips: &[Clip]) -> [f32; 2] {
        let raw = self.buses(clips);
        let targets = [
            f32::from_bits(self.shared.bangs.load(Ordering::Relaxed)),
            f32::from_bits(self.shared.city.load(Ordering::Relaxed))
                * if self.shared.anc.load(Ordering::Relaxed) {
                    0.5
                } else {
                    1.0
                },
        ];
        let master = if self.shared.quiet.load(Ordering::Relaxed) {
            0.0
        } else {
            0.8
        };
        if !self.shared.active.load(Ordering::Relaxed) {
            self.bus = targets;
            self.master = master;
            return [0.0; 2];
        }
        for (i, target) in targets.into_iter().enumerate() {
            self.bus[i] += (target - self.bus[i]) * self.bus_smooth;
        }
        self.master += (master - self.master) * self.master_smooth;
        std::array::from_fn(|ch| {
            (raw[0][ch] * self.bus[0] + raw[1][ch] * self.bus[1]) * self.master
        })
    }
}

#[cfg(test)]
pub(super) fn audit_allocations(operation: impl FnOnce()) {
    tests::audit_allocations(operation);
}
#[cfg(test)]
pub(super) fn audit_requested_bytes(operation: impl FnOnce()) -> (usize, isize, usize) {
    tests::audit_requested_bytes(operation)
}
#[cfg(test)]
mod tests {
    use super::*;
    use std::{
        alloc::{GlobalAlloc, Layout, System},
        cell::Cell,
    };
    struct AuditAllocator;
    thread_local! {static AUDIT:Cell<bool>=const{Cell::new(false)};static ALLOCS:Cell<usize>=const{Cell::new(0)};static FREES:Cell<usize>=const{Cell::new(0)};
    static LIVE:Cell<isize>=const{Cell::new(0)};static PEAK:Cell<usize>=const{Cell::new(0)};static REQUESTED:Cell<usize>=const{Cell::new(0)};}
    fn add_bytes(n: usize) {
        REQUESTED.with(|v| v.set(v.get() + n));
        LIVE.with(|v| {
            v.set(v.get() + n as isize);
            PEAK.with(|p| p.set(p.get().max(v.get().max(0) as usize)));
        });
    }
    // Test-only transparent System wrapper. The queue and mixer use no unsafe.
    unsafe impl GlobalAlloc for AuditAllocator {
        unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
            let _ = AUDIT.try_with(|on| {
                if on.get() {
                    ALLOCS.with(|n| n.set(n.get() + 1));
                    add_bytes(layout.size());
                }
            });
            unsafe { System.alloc(layout) }
        }
        unsafe fn dealloc(&self, p: *mut u8, layout: Layout) {
            let _ = AUDIT.try_with(|on| {
                if on.get() {
                    FREES.with(|n| n.set(n.get() + 1));
                    LIVE.with(|n| n.set(n.get() - layout.size() as isize));
                }
            });
            unsafe { System.dealloc(p, layout) }
        }
        unsafe fn realloc(&self, p: *mut u8, layout: Layout, size: usize) -> *mut u8 {
            let _ = AUDIT.try_with(|on| {
                if on.get() {
                    ALLOCS.with(|n| n.set(n.get() + 1));
                    FREES.with(|n| n.set(n.get() + 1));
                    // Conservatively count old and new allocations overlapping.
                    add_bytes(size);
                    LIVE.with(|n| n.set(n.get() - layout.size() as isize));
                }
            });
            unsafe { System.realloc(p, layout, size) }
        }
    }
    #[global_allocator]
    static ALLOCATOR: AuditAllocator = AuditAllocator;
    pub(super) fn audit_requested_bytes(operation: impl FnOnce()) -> (usize, isize, usize) {
        assert!(!AUDIT.with(Cell::get));
        LIVE.with(|n| n.set(0));
        PEAK.with(|n| n.set(0));
        REQUESTED.with(|n| n.set(0));
        struct Reset;
        impl Drop for Reset {
            fn drop(&mut self) {
                AUDIT.with(|v| v.set(false));
            }
        }
        let _reset = Reset;
        AUDIT.with(|v| v.set(true));
        operation();
        (
            PEAK.with(Cell::get),
            LIVE.with(Cell::get),
            REQUESTED.with(Cell::get),
        )
    }
    pub(super) fn audit_allocations(operation: impl FnOnce()) {
        ALLOCS.with(|n| n.set(0));
        FREES.with(|n| n.set(0));
        AUDIT.with(|on| on.set(true));
        operation();
        AUDIT.with(|on| on.set(false));
        assert_eq!(ALLOCS.with(Cell::get), 0);
        assert_eq!(FREES.with(Cell::get), 0);
    }
    fn recipe(offset: f64) -> Recipe {
        Recipe {
            sample: SampleId::Door,
            offset,
            duration: 0.1,
            rate: 1.0,
            gain: 0.5,
            pan: Some(0.0),
            lowpass: Some(12000.0),
            q_db: 0.7,
        }
    }
    fn bank() -> Vec<Clip> {
        let mut clips = vec![Clip::silent(); 7];
        let mono = Arc::new(vec![0.25; 88200]);
        let stereo = Arc::new(vec![[0.25; 2]; 88200]);
        for i in [DOOR, FEET] {
            clips[i] = Clip {
                samples: mono.clone(),
                stereo: stereo.clone(),
                rate: 44100,
                channels: 1,
                crash_common: None,
            };
        }
        clips
    }
    fn spatial() -> DoorSpatial {
        DoorSpatial {
            distance: 0.0,
            east: 0.0,
            north: 0.0,
            right: None,
        }
    }
    fn active(events: &OneShots) {
        events.set_state(
            Gate {
                running: true,
                on: true,
                playing: true,
            },
            false,
            false,
        );
    }

    #[test]
    fn safe_spsc_packets_wrap_and_cross_threads_without_torn_fields() {
        let q = Queue::new();
        q.head.store(usize::MAX - 3, Ordering::Relaxed);
        q.tail.store(usize::MAX - 3, Ordering::Relaxed);
        for i in 0..8 {
            assert!(q.push(Packet {
                generation: 9,
                recipe: recipe(i as f64),
                send: 0.0,
            }));
        }
        for i in 0..8 {
            assert_eq!(q.pop().unwrap().recipe.offset, i as f64);
        }
        assert!(q.pop().is_none());
        let q = Arc::new(Queue::new());
        let producer = q.clone();
        let t = std::thread::spawn(move || {
            for i in 0..10_000 {
                let mut r = recipe(i as f64);
                r.gain = i as f64 + 0.5;
                while !producer.push(Packet {
                    generation: i,
                    recipe: r,
                    send: i as f64 * 0.1,
                }) {
                    std::thread::yield_now();
                }
            }
        });
        for i in 0..10_000 {
            let p = loop {
                if let Some(p) = q.pop() {
                    break p;
                }
                std::thread::yield_now();
            };
            assert_eq!(p.generation, i);
            assert_eq!(p.recipe.offset, i as f64);
            assert_eq!(p.recipe.gain, i as f64 + 0.5);
            assert_eq!(p.send, i as f64 * 0.1);
        }
        t.join().unwrap();
    }
    #[test]
    fn events_are_once_bounded_hold_preserves_pending_and_epochs_retire() {
        let clips = bank();
        let mut events = OneShots::new(&clips);
        active(&events);
        let mut mixer = Mixer::new(events.shared.clone());
        assert!(matches!(
            events.door(
                EventStamp {
                    epoch: 0,
                    sequence: 0
                },
                spatial(),
                || 0.5
            ),
            Submit::Queued(_)
        ));
        assert!(matches!(
            events.door(
                EventStamp {
                    epoch: 0,
                    sequence: 0
                },
                spatial(),
                || panic!("duplicate RNG")
            ),
            Submit::Duplicate
        ));
        events.set_paused(true);
        for _ in 0..256 {
            assert_eq!(mixer.frame(&clips), [0.0; 2]);
        }
        events.set_paused(false);
        assert!((0..256).any(|_| mixer.frame(&clips) != [0.0; 2]));
        events.begin_epoch(1);
        assert!(matches!(
            events.door(
                EventStamp {
                    epoch: 0,
                    sequence: 1
                },
                spatial(),
                || panic!("stale RNG")
            ),
            Submit::StaleEpoch
        ));
        for sequence in 0..CAPACITY as u64 {
            assert!(matches!(
                events.door(EventStamp { epoch: 1, sequence }, spatial(), || 0.5),
                Submit::Queued(_)
            ));
        }
        assert!(matches!(
            events.door(
                EventStamp {
                    epoch: 1,
                    sequence: CAPACITY as u64
                },
                spatial(),
                || 0.5
            ),
            Submit::Full
        ));
        for _ in 0..128 {
            mixer.frame(&clips);
        }
        assert_eq!(events.stats().voice_full, (CAPACITY - VOICES) as u64);
        assert_eq!(events.stats().queue_full, 1);
        events.begin_epoch(2);
        for _ in 0..256 {
            assert_eq!(mixer.frame(&clips), [0.0; 2]);
        }
        assert!(events.stats().lifecycle_drop > 0);
    }
    #[test]
    fn decoder_readiness_and_missing_surface_gate_before_random() {
        let mut events = OneShots::new(&[]);
        active(&events);
        assert!(matches!(
            events.door(
                EventStamp {
                    epoch: 0,
                    sequence: 0
                },
                spatial(),
                || panic!("unready RNG")
            ),
            Submit::Dropped(NotPlayed::NotReady)
        ));
        let clips = bank();
        let mut events = OneShots::new(&clips);
        active(&events);
        let input = FootfallInput {
            kind: sound::Contact::Land,
            strength: 0.5,
            footing: None,
            shelter: Some(0.0),
            reflections_ready: false,
        };
        assert!(matches!(
            events.footfall(
                EventStamp {
                    epoch: 0,
                    sequence: 1
                },
                input,
                || panic!("no footing RNG")
            ),
            Submit::Dropped(NotPlayed::MissingFooting)
        ));
        assert!(matches!(
            events.footfall(
                EventStamp {
                    epoch: 0,
                    sequence: 2
                },
                FootfallInput {
                    footing: Some(sound::Footing::Hard),
                    shelter: Some(0.5),
                    reflections_ready: false,
                    ..input
                },
                || panic!("caller echoes not admitted")
            ),
            Submit::Dropped(NotPlayed::ReflectionsNotReady)
        ));
    }
    #[test]
    fn web_audio_lowpass_q_db_and_stereo_pan_laws() {
        let mut f = Filter::lowpass(3200.0, 0.7);
        let mut input = 0.0;
        let mut output = 0.0;
        for i in 0..44100 {
            let x = (2.0 * std::f64::consts::PI * 3200.0 * i as f64 / RATE).sin();
            let y = f.sample(x);
            if i > 1000 {
                input += x * x;
                output += y * y;
            }
        }
        assert!((10.0 * (output / input).log10() - 0.7).abs() < 0.002);
        let mut clip = bank().remove(DOOR);
        let mut r = recipe(0.0);
        r.lowpass = None;
        r.gain = 1.0;
        let mut v = Playing::new(r, &clip);
        let x = v.sample(&clip).unwrap();
        assert!((x[0] - 0.25 / std::f32::consts::SQRT_2).abs() < 1e-7);
        assert_eq!(x[0], x[1]);
        clip.channels = 2;
        clip.stereo = Arc::new(vec![[1.0, 0.0]; 88200]);
        let mut v = Playing::new(r, &clip);
        assert_eq!(v.sample(&clip).unwrap(), [1.0, 0.0]);

        let clips = bank();
        let events = OneShots::new(&clips);
        active(&events);
        let mut mixer = Mixer::new(events.shared.clone());
        events.set_state(
            Gate {
                running: true,
                on: true,
                playing: true,
            },
            false,
            true,
        );
        for _ in 0..44100 {
            mixer.frame(&clips);
        }
        assert!((mixer.normalized_master() - (-5.0f32).exp()).abs() < 0.00001);
        assert!(!events.set_bus_volumes(f32::NAN, 1.0, false));
        assert!(events.set_bus_volumes(2.0, 0.8, true));
        events.set_paused(true);
        mixer.frame(&clips);
        assert_eq!(mixer.bus, [2.0, 0.4]);
        assert_eq!(mixer.normalized_master(), 0.0);
    }
    #[test]
    fn steady_callback_and_commands_allocate_and_free_nothing() {
        let clips = bank();
        let mut events = OneShots::new(&clips);
        active(&events);
        let mut mixer = Mixer::new(events.shared.clone());
        AUDIT.with(|on| on.set(true));
        for i in 0..4096 {
            if i % 512 == 0 {
                std::hint::black_box(events.door(
                    EventStamp {
                        epoch: 0,
                        sequence: i,
                    },
                    spatial(),
                    || 0.5,
                ));
            }
            std::hint::black_box(mixer.frame(&clips));
        }
        events.set_paused(true);
        std::hint::black_box(mixer.frame(&clips));
        events.begin_epoch(1);
        std::hint::black_box(mixer.frame(&clips));
        AUDIT.with(|on| on.set(false));
        assert_eq!(ALLOCS.with(Cell::get), 0);
        assert_eq!(FREES.with(Cell::get), 0);
        let weak = Arc::downgrade(&events.shared);
        drop(events);
        assert!(weak.upgrade().is_some());
        drop(mixer);
        assert!(
            weak.upgrade().is_none(),
            "bounded queue can drop with pending packets safely"
        );
    }
}
