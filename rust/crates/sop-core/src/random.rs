//! main.ts session-wide seeded stream. Asset/wardrobe random streams are separate.
#[derive(Clone, Copy, Debug)]
pub struct SessionRandom {
    state: u32,
    draws: u64,
}
impl Default for SessionRandom {
    fn default() -> Self {
        Self {
            state: 11,
            draws: 0,
        }
    }
}
impl SessionRandom {
    /// Explicit initial stream for controlled robustness tests. Source starts
    /// production sessions with 11. Zero is an absorbing Park-Miller state.
    pub fn from_seed(seed: u32) -> Option<Self> {
        (1..2147483647).contains(&seed).then_some(Self { state: seed, draws: 0 })
    }

    pub fn draw(&mut self) -> f64 {
        self.state = ((u64::from(self.state) * 16807) % 2147483647) as u32;
        self.draws = self
            .draws
            .checked_add(1)
            .expect("session random stream exhausted");
        f64::from(self.state) / 2147483647.
    }
    /// Current Park-Miller state without consuming a draw.
    pub fn state(&self) -> u32 {
        self.state
    }
    pub fn draws(&self) -> u64 {
        self.draws
    }
}
