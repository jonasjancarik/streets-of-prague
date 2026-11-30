/*
 * Adapted from Chromium/Blink DynamicsCompressor (Google Inc., 2011).
 * Copyright (C) 2011 Google Inc. All rights reserved.
 *
 * Redistribution and use in source and binary forms, with or without
 * modification, are permitted provided that the following conditions
 * are met:
 * 1. Redistributions of source code must retain the above copyright
 *    notice, this list of conditions and the following disclaimer.
 * 2. Redistributions in binary form must reproduce the above copyright
 *    notice, this list of conditions and the following disclaimer in the
 *    documentation and/or other materials provided with the distribution.
 * 3. Neither the name of Apple Computer, Inc. ("Apple") nor the names of
 *    its contributors may be used to endorse or promote products derived
 *    from this software without specific prior written permission.
 *
 * THIS SOFTWARE IS PROVIDED BY APPLE AND ITS CONTRIBUTORS "AS IS" AND ANY
 * EXPRESS OR IMPLIED WARRANTIES, INCLUDING, BUT NOT LIMITED TO, THE IMPLIED
 * WARRANTIES OF MERCHANTABILITY AND FITNESS FOR A PARTICULAR PURPOSE ARE
 * DISCLAIMED. IN NO EVENT SHALL APPLE OR ITS CONTRIBUTORS BE LIABLE FOR ANY
 * DIRECT, INDIRECT, INCIDENTAL, SPECIAL, EXEMPLARY, OR CONSEQUENTIAL DAMAGES
 * (INCLUDING, BUT NOT LIMITED TO, PROCUREMENT OF SUBSTITUTE GOODS OR SERVICES;
 * LOSS OF USE, DATA, OR PROFITS; OR BUSINESS INTERRUPTION) HOWEVER CAUSED AND
 * ON ANY THEORY OF LIABILITY, WHETHER IN CONTRACT, STRICT LIABILITY, OR TORT
 * (INCLUDING NEGLIGENCE OR OTHERWISE) ARISING IN ANY WAY OUT OF THE USE OF
 * THIS SOFTWARE, EVEN IF ADVISED OF THE POSSIBILITY OF SUCH DAMAGE.
 */
//! Fixed source Sound.start preset, stereo linked; not a peak-limiter substitute.
//! Primary algorithm/provenance and binary redistribution notice are documented
//! in docs/rust-compressor.md. Standard scalar libm is qualified against Chrome.
const RATE: f32 = 44100.0;
const RING: usize = 1024;
const HALF_PI: f32 = std::f32::consts::FRAC_PI_2;
fn db(x: f32) -> f32 {
    20.0 * x.log10()
}
fn linear(x: f32) -> f32 {
    10.0f32.powf(0.05 * x)
}
fn finite(x: f32, fallback: f32) -> f32 {
    if x.is_finite() { x } else { fallback }
}
fn flush(x: f32) -> f32 {
    if x.abs() < f32::MIN_POSITIVE { 0.0 } else { x }
}
#[derive(Clone, Copy)]
struct Curve {
    threshold: f32,
    knee_threshold: f32,
    db_knee_threshold: f32,
    db_yknee: f32,
    k: f32,
}
impl Curve {
    fn new() -> Self {
        let mut c = Self {
            threshold: linear(-14.0),
            knee_threshold: linear(-14.0 + 30.0),
            db_knee_threshold: -14.0 + 30.0,
            db_yknee: 0.0,
            k: 5.0,
        };
        let x = c.knee_threshold;
        let x2 = (f64::from(x) * 1.001) as f32;
        let db_x2 = db(x2);
        let (mut lo, mut hi) = (0.1f32, 10000.0f32);
        for _ in 0..15 {
            let slope = (db(c.knee(x2, c.k)) - db(c.knee(x, c.k))) / (db_x2 - c.db_knee_threshold);
            if slope < 0.25 {
                hi = c.k
            } else {
                lo = c.k
            }
            c.k = (lo * hi).sqrt();
        }
        c.db_yknee = db(c.knee(c.knee_threshold, c.k));
        c
    }
    fn knee(&self, x: f32, k: f32) -> f32 {
        if x < self.threshold {
            x
        } else {
            self.threshold + (1.0 - (f64::from(-k * (x - self.threshold))).exp() as f32) / k
        }
    }
    fn saturate(&self, x: f32) -> f32 {
        if x < self.knee_threshold {
            self.knee(x, self.k)
        } else {
            linear(self.db_yknee + 0.25 * (db(x) - self.db_knee_threshold))
        }
    }
}
pub(super) struct Compressor {
    curve: Curve,
    ring: [[f32; 2]; RING],
    read: usize,
    write: usize,
    division: usize,
    detector: f32,
    gain: f32,
    max_attack: f32,
    desired: f32,
    rate: f32,
    makeup: f32,
    release: [f32; 5],
    meter: f32,
    meter_alpha: f32,
}
impl Compressor {
    #[allow(
        clippy::excessive_precision,
        reason = "Retain the original Chromium float coefficient spellings for source review"
    )]
    pub fn new() -> Self {
        let curve = Curve::new();
        let release_frames = RATE * 0.25;
        let (z1, z2, z3, z4) = (0.09f32, 0.16f32, 0.42f32, 0.98f32);
        let release = [
            release_frames
                * (0.9999999999999998f32 * z1 + 1.8432219684323923e-16f32 * z2
                    - 1.9373394351676423e-16f32 * z3
                    + 8.824516011816245e-18f32 * z4),
            release_frames
                * (-1.5788320352845888f32 * z1 + 2.3305837032074286f32 * z2
                    - 0.9141194204840429f32 * z3
                    + 0.1623677525612032f32 * z4),
            release_frames
                * (0.5334142869106424f32 * z1 - 1.272736789213631f32 * z2
                    + 0.9258856042207512f32 * z3
                    - 0.18656310191776226f32 * z4),
            release_frames
                * (0.08783463138207234f32 * z1 - 0.1694162967925622f32 * z2
                    + 0.08588057951595272f32 * z3
                    - 0.00429891410546283f32 * z4),
            release_frames
                * (-0.042416883008123074f32 * z1 + 0.1115693827987602f32 * z2
                    - 0.09764676325265872f32 * z3
                    + 0.028494263462021576f32 * z4),
        ];
        Self {
            curve,
            ring: [[0.0; 2]; RING],
            read: 0,
            write: (0.006f32 * RATE) as usize,
            division: 0,
            detector: 0.0,
            gain: 1.0,
            max_attack: -1.0,
            desired: 0.0,
            rate: 0.0,
            makeup: (1.0 / curve.saturate(1.0)).powf(0.6),
            release,
            meter: 1.0,
            meter_alpha: (1.0 - (-1.0 / (0.325 * RATE as f64)).exp()) as f32,
        }
    }
    fn division(&mut self) {
        self.detector = finite(self.detector, 1.0);
        self.desired = self.detector.asin() / HALF_PI;
        let releasing = self.desired > self.gain;
        let mut difference = if self.desired == 0.0 {
            if releasing { -1.0 } else { 1.0 }
        } else {
            db(self.gain / self.desired)
        };
        if releasing {
            self.max_attack = -1.0;
            difference = finite(difference, -1.0);
            let x = 0.25 * (difference.clamp(-12.0, 0.0) + 12.0);
            let x2 = x * x;
            let x3 = x2 * x;
            let x4 = x2 * x2;
            let [a, b, c, d, e] = self.release;
            let frames = a + b * x + c * x2 + d * x3 + e * x4;
            self.rate = linear(5.0 / frames);
        } else {
            difference = finite(difference, 1.0);
            if self.max_attack == -1.0 || self.max_attack < difference {
                self.max_attack = difference
            }
            let effective = 0.5f32.max(self.max_attack);
            self.rate = 1.0 - (0.25 / effective).powf(1.0 / (0.003f32 * RATE));
        }
    }
    pub fn frame(&mut self, input: [f32; 2]) -> [f32; 2] {
        if self.division == 0 {
            self.division();
        }
        self.ring[self.write] = input;
        let amplitude = input[0].abs().max(input[1].abs());
        let shaped = self.curve.saturate(amplitude);
        let attenuation = if amplitude <= 0.0001 {
            1.0
        } else {
            shaped / amplitude
        };
        let attenuation_db = 2.0f32.max(-db(attenuation));
        let rate = if attenuation > self.detector {
            linear(attenuation_db / (0.0025f32 * RATE)) - 1.0
        } else {
            1.0
        };
        self.detector += (attenuation - self.detector) * rate;
        self.detector = finite(self.detector.min(1.0), 1.0);
        if self.rate < 1.0 {
            self.gain += (self.desired - self.gain) * self.rate
        } else {
            self.gain = (self.gain * self.rate).min(1.0);
        }
        let warped = (f64::from(HALF_PI * self.gain)).sin() as f32;
        let gain = self.makeup * warped;
        let db_gain = db(warped);
        if db_gain < self.meter {
            self.meter = db_gain
        } else {
            self.meter += (db_gain - self.meter) * self.meter_alpha;
        }
        let output = self.ring[self.read].map(|x| x * gain);
        self.read = (self.read + 1) & (RING - 1);
        self.write = (self.write + 1) & (RING - 1);
        self.division = (self.division + 1) % 32;
        if self.division == 0 {
            self.detector = flush(self.detector);
            self.gain = flush(self.gain);
        }
        output
    }
    pub fn reduction_db(&self) -> f32 {
        self.meter
    }
    pub fn clear_delay(&mut self) {
        self.ring.fill([0.0; 2]);
    }
    pub fn reset(&mut self) {
        self.ring.fill([0.0; 2]);
        self.read = 0;
        self.write = (0.006f32 * RATE) as usize;
        self.division = 0;
        self.detector = 0.0;
        self.gain = 1.0;
        self.max_attack = -1.0;
        self.meter = 1.0;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn input(c: &serde_json::Value, i: usize) -> [f32; 2] {
        let rate = f64::from(RATE);
        let at = i as f64;
        let (l, r) = match c["kind"].as_str().unwrap() {
            "impulse" if i == 0 => (1.0, 0.1),
            "sine" => {
                let l = c["amplitude"].as_f64().unwrap()
                    * (2.0 * std::f64::consts::PI * c["hz"].as_f64().unwrap() * at / rate).sin();
                (l, l * 0.1)
            }
            "steps" => {
                let l = if at >= rate * 0.25 && at < rate * 0.75 {
                    1.0
                } else {
                    0.01
                } * (2.0 * std::f64::consts::PI * c["hz"].as_f64().unwrap() * at / rate)
                    .sin();
                (l, l * 0.1)
            }
            "stereo" => (
                0.8 * (2.0 * std::f64::consts::PI * 200.0 * at / rate).sin(),
                0.02 * (2.0 * std::f64::consts::PI * 400.0 * at / rate).sin(),
            ),
            "alternating" => {
                if ((at / (rate * 0.025)).floor() as usize).is_multiple_of(2) {
                    (0.7, 0.0)
                } else {
                    (0.0, 0.7)
                }
            }
            _ => (0.0, 0.0),
        };
        [l as f32, r as f32]
    }
    #[test]
    fn actual_browser_default_parameters_and_output_samples() {
        let f: serde_json::Value =
            serde_json::from_slice(include_bytes!("../../../../tests/fixtures/compressor.json"))
                .unwrap();
        for c in f["cases"].as_array().unwrap() {
            let mut compressor = Compressor::new();
            let samples = c["samples"].as_array().unwrap();
            let mut at = 0;
            assert_eq!(c["parameters"]["threshold"], -14.0);
            assert_eq!(c["parameters"]["ratio"], 4.0);
            assert_eq!(c["parameters"]["knee"], 30.0);
            for i in 0..c["length"].as_u64().unwrap() as usize {
                let source = input(c, i);
                let output = compressor.frame(source);
                if at < samples.len() && samples[at]["frame"] == i {
                    for channel in 0..2 {
                        let expected = samples[at]["output"][channel].as_f64().unwrap() as f32;
                        assert!(
                            (source[channel]
                                - samples[at]["input"][channel].as_f64().unwrap() as f32)
                                .abs()
                                < 1e-6
                        );
                        assert!(
                            (output[channel] - expected).abs() <= 2e-5 + expected.abs() * 1e-5,
                            "{} {i} {channel}: {} != {expected}",
                            c["name"],
                            output[channel]
                        );
                    }
                    at += 1;
                }
            }
            assert_eq!(at, samples.len());
            // OfflineAudioContext renders a complete final 128-frame quantum,
            // although its returned AudioBuffer is truncated to requested length.
            let length = c["length"].as_u64().unwrap() as usize;
            for _ in length..length.div_ceil(128) * 128 {
                compressor.frame([0.0; 2]);
            }
            assert!(
                (compressor.reduction_db() - c["reduction_db"].as_f64().unwrap() as f32).abs()
                    < 0.003,
                "{} meter: {} != {}",
                c["name"],
                compressor.reduction_db(),
                c["reduction_db"]
            );
        }
    }
    #[test]
    fn offline_source_compressor_probe_no_device() {
        let Ok(dir) = std::env::var("SOP_COMPRESSOR_PROBE_DIR") else {
            return;
        };
        let dir = std::path::Path::new(&dir);
        let metadata: serde_json::Value =
            serde_json::from_slice(&std::fs::read(dir.join("metadata.json")).unwrap()).unwrap();
        for c in metadata["cases"].as_array().unwrap() {
            let name = c["name"].as_str().unwrap();
            let input = std::fs::read(dir.join(format!("input-{name}.f32"))).unwrap();
            let mut compressor = Compressor::new();
            let pcm: Vec<_> = input
                .as_chunks::<8>()
                .0
                .iter()
                .flat_map(|b| {
                    compressor.frame([
                        f32::from_le_bytes(b[..4].try_into().unwrap()),
                        f32::from_le_bytes(b[4..].try_into().unwrap()),
                    ])
                })
                .collect();
            assert!(pcm.iter().all(|x| x.is_finite()));
            std::fs::write(
                dir.join(format!("native-{name}.f32")),
                pcm.iter().flat_map(|v| v.to_le_bytes()).collect::<Vec<_>>(),
            )
            .unwrap();
        }
    }
    #[test]
    fn fixed_lookahead_stereo_linking_reset_and_no_allocations() {
        let mut c = Compressor::new();
        let mut first = None;
        for i in 0..1024 {
            let x = c.frame(if i == 0 { [1.0, 0.1] } else { [0.0; 2] });
            if x[0] != 0.0 {
                first = Some(i);
                assert!((x[0] / x[1] - 10.0).abs() < 1e-5);
            }
        }
        assert_eq!(first, Some(264));
        c.reset();
        assert_eq!(c.frame([0.0; 2]), [0.0; 2]);
        super::super::oneshot::audit_allocations(|| {
            for i in 0..44100 {
                std::hint::black_box(c.frame([if i % 100 < 50 { 0.5 } else { -0.5 }, 0.01]));
            }
            c.reset();
            std::hint::black_box(c.frame([0.0; 2]));
        });
    }
}
