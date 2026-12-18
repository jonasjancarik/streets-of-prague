//! Read-only published WEB version notice. No Native update feed or installer.
use sop_core::network::{GraphBudget, GraphMemory};
use std::{
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    time::{Duration, Instant},
};
pub const ENDPOINT: &str = "https://play.streetsofprague.com/version.json";
pub const PAGE: &str = "https://play.streetsofprague.com/";
const EVERY: Duration = Duration::from_secs(15 * 60);
const RAW: usize = 16 * 1024;
const UI_BYTES: usize = 64 * 1024;
const IO_BYTES: usize = 1024 * 1024;
#[derive(Debug, serde::Deserialize)]
pub struct Published {
    pub game: String,
    pub built: Option<String>,
    pub map: Option<String>,
    #[serde(rename = "mapFormat")]
    pub map_format: Option<u32>,
    #[serde(rename = "mapsAccepted")]
    pub maps_accepted: Option<Vec<String>>,
}
fn text(s: &str, n: usize) -> bool {
    !s.is_empty() && s.len() <= n && !s.chars().any(char::is_control)
}
pub fn parse(raw: &[u8]) -> Result<Published, &'static str> {
    if raw.is_empty() || raw.len() > RAW {
        return Err("published version byte bound");
    }
    // Source update.ts requires only `game`. Optional map/build metadata stays
    // typed and bounded when present; no value is a URL, executable or path.
    let p: Published = serde_json::from_slice(raw).map_err(|_| "published version JSON")?;
    if !text(&p.game, 128)
        || p.built.as_ref().is_some_and(|s| !text(s, 32))
        || p.map.as_ref().is_some_and(|s| !text(s, 128))
        || p.map_format == Some(0)
        || p.maps_accepted
            .as_ref()
            .is_some_and(|s| s.is_empty() || s.len() > 64 || s.iter().any(|s| !text(s, 128)))
    {
        return Err("published version field bound");
    }
    Ok(p)
}
pub struct Work {
    serial: u64,
    epoch: u32,
    cancel: Arc<AtomicBool>,
    _memory: GraphMemory,
}
pub struct Finished {
    serial: u64,
    epoch: u32,
    result: Result<Published, &'static str>,
    _memory: GraphMemory,
}
struct Pending {
    automatic: bool,
    serial: u64,
    epoch: u32,
    cancel: Arc<AtomicBool>,
    task: Option<tokio::task::JoinHandle<()>>,
}
#[derive(Clone, Copy, PartialEq, Eq)]
enum Status {
    Idle,
    Checking,
    Ready,
    Failed,
    Cancelled,
    Throttled,
}
pub struct State {
    serial: u64,
    pending: Option<Pending>,
    last: Option<Instant>,
    status: Status,
    published: Option<Published>,
    _memory: Option<GraphMemory>,
}
impl Default for State {
    fn default() -> Self {
        Self {
            serial: 0,
            pending: None,
            last: None,
            status: Status::Idle,
            published: None,
            _memory: None,
        }
    }
}
impl Drop for State {
    fn drop(&mut self) {
        self.cancel();
    }
}
impl State {
    pub fn refused(&mut self) {
        self.status = Status::Failed;
    }
    pub fn prepare(&mut self, budget: &GraphBudget) -> anyhow::Result<()> {
        if self._memory.is_none() {
            self._memory = Some(budget.reserve_memory(UI_BYTES)?);
        }
        Ok(())
    }
    pub fn request(
        &mut self,
        budget: &GraphBudget,
        epoch: u32,
        now: Instant,
    ) -> anyhow::Result<Option<Work>> {
        self.prepare(budget)?;
        // A joined task may already have queued its genuine completion. Only
        // reap a cancelled owner here; otherwise that event still owns publish.
        if self.pending.as_ref().is_some_and(|p| {
            p.cancel.load(Ordering::Acquire) && p.task.as_ref().is_some_and(|t| t.is_finished())
        }) {
            self.pending = None;
        }
        if self.pending.is_some() {
            return Ok(None);
        }
        if self
            .last
            .is_some_and(|last| now.saturating_duration_since(last) < EVERY)
        {
            self.status = Status::Throttled;
            return Ok(None);
        }
        let memory = budget.reserve_memory(IO_BYTES)?;
        let serial = self
            .serial
            .checked_add(1)
            .ok_or_else(|| anyhow::anyhow!("version request serial exhausted"))?;
        anyhow::ensure!(epoch > 0, "version request actual epoch");
        let cancel = Arc::new(AtomicBool::new(false));
        self.pending = Some(Pending {
            automatic: false,
            serial,
            epoch,
            cancel: cancel.clone(),
            task: None,
        });
        self.serial = serial;
        self.last = Some(now);
        self.status = Status::Checking;
        Ok(Some(Work {
            serial,
            epoch,
            cancel,
            _memory: memory,
        }))
    }
    pub fn visible(
        &mut self,
        budget: &GraphBudget,
        epoch: u32,
        now: Instant,
    ) -> anyhow::Result<Option<Work>> {
        // Visibility events during cooldown must not replace the panel's last result.
        if self
            .last
            .is_some_and(|last| now.saturating_duration_since(last) < EVERY)
        {
            return Ok(None);
        }
        let work = self.request(budget, epoch, now)?;
        if let (Some(_), Some(p)) = (&work, &mut self.pending) {
            p.automatic = true;
        }
        Ok(work)
    }
    pub fn stop_automatic(&mut self) {
        if self.pending.as_ref().is_some_and(|p| p.automatic) {
            self.cancel();
        }
    }
    pub fn leave_panel(&mut self) {
        if self.pending.as_ref().is_some_and(|p| !p.automatic) {
            self.cancel();
        }
    }
    pub fn differs(&self) -> bool {
        self.published.as_ref().is_some_and(|p| {
            crate::native_build_identity::game().is_some_and(|local| local != p.game)
        })
    }
    pub fn attach(&mut self, task: tokio::task::JoinHandle<()>) {
        if let Some(p) = &mut self.pending {
            p.task = Some(task);
        } else {
            task.abort();
        }
    }
    pub fn cancel(&mut self) {
        if let Some(p) = &self.pending {
            p.cancel.store(true, Ordering::Release);
            if let Some(t) = &p.task {
                t.abort();
            }
            self.status = Status::Cancelled;
        }
    }
    pub fn finish(&mut self, done: Finished, epoch: u32, open: bool) {
        if !self
            .pending
            .as_ref()
            .is_some_and(|p| p.serial == done.serial && p.epoch == done.epoch)
        {
            return;
        }
        let p = self.pending.take().unwrap();
        if (!open && !p.automatic) || epoch != done.epoch || p.cancel.load(Ordering::Acquire) {
            self.status = Status::Cancelled;
            return;
        }
        match done.result {
            Ok(p) => {
                self.published = Some(p);
                self.status = Status::Ready;
            }
            Err(_) => self.status = Status::Failed,
        }
    }
    pub fn rows(&self, out: &mut [String; 15], cs: bool) {
        for line in out.iter_mut() {
            line.clear();
        }
        fn line(out: &mut String, text: &str) {
            for c in text.chars().take(64) {
                if out.len() + c.len_utf8() > 96 {
                    break;
                }
                out.push(c);
            }
        }
        let game = crate::native_build_identity::game().unwrap_or(if cs {
            "neznámá"
        } else {
            "unknown"
        });
        let commit = crate::native_build_identity::commit()
            .map(|s| &s[..12])
            .unwrap_or("unknown");
        line(
            &mut out[0],
            if cs {
                "VERZE ZVEŘEJNĚNÉ HRY"
            } else {
                "PUBLISHED GAME VERSION"
            },
        );
        line(&mut out[2], concat!("Native ", env!("CARGO_PKG_VERSION")));
        line(&mut out[3], game);
        line(&mut out[4], commit);
        if crate::native_build_identity::dirty() == Some(true) {
            out[4].push_str(" (dirty)");
        }
        line(
            &mut out[6],
            match self.status {
                Status::Idle => {
                    if cs {
                        "R ZKONTROLOVAT ZVEŘEJNĚNOU VERZI"
                    } else {
                        "R CHECK PUBLISHED VERSION"
                    }
                }
                Status::Checking => {
                    if cs {
                        "ZJIŠŤUJI VERZI…"
                    } else {
                        "CHECKING VERSION…"
                    }
                }
                Status::Failed => {
                    if cs {
                        "VERZI NELZE ZJISTIT - HRA FUNGUJE OFFLINE"
                    } else {
                        "VERSION UNAVAILABLE - OFFLINE GAME STILL WORKS"
                    }
                }
                Status::Cancelled => {
                    if cs {
                        "ZJIŠŤOVÁNÍ ZRUŠENO"
                    } else {
                        "CHECK CANCELLED"
                    }
                }
                Status::Throttled => {
                    if cs {
                        "DALŠÍ DOTAZ NEJDŘÍVE ZA 15 MINUT"
                    } else {
                        "CHECKS ARE AT LEAST 15 MINUTES APART"
                    }
                }
                Status::Ready => match (
                    crate::native_build_identity::game(),
                    self.published.as_ref(),
                ) {
                    (Some(local), Some(p)) if local == p.game => {
                        if cs {
                            "WEBOVÁ VERZE ODPOVÍDÁ TÉTO SESTAVĚ"
                        } else {
                            "PUBLISHED WEB BUILD MATCHES"
                        }
                    }
                    (Some(_), Some(_)) => {
                        if cs {
                            "ZVEŘEJNĚNÁ WEBOVÁ VERZE SE LIŠÍ"
                        } else {
                            "PUBLISHED WEB BUILD DIFFERS"
                        }
                    }
                    _ => {
                        if cs {
                            "MÍSTNÍ SESTAVA NEMÁ IDENTITU"
                        } else {
                            "LOCAL BUILD IDENTITY UNKNOWN"
                        }
                    }
                },
            },
        );
        if let Some(p) = &self.published {
            line(&mut out[7], &p.game);
            line(&mut out[8], p.built.as_deref().unwrap_or(""));
        }
        line(
            &mut out[9],
            if cs {
                "Jde o webovou hru, ne aktualizaci Native."
            } else {
                "This is the web game, not a Native update."
            },
        );
        line(
            &mut out[10],
            if cs {
                "Nic se nestahuje ani neinstaluje."
            } else {
                "No executable is downloaded or installed."
            },
        );
        line(
            &mut out[11],
            if cs {
                "R ZKONTROLOVAT (INTERVAL 15 MINUT)"
            } else {
                "R CHECK (15 MINUTE INTERVAL)"
            },
        );
        line(
            &mut out[12],
            if cs {
                "B OTEVŘÍT ZVEŘEJNĚNOU WEBOVOU HRU"
            } else {
                "B OPEN PUBLISHED WEB GAME"
            },
        );
        line(&mut out[13], PAGE);
        line(
            &mut out[14],
            if cs {
                "W WEBOVÉ SLUŽBY    F1 / ESC / P ZAVŘÍT"
            } else {
                "W WEB SERVICES    F1 / ESC / P CLOSE"
            },
        );
    }
}
impl Work {
    pub async fn fetch(self) -> Finished {
        let result = tokio::time::timeout(Duration::from_secs(12), self.read())
            .await
            .unwrap_or(Err("published version timeout"));
        Finished {
            serial: self.serial,
            epoch: self.epoch,
            result,
            _memory: self._memory,
        }
    }
    async fn read(&self) -> Result<Published, &'static str> {
        if self.cancel.load(Ordering::Acquire) {
            return Err("cancelled");
        }
        let client = sop_native::http_client()
            .http1_only()
            .redirect(reqwest::redirect::Policy::none())
            .connect_timeout(Duration::from_secs(5))
            .timeout(Duration::from_secs(10))
            .user_agent(concat!(
                "StreetsOfPrague-Native/",
                env!("CARGO_PKG_VERSION"),
                " (+https://github.com/jonasjancarik/streets-of-prague)"
            ))
            .build()
            .map_err(|_| "version client")?;
        let mut response = client
            .get(ENDPOINT)
            .header(reqwest::header::CACHE_CONTROL, "no-store")
            .send()
            .await
            .map_err(|_| "version request")?;
        if !response.status().is_success()
            || response.content_length().is_some_and(|n| n > RAW as u64)
        {
            return Err("version status or byte bound");
        }
        let mut raw = Vec::new();
        raw.try_reserve_exact(RAW).map_err(|_| "version bytes")?;
        while let Some(chunk) = response.chunk().await.map_err(|_| "version body")? {
            if self.cancel.load(Ordering::Acquire) {
                return Err("cancelled");
            }
            if chunk.len() > RAW - raw.len() {
                return Err("version byte bound");
            }
            raw.extend_from_slice(&chunk);
        }
        parse(&raw)
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn source_version_schema_keeps_unknown_fields_but_refuses_bombs_and_wrong_types() {
        let raw=br#"{"game":"v1-a","built":"2026-12-06","map":"praha_now","mapFormat":4,"mapsAccepted":["praha_now"],"future":true}"#;
        let p = parse(raw).unwrap();
        assert_eq!(p.game, "v1-a");
        assert_eq!(p.maps_accepted.unwrap(), ["praha_now"]);
        assert_eq!(
            parse(br#"{"game":"source-legacy"}"#).unwrap().game,
            "source-legacy"
        );
        assert!(parse(&vec![b' '; RAW + 1]).is_err());
        assert!(parse(br#"{"game":1}"#).is_err());
        let mut v: serde_json::Value = serde_json::from_slice(raw).unwrap();
        v["game"] = "\u{0}".into();
        assert!(parse(&serde_json::to_vec(&v).unwrap()).is_err());
    }
    #[test]
    fn disabling_automatic_checks_preserves_manual_work() {
        for automatic in [false, true] {
            let budget = GraphBudget::new(Default::default());
            let mut state = State::default();
            let now = Instant::now();
            let work = if automatic {
                state.visible(&budget, 1, now)
            } else {
                state.request(&budget, 1, now)
            }.unwrap().unwrap();
            state.stop_automatic();
            assert_eq!(work.cancel.load(Ordering::Acquire), automatic);
        }
    }

    #[test]
    fn visibility_is_independent_of_panel_lifetime_but_bound_to_epoch() {
        let budget = GraphBudget::new(Default::default());
        let mut state = State::default();
        let now = Instant::now();
        for (index, epoch) in [2, 3].into_iter().enumerate() {
            let at = now + EVERY * index as u32;
            let work = state.visible(&budget, 2, at).unwrap().unwrap();
            state.leave_panel();
            assert!(!work.cancel.load(Ordering::Acquire));
            state.finish(
                Finished {
                    serial: work.serial,
                    epoch: 2,
                    result: Ok(parse(br#"{"game":"x"}"#).unwrap()),
                    _memory: work._memory,
                },
                epoch,
                false,
            );
            assert!(
                state
                    .visible(&budget, epoch, at + Duration::from_secs(899))
                    .unwrap()
                    .is_none()
            );
            assert_eq!(matches!(state.status, Status::Ready), epoch == 2);
            assert!(state.published.take().is_some() == (epoch == 2));
        }
    }
    #[test]
    fn cancellation_epoch_and_fifteen_minute_policy_do_not_replay_or_mutate_source() {
        let budget = GraphBudget::new(Default::default());
        let mut state = State::default();
        let now = Instant::now();
        let work = state.request(&budget, 2, now).unwrap().unwrap();
        let serial = work.serial;
        state.cancel();
        state.finish(Finished{serial,epoch:2,result:Ok(parse(br#"{"game":"x","built":"today","map":"praha","mapFormat":4,"mapsAccepted":["praha"]}"#).unwrap()),_memory:work._memory},3,true);
        assert!(state.published.is_none());
        assert!(
            state
                .request(&budget, 3, now + Duration::from_secs(899))
                .unwrap()
                .is_none()
        );
        assert!(state.request(&budget, 3, now + EVERY).unwrap().is_some());
        let mut rows = std::array::from_fn(|_| String::with_capacity(96));
        state.rows(&mut rows, true);
        assert!(
            rows.iter()
                .all(|s| s.len() <= 96 && s.chars().count() <= 64)
        );
    }
}
