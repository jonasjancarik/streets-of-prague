//! Fixed hosted forms and the explicit read-only published-version panel.
//! The browser owns feedback, address entry, Turnstile and double opt-in.
use sop_app::persistence::preferences::Lang;
pub fn rows(lang:Lang)->[&'static str;15]{
 let cs=lang==Lang::Cs;
 [if cs{"WEBOVÉ SLUŽBY"}else{"WEB SERVICES"}, if cs{"D SOUKROMÍ"}else{"D PRIVACY"},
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

/// Native networking differs from the website. Opening this panel never
/// starts a request or prepares a feedback attachment.
pub(super) fn privacy(lang: Lang) -> [&'static str; 15] {
    if lang == Lang::Cs {
        [
            "SOUKROMÍ",
            "Uložené hry a nastavení zůstávají na zařízení.",
            "Připojené služby vidí vaši IP adresu. Patří k nim",
            "mapy, počasí, rádio a kontrola verze hry.",
            "Online hledání adres posílá dotaz službě Nominatim.",
            "Anonymní statistiky jsou ve výchozím stavu vypnuté.",
            "Po zapnutí hlásí výkon, chyby, změny nastavení",
            "a herní události bez vaší polohy na mapě.",
            "Zpráva o chybě obsahuje snímek, polohu ve hře a GPU.",
            "Soubor zkontrolujte a odešlete v prohlížeči.",
            "Novinky ověřuje Turnstile. Brevo uchovává e-mail",
            "a jazyk až do odhlášení odkazem ve zprávě.",
            "Dotazy a žádosti o výmaz vyřizuje Jonáš Jančařík.",
            "jonas@streetsofprague.com",
            "D ZPĚT    F1 / ESC / P ZAVŘÍT",
        ]
    } else {
        [
            "PRIVACY",
            "Saved games and preferences stay on your device.",
            "Online services see your IP address. These include",
            "map downloads, weather, radio and version checks.",
            "Online address searches send your query to Nominatim.",
            "Anonymous statistics are off by default.",
            "If enabled, they report performance, errors, changes",
            "to settings and play events without your map location.",
            "Feedback files include a picture, game position and GPU.",
            "Review the file before sending it in your browser.",
            "Turnstile checks signups. Brevo keeps your email and",
            "language until you unsubscribe using the email link.",
            "For questions or deletion, contact Jonáš Jančařík.",
            "jonas@streetsofprague.com",
            "D BACK    F1 / ESC / P CLOSE",
        ]
    }
}
