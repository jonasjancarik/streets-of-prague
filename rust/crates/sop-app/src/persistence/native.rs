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
// An unsupported slot may be larger than any valid decoded game. Limit
// synchronous recovery I/O independently from the decoder and JSON buffers.
// Oversized sparse or runaway files must still fail before copying.
#[cfg(any(windows, target_os = "linux", target_os = "macos"))]
const MAX_OPAQUE_COPY: u64 = 64 * 1024 * 1024;
static NEXT_TEMP: AtomicU64 = AtomicU64::new(0);

enum Publication {
    Insert,
    Replace,
}

fn write_and_sync(file: &mut File, bytes: &[u8]) -> io::Result<()> {
    file.write_all(bytes)?;
    file.sync_all()
}

// File data is already synced. On Unix the directory owns the names.
// Windows publishes with MOVEFILE_WRITE_THROUGH instead.
fn sync_parent(target: &Path) -> io::Result<()> {
    #[cfg(unix)]
    File::open(target.parent().ok_or(io::ErrorKind::InvalidInput)?)?.sync_all()?;
    #[cfg(not(unix))]
    let _ = target;
    Ok(())
}

/// Never let cleanup remove a recovery name after its original has
/// disappeared, even if the final durability barrier reports an error.
fn retire_slot(
    target: &Path,
    mut recovery: Option<Staged>,
    change: impl FnOnce() -> io::Result<()>,
    sync: impl Fn(&Path) -> io::Result<()>,
) -> io::Result<()> {
    if let Some(link) = &recovery {
        sync(&link.path)?;
    }
    change()?;
    if let Some(link) = &mut recovery {
        link.committed = true;
    }
    sync(target)
}

/// Publish a synced export beside the requested destination. A name collision
/// is decided by the filesystem at publication, even after a successful write.
pub fn export_new_file(target: &Path, bytes: &[u8]) -> io::Result<()> {
    if !target.is_absolute() || target.file_name().is_none() {
        return Err(io::ErrorKind::InvalidInput.into());
    }
    if bytes.len() > MAX_STORED_BYTES {
        return Err(io::ErrorKind::FileTooLarge.into());
    }
    Staged::write(target, |file| write_and_sync(file, bytes))?.insert(target)
}

#[cfg(windows)]
fn move_new(source: &Path, destination: &Path) -> io::Result<()> {
    publish_move(source, destination, Publication::Insert)
}

// Only an unavailable primitive permits fallback. A competing name, denied
// access, quota failure or media error must reach the original caller.
#[cfg(any(target_os = "linux", target_os = "macos"))]
fn move_new(source: &Path, destination: &Path) -> io::Result<()> {
    use rustix::{fs::{CWD, RenameFlags, renameat_with}, io::Errno};
    match renameat_with(CWD, source, CWD, destination, RenameFlags::NOREPLACE) {
        Ok(()) => Ok(()),
        Err(Errno::NOSYS | Errno::INVAL | Errno::OPNOTSUPP) => {
            Err(io::ErrorKind::Unsupported.into())
        }
        Err(e) => Err(e.into()),
    }
}

#[cfg(windows)]
fn publish_move(source: &Path, destination: &Path, mode: Publication) -> io::Result<()> {
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::Win32::Storage::FileSystem::{MOVEFILE_REPLACE_EXISTING, MOVEFILE_WRITE_THROUGH, MoveFileExW};
    fn wide(path: &Path) -> io::Result<Vec<u16>> {
        let mut units: Vec<_> = path.as_os_str().encode_wide().collect();
        if units.contains(&0) {
            return Err(io::ErrorKind::InvalidInput.into());
        }
        units.push(0);
        Ok(units)
    }
    let from = wide(source)?;
    let to = wide(destination)?;
    // Flush the publication as well as the staged file. Same directory, never
    // COPY_ALLOWED. Imports, recoveries and exports always use Insert.
    let flags = MOVEFILE_WRITE_THROUGH | match mode {
        Publication::Insert => 0,
        Publication::Replace => MOVEFILE_REPLACE_EXISTING,
    };
    // SAFETY: both UTF-16 buffers are terminated and live through this call.
    if unsafe { MoveFileExW(from.as_ptr(), to.as_ptr(), flags) } == 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(())
}

pub struct FileStorage {
    root: PathBuf,
    max_bytes: usize,
    #[cfg(any(windows, target_os = "linux", target_os = "macos"))]
    recovery_limit: u64,
}
impl FileStorage {
    pub fn open(root: impl AsRef<Path>) -> io::Result<Self> {
        let store = Self::open_with_limit(root, MAX_STORED_BYTES)?;
        #[cfg(any(windows, target_os = "linux", target_os = "macos"))]
        let store = Self { recovery_limit: MAX_OPAQUE_COPY, ..store };
        Ok(store)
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
        Ok(Self {
            root, max_bytes,
            // Explicit limits also constrain recovery for small stores.
            #[cfg(any(windows, target_os = "linux", target_os = "macos"))]
            recovery_limit: max_bytes.min(MAX_STORED_BYTES) as u64,
        })
    }
    pub fn root(&self) -> &Path {
        &self.root
    }
    // Check the opened handle as well as the directory entry. Never
    // follow a replacement symlink or block the storage worker on a FIFO.
    fn open_regular(source: &Path, _copying: bool) -> io::Result<File> {
        #[cfg(windows)]
        let file = {
            use std::os::windows::fs::{MetadataExt, OpenOptionsExt};
            use windows_sys::Win32::Storage::FileSystem::{
                FILE_ATTRIBUTE_REPARSE_POINT, FILE_FLAG_OPEN_REPARSE_POINT, FILE_SHARE_READ,
            };
            let mut options = OpenOptions::new();
            options.read(true).custom_flags(FILE_FLAG_OPEN_REPARSE_POINT);
            if _copying {
                options.share_mode(FILE_SHARE_READ);
            }
            let file = options.open(source)?;
            if file.metadata()?.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT != 0 {
                return Err(io::ErrorKind::InvalidInput.into());
            }
            file
        };
        #[cfg(any(target_os = "linux", target_os = "macos"))]
        let file = {
            use rustix::fs::{Mode, OFlags, open};
            let flags = OFlags::RDONLY | OFlags::CLOEXEC | OFlags::NOFOLLOW | OFlags::NONBLOCK;
            File::from(open(source, flags, Mode::empty())?)
        };
        #[cfg(not(any(windows, target_os = "linux", target_os = "macos")))]
        let file = File::open(source)?;
        if !file.metadata()?.is_file() {
            return Err(io::ErrorKind::InvalidInput.into());
        }
        Ok(file)
    }

    #[cfg(any(windows, target_os = "linux", target_os = "macos"))]
    fn recover_without_links(&self, source: &Path, recovery: &Path) -> io::Result<()> {
        let mut original = Self::open_regular(source, true)?;
        let metadata = original.metadata()?;
        let len = metadata.len();
        if len > self.recovery_limit {
            return Err(io::ErrorKind::FileTooLarge.into());
        }
        let staged = Staged::write(recovery, |file| {
            let copied = io::copy(&mut Read::by_ref(&mut original).take(len), file)?;
            if copied != len || original.metadata()?.len() != len {
                return Err(io::ErrorKind::InvalidData.into());
            }
            file.sync_all()
        })?;
        #[cfg(any(target_os = "linux", target_os = "macos"))]
        {
            // Unix open handles do not deny replacement. Reject a changed
            // source or name before committing the opaque backup.
            use std::os::unix::fs::MetadataExt;
            let stamp = |m: &fs::Metadata| {
                (m.dev(), m.ino(), m.len(), m.mtime(), m.mtime_nsec(), m.ctime(), m.ctime_nsec())
            };
            if stamp(&metadata) != stamp(&original.metadata()?)
                || stamp(&metadata) != stamp(&fs::symlink_metadata(source)?)
            {
                return Err(io::ErrorKind::InvalidData.into());
            }
        }
        staged.insert(recovery)
    }

    fn recover(&self, source: &Path, recovery: &Path) -> io::Result<()> {
        let result = fs::hard_link(source, recovery);
        #[cfg(windows)]
        if let Err(e) = &result {
            use windows_sys::Win32::Foundation::{ERROR_INVALID_FUNCTION, ERROR_NOT_SUPPORTED};
            // Never reinterpret permissions, quota, collisions or other I/O failures.
            if matches!(
                e.raw_os_error().map(|n| n as u32),
                Some(ERROR_INVALID_FUNCTION | ERROR_NOT_SUPPORTED)
            ) {
                return self.recover_without_links(source, recovery);
            }
        }
        #[cfg(any(target_os = "linux", target_os = "macos"))]
        if let Err(e) = &result {
            use rustix::io::Errno;
            if matches!(Errno::from_io_error(e), Some(Errno::OPNOTSUPP | Errno::NOSYS)) {
                return self.recover_without_links(source, recovery);
            }
        }
        result
    }

    /// Keep the original file before a game write or New Game would retire an
    /// unsupported slot. The worker serializes mutations for this profile.
    /// Recovery names are outside the kv namespace. The filesystem arbitrates
    /// collisions at publication even when another process wins the name.
    fn recover_unreadable(
        &self,
        key: &str,
        preserve: impl Fn(&Path, &Path) -> io::Result<()>,
    ) -> io::Result<Option<PathBuf>> {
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
            match preserve(&source, &recovery) {
                Err(e) if e.kind() == io::ErrorKind::AlreadyExists => continue,
                Err(e) => return Err(e),
                Ok(()) => return Ok(Some(recovery)),
            }
        }
        Err(io::Error::new(
            io::ErrorKind::AlreadyExists,
            "cannot preserve unreadable save",
        ))
    }
    fn preserve_unreadable_save(&self, key: &str) -> io::Result<Option<Staged>> {
        let saved = self.recover_unreadable(key, |source, backup| self.recover(source, backup))?;
        Ok(saved.map(|path| Staged { path, file: None, committed: false }))
    }
    /// Explicit slot deletion remains separate from starting a new game.
    pub fn clear_auto_for_new_game(&mut self) -> io::Result<()> {
        let key = super::key("auto");
        #[cfg(windows)]
        {
            // New Game has no replacement payload. A single same-directory
            // rename can preserve an arbitrarily large opaque auto file even
            // on volumes without links. Never unlink the path after moving it.
            if self.recover_unreadable(&key, move_new)?.is_some() {
                return Ok(());
            }
            self.remove_item(&key)
        }
        #[cfg(not(windows))]
        {
            #[cfg(any(target_os = "linux", target_os = "macos"))]
            match self.recover_unreadable(&key, move_new) {
                Ok(Some(saved)) => return sync_parent(&saved),
                Ok(None) => return self.remove_item(&key),
                Err(e) if e.kind() == io::ErrorKind::Unsupported => {}
                Err(e) => return Err(e),
            }
            let recovery = self.preserve_unreadable_save(&key)?;
            let target = self.path(&key);
            if recovery.is_none() {
                return self.remove_item(&key);
            }
            retire_slot(&target, recovery, || {
                if Self::regular(&target)? { fs::remove_file(&target)?; }
                Ok(())
            }, sync_parent)
        }
    }
    /// Publish a complete new value without replacing any existing key. This
    /// uses same-directory exclusive rename or a new hard link. Never expose
    /// a partial file or race a read against a write.
    pub fn insert_item(&mut self, key: &str, value: &str) -> io::Result<()> {
        self.publish(key, value, Publication::Insert, write_and_sync)
    }

    // Both import and replacement must finish the same durable staging step
    // before creating any visible name or preserving a previous record.
    fn publish(
        &mut self,
        key: &str,
        value: &str,
        mode: Publication,
        write: impl FnOnce(&mut File, &[u8]) -> io::Result<()>,
    ) -> io::Result<()> {
        if value.len() > self.max_bytes {
            return Err(io::Error::new(
                io::ErrorKind::FileTooLarge,
                "save exceeds configured storage byte limit",
            ));
        }
        let target = self.path(key);
        if matches!(mode, Publication::Replace) {
            Self::regular(&target)?;
        }
        let mut staged = Staged::write(&target, |file| write(file, value.as_bytes()))?;
        if matches!(mode, Publication::Insert) {
            return staged.insert(&target);
        }
        let recovery = if key.starts_with("save:") {
            self.preserve_unreadable_save(key)?
        } else {
            None
        };
        // Never unlink the destination before atomic replacement.
        retire_slot(&target, recovery, || {
            #[cfg(windows)]
            publish_move(&staged.path, &target, Publication::Replace)?;
            #[cfg(not(windows))]
            fs::rename(&staged.path, &target)?;
            staged.committed = true;
            Ok(())
        }, sync_parent)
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
    /// Read one slot within a worker's aggregate input allowance. Reject a
    /// size overrun before allocating, charge even failed reads, and keep
    /// invalid UTF-8 distinct from a device error for catalogue purposes.
    pub fn read_slot_bytes(&self, key: &str, remaining: &mut usize) -> io::Result<Option<Vec<u8>>> {
        let path = self.path(key);
        if !Self::regular(&path)? {
            return Ok(None);
        }
        let mut file = Self::open_regular(&path, false)?;
        let len = file.metadata()?.len();
        if len > self.max_bytes.min(*remaining) as u64 {
            return Err(io::ErrorKind::FileTooLarge.into());
        }
        let len = len as usize;
        *remaining -= len;
        let mut raw = Vec::new();
        raw.try_reserve_exact(len).map_err(|_| io::ErrorKind::OutOfMemory)?;
        raw.resize(len, 0);
        file.read_exact(&mut raw)?;
        if file.metadata()?.len() != len as u64 {
            return Err(io::ErrorKind::InvalidData.into());
        }
        Ok(Some(raw))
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
    fn write(target: &Path, write: impl FnOnce(&mut File) -> io::Result<()>) -> io::Result<Self> {
        let root = target.parent().ok_or(io::ErrorKind::InvalidInput)?;
        // A selected export can itself look like a staging name.
        let prefix = if target
            .file_name()
            .is_some_and(|s| s.as_encoded_bytes().starts_with(b"."))
        {
            "save"
        } else {
            ".save"
        };
        let mut staged = Self::new(root, prefix)?;
        write(staged.file.as_mut().unwrap())?;
        drop(staged.file.take());
        Ok(staged)
    }

    fn insert(self, target: &Path) -> io::Result<()> {
        #[cfg(any(windows, target_os = "linux", target_os = "macos"))]
        let exclusive = move_new;
        #[cfg(not(any(windows, target_os = "linux", target_os = "macos")))]
        let exclusive = |_: &Path, _: &Path| Err(io::ErrorKind::Unsupported.into());
        self.insert_with(target, exclusive, !cfg!(windows), sync_parent)
    }

    fn insert_with(
        mut self, target: &Path,
        exclusive: impl FnOnce(&Path, &Path) -> io::Result<()>,
        allow_link: bool,
        sync: impl FnOnce(&Path) -> io::Result<()>,
    ) -> io::Result<()> {
        match exclusive(&self.path, target) {
            Ok(()) => self.committed = true,
            Err(e) if allow_link && e.kind() == io::ErrorKind::Unsupported => {
                // Drop only the temporary link before flushing the directory.
                fs::hard_link(&self.path, target)?;
            }
            Err(e) => return Err(e),
        }
        drop(self);
        sync(target)
    }

    fn new(root: &Path, prefix: &str) -> io::Result<Self> {
        for _ in 0..16 {
            let number = NEXT_TEMP.fetch_add(1, Ordering::Relaxed);
            let path = root.join(format!("{prefix}-{}-{number}.tmp", std::process::id()));
            let mut options = OpenOptions::new();
            options.write(true).create_new(true);
            #[cfg(unix)]
            {
                use std::os::unix::fs::OpenOptionsExt;
                // Copies, profile data and diagnostic exports can contain
                // private player state. Publication keeps the staged mode.
                options.mode(0o600);
            }
            match options.open(&path) {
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
        let mut remaining = self.max_bytes;
        self.read_slot_bytes(key, &mut remaining)?
            .map(|raw| String::from_utf8(raw).map_err(|_| io::ErrorKind::InvalidData.into()))
            .transpose()
    }
    fn set_item(&mut self, key: &str, value: &str) -> io::Result<()> {
        self.publish(key, value, Publication::Replace, write_and_sync)
    }
    fn remove_item(&mut self, key: &str) -> io::Result<()> {
        let target = self.path(key);
        if !Self::regular(&target)? {
            return Ok(());
        }
        fs::remove_file(&target)?;
        sync_parent(&target)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn recovery_survives_directory_sync_failure_after_slot_retirement() -> io::Result<()> {
        use std::cell::Cell;
        let root = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../../.codex-attachments/save-storage-tests");
        fs::create_dir_all(&root)?;
        let dir = root.join(format!("sync-{}-{}", std::process::id(),
            NEXT_TEMP.fetch_add(1, Ordering::Relaxed)));
        fs::create_dir(&dir)?;
        let store = FileStorage::open(&dir)?;
        let key = "save:auto";
        let target = store.path(key);
        for replace in [false, true] {
            for fail in [1, 2] {
                fs::write(&target, b"\xffold")?;
                let recovery = store.preserve_unreadable_save(key)?.unwrap();
                let saved = recovery.path.clone();
                let calls = Cell::new(0);
                let mut next = Staged::write(&target, |f| write_and_sync(f, b"new"))?;
                let result = retire_slot(&target, Some(recovery), || {
                    if replace {
                        fs::rename(&next.path, &target)?;
                        next.committed = true;
                    } else {
                        fs::remove_file(&target)?;
                    }
                    Ok(())
                }, |path| {
                    calls.set(calls.get() + 1);
                    assert_eq!(path, if calls.get() == 1 { &saved } else { &target });
                    assert_eq!(fs::read(&saved)?, b"\xffold");
                    if calls.get() == fail { return Err(io::ErrorKind::StorageFull.into()); }
                    sync_parent(path)
                });
                assert_eq!(result.unwrap_err().kind(), io::ErrorKind::StorageFull);
                drop(next);
                assert_eq!(calls.get(), fail);
                if fail == 1 {
                    assert!(!saved.try_exists()?);
                    assert_eq!(fs::read(&target)?, b"\xffold");
                } else {
                    assert_eq!(fs::read(&saved)?, b"\xffold");
                    fs::remove_file(&saved)?;
                    assert_eq!(target.try_exists()?, replace);
                    if replace { assert_eq!(fs::read(&target)?, b"new"); }
                }
                if target.try_exists()? { fs::remove_file(&target)?; }
                assert_eq!(fs::read_dir(&dir)?.count(), 0);
            }
        }
        fs::remove_dir(dir)
    }

    #[cfg(windows)]
    #[test]
    fn replacement_survives_sharing_denial_and_insert_cannot_replace_it() -> io::Result<()> {
        use std::os::windows::fs::OpenOptionsExt;
        use windows_sys::Win32::Storage::FileSystem::FILE_SHARE_READ;
        let root = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../../.codex-attachments/save-storage-tests");
        fs::create_dir_all(&root)?;
        let dir = root.join(format!("replace-{}-{}", std::process::id(),
            NEXT_TEMP.fetch_add(1, Ordering::Relaxed)));
        fs::create_dir(&dir)?;
        let mut profile = FileStorage::open(&dir)?;
        let key = "radio-preferences";
        profile.set_item(key, "old")?;
        let path = profile.path(key);
        let lock = OpenOptions::new().read(true).share_mode(FILE_SHARE_READ).open(&path)?;
        assert!(profile.set_item(key, "new").is_err());
        assert_eq!(fs::read(&path)?, b"old");
        assert_eq!(fs::read_dir(&dir)?.count(), 1);
        drop(lock);
        profile.set_item(key, "new")?;
        assert_eq!(profile.insert_item(key, "conflict").unwrap_err().kind(), io::ErrorKind::AlreadyExists);
        assert_eq!(FileStorage::open(&dir)?.get_item(key)?.as_deref(), Some("new"));
        profile.remove_item(key)?;
        fs::remove_dir(dir)
    }

    #[cfg(any(windows, target_os = "linux", target_os = "macos"))]
    #[test]
    fn new_game_preserves_oversize_auto_without_copying_or_replacing_a_winner() -> io::Result<()> {
        use std::cell::Cell;
        let root = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../../.codex-attachments/save-storage-tests");
        fs::create_dir_all(&root)?;
        let dir = root.join(format!("move-{}-{}", std::process::id(),
            NEXT_TEMP.fetch_add(1, Ordering::Relaxed)));
        fs::create_dir(&dir)?;
        let mut store = FileStorage::open_with_limit(&dir, 8)?;
        let source = store.path("save:auto");
        let opaque = b"\xffoversize auto\0";
        fs::write(&source, opaque)?;
        store.insert_item("save:hand:1", "manual")?;
        #[cfg(windows)]
        {
            use std::os::windows::fs::OpenOptionsExt;
            use windows_sys::Win32::Storage::FileSystem::FILE_SHARE_READ;
            let _guard = OpenOptions::new().read(true).share_mode(FILE_SHARE_READ).open(&source)?;
            assert!(store.clear_auto_for_new_game().is_err());
            assert_eq!(fs::read(&source)?, opaque);
            assert_eq!(fs::read_dir(&dir)?.count(), 2);
        }
        store.clear_auto_for_new_game()?;
        assert_eq!(store.get_item("save:auto")?, None);
        assert_eq!(store.get_item("save:hand:1")?.as_deref(), Some("manual"));
        let first = fs::read_dir(&dir)?.map(|e| e.unwrap().path())
            .find(|p| p.file_name().unwrap().to_string_lossy().starts_with("recovered-save-")).unwrap();
        assert_eq!(fs::read(&first)?, opaque);
        fs::write(&source, b"\xffbad")?;
        let winner = Cell::new(None);
        let attempts = Cell::new(0);
        let recovery = store.recover_unreadable("save:auto", |from, to| {
            if attempts.get() == 0 {
                File::create_new(to)?.write_all(b"winner")?;
                winner.set(Some(to.to_owned()));
            }
            attempts.set(attempts.get() + 1);
            move_new(from, to)
        })?.unwrap();
        assert_eq!(attempts.get(), 2);
        let winner = winner.take().unwrap();
        assert_eq!(fs::read(&winner)?, b"winner");
        assert_eq!(fs::read(&recovery)?, b"\xffbad");
        assert_eq!(store.length()?, 1);
        store.remove_item("save:hand:1")?;
        for file in [first, winner, recovery] {
            fs::remove_file(file)?;
        }
        fs::remove_dir(dir)
    }

    #[cfg(any(windows, target_os = "linux", target_os = "macos"))]
    #[test]
    fn opaque_recovery_does_not_expand_game_decode_limits() -> io::Result<()> {
        let dir = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../../.codex-attachments/save-storage-tests")
            .join(format!("opaque-{}-{}", std::process::id(), NEXT_TEMP.fetch_add(1, Ordering::Relaxed)));
        fs::create_dir_all(dir.parent().unwrap())?;
        fs::create_dir(&dir)?;
        let store = FileStorage::open(&dir)?;
        let source = store.path("save:auto");
        let mut original = File::create_new(&source)?;
        let len = MAX_STORED_BYTES as u64 + 1;
        original.set_len(len)?;
        original.write_all(b"\xffopaque")?;
        drop(original);
        assert_eq!(store.get_item("save:auto").unwrap_err().kind(), io::ErrorKind::FileTooLarge);
        let backup = store.recover_unreadable("save:auto", |from,to|
            store.recover_without_links(from,to))?.unwrap();
        assert_eq!(fs::metadata(&backup)?.len(), len);
        let mut prefix = [0; 7];
        File::open(&backup)?.read_exact(&mut prefix)?;
        assert_eq!(&prefix, b"\xffopaque");
        assert_eq!(fs::metadata(&source)?.len(), len);
        fs::remove_file(backup)?;
        fs::remove_file(source)?;
        fs::remove_dir(dir)
    }

    #[cfg(any(windows, target_os = "linux", target_os = "macos"))]
    #[test]
    fn bounded_recovery_without_links_preserves_bytes_and_refuses_oversize() -> io::Result<()> {
        let root = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../../.codex-attachments/save-storage-tests");
        fs::create_dir_all(&root)?;
        let dir = root.join(format!(
            "fallback-{}-{}",
            std::process::id(),
            NEXT_TEMP.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir(&dir)?;
        let store = FileStorage::open_with_limit(&dir, 8)?;
        let source = store.path("save:auto");
        let backup = store.root.join("recovered-save-test.json");
        let bytes = b"\xff\0broken";
        fs::write(&source, bytes)?;
        store.recover_without_links(&source, &backup)?;
        assert_eq!(fs::read(&backup)?, bytes);
        #[cfg(unix)]
        {
            use std::os::unix::fs::{MetadataExt, symlink};
            assert_eq!(fs::metadata(&backup)?.mode() & 0o077, 0);
            let alias = dir.join("alias");
            symlink(&source, &alias)?;
            assert!(FileStorage::open_regular(&alias, true).is_err());
            fs::remove_file(alias)?;
        }
        fs::write(&source, b"new")?;
        assert_eq!(
            store
                .recover_without_links(&source, &backup)
                .unwrap_err()
                .kind(),
            io::ErrorKind::AlreadyExists
        );
        assert_eq!(fs::read(&backup)?, bytes);
        fs::write(&source, b"oversized")?;
        let other = store.root.join("recovered-save-other.json");
        assert_eq!(
            store
                .recover_without_links(&source, &other)
                .unwrap_err()
                .kind(),
            io::ErrorKind::FileTooLarge
        );
        assert_eq!(fs::read(&source)?, b"oversized");
        assert_eq!(fs::read_dir(&dir)?.count(), 2);
        fs::remove_file(backup)?;
        fs::remove_file(source)?;
        fs::remove_dir(dir)
    }

    #[test]
    fn exclusive_insert_falls_back_only_for_unsupported_and_preserves_synced_name() -> io::Result<()> {
        let root = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../../.codex-attachments/save-storage-tests");
        fs::create_dir_all(&root)?;
        let dir = root.join(format!("exclusive-{}-{}", std::process::id(),
            NEXT_TEMP.fetch_add(1, Ordering::Relaxed)));
        fs::create_dir(&dir)?;
        let target = dir.join("save.json");
        let stage = || Staged::write(&target, |f| write_and_sync(f,b"complete"));
        for kind in [io::ErrorKind::PermissionDenied, io::ErrorKind::StorageFull,
                     io::ErrorKind::AlreadyExists, io::ErrorKind::QuotaExceeded] {
            let error = stage()?.insert_with(&target, |_,_| Err(kind.into()), true,
                |_| panic!("no directory change")).unwrap_err();
            assert_eq!(error.kind(), kind);
            assert_eq!(fs::read_dir(&dir)?.count(), 0);
        }
        let unsupported = |_: &Path, _: &Path| Err(io::ErrorKind::Unsupported.into());
        assert_eq!(stage()?.insert_with(&target, unsupported, false, sync_parent)
            .unwrap_err().kind(), io::ErrorKind::Unsupported);
        let error = stage()?.insert_with(&target, unsupported, true, |path| {
            assert_eq!(fs::read(path)?, b"complete");
            assert_eq!(fs::read_dir(&dir)?.count(), 1);
            Err(io::ErrorKind::StorageFull.into())
        }).unwrap_err();
        assert_eq!(error.kind(), io::ErrorKind::StorageFull);
        let other = Staged::write(&target, |f| write_and_sync(f, b"lost"))?;
        assert_eq!(other.insert_with(&target, unsupported, true, sync_parent)
            .unwrap_err().kind(), io::ErrorKind::AlreadyExists);
        assert_eq!(fs::read(&target)?, b"complete");
        fs::remove_file(&target)?;
        fs::remove_dir(dir)
    }

    #[test]
    fn new_export_never_exposes_prefix_or_replaces_a_concurrent_winner() -> io::Result<()> {
        let root = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../../.codex-attachments/save-storage-tests");
        fs::create_dir_all(&root)?;
        let dir = root.join(format!(
            "export-{}-{}",
            std::process::id(),
            NEXT_TEMP.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir(&dir)?;
        let dir = fs::canonicalize(dir)?;
        let target = dir.join("Žižkov – uložená hra.json");
        let bytes = br#"{"v":2,"opaque":"\ud800"}"#;
        for (prefix, kind) in [
            (bytes.len() / 2, io::ErrorKind::StorageFull),
            (bytes.len(), io::ErrorKind::QuotaExceeded),
        ] {
            let result = Staged::write(&target, |file| {
                file.write_all(&bytes[..prefix])?;
                assert!(!target.try_exists()?);
                Err(kind.into())
            });
            assert!(matches!(result, Err(e) if e.kind() == kind));
            assert_eq!(fs::read_dir(&dir)?.count(), 0);
        }
        let loser = Staged::write(&target, |file| write_and_sync(file, b"other"))?;
        assert!(!target.try_exists()?);
        export_new_file(&target, bytes)?;
        assert_eq!(
            loser.insert(&target).unwrap_err().kind(),
            io::ErrorKind::AlreadyExists
        );
        assert_eq!(fs::read(&target)?, bytes);
        assert_eq!(fs::read_dir(&dir)?.count(), 1);
        fs::remove_file(target)?;
        fs::remove_dir(dir)
    }

    #[test]
    fn exhausted_staging_never_publishes_or_retires_a_slot() -> io::Result<()> {
        let root = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../../.codex-attachments/save-storage-tests");
        fs::create_dir_all(&root)?;
        let dir = root.join(format!(
            "quota-{}-{}",
            std::process::id(),
            NEXT_TEMP.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir(&dir)?;
        let mut store = FileStorage::open(&dir)?;
        let old = r#"{"v":99,"opaque":"\ud800"}"#;
        store.set_item("save:auto", old)?;
        store.set_item("radio", "off")?;
        let next = "new record with multibyte text Žižkov";
        for (prefix, kind) in [
            (next.len() / 2, io::ErrorKind::StorageFull),
            (next.len(), io::ErrorKind::QuotaExceeded),
        ] {
            for (key, mode) in [
                ("save:auto", Publication::Replace),
                ("radio", Publication::Replace),
                ("save:hand:1", Publication::Insert),
            ] {
                let result = store.publish(key, next, mode, |file, bytes| {
                    // Report failure during a partial write or at the sync
                    // boundary without exhausting the host filesystem.
                    file.write_all(&bytes[..prefix])?;
                    assert_eq!(file.metadata()?.len(), prefix as u64);
                    Err(kind.into())
                });
                assert_eq!(result.unwrap_err().kind(), kind);
                let reopened = FileStorage::open(&dir)?;
                assert_eq!(reopened.get_item("save:auto")?.as_deref(), Some(old));
                assert_eq!(reopened.get_item("radio")?.as_deref(), Some("off"));
                assert_eq!(reopened.get_item("save:hand:1")?, None);
                assert_eq!(fs::read_dir(&dir)?.count(), 2);
            }
        }
        store.insert_item("save:hand:1", next)?;
        store.set_item("radio", "on")?;
        assert_eq!(store.get_item("save:hand:1")?.as_deref(), Some(next));
        assert_eq!(store.get_item("radio")?.as_deref(), Some("on"));
        for key in ["save:auto", "save:hand:1", "radio"] {
            store.remove_item(key)?;
        }
        fs::remove_dir(dir)
    }
}
