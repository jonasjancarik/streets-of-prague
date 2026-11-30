/*
 * Copyright (C) 2013 Google Inc. All rights reserved.
 *
 * Redistribution and use in source and binary forms, with or without
 * modification, are permitted provided that the following conditions are met:
 *
 *     * Redistributions of source code must retain the above copyright
 * notice, this list of conditions and the following disclaimer.
 *     * Redistributions in binary form must reproduce the above
 * copyright notice, this list of conditions and the following disclaimer
 * in the documentation and/or other materials provided with the distribution.
 *     * Neither the name of Google Inc. nor the names of its
 * contributors may be used to endorse or promote products derived from
 * this software without specific prior written permission.
 *
 * THIS SOFTWARE IS PROVIDED BY THE COPYRIGHT HOLDERS AND CONTRIBUTORS "AS IS"
 * AND ANY EXPRESS OR IMPLIED WARRANTIES, INCLUDING, BUT NOT LIMITED TO, THE
 * IMPLIED WARRANTIES OF MERCHANTABILITY AND FITNESS FOR A PARTICULAR PURPOSE
 * ARE DISCLAIMED. IN NO EVENT SHALL THE COPYRIGHT OWNER OR CONTRIBUTORS BE
 * LIABLE FOR ANY DIRECT, INDIRECT, INCIDENTAL, SPECIAL, EXEMPLARY, OR
 * CONSEQUENTIAL DAMAGES (INCLUDING, BUT NOT LIMITED TO, PROCUREMENT OF
 * SUBSTITUTE GOODS OR SERVICES; LOSS OF USE, DATA, OR PROFITS; OR BUSINESS
 * INTERRUPTION) HOWEVER CAUSED AND ON ANY THEORY OF LIABILITY, WHETHER IN
 * CONTRACT, STRICT LIABILITY, OR TORT (INCLUDING NEGLIGENCE OR OTHERWISE)
 * ARISING IN ANY WAY OUT OF THE USE OF THIS SOFTWARE, EVEN IF ADVISED OF THE
 * POSSIBILITY OF SUCH DAMAGE.
 */
//! Streaming adaptation of Blink UpSampler/DownSampler's exact 2x kernels.
//! Source links and scalar-convolution differences are recorded in the DSP notes.
use std::f64::consts::PI;
pub(super) struct Prepared {
    up: [f32; 128],
    down: [f32; 128],
    curve: [f32; 1025],
}
impl Prepared {
    pub fn new() -> Self {
        let window = |x: f64| 0.42 - 0.5 * (2.0 * PI * x).cos() + 0.08 * (4.0 * PI * x).cos();
        Self {
            up: std::array::from_fn(|i| {
                let s = PI * (i as f64 - 63.5);
                (s.sin() / s * window((i as f64 + 0.5) / 128.0)) as f32
            }),
            down: std::array::from_fn(|j| {
                let i = (j * 2 + 1) as f64;
                let s = 0.5 * PI * (i - 128.0);
                (0.5 * s.sin() / s * window(i / 256.0)) as f32
            }),
            curve: super::recipe::saturate(),
        }
    }
    fn shape(&self, x: f32) -> f32 {
        let p = ((x + 1.0) * 512.0).clamp(0.0, 1024.0);
        let i = p as usize;
        self.curve[i] + (p - i as f32) * (self.curve[(i + 1).min(1024)] - self.curve[i])
    }
}
#[derive(Clone, Copy)]
pub(super) struct Shaper {
    input: [f32; 128],
    odd: [f32; 128],
    even: [f32; 128],
    previous: f32,
    at: usize,
}
impl Default for Shaper {
    fn default() -> Self {
        Self {
            input: [0.0; 128],
            odd: [0.0; 128],
            even: [0.0; 128],
            previous: 0.0,
            at: 0,
        }
    }
}
impl Shaper {
    pub fn sample(&mut self, x: f32, p: &Prepared) -> f32 {
        let n = self.at;
        self.input[n] = x;
        let even = p.shape(self.input[(n + 128 - 64) % 128]);
        let odd = p.shape(
            (0..128)
                .map(|i| f64::from(p.up[i]) * f64::from(self.input[(n + 128 - i) % 128]))
                .sum::<f64>() as f32,
        );
        self.even[n] = even;
        self.odd[n] = self.previous;
        let y = (0..128)
            .map(|i| f64::from(p.down[i]) * f64::from(self.odd[(n + 128 - i) % 128]))
            .sum::<f64>() as f32
            + 0.5 * self.even[(n + 128 - 64) % 128];
        self.previous = odd;
        self.at = (n + 1) % 128;
        y
    }
}
