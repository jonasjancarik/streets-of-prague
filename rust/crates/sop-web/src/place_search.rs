//! Browser Find a place (F) on the open map. Native `native_map_search` /
//! Source dev.ts lookup through the SAME shared rules
//! (`native_map_search/data.rs`): the area's own `names.json` catalogue,
//! accent folding, prefix/UTF-16-length/original-order ranking with eight
//! hits, coordinates and Google Maps / Mapy.cz links, and the online address
//! lookup on Enter (Source's OpenStreetMap Nominatim request, built and
//! decoded by the shared helpers; only the fetch is the page's own). Choosing
//! a result only selects it on the existing map (`directions::Map::
//! search_choose`); the map's own Confirm is what hands it to the shared
//! Satnav. No router, target, mover, game clock or save field lives here.
//!
//! Funding, all from the same Source Cache before the storage exists:
//! - this owner (query, eight bounded hits, row labels, one parked request):
//!   one CPU loan for as long as the map's search exists (`UI_BYTES`, typed
//!   maximum asserted); published online hits move into the same slots;
//! - the names read: a `NAMES_STAGE` loan held by the job across its bounded
//!   512 KiB fetch and scan, and by its result until published or discarded;
//! - the catalogue: its exact typed invoice, reserved before the second decode
//!   while the stage is still held (the real overlap), kept while it is used;
//! - one address request: the shared `ADDRESS_STAGE` loan, reserved before
//!   its URL exists and held by the job and its result (encoded answer,
//!   transient rows, decoded candidate hits) until published or discarded.
use crate::native_map_search_data as data;
use anyhow::{Context, Result, ensure};
use sop_app::persistence::preferences::Lang;
use sop_world::{
    streaming::{Cache, TemporaryCpu},
    tile_job::PreparedTile,
};
use std::{
    cell::Cell,
    mem::size_of,
    sync::{
        Arc, Weak,
        atomic::{AtomicUsize, Ordering},
    },
};
use wasm_bindgen::{JsCast, prelude::*};

/// The owner's own loan (Native reserves 32 KiB for its larger row/cache set).
pub const UI_BYTES: usize = 16 * 1024;
/// Names IO: the same allowance Native holds before its bounded read and scan.
pub const NAMES_STAGE: usize = 2 * 1024 * 1024;

pub struct Hit {
    pub label: Box<str>,
    /// Map metres (catalogue rows) or longitude/latitude (`geographic`).
    pub point: [f64; 2],
    pub geographic: bool,
}
/// Rows drop before the credit that paid for them.
struct Catalogue {
    names: data::Names,
    credit: TemporaryCpu,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Names {
    /// Not asked yet in this opening.
    Waiting,
    Loading,
    Ready,
    /// The area publishes no `names.json` (an explicit 404).
    Absent,
    /// Read, size or format refused.
    Failed,
    /// The Source Cache could not fund the read or the catalogue now.
    Busy,
}
/// How the last address request of this owner ended (status and wording).
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Address {
    /// The answer listed places (shown with the attribution).
    Found,
    /// The service answered with an empty list.
    Empty,
    /// No answer: offline, refused, CORS or the stream broke.
    Network,
    /// The service answered with an HTTP error.
    Server,
    /// The answer exceeded the shared 64 KiB bound (refused, not truncated).
    TooLarge,
    /// The answer was not the shared Source format (refused as a whole).
    Invalid,
}
pub struct Search {
    active: bool,
    query: String,
    hits: Vec<Hit>,
    selected: Option<usize>,
    note: Option<&'static str>,
    catalogue: Option<Catalogue>,
    names: Names,
    attempted: bool,
    pending: Option<u64>,
    serial: u64,
    /// The one address request of this owner: its serial and AbortController.
    address: Option<(u64, JsValue)>,
    /// A prepared request the page has not started yet.
    ready: Option<PlaceAddressJob>,
    /// The shown hits are the online answer for exactly `query`.
    online: bool,
    outcome: Option<Address>,
    /// Issued jobs hold only a Weak; closing or dropping the search ends it.
    scope: Arc<()>,
    /// Stage bytes a names/address job or its unpublished result still holds.
    stage_out: Arc<AtomicUsize>,
    revision: u64,
    _credit: TemporaryCpu,
}
/// A stage loan; counted on its owner's ledger until it drops.
struct Stage {
    credit: TemporaryCpu,
    out: Arc<AtomicUsize>,
}
impl Stage {
    fn new(credit: TemporaryCpu, out: &Arc<AtomicUsize>) -> Self {
        out.fetch_add(credit.bytes(), Ordering::AcqRel);
        Self { credit, out: out.clone() }
    }
}
impl Drop for Stage {
    fn drop(&mut self) {
        self.out.fetch_sub(self.credit.bytes(), Ordering::AcqRel);
    }
}
/// Typed maximum: the boxed owner (with its parked request), its scope token
/// and stage counter, the query, eight hits with their bounded labels, and
/// the transient fold/coordinate copies of one query.
const UI_REQUIRED: usize = size_of::<Search>()
    + 2 * size_of::<usize>()
    + 2 * size_of::<usize>()
    + size_of::<AtomicUsize>()
    + data::QUERY_LIMIT
    + data::LOCAL_HITS * (size_of::<Hit>() + data::LABEL_LIMIT)
    + 4 * data::QUERY_LIMIT
    + 1024;
const _: () = assert!(UI_REQUIRED <= UI_BYTES);
// Published online hits take the current result slots without growing them.
const _: () = assert!(data::ADDRESS_HITS <= data::LOCAL_HITS);

thread_local! {
    /// The page's one address request slot (Native `Rate`, kept across map,
    /// search and Scene lifetimes): whether a request is in flight, and when
    /// the last one started. Page wall time is network policy only, never
    /// game time.
    static SLOT: Cell<(bool, f64)> = const { Cell::new((false, f64::NEG_INFINITY)) };
}
/// Holding this is the one request in flight; it frees on the job's or
/// result's actual drop (completion or discard), never on cancellation.
struct Request(());
impl Request {
    fn claim() -> Option<Self> {
        SLOT.with(|slot| {
            let (busy, last) = slot.get();
            let now = js_sys::Date::now();
            // A clock moved backwards does not hold requests forever.
            if busy || (0. ..data::ADDRESS_INTERVAL_MS as f64).contains(&(now - last)) {
                return None;
            }
            slot.set((true, now));
            Some(Self(()))
        })
    }
    fn in_flight() -> bool {
        SLOT.with(|slot| slot.get().0)
    }
}
impl Drop for Request {
    fn drop(&mut self) {
        SLOT.with(|slot| slot.set((false, slot.get().1)));
    }
}
fn abort_controller() -> Result<JsValue> {
    let ctor: js_sys::Function = js_sys::Reflect::get(&js_sys::global(), &JsValue::from_str("AbortController"))
        .ok()
        .and_then(|c| c.dyn_into().ok())
        .context("AbortController unavailable")?;
    js_sys::Reflect::construct(&ctor, &js_sys::Array::new()).map_err(|_| anyhow::anyhow!("AbortController refused"))
}
fn abort(controller: &JsValue) {
    if let Ok(f) = js_sys::Reflect::get(controller, &JsValue::from_str("abort"))
        && let Ok(f) = f.dyn_into::<js_sys::Function>()
    {
        let _ = f.call0(controller);
    }
}

pub enum Submission {
    None,
    Picked(usize),
}

impl Drop for Search {
    fn drop(&mut self) {
        self.cancel_address();
    }
}
impl Search {
    /// The loan first; nothing is allocated if it is refused.
    pub fn new(cache: &Cache<PreparedTile>) -> Option<Box<Self>> {
        let credit = cache.reserve_temporary_cpu(UI_BYTES)?;
        Some(Box::new(Self {
            active: false,
            query: String::with_capacity(data::QUERY_LIMIT),
            hits: Vec::with_capacity(data::LOCAL_HITS),
            selected: None,
            note: None,
            catalogue: None,
            names: Names::Waiting,
            attempted: false,
            pending: None,
            serial: 0,
            address: None,
            ready: None,
            online: false,
            outcome: None,
            scope: Arc::new(()),
            stage_out: Arc::new(AtomicUsize::new(0)),
            revision: 0,
            _credit: credit,
        }))
    }
    pub fn active(&self) -> bool {
        self.active
    }
    pub fn cpu_bytes(&self) -> usize {
        self._credit.bytes()
            + self.catalogue.as_ref().map_or(0, |c| c.credit.bytes())
            + self.stage_out.load(Ordering::Acquire)
    }
    fn changed(&mut self) {
        self.revision = self.revision.wrapping_add(1);
    }
    /// Query change, close or drop: the request is aborted and can no longer
    /// publish; its job/result keeps its own loan until it actually ends.
    fn cancel_address(&mut self) {
        if let Some((_, controller)) = self.address.take() {
            abort(&controller);
        }
        self.ready = None;
    }
    /// F / "Find a place": the previous query and catalogue are kept.
    pub fn open(&mut self) {
        self.active = true;
        self.selected = None;
        if self.names == Names::Busy {
            self.names = Names::Waiting;
        }
        self.attempted = false;
        self.changed();
        if !self.online {
            self.local();
        }
    }
    /// Escape / Back / the map closing. A names read or address request still
    /// in flight is cancelled: its result can no longer publish.
    pub fn close(&mut self) {
        self.active = false;
        self.selected = None;
        if self.pending.take().is_some() {
            self.scope = Arc::new(());
            self.names = Names::Waiting;
        }
        if self.address.is_some() {
            self.cancel_address();
            self.note = None;
        }
        self.ready = None;
        self.changed();
    }
    /// The whole text of the page's input (typing or an ordinary paste). Over
    /// the shared limit or with control characters the previous query stays.
    pub fn set_query(&mut self, value: &str) -> Result<()> {
        ensure!(self.active, "place search is closed");
        if value.len() > data::QUERY_LIMIT {
            self.note = Some("input_limit");
            self.changed();
            return Ok(());
        }
        if value.chars().any(char::is_control) {
            self.note = Some("invalid");
            self.changed();
            return Ok(());
        }
        self.changed();
        if value == self.query && (self.online || self.address.is_some()) {
            // The same text (e.g. a composition end): the answer or the
            // request for it stays.
            return Ok(());
        }
        // A changed query makes any request for the old one stale.
        self.cancel_address();
        if value != self.query {
            self.query.clear();
            self.query.push_str(value);
        }
        self.local();
        Ok(())
    }
    /// Source dev.ts `input`: coordinates or a map link first, then the names.
    fn local(&mut self) {
        self.hits.clear();
        self.selected = None;
        self.note = None;
        self.online = false;
        if let Some([lon, lat]) = data::coordinates(&self.query) {
            self.hits.push(Hit {
                label: format!("{lat:.5}, {lon:.5}").into_boxed_str(),
                point: [lon, lat],
                geographic: true,
            });
            return;
        }
        if let Some(c) = &self.catalogue {
            for i in c.names.matches(&self.query).into_iter().flatten() {
                let n = &c.names.rows[i];
                self.hits.push(Hit {
                    label: n.label.clone(),
                    point: n.point,
                    geographic: false,
                });
            }
            if self.hits.is_empty() && data::fold(self.query.trim()).chars().count() >= 2 {
                self.note = Some("no_match");
            }
        }
    }
    /// Arrows / D-pad: the shared wrapping step.
    pub fn step(&mut self, next: bool) {
        if !self.active || self.hits.is_empty() {
            return;
        }
        let n = self.hits.len();
        self.selected = Some(match (self.selected, next) {
            (Some(i), true) => (i + 1) % n,
            (Some(i), false) => (i + n - 1) % n,
            (None, true) => 0,
            (None, false) => n - 1,
        });
        self.changed();
    }
    /// Enter: the selected result, else typed coordinates/link, else Source's
    /// online address lookup for the query (prepared here, started by the
    /// page). An answer already shown for this query is kept (Native's
    /// cache), and a request in flight is not repeated.
    pub fn submit(&mut self, cache: &Cache<PreparedTile>, bounds: Option<[f64; 4]>) -> Submission {
        if !self.active {
            return Submission::None;
        }
        if let Some(i) = self.selected {
            return Submission::Picked(i);
        }
        if !self.online && self.hits.first().is_some_and(|h| h.geographic) {
            return Submission::Picked(0);
        }
        if self.query.trim().is_empty() || self.online || self.address.is_some() {
            return Submission::None;
        }
        self.note = Some(self.prepare_address(cache, bounds));
        self.changed();
        Submission::None
    }
    /// Funded before anything is built; refused plainly when the map has no
    /// bounds, the Cache cannot pay, or the page's one request slot is busy
    /// or used within the last second.
    fn prepare_address(&mut self, cache: &Cache<PreparedTile>, bounds: Option<[f64; 4]>) -> &'static str {
        let Some(bounds) = bounds else { return "address_unavailable" };
        let Some(credit) = cache.reserve_temporary_cpu(data::ADDRESS_STAGE) else {
            return "address_busy";
        };
        let stage = Stage::new(credit, &self.stage_out);
        let query = self.query.trim();
        let Ok(url) = data::address_url(data::ADDRESS_ENDPOINT, bounds, query, data::Reach::Map) else {
            return "address_unavailable";
        };
        let Ok(controller) = abort_controller() else { return "address_unavailable" };
        let Some(request) = Request::claim() else { return "throttle" };
        let Some(serial) = self.serial.checked_add(1) else { return "address_unavailable" };
        self.serial = serial;
        let signal = js_sys::Reflect::get(&controller, &JsValue::from_str("signal")).unwrap_or(JsValue::UNDEFINED);
        self.ready = Some(PlaceAddressJob {
            url,
            signal,
            query: query.into(),
            scope: Arc::downgrade(&self.scope),
            serial,
            stage,
            request,
        });
        self.address = Some((serial, controller));
        "looking"
    }
    /// The prepared request, once, for the page to start.
    pub fn address_job(&mut self) -> Option<PlaceAddressJob> {
        self.ready.take()
    }
    /// Publish the answer of THIS request for THIS query; a stale one is
    /// dropped (its hits first, then its stage loan and request slot). A
    /// refused answer keeps the query and the results already shown.
    pub fn finish_address(&mut self, done: PlaceAddressResult) -> bool {
        let PlaceAddressResult { result, query, scope, serial, stage, request } = done;
        let current = scope.upgrade().is_some_and(|s| Arc::ptr_eq(&s, &self.scope));
        if !current
            || self.address.as_ref().map(|a| a.0) != Some(serial)
            || query.as_ref() != self.query.trim()
        {
            drop(result);
            drop(stage);
            drop(request);
            return false;
        }
        self.address = None;
        match result {
            Ok(hits) => {
                self.hits.clear();
                self.hits.extend(hits);
                self.selected = None;
                self.online = true;
                self.outcome = Some(if self.hits.is_empty() { Address::Empty } else { Address::Found });
                self.note = Some(if self.hits.is_empty() { "online_empty" } else { "online" });
            }
            Err(failure) => {
                self.outcome = Some(failure);
                self.note = Some(match failure {
                    Address::Server => "address_server",
                    Address::TooLarge => "address_too_large",
                    Address::Invalid => "address_invalid",
                    _ => "address_network",
                });
            }
        }
        drop(stage);
        drop(request);
        self.changed();
        true
    }
    /// A shown result (its row tapped/clicked, or submitted).
    pub fn hit(&self, index: usize) -> Result<(&str, [f64; 2], bool)> {
        ensure!(self.active, "place search is closed");
        let h = self.hits.get(index).context("place search result absent")?;
        Ok((&h.label, h.point, h.geographic))
    }
    /// The map refused the result ("outside" Prague / "beyond" this map).
    pub fn refused(&mut self, index: usize, note: &'static str) {
        self.selected = Some(index);
        self.note = Some(note);
        self.changed();
    }
    /// The names read for this opening, once: funded before it exists.
    pub fn names_job(&mut self, cache: &Cache<PreparedTile>, base: &str) -> Result<Option<PlaceNamesJob>> {
        if !self.active || self.catalogue.is_some() || self.pending.is_some() || self.attempted {
            return Ok(None);
        }
        self.attempted = true;
        ensure!(base.len() <= 2048, "bounded data location");
        let Some(credit) = cache.reserve_temporary_cpu(NAMES_STAGE) else {
            self.names = Names::Busy;
            self.changed();
            return Ok(None);
        };
        let stage = Stage::new(credit, &self.stage_out);
        self.serial = self.serial.checked_add(1).context("place names serial exhausted")?;
        self.pending = Some(self.serial);
        self.names = Names::Loading;
        self.changed();
        Ok(Some(PlaceNamesJob {
            base: base.to_owned(),
            scope: Arc::downgrade(&self.scope),
            serial: self.serial,
            stage,
        }))
    }
    /// Publish a names read of THIS opening; a stale one is dropped (its raw
    /// bytes first, then its stage loan). Returns whether it was published.
    pub fn finish(&mut self, done: PlaceNamesResult, cache: &Cache<PreparedTile>) -> bool {
        let PlaceNamesResult { scope, serial, result, stage } = done;
        let current = scope.upgrade().is_some_and(|s| Arc::ptr_eq(&s, &self.scope));
        if !current || self.pending != Some(serial) {
            drop(result);
            drop(stage);
            return false;
        }
        self.pending = None;
        self.names = match result {
            Ok(None) => Names::Absent,
            Err(_) => Names::Failed,
            Ok(Some(raw)) => match cache.reserve_temporary_cpu(raw.invoice) {
                None => {
                    // Retried at the next opening.
                    self.attempted = false;
                    Names::Busy
                }
                Some(credit) => match data::Names::decode(&raw.bytes, raw.count, raw.invoice) {
                    Ok(names) => {
                        self.catalogue = Some(Catalogue { names, credit });
                        Names::Ready
                    }
                    Err(_) => Names::Failed,
                },
            },
        };
        drop(stage);
        self.changed();
        // An address answer or request for this query is not replaced by
        // the names arriving later.
        if self.active && !self.online && self.address.is_none() {
            self.local();
        }
        true
    }
    /// The page's search panel (localized; the existing informal map voice).
    pub fn view(&self, lang: Lang) -> serde_json::Value {
        let cs = lang == Lang::Cs;
        let t = |en: &'static str, c: &'static str| if cs { c } else { en };
        let note = match self.note {
            Some("no_match") => Some(t(
                "No street by that name here. Press Enter to look the address up online.",
                "Ulice s tímto názvem tu není. Enter ji vyhledá jako adresu online.",
            )),
            Some("looking") => Some(t("Looking the address up on OpenStreetMap…", "Hledám adresu na OpenStreetMap…")),
            Some("online") => Some(t("Addresses from OpenStreetMap:", "Adresy z OpenStreetMap:")),
            Some("online_empty") => Some(t("Nothing found in this part of Prague.", "V téhle části Prahy se nic nenašlo.")),
            Some("address_network") => Some(t(
                "The address search isn’t reachable right now; street names still work.",
                "Hledání adres teď není dostupné; názvy ulic fungují dál.",
            )),
            Some("address_server") => Some(t(
                "The address search answered with an error; street names still work.",
                "Hledání adres odpovědělo chybou; názvy ulic fungují dál.",
            )),
            Some("address_too_large") => Some(t(
                "The address search sent more than this game accepts; street names still work.",
                "Hledání adres poslalo víc, než hra přijme; názvy ulic fungují dál.",
            )),
            Some("address_invalid") => Some(t(
                "The address search sent an answer this game can’t read; street names still work.",
                "Hledání adres poslalo odpověď, kterou hra nepřečte; názvy ulic fungují dál.",
            )),
            Some("address_busy") => Some(t(
                "The address search can’t start right now; the map still works.",
                "Hledání adres teď nejde spustit; mapa funguje dál.",
            )),
            Some("throttle") => Some(t(
                "Wait a moment before looking up another address.",
                "Před dalším hledáním adresy chvilku počkej.",
            )),
            Some("address_unavailable") => Some(t(
                "This map can’t look up addresses. Choose a street or place from the list, or type coordinates.",
                "Tahle mapa adresy hledat neumí. Vyber ulici nebo místo ze seznamu, nebo zadej souřadnice.",
            )),
            Some("input_limit") => Some(t("The search text is too long.", "Text hledání je příliš dlouhý.")),
            Some("invalid") => Some(t("That text can’t be searched.", "Tenhle text nejde vyhledat.")),
            Some("outside") => Some(t("Pick a spot inside Prague.", "Vyber místo uvnitř Prahy.")),
            Some("beyond") => Some(t("This map doesn’t reach that place yet.", "Tahle mapa tam zatím nesahá.")),
            _ => None,
        };
        let names = match self.names {
            Names::Loading => Some(t("Loading street names…", "Načítání názvů ulic…")),
            Names::Absent => Some(t(
                "This map has no list of street names. Coordinates and map links still work.",
                "Tahle mapa nemá seznam názvů ulic. Souřadnice a odkazy na mapu fungují.",
            )),
            Names::Failed => Some(t(
                "Street names aren’t available right now. Coordinates and map links still work.",
                "Názvy ulic teď nejsou dostupné. Souřadnice a odkazy na mapu fungují.",
            )),
            Names::Busy => Some(t(
                "Street names can’t load right now; the map still works.",
                "Názvy ulic se teď nemůžou načíst; mapa funguje dál.",
            )),
            Names::Waiting | Names::Ready => None,
        };
        serde_json::json!({
            "open":self.active,"revision":self.revision,"query":self.query,
            "hits":self.hits.iter().enumerate().map(|(i,h)|serde_json::json!({"label":h.label,"selected":self.selected==Some(i)})).collect::<Vec<_>>(),
            "selected":self.selected,
            "note":note.or(names),
            "names":self.names,
            "busy":self.address.is_some(),
            "attribution":data::ADDRESS_ATTRIBUTION,
            "title":t("Find a place","Najít místo"),
            "label":t("Street, place, address, coordinates or a map link","Ulice, místo, adresa, souřadnice nebo odkaz na mapu"),
            "hint":t("Type a street or place on this map, coordinates, or a Google Maps or Mapy.cz link. Enter looks an address up online.","Napiš ulici nebo místo na téhle mapě, souřadnice nebo odkaz z Google Maps či Mapy.cz. Enter vyhledá adresu online."),
            "results":t("Places found","Nalezená místa"),
            "back":t("Back to the map","Zpět na mapu"),
            "keys":t("↑/↓ choose · Enter select or look up · Esc back to the map","↑/↓ výběr · Enter vybrat nebo vyhledat · Esc zpět na mapu"),
        })
    }
    pub fn status(&self) -> serde_json::Value {
        serde_json::json!({
            "active":self.active,"query":self.query,"selected":self.selected,"note":self.note,"revision":self.revision,
            "hits":self.hits.iter().map(|h|serde_json::json!({"label":h.label,"point":h.point,"geographic":h.geographic})).collect::<Vec<_>>(),
            "names":self.names,"pending":self.pending.is_some(),
            "catalogue":self.catalogue.as_ref().map(|c|serde_json::json!({"rows":c.names.rows.len(),"retained_bytes":c.names.retained_bytes(),"credit":c.credit.bytes()})),
            "funding":{"ui":self._credit.bytes(),"ui_required":UI_REQUIRED,"names_stage":NAMES_STAGE,"address_stage":data::ADDRESS_STAGE,"stage_held":self.stage_out.load(Ordering::Acquire)},
            "address":{"endpoint":data::ADDRESS_ENDPOINT,"reach":"map","language":data::ADDRESS_LANGUAGE,"attribution":data::ADDRESS_ATTRIBUTION,
                "body_limit":data::ADDRESS_BODY,"interval_ms":data::ADDRESS_INTERVAL_MS,
                "pending":self.address.is_some(),"ready":self.ready.as_ref().map(|j|j.url.as_str()),"in_flight":Request::in_flight(),
                "online":self.online,"outcome":self.outcome},
            "source_lookup":"dev.ts","shared_rules":"native_map_search/data.rs",
        })
    }
}

/// The bytes of one names read, scanned (count and exact typed invoice).
struct Raw {
    bytes: Vec<u8>,
    count: usize,
    invoice: usize,
}
/// One owned names read: no WebGame borrow across the fetch.
#[wasm_bindgen]
pub struct PlaceNamesJob {
    base: String,
    scope: Weak<()>,
    serial: u64,
    stage: Stage,
}
/// Its result; the raw bytes drop before the stage loan that paid for them.
#[wasm_bindgen]
pub struct PlaceNamesResult {
    scope: Weak<()>,
    serial: u64,
    result: Result<Option<Raw>>,
    stage: Stage,
}
#[wasm_bindgen]
impl PlaceNamesJob {
    /// Source dev.ts `fetch(dataUrl(area, 'names.json'))`, bounded by the
    /// shared 512 KiB limit; a 404 is the area's explicit absence.
    pub async fn run(self) -> PlaceNamesResult {
        let Self { base, scope, serial, stage } = self;
        let result: Result<Option<Raw>> = async {
            ensure!(scope.strong_count() > 0, "place search closed");
            let raw = crate::browser::FetchAssets(base)
                .read_limited("names.json", None, data::RAW_LIMIT, true)
                .await?;
            ensure!(scope.strong_count() > 0, "place search closed");
            raw.map(|bytes| -> Result<Raw> {
                let (count, invoice) = data::invoice(&bytes)?;
                Ok(Raw { bytes, count, invoice })
            })
            .transpose()
        }
        .await;
        PlaceNamesResult { scope, serial, result, stage }
    }
}
/// One owned address request: the page's only one in flight (its `Request`),
/// paid by its stage loan. No WebGame borrow across the fetch.
#[wasm_bindgen]
pub struct PlaceAddressJob {
    url: String,
    signal: JsValue,
    query: Box<str>,
    scope: Weak<()>,
    serial: u64,
    stage: Stage,
    request: Request,
}
/// Its result: candidate hits drop before the stage loan that paid for them,
/// and the request slot frees only when this is published or discarded.
#[wasm_bindgen]
pub struct PlaceAddressResult {
    result: Result<Vec<Hit>, Address>,
    query: Box<str>,
    scope: Weak<()>,
    serial: u64,
    stage: Stage,
    request: Request,
}
#[wasm_bindgen]
impl PlaceAddressJob {
    /// Source dev.ts `fetch(url, { headers: { 'Accept-Language': 'cs' } })`,
    /// bounded to the shared 64 KiB, then the shared decoder. An aborted
    /// request still returns its result (and loan) for discarding.
    pub async fn run(self) -> PlaceAddressResult {
        let Self { url, signal, query, scope, serial, stage, request } = self;
        let result: Result<Vec<Hit>, Address> = if scope.strong_count() == 0 {
            Err(Address::Network)
        } else {
            match crate::browser::read_url(&url, ["Accept-Language", data::ADDRESS_LANGUAGE], &signal, data::ADDRESS_BODY).await {
                Err(crate::browser::UrlFailure::Network) => Err(Address::Network),
                Err(crate::browser::UrlFailure::Server) => Err(Address::Server),
                Err(crate::browser::UrlFailure::TooLarge) => Err(Address::TooLarge),
                Ok(raw) => data::decode_addresses(&raw)
                    .map(|rows| rows.into_iter().map(|a| Hit { label: a.label, point: a.point, geographic: true }).collect())
                    .map_err(|_| Address::Invalid),
            }
        };
        drop(url);
        PlaceAddressResult { result, query, scope, serial, stage, request }
    }
}
