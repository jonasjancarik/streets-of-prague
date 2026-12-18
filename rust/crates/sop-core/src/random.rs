//! main.ts session-wide seeded stream. Asset/wardrobe random streams are separate.
#[cfg(not(target_arch = "wasm32"))]
type DrawHash = fn(&[u8]) -> [u8; 32];

#[derive(Clone, Copy, Debug)]
pub struct SessionRandom {
    state: u32,
    draws: u64,
    #[cfg(not(target_arch = "wasm32"))]
    trace: Option<(DrawHash, [u8; 32])>,
}
impl Default for SessionRandom {
    fn default() -> Self {
        Self {
            state: 11,
            draws: 0,
            #[cfg(not(target_arch = "wasm32"))]
            trace: None,
        }
    }
}
impl SessionRandom {
    /// Explicit initial stream for controlled robustness tests. Source starts
    /// production sessions with 11. Zero is an absorbing Park-Miller state.
    pub fn from_seed(seed: u32) -> Option<Self> {
        (1..2147483647).contains(&seed).then_some(Self { state: seed, ..Self::default() })
    }

    #[cfg(not(target_arch = "wasm32"))]
    /// Keep diagnostic evidence on the stream itself. Speculative copies and
    /// rejected frame prefixes discard their digest with their uncommitted RNG.
    pub fn with_trace(mut self, hash: DrawHash) -> Self {
        assert_eq!(self.draws, 0);
        self.trace = Some((hash, hash(b"sop/session/v1")));
        self
    }

    #[cfg(not(target_arch = "wasm32"))]
    pub fn draw_digest(&self) -> Option<[u8; 32]> {
        self.trace.map(|(_, digest)| digest)
    }

    #[cfg_attr(not(target_arch = "wasm32"), track_caller)]
    pub fn draw(&mut self) -> f64 {
        self.state = ((u64::from(self.state) * 16807) % 2147483647) as u32;
        self.draws = self
            .draws
            .checked_add(1)
            .expect("session random stream exhausted");
        #[cfg(not(target_arch = "wasm32"))]
        if let Some((hash, previous)) = &mut self.trace {
            // Fixed candidate identity: immediate draw consumer (including
            // closure adapters), ordinal and exact Park-Miller numerator.
            let site = std::panic::Location::caller();
            let mut row = [0; 84];
            row[..32].copy_from_slice(previous);
            row[32..64].copy_from_slice(&hash(site.file().as_bytes()));
            row[64..68].copy_from_slice(&site.line().to_le_bytes());
            row[68..72].copy_from_slice(&site.column().to_le_bytes());
            row[72..80].copy_from_slice(&self.draws.to_le_bytes());
            row[80..].copy_from_slice(&self.state.to_le_bytes());
            *previous = hash(&row);
        }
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
