//! Text of the feedback and privacy pages in the More tab.
//! The browser owns feedback, address entry, Turnstile and double opt-in.
use sop_app::persistence::preferences::Lang;
pub(super) fn feedback(lang: Lang) -> [&'static str; 5] {
    if lang == Lang::Cs {
        [
            "Zpráva je soubor s obrázkem a popisem tohoto místa.",
            "Nic se neodešle, dokud to sami neuděláte v prohlížeči.",
            "",
            "Novinky chodí e-mailem. Přihlášení vyplníte na webu",
            "a potvrdíte odkazem, který vám přijde.",
        ]
    } else {
        [
            "A report is a file with a picture and details of this place.",
            "Nothing is sent until you send it yourself in the browser.",
            "",
            "News comes by email. You sign up on the website",
            "and confirm with the link you receive.",
        ]
    }
}

/// Native networking differs from the website. Opening this panel never
/// starts a request or prepares a feedback attachment.
pub(super) fn privacy(lang: Lang) -> [&'static str; 13] {
    if lang == Lang::Cs {
        [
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
        ]
    } else {
        [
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
        ]
    }
}
