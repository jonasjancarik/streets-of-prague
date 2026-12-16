//! Source betanote.ts. Hosts arm the note after reading the profile. No
//! gameplay choice is published until the player dismisses the modal.
use super::{Action, Key, Lang, ROWS, Screen, WIDTH, push_hud, wrap};

#[derive(Default, Clone, Copy)]
pub(super) enum Beta {
    #[default]
    Off,
    Armed,
    Open {
        news: bool,
        opened: Option<bool>,
    },
}
const SKIP: usize = 16;
const NEWS: usize = 17;
const FIRST_ID: usize = 24;

#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize)]
pub struct BetaView {
    pub newsletter_selected: bool,
    pub browser_opened: Option<bool>,
}
impl Screen {
    pub fn offer_beta(&mut self) {
        if self.open && self.phase == super::Phase::Choosing && matches!(self.beta, Beta::Off) {
            self.beta = Beta::Armed;
        }
    }
    pub fn beta_note(&self) -> Option<BetaView> {
        if self.open
            && let Beta::Open { news, opened } = self.beta
        {
            Some(BetaView {
                newsletter_selected: news,
                browser_opened: opened,
            })
        } else {
            None
        }
    }
    pub fn beta_browser(&mut self, success: bool) {
        if let Beta::Open { news, opened } = &mut self.beta {
            *news = false;
            *opened = Some(success);
            self.touch();
        }
    }
    pub(super) fn go(&mut self, today: f64) -> Action {
        if matches!(self.beta, Beta::Armed) {
            self.beta = Beta::Open {
                news: false,
                opened: None,
            };
            self.touch();
            Action::BetaShown
        } else {
            Action::Start(self.press(today))
        }
    }
    pub(super) fn beta_input(&mut self, key: Key, today: f64) -> Action {
        let Beta::Open { news, .. } = &mut self.beta else {
            return Action::Consumed;
        };
        match key {
            Key::Activate if *news => Action::Newsletter,
            Key::Activate | Key::Back => {
                self.beta = Beta::Off;
                self.expire_live(today);
                Action::Start(self.press(today))
            }
            Key::Up | Key::Down | Key::Left | Key::Right => {
                *news = !*news;
                self.touch();
                Action::Consumed
            }
        }
    }
    pub(super) fn beta_item(&self, row: usize) -> Option<usize> {
        match row {
            SKIP => Some(FIRST_ID),
            NEWS => Some(FIRST_ID + 1),
            _ => None,
        }
    }
    pub(super) fn beta_id(&self, item: usize) -> Option<u64> {
        (FIRST_ID..=FIRST_ID + 1)
            .contains(&item)
            .then(|| 0x1000 + item as u64)
    }
    pub(super) fn beta_focus(&mut self, item: usize) -> bool {
        if self.beta_id(item).is_none() {
            return false;
        }
        let Beta::Open { news, .. } = &mut self.beta else {
            return false;
        };
        let next = item != FIRST_ID;
        if *news == next {
            return false;
        }
        *news = next;
        self.touch();
        true
    }
    pub(super) fn beta_rows(&self, lines: &mut [String; ROWS], view: BetaView) {
        let cs = self.lang == Lang::Cs;
        let label = |en, cz| if cs { cz } else { en };
        let mut paragraph = |row: usize, text: &str| {
            let mut rest = text;
            for line in &mut lines[row..] {
                if rest.is_empty() {
                    break;
                }
                let (head, tail) = wrap(rest, WIDTH);
                push_hud(line, head);
                rest = tail;
            }
            debug_assert!(rest.is_empty());
        };
        paragraph(0, label("Streets of Prague", "Ulice Prahy"));
        paragraph(2, label("Welcome to the beta", "Vítej v betaverzi"));
        paragraph(
            3,
            label(
                "Thanks for trying Streets of Prague this early.",
                "Díky, že zkoušíš Ulice Prahy takhle brzy.",
            ),
        );
        paragraph(
            5,
            label(
                "The game is nowhere near finished - and probably never will be. I just know that for now it can run slowly, and you'll come across bugs and things that are missing. I know about many of them and I'm working on them, but I'm sure I've missed some.",
                "Hra ještě není ani zdaleka hotová - a asi nikdy nebude, jen vím, že zatím může běžet pomalu a narazíš na chyby i na věci, které ještě chybí. O spoustě z nich vím a pracuju na nich, ale určitě mi něco uniklo.",
            ),
        );
        paragraph(11, label("Thanks, Jonáš", "Díky, Jonáš"));
        paragraph(
            12,
            label(
                "Feedback during play is under F1, Web services.",
                "Zpětná vazba při hře je pod F1, Webové služby.",
            ),
        );
        paragraph(
            14,
            label(
                "Want to hear when there is something new in the game? Sign up in your browser.",
                "Chceš vědět, když ve hře přibude něco nového? Přihlas se v prohlížeči.",
            ),
        );
        for (row, caption) in [
            (
                SKIP,
                label("Skip, don't bother me now", "Přeskočit, teď mě neruš"),
            ),
            (
                NEWS,
                label(
                    "News by email - open browser",
                    "Novinky e-mailem - otevřít prohlížeč",
                ),
            ),
        ] {
            lines[row].push_str(if (row == NEWS) == view.newsletter_selected {
                " - "
            } else {
                "   "
            });
            push_hud(&mut lines[row], caption);
        }
        if let Some(ok) = view.browser_opened {
            push_hud(
                &mut lines[18],
                if ok {
                    label(
                        "Finish signing up in your browser.",
                        "Dokonči přihlášení v prohlížeči.",
                    )
                } else {
                    crate::credits::Destination::Newsletter.url()
                },
            );
        }
        push_hud(
            &mut lines[20],
            label("ENTER CHOOSE - ESC PLAY", "ENTER VYBRAT - ESC HRÁT"),
        );
        push_hud(&mut lines[21], label("L ČEŠTINA", "L ENGLISH"));
    }
}
