//! Source CSS arrest fade; hosts supply their existing presentation wall time.
#[derive(Default)]
pub struct Fade {
    from: f64,
    to: f64,
    at: f64,
}
impl Fade {
    pub fn value(&self, now: f64) -> f32 {
        let t = ((now - self.at) / 0.8).clamp(0., 1.);
        // CSS ease-in-out cubic-bezier(0.42,0,0.58,1), Source index.html.
        let (mut lo, mut hi) = (0., 1.);
        for _ in 0..16 {
            let u = (lo + hi) * 0.5;
            let x = 3. * 0.42 * u * (1. - u) * (1. - u) + 3. * 0.58 * u * u * (1. - u) + u * u * u;
            if x < t { lo = u } else { hi = u }
        }
        let u = (lo + hi) * 0.5;
        let y = 3. * u * u - 2. * u * u * u;
        (self.from + (self.to - self.from) * y) as f32
    }
    pub fn target(&mut self, on: bool, now: f64) {
        let to = if on { 1. } else { 0. };
        if to != self.to {
            self.from = f64::from(self.value(now));
            self.to = to;
            self.at = now;
        }
    }
}
