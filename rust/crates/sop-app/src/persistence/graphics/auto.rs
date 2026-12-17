//! graphics.ts AutoTier and session settings only. No host is enabled here.
//! The live owner must prepare/pay resources before publishing a Session change;
//! canonical GraphicsPrefs alone deliberately still has its legacy High baseline.
use super::{Choice, Effective, GraphicsPrefs, PersistenceOutcome, Storage, Tier, custom_from};

pub const TARGET_MS: f64 = 25.;
pub const WARMUP_MS: f64 = 4000.;
pub const SETTLE_MS: f64 = 3000.;
const RETRY_MS: f64 = 120000.;
const ORDER: [Tier; 5] = [Tier::Lowest, Tier::Low, Tier::Medium, Tier::High, Tier::Ultra];
const SAMPLES: usize = 60;
/// A future host prepays its embedded state and this fixed sort scratch before
/// construction; neither growing diagnostic vectors nor per-frame heap copies.
pub const STATE_CPU_BYTES: usize = std::mem::size_of::<AutoTier>() + std::mem::size_of::<Session>();
pub const SORT_SCRATCH_BYTES: usize = std::mem::size_of::<[f64; SAMPLES]>() + std::mem::size_of::<[f64; SAMPLES * 2]>();
fn rank(tier: Tier) -> usize { ORDER.iter().position(|t| *t == tier).unwrap() }

/// No per-frame allocations: the Source sample bounds, sorted in fixed scratch.
#[derive(Clone, Debug)]
pub struct AutoTier {
    tier: Tier,
    top: Tier,
    target_ms: f64,
    samples: [f64; SAMPLES],
    sampled: usize,
    spent: f64,
    stalled: f64,
    choppy: u32,
    worked: [f64; SAMPLES * 2],
    working: usize,
    capped: u64,
    hold_until: f64,
    stuck: u32,
    failures: [u32; 5],
    retry_at: [f64; 5],
}
impl AutoTier {
    pub fn new(start: Tier, top: Tier) -> Self {
        Self { tier:start, top, target_ms:TARGET_MS, samples:[0.;SAMPLES], sampled:0,
            spent:0., stalled:0., choppy:0, worked:[0.;SAMPLES*2], working:0,
            capped:0, hold_until:0., stuck:0, failures:[0;5], retry_at:[0.;5] }
    }
    pub const fn tier(&self) -> Tier { self.tier }
    pub const fn top(&self) -> Tier { self.top }
    pub const fn capped(&self) -> u64 { self.capped }
    pub const fn stuck(&self) -> u32 { self.stuck }
    pub const fn hint_due(&self) -> bool { self.stuck >= 5 }
    pub const fn hold_until(&self) -> f64 { self.hold_until }
    /// Source Graphics.set('auto'): start from what is drawn and settle.
    pub fn enter(&mut self, drawn: Tier, now: f64) {
        self.tier = if drawn == Tier::Ultra && self.top != Tier::Ultra { Tier::High } else { drawn };
        self.hold(now, SETTLE_MS);
    }
    /// XR's refresh target; desktop callers use exactly25ms. No hardware guess.
    pub fn target(&mut self, ms: f64, now: f64) {
        if !ms.is_finite() || ms <= 0. || !now.is_finite() || ms == self.target_ms { return; }
        self.target_ms = ms;
        self.failures.fill(0);
        self.retry_at.fill(0.);
        self.hold(now, SETTLE_MS);
    }
    pub fn hold(&mut self, now: f64, ms: f64) {
        if !now.is_finite() || !ms.is_finite() || ms < 0. { return; }
        self.hold_until = self.hold_until.max(now + ms);
        self.sampled = 0;
        self.working = 0;
        self.spent = 0.;
        self.stalled = 0.;
        self.choppy = 0;
    }
    /// Source rendered(): max(main frame work, actual submit-to-ACK latency).
    /// The host supplies real timing; this does not infer GPU work from FPS.
    pub fn work(&mut self, ms: f64, now: f64) {
        if ms.is_finite() && ms >= 0. && now.is_finite() && now >= self.hold_until && self.working < self.worked.len() {
            self.worked[self.working] = ms;
            self.working += 1;
        }
    }
    /// Exactly Source record. Paused/hidden/busy are not invented inputs here:
    /// Graphics.frame skips busy, visibility return calls hold, >1000ms is ignored.
    /// Unknown/nonfinite clock inputs cannot manufacture a tier decision.
    pub fn record(&mut self, ms: f64, now: f64, mut same: impl FnMut(Tier, Tier) -> bool) -> Option<Tier> {
        if !ms.is_finite() || ms < 0. || !now.is_finite() || ms > 1000. || now < self.hold_until { return None; }
        self.spent += ms;
        if ms > self.target_ms * 2. { self.stalled += ms; }
        if ms > 250. { return None; }
        self.samples[self.sampled] = ms;
        self.sampled += 1;
        if self.sampled < SAMPLES { return None; }
        let mut sorted = self.samples;
        sorted.sort_unstable_by(f64::total_cmp);
        let mean = sorted[6..54].iter().sum::<f64>() / 48.;
        let choppy = self.stalled > self.spent * 0.25;
        let steady = !choppy && sorted.iter().filter(|t| **t <= self.target_ms * 0.75).count() >= 54;
        self.choppy = if choppy { self.choppy.saturating_add(1) } else { 0 };
        let work = if self.working >= SAMPLES / 2 {
            let mut work = self.worked;
            work[..self.working].sort_unstable_by(f64::total_cmp);
            work[self.working >> 1]
        } else { f64::INFINITY };
        let waiting = self.working >= SAMPLES / 2 && work < sorted[SAMPLES >> 1] * 0.5;
        let slow = mean > self.target_ms * 1.1 && !waiting;
        if mean > self.target_ms * 1.1 && waiting { self.capped = self.capped.saturating_add(1); }
        self.sampled = 0;
        self.working = 0;
        self.spent = 0.;
        self.stalled = 0.;
        let mut step = |direction: isize, from: Tier| {
            let mut i = rank(from) as isize + direction;
            while i >= 0 && (i as usize) < ORDER.len() {
                let tier = ORDER[i as usize];
                if !same(tier, from) { return Some(tier); }
                i += direction;
            }
            None
        };
        let lower = step(-1, self.tier);
        let up = step(1, self.tier);
        let much_lower = if mean > self.target_ms * 2. && !waiting { lower.and_then(|t| step(-1, t)) } else { None };
        let higher = up.filter(|t| rank(*t) <= rank(self.top)
            && (*t != Tier::Ultra || (self.failures[rank(Tier::Ultra)] == 0 && self.target_ms == TARGET_MS && work < self.target_ms * 0.4)));
        self.stuck = if slow && lower.is_none() { self.stuck.saturating_add(1) } else { 0 };
        let next = if (slow || self.choppy >= 2) && lower.is_some() {
            let i = rank(self.tier);
            self.failures[i] = self.failures[i].saturating_add(1);
            self.retry_at[i] = now + RETRY_MS * 2f64.powf(f64::from(self.failures[i] - 1));
            much_lower.or(lower)
        } else { higher.filter(|t| steady && now >= self.retry_at[rank(*t)]) };
        if let Some(tier) = next { self.tier = tier; self.hold(now, SETTLE_MS); }
        next
    }
}

/// Exact AUTO_START names; no speculative mapping from Native adapter vendors.
pub fn auto_start(gpu: &str, touch: bool) -> Tier {
    let name = gpu.strip_suffix(", or similar").unwrap_or(gpu);
    let starts = |prefix:&str| name.get(..prefix.len()).is_some_and(|s|s.eq_ignore_ascii_case(prefix));
    if matches!(name, "intel gen-9" | "intel gen-12lp" | "qualcomm adreno-6xx") { Tier::Lowest }
    else if name.eq_ignore_ascii_case("arm valhall") || starts("mali-") || starts("adreno (tm) 6") { Tier::Low }
    else if starts("intel(r) hd graphics") { Tier::Medium }
    else if matches!(name, "apple" | "qualcomm adreno-7xx" | "qualcomm adreno-8xx") { Tier::High }
    else if touch { Tier::Medium } else { Tier::High }
}

/// Source's effective-row equivalence, including XR/fixed DPR/WebGL exceptions.
/// Called at most a few times per60-frame window, never per-material.
pub fn same_settings(a: Tier, b: Tier, webgpu: bool, xr: bool, device_ratio: f64, fixed_ratio: Option<f64>) -> bool {
    let (a,b) = (a.settings(),b.settings());
    let ratio = |q:Effective| fixed_ratio.filter(|r|*r != 0.).unwrap_or(device_ratio.min(q.max_ratio));
    a.look == b.look && a.view == b.view && a.cars == b.cars && a.lights == b.lights && a.lamp_map == b.lamp_map
        && a.shadow_size == b.shadow_size && a.shadow_blur == b.shadow_blur && a.roofs == b.roofs && a.clutter == b.clutter
        && a.crowd == b.crowd && a.traffic == b.traffic && a.people_simple == b.people_simple && (!webgpu || a.samples == b.samples)
        && (xr || ratio(a) == ratio(b)) && a.street.avatars == b.street.avatars && a.street.tree_wood == b.street.tree_wood
        && a.street.car_reach == b.street.car_reach
}

/// No pause bit: a Native live candidate must keep ordinary controls moving.
/// Renderer Scene/module identities have their own checked publication keys.
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub struct Boundary {pub epoch:u32,pub device:u64,pub viewport:[u32;2]}
impl Boundary {pub fn check(self,current:Self,cancelled:bool)->Result<(),&'static str>{if cancelled||self!=current||self.viewport.contains(&0){Err("Source Auto candidate boundary retired")}else{Ok(())}}}

/// What a live host has actually accepted in this process. This separate cache
/// prevents canonical Auto preferences from pretending every tier is High.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Session {
    choice: Choice,
    effective: Effective,
    active_half_textures: bool,
}
impl Session {
    pub fn new(prefs: &GraphicsPrefs, auto_start: Tier) -> Result<Self, &'static str> {
        Ok(Self { choice:prefs.choice, effective:if prefs.choice == Choice::Auto&&!prefs.has_auto_session() { auto_start.settings() } else { prefs.effective()? },
            active_half_textures:prefs.runtime_auto.filter(|_|prefs.choice==Choice::Auto).map_or_else(||prefs.textures_at_start(),|a|a.half) })
    }
    /// The Native host captures images once for the process, independently of
    /// the current/manual/next-start preference. Recovery supplies that SAME input.
    pub fn with_active_images(mut self,half:bool)->Self{self.active_half_textures=half;self}
    pub const fn choice(self) -> Choice { self.choice }
    pub const fn effective(self) -> Effective { self.effective }
    pub const fn active_half_textures(self) -> bool { self.active_half_textures }
    /// Source apply while Auto: filtering/lamp-map keep their last installed
    /// values. `textures` is only next-start intent; active images never rebuild.
    pub fn at_auto_tier(mut self, tier: Tier) -> Result<Self, &'static str> {
        if self.choice != Choice::Auto { return Err("Auto tier on a manual session"); }
        let previous = self.effective;
        self.effective = tier.settings();
        self.effective.aniso = previous.aniso;
        self.effective.lamp_map = previous.lamp_map;
        Ok(self)
    }
    /// Prepaid/validated candidate only. The caller still owes live resource
    /// publication before accepting it; no Native/UI Auto gate changes here.
    pub fn select(self, prefs: &GraphicsPrefs, choice: Choice, top: Tier) -> Result<Selection, &'static str> {
        if prefs.choice != self.choice { return Err("graphics session/preferences choice changed"); }
        let mut next = prefs.clone();
        if choice == Choice::Custom && next.custom.is_none() { next.custom = Some(custom_from(self.effective.tier)); }
        next.choice = choice;
        next.refresh();
        let mut session = self;
        session.choice = choice;
        if choice == Choice::Auto {
            let tier = if self.effective.tier == Tier::Ultra && top != Tier::Ultra { Tier::High } else { self.effective.tier };
            session = session.at_auto_tier(tier)?;
        } else { session.effective = next.effective()?; }
        if choice==Choice::Auto{next.admit_auto_session(session.effective,session.active_half_textures)?;}
        Ok(Selection { prefs:next, session })
    }
}
pub struct Selection { prefs: GraphicsPrefs, session: Session }
impl Selection {
    pub const fn session(&self) -> Session { self.session }
    pub fn preferences(&self) -> &GraphicsPrefs { &self.prefs }
    /// Source memory-first graphics-only write AFTER the host's actual ready
    /// boundary. No frame/tier decision writes graphics or graphicsCustom.
    pub fn accept(self, prefs: &mut GraphicsPrefs, session: &mut Session, store: &mut impl Storage) -> PersistenceOutcome {
        *prefs = self.prefs;
        *session = self.session;
        if store.set_item("graphics",prefs.choice.as_str()).is_ok() { PersistenceOutcome::Stored } else { PersistenceOutcome::Failed }
    }
}

#[cfg(test)]
#[path = "auto_tests.rs"]
mod tests;

/// graphics.ts SlowWatch. Manual settings never change without consent.
/// The host filters busy frames and owns visibility and settling deadlines.
pub struct SlowWatch {
    samples: [f64; SAMPLES],
    worked: [f64; SAMPLES * 2],
    frames: usize,
    work_count: usize,
    spent: f64,
    stalled: f64,
    slow: u32,
}
impl Default for SlowWatch {
    fn default() -> Self {
        Self { samples: [0.; SAMPLES], worked: [0.; SAMPLES * 2],
            frames: 0, work_count: 0, spent: 0., stalled: 0., slow: 0 }
    }
}
impl SlowWatch {
    fn clear_window(&mut self) {
        self.frames = 0;
        self.work_count = 0;
        self.spent = 0.;
        self.stalled = 0.;
    }
    pub fn reset(&mut self) {
        self.clear_window();
        self.slow = 0;
    }
    pub fn work(&mut self, ms: f64) {
        if self.work_count < self.worked.len() && ms.is_finite() && ms >= 0. {
            self.worked[self.work_count] = ms;
            self.work_count += 1;
        }
    }
    pub fn record(&mut self, ms: f64) -> bool {
        const LIMIT: f64 = 1000. / 25.;
        if !(0. ..=1000.).contains(&ms) { return false; }
        self.spent += ms;
        if ms > LIMIT * 2. { self.stalled += ms; }
        if ms > 250. { return false; }
        self.samples[self.frames] = ms;
        self.frames += 1;
        if self.frames < SAMPLES { return false; }
        self.samples.sort_unstable_by(f64::total_cmp);
        let trim = &self.samples[SAMPLES / 10..SAMPLES - SAMPLES / 10];
        let mean = trim.iter().sum::<f64>() / trim.len() as f64;
        let work = &mut self.worked[..self.work_count];
        work.sort_unstable_by(f64::total_cmp);
        let waiting = work.len() >= SAMPLES / 2 && work[work.len()/2] < self.samples[SAMPLES/2] * 0.5;
        self.slow = if !waiting && (mean > LIMIT || self.stalled > self.spent * 0.25) {
            self.slow.saturating_add(1)
        } else { 0 };
        self.clear_window();
        self.slow >= 5
    }
}
#[cfg(test)]
mod manual_windows {
    use super::*;
    #[test]
    fn slow_windows_ignore_waiting_and_pauses_but_include_hitches() {
        let mut watch = SlowWatch::default();
        for _ in 0..SAMPLES*5 {
            watch.work(19.);
            assert!(!watch.record(50.));
        }
        for i in 0..SAMPLES*5 {
            if i % SAMPLES == 0 { assert!(!watch.record(500.)); }
            assert_eq!(watch.record(16.), i+1 == SAMPLES*5);
        }
        watch.reset();
        for _ in 0..SAMPLES*5 {
            assert!(!watch.record(1001.));
            assert!(!watch.record(40.));
        }
    }
}
