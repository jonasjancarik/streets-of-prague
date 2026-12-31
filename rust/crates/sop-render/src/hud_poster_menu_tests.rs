use super::*;
use super::super::{HudLayout, State, board::Board};

const SIZES: [(u32, u32); 9] = [
    (360, 640), (480, 800), (800, 450), (960, 600), (960, 640), (1280, 720), (1920, 1080), (2560, 1080), (3840, 2160),
];

/// The rows sop_app::start writes, with one item open or none.
fn page(which: Page, saved: bool, cs: bool, open: Option<(usize, usize, usize)>, focus: usize) -> Vec<String> {
    let t = |en: &str, cz: &str| if cs { cz.to_owned() } else { en.to_owned() };
    let row = |label: String, value: String| format!("   {label:<13} {value}");
    let mut rows = vec![String::new(); 22];
    rows[0] = t("Streets of Prague", "Ulice Prahy");
    let mut items = match which {
        Page::Home => {
            rows[1] = t("How do you want to play?", "Jak chcete hrát?");
            let mut items = vec![
                row(t("Free roam", "Volná hra"), t("Go anywhere, on foot or by car", "Kamkoli, pěšky i autem")),
                row(t("Missions", "Mise"), t("Drive tram 9 across the city", "Projeďte Prahu s tramvají 9")),
                row(t("Graphics", "Grafika"), t("Auto (high)", "Auto vysoká")),
                t("   Sound on", "   Zvuk zapnutý"),
                row(t("Language", "Jazyk"), t("Čeština", "English")),
                t("   Quit", "   Ukončit hru"),
            ];
            if saved {
                rows[2] = t("Saved game", "Uložená hra");
                rows[3] = "Malostranské náměstí".into();
                rows[4] = t("21:30 - 10,167 Kč - 2 h ago", "21:30 - 10 167 Kč - před 2 h");
                items.insert(0, t("   Continue", "   Pokračovat"));
            }
            items
        }
        Page::Roam => {
            rows[1] = t("Free roam", "Volná hra");
            vec![
                t("   Start new game", "   Začít novou hru"),
                row(t("Camera", "Kamera"), t("Third person", "Z třetí osoby")),
                if cs { format!("{:<16}{:<16}{:<16}", " Shora", "[Z třetí osoby]", " Z první osoby") }
                    else { format!("{:<16}{:<16}{:<16}", " From above", "[Third person]", " First person") },
                row(t("Place", "Místo"), t("Random street", "Náhodná ulice")),
                row(t("Time", "Čas"), t("Now 14:05", "Teď 14:05")),
                row(t("Season", "Roční období"), t("Winter", "Zima")),
                row(t("Weather", "Počasí"), t("Live: Cloudy", "Aktuálně: Oblačno")),
                row(t("Character", "Postava"), t("Black jacket over a hoodie", "Černá bunda přes mikinu")),
                t("   Back", "   Zpět"),
            ]
        }
        Page::Missions => {
            rows[1] = t("Missions", "Mise");
            rows[2] = t("Line 9   15T    38 stops    55 min", "Linka 9   15T    38 zastavení    55 min");
            rows[3] = "Sídliště Řepy C  -  Spojovací B".into();
            rows[4] = t("Serve every stop and hand over at the terminus.", "Obsluž zastávky a na konečné předej vůz.");
            vec![
                t("   Take the cab", "   Převzít řízení"),
                row(t("Direction", "Směr"), "Spojovací".into()),
                row(t("Departure", "Odjezd"), "08:05".into()),
                row(t("Season", "Roční období"), t("Winter", "Zima")),
                row(t("Weather", "Počasí"), t("Clear", "Jasno")),
                t("   Back", "   Zpět"),
            ]
        }
    };
    items[focus].replace_range(..3, " - ");
    if let Some((parent, count, columns)) = open {
        let cells = 48 / columns;
        for line in 0..count.div_ceil(columns) {
            let mut s = String::new();
            for n in line * columns..count.min((line + 1) * columns) {
                s += &format!("{:<cells$}", if n == 0 { t("[Now 14:05]", "[Aktuálně]") } else { t(" Rain", " Déšť") });
            }
            items.insert(parent + 1 + line, s);
        }
    }
    for (dest, item) in rows[FIRST..].iter_mut().zip(items) {
        *dest = item;
    }
    rows[19] = t("UP DOWN SELECT - LEFT RIGHT CHANGE", "NAHORU DOLŮ VÝBĚR - VLEVO VPRAVO ZMĚNA");
    rows[20] = t("ENTER CHOOSE - ESC BACK", "ENTER POTVRDIT - ESC ZPĚT");
    rows[21] = t("L ČEŠTINA  N NEWSLETTER  G GITHUB", "L ENGLISH  N NOVINKY  G GITHUB");
    rows
}
/// Every page, with each of its settings closed and open.
fn pages(cs: bool) -> Vec<(String, Page, Vec<String>)> {
    let mut out = Vec::new();
    for (name, which, saved, opens) in [
        ("home", Page::Home, false, vec![(2, 6, 3)]),
        ("saved", Page::Home, true, vec![(3, 6, 3)]),
        ("roam", Page::Roam, false, vec![(3, 3, 1), (4, 5, 2), (5, 4, 2), (6, 7, 3), (7, 2, 1)]),
        ("missions", Page::Missions, false, vec![(1, 2, 2), (2, 9, 3), (4, 7, 3)]),
    ] {
        out.push((name.into(), which, page(which, saved, cs, None, 0)));
        out.push((format!("{name}-row"), which, page(which, saved, cs, None, 1)));
        for open in opens {
            out.push((format!("{name}-{}", open.0), which, page(which, saved, cs, Some(open), open.0)));
        }
    }
    out
}
fn drawn(rows: &[String], w: u32, h: u32, cs: bool) -> (State, HudLayout, Menu) {
    let mut state = State::new();
    state.update_start(rows, w, h, cs, [1.; 3]).unwrap();
    let layout = state.layout().unwrap();
    let Some(Board::Start(menu)) = layout.board else { panic!("no poster at {w}x{h}: {}", rows[1]) };
    (state, layout, menu)
}

#[test]
fn every_row_and_card_answers_its_own_click_on_every_page() {
    for cs in [false, true] {
        for (name, which, rows) in pages(cs) {
            for (w, h) in SIZES {
                let (_, layout, menu) = drawn(&rows, w, h, cs);
                assert_eq!(menu.page(), which);
                let mut last = 0_f64;
                for i in FIRST..menu.end() {
                    let at = format!("{name} {w}x{h} row {i}");
                    let [l, t, r, b] = layout.row_rect(i).unwrap();
                    assert!(l >= 0. && t >= 0. && r <= f64::from(w) && b <= f64::from(h), "{at}");
                    if let Some(block) = menu.block(i) {
                        let cells = block.cells();
                        for col in 0..rows[i].chars().count() / cells {
                            let [l, t, r, b] = layout.span_rect(i, col * cells, (col + 1) * cells).unwrap();
                            assert!(r <= f64::from(w) && b <= f64::from(h), "{at}");
                            assert_eq!(layout.cell_at((l + r) * 0.5, (t + b) * 0.5), Some((i, col * cells)), "{at}");
                        }
                        if menu.camera.contains(i) && menu.cards().is_some() {
                            continue;
                        }
                    } else {
                        assert_eq!(layout.cell_at((l + r) * 0.5, (t + b) * 0.5), Some((i, 3)), "{at}");
                    }
                    // Only the small buttons share a line.
                    if !matches!(menu.role(i), Some(Role::Tool(n)) if n > 0) {
                        assert!(t >= last - 0.01, "{at} overlaps");
                    }
                    last = b;
                }
                assert!(layout.row_rect(19).unwrap()[1] >= last - 0.01, "{name} {w}x{h} shortcuts");
                let [l, t, r, b] = layout.span_rect(21, 0, 1).unwrap();
                assert_eq!(layout.cell_at((l + r) * 0.5, (t + b) * 0.5), Some((21, 0)));
            }
        }
    }
}

#[test]
fn camera_cards_stand_beside_the_menu_and_an_upright_window_lists_them() {
    let rows = page(Page::Roam, false, false, None, 0);
    for (w, h) in SIZES {
        let (_, _, menu) = drawn(&rows, w, h, false);
        let cards = menu.cards();
        assert_eq!(cards.is_some(), w as f32 > 0.8 * h as f32, "{w}x{h}");
        let Some(cards) = cards else { continue };
        for (i, card) in cards.iter().enumerate() {
            let [l, t, r, b] = card.rect;
            let shift = card.lean * (b - t) * 0.5;
            assert!(r + shift <= w as f32 && t > 0. && b < h as f32);
            // No row of settings reaches under a card.
            assert!(l + shift > menu.right(t) && l - shift > menu.right(b), "{w}x{h}");
            if i > 0 {
                assert!(cards[i - 1].rect[2] < l);
            }
            // The slanted corners belong to the card, the space beside them doesn't.
            assert!(card.contains(f64::from(l + shift + 3.), f64::from(t + 2.)));
            assert!(!card.contains(f64::from(l + 1.), f64::from(t + 2.)));
        }
    }
}

#[test]
fn the_timetable_belongs_to_missions_and_never_moves_a_row() {
    use sop_core::trams::line9::{Departure, Direction};
    let rows = page(Page::Missions, false, false, None, 0);
    for (w, h, shown) in [(1280, 800, true), (400, 820, false), (960, 600, true)] {
        let (mut state, before, _) = drawn(&rows, w, h, false);
        let count = state.vertices().len();
        state.start_duty(Some(Departure { direction: Direction::ToSpojovaci, minute: 485 }));
        assert!(state.update_start(&rows, w, h, false, [1.; 3]).unwrap());
        assert_eq!(state.vertices().len() > count + 2_000, shown);
        assert_eq!(state.layout().unwrap().row_rect(FIRST), before.row_rect(FIRST));
        assert!(!state.update_start(&rows, w, h, false, [1.; 3]).unwrap());
        assert!(state.vertices().len() < super::super::MAX_VERTICES);
    }
}

#[test]
fn a_page_slides_in_once_and_then_the_picture_is_kept() {
    let mut state = State::new();
    state.slide_menus(true);
    let rows = page(Page::Home, true, false, None, 0);
    state.update_start(&rows, 1280, 720, false, [1.; 3]).unwrap();
    assert!(state.sliding());
    let left = |s: &State| s.vertices().iter().map(|v| v.position[0]).fold(f32::MAX, f32::min);
    assert!(left(&state) < -1.5, "plates start outside the window");
    // Pointer hits use the final places from the first frame.
    let hits = state.layout().unwrap().row_rect(FIRST);
    std::thread::sleep(std::time::Duration::from_millis(450));
    assert!(state.update_start(&rows, 1280, 720, false, [1.; 3]).unwrap());
    assert!(!state.sliding());
    assert_eq!(state.layout().unwrap().row_rect(FIRST), hits);
    assert!(!state.update_start(&rows, 1280, 720, false, [1.; 3]).unwrap());
    // Moving the focus is instant. Another page has its own entrance.
    let rows = page(Page::Home, true, false, None, 1);
    state.update_start(&rows, 1280, 720, false, [1.; 3]).unwrap();
    assert!(!state.sliding());
    state.update_start(&page(Page::Roam, false, false, None, 0), 1280, 720, false, [1.; 3]).unwrap();
    assert!(state.sliding());
}

/// Pictures for a person to look at: SOP_MENU_PICTURES=folder cargo test
/// -p sop-render start_page_pictures -- --ignored
/// SOP_NATIVE_PUBLIC adds the camera pictures.
#[test]
#[ignore = "writes pictures"]
fn start_page_pictures() {
    let folder = std::path::PathBuf::from(std::env::var("SOP_MENU_PICTURES").expect("a folder"));
    let cameras = std::env::var_os("SOP_NATIVE_PUBLIC").map(|root| {
        ["above", "third", "first"].map(|name| {
            let path = std::path::Path::new(&root).join(format!("start/camera-{name}.webp"));
            image::load_from_memory(&std::fs::read(path).unwrap()).unwrap().to_rgb8()
        })
    });
    let linear = |v: u8| {
        let v = f32::from(v) / 255.;
        if v <= 0.04045 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) }
    };
    for cs in [false, true] {
        for (name, _, rows) in pages(cs) {
            for (w, h) in [(1280, 720), (1920, 1080), (960, 600), (400, 820)] {
                if cs != (w == 1920) && w != 1280 {
                    continue;
                }
                let (state, _, menu) = drawn(&rows, w, h, cs);
                let mut picture = vec![[0.0_f32; 3]; (w * h) as usize];
                for (i, pixel) in picture.iter_mut().enumerate() {
                    let (x, y) = ((i as u32 % w) as f32, (i as u32 / w) as f32);
                    // The wedge, the red footer and a plain sky of the poster.
                    let dark = menu.edge(y).map_or(y < (0.76 - 0.16 * x / w as f32) * h as f32, |edge| x < edge);
                    let red = y > (0.78 - 0.07 * (x / w as f32 - 0.5) * w as f32 / h as f32) * h as f32;
                    *pixel = if dark { PAPER } else if red { RED } else { [0.22, 0.33, 0.45] };
                }
                if let (Some(cards), Some(cameras)) = (menu.cards(), &cameras) {
                    for (i, (card, source)) in cards.iter().zip(cameras).enumerate() {
                        let [l, t, r, b] = card.rect;
                        let shift = card.lean * (b - t);
                        let (l, r) = (l - shift * 0.5, r + shift * 0.5);
                        let scale = ((r - l) / 600.).max((b - t) / 1000.);
                        for y in t as u32..b as u32 {
                            for x in l as u32..(r as u32).min(w) {
                                if !card.contains(f64::from(x), f64::from(y)) {
                                    continue;
                                }
                                let u = 300. + (x as f32 - (l + r) * 0.5) / scale;
                                let v = 500. + (y as f32 - (t + b) * 0.5) / scale;
                                let c = source.get_pixel((u as u32).min(599), (v as u32).min(999)).0.map(linear);
                                let grey = 0.2 * c[0] + 0.7 * c[1] + 0.1 * c[2];
                                picture[(y * w + x) as usize] =
                                    c.map(|v| if i == menu.chosen { v } else { 0.3 * (0.65 * grey + 0.35 * v) });
                            }
                        }
                    }
                }
                super::super::typeface::rasterise(state.vertices(), w, h, &mut picture);
                let bytes = picture.iter().flatten().map(|v| {
                    let v = v.clamp(0., 1.);
                    ((if v <= 0.0031308 { v * 12.92 } else { 1.055 * v.powf(1. / 2.4) - 0.055 }) * 255.).round() as u8
                }).collect::<Vec<_>>();
                let lang = if cs { "cs" } else { "en" };
                image::save_buffer(folder.join(format!("start-{name}-{lang}-{w}.png")), &bytes, w, h, image::ColorType::Rgb8).unwrap();
            }
        }
    }
}
