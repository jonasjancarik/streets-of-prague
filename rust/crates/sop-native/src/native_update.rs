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
    /// This build, the one on the website and what the last check found.
    pub fn facts(&self, out: &mut [String], cs: bool) {
        use crate::native_build_identity as identity;
        let t = |en, cz| if cs { cz } else { en };
        let mut line = |row: usize, name: &str, value: &str| {
            let out = &mut out[row];
            out.clear();
            for c in name.chars().chain(value.chars()).take(64) {
                if out.len() + c.len_utf8() > 96 { break; }
                out.push(c);
            }
        };
        let unknown = t("unknown", "neznámá");
        line(0, t("This game  ", "Tato hra  "), identity::game().map_or(unknown, |g| g.trim_end_matches("-dirty")));
        let published = self.published.as_ref();
        line(1, t("On the website  ", "Na webu  "),
            published.map_or(t("not checked", "nezjištěno"), |p| &p.game));
        let built = published.and_then(|p| p.built.as_deref()).unwrap_or("");
        line(2, if built.is_empty() { "" } else { t("Published  ", "Zveřejněno  ") }, built);
        line(3, "", match self.status {
            Status::Idle => t("Checking doesn't download or install anything.", "Kontrola nic nestahuje ani neinstaluje."),
            Status::Checking => t("Asking the website…", "Zjišťuji na webu…"),
            Status::Failed => t("The website didn't answer. The game works without it.", "Web neodpověděl. Hra funguje i bez něj."),
            Status::Cancelled => t("The check was stopped.", "Kontrola byla zastavena."),
            Status::Throttled => t("The website can be asked once every 15 minutes.", "Web jde zkontrolovat jednou za 15 minut."),
            Status::Ready => match (identity::game(), published) {
                (Some(local), Some(p)) if local == p.game => t("The website has the same version.", "Na webu je stejná verze."),
                (Some(_), Some(_)) => t("The website has a different version.", "Na webu je jiná verze."),
                _ => t("This build doesn't know its own version.", "Tato sestava nezná svou verzi."),
            },
        });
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
        let mut rows: [String; 4] = std::array::from_fn(|_| String::with_capacity(96));
        state.facts(&mut rows, true);
        assert!(rows[0].starts_with("Tato hra  ") && !rows[3].is_empty());
        assert!(
            rows.iter()
                .all(|s| s.len() <= 96 && s.chars().count() <= 64)
        );
    }
}
