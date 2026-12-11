//! Native key/value storage. The source slot keys are preserved logically while
//! filenames contain only hex, avoiding Windows colons and directory traversal.
use super::Storage;
use std::{
    fs::{self, File, OpenOptions},
    io::{self, Read, Write},
    path::{Path, PathBuf},
    sync::atomic::{AtomicU64, Ordering},
};
pub const MAX_STORED_BYTES: usize = 16 * 1024 * 1024;
static NEXT_TEMP: AtomicU64 = AtomicU64::new(0);

pub struct FileStorage {
    root: PathBuf,
    max_bytes: usize,
}
impl FileStorage {
    pub fn open(root: impl AsRef<Path>) -> io::Result<Self> {
        Self::open_with_limit(root, MAX_STORED_BYTES)
    }
    pub fn open_with_limit(root: impl AsRef<Path>, max_bytes: usize) -> io::Result<Self> {
        if max_bytes == 0 || max_bytes == usize::MAX {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "invalid save byte limit",
            ));
        }
        fs::create_dir_all(root.as_ref())?;
        let root = fs::canonicalize(root.as_ref())?;
        if !root.is_dir() {
            return Err(io::Error::new(
                io::ErrorKind::NotADirectory,
                "save location is not a directory",
            ));
        }
        Ok(Self { root, max_bytes })
    }
    pub fn root(&self) -> &Path {
        &self.root
    }
    /// Keep the original file before a game write or New Game would retire an
    /// unsupported slot. The worker serializes mutations for this profile.
    /// Linking preserves even non-UTF8 and oversize records without reading
    /// past the storage budget. Recovery files are outside the kv namespace.
    fn preserve_unreadable_save(&self, key: &str) -> io::Result<Option<Staged>> {
        match self.get_item(key) {
            Ok(None) => return Ok(None),
            Ok(Some(raw)) if super::decode(&raw).is_ok() => return Ok(None),
            Ok(Some(_)) => {}
            Err(e)
                if matches!(
                    e.kind(),
                    io::ErrorKind::InvalidData | io::ErrorKind::FileTooLarge
                ) => {}
            Err(e) => return Err(e),
        }
        let source = self.path(key);
        for _ in 0..16 {
            let id = NEXT_TEMP.fetch_add(1, Ordering::Relaxed);
            let recovery = self
                .root
                .join(format!("recovered-save-{}-{id}.json", std::process::id()));
            match fs::hard_link(&source, &recovery) {
                Err(e) if e.kind() == io::ErrorKind::AlreadyExists => continue,
                Err(e) => return Err(e),
                Ok(()) => {
                    return Ok(Some(Staged {
                        path: recovery,
                        file: None,
                        committed: false,
                    }));
                }
            }
        }
        Err(io::Error::new(
            io::ErrorKind::AlreadyExists,
            "cannot preserve unreadable save",
        ))
    }
    /// Explicit slot deletion remains separate from starting a new game.
    pub fn clear_auto_for_new_game(&mut self) -> io::Result<()> {
        let key = super::key("auto");
        let recovery = self.preserve_unreadable_save(&key)?;
        self.remove_item(&key)?;
        if let Some(mut link) = recovery {
            link.committed = true;
        }
        Ok(())
    }
    /// Publish a complete new value without replacing any existing key. This
    /// intentionally refuses filesystems without hard-link support; a racy
    /// read-then-set or partially visible create-new write is not a fallback.
    pub fn insert_item(&mut self, key: &str, value: &str) -> io::Result<()> {
        if value.len() > self.max_bytes {
            return Err(io::Error::new(
                io::ErrorKind::FileTooLarge,
                "save exceeds configured storage byte limit",
            ));
        }
        let target = self.path(key);
        let mut staged = Staged::new(&self.root)?;
        let file = staged.file.as_mut().unwrap();
        file.write_all(value.as_bytes())?;
        file.sync_all()?;
        drop(staged.file.take());
        fs::hard_link(&staged.path, target)?;
        // The target is now committed. Staged::drop removes only our temporary
        // link, never the canonical value. Cleanup failure cannot undo success.
        Ok(())
    }
    fn path(&self, key: &str) -> PathBuf {
        let mut name = String::with_capacity(8 + key.len() * 2);
        name.push_str("kv-");
        const HEX: &[u8; 16] = b"0123456789abcdef";
        for b in key.bytes() {
            name.push(HEX[(b >> 4) as usize] as char);
            name.push(HEX[(b & 15) as usize] as char);
        }
        name.push_str(".json");
        self.root.join(name)
    }
    fn keys(&self) -> io::Result<Vec<String>> {
        self.key_snapshot(usize::MAX, usize::MAX, usize::MAX)
    }
    /// Worker-side stable enumeration. Limits include ignored directory entries;
    /// refusal never presents a truncated key set as a complete profile.
    pub fn key_snapshot(
        &self,
        max_entries: usize,
        max_keys: usize,
        max_key_bytes: usize,
    ) -> io::Result<Vec<String>> {
        let mut keys = Vec::new();
        let mut key_bytes = 0usize;
        for (scanned, entry) in fs::read_dir(&self.root)?.enumerate() {
            if scanned >= max_entries {
                return Err(io::Error::new(
                    io::ErrorKind::FileTooLarge,
                    "profile directory entry limit",
                ));
            }
            let entry = entry?;
            if !entry.file_type()?.is_file() {
                continue;
            }
            let name = entry.file_name();
            let Some(name) = name.to_str() else {
                continue;
            };
            let Some(hex) = name
                .strip_prefix("kv-")
                .and_then(|s| s.strip_suffix(".json"))
            else {
                continue;
            };
            if !hex.len().is_multiple_of(2)
                || !hex
                    .bytes()
                    .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
            {
                continue;
            }
            if keys.len() >= max_keys || hex.len() / 2 > max_key_bytes.saturating_sub(key_bytes) {
                return Err(io::Error::new(
                    io::ErrorKind::FileTooLarge,
                    "profile key limit",
                ));
            }
            let bytes = hex
                .as_bytes()
                .as_chunks::<2>()
                .0
                .iter()
                .map(|&[a, b]| (digit(a) << 4) | digit(b))
                .collect::<Vec<_>>();
            if let Ok(key) = String::from_utf8(bytes) {
                keys.try_reserve(1)
                    .map_err(|e| io::Error::new(io::ErrorKind::OutOfMemory, e))?;
                key_bytes += key.len();
                keys.push(key);
            }
        }
        // The browser does not promise portable key ordering. Stable lexical
        // enumeration makes tied native menu timestamps reproducible.
        keys.sort();
        Ok(keys)
    }
    fn regular(path: &Path) -> io::Result<bool> {
        match fs::symlink_metadata(path) {
            Ok(m) if m.file_type().is_file() => Ok(true),
            Ok(_) => Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "save entry is not a regular file",
            )),
            Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(false),
            Err(e) => Err(e),
        }
    }
}
fn digit(b: u8) -> u8 {
    if b.is_ascii_digit() {
        b - b'0'
    } else {
        b - b'a' + 10
    }
}
struct Staged {
    path: PathBuf,
    file: Option<File>,
    committed: bool,
}
impl Staged {
    fn new(root: &Path) -> io::Result<Self> {
        for _ in 0..16 {
            let number = NEXT_TEMP.fetch_add(1, Ordering::Relaxed);
            let path = root.join(format!(".save-{}-{number}.tmp", std::process::id()));
            match OpenOptions::new().write(true).create_new(true).open(&path) {
                Ok(file) => {
                    return Ok(Self {
                        path,
                        file: Some(file),
                        committed: false,
                    });
                }
                Err(e) if e.kind() == io::ErrorKind::AlreadyExists => continue,
                Err(e) => return Err(e),
            }
        }
        Err(io::Error::new(
            io::ErrorKind::AlreadyExists,
            "cannot reserve a unique save staging file",
        ))
    }
}
impl Drop for Staged {
    fn drop(&mut self) {
        drop(self.file.take());
        if !self.committed {
            let _ = fs::remove_file(&self.path);
        }
    }
}
impl Storage for FileStorage {
    type Error = io::Error;
    fn length(&self) -> io::Result<usize> {
        Ok(self.keys()?.len())
    }
    fn key(&self, index: usize) -> io::Result<Option<String>> {
        Ok(self.keys()?.get(index).cloned())
    }
    fn get_item(&self, key: &str) -> io::Result<Option<String>> {
        let path = self.path(key);
        if !Self::regular(&path)? {
            return Ok(None);
        }
        let file = File::open(path)?;
        if file.metadata()?.len() > self.max_bytes as u64 {
            return Err(io::Error::new(
                io::ErrorKind::FileTooLarge,
                "save exceeds configured storage byte limit",
            ));
        }
        let mut text = String::new();
        file.take(self.max_bytes as u64 + 1)
            .read_to_string(&mut text)?;
        if text.len() > self.max_bytes {
            return Err(io::Error::new(
                io::ErrorKind::FileTooLarge,
                "save exceeds configured storage byte limit",
            ));
        }
        Ok(Some(text))
    }
    fn set_item(&mut self, key: &str, value: &str) -> io::Result<()> {
        if value.len() > self.max_bytes {
            return Err(io::Error::new(
                io::ErrorKind::FileTooLarge,
                "save exceeds configured storage byte limit",
            ));
        }
        let target = self.path(key);
        Self::regular(&target)?;
        let mut staged = Staged::new(&self.root)?;
        let file = staged.file.as_mut().unwrap();
        file.write_all(value.as_bytes())?;
        file.sync_all()?;
        // Close before rename on Windows. Never remove the destination first:
        // rename either replaces it, or reports failure and leaves it intact.
        drop(staged.file.take());
        let recovery = if key.starts_with("save:") {
            self.preserve_unreadable_save(key)?
        } else {
            None
        };
        fs::rename(&staged.path, &target)?;
        staged.committed = true;
        if let Some(mut link) = recovery {
            link.committed = true;
        }
        Ok(())
    }
    fn remove_item(&mut self, key: &str) -> io::Result<()> {
        let target = self.path(key);
        if !Self::regular(&target)? {
            return Ok(());
        }
        fs::remove_file(target)
    }
}
