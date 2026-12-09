//! Source settings saves.newGame: one authenticated auto-key removal.
//! The caller retains the current scene until this worker succeeds.
use sop_app::persistence::{self, FileStorage, Storage};
use std::{io, path::Path};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Stamp {
    pub serial: u64,
    pub scene: u32,
}
impl Stamp {
    pub fn current(self, serial: u64, scene: u32) -> bool {
        self.serial == serial && self.scene == scene
    }
}
pub(super) fn clear_auto(root: &Path) -> io::Result<()> {
    // This interface cannot select a manual slot or preference key.
    FileStorage::open(root)?.remove_item(&persistence::key("auto"))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn new_game_removes_only_auto_and_current_operation_owns_completion() {
        let root = std::env::temp_dir().join(format!(
            "sop-new-auto-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let mut store = FileStorage::open(&root).unwrap();
        for (key, value) in [
            ("save:auto", "opaque auto"),
            ("save:hand:9", "opaque manual"),
            ("character", "male-adult-04"),
            ("lang", "cs"),
        ] {
            store.set_item(key, value).unwrap();
        }
        clear_auto(&root).unwrap();
        clear_auto(&root).unwrap();
        assert_eq!(store.get_item("save:auto").unwrap(), None);
        for (key, value) in [
            ("save:hand:9", "opaque manual"),
            ("character", "male-adult-04"),
            ("lang", "cs"),
        ] {
            assert_eq!(store.get_item(key).unwrap().as_deref(), Some(value));
        }
        assert!(
            Stamp {
                serial: 7,
                scene: 3
            }
            .current(7, 3)
        );
        assert!(
            !Stamp {
                serial: 7,
                scene: 3
            }
            .current(8, 3)
        );
        assert!(
            !Stamp {
                serial: 7,
                scene: 3
            }
            .current(7, 4)
        );
        // Remove only this test's exact regular key files; no recursive cleanup.
        for key in ["save:hand:9", "character", "lang"] {
            store.remove_item(key).unwrap();
        }
        std::fs::remove_dir(&root).unwrap();
    }
    #[test]
    fn failed_auto_removal_preserves_opaque_auto_and_manual_keys() {
        let root = std::env::temp_dir().join(format!(
            "sop-new-auto-fail-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let mut store = FileStorage::open(&root).unwrap();
        store.set_item("save:auto", "opaque auto").unwrap();
        store.set_item("save:hand:9", "opaque manual").unwrap();
        // A regular file cannot be a profile directory. This exercises the
        // real worker error path without permissions or platform assumptions.
        let blocker = root.join("not-a-profile");
        std::fs::write(&blocker, b"retained").unwrap();
        assert!(clear_auto(&blocker).is_err());
        assert_eq!(
            store.get_item("save:auto").unwrap().as_deref(),
            Some("opaque auto")
        );
        assert_eq!(
            store.get_item("save:hand:9").unwrap().as_deref(),
            Some("opaque manual")
        );
        assert_eq!(std::fs::read(&blocker).unwrap(), b"retained");
        std::fs::remove_file(blocker).unwrap();
        for key in ["save:auto", "save:hand:9"] {
            store.remove_item(key).unwrap();
        }
        std::fs::remove_dir(root).unwrap();
    }
}
