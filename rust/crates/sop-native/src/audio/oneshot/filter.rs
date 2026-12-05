//! The Web Audio biquad lowpass shared by the one-shot voices and the Source
//! horn, toot, boom, gun and reflection DSP. Moved verbatim out of
//! `oneshot.rs` (which re-exports it, so every native user is unchanged) so the
//! browser host can compile the Source toot DSP through #[path] without the
//! recorded-sound one-shot owner. Pure: no state beyond its two delay words.
const RATE: f64 = 44_100.0;
#[derive(Clone, Copy, Default)]
pub(crate) struct Filter {
    b: [f64; 3],
    a: [f64; 2],
    z: [f64; 2],
}
impl Filter {
    pub(crate) fn lowpass(hz: f64, q_db: f64) -> Self {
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
    pub(crate) fn retune_lowpass(&mut self,hz:f64,q_db:f64){let f=Self::lowpass(hz,q_db);self.b=f.b;self.a=f.a;}
    pub(crate) fn clear(&mut self) {
        self.z = [0.0; 2];
    }
    pub(crate) fn sample(&mut self, x: f64) -> f64 {
        let y = self.b[0] * x + self.z[0];
        self.z[0] = self.b[1] * x - self.a[0] * y + self.z[1];
        self.z[1] = self.b[2] * x - self.a[1] * y;
        y
    }
}
