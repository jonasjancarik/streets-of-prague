//! Cached explicit-import confirmation overlay. No I/O, game/pause mutation,
//! JSON parsing or implicit load. Host retains request-generation ownership.
use crate::saves::{
    catalog::{language::Lang, summary::bounded},
    transfer::{Error, Import},
};

const ROWS: usize = 14;
const WIDTH: usize = 48;
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize)]
pub enum Phase {
    #[default]
    Closed,
    Reading,
    Preview,
    Writing,
    Result,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Key {
    Confirm,
    Cancel,
}
pub enum Action {
    Consumed,
    Close,
    Commit(Import),
}
#[derive(Clone, Copy, Debug, serde::Serialize)]
pub struct Status {
    pub phase: Phase,
    pub error: Option<Error>,
    pub imported: bool,
    pub exported: bool,
    pub revision: u64,
}
pub struct Panel {
    phase: Phase,
    pending: Option<Import>,
    lang: Lang,
    error: Option<Error>,
    imported: bool,
    exported: bool,
    export_receipt: bool,
    lines: [String; ROWS],
    dirty: bool,
    revision: u64,
}
impl Default for Panel {
    fn default() -> Self {
        Self {
            phase: Phase::Closed,
            pending: None,
            lang: Lang::En,
            error: None,
            imported: false,
            exported: false,
            export_receipt: false,
            lines: std::array::from_fn(|_| String::with_capacity(WIDTH * 4)),
            dirty: true,
            revision: 0,
        }
    }
}
impl Panel {
    pub fn set_language(&mut self, lang: Lang) {
        if self.lang != lang {
            self.lang = lang;
            self.dirty = true;
        }
    }
    pub fn status(&self) -> Status {
        Status {
            phase: self.phase,
            error: self.error,
            imported: self.imported,
            exported: self.exported,
            revision: self.revision,
        }
    }
    /// Root additionally checks Saved Games open/idle and actual profile policy
    /// before dispatch. One pending read/preview/write; no queued drops.
    pub fn begin_read(&mut self, enabled: bool) -> bool {
        if !enabled || self.phase != Phase::Closed {
            return false;
        }
        self.phase = Phase::Reading;
        self.error = None;
        self.imported = false;
        self.exported = false;
        self.export_receipt = false;
        self.dirty = true;
        true
    }
    /// Actual completed export receipt. Cancelled OS selection is not an error
    /// and should simply leave Saved Games open without calling this method.
    pub fn report_export(&mut self, result: Result<(), Error>) -> bool {
        if self.is_open() {
            return false;
        }
        self.pending = None;
        self.phase = Phase::Result;
        self.imported = false;
        self.export_receipt = true;
        self.exported = result.is_ok();
        self.error = result.err();
        self.dirty = true;
        true
    }
    pub fn is_open(&self) -> bool {
        self.phase != Phase::Closed
    }
    /// Call only for the matching worker receipt. Late receipts after Cancel
    /// cannot reopen the panel; the host also validates its request generation.
    pub fn install(&mut self, result: Result<Import, Error>) {
        if self.phase != Phase::Reading {
            return;
        }
        match result {
            Ok(import) => {
                self.pending = Some(import);
                self.phase = Phase::Preview;
            }
            Err(error) => {
                self.error = Some(error);
                self.phase = Phase::Result;
            }
        }
        self.dirty = true;
    }
    pub fn pointer_footer(&self,row:usize)->Option<&str>{
        (!self.dirty && matches!((row, self.phase),
            (12, Phase::Preview) | (13, Phase::Reading | Phase::Result)))
            .then(|| self.lines[row].as_str())
    }
    pub fn input(&mut self, key: Key) -> Action {
        if self.phase == Phase::Closed || self.phase == Phase::Writing {
            return Action::Consumed;
        }
        if key == Key::Cancel || self.phase == Phase::Result {
            self.dismiss();
            return Action::Close;
        }
        if self.phase == Phase::Preview
            && let Some(import) = self.pending.take()
        {
            self.phase = Phase::Writing;
            self.dirty = true;
            return Action::Commit(import);
        }
        Action::Consumed
    }
    /// Matching worker completion only; do not install this data as live base.
    pub fn finish(&mut self, result: Result<String, Error>) {
        if self.phase != Phase::Writing {
            return;
        }
        self.imported = result.is_ok();
        self.error = result.err();
        self.phase = Phase::Result;
        self.dirty = true;
    }
    /// Forced scene retirement only. Ordinary Escape cannot cancel a committed
    /// write; Root must retire/join the actual worker before replacing profiles.
    pub fn dismiss(&mut self) {
        self.pending = None;
        self.phase = Phase::Closed;
        self.dirty = true;
    }
    fn t<'a>(&self, en: &'a str, cs: &'a str) -> &'a str {
        if self.lang == Lang::Cs { cs } else { en }
    }
    pub fn rows(&mut self) -> &[String] {
        if !self.dirty {
            return &self.lines;
        }
        self.dirty = false;
        self.revision = self.revision.saturating_add(1);
        let mut lines: [String; ROWS] = std::array::from_fn(|_| String::new());
        lines[0].push_str(if self.export_receipt {
            self.t("EXPORT SAVED GAME", "Export uložené hry")
        } else {
            self.t("IMPORT SAVED GAME", "Import uložené hry")
        });
        if let Some(import) = &self.pending {
            for (row, value) in [
                (2, &import.summary.place),
                (3, &import.summary.facts),
                (5, &import.summary.vehicle),
                (6, &import.summary.saved),
            ] {
                lines[row] = bounded(value, WIDTH);
            }
        }
        if !self.export_receipt {
            lines[9].push_str(self.t("ADDS A NEW MANUAL SAVE", "Přidá novou uloženou hru"));
        }
        lines[10].push_str(self.t(
            "CURRENT GAME AND AUTOSAVE STAY OPEN",
            "Aktuální hra a automatické uložení zůstanou",
        ));
        let (en, cs) = match self.error {
            Some(Error::Read) => ("COULD NOT READ THE FILE", "Soubor nelze přečíst"),
            Some(Error::Limit) => (
                "FILE EXCEEDS THE IMPORT LIMIT",
                "Soubor překračuje limit importu",
            ),
            Some(Error::Invalid) => (
                "INVALID OR NEWER SAVE FORMAT",
                "Neplatný nebo novější formát uložení",
            ),
            Some(Error::OtherArea) => (
                "THIS SAVE BELONGS TO ANOTHER MAP",
                "Uložení patří k jiné mapě",
            ),
            Some(Error::Unsupported) => (
                "THIS SAVE IS NOT SUPPORTED YET",
                "Toto uložení zatím nelze načíst",
            ),
            Some(Error::StorageFull) => (
                "STORAGE FULL - FREE SPACE AND RETRY",
                "Úložiště je plné - uvolni místo a zkus znovu",
            ),
            Some(Error::AlreadyExists) => (
                "SAVE ALREADY EXISTS - NOTHING REPLACED",
                "Uložení již existuje - nic nenahrazeno",
            ),
            Some(Error::ProfileDestination) => (
                "CHOOSE A FILE OUTSIDE YOUR SAVE PROFILE",
                "Zvol soubor mimo složku uložených her",
            ),
            Some(Error::NoSave) => (
                "THIS SAVE IS NO LONGER AVAILABLE",
                "Toto uložení již není dostupné",
            ),
            Some(Error::Write | Error::BadSlot) => {
                ("COULD NOT WRITE THE SAVE", "Uložení se nepodařilo zapsat")
            }
            None if self.imported => (
                "IMPORTED - SELECT IT IN SAVED GAMES",
                "Importováno - vyber v uložených hrách",
            ),
            None if self.exported => ("SAVED TO THE CHOSEN FILE", "Uloženo do vybraného souboru"),
            None => match self.phase {
                Phase::Reading => ("READING SAVED GAME", "Čtení uložené hry"),
                Phase::Preview => ("ENTER IMPORT - ESC CANCEL", "Enter importovat - Esc zrušit"),
                Phase::Writing => ("IMPORTING SAVED GAME", "Importování uložené hry"),
                _ => ("", ""),
            },
        };
        lines[12].push_str(self.t(en, cs));
        if self.phase == Phase::Reading {
            lines[13].push_str(self.t("ESC CANCEL", "Esc zrušit"));
        }
        if self.phase == Phase::Result {
            lines[13].push_str(self.t("ENTER OR ESC BACK", "Enter nebo Esc zpět"));
        }
        for (destination, source) in self.lines.iter_mut().zip(lines) {
            destination.clear();
            destination.push_str(&source);
        }
        debug_assert!(self.lines.iter().all(|l| l.chars().count() <= WIDTH));
        &self.lines
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn busy_cancel_late_receipt_and_cached_czech_errors_do_not_create_actions() {
        let mut panel = Panel::default();
        assert!(!panel.begin_read(false));
        assert!(!panel.is_open());
        assert!(panel.begin_read(true));
        assert!(!panel.begin_read(true));
        assert!(matches!(panel.input(Key::Confirm), Action::Consumed));
        assert!(matches!(panel.input(Key::Cancel), Action::Close));
        panel.install(Err(Error::Invalid));
        assert!(!panel.is_open());
        for lang in [Lang::En, Lang::Cs] {
            panel.set_language(lang);
            for error in [
                Error::Read,
                Error::Limit,
                Error::Invalid,
                Error::OtherArea,
                Error::Unsupported,
                Error::StorageFull,
                Error::AlreadyExists,
                Error::ProfileDestination,
                Error::NoSave,
                Error::Write,
                Error::BadSlot,
            ] {
                assert!(panel.begin_read(true));
                panel.install(Err(error));
                assert!(panel.rows().iter().all(|row| row.chars().count() <= WIDTH));
                let revision = panel.status().revision;
                for _ in 0..1000 {
                    panel.rows();
                }
                assert_eq!(panel.status().revision, revision);
                assert!(matches!(panel.input(Key::Confirm), Action::Close));
            }
        }
        assert!(panel.report_export(Ok(())));
        assert!(panel.status().exported);
        let lang = panel.lang;
        assert!(panel.rows()[0].contains(if lang == Lang::Cs { "Export" } else { "EXPORT" }));
        assert!(matches!(panel.input(Key::Cancel), Action::Close));
        assert!(panel.report_export(Err(Error::Write)));
        assert!(!panel.status().exported);
        assert!(!panel.rows()[0].contains("IMPORT"));
    }
    #[test]
    fn actual_preview_owns_document_once_and_waits_for_matching_write_receipt() {
        let mut index =
            sop_world::MapIndex::decode(include_bytes!("../../../tests/fixtures/ujezd/index.json"))
                .unwrap();
        index.bbox_wgs84 = Some([14.3985, 50.0765, 14.4155, 50.0865]);
        let path = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .ancestors()
            .nth(3)
            .unwrap()
            .join(".codex-attachments")
            .join(format!(
                "transfer-ui-{}-{}.json",
                std::process::id(),
                std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .unwrap()
                    .as_nanos()
            ));
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        let raw = r#"{"v":2,"area":"ujezd","at":1700000000000,"lat":50.08,"lon":14.407,"heading":90,"street":"Újezd","car":null,"money":250,"ticket":null,"health":100,"heat":0,"clock":36000,"weather":{"kind":"clear","fixed":true},"jobs":{"done":{},"failed":0,"earned":0},"rep":{},"opaque":"\ud800"}"#;
        std::fs::write(&path, raw).unwrap();
        let import = Import::read(&path, &index, "#a03f3f", Lang::Cs).unwrap();
        let mut panel = Panel::default();
        panel.set_language(Lang::Cs);
        assert!(panel.begin_read(true));
        panel.install(Ok(import));
        assert_eq!(panel.status().phase, Phase::Preview);
        assert!(panel.rows().iter().all(|row| row.chars().count() <= WIDTH));
        assert_eq!(panel.pointer_footer(12), Some("Enter importovat - Esc zrušit"));
        assert!(panel.rows()[13].is_empty());
        assert_eq!(panel.pointer_footer(13), None);
        let Action::Commit(_owned) = panel.input(Key::Confirm) else {
            panic!("expected one owned write job")
        };
        assert_eq!(panel.status().phase, Phase::Writing);
        assert!(matches!(panel.input(Key::Confirm), Action::Consumed));
        assert!(matches!(panel.input(Key::Cancel), Action::Consumed));
        assert!(!panel.report_export(Ok(())));
        panel.finish(Err(Error::AlreadyExists));
        assert_eq!(panel.status().phase, Phase::Result);
        assert!(!panel.status().imported);
        assert_eq!(std::fs::read_to_string(path).unwrap(), raw);
    }
}
