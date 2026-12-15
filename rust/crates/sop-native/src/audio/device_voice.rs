//! One cold heap transfer before Rodio's by-value normalization wrappers.
//! Keep the retained source DSP outside those nested stack frames. The concrete
//! wrapper preserves static dispatch and allocates nothing while sampling.
use super::Voice;
use rodio::Source;
use std::{
    sync::{Arc, Mutex},
    time::Duration,
};

type ReturnSlot = Arc<Mutex<Option<Box<Voice>>>>;
struct Published {
    voice: Option<Box<Voice>>,
    returned: ReturnSlot,
}
impl Drop for Published {
    fn drop(&mut self) {
        // The host can only read through Arc::get_mut after our last reference
        // is gone. No waiting or allocation, even on the driver thread.
        *self.returned.try_lock().expect("exclusive producer") = self.voice.take();
    }
}
struct DeviceVoice(Box<Published>);
impl DeviceVoice {
    fn new(voice: Box<Voice>, returned: ReturnSlot) -> Self {
        Self(Box::new(Published {
            voice: Some(voice),
            returned,
        }))
    }
}

#[inline(never)]
pub(super) fn publish(mixer: &rodio::mixer::Mixer, voice: Box<Voice>) -> ReturnSlot {
    let returned = ReturnSlot::default();
    add(mixer, DeviceVoice::new(voice, returned.clone()));
    returned
}
fn add(mixer: &rodio::mixer::Mixer, voice: DeviceVoice) {
    mixer.add(voice);
}
impl Iterator for DeviceVoice {
    type Item = f32;
    #[inline]
    fn next(&mut self) -> Option<f32> {
        self.0.voice.as_mut().unwrap().next()
    }
}
impl Source for DeviceVoice {
    #[inline]
    fn current_span_len(&self) -> Option<usize> {
        self.0.voice.as_ref().unwrap().current_span_len()
    }
    #[inline]
    fn channels(&self) -> rodio::ChannelCount {
        self.0.voice.as_ref().unwrap().channels()
    }
    #[inline]
    fn sample_rate(&self) -> rodio::SampleRate {
        self.0.voice.as_ref().unwrap().sample_rate()
    }
    #[inline]
    fn total_duration(&self) -> Option<Duration> {
        self.0.voice.as_ref().unwrap().total_duration()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::audio::{self, ForegroundCar, ForegroundFrame, ForegroundSubmission, Surface};
    use sop_app::sound::Gate;

    fn prepared() -> (audio::Sound, Voice) {
        let (mut sound, voice) = audio::traffic_test_support::context();
        sound.sync_source_state(
            Gate {
                running: true,
                on: true,
                playing: true,
            },
            false,
        );
        assert!(matches!(
            sound.foreground(ForegroundFrame {
                source_dt: 0.05,
                throttle: 0.6,
                surface: Some(Surface::Asphalt),
                wet: Some(0.),
                actor: Some(ForegroundCar {
                    key: 1,
                    kind: audio::EngineKind::Petrol,
                    vmax: 36.,
                    forward_speed: 6.,
                    speed: 6.,
                    lateral_slip: 2.,
                    two_wheels: false
                }),
            }),
            ForegroundSubmission::Queued { .. }
        ));
        (sound, voice)
    }

    #[test]
    fn whole_context_recreation_constructs_and_drops_on_512k_stack() {
        std::thread::Builder::new()
            .name("audio-context-512k".into())
            .stack_size(512 * 1024)
            .spawn(|| {
                for _ in 0..3 {
                    let (sound, voice, owner) = audio::Sound::prepare_context(
                        vec![],
                        audio::MixVolumes::default(),
                        false,
                        true,
                        17,
                        None::<
                            fn(
                                audio::RadioConstruction<'_>,
                            )
                                -> anyhow::Result<audio::RadioAttachment>,
                        >,
                    )
                    .unwrap();
                    assert!(owner.is_none());
                    assert!(
                        voice.weather.is_some()
                            && voice.passing.is_some()
                            && voice.ambience.is_some()
                            && voice.trams.is_some()
                            && voice.rotors.is_some()
                            && voice.toots.is_some()
                    );
                    assert!(voice.radio.is_none());
                    let mut expected = 17;
                    for _ in 0..(6615 + 799200 + 3) {
                        audio::uniform(&mut expected);
                    }
                    assert_eq!(
                        sound.random, expected,
                        "source initialization draw order changed"
                    );
                    let (mixer, mut output) =
                        rodio::mixer::mixer(2.try_into().unwrap(), 44100.try_into().unwrap());
                    publish(&mixer, voice);
                    for _ in 0..256 {
                        assert_eq!(output.next(), Some(0.));
                    }
                    // Same owner release order as the device path: callback first.
                    drop(output);
                    drop(mixer);
                    drop(sound);
                }
            })
            .unwrap()
            .join()
            .unwrap();
    }

    #[test]
    fn retired_output_returns_the_same_graph_once_and_continues_pcm() {
        let (_sound, voice) = prepared();
        let (_control, reference) = prepared();
        let mixer = || rodio::mixer::mixer(2.try_into().unwrap(), 44100.try_into().unwrap());
        let (control, mut expected) = mixer();
        control.add(reference);
        let mut voice = Box::new(voice);
        let address = std::ptr::from_ref(&*voice);
        for count in [0, 8192, 4096] {
            let (sink, mut actual) = mixer();
            let mut slot = publish(&sink, voice);
            for _ in 0..count {
                assert_eq!(
                    actual.next().unwrap().to_bits(),
                    expected.next().unwrap().to_bits()
                );
            }
            assert!(Arc::get_mut(&mut slot).is_none());
            drop(actual);
            drop(sink);
            let returned = Arc::get_mut(&mut slot).unwrap().get_mut().unwrap();
            voice = returned.take().unwrap();
            assert_eq!(address, std::ptr::from_ref(&*voice));
            assert!(returned.is_none());
        }
    }

    #[test]
    fn heap_publication_fits_small_stack_and_preserves_exact_source_pcm() {
        use std::mem::size_of;
        assert_eq!(size_of::<DeviceVoice>(), size_of::<usize>());
        assert!(size_of::<Voice>() > 48 * 1024);
        assert!(size_of::<rodio::source::UniformSourceIterator<DeviceVoice>>() < 256);
        eprintln!(
            "audio publication sizes: Sound={}, Voice={}, DeviceVoice={}, Uniform<DeviceVoice>={}",
            size_of::<audio::Sound>(),
            size_of::<Voice>(),
            size_of::<DeviceVoice>(),
            size_of::<rodio::source::UniformSourceIterator<DeviceVoice>>()
        );
        for rate in [44100, 48000] {
            let (_sound, voice) = prepared();
            // Construct on the calling thread, as production does before add.
            // The test thread receives only the true retained heap owner.
            let device = DeviceVoice::new(Box::new(voice), ReturnSlot::default());
            let mut actual = std::thread::Builder::new()
                .name("audio-publication-128k".into())
                .stack_size(128 * 1024)
                .spawn(move || {
                    let (mixer, output) =
                        rodio::mixer::mixer(2.try_into().unwrap(), rate.try_into().unwrap());
                    add(&mixer, device);
                    output
                })
                .unwrap()
                .join()
                .unwrap();
            let (_reference_sound, reference_voice) = prepared();
            let (mixer, mut expected) =
                rodio::mixer::mixer(2.try_into().unwrap(), rate.try_into().unwrap());
            mixer.add(reference_voice);
            let mut energy = 0.;
            for _ in 0..8192 {
                let a = actual.next().unwrap();
                let b = expected.next().unwrap();
                assert!(a.is_finite());
                assert_eq!(
                    a.to_bits(),
                    b.to_bits(),
                    "publication changed PCM at {rate}Hz"
                );
                energy += f64::from(a) * f64::from(a);
            }
            assert!(
                energy > 0.,
                "comparison must exercise actual audible source DSP"
            );
        }
    }
}
