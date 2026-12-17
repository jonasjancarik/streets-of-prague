//! Source settings saves.newGame: one authenticated auto-key removal.
//! The caller retains the current scene until this worker succeeds.
use sop_app::persistence::FileStorage;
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
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Intent {
    New,
    Return,
    KeepAuto,
}
impl Intent {
    // Source settings.exit only refuses a failed write. In flight or with --go it
    // returns undefined without touching the old slot. New still clears auto.
    pub fn return_to_menu(flying: bool, go: bool) -> Self {
        if flying || go { Self::KeepAuto } else { Self::Return }
    }

    /// Only the exact Return launch may acknowledge its auto write. Ordinary
    /// autosaves have no stamp; another scene/menu operation cannot publish it.
    pub fn accepts_auto(self, expected: Stamp, receipt: Option<Stamp>, serial: u64, scene: u32, slot: &str) -> bool {
        self == Self::Return && receipt == Some(expected) && expected.current(serial, scene) && slot == "auto"
    }
}
pub(super) fn clear_auto(root: &Path) -> io::Result<()> {
    // This interface cannot select a manual slot or preference key.
    FileStorage::open(root)?.clear_auto_for_new_game()
}

#[cfg(test)]
mod tests {
    use super::*;
    use sop_app::persistence::Storage;
    #[test]
    fn aircraft_return_does_not_accept_even_a_matching_write() {
        let stamp = Stamp { serial: 7, scene: 3 };
        let flight = Intent::return_to_menu(true, false);
        assert_eq!(flight, Intent::KeepAuto);
        assert!(!flight.accepts_auto(stamp, Some(stamp), 7, 3, "auto"));
        assert_eq!(Intent::return_to_menu(false, false), Intent::Return);
        assert_eq!(Intent::return_to_menu(false, true), Intent::KeepAuto);
        assert_eq!(Intent::return_to_menu(true, true), Intent::KeepAuto);
    }
    #[test]
    fn return_requires_its_exact_auto_launch_and_current_scene() {
        let stamp=Stamp{serial:7,scene:3};
        assert!(Intent::Return.accepts_auto(stamp,Some(stamp),7,3,"auto"));
        for (intent,receipt,serial,scene,slot) in [
            (Intent::New,Some(stamp),7,3,"auto"),
            (Intent::Return,None,7,3,"auto"),
            (Intent::Return,Some(Stamp{serial:6,scene:3}),7,3,"auto"),
            (Intent::Return,Some(Stamp{serial:7,scene:2}),7,3,"auto"),
            (Intent::Return,Some(stamp),8,3,"auto"),
            (Intent::Return,Some(stamp),7,4,"auto"),
            (Intent::Return,Some(stamp),7,3,"hand:9"),
        ] { assert!(!intent.accepts_auto(stamp,receipt,serial,scene,slot)); }
    }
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
        let recovered: Vec<_> = std::fs::read_dir(&root).unwrap().flatten()
            .filter(|entry| entry.file_name().to_string_lossy().starts_with("recovered-save-"))
            .collect();
        assert_eq!(recovered.len(), 1);
        assert_eq!(std::fs::read(recovered[0].path()).unwrap(), b"opaque auto");
        std::fs::remove_file(recovered[0].path()).unwrap();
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
