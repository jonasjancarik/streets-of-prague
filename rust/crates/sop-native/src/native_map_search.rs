//! Explicit Source lookup service and paid Native search state; no movement.
#[path = "native_map_search/data.rs"]
mod data;
use anyhow::{Context, Result, ensure};
pub use data::{QUERY_LIMIT, coordinates};
use sop_app::persistence::preferences::Lang;
use sop_core::network::{GraphBudget, GraphMemory};
use sop_world::MapIndex;
use std::{
    sync::{Arc, Weak},
    time::{Duration, Instant},
};
use tokio::task::AbortHandle;
pub const DEFAULT_ENDPOINT: &str = data::ADDRESS_ENDPOINT;
/// Source request header (shared with the browser's fetch).
pub const ACCEPT_LANGUAGE: &str = data::ADDRESS_LANGUAGE;
const UI_BYTES: usize = 32 * 1024;
const NAMES_STAGE: usize = 2 * 1024 * 1024;
const HTTP_STAGE: usize = data::ADDRESS_STAGE;
const HTTP_BODY: usize = data::ADDRESS_BODY;
const ONLINE_HITS: usize = data::ADDRESS_HITS;
const CACHE: usize = 8;
const ROWS: usize = 12;
#[derive(Clone)]
pub struct Hit {
    pub label: Box<str>,
    pub point: [f64; 2],
    pub geographic: bool,
}
struct Names {
    data: data::Names,
    _memory: GraphMemory,
}
struct Scope {
    epoch: u64,
    map: Weak<MapIndex>,
    _memory: GraphMemory,
}
// A single request owns the paid clipboard scratch through event delivery.
// Invalidation cannot release it early or apply it to a reopened search.
pub struct Paste {
    _scope: Arc<Scope>,
    valid: Arc<std::sync::atomic::AtomicBool>,
}
impl Paste {
    pub fn valid(&self) -> bool {
        self.valid.load(std::sync::atomic::Ordering::Acquire)
    }
}
struct Pending {
    serial: u64,
    abort: Option<AbortHandle>,
}
struct Cached {
    query: Box<str>,
    hits: Vec<Hit>,
}
enum Payload {
    Names(Names),
    Addresses { query: Box<str>, hits: Vec<Hit> },
}
pub struct Finished {
    scope: Arc<Scope>,
    serial: u64,
    kind: bool,
    result: Result<Payload, String>,
    _memory: Option<GraphMemory>,
    _request: Option<Request>,
}
// Local street matching folds diacritics. Include address numbers, spaces
// and decimal coordinates without growing the retained HUD or input buffers.
const PAD_KEYS: &[u8] = b"abcdefghijklmnopqrstuvwxyz 0123456789-/.,";
#[derive(Default)]
pub struct State {
    pad_index: usize,
    scope: Option<Arc<Scope>>,
    active: bool,
    query: String,
    preedit: String,
    composing: bool,
    paste: Weak<std::sync::atomic::AtomicBool>,
    endpoint: Option<Box<str>>,
    names: Option<Names>,
    names_pending: Option<Pending>,
    names_attempted: bool,
    pending: Option<Pending>,
    serial: u64,
    revision: u64,
    cache: Vec<Cached>,
    hits: Vec<Hit>,
    selected: Option<usize>,
    note: Option<&'static str>,
    rows: [String; ROWS],
}
// One paid UI owner includes maximum cached/display strings and the bounded
// explicit clipboard/coordinate-input transient. Name storage and IO are separate.
const UI_REQUIRED: usize = std::mem::size_of::<State>()
    + std::mem::size_of::<Scope>()
    + 2 * std::mem::size_of::<usize>()
    + 2 * QUERY_LIMIT
    + ROWS * 256
    + 512
    + CACHE
        * (std::mem::size_of::<Cached>()
            + QUERY_LIMIT
            + ONLINE_HITS * (std::mem::size_of::<Hit>() + data::LABEL_LIMIT))
    + data::LOCAL_HITS * (std::mem::size_of::<Hit>() + data::LABEL_LIMIT)
    + 4096;
const _: () = assert!(UI_REQUIRED <= UI_BYTES);
impl Drop for State {
    fn drop(&mut self) {
        self.cancel();
    }
}
pub fn endpoint(value: &str) -> Result<String> {
    ensure!(value.len() <= 512, "geocoding endpoint length");
    let url = reqwest::Url::parse(value)?;
    ensure!(
        matches!(url.scheme(), "https" | "http")
            && url.host_str().is_some()
            && url.username().is_empty()
            && url.password().is_none()
            && url.fragment().is_none(),
        "geocoding endpoint must be HTTP(S), without credentials or fragment"
    );
    ensure!(
        url.as_str().len() <= 512,
        "geocoding canonical endpoint length"
    );
    Ok(url.into())
}
fn serial(value: &mut u64) -> Result<u64> {
    *value = value
        .checked_add(1)
        .context("map search serial exhausted")?;
    Ok(*value)
}
impl State {
    pub fn active(&self) -> bool {
        self.active
    }
    pub fn revision(&self) -> u64 {
        self.revision
    }
    fn changed(&mut self) -> Result<()> {
        self.cancel_paste();
        self.revision = self
            .revision
            .checked_add(1)
            .context("map search input revision exhausted")?;
        Ok(())
    }
    pub fn memory_wait(&mut self) {
        self.note = Some("memory");
    }
    pub fn input_limit(&mut self) {
        self.note = Some("input_limit");
    }
    pub fn paste_failed(&mut self) {
        self.note = Some("paste_error");
    }
    pub fn begin_paste(&mut self) -> Option<Paste> {
        if !self.active || self.composing || self.paste.upgrade().is_some() {
            return None;
        }
        let valid = Arc::new(std::sync::atomic::AtomicBool::new(true));
        self.paste = Arc::downgrade(&valid);
        Some(Paste { _scope: self.scope.clone()?, valid })
    }
    pub fn cancel_paste(&mut self) {
        if let Some(flag) = self.paste.upgrade() {
            flag.store(false, std::sync::atomic::Ordering::Release);
        }
    }
    pub fn accepts_paste(&self, paste: &Paste) -> bool {
        self.active && !self.composing && paste.valid()
            && self.paste.ptr_eq(&Arc::downgrade(&paste.valid))
    }
    pub fn outside(&mut self) {
        self.note = Some("outside");
    }
    pub fn composing(&self) -> bool {
        self.composing
    }
    pub fn open(
        &mut self,
        index: &Arc<MapIndex>,
        epoch: u64,
        budget: &GraphBudget,
        configured: &str,
    ) -> Result<()> {
        ensure!(epoch > 0, "map search epoch");
        if !self
            .scope
            .as_ref()
            .is_some_and(|s| s.epoch == epoch && s.map.ptr_eq(&Arc::downgrade(index)))
        {
            let memory = budget.reserve_memory(UI_BYTES)?;
            let url = endpoint(configured)?;
            self.cancel();
            let mut fresh = Self::default();
            fresh.scope = Some(Arc::new(Scope {
                epoch,
                map: Arc::downgrade(index),
                _memory: memory,
            }));
            fresh.endpoint = Some(url.into_boxed_str());
            fresh.query = String::with_capacity(QUERY_LIMIT);
            fresh.preedit = String::with_capacity(QUERY_LIMIT);
            fresh.cache = Vec::with_capacity(CACHE);
            fresh.hits = Vec::with_capacity(data::LOCAL_HITS);
            fresh.rows = std::array::from_fn(|_| String::with_capacity(256));
            *self = fresh;
        }
        self.active = true;
        self.pad_index = 0;
        self.selected = None;
        self.preedit.clear();
        self.composing = false;
        self.local();
        Ok(())
    }
    pub fn close(&mut self) {
        self.active = false;
        self.composing = false;
        self.preedit.clear();
        self.cancel();
        self.names_attempted = false;
    }
    fn cancel(&mut self) {
        self.cancel_paste();
        if let Some(p) = self.pending.take()
            && let Some(abort) = p.abort
        {
            abort.abort();
        }
        if let Some(p) = self.names_pending.take()
            && let Some(abort) = p.abort
        {
            abort.abort();
        }
    }
    pub fn text(&mut self, text: &str) -> Result<()> {
        ensure!(self.active, "map search closed");
        ensure!(
            text.chars().all(|c| !c.is_control()),
            "map search text contains controls"
        );
        if self
            .query
            .len()
            .checked_add(text.len())
            .is_none_or(|n| n > QUERY_LIMIT)
        {
            self.note = Some("input_limit");
            return Ok(());
        }
        self.changed()?;
        if let Some(p) = self.pending.take()
            && let Some(abort) = p.abort
        {
            abort.abort();
        }
        self.query.push_str(text);
        self.local();
        Ok(())
    }
    pub fn backspace(&mut self) -> Result<()> {
        self.changed()?;
        if let Some(p) = self.pending.take()
            && let Some(abort) = p.abort
        {
            abort.abort();
        }
        self.query.pop();
        self.local();
        Ok(())
    }
    pub fn clear(&mut self) -> Result<()> {
        self.changed()?;
        if let Some(p) = self.pending.take()
            && let Some(abort) = p.abort
        {
            abort.abort();
        }
        self.query.clear();
        self.local();
        Ok(())
    }
    pub fn preedit(&mut self, text: &str) -> Result<()> {
        self.cancel_paste();
        ensure!(text.len() <= QUERY_LIMIT, "map search composition limit");
        self.preedit.clear();
        self.preedit.push_str(text);
        self.composing = !text.is_empty();
        Ok(())
    }
    pub fn step_selection(&mut self, next: bool) {
        if !self.hits.is_empty() {
            self.selected = Some(match (self.selected, next) {
                (Some(i), true) => (i + 1) % self.hits.len(),
                (Some(i), false) => (i + self.hits.len() - 1) % self.hits.len(),
                (None, true) => 0,
                (None, false) => self.hits.len() - 1,
            });
        }
    }
    pub fn choose(&self, index: usize) -> Result<Hit> {
        ensure!(self.active, "map search closed");
        self.hits
            .get(index)
            .cloned()
            .context("map search result absent")
    }
    fn local(&mut self) {
        self.hits.clear();
        self.selected = None;
        self.note = None;
        if let Some(point) = coordinates(&self.query) {
            self.hits.push(Hit {
                // Keep full precision in the point, never publish the pasted URL as a pin.
                label: format!("{:.5}, {:.5}", point[1], point[0]).into_boxed_str(),
                point,
                geographic: true,
            });
            return;
        }
        if let Some(names) = &self.names {
            for i in names.data.matches(&self.query).into_iter().flatten() {
                let n = &names.data.rows[i];
                self.hits.push(Hit {
                    label: n.label.clone(),
                    point: n.point,
                    geographic: false,
                });
            }
        }
    }
    pub fn prepare_names(&mut self, budget: &GraphBudget) -> Result<Option<NamesWork>> {
        if !self.active
            || self.names.is_some()
            || self.names_pending.is_some()
            || self.names_attempted
        {
            return Ok(None);
        }
        let memory = budget.reserve_memory(NAMES_STAGE)?;
        let scope = self.scope.as_ref().context("map search scope")?.clone();
        let serial = serial(&mut self.serial)?;
        self.names_attempted = true;
        self.names_pending = Some(Pending {
            serial,
            abort: None,
        });
        self.note = Some("names_loading");
        Ok(Some(NamesWork {
            scope,
            serial,
            budget: budget.clone(),
            memory,
        }))
    }
    pub fn prepare_submit(
        &mut self,
        index: &Arc<MapIndex>,
        budget: &GraphBudget,
        rate: &Arc<Rate>,
    ) -> Result<Submission> {
        ensure!(self.active, "map search closed");
        if let Some(i) = self.selected {
            return self.choose(i).map(Submission::Picked);
        }
        if coordinates(&self.query).is_some() {
            return self.choose(0).map(Submission::Picked);
        }
        if self.query.trim().is_empty() || self.pending.is_some() {
            return Ok(Submission::None);
        }
        if let Some(cache) = self
            .cache
            .iter()
            .find(|c| c.query.as_ref() == self.query.trim())
        {
            self.hits.clear();
            self.hits.extend(cache.hits.iter().cloned());
            self.note = Some("online");
            return Ok(Submission::None);
        }
        let memory = budget.reserve_memory(HTTP_STAGE)?;
        let scope = self.scope.as_ref().context("map search scope")?.clone();
        ensure!(
            scope.map.ptr_eq(&Arc::downgrade(index)),
            "map search foreign projection owner"
        );
        let bounds = index.bbox_wgs84.context("geocoding actual map bounds")?;
        let query = self.query.trim().to_owned().into_boxed_str();
        let url = request_url(
            self.endpoint
                .as_deref()
                .context("map search endpoint absent")?,
            bounds,
            &query,
        )?;
        let serial = serial(&mut self.serial)?;
        self.note = Some("looking");
        let Some(request) = rate.claim()? else {
            self.note = Some("throttle");
            return Ok(Submission::None);
        };
        // Source replaces the street list with the lookup notice. An arrow
        // or click during the request must not choose an old local result.
        self.hits.clear();
        self.pending = Some(Pending {
            serial,
            abort: None,
        });
        Ok(Submission::Work(AddressWork {
            scope,
            serial,
            query,
            url,
            memory,
            request,
        }))
    }
    pub fn bind(&mut self, key: WorkKey, abort: AbortHandle) -> Result<()> {
        if !self.active
            || self
                .scope
                .as_ref()
                .is_none_or(|s| !Arc::ptr_eq(s, &key.scope))
        {
            abort.abort();
            anyhow::bail!("stale search task");
        }
        let pending = if key.online {
            &mut self.pending
        } else {
            &mut self.names_pending
        };
        if let Some(p) = pending.as_mut().filter(|p| p.serial == key.serial) {
            p.abort = Some(abort);
            Ok(())
        } else {
            abort.abort();
            anyhow::bail!("stale search task serial")
        }
    }
    pub fn finish(&mut self, done: Finished) -> bool {
        if !self.active
            || self
                .scope
                .as_ref()
                .is_none_or(|s| !Arc::ptr_eq(s, &done.scope))
        {
            return false;
        }
        let pending = if done.kind {
            &mut self.pending
        } else {
            &mut self.names_pending
        };
        if pending.as_ref().is_none_or(|p| p.serial != done.serial) {
            return false;
        }
        *pending = None;
        if self.changed().is_err() {
            return false;
        }
        match done.result {
            Ok(Payload::Names(names)) => {
                self.names = Some(names);
                if self.pending.is_none() && !matches!(self.note, Some("online" | "online_error")) {
                    self.local();
                }
            }
            Ok(Payload::Addresses { query, hits }) => {
                if query.as_ref() != self.query.trim() {
                    return false;
                }
                if self.cache.len() == CACHE {
                    self.cache.remove(0);
                }
                self.hits.clear();
                self.hits.extend(hits.iter().cloned());
                self.selected = None;
                self.cache.push(Cached { query, hits });
                self.note = Some("online");
            }
            Err(_) if done.kind => self.note = Some("online_error"),
            Err(_) if self.pending.is_none() && !matches!(self.note, Some("online" | "online_error")) => {
                self.note = Some("names_error");
            }
            Err(_) => {}
        }
        true
    }
    fn pad_at(&self, offset: i32) -> usize {
        (self.pad_index as i32 + offset).rem_euclid(PAD_KEYS.len() as i32) as usize
    }
    pub fn pad_shift(&mut self, delta: i32) {
        self.pad_index = self.pad_at(delta);
    }
    pub fn pad_char(&self) -> char {
        char::from(PAD_KEYS[self.pad_index])
    }
    pub fn rows(&mut self, lang: Lang, pad: bool) -> &[String; ROWS] {
        let cs = lang == Lang::Cs;
        for r in &mut self.rows {
            r.clear();
        }
        self.rows[0].push_str(if cs {
            "HLEDÁNÍ MÍSTA  © přispěvatelé OpenStreetMap / Nominatim"
        } else {
            "FIND A PLACE  © OpenStreetMap contributors / Nominatim"
        });
        let start = self
            .query
            .char_indices()
            .rev()
            .nth(59)
            .map_or(0, |(i, _)| i);
        self.rows[1].push_str(&self.query[start..]);
        if self.composing {
            let room = 64usize.saturating_sub(self.rows[1].chars().count());
            self.rows[1].extend(self.preedit.chars().take(room));
        }
        let note = match self.note {
            Some("looking") => {
                if cs {
                    "Hledání adresy…"
                } else {
                    "Looking up the address…"
                }
            }
            Some("online") => {
                if cs {
                    "Adresy z OpenStreetMap"
                } else {
                    "Addresses from OpenStreetMap"
                }
            }
            Some("online_error") => {
                if cs {
                    "Adresa není dostupná; názvy ulic a mapa fungují."
                } else {
                    "Address search unavailable; streets and map still work."
                }
            }
            Some("names_error") => {
                if cs {
                    "Názvy ulic nejsou dostupné; souřadnice fungují."
                } else {
                    "Street names unavailable; coordinates still work."
                }
            }
            Some("names_loading") => {
                if cs {
                    "Načítání názvů ulic…"
                } else {
                    "Loading street names…"
                }
            }
            Some("throttle") => {
                if cs {
                    "Před dalším hledáním chvíli počkejte."
                } else {
                    "Wait briefly before another address search."
                }
            }
            Some("memory") => {
                if cs {
                    "Paměť je zaneprázdněná; mapa zůstává dostupná."
                } else {
                    "Search resources are busy; the map remains available."
                }
            }
            Some("outside") => {
                if cs {
                    "Vyberte místo uvnitř Prahy."
                } else {
                    "Choose a point inside Prague."
                }
            }
            Some("paste_error") => {
                if cs {
                    "Schránku nelze přečíst; místo můžete napsat."
                } else {
                    "Clipboard unavailable; you can type the place."
                }
            }
            Some("input_limit") => {
                if cs {
                    "Text je příliš dlouhý."
                } else {
                    "Search text is too long."
                }
            }
            _ if pad && !self.composing => {
                if cs {
                    "Nahoru/dolů volí výsledek. Bez volby A hledá adresu online."
                } else {
                    "Up/down selects a match. With none selected A searches online."
                }
            }
            _ => {
                if cs {
                    "Psaní hledá v místních názvech; Enter hledá adresu."
                } else {
                    "Type for local streets; Enter looks up an address."
                }
            }
        };
        self.rows[2].push_str(note);
        for (i, hit) in self.hits.iter().enumerate() {
            self.rows[i + 3].push_str(if self.selected == Some(i) { "> " } else { "  " });
            self.rows[i + 3].extend(hit.label.chars().take(60));
        }
        if pad && !self.composing {
            self.rows[11].push_str("< ");
            for offset in -3..=3 {
                let key = char::from(PAD_KEYS[self.pad_at(offset)]);
                if offset == 0 { self.rows[11].push('['); }
                self.rows[11].push(if key == ' ' { '_' } else { key });
                if offset == 0 { self.rows[11].push(']'); }
            }
            self.rows[11].push_str(if cs {
                " > LB/RB SKOK  X PSÁT  Y MAZAT  A OK  B MAPA"
            } else {
                " > LB/RB SKIP  X TYPE  Y ERASE  A OK  B MAP"
            });
            return &self.rows;
        }
        self.rows[11].push_str(if cs {
            "ŠIPKY VOLBA  ENTER VYBRAT/HLEDAT  ESC MAPA"
        } else {
            "ARROWS SELECT  ENTER CHOOSE/LOOK UP  ESC MAP"
        });
        &self.rows
    }
    pub fn pointer_item(&self, row: usize) -> Option<usize> {
        self.active
            .then_some(row.checked_sub(3)?)
            .filter(|i| *i < self.hits.len())
    }
    pub fn focus(&mut self, index: usize) -> bool {
        if index < self.hits.len() && self.selected != Some(index) {
            self.selected = Some(index);
            true
        } else {
            false
        }
    }
    pub fn status(&self) -> serde_json::Value {
        serde_json::json!({"active":self.active,"query":self.query,"pad_char":self.pad_char(),"selected":self.selected,"names":self.names.as_ref().map(|n|n.data.rows.len()),"names_bytes":self.names.as_ref().map(|n|n.data.retained_bytes()),"loading_names":self.names_pending.is_some(),"pending":self.pending.is_some(),"hits":self.hits.iter().map(|h|serde_json::json!({"name":h.label,"point":h.point,"geographic":h.geographic})).collect::<Vec<_>>(),"note":self.note,"endpoint":self.endpoint,"attribution":data::ADDRESS_ATTRIBUTION,"client_version":env!("CARGO_PKG_VERSION"),"source_lookup":"dev.ts","native_action":"select_existing_map_then_confirm_satnav"})
    }
}
/// Native's validated endpoint, then the shared Source/Native request
/// (`data::address_url`, bounded to the actual map: `Reach::Map`).
pub fn request_url(endpoint: &str, bounds: [f64; 4], query: &str) -> Result<reqwest::Url> {
    let url = data::address_url(
        &self::endpoint(endpoint)?,
        bounds,
        query,
        data::Reach::Map,
    )?;
    Ok(reqwest::Url::parse(&url)?)
}
/// The shared answer rules (`data::decode_addresses`) as Native hits.
fn decode_addresses(raw: &[u8]) -> Result<Vec<Hit>> {
    Ok(data::decode_addresses(raw)?
        .into_iter()
        .map(|a| Hit {
            label: a.label,
            point: a.point,
            geographic: true,
        })
        .collect())
}

/// Only an issued work item can produce its current-scope task binding/completion.
pub struct WorkKey {
    scope: Arc<Scope>,
    serial: u64,
    online: bool,
}
pub struct NamesWork {
    scope: Arc<Scope>,
    serial: u64,
    budget: GraphBudget,
    memory: GraphMemory,
}
pub struct AddressWork {
    scope: Arc<Scope>,
    serial: u64,
    query: Box<str>,
    url: reqwest::Url,
    memory: GraphMemory,
    request: Request,
}
pub enum Submission {
    None,
    Picked(Hit),
    Work(AddressWork),
}
impl NamesWork {
    pub fn key(&self) -> WorkKey {
        WorkKey {
            scope: self.scope.clone(),
            serial: self.serial,
            online: false,
        }
    }
    pub fn read_limit(&self) -> usize {
        data::RAW_LIMIT
    }
    pub fn finish(self, raw: Result<Vec<u8>>) -> Finished {
        let result = (|| -> Result<Payload> {
            let raw = raw?;
            let (count, bytes) = data::invoice(&raw)?;
            let memory = self.budget.reserve_memory(bytes)?;
            let names = data::Names::decode(&raw, count, bytes)?;
            Ok(Payload::Names(Names {
                data: names,
                _memory: memory,
            }))
        })()
        .map_err(|_: anyhow::Error| {
            "Street names are unavailable; coordinates and the map still work.".to_owned()
        });
        Finished {
            scope: self.scope,
            serial: self.serial,
            kind: false,
            result,
            _memory: Some(self.memory),
            _request: None,
        }
    }
}
impl AddressWork {
    pub fn key(&self) -> WorkKey {
        WorkKey {
            scope: self.scope.clone(),
            serial: self.serial,
            online: true,
        }
    }
    pub fn url(&self) -> reqwest::Url {
        self.url.clone()
    }
    pub fn read_limit(&self) -> usize {
        HTTP_BODY
    }
    pub fn finish(self, raw: Result<Vec<u8>>) -> Finished {
        let result = raw
            .and_then(|raw| decode_addresses(&raw))
            .map(|hits| Payload::Addresses {
                query: self.query,
                hits,
            })
            .map_err(|_: anyhow::Error| {
                "Address search is unavailable; street names and the map still work.".to_owned()
            });
        Finished {
            scope: self.scope,
            serial: self.serial,
            kind: true,
            result,
            _memory: Some(self.memory),
            _request: Some(self.request),
        }
    }
}
/// One concrete Native application request slot, retained across map/Scene resets.
/// Its wall time is network policy only, never gameplay dt or Source time.
pub struct Rate {
    state: std::sync::Mutex<(Option<Instant>, bool)>,
    _memory: GraphMemory,
}
struct Request {
    rate: Arc<Rate>,
}
impl Drop for Request {
    fn drop(&mut self) {
        if let Ok(mut state) = self.rate.state.lock() {
            state.1 = false;
        }
    }
}
impl Rate {
    pub fn new(budget: &GraphBudget) -> Result<Arc<Self>> {
        let memory = budget
            .reserve_memory(std::mem::size_of::<Self>() + 2 * std::mem::size_of::<usize>())?;
        Ok(Arc::new(Self {
            state: std::sync::Mutex::new((None, false)),
            _memory: memory,
        }))
    }
    fn claim(self: &Arc<Self>) -> Result<Option<Request>> {
        let mut state = self
            .state
            .lock()
            .map_err(|_| anyhow::anyhow!("geocoding request owner poisoned"))?;
        if state.1
            || state
                .0
                .is_some_and(|last| {
                    last.elapsed() < Duration::from_millis(data::ADDRESS_INTERVAL_MS)
                })
        {
            return Ok(None);
        }
        *state = (Some(Instant::now()), true);
        Ok(Some(Request { rate: self.clone() }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use sop_core::network::{GraphBudget, GraphLimits};
    #[test]
    fn pad_alphabet_wraps_and_keeps_keyboard_ime_and_attribution() {
        let mut s = State::default();
        for lang in [Lang::Cs, Lang::En] {
            for _ in 0..PAD_KEYS.len() {
                let key = s.pad_char();
                let rows = s.rows(lang, true);
                assert!(rows[0].contains("OpenStreetMap"));
                assert!(rows[11].contains(&format!("[{}]", if key == ' ' { '_' } else { key })));
                assert!(rows.iter().all(|row| row.chars().count() <= 64 && row.len() <= 256));
                assert!(rows[11].chars().count() <= 64 && rows[11].len() <= 256);
                s.pad_shift(-6);
                s.pad_shift(6);
                assert_eq!(s.pad_char(), key);
                s.pad_shift(-1);
            }
            assert_eq!(s.pad_char(), 'a');
            assert!(s.rows(lang, false)[11].contains("ENTER"));
            s.composing = true;
            assert!(s.rows(lang, true)[11].contains("ENTER"));
            s.composing = false;
        }
    }

    fn actual() -> (Arc<MapIndex>, Vec<u8>) {
        let root = std::env::var_os("SOP_TEST_DATA")
            .map(std::path::PathBuf::from)
            .unwrap_or_else(|| {
                std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
                    .join("../../../public/data/praha_now")
            });
        (
            Arc::new(MapIndex::decode(&std::fs::read(root.join("index.json")).unwrap()).unwrap()),
            std::fs::read(root.join("names.json")).unwrap(),
        )
    }
    #[test]
    fn late_paste_cannot_cross_input_focus_composition_or_map_lifetimes() {
        let (index, _) = actual();
        let budget = GraphBudget::new(GraphLimits::default());
        let base = budget.usage().bytes;
        let mut s = State::default();
        s.open(&index, 2, &budget, DEFAULT_ENDPOINT).unwrap();
        for action in 0..5 {
            let request = s.begin_paste().unwrap();
            assert!(s.accepts_paste(&request));
            assert!(s.begin_paste().is_none());
            match action {
                0 => s.text("Ž").unwrap(),
                1 => s.cancel_paste(),
                2 => {
                    s.preedit("ř").unwrap();
                    assert!(s.begin_paste().is_none());
                    s.preedit("").unwrap();
                }
                3 => { s.close(); s.open(&index,2,&budget,DEFAULT_ENDPOINT).unwrap(); }
                _ => s.open(&index,3,&budget,DEFAULT_ENDPOINT).unwrap(),
            }
            assert!(!s.accepts_paste(&request));
        }
        let request=s.begin_paste().unwrap();
        drop(s);
        assert!(!request.valid());
        assert!(budget.usage().bytes>base);
        drop(request);
        assert_eq!(budget.usage().bytes,base);
    }

    #[test]
    fn actual_source_names_rank_and_paid_work_cancel_without_publishing_a_stale_epoch() {
        let (index, raw) = actual();
        let budget = GraphBudget::new(GraphLimits::default());
        let base = budget.usage().bytes;
        let rate = Rate::new(&budget).unwrap();
        let rate_bytes = budget.usage().bytes - base;
        let mut s = State::default();
        s.open(&index, 2, &budget, DEFAULT_ENDPOINT).unwrap();
        let owner = budget.usage().bytes;
        let blocked = budget
            .reserve_memory(budget.limits().bytes - owner - NAMES_STAGE + 1)
            .unwrap();
        assert!(s.prepare_names(&budget).is_err());
        assert!(!s.names_attempted && s.names_pending.is_none());
        drop(blocked);
        assert_eq!(budget.usage().bytes, owner);
        let names = s.prepare_names(&budget).unwrap().unwrap();
        assert_eq!(budget.usage().bytes, owner + NAMES_STAGE);
        let done = names.finish(Ok(raw.clone()));
        assert!(budget.usage().bytes > owner + NAMES_STAGE);
        assert!(s.finish(done));
        assert_eq!(s.names.as_ref().unwrap().data.rows.len(), 9539);
        let retained = s.names.as_ref().unwrap().data.retained_bytes();
        assert_eq!(retained, 666925);
        assert_eq!(budget.usage().bytes, owner + retained);
        // Use the ordinary local matcher and preserve the folded Czech label.
        for shift in [13, -13, 17, -3, -11, 10, -5] {
            s.pad_shift(shift);
            let mut glyph = [0; 4];
            s.text(s.pad_char().encode_utf8(&mut glyph)).unwrap();
        }
        assert_eq!(s.query, "narodni");
        assert!(s.hits.iter().any(|h| h.label.as_ref() == "Národní"));
        assert!(s.pending.is_none());
        s.clear().unwrap();
        s.text("Narodni").unwrap();
        assert!(s.hits.iter().any(|h| h.label.as_ref() == "Národní"));
        s.clear().unwrap();
        s.text("KARLU\u{30a}V MOST").unwrap();
        s.step_selection(false);
        assert_eq!(s.selected, Some(s.hits.len() - 1));
        s.step_selection(true);
        assert_eq!(s.selected, Some(0));
        let Submission::Picked(bridge) = s.prepare_submit(&index, &budget, &rate).unwrap() else {
            panic!("keyboard selection must use the local hit");
        };
        assert_eq!(bridge.label.as_ref(), "Karlův most");
        assert_eq!(bridge.point, [-3881.4, 2986.4]);
        s.clear().unwrap();
        s.text("Karlův most").unwrap();
        let chosen = s
            .hits
            .iter()
            .find(|h| h.label.as_ref() == "Karlův most")
            .unwrap();
        assert_eq!(chosen.point, [-3881.4, 2986.4]);
        assert!(!chosen.geographic);
        for lang in [Lang::En, Lang::Cs] {
            assert!(
                s.rows(lang, false)
                    .iter()
                    .all(|r| r.chars().count() <= 64 && r.len() <= 256)
            );
        }
        s.clear().unwrap();
        s.text("50.08730, 14.42060").unwrap();
        let Submission::Picked(hit) = s.prepare_submit(&index, &budget, &rate).unwrap() else {
            panic!("coordinates must not make an HTTP request")
        };
        assert_eq!(hit.point, [14.4206, 50.0873]);
        assert!(s.pending.is_none());
        s.clear().unwrap();
        s.text("Národní 1").unwrap();
        let Submission::Work(work) = s.prepare_submit(&index, &budget, &rate).unwrap() else {
            panic!("explicit request absent")
        };
        let credit = budget.usage().bytes;
        assert!(work.url().as_str().starts_with(DEFAULT_ENDPOINT));
        s.text(" changed").unwrap();
        let done = work.finish(Ok(
            r#"[{"lon":"14.4206","lat":"50.0873","display_name":"Národní 1, Praha, Česko"}]"#
                .as_bytes()
                .to_vec(),
        ));
        assert_eq!(budget.usage().bytes, credit);
        assert!(!s.finish(done));
        assert_eq!(budget.usage().bytes, owner + retained);
        s.close();
        s.open(&index, 3, &budget, DEFAULT_ENDPOINT).unwrap();
        assert!(s.names.is_none());
        let done = s.prepare_names(&budget).unwrap().unwrap().finish(Ok(raw));
        s.close();
        assert!(!s.finish(done));
        drop(s);
        drop(rate);
        assert!(rate_bytes > 0);
        assert_eq!(budget.usage().bytes, base);
    }
    #[test]
    fn cached_results_and_request_credit_survive_until_actual_publication() {
        let (index, _) = actual();
        let budget = GraphBudget::new(GraphLimits::default());
        let rate = Rate::new(&budget).unwrap();
        let mut s = State::default();
        s.open(&index, 2, &budget, DEFAULT_ENDPOINT).unwrap();
        let baseline = budget.usage().bytes;
        s.text("Národní 1").unwrap();
        let names = s.prepare_names(&budget).unwrap().unwrap();
        let Submission::Work(work) = s.prepare_submit(&index, &budget, &rate).unwrap() else {
            panic!("explicit work")
        };
        let done = work.finish(Ok(
            br#"[{"lon":"14.4206","lat":"50.0873","display_name":"Narodni 1, Praha, Cesko"}]"#
                .to_vec(),
        ));
        assert!(
            rate.claim().unwrap().is_none(),
            "queued completion still owns the request"
        );
        assert!(s.finish(done));
        assert_eq!(budget.usage().bytes, baseline + NAMES_STAGE);
        assert!(
            rate.claim().unwrap().is_none(),
            "publication does not bypass the one-second interval"
        );
        let loaded = names.finish(Ok(br#"{"Local name":[1.0,2.0]}"#.to_vec()));
        assert!(s.finish(loaded));
        assert_eq!(s.hits[0].label.as_ref(), "Narodni 1, Praha, Cesko");
        s.clear().unwrap();
        s.text("Národní 1").unwrap();
        assert!(matches!(
            s.prepare_submit(&index, &budget, &rate).unwrap(),
            Submission::None
        ));
        assert_eq!(s.note, Some("online"));
        assert!(
            s.pending.is_none(),
            "cached request needs no new HTTP owner"
        );
        s.clear().unwrap();
        s.text("Different address").unwrap();
        rate.state.lock().unwrap().0 = Some(Instant::now() - Duration::from_secs(2));
        let Submission::Work(work) = s.prepare_submit(&index, &budget, &rate).unwrap() else {
            panic!("released request")
        };
        s.close();
        assert!(
            rate.claim().unwrap().is_none(),
            "cancelled task retains credit until actually dropped"
        );
        drop(work);
        drop(s);
        drop(rate);
        assert_eq!(budget.usage().bytes, 0);
    }
    #[test]
    fn pending_address_replaces_local_keyboard_and_pointer_targets() {
        let (index, _) = actual();
        let budget = GraphBudget::new(GraphLimits::default());
        let rate = Rate::new(&budget).unwrap();
        let mut s = State::default();
        s.open(&index, 1, &budget, DEFAULT_ENDPOINT).unwrap();
        s.text("Narodni").unwrap();
        let names = s.prepare_names(&budget).unwrap().unwrap();
        assert!(s.finish(names.finish(Ok(br#"{"Narodni":[1.0,2.0]}"#.to_vec()))));
        assert_eq!(s.pointer_item(3), Some(0));
        let Submission::Work(_work) = s.prepare_submit(&index, &budget, &rate).unwrap() else {
            panic!("address request expected");
        };
        s.step_selection(true);
        assert!(s.selected.is_none() && s.pointer_item(3).is_none());
        s.backspace().unwrap();
        assert_eq!(s.pointer_item(3), Some(0));
    }

    #[test]
    fn coordinate_link_uses_a_short_label_without_rounding_the_destination() {
        let mut s = State::default();
        s.query.push_str("https://mapy.com/?x=14.4206123&y=50.0873876");
        s.local();
        let hit = &s.hits[0];
        assert_eq!(hit.label.as_ref(), "50.08739, 14.42061");
        assert_eq!(hit.point, [14.4206123, 50.0873876]);
        assert!(hit.geographic);
    }

    #[test]
    fn explicit_provider_and_source_coordinate_links_are_bounded_and_do_not_need_network() {
        assert_eq!(coordinates("14.42060,50.08730"), Some([14.4206, 50.0873]));
        assert_eq!(
            coordinates("https://www.google.com/maps/@50.08730,14.42060,18z"),
            Some([14.4206, 50.0873])
        );
        assert_eq!(
            coordinates("https://mapy.com/?x=14.4206&y=50.0873"),
            Some([14.4206, 50.0873])
        );
        assert!(coordinates("not coordinates").is_none());
        assert!(coordinates("91.000,14.000").is_none());
        let url = request_url(
            DEFAULT_ENDPOINT,
            [14., 49., 15., 51.],
            "Národní & Karlův most",
        )
        .unwrap();
        let pairs = url
            .query_pairs()
            .collect::<std::collections::BTreeMap<_, _>>();
        assert_eq!(pairs["q"], "Národní & Karlův most");
        assert_eq!(pairs["viewbox"], "14,51,15,49");
        assert_eq!(pairs["limit"], "6");
        assert_eq!(pairs["bounded"], "1");
        // The shared builder writes exactly what Native's query serializer wrote.
        assert_eq!(
            url.as_str(),
            "https://nominatim.openstreetmap.org/search?format=jsonv2&limit=6&bounded=1&viewbox=14%2C51%2C15%2C49&q=N%C3%A1rodn%C3%AD+%26+Karl%C5%AFv+most"
        );
        // The browser observer's canonical request for the actual Ujezd bounds.
        assert_eq!(
            data::address_url(
                DEFAULT_ENDPOINT,
                [14.3985, 50.0765, 14.4155, 50.0865],
                "Všehrdova, Praha",
                data::Reach::Map
            )
            .unwrap(),
            "https://nominatim.openstreetmap.org/search?format=jsonv2&limit=6&bounded=1&viewbox=14.3985%2C50.0865%2C14.4155%2C50.0765&q=V%C5%A1ehrdova%2C+Praha"
        );
        assert!(
            data::address_url(
                DEFAULT_ENDPOINT,
                [14., 49., 15., 51.],
                "x",
                data::Reach::Anywhere
            )
            .unwrap()
            .contains("&bounded=0&")
        );
        let configured = request_url(
            "http://localhost:5000/search?key=a",
            [14., 49., 15., 51.],
            "a b",
        )
        .unwrap();
        assert_eq!(
            configured.as_str(),
            "http://localhost:5000/search?key=a&format=jsonv2&limit=6&bounded=1&viewbox=14%2C51%2C15%2C49&q=a+b"
        );
        assert!(request_url(DEFAULT_ENDPOINT, [f64::NAN, 49., 15., 51.], "x").is_err());
        assert!(
            request_url(
                DEFAULT_ENDPOINT,
                [14., 49., 15., 51.],
                &"x".repeat(QUERY_LIMIT + 1)
            )
            .is_err()
        );
        // Shared answer rules: first three parts, order kept, whole-answer refusal.
        let hits = decode_addresses(
            r#"[{"lon":"14.4057677","lat":"50.0830553","display_name":"Všehrdova, Malá Strana, Praha, Hlavní město Praha, Česko","place_id":1},{"lon":"14.4206","lat":"50.0873","display_name":"Národní 1, Praha, Česko"}]"#
                .as_bytes(),
        )
        .unwrap();
        assert_eq!(hits.len(), 2);
        assert_eq!(hits[0].label.as_ref(), "Všehrdova, Malá Strana, Praha");
        assert_eq!(hits[0].point, [14.4057677, 50.0830553]);
        assert_eq!(hits[1].label.as_ref(), "Národní 1, Praha, Česko");
        assert!(decode_addresses(b"[]").unwrap().is_empty());
        let refused: [&[u8]; 6] = [
            br#"{"lon":"14","lat":"50","display_name":"x"}"#,
            br#"[{"lon":14,"lat":"50","display_name":"x"}]"#,
            br#"[{"lon":"200","lat":"50","display_name":"x"}]"#,
            br#"[{"lon":"14","lat":"50"}]"#,
            br#"[{"lon":"NaN","lat":"50","display_name":"x"}]"#,
            b"not json",
        ];
        for bad in refused {
            assert!(decode_addresses(bad).is_err());
        }
        let seven = format!(
            "[{}]",
            [r#"{"lon":"14","lat":"50","display_name":"x"}"#; 7].join(",")
        );
        assert!(decode_addresses(seven.as_bytes()).is_err(), "never truncated to six");
        assert!(decode_addresses(&vec![b' '; HTTP_BODY + 1]).is_err());
        assert!(endpoint("file:///local").is_err());
        assert!(endpoint("https://user:pass@example.com/search").is_err());
        assert!(endpoint("https://example.com/search#wrong").is_err());
        assert!(endpoint("http://localhost:5000/search").is_ok());
    }
}
