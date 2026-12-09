//! Native host for the Source Character (characters.ts, main.ts pickCharacter):
//! which of the 14 actual Rocketbox bodies the player (SELF) wears. Pure state:
//! the App owns the worker, the CPU credit, the GPU install and the one
//! authoritative SELF controller (native_character_main).
//!
//! Source: `anyone` is drawn once per page load with Math.random (never the
//! game's stream), `playerSeed = character ?? anyone` and the body is
//! `playerSeed % AVATARS.length`; a pick while loading re-dresses the player at
//! once. Here at most one preparation is in flight, the latest pick wins, and
//! the start screen holds the game until the chosen body is on the player (or
//! its preparation failed and the current body stays, said in status).
use sop_app::character::{self, Character};

/// Source `Math.floor(Math.random() * 0x100000000)`: once per launch from the
/// process's own hash entropy. It never draws from, or advances, any game or
/// presentation random stream.
pub fn draw_anyone() -> u32 {
    use std::hash::{BuildHasher, Hasher};
    let mut h = std::collections::hash_map::RandomState::new().build_hasher();
    h.write_u128(
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.as_nanos()),
    );
    h.finish() as u32
}

/// Consecutive frames a request may wait for its CPU credit before the start
/// stops waiting for it (about ten seconds at 60 Hz; the current body stays).
pub const MAX_DEFERRALS: u32 = 600;
/// One preparation to start: its serial and the AVATARS body.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Request {
    pub serial: u64,
    pub body: u8,
}
/// What to do with a worker's finished preparation.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Disposition {
    /// Install it on the player now (the App holds the payload until it has).
    Commit(u8),
    /// Superseded, cancelled or failed: drop it (its credit returns).
    Drop,
}
#[derive(Clone, Debug)]
pub struct Host {
    anyone: u32,
    chosen: Character,
    /// Whether this run dresses SELF from the choice (the start screen opened).
    /// Direct-start harness runs keep the canonical prepared body 0.
    applies: bool,
    /// The body Mvp.detailed_avatar holds now (0 as prepared at load).
    dressed: u8,
    serial: u64,
    in_flight: Option<Request>,
    awaiting: Option<Request>,
    /// The body whose preparation or install failed; not retried until another pick.
    failed: Option<u8>,
    error: Option<String>,
    swaps: u32,
    /// Consecutive requests whose CPU credit was unavailable.
    deferred: u32,
}
impl Default for Host {
    fn default() -> Self {
        Self::new(None, 0)
    }
}
impl Host {
    pub fn new(chosen: Character, anyone: u32) -> Self {
        Self {
            anyone,
            chosen,
            applies: false,
            dressed: 0,
            serial: 0,
            in_flight: None,
            awaiting: None,
            failed: None,
            error: None,
            swaps: 0,
            deferred: 0,
        }
    }
    /// The start screen opened: the stored pick (or anyone) dresses SELF.
    pub fn begin(&mut self) {
        self.applies = true;
    }
    /// Source reload draws a new `anyone`, retaining the saved preference.
    /// The actual installed body and any serial/ACK still belong to their
    /// original requests; a superseded result follows the normal Drop path.
    pub fn fresh_launch(&mut self, chosen: Character, anyone: u32) {
        self.anyone = anyone;
        self.pick(chosen);
        self.failed = None;
        self.error = None;
        self.deferred = 0;
    }
    pub fn chosen(&self) -> Character {
        self.chosen
    }
    /// Source pickCharacter(c): told on at once; a running preparation for an
    /// older pick finishes into Drop.
    pub fn pick(&mut self, c: Character) {
        if self.chosen != c {
            self.chosen = c;
            self.failed = None;
            self.error = None;
        }
    }
    /// Source `(character ?? anyone) % AVATARS.length`.
    pub fn wanted(&self) -> u8 {
        character::body(self.chosen, self.anyone)
    }
    /// Tests only: production reads the dressed body from Mvp and status.
    #[cfg(test)]
    pub fn dressed(&self) -> u8 {
        self.dressed
    }
    /// The next preparation, if one is needed and none is running.
    pub fn request(&mut self) -> Option<Request> {
        let body = self.wanted();
        if !self.applies
            || self.in_flight.is_some()
            || self.awaiting.is_some()
            || body == self.dressed
            || self.failed == Some(body)
        {
            return None;
        }
        self.serial = self.serial.checked_add(1)?;
        let request = Request {
            serial: self.serial,
            body,
        };
        self.in_flight = Some(request);
        Some(request)
    }
    /// The request could not be funded now (CPU credit); it is retried next
    /// frame, and after MAX_DEFERRALS the current body stays (said in status).
    pub fn defer(&mut self, serial: u64) {
        let Some(request) = self.in_flight.filter(|r| r.serial == serial) else {
            return;
        };
        self.in_flight = None;
        self.deferred = self.deferred.saturating_add(1);
        if self.deferred >= MAX_DEFERRALS {
            self.deferred = 0;
            self.failed = Some(request.body);
            self.error = Some("foreground avatar CPU credit unavailable".into());
        }
    }
    /// A worker finished `serial` with `Ok` or an error.
    pub fn prepared(&mut self, serial: u64, result: Result<(), String>) -> Disposition {
        let Some(request) = self.in_flight.filter(|r| r.serial == serial) else {
            return Disposition::Drop;
        };
        self.in_flight = None;
        self.deferred = 0;
        if let Err(error) = result {
            if request.body == self.wanted() {
                self.failed = Some(request.body);
                self.error = Some(error);
            }
            return Disposition::Drop;
        }
        if request.body != self.wanted() {
            return Disposition::Drop;
        }
        self.awaiting = Some(request);
        Disposition::Commit(request.body)
    }
    /// The serial awaiting install, if any.
    pub fn awaiting(&self) -> Option<Request> {
        self.awaiting
    }
    /// A newer pick superseded the prepared body before it could install.
    pub fn superseded(&self) -> bool {
        self.awaiting.is_some_and(|r| r.body != self.wanted())
    }
    /// The prepared body is on the player.
    pub fn committed(&mut self, serial: u64) {
        if let Some(r) = self.awaiting.filter(|r| r.serial == serial) {
            self.awaiting = None;
            self.dressed = r.body;
            self.swaps = self.swaps.saturating_add(1);
        }
    }
    /// Install failed or was abandoned: the current body stays.
    pub fn abandon(&mut self, serial: u64, error: Option<String>) {
        if let Some(r) = self.awaiting.filter(|r| r.serial == serial) {
            self.awaiting = None;
            if let Some(error) = error {
                self.failed = Some(r.body);
                self.error = Some(error);
            }
        }
    }
    /// Whether the start may proceed: the chosen body is on the player, or it
    /// could not be prepared (the current body stays, with the error said).
    pub fn settled(&self) -> bool {
        let body = self.wanted();
        !self.applies
            || (self.in_flight.is_none()
                && self.awaiting.is_none()
                && (body == self.dressed || self.failed == Some(body)))
    }
    pub fn status(&self) -> serde_json::Value {
        let name = |b: u8| character::AVATARS[usize::from(b)];
        serde_json::json!({
            "applies": self.applies,
            "chosen": character::stored(self.chosen),
            "wanted": name(self.wanted()),
            "dressed": name(self.dressed),
            "preparing": self.in_flight.map(|r| name(r.body)),
            "installing": self.awaiting.map(|r| name(r.body)),
            "deferred": self.deferred,
            "settled": self.settled(),
            "swaps": self.swaps,
            "error": self.error,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn fresh_launch_changes_random_without_reusing_worker_or_installed_body() {
        let mut h=Host::new(None,1);h.begin();
        let first=h.request().unwrap();h.prepared(first.serial,Ok(()));h.committed(first.serial);
        h.fresh_launch(None,2);
        assert_eq!(h.dressed(),1,"fresh intent cannot pretend its body is installed");
        let second=h.request().unwrap();assert_eq!(second.body,2);assert!(second.serial>first.serial);
        h.fresh_launch(None,3);
        assert_eq!(h.request(),None,"the old worker still owns its outstanding serial");
        assert_eq!(h.prepared(second.serial,Ok(())),Disposition::Drop);
        let third=h.request().unwrap();assert_eq!(third.body,3);assert!(third.serial>second.serial);
        assert_eq!(h.prepared(second.serial,Ok(())),Disposition::Drop,"a late duplicate cannot install in this launch");
        h.prepared(third.serial,Ok(()));
        h.fresh_launch(Some(8),4);
        assert_eq!(h.awaiting(),Some(third),"prepared/ACK owner remains until normal abandon");
        assert!(h.superseded());h.abandon(third.serial,None);
        let saved=h.request().unwrap();assert_eq!(saved.body,8);assert!(saved.serial>third.serial);
        h.prepared(saved.serial,Err("old launch failed".into()));assert!(h.settled());
        h.fresh_launch(Some(8),5);assert!(h.request().is_some(),"a genuine fresh launch retries its own preference");
    }
    #[test]
    fn direct_start_keeps_the_canonical_body() {
        let mut h = Host::new(Some(8), 3);
        assert!(h.settled());
        assert_eq!(h.request(), None, "harness runs never re-dress SELF");
        assert_eq!(h.dressed(), 0);
    }
    #[test]
    fn stored_pick_prepares_once_and_commits() {
        let mut h = Host::new(Some(8), 3);
        h.begin();
        assert!(!h.settled());
        let r = h.request().unwrap();
        assert_eq!(r.body, 8);
        assert_eq!(h.request(), None, "one preparation at a time");
        assert_eq!(h.prepared(r.serial, Ok(())), Disposition::Commit(8));
        assert!(!h.settled(), "prepared is not yet on the player");
        h.committed(r.serial);
        assert!(h.settled());
        assert_eq!(h.dressed(), 8);
        assert_eq!(h.request(), None);
        assert_eq!(h.status()["dressed"], "male-adult-04");
    }
    #[test]
    fn someone_new_uses_the_launch_draw_and_body_zero_needs_no_swap() {
        let mut h = Host::new(None, 14 * 1000);
        h.begin();
        assert_eq!(h.wanted(), 0);
        assert!(h.settled(), "anyone fell on the prepared body");
        h.pick(Some(2));
        let r = h.request().unwrap();
        h.prepared(r.serial, Ok(()));
        h.committed(r.serial);
        // Random again: the same anyone, so back to body 0.
        h.pick(None);
        assert_eq!(h.request().unwrap().body, 0);
    }
    #[test]
    fn latest_pick_wins_and_stale_results_drop() {
        let mut h = Host::new(None, 1);
        h.begin();
        let first = h.request().unwrap();
        assert_eq!(first.body, 1);
        h.pick(Some(5));
        assert_eq!(h.request(), None, "the older job is still running");
        assert_eq!(h.prepared(first.serial, Ok(())), Disposition::Drop);
        assert_eq!(h.prepared(first.serial, Ok(())), Disposition::Drop, "twice");
        let second = h.request().unwrap();
        assert_eq!(second.body, 5);
        assert_eq!(h.prepared(second.serial, Ok(())), Disposition::Commit(5));
        // A pick between preparation and install supersedes it.
        h.pick(Some(6));
        assert!(h.superseded());
        h.abandon(second.serial, None);
        assert_eq!(h.dressed(), 0);
        assert_eq!(h.request().unwrap().body, 6);
    }
    #[test]
    fn failure_keeps_the_current_body_and_does_not_loop() {
        let mut h = Host::new(Some(9), 0);
        h.begin();
        let r = h.request().unwrap();
        assert_eq!(h.prepared(r.serial, Err("asset".into())), Disposition::Drop);
        assert!(h.settled(), "the start is not held forever");
        assert_eq!(h.request(), None, "not retried until another pick");
        assert_eq!(h.status()["error"], "asset");
        h.pick(Some(10));
        let r = h.request().unwrap();
        h.prepared(r.serial, Ok(()));
        h.abandon(r.serial, Some("gpu".into()));
        assert!(h.settled());
        assert_eq!(h.dressed(), 0);
        // Deferred funding returns the slot without failing, but not forever.
        h.pick(Some(11));
        let r = h.request().unwrap();
        h.defer(r.serial);
        assert!(!h.settled());
        for _ in 1..MAX_DEFERRALS {
            let r = h.request().expect("retried next frame");
            assert_eq!(r.body, 11);
            h.defer(r.serial);
        }
        assert!(
            h.settled(),
            "the start stops waiting for unavailable credit"
        );
        assert_eq!(h.dressed(), 0);
        assert_eq!(h.request(), None);
        assert_eq!(
            h.status()["error"],
            "foreground avatar CPU credit unavailable"
        );
    }
    #[test]
    fn anyone_lands_in_the_cast() {
        for _ in 0..64 {
            assert!(usize::from(character::body(None, draw_anyone())) < character::COUNT);
        }
    }
}
