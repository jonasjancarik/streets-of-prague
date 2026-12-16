//! Read-only native menu language. Source labels come from i18n.ts/cs.ts;
//! native-only controls/status translations are listed in rust-native-menu.md.
use sop_app::persistence::Storage;
pub use sop_app::persistence::preferences::Lang;
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize)]
#[allow(
    dead_code,
    reason = "Shared language file also serves the independently compiled read-only catalog"
)]
pub enum Receipt {
    Stored,
    SessionOnly,
    WriteFailed,
}
#[allow(
    dead_code,
    reason = "Host owns canonical permission-checked preference writes"
)]
pub fn next(current: Lang) -> Lang {
    match current {
        Lang::En => Lang::Cs,
        Lang::Cs => Lang::En,
    }
}

#[allow(
    dead_code,
    reason = "Host startup reads this same helper through the pause-menu child"
)]
pub fn read(store: &impl Storage) -> Lang {
    store.get_item("lang").ok().flatten().map_or(Lang::En, |s| {
        if s.get(..2).is_some_and(|s| s.eq_ignore_ascii_case("cs")) {
            Lang::Cs
        } else {
            Lang::En
        }
    })
}
pub fn text(lang: Lang, en: &str) -> &str {
    if lang == Lang::En {
        return en;
    }
    match en {
        "R REFRESH - E EXPORT - I IMPORT OR DROP JSON" => {
            "R obnovit - E export - I import nebo vlož JSON"
        }
        "PICKER UNAVAILABLE - DROP JSON TO IMPORT" => "Nelze otevřít výběr souboru - přetáhni JSON",
        "IMPORT" => "IMPORT",
        // Existing source concepts/labels; native keyboard hints stay explicit.
        "RESUME" => "Pokračovat",
        "SAVE GAME" => "Uložit hru",
        "LOAD GAME" => "Načíst hru",
        "SAVED GAMES" => "Uložené hry",
        "SOUND SETTINGS - F10" => "Zvuk - F10",
        "SETTINGS" => "Nastavení",
        "ON FOOT" => "Pěšky",
        "CAR" => "Auto",
        "[text unavailable]" => "[text nedostupný]",
        "[text too long]" => "[příliš dlouhý text]",
        // Native host state, bounded errors and ordinary keyboard controls.
        "GAME PAUSED" => "Hra pozastavena",
        "MANUAL SAVE" => "Ruční uložení",
        "LANGUAGE SAVED" => "Jazyk uložen",
        "LANGUAGE - THIS RUN ONLY" => "Jazyk jen pro tuto hru",
        "LANGUAGE CHANGED - COULD NOT SAVE" => "Jazyk změněn - nepodařilo se uložit",
        "QUIT GAME" => "Ukončit hru",
        " - UNAVAILABLE" => " - Nedostupné",
        "LOADING GAME" => "Načítání hry",
        "SAVING GAME" => "Ukládání hry",
        "GAME SAVED" => "Hra uložena",
        "GAME LOADED" => "Hra načtena",
        "NO MANUAL SAVE YET" => "Zatím není žádná ručně uložená hra",
        "COULD NOT READ THE SAVE" => "Uloženou hru se nepodařilo přečíst",
        "COULD NOT SAVE THE GAME" => "Hru se nepodařilo uložit",
        "STORAGE FULL - FREE SPACE AND RETRY" => "Plné úložiště - uvolni místo a zkus to znovu",
        "THIS SAVE IS NOT SUPPORTED YET" => "Tato uložená hra zatím není podporována",
        "SAVING IS OFF FOR THIS RUN" => "Ukládání je pro tuto hru vypnuté",
        "GAME IS STILL GETTING READY" => "Hra se ještě připravuje",
        "PLEASE WAIT FOR THE CURRENT SAVE" => "Počkej na dokončení ukládání",
        "RESUME PLAY BRIEFLY AND TRY AGAIN" => "Pokračuj chvíli ve hře a zkus to znovu",
        "GET OUT OF THE HELICOPTER BEFORE SAVING" => "Před uložením vystup z vrtulníku",
        "WAIT UNTIL YOU ARE BACK IN THE GAME" => "Počkej, až budeš zase ve hře",
        "NOT AVAILABLE IN THIS GAME YET" => "V této hře zatím nedostupné",
        "UP DOWN SELECT - ENTER CHOOSE" => "NAHORU DOLŮ VÝBĚR - ENTER POTVRDIT",
        "ESC RESUME - F10 SOUND" => "ESC POKRAČOVAT - F10 ZVUK",
        "ESC RESUME - F10 SOUND - F11 CAMERA" => "ESC POKRAČOVAT F10 ZVUK F11 KAMERA",
        " - INCOMPLETE" => " - Neúplný seznam",
        "SAVE LIST IS INCOMPLETE" => "Seznam uložených her je neúplný",
        "NO SAVED GAMES YET" => "Zatím nejsou žádné uložené hry",
        "OF" => "z",
        "NEWEST FIRST" => "Nejnovější nahoře",
        "SAVE" => "Hra",
        "CANNOT OPEN" => "Nelze otevřít",
        "  DELETE AVAILABLE" => "  Lze smazat",
        "READING SAVED GAMES" => "Čtení uložených her",
        "DELETING SAVE" => "Mazání uložené hry",
        "LOAD" => "NAČÍST",
        "DELETE" => "SMAZAT",
        "EXPORT" => "EXPORT",
        "REFRESH" => "OBNOVIT",
        "SURE - A AGAIN TO LOAD" => "Opravdu? A znovu načte hru",
        "SURE - A AGAIN TO DELETE" => "Opravdu? A znovu smaže hru",
        "DPAD/LS MOVE - A SELECT - B BACK" => "DPAD/LS POHYB - A VYBRAT - B ZPĚT",
        "SURE - ENTER AGAIN TO LOAD" => "Opravdu? ENTER znovu načte hru",
        "SURE - D AGAIN TO DELETE" => "Opravdu? D znovu smaže hru",
        "SAVE DELETED" => "Uložená hra smazána",
        "COULD NOT READ THE SAVES" => "Uložené hry se nepodařilo přečíst",
        "COULD NOT UPDATE SAVED GAMES" => "Uložené hry se nepodařilo změnit",
        "THIS SAVE IS NO LONGER AVAILABLE" => "Tato uložená hra již není dostupná",
        "INCOMPLETE LIST - READ FAILED" => "Neúplný seznam - chyba čtení",
        "SOME SAVES COULD NOT BE LISTED" => "Některé uložené hry se nepodařilo vypsat",
        "LEFT RIGHT PAGE - R REFRESH" => "VLEVO VPRAVO STRÁNKA - R OBNOVIT",
        "UP DOWN - ENTER LOAD - D DELETE - ESC BACK" => {
            "NAHORU DOLŮ - ENTER NAČÍST - D SMAZAT - ESC ZPĚT"
        }
        _ => en,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    struct Read(Option<&'static str>);
    impl Storage for Read {
        type Error = ();
        fn length(&self) -> Result<usize, ()> {
            unreachable!()
        }
        fn key(&self, _: usize) -> Result<Option<String>, ()> {
            unreachable!()
        }
        fn get_item(&self, key: &str) -> Result<Option<String>, ()> {
            assert_eq!(key, "lang");
            self.0.map(|s| Some(s.into())).ok_or(())
        }
        fn set_item(&mut self, _: &str, _: &str) -> Result<(), ()> {
            panic!("language read wrote a setting")
        }
        fn remove_item(&mut self, _: &str) -> Result<(), ()> {
            unreachable!()
        }
    }
    #[test]
    fn canonical_language_read_and_source_labels_do_not_write() {
        for (raw, expected) in [
            (None, Lang::En),
            (Some(""), Lang::En),
            (Some("en"), Lang::En),
            (Some("CS-cz"), Lang::Cs),
            (Some("cs"), Lang::Cs),
        ] {
            assert_eq!(read(&Read(raw)), expected);
        }
        let source = include_str!("../../../../src/cs.ts");
        for (en, cs) in [
            ("Saved games", "Uložené hry"),
            ("Save game", "Uložit hru"),
            ("on foot", "pěšky"),
        ] {
            assert!(source.contains(&format!("'{en}': '{cs}'")));
        }
        assert!(source.contains("Continue: 'Pokračovat'"));
        assert_eq!(text(Lang::Cs, "RESUME"), "Pokračovat");
        assert_eq!(text(Lang::Cs, "SAVED GAMES"), "Uložené hry");
    }
}
