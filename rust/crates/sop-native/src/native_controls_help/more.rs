//! The More tab: credits, feedback, privacy and version. Each page is a few
//! lines of text above a short list, moved through like every other menu page.
use super::{Lang, Page, Panel};
use sop_app::mvp::ControlsHelpAction as Action;

pub(super) const HINT_ROW: usize = 13;
pub(super) const MESSAGE_ROW: usize = 14;
pub(super) const FOOTER_ROW: usize = 15;
/// The first list row of the More page itself, which has no text above it.
const TOP: usize = 3;

struct Item { action: Action, en: &'static str, cs: &'static str, leads: Leads }
#[derive(Clone, Copy)]
enum Leads { Page, Browser, File, Version, Check, Switch }
const fn item(action: Action, en: &'static str, cs: &'static str, leads: Leads) -> Item {
    Item { action, en, cs, leads }
}
const MORE: [Item; 4] = [
    item(Action::Credits, "Credits and licences", "Autoři a licence", Leads::Page),
    item(Action::Services, "Feedback and news", "Zpětná vazba a novinky", Leads::Page),
    item(Action::Privacy, "Privacy", "Soukromí", Leads::Page),
    item(Action::Updates, "Game version", "Verze hry", Leads::Version),
];
const HINTS: [[&str; 2]; 4] = [
    ["Whose maps, models and recordings the game is made from.", "Z čích map, modelů a nahrávek hra vznikla."],
    ["Send a report about this place, or get news by email.", "Pošlete zprávu o tomto místě nebo si nechte posílat novinky."],
    ["What stays on your device and what online services see.", "Co zůstává ve vašem zařízení a co vidí služby na internetu."],
    ["Which version you play and which one is on the website.", "Kterou verzi hrajete a která je na webu."],
];
const CREDITS: [Item; 4] = [
    item(Action::Authors, "Landmarks and recordings", "Památky a nahrávky", Leads::Page),
    item(Action::OpenCredits, "All sources and licences", "Všechny zdroje a licence", Leads::Browser),
    item(Action::OpenAudio, "Sound sources", "Zdroje zvuků", Leads::Browser),
    item(Action::OpenSource, "Source code", "Zdrojový kód", Leads::Browser),
];
const AUTHORS: [Item; 2] = [
    item(Action::OpenArtwork, "Photographs and models", "Fotografie a modely", Leads::Browser),
    item(Action::OpenAudio, "Recordings", "Nahrávky", Leads::Browser),
];
const FEEDBACK: [Item; 3] = [
    item(Action::PrepareFeedback, "Save a report about this place", "Uložit zprávu o tomto místě", Leads::File),
    item(Action::OpenFeedback, "Send a saved report", "Odeslat uloženou zprávu", Leads::Browser),
    item(Action::OpenNewsletter, "Get news by email", "Dostávat novinky e-mailem", Leads::Browser),
];
const VERSION: [Item; 3] = [
    item(Action::CheckUpdates, "Check the website now", "Zkontrolovat web", Leads::Check),
    item(Action::ToggleWebChecks, "Keep checking while you play", "Kontrolovat i během hry", Leads::Switch),
    item(Action::OpenPublishedGame, "Play in the browser", "Hrát v prohlížeči", Leads::Browser),
];
fn items(page: Page) -> &'static [Item] {
    match page {
        Page::Controls | Page::Privacy => &[],
        Page::More => &MORE,
        Page::Credits => &CREDITS,
        Page::Authors => &AUTHORS,
        Page::Services => &FEEDBACK,
        Page::Updates => &VERSION,
    }
}
/// The row above the page's list. Text fills the rows up to it.
fn first(page: Page) -> usize {
    match page {
        Page::Credits | Page::Authors => 10,
        Page::Services => 6,
        Page::Updates => 5,
        _ => TOP,
    }
}

impl Panel {
    fn cs(&self) -> bool { self.context.is_some_and(|c| c.lang == Lang::Cs) }
    pub(super) fn show(&mut self, page: Page) {
        let Some(context) = self.context else { return };
        self.page = page;
        self.selected = 0;
        for line in &mut self.lines { line.clear(); }
        let cs = self.cs();
        let t = |en, cz| if cs { cz } else { en };
        self.lines[0].push_str(t("MORE - GAME PAUSED", "Více - hra pozastavena"));
        self.lines[0].push_str(match page {
            Page::Controls | Page::More => "",
            Page::Credits => t(" | Credits and licences", " | Autoři a licence"),
            Page::Authors => t(" | Landmarks and recordings", " | Památky a nahrávky"),
            Page::Services => t(" | Feedback and news", " | Zpětná vazba a novinky"),
            Page::Updates => t(" | Game version", " | Verze hry"),
            Page::Privacy => t(" | Privacy", " | Soukromí"),
        });
        match page {
            Page::Credits => self.text(&sop_app::credits::rows(context.lang)),
            Page::Authors => self.text(&sop_app::credits::authors(context.lang)),
            Page::Services => self.text(&crate::native_web_services::feedback(context.lang)),
            Page::Privacy => self.text(&crate::native_web_services::privacy(context.lang)),
            _ => {}
        }
        self.lines[FOOTER_ROW].push_str(match page {
            Page::Privacy => t("ESC Back", "ESC Zpět"),
            _ => t("UP DOWN Select - ENTER Choose - ESC Back", "NAHORU DOLŮ Výběr - ENTER Potvrdit - ESC Zpět"),
        });
        self.list();
    }
    fn text(&mut self, text: &[&str]) {
        for (line, text) in self.lines[1..].iter_mut().zip(text) { line.push_str(text); }
    }
    /// Writes the list again after the selection or a value changed.
    fn list(&mut self) {
        use std::fmt::Write;
        let cs = self.cs();
        let t = |en, cz| if cs { cz } else { en };
        let page = self.page;
        for (i, item) in items(page).iter().enumerate() {
            let line = &mut self.lines[first(page) + i];
            line.clear();
            let (value, mark) = match item.leads {
                Leads::Page => ("", " [>]"),
                Leads::Check => ("", " [>]"),
                Leads::Browser => (t("In your browser", "V prohlížeči"), " [>]"),
                Leads::File => (t("Saves a file", "Uloží soubor"), " [>]"),
                Leads::Version => (crate::native_build_identity::game()
                    .and_then(|g| g.split('-').next()).unwrap_or(""), " [>]"),
                Leads::Switch if self.automatic_checks => (t("On", "Zapnuto"), " [<] [>]"),
                Leads::Switch => (t("Off", "Vypnuto"), " [<] [>]"),
            };
            let _ = write!(line, "{}{:<34}{value}{mark}", if i == self.selected { " - " } else { "   " }, t(item.en, item.cs));
        }
        if page == Page::More {
            let hint = &mut self.lines[HINT_ROW];
            hint.clear();
            hint.push_str(HINTS[self.selected][usize::from(cs)]);
        }
    }
    #[cfg(test)]
    pub fn show_more(&mut self) { self.show(Page::More); }
    pub fn show_updates(&mut self, state: &crate::native_update::State, automatic: bool) {
        self.automatic_checks = automatic;
        if self.page == Page::Updates { self.list(); } else { self.show(Page::Updates); }
        let cs = self.cs();
        state.facts(&mut self.lines[1..5], cs);
    }
    /// One page up. False when the menu itself should close.
    pub fn back(&mut self) -> bool {
        let (up, from) = match self.page {
            Page::Controls | Page::More => return false,
            Page::Authors => (Page::Credits, 0),
            Page::Credits => (Page::More, 0),
            Page::Services => (Page::More, 1),
            Page::Privacy => (Page::More, 2),
            Page::Updates => (Page::More, 3),
        };
        self.show(up);
        self.focus(from);
        true
    }
    pub fn focus(&mut self, item: usize) -> bool {
        if !self.open || item >= items(self.page).len() { return false; }
        if self.selected != item {
            self.selected = item;
            self.list();
        }
        true
    }
    pub fn step(&mut self, down: bool) {
        let count = items(self.page).len();
        if count > 0 { self.focus((self.selected + if down { 1 } else { count - 1 }) % count); }
    }
    pub fn chosen(&self) -> Option<Action> {
        items(self.page).get(self.selected).filter(|_| self.open).map(|item| item.action)
    }
    /// Left and right only flip a switch.
    pub fn on_switch(&self) -> bool { matches!(self.chosen(), Some(Action::ToggleWebChecks)) }
    pub fn pointer_item(&self, row: usize) -> Option<usize> {
        row.checked_sub(first(self.page)).filter(|&i| self.open && i < items(self.page).len())
    }
    pub fn pointer_footer(&self, row: usize) -> Option<&str> {
        (self.open && row == FOOTER_ROW).then(|| self.lines[row].as_str())
    }
    pub fn report(&mut self, en: &str, cs: &str) {
        let text = if self.cs() { cs } else { en };
        self.lines[MESSAGE_ROW].clear();
        self.lines[MESSAGE_ROW].push_str(text);
    }
    pub fn report_link(&mut self, destination: sop_app::credits::Destination, opened: bool) {
        if opened {
            self.report("Opened in your browser", "Otevřeno v prohlížeči");
            return;
        }
        self.report("Your browser didn't open", "Prohlížeč se neotevřel");
        // The address takes the first line of text, to be typed by hand.
        let name = if self.cs() { "Adresa  " } else { "Address  " };
        let url = destination.url();
        self.lines[1].clear();
        self.lines[1].push_str(name);
        self.lines[1].push_str(url.strip_prefix("https://").unwrap_or(url));
    }
    /// The saved report is on disk, so sending it is the next step.
    pub fn report_saved(&mut self) {
        self.report("Report saved. You can send it now.", "Zpráva uložena. Teď ji můžete odeslat.");
        self.focus(1);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::native_controls_help::{Context, Mode};

    fn panel(lang: Lang) -> Panel {
        let mut panel = Panel::default();
        panel.open(true, Context { mode: Mode::Foot, lang, streaming: true, jobs: true, photo: true, radio: false }, false, false);
        panel
    }
    #[test]
    fn every_page_fits_its_rows_and_leads_back_to_where_it_was_opened() {
        for lang in [Lang::En, Lang::Cs] {
            let mut panel = panel(lang);
            let capacity = panel.lines.iter().map(String::capacity).sum::<usize>();
            for (page, up, at) in [(Page::Credits, Page::More, 0), (Page::Authors, Page::Credits, 0), (Page::Services, Page::More, 1),
                (Page::Privacy, Page::More, 2), (Page::Updates, Page::More, 3)] {
                if page == Page::Updates { panel.show_updates(&crate::native_update::State::default(), false); } else { panel.show(page); }
                assert!(panel.lines.iter().all(|l| l.chars().count() <= 64 && l.len() <= 96));
                assert!(panel.lines[0].contains(" | "));
                for i in 0..items(page).len() {
                    assert_eq!(panel.pointer_item(first(page) + i), Some(i));
                    assert!(panel.focus(i));
                    assert_eq!(panel.lines.iter().filter(|l| l.starts_with(" - ")).count(), 1);
                    assert!(panel.lines[first(page) + i].ends_with(" [>]"));
                }
                assert!(first(page) + items(page).len() <= HINT_ROW + 1);
                assert!(!panel.focus(items(page).len()) && panel.pointer_item(0).is_none());
                assert!(panel.back() && panel.page == up && panel.selected == at);
            }
            panel.show_more();
            assert!(!panel.back(), "the menu closes from here");
            assert!(!panel.lines[HINT_ROW].is_empty());
            assert_eq!(panel.lines.iter().map(String::capacity).sum::<usize>(), capacity);
            assert_eq!(panel.close(), Some(true));
            assert!(panel.chosen().is_none() && !panel.focus(0));
        }
    }
    #[test]
    fn selection_wraps_and_a_version_answer_keeps_it() {
        let mut panel = panel(Lang::En);
        assert!(panel.chosen().is_none(), "the key chart has nothing to choose");
        panel.show_more();
        panel.step(false);
        assert!(matches!(panel.chosen(), Some(Action::Updates)));
        panel.step(true);
        assert!(matches!(panel.chosen(), Some(Action::Credits)));
        let state = crate::native_update::State::default();
        panel.show_updates(&state, false);
        panel.step(true);
        assert!(panel.on_switch() && panel.lines[6].contains("  Off [<]"));
        panel.show_updates(&state, true);
        assert!(panel.on_switch() && panel.lines[6].contains("  On [<]"));
    }
    #[test]
    fn a_browser_that_stays_shut_leaves_an_address_to_type() {
        use sop_app::credits::Destination;
        let mut panel = panel(Lang::En);
        panel.show(Page::Credits);
        assert!(panel.accepts_link(Some(Destination::Source)) && !panel.accepts_link(Some(Destination::Newsletter)));
        panel.report_link(Destination::Audio, false);
        assert!(panel.lines[1].ends_with("public/audio/SOURCES.md") && panel.lines[1].len() <= 96);
        assert!(!panel.lines[MESSAGE_ROW].is_empty());
        panel.show(Page::Services);
        assert!(panel.lines[MESSAGE_ROW].is_empty(), "a message belongs to its page");
        panel.report_saved();
        assert!(matches!(panel.chosen(), Some(Action::OpenFeedback)));
    }
}
