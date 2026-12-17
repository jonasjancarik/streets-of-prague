//! Worker-only source manual-save listing. The event thread receives summaries,
//! never opaque save payloads. Partial source enumeration is visibly incomplete.
use sop_app::persistence::{self, FileStorage, Storage};
use std::{io, path::Path};
#[path = "../native_ui_language.rs"]
pub mod language;
#[path = "catalog_summary.rs"]
pub mod summary;

pub const MAX_KEYS: usize = 4096;
pub const MAX_KEY_BYTES: usize = 1024 * 1024;
pub const MAX_DIRECTORY_ENTRIES: usize = 16384;
pub const MAX_MANUAL: usize = MAX_KEYS;
pub const MAX_RAW_BYTES: usize = 32 * 1024 * 1024;

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize)]
pub enum Issue {
    Read,
    Resource,
}
#[derive(Clone, Debug, PartialEq, serde::Serialize)]
pub struct Entry {
    pub slot: String,
    #[serde(skip)]
    pub revision: [u8; 32],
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
fn summarize(
    store: &FileStorage,
    keys: Vec<String>,
    area: &str,
    max_manual: usize,
    max_raw: usize,
) -> Catalog {
    let formatting = summary::Formatting::read(store);
    summarize_formatted(store, keys, area, max_manual, max_raw, formatting)
}
fn summarize_formatted(
    store: &FileStorage,
    keys: Vec<String>,
    area: &str,
    max_manual: usize,
    max_raw: usize,
    formatting: summary::Formatting,
) -> Catalog {
    // Source listSaves filters by area and performs a stable descending
    // sort by the *payload* timestamp. Keep only the display fields across
    // iterations. Never retain one decoded SaveData per manual slot.
    let mut entries = Vec::new();
    let mut remaining = max_raw;
    let mut incomplete = None;
    for (index, key) in keys
        .into_iter()
        .filter(|k| k.starts_with("save:hand:"))
        .enumerate()
    {
        if index >= max_manual {
            incomplete.get_or_insert(Issue::Resource);
            break;
        }
        let bytes = match store.read_slot_bytes(&key, &mut remaining) {
            Ok(Some(bytes)) => bytes,
            Ok(None) => continue, // removed since the directory snapshot
            Err(e) => {
                incomplete.get_or_insert_with(|| issue(&e));
                if e.kind() == io::ErrorKind::OutOfMemory {
                    break;
                }
                continue;
            }
        };
        let checked = std::str::from_utf8(&bytes).map_or(persistence::Check::Unreadable, |s| {
            persistence::check(s, area)
        });
        let revision = sop_world::asset_hash::sha256(&bytes);
        drop(bytes);
        let mut entry = Entry {
            revision,
            slot: key["save:".len()..].to_owned(),
            readable: false,
            at: 0.,
            clock: 0.,
            money: 0.,
            in_car: false,
            summary: None,
        };
        match checked {
            persistence::Check::OtherArea => continue,
            persistence::Check::Unreadable => {}
            persistence::Check::Ok(data) => {
                entry.readable = true;
                entry.at = data.at();
                entry.clock = data.clock();
                entry.money = data
                    .field_value(&["money"])
                    .unwrap()
                    .unwrap()
                    .as_f64()
                    .unwrap();
                entry.in_car = data
                    .field_raw(&["car"])
                    .unwrap()
                    .is_some_and(|v| v.get().trim() != "null");
                entry.summary = Some(formatting.describe(&data));
            }
        }
        entries.push(entry);
    }
    entries.sort_by(|a, b| b.at.partial_cmp(&a.at).expect("validated finite save time"));
    Catalog {
        entries,
        language: Some(formatting.language()),
        issue: incomplete,
    }
}
/// Worker-only deletion of an exact listed manual slot. No auto/preference key
/// can be selected through this interface. No game or baseline changes.
pub fn remove(root: &Path, slot: &str, revision: [u8; 32]) -> io::Result<()> {
    if !slot.starts_with("hand:") || slot.len() > MAX_KEY_BYTES {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "not a listed manual slot",
        ));
    }
    let mut store = FileStorage::open(root)?;
    let key = persistence::key(slot);
    let mut remaining = MAX_RAW_BYTES;
    let Some(bytes) = store.read_slot_bytes(&key, &mut remaining)? else {
        return Ok(());
    };
    // The host serializes profile writes. Detect replacement since listing,
    // including corrupt slots whose display fields are all identical.
    verify(&bytes, revision)?;
    store.remove_item(&key)
}

pub(super) fn verify(bytes: &[u8], revision: [u8; 32]) -> io::Result<()> {
    if sop_world::asset_hash::sha256(bytes) != revision {
        return Err(io::Error::other("manual save changed since listing, refresh the list"));
    }
    Ok(())
}

#[cfg(test)]
#[path = "catalog_tests.rs"]
mod tests;
