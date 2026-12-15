//! Explicit controlled-endpoint facade. No native transport/actor producer.
use super::{DecodedMedia, dsp::Dsp, source, transport};
use crate::audio::{Sound, mixer, uniform};
use anyhow::{Result, ensure};
use sop_app::persistence::{
    Storage,
    preferences::radio_intent,
    radio_preferences::{ListenerId, MAX_LISTENERS, RadioPreferences, ResourceError},
};
use std::{any::Any, sync::Arc};

pub const MAX_CONTROLLED_BYTES: usize = 16 * 1024 * 1024;
/// The caller explicitly supplies a bounded, nonallocating reader at the media
/// node boundary and its actual immutable PCM owner. This is never LiveReady.
/// `bytes` attests the actual retained PCM size; the generic reader/owner must
/// obey that bound and retain the same bank. It is not inferred by inspecting an
/// arbitrary provider. Per-frame peek/consume must not allocate, block or retire
/// PCM owners. Real stream-ring/decoder qualification is deliberately absent.
pub struct ControlledEndpoint {
    reader: Box<dyn DecodedMedia + Send>,
    retained: Arc<dyn Any + Send + Sync>,
    bytes: usize,
}
impl ControlledEndpoint {
    pub fn new<R: DecodedMedia + Send + 'static, T: Any + Send + Sync>(
        reader: R,
        retained: Arc<T>,
        bytes: usize,
    ) -> Result<Self> {
        ensure!(
            (1..=MAX_CONTROLLED_BYTES).contains(&bytes),
            "controlled radio retained PCM budget"
        );
        Ok(Self {
            reader: Box::new(reader),
            retained,
            bytes,
        })
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Readiness {
    pub controlled_pcm: bool,
    pub live_transport: bool,
    pub live_decoder: bool,
}
const CONTROLLED: Readiness = Readiness {
    controlled_pcm: true,
    live_transport: false,
    live_decoder: false,
};

/// Valid only inside the source after-Weather/before-Sirens construction hook.
pub struct Construction<'a> {
    pub(in crate::audio) noise: Arc<[f32]>,
    pub(in crate::audio) mix: &'a mixer::Control,
    pub(in crate::audio) random: &'a mut u64,
    pub(in crate::audio) on: bool,
    pub(in crate::audio) radio_volume: f32,
}
pub struct Attachment {
    pub(in crate::audio) mixer: Arc<mixer::Shared>,
    pub(in crate::audio) owner: Owner,
    pub(in crate::audio) callback: Callback,
    pub(in crate::audio) link: transport::Link,
    pub(in crate::audio) retained: Arc<dyn Any + Send + Sync>,
}
pub(in crate::audio) struct Callback {
    dsp: Dsp,
    reader: Box<dyn DecodedMedia + Send>,
    poll: u8,
}
impl Callback {
    pub fn poll(&mut self) {
        if self.poll == 0 {
            self.reader.poll();
        }
        self.poll = (self.poll + 1) & 127;
    }
    pub fn frame(&mut self) -> [f32; 2] {
        self.dsp.frame(&mut *self.reader)
    }
}
pub struct Owner {
    controller: source::Controller,
    control: transport::Control,
    listener: ListenerId,
    bytes: usize,
    readiness: Readiness,
    initial_intent: bool,
}
pub struct PreparedAction<P> {
    inner: source::PreparedAction<transport::Permit<P>>,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Error {
    ForeignContext,
    Source(source::Error),
}
impl Construction<'_> {
    pub fn prepare(
        self,
        prefs: &mut RadioPreferences,
        store: &impl Storage,
        listener: ListenerId,
        hidden: bool,
        endpoint: ControlledEndpoint,
    ) -> Result<Attachment> {
        self.prepare_endpoint(prefs, store, listener, hidden, endpoint, CONTROLLED)
    }
    pub(super) fn prepare_live(
        self,
        prefs: &mut RadioPreferences,
        store: &impl Storage,
        listener: ListenerId,
        hidden: bool,
        reader: super::media::Reader,
        retained: Arc<super::media::Retained>,
    ) -> Result<Attachment> {
        let endpoint = ControlledEndpoint::new(reader, retained, super::media::Owner::pcm_bytes())?;
        self.prepare_endpoint(
            prefs,
            store,
            listener,
            hidden,
            endpoint,
            Readiness {
                controlled_pcm: false,
                live_transport: true,
                live_decoder: true,
            },
        )
    }
    fn prepare_endpoint(
        self,
        prefs: &mut RadioPreferences,
        store: &impl Storage,
        listener: ListenerId,
        hidden: bool,
        endpoint: ControlledEndpoint,
        readiness: Readiness,
    ) -> Result<Attachment> {
        // Exclusive preferences access reserves this exact registration without
        // mutating the source listener list before the selector draw.
        ensure!(
            prefs.listener_count() < MAX_LISTENERS,
            "radio listener capacity"
        );
        let (mut control, dsp) = transport::Control::new(self.noise)
            .map_err(|e| anyhow::anyhow!("radio preparation: {e:?}"))?;
        let saved = radio_intent(store);
        let mut constructor = ConstructorHost {
            mix: self.mix,
            random: self.random,
        };
        let mut controller = source::Controller::new(
            saved,
            prefs.policy(),
            &mut control.effects(&mut constructor),
        )
        .map_err(|e| anyhow::anyhow!("radio constructor: {e:?}"))?;
        assert!(control.bind_context(controller.context()));
        prefs
            .register(listener)
            .expect("exclusive listener reservation");
        controller
            .apply(
                source::Command::SetStreaming(self.on && !hidden && self.radio_volume > 0.),
                &mut control.effects(&mut constructor),
            )
            .expect("fresh controller has no external stream/effects and an empty reserved queue");
        // onFail dispatch is installed after initial streaming, as in Sound.start.
        // Later real media Fail effects delegate synchronously to the action host.
        Ok(Attachment {
            mixer: self.mix.shared.clone(),
            link: control.link(),
            owner: Owner {
                controller,
                control,
                listener,
                bytes: endpoint.bytes,
                readiness,
                initial_intent: saved,
            },
            callback: Callback {
                dsp,
                reader: endpoint.reader,
                poll: 0,
            },
            retained: endpoint.retained,
        })
    }
}
impl Owner {
    #[cfg(test)]
    pub(super) fn fill_test_queue(&self) {
        self.control.fill_test_queue();
    }
    pub(super) fn detach_car_namespace(&mut self) {
        // Native foreground keys end in 2. City keys start at slot + 3.
        self.controller.detach_car_namespace(0, 1);
    }
    pub fn controller(&self) -> &source::Controller {
        &self.controller
    }
    pub fn listener(&self) -> ListenerId {
        self.listener
    }
    pub fn readiness(&self) -> Readiness {
        self.readiness
    }
    pub(super) fn initial_intent(&self) -> bool {
        self.initial_intent
    }
    pub fn retained_pcm_bytes(&self) -> usize {
        self.bytes
    }
    pub fn stats(&self) -> transport::Stats {
        self.control.stats()
    }
    fn matches(&self, sound: &Sound) -> bool {
        sound
            .radio
            .as_ref()
            .is_some_and(|link| link.context() == self.controller.context())
    }
    pub fn prepare<E: source::Effects>(
        &mut self,
        command: source::Command,
        sound: &mut Sound,
        host: &mut E,
    ) -> std::result::Result<PreparedAction<E::Permit>, Error> {
        if !self.matches(sound) {
            return Err(Error::ForeignContext);
        }
        let mut context = ContextHost {
            mix: &sound.mix,
            random: &mut sound.random,
            host,
        };
        self.controller
            .prepare(command, &mut self.control.effects(&mut context))
            .map(|inner| PreparedAction { inner })
            .map_err(Error::Source)
    }
    pub fn commit<E: source::Effects>(
        &mut self,
        action: PreparedAction<E::Permit>,
        sound: &mut Sound,
        host: &mut E,
    ) -> source::Receipt {
        assert!(self.matches(sound), "foreign Sound after radio reservation");
        let mut context = ContextHost {
            mix: &sound.mix,
            random: &mut sound.random,
            host,
        };
        self.controller
            .commit(action.inner, &mut self.control.effects(&mut context))
    }
    pub fn apply<E: source::Effects>(
        &mut self,
        command: source::Command,
        sound: &mut Sound,
        host: &mut E,
    ) -> std::result::Result<source::Receipt, Error> {
        let action = self.prepare(command, sound, host)?;
        Ok(self.commit(action, sound, host))
    }
}
struct ConstructorHost<'a> {
    mix: &'a mixer::Control,
    random: &'a mut u64,
}
impl source::Effects for ConstructorHost<'_> {
    type Permit = ();
    fn reserve(&mut self, _: source::Budget) -> std::result::Result<(), ResourceError> {
        Ok(())
    }
    fn clock(&mut self, _: &mut ()) -> source::ContextFrame {
        source::ContextFrame::new(self.mix.clock_frames()).expect("source software context range")
    }
    fn random(&mut self, _: &mut ()) -> source::UnitRandom {
        source::UnitRandom::new(uniform(self.random)).unwrap()
    }
    fn emit(&mut self, _: &mut (), _: source::Effect) {
        unreachable!("fresh source constructor opens no station")
    }
    fn save_intent(&mut self, _: &mut (), _: bool) -> bool {
        unreachable!("source constructor never writes intent")
    }
    fn radio_intent(&mut self, _: &mut ()) -> bool {
        unreachable!("constructor canonical read precedes selection")
    }
    fn paused(&mut self, _: &mut (), _: source::StreamToken) -> bool {
        unreachable!("no constructed media")
    }
}
struct ContextHost<'a, E> {
    mix: &'a mixer::Control,
    random: &'a mut u64,
    host: &'a mut E,
}
impl<E: source::Effects> source::Effects for ContextHost<'_, E> {
    type Permit = E::Permit;
    fn reserve(&mut self, b: source::Budget) -> std::result::Result<Self::Permit, ResourceError> {
        self.host.reserve(b)
    }
    fn clock(&mut self, _: &mut Self::Permit) -> source::ContextFrame {
        source::ContextFrame::new(self.mix.clock_frames()).expect("source software context range")
    }
    fn random(&mut self, _: &mut Self::Permit) -> source::UnitRandom {
        source::UnitRandom::new(uniform(self.random)).unwrap()
    }
    fn emit(&mut self, p: &mut Self::Permit, e: source::Effect) {
        self.host.emit(p, e)
    }
    fn save_intent(&mut self, p: &mut Self::Permit, on: bool) -> bool {
        self.host.save_intent(p, on)
    }
    fn radio_intent(&mut self, p: &mut Self::Permit) -> bool {
        self.host.radio_intent(p)
    }
    fn paused(&mut self, p: &mut Self::Permit, s: source::StreamToken) -> bool {
        self.host.paused(p, s)
    }
}
