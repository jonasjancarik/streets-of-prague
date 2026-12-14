//! One existing mixer queue publishes activation and its required source duck.
//! Slots contain prepared numbers only; immutable PCM never crosses that queue.
use super::{Control as SourceControl, Input, Inspection, Listener, Suppressed, dsp, recordings};
use crate::audio::mixer;
use sop_app::sound::Gate;
use std::sync::{
    Arc,
    atomic::{AtomicU32, AtomicU64, Ordering},
};
const EVENTS: usize = 16;
const FREE: u32 = 0;
const WRITING: u32 = 1;
const ACTIVE: u32 = 2;
struct Slot {
    state: AtomicU32,
    words: Box<[AtomicU64]>,
}
struct Shared {
    gate: AtomicU32,
    slots: Box<[Slot]>,
    pending: AtomicU32,
    counts: [AtomicU64; 5],
    prepared: dsp::Prepared,
    bank: recordings::View,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Error {
    Control(super::Error),
    SlotsFull,
    PendingFull,
    MixerFull,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Submit {
    Queued {
        selected: recordings::Name,
        recorded: bool,
        parts: usize,
    },
    Suppressed(Suppressed),
    Rejected(Error),
}
#[derive(Clone, Copy, Debug, Default)]
pub struct Stats {
    pub slots_full: u64,
    pub pending_full: u64,
    pub mixer_full: u64,
    pub invalid: u64,
    pub retired: u64,
}
pub struct Control {
    model: SourceControl,
    shared: Arc<Shared>,
    mix: Arc<mixer::Shared>,
    bank: recordings::Bank,
    requested_recordings: u16,
    generic_recordings: u16,
    recording_failures: [Option<recordings::Failure>; 13],
}
pub(in crate::audio) struct Dsp {
    shared: Arc<Shared>,
    active: Box<[Option<dsp::Event>]>,
}
impl Control {
    pub(in crate::audio) fn new(
        noise: Arc<[f32]>,
        mix: Arc<mixer::Shared>,
    ) -> Result<(Self, Dsp), super::Error> {
        let bank = recordings::Bank::default();
        let shared = Arc::new(Shared {
            gate: AtomicU32::new(0),
            slots: (0..EVENTS)
                .map(|_| Slot {
                    state: AtomicU32::new(FREE),
                    words: (0..dsp::WORDS).map(|_| AtomicU64::new(0)).collect(),
                })
                .collect(),
            pending: AtomicU32::new(0),
            counts: std::array::from_fn(|_| AtomicU64::new(0)),
            prepared: dsp::Prepared::new(noise)?,
            bank: bank.view(),
        });
        let dsp = Dsp {
            shared: shared.clone(),
            active: (0..EVENTS).map(|_| None).collect(),
        };
        Ok((
            Self {
                model: SourceControl::default(),
                shared,
                mix,
                bank,
                requested_recordings: 0,
                generic_recordings: 0,
                recording_failures: [None; 13],
            },
            dsp,
        ))
    }
    pub fn set_state(&self, gate: Gate) {
        self.shared.gate.store(
            u32::from(gate.running) | (u32::from(gate.on) << 1),
            Ordering::Release,
        );
    }
    pub fn begin_epoch(&mut self, epoch: u64) {
        self.model.begin_epoch(epoch);
    }
    pub fn attach(&mut self, recording: recordings::Recording) -> Result<(), recordings::Error> {
        let name = recording.name();
        self.requested_recordings |= 1 << name as usize;
        let result = self.bank.attach(recording);
        if result.is_ok() {
            self.recording_failures[name as usize] = None;
        }
        result
    }
    pub(in crate::audio) fn attach_common(&mut self, common: &recordings::Common) {
        self.requested_recordings |= recordings::common_mask();
        self.generic_recordings |= common.generic_mask;
        for n in recordings::COMMON_CARS {
            self.recording_failures[n as usize] = common.failures[n as usize];
        }
        for r in common.records.iter() {
            let n = r.name();
            if let Err(e) = self.bank.attach(r.clone()) {
                self.recording_failures[n as usize] = Some(e.failure);
            }
        }
    }
    pub fn recording_readiness(&self) -> recordings::Readiness {
        self.bank.readiness(
            self.requested_recordings,
            self.generic_recordings,
            self.recording_failures,
        )
    }
    pub fn retained_pcm_bytes(&self) -> usize {
        self.bank.pcm_bytes()
    }
    pub fn submit(&mut self,input:Input,listener:Listener,clock:impl FnMut()->u64,random:impl FnMut()->f64)->Submit {self.submit_keyed(input,None,listener,clock,random)}
    pub fn submit_board(&mut self,input:super::BoardInput,listener:Listener,clock:impl FnMut()->u64,random:impl FnMut()->f64)->Submit {
        // a/b carry no identity in the typed-board branch; no game/bin ID is made.
        self.submit_keyed(Input{a:0,b:None,kind:super::Kind::Timber,speed:input.speed,x:input.x,y:input.y,mass:input.mass},Some(super::SourceKey::Board(input.key)),listener,clock,random)
    }
    pub fn submit_tree(
        &mut self,
        input: super::TreeInput,
        listener: Listener,
        clock: impl FnMut() -> u64,
        random: impl FnMut() -> f64,
    ) -> Submit {
        self.submit_keyed(
            Input {
                a: 0,
                b: None,
                speed: input.speed,
                kind: if input.flat {super::Kind::Hedge}else{super::Kind::Timber},
                x: input.x,
                y: input.y,
                mass: if input.flat {60.}else{300.},
            },
            Some(super::SourceKey::Tree(input.key)),
            listener,
            clock,
            random,
        )
    }
    pub fn submit_lamp(&mut self,input:super::LampInput,listener:Listener,clock:impl FnMut()->u64,random:impl FnMut()->f64)->Submit{
        self.submit_keyed(Input{a:0,b:None,kind:super::Kind::Post,speed:input.speed,x:input.x,y:input.y,mass:150.},Some(super::SourceKey::Lamp(input.key)),listener,clock,random)
    }
    pub fn submit_sign(&mut self,input:super::SignInput,listener:Listener,clock:impl FnMut()->u64,random:impl FnMut()->f64)->Submit{self.submit_keyed(Input{a:0,b:None,kind:super::Kind::Post,speed:input.speed,x:input.x,y:input.y,mass:input.mass},Some(super::SourceKey::Sign(input.key)),listener,clock,random)}
    pub fn submit_pole(&mut self,input:super::PoleInput,listener:Listener,clock:impl FnMut()->u64,random:impl FnMut()->f64)->Submit{
        self.submit_keyed(Input{a:0,b:None,kind:super::Kind::Post,speed:input.speed,x:input.x,y:input.y,mass:400.},Some(super::SourceKey::Pole(input.key)),listener,clock,random)
    }
    pub fn submit_shelter(&mut self,input:super::ShelterInput,listener:Listener,clock:impl FnMut()->u64,random:impl FnMut()->f64)->Submit{
        self.submit_keyed(Input{a:0,b:None,kind:super::Kind::Panel,speed:input.speed,x:input.x,y:input.y,mass:300.},Some(super::SourceKey::Shelter(input.key)),listener,clock,random)
    }
    #[cfg(feature="rapier-physics")]
    pub fn submit_loose(&mut self,input:Input,epoch:u32,tram:bool,listener:Listener,clock:impl FnMut()->u64,random:impl FnMut()->f64)->Submit {
        self.submit_keyed(input,Some(super::SourceKey::Loose{epoch,tram}),listener,clock,random)
    }
    fn submit_keyed(&mut self,input:Input,board:Option<super::SourceKey>,listener:Listener,mut clock:impl FnMut()->u64,mut random:impl FnMut()->f64)->Submit {
        let shared = &self.shared;
        let mix = &self.mix;
        let gate = shared.gate.load(Ordering::Acquire);
        self.model.set_state(Gate {
            running: gate & 1 != 0,
            on: gate & 2 != 0,
            playing: false,
        });
        let inspected = match self.model.inspect_keyed(input, listener, || {
            let frame = clock();
            if frame > (1u64 << 53) {
                f64::NAN
            } else {
                frame as f64 / 44100.0
            }
        },board) {
            Ok(v) => v,
            Err(super::Error::EventSlotsFull) => {
                shared.counts[0].fetch_add(1, Ordering::Relaxed);
                return Submit::Rejected(Error::SlotsFull);
            }
            Err(e) => {
                shared.counts[3].fetch_add(1, Ordering::Relaxed);
                return Submit::Rejected(Error::Control(e));
            }
        };
        let pending = match inspected {
            Inspection::Suppressed(s) => return Submit::Suppressed(s),
            Inspection::Ready(p) => p,
        };
        let Some(index) = shared.slots.iter().position(|s| {
            s.state
                .compare_exchange(FREE, WRITING, Ordering::AcqRel, Ordering::Relaxed)
                .is_ok()
        }) else {
            shared.counts[0].fetch_add(1, Ordering::Relaxed);
            return Submit::Rejected(Error::SlotsFull);
        };
        let slot = &shared.slots[index];
        if shared.pending.fetch_add(1, Ordering::AcqRel) >= 4 {
            shared.pending.fetch_sub(1, Ordering::Release);
            slot.state.store(FREE, Ordering::Release);
            shared.counts[1].fetch_add(1, Ordering::Relaxed);
            return Submit::Rejected(Error::PendingFull);
        }
        let durations = shared.bank.durations();
        let mut result = Submit::Rejected(Error::MixerFull);
        let pushed = mix.source_crash_with(|| {
            let attempt = (|| {
                // Source Math.random cannot unwind. Keep an injected Rust RNG
                // failure from stranding this already claimed mixer queue slot.
                let recipe = pending.recipe(&durations, || {
                    std::panic::catch_unwind(std::panic::AssertUnwindSafe(&mut random))
                        .unwrap_or(f64::NAN)
                })?;
                let event = dsp::Event::new(&recipe, pending.pan, &shared.bank)?;
                event.write(&slot.words);
                let dip = pending.mix.duck * pending.loud;
                let time = pending.time;
                pending.commit(recipe.end)?;
                result = Submit::Queued {
                    selected: recipe.selected,
                    recorded: recipe.recorded,
                    parts: recipe.count(),
                };
                Ok::<_, super::Error>([
                    10,
                    index as u64,
                    dip.to_bits(),
                    time.to_bits(),
                    0,
                    0,
                    0,
                    0,
                    0,
                    0,
                    0,
                    0,
                ])
            })();
            match attempt {
                Ok(words) => words,
                Err(e) => {
                    result = Submit::Rejected(Error::Control(e));
                    [0; 12]
                }
            }
        });
        if !pushed {
            shared.counts[2].fetch_add(1, Ordering::Relaxed);
        } else if matches!(result, Submit::Rejected(_)) {
            shared.counts[3].fetch_add(1, Ordering::Relaxed);
        }
        if matches!(result, Submit::Rejected(_)) {
            shared.pending.fetch_sub(1, Ordering::Release);
            slot.state.store(FREE, Ordering::Release);
        }
        result
    }
    pub fn stats(&self) -> Stats {
        let c = self
            .shared
            .counts
            .each_ref()
            .map(|c| c.load(Ordering::Relaxed));
        Stats {
            slots_full: c[0],
            pending_full: c[1],
            mixer_full: c[2],
            invalid: c[3],
            retired: c[4],
        }
    }
}
impl Dsp {
    pub fn activate(&mut self, index: usize, frame: u64) {
        let slot = &self.shared.slots[index];
        assert_eq!(slot.state.load(Ordering::Acquire), WRITING);
        assert!(self.active[index].is_none());
        let mut event = dsp::Event::read(&slot.words);
        event.activate(frame);
        self.active[index] = Some(event);
        slot.state.store(ACTIVE, Ordering::Release);
        self.shared.pending.fetch_sub(1, Ordering::Release);
    }
    pub fn frame(&mut self, frame: u64) -> [f32; 2] {
        let mut output = [0.0; 2];
        for (i, event) in self.active.iter_mut().enumerate() {
            let Some(e) = event else {
                continue;
            };
            if frame > e.retire {
                *event = None;
                self.shared.slots[i].state.store(FREE, Ordering::Release);
                self.shared.counts[4].fetch_add(1, Ordering::Relaxed);
                continue;
            }
            let x = e.frame(&self.shared.prepared, &self.shared.bank, frame);
            for ch in 0..2 {
                output[ch] += x[ch];
            }
        }
        output
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    fn gate() -> Gate {
        Gate {
            running: true,
            on: true,
            playing: false,
        }
    }
    fn input(key: u64) -> Input {
        Input {
            a: key,
            b: None,
            speed: 15.0,
            kind: super::super::Kind::Post,
            x: 0.0,
            y: 0.0,
            mass: 1400.0,
        }
    }
    fn listener(occupied: Option<u64>) -> Listener {
        Listener {
            x: 0.0,
            y: 0.0,
            occupied,
            right: None,
        }
    }
    fn graph() -> (Control, mixer::Control, mixer::Processor) {
        let (mix, processor) = mixer::Control::new();
        let noise: Arc<[f32]> = (0..88200)
            .map(|i| ((i as f64 * 0.17).sin() * 0.8) as f32)
            .collect();
        let (c, dsp) = Control::new(noise, mix.shared.clone()).unwrap();
        c.set_state(gate());
        mix.set_state(gate(), false);
        (c, mix, processor.with_crashes(dsp))
    }
    fn submit(c: &mut Control, key: u64, time: u64) -> Submit {
        c.submit(input(key), listener(Some(key)), || time, || 0.5)
    }
    #[test]
    fn queue_and_slot_bounds_precede_rng_and_keep_source_cap_writes() {
        let (mut c, _mix, mut p) = graph();
        for key in 0..4 {
            assert!(matches!(submit(&mut c, key, 0), Submit::Queued { .. }));
        }
        let mut draws = 0;
        assert_eq!(
            c.submit(
                input(4),
                listener(Some(4)),
                || 0,
                || {
                    draws += 1;
                    0.5
                }
            ),
            Submit::Rejected(Error::PendingFull)
        );
        assert_eq!(draws, 0);
        assert!(!c.model.state.recent.iter().flatten().any(|e| e.key == 4));
        p.frame([[0.0; 2]; 9]);
        assert_eq!(c.shared.pending.load(Ordering::Relaxed), 0);
        for group in 1..4 {
            for key in group * 4..group * 4 + 4 {
                assert!(matches!(
                    submit(&mut c, key, p.frames),
                    Submit::Queued { .. }
                ));
            }
            while !p.frames.is_multiple_of(128) {
                p.frame([[0.0; 2]; 9]);
            }
            p.frame([[0.0; 2]; 9]);
        }
        assert_eq!(
            c.shared
                .slots
                .iter()
                .filter(|s| s.state.load(Ordering::Relaxed) == ACTIVE)
                .count(),
            16
        );
        let mut draws = 0;
        assert!(matches!(
            c.submit(
                input(16),
                listener(Some(16)),
                || p.frames,
                || {
                    draws += 1;
                    0.5
                }
            ),
            Submit::Rejected(Error::SlotsFull)
        ));
        assert_eq!(draws, 0);
        // Source suppression must still write keys before all native slot checks.
        assert_eq!(
            c.submit(
                input(17),
                listener(None),
                || p.frames,
                || {
                    draws += 1;
                    0.5
                }
            ),
            Submit::Suppressed(Suppressed::SourceVoices)
        );
        assert_eq!(draws, 0);
        assert!(c.model.state.recent.iter().flatten().any(|e| e.key == 17));
        let source_end = c
            .model
            .state
            .ends
            .iter()
            .flatten()
            .copied()
            .fold(0.0, f64::max);
        while p.frames <= (source_end * 44100.0).ceil() as u64 {
            p.frame([[0.0; 2]; 9]);
        }
        assert_eq!(
            c.shared
                .slots
                .iter()
                .filter(|s| s.state.load(Ordering::Relaxed) == ACTIVE)
                .count(),
            16,
            "filter tails outlive the source end-list"
        );
        assert_eq!(
            c.submit(
                input(18),
                listener(Some(18)),
                || p.frames,
                || {
                    draws += 1;
                    0.5
                }
            ),
            Submit::Rejected(Error::SlotsFull)
        );
        assert_eq!(draws, 0);
        assert!(!c.model.state.recent.iter().flatten().any(|e| e.key == 18));
        for _ in 0..44100 {
            p.frame([[0.0; 2]; 9]);
        }
        assert!(
            c.shared
                .slots
                .iter()
                .all(|s| s.state.load(Ordering::Acquire) == FREE)
        );
        assert!(matches!(
            submit(&mut c, 18, p.frames),
            Submit::Queued { .. }
        ));
        assert_eq!(c.stats().pending_full, 1);
        assert_eq!(c.stats().slots_full, 2);
        assert_eq!(c.stats().retired, 16);
    }
    #[test]
    fn global_full_invalid_rng_and_unwind_publish_no_partial_event() {
        let (mut c, mix, mut p) = graph();
        while mix.volume(mixer::Bus::Bangs, 1.0) == mixer::Submit::Queued {}
        let mut draws = 0;
        assert_eq!(
            c.submit(
                input(0),
                listener(None),
                || 0,
                || {
                    draws += 1;
                    0.5
                }
            ),
            Submit::Rejected(Error::MixerFull)
        );
        assert_eq!(draws, 0);
        assert!(c.model.state.recent.iter().all(Option::is_none));
        assert_eq!(c.shared.pending.load(Ordering::Acquire), 0);
        assert!(
            c.shared
                .slots
                .iter()
                .all(|s| s.state.load(Ordering::Acquire) == FREE)
        );
        p.frame([[0.0; 2]; 9]);
        assert_eq!(
            c.submit(input(0), listener(None), || 0, || f64::NAN),
            Submit::Rejected(Error::Control(super::super::Error::Random))
        );
        assert_eq!(
            c.submit(
                input(0),
                listener(None),
                || 0,
                || panic!("injected RNG unwind")
            ),
            Submit::Rejected(Error::Control(super::super::Error::Random))
        );
        let mut n = 0;
        assert_eq!(
            c.submit(
                input(0),
                listener(None),
                || 0,
                || {
                    n += 1;
                    if n == 2 { 1.0 } else { 0.5 }
                }
            ),
            Submit::Rejected(Error::Control(super::super::Error::Random))
        );
        assert!(c.model.state.recent.iter().all(Option::is_none));
        assert_eq!(c.shared.pending.load(Ordering::Acquire), 0);
        assert!(
            c.shared
                .slots
                .iter()
                .all(|s| s.state.load(Ordering::Acquire) == FREE)
        );
        assert!(matches!(submit(&mut c, 0, p.frames), Submit::Queued { .. }));
        for _ in 0..256 {
            p.frame([[0.0; 2]; 9]);
        }
        assert_eq!(c.shared.pending.load(Ordering::Acquire), 0);
        assert_eq!(c.stats().mixer_full, 1);
        assert_eq!(c.stats().invalid, 3);
        let mut draws = 0;
        assert_eq!(
            c.submit(
                input(1),
                listener(None),
                || u64::MAX,
                || {
                    draws += 1;
                    0.5
                }
            ),
            Submit::Rejected(Error::Control(super::super::Error::Invalid))
        );
        assert_eq!(draws, 0);
    }
    #[test]
    fn retained_callback_activation_epochs_and_teardown_have_no_frame_heap_work() {
        let (mut c, mut mix, mut p) = graph();
        crate::audio::oneshot::audit_allocations(|| {
            for group in 0..32 {
                let clock = p.frames;
                assert!(matches!(
                    submit(&mut c, group, clock),
                    Submit::Queued { .. }
                ));
                // Previously admitted commands survive a hold before consumption.
                c.set_state(Gate {
                    running: false,
                    ..gate()
                });
                mix.set_state(
                    Gate {
                        running: false,
                        ..gate()
                    },
                    false,
                );
                let before = p.frames;
                for _ in 0..517 {
                    assert_eq!(p.frame([[0.0; 2]; 9]), [0.0; 2]);
                }
                assert_eq!(before, p.frames);
                c.begin_epoch(group);
                mix.begin_epoch(group);
                c.set_state(gate());
                mix.set_state(gate(), false);
                for i in 0..132300 {
                    if i == 1000 {
                        c.set_state(Gate {
                            on: false,
                            ..gate()
                        });
                        mix.set_state(
                            Gate {
                                on: false,
                                ..gate()
                            },
                            false,
                        );
                    }
                    if i == 2000 {
                        c.set_state(gate());
                        mix.set_state(gate(), false);
                    }
                    assert!(p.frame([[0.0; 2]; 9]).into_iter().all(f32::is_finite));
                }
            }
        });
        assert_eq!(c.stats().invalid, 0);
        assert_eq!(c.stats().retired, 32);
        assert!(
            c.shared
                .slots
                .iter()
                .all(|s| s.state.load(Ordering::Acquire) == FREE)
        );
        // Destruction of shared buffers is deliberately outside the frame audit.
        drop(p);
        drop(mix);
        drop(c);
    }
    #[test]
    fn numeric_publication_crosses_threads_without_pcm_ownership_transfer() {
        let (c, mix, mut processor) = graph();
        let shared = c.shared.clone();
        let start = Arc::new(std::sync::Barrier::new(2));
        let begin = start.clone();
        let worker = std::thread::spawn(move || {
            let mut c = c;
            begin.wait();
            for key in 0..4 {
                let time = mix.clock_frames();
                assert!(matches!(submit(&mut c, key, time), Submit::Queued { .. }));
            }
            c
        });
        start.wait();
        for _ in 0..256 {
            assert!(
                processor
                    .frame([[0.0; 2]; 9])
                    .into_iter()
                    .all(f32::is_finite)
            );
            std::thread::yield_now();
        }
        let c = worker.join().unwrap();
        for _ in 0..256 {
            processor.frame([[0.0; 2]; 9]);
        }
        assert_eq!(shared.pending.load(Ordering::Acquire), 0);
        assert_eq!(
            shared
                .slots
                .iter()
                .filter(|s| s.state.load(Ordering::Acquire) == ACTIVE)
                .count(),
            4
        );
        assert_eq!(c.stats().invalid, 0);
        println!(
            "crash numeric slots={} bytes; retained event state={} bytes; shared prepared data is context-owned",
            EVENTS * dsp::WORDS * 8,
            EVENTS * std::mem::size_of::<Option<dsp::Event>>()
        );
        const {
            assert!(EVENTS * dsp::WORDS * 8 <= 512 * 1024);
        }
        assert!(EVENTS * std::mem::size_of::<Option<dsp::Event>>() <= 1024 * 1024);
    }
}
