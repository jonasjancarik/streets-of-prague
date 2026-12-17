//! Source shared footfall LP and two nonfeedback wall returns.
//! Shelter is an event send, not a live control on already triggered footfalls.
use super::oneshot::Filter;
const RATE: f64 = 44100.0;
const LENGTH: usize = 3266; // ceil(max source delay * rate) + interpolation safety.
const RETURNS: [[f64; 3]; 2] = [[0.031, 0.21, -0.3], [0.074, 0.13, 0.3]];
struct Tap {
    frames: usize,
    fraction: f64,
    gain: f32,
    mono: [f64; 4],
    stereo: [f64; 4],
}
pub(super) struct Reflections {
    ring: Vec<[f32; 2]>,
    at: usize,
    filters: [Filter; 2],
    taps: [Tap; 2],
}
impl Reflections {
    pub fn new() -> Self {
        Self {
            ring: vec![[0.0; 2]; LENGTH],
            at: 0,
            filters: [Filter::lowpass(3100.0, 0.7); 2],
            taps: RETURNS.map(|[seconds, gain, pan]| {
                // AudioParam setters coerce to float before the DSP sees the value.
                let delay = f64::from(seconds as f32) * RATE;
                let pan = f64::from(pan as f32);
                let m = (pan + 1.0) * std::f64::consts::FRAC_PI_4;
                let stereo = if pan <= 0.0 {
                    let a = (pan + 1.0) * std::f64::consts::FRAC_PI_2;
                    [1.0, a.cos(), 0.0, a.sin()]
                } else {
                    let a = pan * std::f64::consts::FRAC_PI_2;
                    [a.cos(), 0.0, a.sin(), 1.0]
                };
                Tap {
                    frames: delay as usize,
                    fraction: delay.fract(),
                    gain: gain as f32,
                    mono: [m.cos(), 0.0, m.sin(), 0.0],
                    stereo,
                }
            }),
        }
    }
    /// Explicit native retirement policy; source context hold/mute is separate.
    pub fn retire(&mut self) {
        self.ring.fill([0.0; 2]);
        self.filters.iter_mut().for_each(Filter::clear);
        self.at = 0;
    }
    pub fn frame(&mut self, input: [f32; 2], mono: bool) -> [f32; 2] {
        self.ring[self.at] =
            std::array::from_fn(|ch| self.filters[ch].sample(f64::from(input[ch])) as f32);
        let mut out = [0.0f32; 2];
        for tap in &self.taps {
            let newer = (self.at + LENGTH - tap.frames) % LENGTH;
            let older = (newer + LENGTH - 1) % LENGTH;
            let x: [f32; 2] = std::array::from_fn(|ch| {
                ((f64::from(self.ring[newer][ch]) * (1.0 - tap.fraction)
                    + f64::from(self.ring[older][ch]) * tap.fraction) as f32)
                    * tap.gain
            });
            let p = if mono { tap.mono } else { tap.stereo };
            out[0] += (f64::from(x[0]) * p[0] + f64::from(x[1]) * p[1]) as f32;
            out[1] += (f64::from(x[0]) * p[2] + f64::from(x[1]) * p[3]) as f32;
        }
        self.at = (self.at + 1) % LENGTH;
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::audio::{Clip, OneShots, Parameters, Voice, foreground, mixer, oneshot};
    use sop_app::sound::{Contact, EventStamp, FootfallInput, Footing, Gate};
    use std::sync::Arc;
    #[test]
    fn actual_source_footfall_returns_through_shared_city_graph() {
        let fixture: serde_json::Value =
            serde_json::from_str(include_str!("../../../../tests/fixtures/reflections.json"))
                .unwrap();
        for (tap, source) in RETURNS
            .iter()
            .zip(fixture["reflections"].as_array().unwrap())
        {
            for (i, v) in tap.iter().enumerate() {
                assert_eq!(*v, source[i].as_f64().unwrap());
            }
        }
        let probe = std::env::var_os("SOP_REFLECTION_PROBE_DIR").map(std::path::PathBuf::from);
        if let Some(p) = &probe {
            std::fs::create_dir_all(p).unwrap();
        }
        let mut worst = 0.0f64;
        for c in fixture["cases"].as_array().unwrap() {
            let channels = c["channels"].as_u64().unwrap();
            let bank_rate = c["rate"].as_f64().unwrap_or(RATE);
            let len = (c["seconds"].as_f64().unwrap() * bank_rate).round() as usize;
            let stereo: Vec<[f32; 2]> = (0..len)
                .map(|i| {
                    std::array::from_fn(|ch| {
                        let ch = if channels == 1 { 0 } else { ch };
                        (0.15
                            * (2.0 * std::f64::consts::PI * (330 + ch * 270) as f64 * i as f64
                                / bank_rate)
                                .sin()
                            + 0.05
                                * (2.0 * std::f64::consts::PI * 4100.0 * i as f64 / bank_rate)
                                    .sin()) as f32
                    })
                })
                .collect();
            let mono = stereo.iter().map(|x| (x[0] + x[1]) * 0.5).collect();
            let mut clips = vec![Clip::silent(); 7];
            clips[oneshot::FEET] = Clip {
                samples: Arc::new(mono),
                stereo: Arc::new(stereo),
                rate: bank_rate as u32,
                channels: channels as u8,
                crash_common: None,
            };
            let (mix, processor) = mixer::Control::with_settings(
                mixer::Volumes::default(),
                c["anc"].as_bool().unwrap_or(false),
                true,
            )
            .unwrap();
            let (_foreground, dsp) = foreground::Foreground::new(7);
            let mut events = OneShots::new(&clips);
            if channels != 1 {
                assert!(!events.reflections_ready());
                events.set_state(
                    Gate {
                        running: true,
                        on: true,
                        playing: true,
                    },
                    false,
                    false,
                );
                assert!(matches!(
                    events.footfall(
                        EventStamp {
                            epoch: 0,
                            sequence: 0
                        },
                        FootfallInput {
                            kind: Contact::Step,
                            strength: 0.5,
                            footing: Some(Footing::Hard),
                            shelter: Some(1.0),
                            third: false,
                            reflections_ready: true
                        },
                        || panic!("unqualified stereo must reject before RNG")
                    ),
                    oneshot::Submit::Dropped(sop_app::sound::NotPlayed::ReflectionsNotReady)
                ));
                continue;
            }
            events.attach_mix(mix.shared.clone());
            let gate = Gate {
                running: true,
                on: true,
                playing: true,
            };
            mix.set_state(gate, false);
            events.set_state(gate, false, false);
            let mut voice = Voice::with_shots(
                Arc::new(clips),
                Arc::new(Parameters::default()),
                events.shared.clone(),
                dsp,
                processor,
            );
            let count = c["length"].as_u64().unwrap() as usize;
            let mut output = Vec::with_capacity(count * 2);
            let commands = c["events"].as_array().unwrap();
            let mut at = 0;
            oneshot::audit_allocations(|| {
                for i in 0..count {
                    while at < commands.len() && commands[at]["frame"].as_u64() == Some(i as u64) {
                        let e = &commands[at];
                        let kind = if e["kind"] == "land" {
                            Contact::Land
                        } else {
                            Contact::Step
                        };
                        let footing = match e["footing"].as_str().unwrap() {
                            "hard" => Footing::Hard,
                            "grass" => Footing::Grass,
                            "snow" => Footing::Snow,
                            "gravel" => Footing::Gravel,
                            _ => panic!(),
                        };
                        assert!(matches!(
                            events.footfall(
                                EventStamp {
                                    epoch: 0,
                                    sequence: at as u64
                                },
                                FootfallInput {
                                    kind,
                                    strength: e["strength"].as_f64().unwrap(),
                                    footing: Some(footing),
                                    shelter: e["shelter"].as_f64(),
                                    third: false,
                                    reflections_ready: events.reflections_ready()
                                },
                                || 0.5
                            ),
                            oneshot::Submit::Queued(_)
                        ));
                        at += 1;
                    }
                    output.push(voice.next().unwrap());
                    output.push(voice.next().unwrap());
                }
            });
            for s in c["samples"].as_array().unwrap() {
                let i = s["frame"].as_u64().unwrap() as usize;
                for ch in 0..2 {
                    worst = worst.max(
                        (f64::from(output[i * 2 + ch]) - s["output"][ch].as_f64().unwrap()).abs(),
                    );
                }
            }
            if let Some(p) = &probe {
                std::fs::write(
                    p.join(format!("native-{}.f32", c["name"].as_str().unwrap())),
                    output
                        .iter()
                        .flat_map(|v| v.to_le_bytes())
                        .collect::<Vec<_>>(),
                )
                .unwrap();
            }
        }
        eprintln!("reflection shared graph max sample error {worst}");
        assert!(worst < 0.00002, "source footfall reflection drift {worst}");
    }
}
