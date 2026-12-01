//! Worker-only source manual-save listing. The event thread receives summaries,
//! never opaque save payloads. Partial source enumeration is visibly incomplete.
use sop_app::persistence::{self, FileStorage, Storage};
use std::{cell::Cell, io, path::Path};
#[path = "../native_ui_language.rs"]
pub mod language;
#[path = "catalog_summary.rs"]
pub mod summary;

pub const MAX_KEYS: usize = 4096;
pub const MAX_KEY_BYTES: usize = 1024 * 1024;
pub const MAX_DIRECTORY_ENTRIES: usize = 16384;
pub const MAX_MANUAL: usize = 128;
pub const MAX_RAW_BYTES: usize = 32 * 1024 * 1024;

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize)]
pub enum Issue {
    Read,
    Resource,
}
#[derive(Clone, Debug, PartialEq, serde::Serialize)]
pub struct Entry {
    pub slot: String,
    pub readable: bool,
    pub at: f64,
    pub clock: f64,
    pub money: f64,
    pub in_car: bool,
    pub summary: Option<summary::Summary>,
}
#[derive(Clone, Debug, PartialEq, serde::Serialize)]
pub struct Catalog {
    pub entries: Vec<Entry>,
    /// Failed scans leave the host's cached language unchanged.
    pub language: Option<language::Lang>,
    /// None means the scan finished, including a genuinely empty profile.
    pub issue: Option<Issue>,
}
impl Catalog {
    fn failed(issue: Issue) -> Self {
        Self {
            entries: Vec::new(),
            language: None,
            issue: Some(issue),
        }
    }
}
fn issue(error: &io::Error) -> Issue {
    if matches!(
        error.kind(),
        io::ErrorKind::FileTooLarge | io::ErrorKind::OutOfMemory
    ) {
        Issue::Resource
    } else {
        Issue::Read
    }
}
/// No live state or preference writes. FileStorage retains its regular-file,
/// per-value cap and canonical key rules. Each directory is scanned once.
#[allow(
    dead_code,
    reason = "Canonical stored-language reader remains the standalone catalog/migration API"
)]
pub fn read(root: &Path, area: &str) -> Catalog {
    read_inner(root, area, None)
}
/// A session choice stays authoritative even when its preference write failed.
/// This path never reads the stored language, and never writes any profile key.
#[allow(
    dead_code,
    reason = "Integration owner passes cached UI language to catalog worker"
)]
pub fn read_with_language(root: &Path, area: &str, current: language::Lang) -> Catalog {
    let mut catalog = read_inner(root, area, Some(current));
    catalog.language = Some(current);
    catalog
}
fn read_inner(root: &Path, area: &str, current: Option<language::Lang>) -> Catalog {
    let store = match FileStorage::open(root) {
        Ok(s) => s,
        Err(_) => return Catalog::failed(Issue::Read),
    };
    let keys = match store.key_snapshot(MAX_DIRECTORY_ENTRIES, MAX_KEYS, MAX_KEY_BYTES) {
        Ok(k) => k,
        Err(e) => return Catalog::failed(issue(&e)),
    };
    if let Some(lang) = current {
        summarize_formatted(
            &store,
            keys,
            area,
            MAX_MANUAL,
            MAX_RAW_BYTES,
            summary::Formatting::with_language(lang),
        )
    } else {
        summarize(&store, keys, area, MAX_MANUAL, MAX_RAW_BYTES)
    }
}
fn summarize<S: Storage<Error = io::Error>>(
    store: &S,
    keys: Vec<String>,
    area: &str,
    max_manual: usize,
    max_raw: usize,
) -> Catalog {
    let formatting = summary::Formatting::read(store);
    summarize_formatted(store, keys, area, max_manual, max_raw, formatting)
}
fn summarize_formatted<S: Storage<Error = io::Error>>(
    store: &S,
    keys: Vec<String>,
    area: &str,
    max_manual: usize,
    max_raw: usize,
    formatting: summary::Formatting,
) -> Catalog {
    let view = View {
        store,
        keys,
        count: Cell::new(0),
        bytes: Cell::new(0),
        issue: Cell::new(None),
        max_manual,
        max_raw,
    };
    let entries = persistence::list_saves(&view, area)
        .into_iter()
        .map(|entry| {
            let mut summary = Entry {
                slot: entry.slot,
                readable: entry.data.is_some(),
                at: 0.,
                clock: 0.,
                money: 0.,
                in_car: false,
                summary: None,
            };
            if let Some(data) = entry.data {
                summary.at = data.at();
                summary.clock = data.clock();
                // These fields are source-validated scalars, not a Value view of
                // the document (unknown lone-surrogate strings remain opaque).
                summary.money = data
                    .field_value(&["money"])
                    .unwrap()
                    .unwrap()
                    .as_f64()
                    .unwrap();
                summary.in_car = data
                    .field_raw(&["car"])
                    .unwrap()
                    .is_some_and(|v| v.get().trim() != "null");
                summary.summary = Some(formatting.describe(&data));
            }
            summary
        })
        .collect();
    Catalog {
        entries,
        language: Some(formatting.language()),
        issue: view.issue.get(),
    }
}
struct View<'a, S> {
    store: &'a S,
    keys: Vec<String>,
    count: Cell<usize>,
    bytes: Cell<usize>,
    issue: Cell<Option<Issue>>,
    max_manual: usize,
    max_raw: usize,
}
impl<S: Storage<Error = io::Error>> Storage for View<'_, S> {
    type Error = io::Error;
    fn length(&self) -> io::Result<usize> {
        Ok(self.keys.len())
    }
    fn key(&self, index: usize) -> io::Result<Option<String>> {
        Ok(self.keys.get(index).cloned())
    }
    fn get_item(&self, key: &str) -> io::Result<Option<String>> {
        if self.count.get() >= self.max_manual {
            self.issue.set(Some(Issue::Resource));
            return Err(io::Error::new(
                io::ErrorKind::FileTooLarge,
                "manual save count limit",
            ));
        }
        self.count.set(self.count.get() + 1);
        let raw = self
            .store
            .get_item(key)
            .inspect_err(|e| self.issue.set(Some(issue(e))))?;
        let bytes = raw.as_ref().map_or(0, String::len);
        if bytes > self.max_raw.saturating_sub(self.bytes.get()) {
            self.issue.set(Some(Issue::Resource));
            return Err(io::Error::new(
                io::ErrorKind::FileTooLarge,
                "manual save payload limit",
            ));
        }
        self.bytes.set(self.bytes.get() + bytes);
        Ok(raw)
    }
    fn set_item(&mut self, _: &str, _: &str) -> io::Result<()> {
        unreachable!("read-only catalog")
    }
    fn remove_item(&mut self, _: &str) -> io::Result<()> {
        unreachable!("read-only catalog")
    }
}
/// Worker-only deletion of an exact listed manual slot. No auto/preference key
/// can be selected through this interface. No game or baseline changes.
pub fn remove(root: &Path, slot: &str) -> io::Result<()> {
    if !slot.starts_with("hand:") || slot.len() > MAX_KEY_BYTES {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "not a listed manual slot",
        ));
    }
    FileStorage::open(root)?.remove_item(&persistence::key(slot))
}

#[cfg(test)]
#[path = "catalog_tests.rs"]
mod tests;
