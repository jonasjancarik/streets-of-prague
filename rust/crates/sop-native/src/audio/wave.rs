//! Retained procedural Fourier bands; no callback transcendental work.
const RATE: f64 = 44100.0;
const SIZE: usize = 4096;
#[derive(Clone, Copy)]
pub(super) enum Shape {
    Saw,
    Square,
}
fn coefficient(shape: Shape, n: usize) -> f64 {
    let p = 2.0f32 / (n as f32 * std::f32::consts::PI);
    f64::from(match shape {
        Shape::Saw => p * if n % 2 == 1 { 1.0 } else { -1.0 },
        Shape::Square => {
            if n % 2 == 1 {
                2.0 * p
            } else {
                0.0
            }
        }
    })
}
fn lookup(wave: &[f32], phase: f64) -> f64 {
    let p = phase * SIZE as f64;
    let i = p as usize;
    let k = f64::from(p as f32) - i as f64;
    f64::from(wave[i % SIZE]) * (1.0 - k) + f64::from(wave[(i + 1) % SIZE]) * k
}
pub(super) struct WaveBank<const N: usize> {
    tables: [Vec<f32>; N],
    weights: Vec<[f32; N]>,
    minimum: f64,
    inverse_step: f64,
}
/// Source oscillator phase increments are float table-frame values, accumulated
/// in double precision; dividing only afterwards retains that pitch behavior.
pub(crate) fn advance(phase: f64, hz: f64) -> f64 {
    (phase + f64::from((hz as f32) * (SIZE as f32 / RATE as f32)) / SIZE as f64).fract()
}
impl<const N: usize> WaveBank<N> {
    pub fn retained_heap_bytes(&self) -> usize {
        self.tables
            .iter()
            .map(|t| t.capacity() * std::mem::size_of::<f32>())
            .sum::<usize>()
            + self.weights.capacity() * std::mem::size_of::<[f32; N]>()
    }
    /// What `new(_, _, minimum, maximum, step)` allocates, before it runs: its
    /// exact-size `tables` (N x SIZE f32) and `weights` (`0..=count` rows)
    /// collects. Hosts prepay this; `retained_heap_bytes` reports the same
    /// parts afterwards. Overflow saturates so an invoice refuses, never shrinks.
    pub fn heap_bytes_bound(minimum: f64, maximum: f64, step: f64) -> usize {
        let rows = (((maximum - minimum) / step).round() as usize).saturating_add(1);
        N.saturating_mul(SIZE)
            .saturating_mul(std::mem::size_of::<f32>())
            .saturating_add(rows.saturating_mul(std::mem::size_of::<[f32; N]>()))
    }
    pub fn new(shape: Shape, first: usize, minimum: f64, maximum: f64, step: f64) -> Self {
        assert!(N >= 2 && maximum > minimum && step > 0.0);
        let peak_index = match shape {
            Shape::Saw => 2047.0,
            Shape::Square => 1.0,
        };
        let peak = (1..2048)
            .map(|n| {
                coefficient(shape, n)
                    * (2.0 * std::f64::consts::PI * n as f64 * peak_index / SIZE as f64).sin()
            })
            .sum::<f64>()
            .abs();
        let tables = std::array::from_fn(|band| {
            let partials = (2048.0 * 2.0f64.powf(-((band + first) as f64) / 3.0)) as usize;
            (0..SIZE)
                .map(|i| {
                    let p = 2.0 * std::f64::consts::PI * i as f64 / SIZE as f64;
                    (1..=partials)
                        .map(|n| coefficient(shape, n) * (n as f64 * p).sin())
                        .sum::<f64>()
                        / peak
                })
                .map(|v| v as f32)
                .collect()
        });
        let last = first + N - 1;
        let count = ((maximum - minimum) / step).round() as usize;
        let weights = (0..=count)
            .map(|i| {
                let hz = (minimum + i as f64 * step) as f32;
                let pitch = (1.0 + 3.0 * (hz / (RATE as f32 / SIZE as f32)).log2())
                    .clamp(first as f32, last as f32);
                let band = (pitch as usize).min(last - 1);
                let k = pitch - band as f32;
                let mut out = [0.0; N];
                out[band - first] = 1.0 - k;
                out[band + 1 - first] = k;
                out
            })
            .collect();
        Self {
            tables,
            weights,
            minimum,
            inverse_step: 1.0 / step,
        }
    }
    pub fn sample(&self, hz: f64, phase: f64) -> f64 {
        let p =
            ((hz - self.minimum) * self.inverse_step).clamp(0.0, (self.weights.len() - 1) as f64);
        let i = (p as usize).min(self.weights.len() - 2);
        let k = (p - i as f64) as f32;
        let a = self.weights[i];
        let b = self.weights[i + 1];
        let mut out = 0.0;
        for band in 0..N {
            let weight = a[band] * (1.0 - k) + b[band] * k;
            if weight != 0.0 {
                out += lookup(&self.tables[band], phase) * f64::from(weight);
            }
        }
        out
    }
}
