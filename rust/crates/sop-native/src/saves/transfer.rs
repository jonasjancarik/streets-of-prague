//! Explicit worker-only Source JSON transfer. Import adds one manual slot; it
//! never loads a scene, changes auto, captures Game or writes preferences.
use super::{
    catalog::summary::{Formatting, Summary},
    restore::Resume,
};
use sop_app::persistence::{self, FileStorage, SaveData, Storage, preferences::Lang};
use sop_world::{MapIndex, streaming::Coverage};
use std::{
    fs::{self, File, OpenOptions},
    io::{self, Read, Write},
    path::Path,
    sync::Arc,
};

pub const MAX_BYTES: usize = persistence::MAX_STORED_BYTES;
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize)]
pub enum Error {
    Read,
    Limit,
    Invalid,
    OtherArea,
    Unsupported,
    NoSave,
    BadSlot,
    Write,
    AlreadyExists,
    ProfileDestination,
}
fn read_error(error: io::Error) -> Error {
    if matches!(
        error.kind(),
        io::ErrorKind::FileTooLarge | io::ErrorKind::OutOfMemory
    ) {
        Error::Limit
    } else {
        Error::Read
    }
}
fn write_error(error: io::Error) -> Error {
    match error.kind() {
        io::ErrorKind::AlreadyExists => Error::AlreadyExists,
        io::ErrorKind::FileTooLarge | io::ErrorKind::OutOfMemory => Error::Limit,
        _ => Error::Write,
    }
}
fn decode(raw: &str) -> Result<Arc<SaveData>, Error> {
    persistence::decode(raw).map(Arc::new).map_err(|e| {
        if e == persistence::DecodeError::ResourceLimit {
            Error::Limit
        } else {
            Error::Invalid
        }
    })
}
fn read_file(path: &Path) -> Result<String, Error> {
    let metadata = fs::symlink_metadata(path).map_err(read_error)?;
    if !metadata.file_type().is_file() {
        return Err(Error::Read);
    }
    if metadata.len() > MAX_BYTES as u64 {
        return Err(Error::Limit);
    }
    let file = File::open(path).map_err(read_error)?;
    if !file.metadata().map_err(read_error)?.is_file() {
        return Err(Error::Read);
    }
    let mut bytes = Vec::new();
    file.take(MAX_BYTES as u64 + 1)
        .read_to_end(&mut bytes)
        .map_err(read_error)?;
    if bytes.len() > MAX_BYTES {
        return Err(Error::Limit);
    }
    String::from_utf8(bytes).map_err(|_| Error::Invalid)
}
/// Constructed only after source migration/validation and native static model,
/// weather, heat and map-coverage checks. Draw/collision readiness is still the
/// ordinary Load transaction's responsibility; import does not claim to load.
pub struct Import {
    data: Arc<SaveData>,
    pub summary: Summary,
}
impl Import {
    pub fn read(path: &Path, index: &MapIndex, paint: &str, lang: Lang) -> Result<Self, Error> {
        let raw = read_file(path)?;
        let data = decode(&raw)?;
        drop(raw);
        if !data.matches_area(&index.area) {
            return Err(Error::OtherArea);
        }
        let resume = Resume::from_data_for_paint(data.clone(), index,Some(paint)).map_err(|_| Error::Unsupported)?;
        // Do not silently relocate an explicitly imported file to a fallback.
        if Coverage::new(index).at(resume.plan.target).is_none() {
            return Err(Error::Unsupported);
        }
        resume.qualify(paint).map_err(|_| Error::Unsupported)?;
        let summary = Formatting::with_language(lang).describe(&data);
        Ok(Self { data, summary })
    }
    /// Host supplies Date.now-style milliseconds once, after explicit Enter.
    /// Collision refuses: neither overwrite nor an automatic alternate slot.
    pub fn commit(self, root: &Path, at_millis: u64) -> Result<String, Error> {
        let mut store = FileStorage::open(root).map_err(write_error)?;
        self.insert(&mut store, at_millis)
    }
    fn insert(self, store: &mut FileStorage, at_millis: u64) -> Result<String, Error> {
        let slot = persistence::new_slot(at_millis);
        let encoded = persistence::encode(&self.data).map_err(|_| Error::Write)?;
        store
            .insert_item(&persistence::key(&slot), &encoded)
            .map_err(write_error)?;
        Ok(slot)
    }
}
/// Worker-prepared encoded snapshot of an existing source-readable manual slot.
/// Native-unsupported content may be exported without attempting restoration.
pub struct Export {
    encoded: String,
}
impl Export {
    pub fn read(root: &Path, slot: &str) -> Result<Self, Error> {
        if slot.len() > 128 {
            return Err(Error::Limit);
        }
        if !slot.strip_prefix("hand:").is_some_and(|s| !s.is_empty()) {
            return Err(Error::BadSlot);
        }
        let store = FileStorage::open(root).map_err(read_error)?;
        let raw = store
            .get_item(&persistence::key(slot))
            .map_err(read_error)?
            .ok_or(Error::NoSave)?;
        let data = decode(&raw)?;
        let encoded = persistence::encode(&data).map_err(|_| Error::Write)?;
        Ok(Self { encoded })
    }
    /// Only call with the explicit OS-selected destination. No default folder,
    /// overwrite, staging sibling or directory creation. Existing profile files
    /// and aliases into the profile subtree are refused even for a new filename.
    pub fn write_to(self, selected: &Path, profile: &Path) -> Result<(), Error> {
        if !selected.is_absolute() {
            return Err(Error::Write);
        }
        let parent = selected.parent().ok_or(Error::Write)?;
        let parent = fs::canonicalize(parent).map_err(write_error)?;
        let profile = fs::canonicalize(profile).map_err(write_error)?;
        if parent.starts_with(profile) {
            return Err(Error::ProfileDestination);
        }
        let mut file = OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(selected)
            .map_err(write_error)?;
        let result = file
            .write_all(self.encoded.as_bytes())
            .and_then(|()| file.sync_all());
        drop(file);
        if let Err(error) = result {
            // Only the file just created by this request, never preexisting data.
            let _ = fs::remove_file(selected);
            return Err(write_error(error));
        }
        Ok(())
    }
}

#[cfg(test)]
#[path = "transfer_tests.rs"]
mod tests;
