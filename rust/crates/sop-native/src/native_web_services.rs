//! Existing Source hosted newsletter form. Native opens only its fixed start
//! page; the browser owns address entry, Turnstile and double opt-in.
use sop_app::persistence::preferences::Lang;
pub fn rows(lang: Lang) -> [&'static str; 15] {
    let cs = lang == Lang::Cs;
    [
        if cs {
            "WEBOVÉ SLUŽBY"
        } else {
            "WEB SERVICES"
        },
        "",
        if cs {
            "N NOVINKY E-MAILEM"
        } else {
            "N NEWS BY EMAIL"
        },
        if cs {
            "Otevře úvodní stránku hry v prohlížeči."
        } else {
            "Opens the game's start page in your browser."
        },
        if cs {
            "Zvolte News by email / Novinky e-mailem."
        } else {
            "Choose News by email on that page."
        },
        if cs {
            "Formulář a ověření vyplníte v prohlížeči."
        } else {
            "Your browser handles the form and verification."
        },
        if cs {
            "Pak potvrďte přihlášení odkazem v e-mailu."
        } else {
            "Then confirm using the link in your email."
        },
        "",
        "",
        "",
        "",
        "",
        "",
        sop_app::credits::Destination::Newsletter.url(),
        if cs {
            "C OVLÁDÁNÍ    F1 / ESC / P ZAVŘÍT"
        } else {
            "C CONTROLS    F1 / ESC / P CLOSE"
        },
    ]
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
