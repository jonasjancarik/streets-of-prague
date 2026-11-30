// Copyright 2012 The Chromium Authors
// Copyright 2015 The Chromium Authors
//
// Redistribution and use in source and binary forms, with or without
// modification, are permitted provided that the following conditions are
// met:
//
//    * Redistributions of source code must retain the above copyright
// notice, this list of conditions and the following disclaimer.
//    * Redistributions in binary form must reproduce the above
// copyright notice, this list of conditions and the following disclaimer
// in the documentation and/or other materials provided with the
// distribution.
//    * Neither the name of Google LLC nor the names of its
// contributors may be used to endorse or promote products derived from
// this software without specific prior written permission.
//
// THIS SOFTWARE IS PROVIDED BY THE COPYRIGHT HOLDERS AND CONTRIBUTORS
// "AS IS" AND ANY EXPRESS OR IMPLIED WARRANTIES, INCLUDING, BUT NOT
// LIMITED TO, THE IMPLIED WARRANTIES OF MERCHANTABILITY AND FITNESS FOR
// A PARTICULAR PURPOSE ARE DISCLAIMED. IN NO EVENT SHALL THE COPYRIGHT
// OWNER OR CONTRIBUTORS BE LIABLE FOR ANY DIRECT, INDIRECT, INCIDENTAL,
// SPECIAL, EXEMPLARY, OR CONSEQUENTIAL DAMAGES (INCLUDING, BUT NOT
// LIMITED TO, PROCUREMENT OF SUBSTITUTE GOODS OR SERVICES; LOSS OF USE,
// DATA, OR PROFITS; OR BUSINESS INTERRUPTION) HOWEVER CAUSED AND ON ANY
// THEORY OF LIABILITY, WHETHER IN CONTRACT, STRICT LIABILITY, OR TORT
// (INCLUDING NEGLIGENCE OR OTHERWISE) ARISING IN ANY WAY OUT OF THE USE
// OF THIS SOFTWARE, EVEN IF ADVISED OF THE POSSIBILITY OF SUCH DAMAGE.

//! Narrow worker-only adaptation of media::SincResampler at Chrome158 revision
//! 1de57fa19722fa6d6841d4f596c394d015580656. AudioBus selects request_frames=64,
//! a 32-tap kernel with 33 retained phases. Only current mono tram WAV rates
//! 22050/32000 ->44100 are admitted. No streaming or callback use.
//! Primary sources: https://chromium.googlesource.com/chromium/src/+/1de57fa19722fa6d6841d4f596c394d015580656/media/base/sinc_resampler.cc
//! and that revision's LICENSE + AudioBus::TryCreateBySampleRateConverting.
use super::recordings::{Error, Failure, Name, RATE};
pub(super) fn convert(
    name: Name,
    input: &[f32],
    rate: u32,
    frames: usize,
) -> Result<Vec<f32>, Error> {
    let bad = || Error {
        clip: name,
        kind: Failure::UnqualifiedResampling,
        detail: "only bounded current mono 22050/32000 ->44100 profile admitted".into(),
    };
    if !matches!(rate, 22050 | 32000)
        || input.is_empty()
        || input.len() > rate as usize * 16
        || frames > RATE as usize * 16
        || input.iter().any(|v| !v.is_finite())
    {
        return Err(bad());
    }
    let ratio = f64::from(rate) / f64::from(RATE);
    if frames != (input.len() as f64 / ratio) as usize {
        return Err(bad());
    }
    let mut kernel = [[0f32; 32]; 33];
    for (phase, k) in kernel.iter_mut().enumerate() {
        let offset = phase as f32 / 32.;
        for (i, coefficient) in k.iter_mut().enumerate() {
            let pre = std::f32::consts::PI * (i as f32 - 16. - offset);
            let x = f64::from((i as f32 - offset) / 32.);
            let window = (0.42 - 0.5 * (2. * std::f64::consts::PI * x).cos()
                + 0.08 * (4. * std::f64::consts::PI * x).cos()) as f32;
            let sinc = if pre == 0. {
                0.9
            } else {
                (0.9 * f64::from(pre)).sin() / f64::from(pre)
            };
            *coefficient = (f64::from(window) * sinc) as f32;
        }
    }
    let mut output = Vec::with_capacity(frames);
    let mut position = 0.;
    let mut base = 0isize;
    let mut block = 48.;
    for _ in 0..frames {
        // Preserve the source virtual-index subtraction: the first 64-frame
        // request has 48 usable frames; subsequent requests each provide64.
        // Direct bounded immutable indexing replaces its copied overlap buffer.
        if position >= block {
            position -= block;
            base += block as isize;
            block = 64.;
        }
        let integer = position as usize;
        let phase = (position - integer as f64) * 32.;
        let i = phase as usize;
        let blend = phase - i as f64;
        let mut sums = [0f32; 2];
        for j in 0..32 {
            let at = base + integer as isize + j as isize - 16;
            let sample = usize::try_from(at)
                .ok()
                .and_then(|n| input.get(n))
                .copied()
                .unwrap_or(0.);
            sums[0] += sample * kernel[i][j];
            sums[1] += sample * kernel[i + 1][j];
        }
        output.push(((1. - blend) * f64::from(sums[0]) + blend * f64::from(sums[1])) as f32);
        position += ratio;
    }
    Ok(output)
}
