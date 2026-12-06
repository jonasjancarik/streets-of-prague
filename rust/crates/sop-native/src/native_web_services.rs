//! Fixed hosted forms and the explicit read-only published-version panel.
//! The browser owns feedback, address entry, Turnstile and double opt-in.
use sop_app::persistence::preferences::Lang;
pub fn rows(lang:Lang)->[&'static str;15]{
 let cs=lang==Lang::Cs;
 [if cs{"WEBOVÉ SLUŽBY"}else{"WEB SERVICES"},"",
 if cs{"N NOVINKY E-MAILEM"}else{"N NEWS BY EMAIL"},
 if cs{"Formulář a ověření vyplníte v prohlížeči."}else{"Your browser handles the form and verification."},
 if cs{"Pak potvrďte přihlášení odkazem v e-mailu."}else{"Then confirm using the link in your email."},if cs{"U IDENTITA SESTAVY A ZVEŘEJNĚNÁ VERZE"}else{"U BUILD IDENTITY AND PUBLISHED VERSION"},
 if cs{"F PŘIPRAVIT ZPĚTNOU VAZBU"}else{"F PREPARE NATIVE FEEDBACK"},
 if cs{"Uloží obrázek a zprávu o této scéně."}else{"Save a picture and report of this Native scene."},
 if cs{"B ZKONTROLOVAT A ODESLAT V PROHLÍŽEČI"}else{"B REVIEW AND SEND IN YOUR BROWSER"},
 if cs{"Zvolte soubor, zkontrolujte jej a napište zprávu."}else{"Choose the file, review it and write your message."},"",
 if cs{"Zpětnou vazbu odešle jen váš prohlížeč."}else{"Only your browser sends feedback."},
 if cs{"Není-li import na webu, soubor si uschovejte."}else{"If the page has no import yet, keep your report."},
 sop_app::credits::Destination::Newsletter.url(),
 if cs{"C OVLÁDÁNÍ    F1 / ESC / P ZAVŘÍT"}else{"C CONTROLS    F1 / ESC / P CLOSE"}]
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn hosted_newsletter_uses_the_existing_start_menu_and_bounded_rows() {
        for lang in [Lang::En, Lang::Cs] {
            let rows = rows(lang);
            assert_eq!(rows.len(), 15);
            assert!(
                rows.iter()
                    .all(|l| l.chars().count() <= 64 && l.len() <= 96)
            );
            assert_eq!(rows[13], "https://play.streetsofprague.com/?menu");
            assert!(rows[2].starts_with("N "));
            assert!(!rows.iter().any(|r| r.contains("/api/")));
        }
    }
}
