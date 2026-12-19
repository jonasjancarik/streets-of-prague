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

fn key_width(text: &str) -> f32 {
    let extra = if text == "D-pad" { 13. } else { 0. };
    12. + (Font::body(11., true).width(text) + extra).ceil().max(11.)
}

fn key(p: &mut Painter<'_>, text: &str, x: f32, y: f32) -> f32 {
    let w = key_width(text);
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
    if text == "D-pad" {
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
        let col = key_width("Left stick")
            .max(key_width("D-pad"))
            .max(if self.driving {
                key_width("RT") + 4. + key_width("LT")
            } else {
                0.
            });
        let width = 240. - col;
        let mut height = 33. + 41.;
        let mut budget = 1024;
        for &(button, en, cs) in self.entries() {
            let text = tr(en, cs);
            let Some(n) = wrap(text, font, width, |_| {}) else {
                return false;
            };
            height += (17. * n as f32).max(18.) + 4.;
            budget += 6 * (button.len() + text.len()) + 78;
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
        let title = if self.driving {
            tr("Driving", "Řízení")
        } else {
            tr("On foot", "Pěšky")
        };
        let left = x + 18.;
        p.text(title, Font::chip(17.), left, y + 23., EDGE);
        let mut top = y + 33.;
        for &(button, en, cs) in self.entries() {
            if button == "RT LT" {
                let end = key(
                    p,
                    "RT",
                    left + col - key_width("RT") - 4. - key_width("LT"),
                    top,
                );
                key(p, "LT", end + 4., top);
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
