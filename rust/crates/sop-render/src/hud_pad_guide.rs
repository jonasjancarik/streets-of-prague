//! Source #help-pad on the ordinary street. Keep the compact hints when
//! the minimap, contextual action or a live save notice needs the space.
use super::super::{
    board::{Painter, triangle},
    typeface::Font,
};
use super::{EDGE, INK, MAX_VERTICES, PAPER};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Guide {
    pub driving: bool,
    pub look: bool,
    pub armed: bool,
    pub cs: bool,
}

type Entry = (&'static str, &'static str, &'static str);
const FOOT: &[Entry] = &[
    (
        "Left stick",
        "Walk where it points, all the way to run",
        "Jdi, kam ukazuje, na doraz poběžíš",
    ),
    ("LB", "Run", "Běh"),
    ("A", "Jump", "Skok"),
    (
        "X",
        "Get into the nearest car, onto a bike or motorbike, or onto a tram at a stop",
        "Nastoupit do nejbližšího auta, na kolo nebo motorku, nebo na zastávce do tramvaje",
    ),
    (
        "View",
        "Get a taxi: wave one down or order one through an app",
        "Taxi: zastavit na ulici nebo objednat přes aplikaci",
    ),
    (
        "D-pad",
        "Jobs: ask for work, take the job on offer, or give one up",
        "Práce: řekni si o ni, vezmi nabídku nebo ji vzdej",
    ),
    (
        "RB",
        "Shoot ahead (hold it to keep shooting). Bullets never hit people",
        "Střílej před sebe (podrž a střílíš dál). Kulky nikdy nezasáhnou lidi",
    ),
];
const CAR: &[Entry] = &[
    (
        "RT LT",
        "Gas and brake, hold the brake to reverse",
        "Plyn a brzda, podržením brzdy couvneš",
    ),
    (
        "Left stick",
        "Steer toward where it points",
        "Zatáčej tam, kam ukazuje",
    ),
    ("A", "Handbrake", "Ruční brzda"),
    (
        "LB",
        "Hold to keep to the lane and the speed limit, while the stick picks the next turn",
        "Podržením držíš pruh a povolenou rychlost, pákou vybereš příští odbočku",
    ),
    ("Y", "Horn (hold it)", "Troubit (podrž)"),
    (
        "RB",
        "Water cannon of a fire engine (hold it)",
        "Vodní dělo hasičského auta (podrž)",
    ),
    (
        "L3",
        "Radio: next station, and off (or use the buttons under the speed)",
        "Rádio: další stanice, a vypnout (nebo tlačítky pod rychlostí)",
    ),
    (
        "R3",
        "Blue lights of a police car, fire engine or ambulance: on, with the siren, or off",
        "Majáky policejního, hasičského auta nebo sanitky: zapnout, se sirénou, nebo vypnout",
    ),
    (
        "X",
        "Get out, or off a bike",
        "Vystoupit nebo sesednout z kola",
    ),
];

const TRAM_PASSENGER: &[Entry] = &[
    ("D-pad ↑↓", "Pick where to get off", "Vybrat, kde vystoupit"),
    ("LB", "Speed up the ride", "Zrychlit jízdu"),
    ("X", "Get off at the next stop", "Vystoupit na příští zastávce"),
    ("RB", "Take over the tram and drive it yourself", "Převzít tramvaj a řídit ji"),
];
const TRAM_DRIVER: &[Entry] = &[
    ("RT LT", "Pull away and brake", "Rozjet se a brzdit"),
    ("A", "Brake hard", "Brzdit naplno"),
    (
        "Left stick",
        "Pick the way at the next junction with the stick (straight on if you don't)",
        "Pákou vybereš směr na příští křižovatce (bez výběru pojedeš rovně)",
    ),
    ("Y", "Ring the bell", "Cinknout zvonkem"),
    (
        "R3",
        "Open and close the doors at a stop (people get off and on)",
        "Otevřít a zavřít dveře na zastávce (lidé vystupují a nastupují)",
    ),
    ("X", "Get off once it has stopped", "Vystoupit, až tramvaj stojí"),
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::hud) enum TramGuide {
    Passenger { takeover: bool },
    Driver,
}

impl TramGuide {
    fn sheet(self, cs: bool, look: bool) -> Sheet {
        let (title, entries) = match self {
            Self::Passenger { takeover } => (
                if cs { "V tramvaji" } else { "On the tram" },
                if takeover { TRAM_PASSENGER } else { &TRAM_PASSENGER[..3] },
            ),
            Self::Driver => (
                if cs { "Řízení tramvaje" } else { "Driving the tram" },
                TRAM_DRIVER,
            ),
        };
        Sheet { title, entries, cs, look, note: None }
    }

    // Reserve the actual transit HUD's right edge. A rejected sheet leaves
    // the compact controls and their existing hit regions untouched.
    pub(in crate::hud) fn paint(
        self, p: &mut Painter<'_>, cs: bool, look: bool, right: f32, prompt: f32, status: f32,
    ) -> bool {
        self.sheet(cs, look).paint(p, right, prompt, status)
    }
}

const FERRY: &[Entry] = &[
    ("LB", "Speed up the crossing", "Zrychlit plavbu"),
    ("X", "Get off onto the bank when it reaches a landing", "Vystoupit na břeh, když přistane"),
];
const FUNICULAR: &[Entry] = &[
    ("LB", "Speed up the ride", "Zrychlit jízdu"),
    ("X", "Get off while it stands at a station", "Vystoupit, když stojí ve stanici"),
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::hud) enum PassengerGuide {
    Ferry,
    Funicular,
}

impl PassengerGuide {
    fn sheet(self, cs: bool, look: bool) -> Sheet {
        match self {
            Self::Ferry => Sheet {
                title: if cs { "Na přívozu" } else { "On the ferry" },
                entries: FERRY,
                note: Some(if cs {
                    "Na přívozu platí jízdenka PID jako v tramvaji."
                } else {
                    "The ferry takes a PID ticket, like a tram."
                }),
                cs,
                look,
            },
            Self::Funicular => Sheet {
                title: if cs { "V lanovce" } else { "On the funicular" },
                entries: FUNICULAR,
                note: None,
                cs,
                look,
            },
        }
    }

    pub(in crate::hud) fn paint(
        self, p: &mut Painter<'_>, cs: bool, look: bool, right: f32, prompt: f32, status: f32,
    ) -> bool {
        self.sheet(cs, look).paint(p, right, prompt, status)
    }
}

// Source #help-pad .heli-only. The host supplies the same exit state as
// flight_prompts. Never infer a safe landing from the altitude alone.
const FLIGHT: [Entry; 3] = [
    ("RT LT", "Fly forwards and back", "Let vpřed a vzad"),
    ("Left stick", "Turn", "Zatáčení"),
    ("A LB", "Climb and come down", "Stoupání a klesání"),
];
const LANDED: &[Entry] = &[
    FLIGHT[0], FLIGHT[1], FLIGHT[2],
    ("X", "Get out after landing", "Po přistání vystoupíš"),
];
const BAIL_OUT: &[Entry] = &[
    FLIGHT[0], FLIGHT[1], FLIGHT[2],
    ("X", "Jump out in flight", "Za letu vyskočíš"),
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::hud) enum FlightGuide {
    Landed,
    NoExit,
    BailOut,
}

impl FlightGuide {
    fn sheet(self, cs: bool, look: bool) -> Sheet {
        Sheet {
            title: if cs { "Létání" } else { "Flying" },
            entries: match self {
                Self::Landed => LANDED,
                Self::NoExit => &FLIGHT,
                Self::BailOut => BAIL_OUT,
            },
            note: None,
            cs,
            look,
        }
    }

    pub(in crate::hud) fn paint(
        self, p: &mut Painter<'_>, cs: bool, look: bool, right: f32, prompt: f32, status: f32,
    ) -> bool {
        self.sheet(cs, look).paint(p, right, prompt, status)
    }
}

fn key_pair(label: &str) -> Option<(&'static str, &'static str)> {
    match label {
        "RT LT" => Some(("RT", "LT")),
        "A LB" => Some(("A", "LB")),
        _ => None,
    }
}

fn key_width(text: &str) -> f32 {
    let text = text.strip_suffix(" ↑↓").unwrap_or(text);
    let extra = if text == "D-pad" { 13. } else { 0. };
    12. + (Font::body(11., true).width(text) + extra).ceil().max(11.)
}

fn key(p: &mut Painter<'_>, text: &str, x: f32, y: f32) -> f32 {
    let w = key_width(text);
    let vertical = text == "D-pad ↑↓";
    let text = text.strip_suffix(" ↑↓").unwrap_or(text);
    let face = Font::body(11., true);
    p.rect([x, y, w, 18.], INK, 0.12);
    for rect in [
        [x, y, w, 1.],
        [x, y + 17., w, 1.],
        [x, y, 1., 18.],
        [x + w - 1., y, 1., 18.],
    ] {
        p.rect(rect, INK, 0.22);
    }
    let left = if text == "D-pad" {
        6.
    } else {
        (w - face.width(text)) * 0.5
    };
    p.text(text, face, x + left, y + 13., INK);
    if vertical {
        let a = x + w - 14.;
        for (tip, base) in [(3., 8.), (15., 10.)] {
            triangle(p, [[a, y + base], [a + 4., y + tip], [a + 8., y + base]], INK);
        }
    } else if text == "D-pad" {
        let a = x + w - 15.;
        p.rect([a, y + 9., 7., 1.], INK, 1.);
        triangle(
            p,
            [[a + 6., y + 7.], [a + 9., y + 9.5], [a + 6., y + 12.]],
            INK,
        );
    }
    x + w
}

// Slice the authored strings only at word boundaries, with no HUD-frame allocations.
fn wrap(mut text: &str, font: Font, width: f32, mut line: impl FnMut(&str)) -> Option<usize> {
    let mut count = 0;
    while !text.is_empty() {
        let mut end = 0;
        for (i, _) in text
            .match_indices(' ')
            .chain(std::iter::once((text.len(), "")))
        {
            if font.width(&text[..i]) > width {
                break;
            }
            end = i;
        }
        if end == 0 {
            return None;
        }
        line(&text[..end]);
        count += 1;
        text = text[end..].trim_start();
    }
    Some(count)
}

impl Guide {
    fn entries(self) -> &'static [Entry] {
        if self.driving {
            CAR
        } else if self.armed {
            FOOT
        } else {
            &FOOT[..FOOT.len() - 1]
        }
    }
    pub(super) fn paint(self, p: &mut Painter<'_>, right: f32, prompt: f32, status: f32) -> bool {
        let title = match (self.driving, self.cs) {
            (true, true) => "Řízení",
            (true, false) => "Driving",
            (false, true) => "Pěšky",
            (false, false) => "On foot",
        };
        Sheet { title, entries: self.entries(), cs: self.cs, look: self.look, note: None }
            .paint(p, right, prompt, status)
    }
}

struct Sheet {
    title: &'static str,
    entries: &'static [Entry],
    note: Option<&'static str>,
    cs: bool,
    look: bool,
}

impl Sheet {
    fn paint(self, p: &mut Painter<'_>, right: f32, prompt: f32, status: f32) -> bool {
        let (w, h) = (p.extent.0 as f32, p.extent.1 as f32);
        let x = w - 298.;
        if w <= 640.
            || x < right + 20.
            || (prompt > 0. && x < (w + prompt) * 0.5 + 16.)
            || w < status + right + 52.
        {
            return false;
        }
        let tr = |en, cs| if self.cs { cs } else { en };
        let font = Font::body(12., true);
        let col = self.entries.iter()
            .filter_map(|entry| key_pair(entry.0))
            .map(|(a, b)| key_width(a) + 4. + key_width(b))
            .fold(key_width("Left stick").max(key_width("D-pad")), f32::max);
        let width = 240. - col;
        let mut height = 33. + 41.;
        let mut budget = 1024;
        for &(button, en, cs) in self.entries {
            let text = tr(en, cs);
            let Some(n) = wrap(text, font, width, |_| {}) else {
                return false;
            };
            height += (17. * n as f32).max(18.) + 4.;
            budget += 6 * (button.len() + text.len()) + 78;
        }
        // The ferry ticket paragraph spans both columns. Measure it before
        // emitting any vertices so a rejected guide leaves the HUD intact.
        if let Some(note) = self.note {
            let Some(n) = wrap(note, font, 250., |_| {}) else { return false; };
            height += 4. + 17. * n as f32;
            budget += 6 * note.len();
        }
        let bottom = h - if status > 0. { 54. } else { 16. };
        let y = bottom - height;
        if y < 222. || p.out.len() + budget > MAX_VERTICES {
            return false;
        }
        let start = p.out.len();
        p.rect([x + 4., y + 4., 282., height], [0.; 3], 0.25);
        p.rect([x, y, 282., height], PAPER, 0.68);
        p.rect([x, y, 4., height], EDGE, 0.85);
        let title = self.title;
        let left = x + 18.;
        p.text(title, Font::chip(17.), left, y + 23., EDGE);
        let mut top = y + 33.;
        for &(button, en, cs) in self.entries {
            if let Some((a, b)) = key_pair(button) {
                let end = key(p, a, left + col - key_width(a) - 4. - key_width(b), top);
                key(p, b, end + 4., top);
            } else {
                key(p, button, left + col - key_width(button), top);
            }
            let mut baseline = top + 13.;
            wrap(tr(en, cs), font, width, |line| {
                p.text(line, font, left + col + 10., baseline, INK);
                baseline += 17.;
            });
            top = (baseline - 13.).max(top + 18.) + 4.;
        }
        if let Some(note) = self.note {
            top += 4.;
            wrap(note, font, 250., |line| {
                p.text(line, font, left, top + 13., INK);
                top += 17.;
            });
        }
        p.rect([left, top + 4., 250., 1.], INK, 0.13);
        let footer = p.out.len();
        let stick = if self.look {
            tr(" look around · ", " rozhlížení · ")
        } else {
            tr(" zoom · ", " přiblížení · ")
        };
        let end = key(p, "Right stick", left, top + 11.);
        let end = p.text(stick, font, end, top + 24., INK);
        let end = key(p, "Menu", end, top + 11.);
        let end = p.text(tr(" settings", " nastavení"), font, end, top + 24., INK);
        if end > left + 250. {
            p.out.truncate(start);
            return false;
        }
        for (i, v) in p.out[start + 18..].iter_mut().enumerate() {
            v.normal[1] *= if i + start + 18 >= footer {
                0.595
            } else {
                0.85
            };
        }
        debug_assert!(p.out.len() <= start + budget);
        true
    }
}

#[test]
fn guide_fits_both_languages_without_touching_map_or_leaving_partial_controls() {
    let mut out = Vec::with_capacity(MAX_VERTICES);
    for driving in [true, false] {
        for cs in [true, false] {
            for look in [true, false] {
                let guide = Guide {
                    driving,
                    cs,
                    look,
                    armed: true,
                };
                let mut p = Painter {
                    out: &mut out,
                    extent: (1440, 900),
                };
                assert!(guide.paint(&mut p, 265., 156., 0.));
                assert!(
                    p.out
                        .iter()
                        .all(|v| v.position[0].abs() <= 1. && v.position[1].abs() <= 1.)
                );
                p.out.clear();
                p.extent = (640, 420);
                assert!(!guide.paint(&mut p, 265., 156., 0.));
                assert!(p.out.is_empty());
            }
        }
    }
}

#[test]
fn tram_guide_uses_only_the_current_seats_bindings() {
    use TramGuide::{Driver, Passenger};
    let mut out = Vec::with_capacity(MAX_VERTICES);
    for cs in [false, true] {
        for look in [false, true] {
            for (mode, keys) in [
                (Passenger { takeover: false }, &["D-pad ↑↓", "LB", "X"][..]),
                (Passenger { takeover: true }, &["D-pad ↑↓", "LB", "X", "RB"][..]),
                (Driver, &["RT LT", "A", "Left stick", "Y", "R3", "X"][..]),
            ] {
                let sheet = mode.sheet(cs, look);
                assert!(sheet.entries.iter().map(|e| e.0).eq(keys.iter().copied()));
                assert_eq!(sheet.title, match (mode, cs) {
                    (Driver, true) => "Řízení tramvaje",
                    (Driver, false) => "Driving the tram",
                    (_, true) => "V tramvaji",
                    (_, false) => "On the tram",
                });
                out.clear();
                let mut p = Painter { out: &mut out, extent: (1280, 800) };
                assert!(mode.paint(&mut p, cs, look, 610., 0., 180.));
                assert!(!p.out.is_empty());
                assert!(p.out.iter().all(|v| {
                    let x = (v.position[0] + 1.) * 640.;
                    let y = (1. - v.position[1]) * 400.;
                    x > 610. && x <= 1280. && y >= 222. && y < 800. - 44.
                }));
                // A narrow viewport or wide fare card must leave existing vertices intact.
                let before = p.out.len();
                assert!(!mode.paint(&mut p, cs, look, 980., 0., 0.));
                p.extent = (640, 420);
                assert!(!mode.paint(&mut p, cs, look, 180., 0., 0.));
                assert_eq!(p.out.len(), before);
            }
        }
    }
}

#[test]
fn passenger_guides_fit_above_notices_and_reject_overlap_atomically() {
    use PassengerGuide::{Ferry, Funicular};
    let mut out = Vec::with_capacity(MAX_VERTICES);
    for (mode, cs, title, min_height) in [
        (Ferry, false, "On the ferry", 431),
        (Ferry, true, "Na přívozu", 415),
        (Funicular, false, "On the funicular", 410),
        (Funicular, true, "V lanovce", 394),
    ] {
        for look in [false, true] {
            let sheet = mode.sheet(cs, look);
            assert_eq!(sheet.title, title);
            assert!(sheet.entries.iter().map(|e| e.0).eq(["LB", "X"]));
            assert_eq!(sheet.note.is_some(), mode == Ferry);
            if let Some(note) = sheet.note {
                assert!(note.contains("PID"));
                assert!(Font::body(12., true).width(note) <= 250.);
            }

            // At 960px the guide starts at 662. Allow exactly 20px beside
            // the ride rows and 16px beside the centred action prompt.
            out.clear();
            let mut p = Painter { out: &mut out, extent: (960, min_height) };
            assert!(mode.paint(&mut p, cs, look, 642., 332., 180.));
            assert!(!p.out.is_empty());
            for v in p.out.iter() {
                let x = (v.position[0] + 1.) * 480.;
                let y = (1. - v.position[1]) * min_height as f32 * 0.5;
                assert!((661.99..=960.).contains(&x));
                assert!(y >= 221.99 && y < min_height as f32 - 44.);
            }

            let before = p.out.len();
            assert!(!mode.paint(&mut p, cs, look, 643., 0., 180.));
            assert!(!mode.paint(&mut p, cs, look, 642., 334., 180.));
            assert!(!mode.paint(&mut p, cs, look, 642., 0., 267.));
            p.extent.1 -= 1;
            assert!(!mode.paint(&mut p, cs, look, 642., 0., 180.));
            p.extent = (640, 640);
            assert!(!mode.paint(&mut p, cs, look, 180., 0., 0.));
            assert_eq!(p.out.len(), before);
        }
    }
}

#[test]
fn flight_guide_tracks_exit_support_and_fits_both_camera_footers() {
    use FlightGuide::{BailOut, Landed, NoExit};
    assert_eq!(key_pair("RT LT"), Some(("RT", "LT")));
    assert_eq!(key_pair("A LB"), Some(("A", "LB")));
    assert_eq!(key_pair("Left stick"), None);
    let mut out = Vec::with_capacity(MAX_VERTICES);
    for cs in [false, true] {
        for look in [false, true] {
            for mode in [Landed, NoExit, BailOut] {
                let sheet = mode.sheet(cs, look);
                assert_eq!(sheet.title, if cs { "Létání" } else { "Flying" });
                assert_eq!(sheet.look, look);
                assert!(sheet.entries[..3].iter().map(|e| e.0).eq(["RT LT", "Left stick", "A LB"]));
                let exit = sheet.entries.get(3).map(|&(button, en, cz)| {
                    assert_eq!(button, "X");
                    if cs { cz } else { en }
                });
                assert_eq!(exit, match (mode, cs) {
                    (NoExit, _) => None,
                    (Landed, true) => Some("Po přistání vystoupíš"),
                    (Landed, false) => Some("Get out after landing"),
                    (BailOut, true) => Some("Za letu vyskočíš"),
                    (BailOut, false) => Some("Jump out in flight"),
                });

                // Three or four single-line controls, with a bottom notice.
                let height = if mode == NoExit { 416 } else { 438 };
                out.clear();
                let mut p = Painter { out: &mut out, extent: (960, height) };
                assert!(mode.paint(&mut p, cs, look, 642., 332., 180.));
                assert!(!p.out.is_empty());
                for v in p.out.iter() {
                    let x = (v.position[0] + 1.) * 480.;
                    let y = (1. - v.position[1]) * height as f32 * 0.5;
                    assert!((661.99..=960.).contains(&x));
                    assert!(y >= 221.99 && y < height as f32 - 44.);
                }
                let before = p.out.len();
                assert!(!mode.paint(&mut p, cs, look, 643., 0., 180.));
                assert!(!mode.paint(&mut p, cs, look, 642., 334., 180.));
                p.extent.1 -= 1;
                assert!(!mode.paint(&mut p, cs, look, 642., 0., 180.));
                p.extent = (640, 640);
                assert!(!mode.paint(&mut p, cs, look, 180., 0., 0.));
                assert_eq!(p.out.len(), before);
            }
        }
    }
}
