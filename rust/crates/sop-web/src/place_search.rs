//! Browser Find a place (F) on the open map. Native `native_map_search` /
//! Source dev.ts lookup through the SAME shared parser
//! (`native_map_search/data.rs`): the area's own `names.json` catalogue,
//! accent folding, prefix/UTF-16-length/original-order ranking with eight
//! hits, coordinates and Google Maps / Mapy.cz links. Choosing a result only
//! selects it on the existing map (`directions::Map::search_choose`); the map's
//! own Confirm is what hands it to the shared Satnav. No router, target,
//! mover, clock, save field or online request lives here.
//!
//! Funding, all from the same Source Cache before the storage exists:
//! - this owner (query, eight bounded hits, row labels): one CPU loan for as
//!   long as the map's search exists (`UI_BYTES`, typed maximum asserted);
//! - the names read: a `NAMES_STAGE` loan held by the job across its bounded
//!   512 KiB fetch and scan, and by its result until published or discarded;
//! - the catalogue: its exact typed invoice, reserved before the second decode
//!   while the stage is still held (the real overlap), kept while it is used.
use crate::native_map_search_data as data;
use anyhow::{Context, Result, ensure};
use sop_app::persistence::preferences::Lang;
use sop_world::{
    streaming::{Cache, TemporaryCpu},
    tile_job::PreparedTile,
};
use std::{
    mem::size_of,
    sync::{
        Arc, Weak,
        atomic::{AtomicUsize, Ordering},
    },
};
use wasm_bindgen::prelude::*;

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
    /// Issued jobs hold only a Weak; closing or dropping the search ends it.
    scope: Arc<()>,
    /// Stage bytes a names job or its unpublished result still holds (CPU ledger).
    stage_out: Arc<AtomicUsize>,
    revision: u64,
    _credit: TemporaryCpu,
}
/// The names stage loan; counted on its owner's ledger until it drops.
struct Stage {
    credit: TemporaryCpu,
    out: Arc<AtomicUsize>,
}
impl Drop for Stage {
    fn drop(&mut self) {
        self.out.fetch_sub(self.credit.bytes(), Ordering::AcqRel);
    }
}
/// Typed maximum: the boxed owner, its scope token and stage counter, the
/// query, eight hits with their bounded labels, and the transient
/// fold/coordinate copies of one query.
const UI_REQUIRED: usize = size_of::<Search>()
    + 2 * size_of::<usize>()
    + 2 * size_of::<usize>()
    + size_of::<AtomicUsize>()
    + data::QUERY_LIMIT
    + data::LOCAL_HITS * (size_of::<Hit>() + data::LABEL_LIMIT)
    + 4 * data::QUERY_LIMIT
    + 1024;
const _: () = assert!(UI_REQUIRED <= UI_BYTES);

pub enum Submission {
    None,
    Picked(usize),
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
    /// F / "Find a place": the previous query and catalogue are kept.
    pub fn open(&mut self) {
        self.active = true;
        self.selected = None;
        if self.names == Names::Busy {
            self.names = Names::Waiting;
        }
        self.attempted = false;
        self.changed();
        self.local();
    }
    /// Escape / Back / the map closing. A names read still in flight is
    /// cancelled: its result can no longer publish (a fresh scope).
    pub fn close(&mut self) {
        self.active = false;
        self.selected = None;
        if self.pending.take().is_some() {
            self.scope = Arc::new(());
            self.names = Names::Waiting;
        }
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
        if value != self.query {
            self.query.clear();
            self.query.push_str(value);
        }
        self.changed();
        self.local();
        Ok(())
    }
    /// Source dev.ts `input`: coordinates or a map link first, then the names.
    fn local(&mut self) {
        self.hits.clear();
        self.selected = None;
        self.note = None;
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
    /// Enter: the selected result, else typed coordinates/link. Anything else
    /// is Source's online address lookup, which this browser does not offer.
    pub fn submit(&mut self) -> Submission {
        if !self.active {
            return Submission::None;
        }
        if let Some(i) = self.selected {
            return Submission::Picked(i);
        }
        if self.hits.first().is_some_and(|h| h.geographic) {
            return Submission::Picked(0);
        }
        if !self.query.trim().is_empty() {
            self.note = Some("address_unavailable");
            self.changed();
        }
        Submission::None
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
        self.stage_out.fetch_add(credit.bytes(), Ordering::AcqRel);
        let stage = Stage { credit, out: self.stage_out.clone() };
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
        if self.active {
            self.local();
        }
        true
    }
    /// The page's search panel (localized; the existing informal map voice).
    pub fn view(&self, lang: Lang) -> serde_json::Value {
        let cs = lang == Lang::Cs;
        let t = |en: &'static str, c: &'static str| if cs { c } else { en };
        let note = match self.note {
            Some("no_match") => Some(t("No street or place by that name on this map.", "Ulice ani místo s tímto názvem na téhle mapě nejsou.")),
            Some("address_unavailable") => Some(t(
                "Looking up addresses online isn’t available in this version. Choose a street or place from the list, or type coordinates.",
                "Hledání adres online v této verzi není k dispozici. Vyber ulici nebo místo ze seznamu, nebo zadej souřadnice.",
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
            "title":t("Find a place","Najít místo"),
            "label":t("Street, place, coordinates or a map link","Ulice, místo, souřadnice nebo odkaz na mapu"),
            "hint":t("Type a street or place on this map, coordinates, or a Google Maps or Mapy.cz link.","Napiš ulici nebo místo na téhle mapě, souřadnice nebo odkaz z Google Maps či Mapy.cz."),
            "results":t("Places found","Nalezená místa"),
            "back":t("Back to the map","Zpět na mapu"),
            "keys":t("↑/↓ choose · Enter select · Esc back to the map","↑/↓ výběr · Enter vybrat · Esc zpět na mapu"),
        })
    }
    pub fn status(&self) -> serde_json::Value {
        serde_json::json!({
            "active":self.active,"query":self.query,"selected":self.selected,"note":self.note,"revision":self.revision,
            "hits":self.hits.iter().map(|h|serde_json::json!({"label":h.label,"point":h.point,"geographic":h.geographic})).collect::<Vec<_>>(),
            "names":self.names,"pending":self.pending.is_some(),
            "catalogue":self.catalogue.as_ref().map(|c|serde_json::json!({"rows":c.names.rows.len(),"retained_bytes":c.names.retained_bytes(),"credit":c.credit.bytes()})),
            "funding":{"ui":self._credit.bytes(),"ui_required":UI_REQUIRED,"names_stage":NAMES_STAGE,"stage_held":self.stage_out.load(Ordering::Acquire)},
            "address_lookup":"unavailable","source_lookup":"dev.ts","shared_rules":"native_map_search/data.rs",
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
