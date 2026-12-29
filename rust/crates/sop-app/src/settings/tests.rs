use super::*;

const NATIVE: Supports = Supports {
    manual_quality:false,automatic_quality:false,
    tunnels:true,
    crowd_density:true,traffic_density:true,
    people_shadows:false,probe:false,
    roof_quality:false,canopy:false,light_fx:false,filtering:false,sharpness:false,antialiasing:false,textures:false,
    first_person: true,
    crash_camera: true,
    motion_blur: true,
    minimap: true,
    glow: true,
    ambient: true,
    reflections: true,
    water:false,shadows:false,materials:false,street_detail:false,
};
/// The current browser host: camera views only (no F11 panel, post or minimap).
const BROWSER: Supports = Supports {
    manual_quality:false,automatic_quality:false,
    tunnels:false,
    crowd_density:false,traffic_density:false,
    people_shadows:false,probe:false,
    roof_quality:false,canopy:false,light_fx:false,filtering:false,sharpness:false,antialiasing:false,textures:false,
    first_person: false,
    crash_camera: false,
    motion_blur: false,
    minimap: false,
    glow: false,
    ambient: false,
    reflections: false,
    water:false,shadows:false,materials:false,street_detail:false,
};

fn snap() -> Snapshot {
    Snapshot {
        tunnel_view:sop_core::source_cutaway::Mode::Normal,
        view: SourceView::Third,
        view_available: true,
        motion_blur: true,
        minimap: true,
        crash_slow_mo: false,
        graphics: Graphics::default(),
        supports: NATIVE,
        save: Save::Automatic,
    }
}
fn with(g: Graphics) -> Snapshot {
    Snapshot {
        graphics: g,
        ..snap()
    }
}
#[test]
fn cycle_enters_every_preset_and_returns_to_auto() {
    let mut current=Choice::Auto;
    for next in [Choice::Ultra,Choice::High,Choice::Medium,Choice::Low,Choice::Lowest,Choice::Auto] {
        current=next_graphics_choice(current);
        assert_eq!(current,next);
    }
}

fn select(p: &mut Panel, row: Row) {
    for _ in 0..ITEMS {
        if p.selected() == row {
            return;
        }
        assert_eq!(p.input(Key::Down, snap()), Action::Consumed);
    }
    panic!("row {row:?} unreachable on {:?}", p.page());
}
/// The panel open on a page, reached by its real rows, with one row focused.
fn at(page: Page, row: Row) -> Panel {
    let mut p = Panel::default();
    p.open();
    if page != Page::Main {
        let ready = Snapshot { supports: Supports { manual_quality: true, ..NATIVE }, ..snap() };
        let (above, door) = parent(page).unwrap();
        if above != Page::Main {
            select(&mut p, Row::Overview);
            assert_eq!(p.input(Key::Activate, ready), Action::Consumed);
        }
        if above == Page::Graphics {
            select(&mut p, Row::Graphics);
            assert_eq!(p.input(Key::Activate, ready), Action::Consumed);
        }
        select(&mut p, door);
        assert_eq!(p.input(Key::Activate, ready), Action::Consumed);
        assert_eq!(p.page(), page);
    }
    select(&mut p, row);
    p
}
fn shown(p: &mut Panel, s: Snapshot, row: Row) -> String {
    let i = p.order().iter().position(|r| *r == row).unwrap();
    p.rows(s)[FIRST_ROW + i].clone()
}
fn line(selected: bool, label: &str, value: &str, mark: &str) -> String {
    let lead = if selected { " - " } else { "   " };
    if value.is_empty() { format!("{lead}{label}{mark}") } else { format!("{lead}{label:<LABEL$}  {value}{mark}") }
}
fn note(p: &mut Panel, g: Graphics) -> String {
    p.rows(with(g))[MESSAGE_ROW].clone()
}
/// Every page is short enough and says something about each of its rows.
fn check_rows(p: &mut Panel, s: Snapshot) {
    for lang in [Lang::Cs, Lang::En] {
        p.set_language(lang);
        let editable: Vec<bool> = p.items(s).rows.iter().map(|i| i.editable).collect();
        let count = p.order().len();
        let rows = p.rows(s);
        assert_eq!(rows.len(), ROWS);
        assert!(rows.iter().all(|r| r.chars().count() <= WIDTH), "{rows:?}");
        assert!(!rows[MESSAGE_ROW].is_empty() && !rows[MESSAGE_ROW + 2].is_empty(), "{rows:?}");
        assert!(rows[2].is_empty() && rows[MESSAGE_ROW + 1].is_empty());
        for (i, line) in rows[FIRST_ROW..MESSAGE_ROW].iter().enumerate() {
            assert_eq!(line.is_empty(), i >= count, "{rows:?}");
            if i < count {
                assert_eq!(line.ends_with(" [-]"), !editable[i] || line[3..].starts_with(text(lang, "Apply")) && !line.ends_with(" [!]"), "{line}");
            }
        }
    }
}
const ALL_PAGES: [(Page, Row); 10] = [
    (Page::Main, Row::Overview), (Page::Overview, Row::Levels), (Page::Graphics, Row::ImageQuality), (Page::Quality, Row::Apply),
    (Page::Shadows, Row::SunSize), (Page::Materials, Row::MaterialLook), (Page::Roofs, Row::RoofDetail),
    (Page::Population, Row::CrowdDensity), (Page::Image, Row::Antialiasing), (Page::Effects, Row::Glow),
];
#[test]
fn graphics_mode_is_opt_in_and_apply_is_independent_of_quality() {
    let mut p = at(Page::Main, Row::Overview);
    p.expose_graphics_mode(false, false);
    p.input(Key::Activate, full());
    select(&mut p, Row::GraphicsMode);
    p.input(Key::Activate, full());
    assert_eq!(p.selected(), Row::Classic);
    select(&mut p, Row::Enhanced);
    assert_eq!(p.input(Key::Activate, full()), Action::Consumed);
    assert_eq!(p.selected(), Row::Apply);
    p.back();
    p.input(Key::Activate, full());
    assert_eq!(p.selected(), Row::Classic);
    select(&mut p, Row::Enhanced);
    p.input(Key::Activate, full());
    assert_eq!(p.input(Key::Activate, full()), Action::SaveGraphicsMode(true));
    p.expose_graphics_mode(false, true);
    assert!(shown(&mut p, full(), Row::Enhanced).contains("Next launch"));
    select(&mut p, Row::Classic);
    p.input(Key::Activate, full());
    assert_eq!(p.input(Key::Activate, full()), Action::SaveGraphicsMode(false));
}

/// A host that can apply everything.
fn full() -> Snapshot {
    Snapshot {
        supports: Supports {
            manual_quality: true, automatic_quality: true, crowd_density: true, traffic_density: true,
            roof_quality: true, canopy: true, light_fx: true, filtering: true, sharpness: true, textures: true,
            antialiasing: true, people_shadows: true, probe: true, water: true, shadows: true, materials: true,
            street_detail: true, ..NATIVE
        },
        graphics: Graphics {
            look_ready: true, street_distance: Some(2), street_distance_ready: true, street_models: Some(4),
            streaming_memory: Some(0), textures_active_half: Some(false), ..Graphics::default()
        },
        ..snap()
    }
}
fn set(change: impl FnOnce(&mut Graphics)) -> Snapshot {
    let mut s = full();
    change(&mut s.graphics);
    s
}

// ---- The level picker.

#[test]
fn a_level_is_picked_first_and_applied_once() {
    let mut p = Panel::default();
    p.open();
    assert_eq!(p.selected(), Row::Overview);
    assert_eq!(p.input(Key::Activate, full()), Action::Consumed);
    assert_eq!(p.input(Key::Activate, full()), Action::Consumed);
    assert_eq!((p.page(), p.selected()), (Page::Quality, Row::Level(Choice::Auto)), "starts on the level in use");
    // Going down four levels changes nothing until Apply.
    for level in [Choice::Ultra, Choice::High, Choice::Medium, Choice::Low] {
        assert_eq!(p.input(Key::Down, full()), Action::Consumed);
        assert_eq!(p.selected(), Row::Level(level));
        assert_eq!(p.rows(full())[MESSAGE_ROW], level_note(level), "each level says what it draws");
    }
    assert_eq!(p.input(Key::Right, full()), Action::Consumed, "arrows change nothing here");
    assert_eq!(p.input(Key::Activate, full()), Action::Consumed, "Enter picks");
    assert_eq!(p.selected(), Row::Apply, "and leads to the button");
    assert_eq!(shown(&mut p, full(), Row::Level(Choice::Low)), line(false, "Low", "Selected", " [o]"));
    assert_eq!(shown(&mut p, full(), Row::Level(Choice::Auto)), line(false, "Auto (high)", "In use", " [ ]"));
    assert_eq!(shown(&mut p, full(), Row::Apply), " - Apply Low [!]");
    assert_eq!(p.input(Key::Activate, full()), Action::Edit(Edit::ManualQuality(Choice::Low)));
    assert_eq!(p.input(Key::Activate, full()), Action::Consumed, "one press, one change");
}
#[test]
fn every_level_can_be_reached_from_every_other() {
    for from in AUTO_CHOICES {
        for to in AUTO_CHOICES {
            let s = set(|g| g.choice = from);
            let mut p = at(Page::Quality, Row::Level(to));
            p.input(Key::Activate, s);
            if from == to {
                assert_eq!(p.selected(), Row::Level(to), "the level in use needs no Apply");
                assert_eq!(shown(&mut p, s, Row::Apply), "   Apply [-]");
                select(&mut p, Row::Apply);
                assert_eq!(p.input(Key::Activate, s), Action::Consumed);
            } else {
                assert_eq!(p.input(Key::Activate, s), Action::Edit(Edit::ManualQuality(to)));
            }
        }
    }
}
#[test]
fn a_picked_level_is_forgotten_when_the_page_is_left() {
    let mut p = at(Page::Quality, Row::Level(Choice::Lowest));
    p.input(Key::Activate, full());
    // Looking at another row keeps the pick.
    p.input(Key::Up, full());
    assert!(shown(&mut p, full(), Row::Level(Choice::Lowest)).ends_with(" [o]"));
    assert!(p.back());
    assert_eq!((p.page(), p.selected()), (Page::Overview, Row::Levels));
    p.input(Key::Activate, full());
    assert!(shown(&mut p, full(), Row::Level(Choice::Auto)).ends_with(" [o]"));
    select(&mut p, Row::Apply);
    assert_eq!(p.input(Key::Activate, full()), Action::Consumed);
}
#[test]
fn a_running_change_shows_its_level_and_can_be_cancelled() {
    let mut p = at(Page::Quality, Row::Apply);
    for preparing in [false, true] {
        let s = set(|g| { g.applying = Some(Choice::Medium); g.preparing_level = preparing; g.ground_preparing = preparing; });
        assert_eq!(shown(&mut p, s, Row::Level(Choice::Medium)), line(false, "Medium", "Applying", " [-]"));
        assert_eq!(shown(&mut p, s, Row::Apply), " - Cancel [!]");
        assert_eq!(p.rows(s)[MESSAGE_ROW + 2], "ESC Cancel");
        assert_eq!(p.rows(s)[MESSAGE_ROW].contains("stays still"), preparing);
        assert_eq!(p.input(Key::Activate, s), Action::CancelLevel);
        select(&mut p, Row::Level(Choice::Low));
        assert_eq!(p.input(Key::Activate, s), Action::Consumed, "no second level meanwhile");
        select(&mut p, Row::Apply);
        check_rows(&mut p, s);
    }
    let half = set(|g| { g.applying = Some(Choice::Medium); g.preparing_level = true; g.level_progress = Some(50); });
    assert_eq!(shown(&mut p, half, Row::Level(Choice::Medium)), line(false, "Medium", "Applying 50 %", " [-]"));
    let ready = set(|g| g.choice = Choice::Medium);
    assert_eq!(shown(&mut p, ready, Row::Level(Choice::Medium)), line(true, "Medium", "In use", " [o]"));
    assert_eq!(p.selected(), Row::Level(Choice::Medium), "not left on a disabled Apply");
    let refused = set(|g| g.refused = Some(Row::Quality));
    assert_eq!(p.rows(refused)[MESSAGE_ROW], REFUSED);
    let mut p = at(Page::Overview, Row::Levels);
    assert_eq!(shown(&mut p, set(|g| g.applying = Some(Choice::Low)), Row::Levels), line(true, "Quality preset", "Applying", " [>]"));
}
#[test]
fn a_busy_scene_never_blocks_the_picker_but_a_host_without_levels_does() {
    let mut busy = full();
    busy.supports.manual_quality = false;
    busy.supports.automatic_quality = false;
    let mut p = at(Page::Quality, Row::Level(Choice::Low));
    p.input(Key::Activate, busy);
    assert_eq!(p.input(Key::Activate, busy), Action::Edit(Edit::ManualQuality(Choice::Low)));
    let mut p = Panel::default();
    p.open();
    let browser = Snapshot { supports: BROWSER, ..snap() };
    assert_eq!(p.input(Key::Activate, browser), Action::Consumed);
    assert_eq!(p.page(), Page::Overview);
    assert!(shown(&mut p, browser, Row::Levels).ends_with(" [-]"));
}
#[test]
fn slow_offer_requires_explicit_activation() {
    let mut s = snap();
    s.graphics.choice = Choice::High;
    let mut p = Panel::default();
    p.open();
    p.offer_auto();
    assert_eq!(p.page(), Page::SlowOffer);
    check_rows(&mut p, s);
    assert_eq!(p.input(Key::Activate, s), Action::Consumed);
    assert_eq!(p.page(), Page::Main);
    p.offer_auto();
    p.input(Key::Down, s);
    s.supports.automatic_quality = false;
    assert_eq!(p.input(Key::Activate, s), Action::Consumed);
    s.supports.automatic_quality = true;
    assert_eq!(p.input(Key::Activate, s), Action::Edit(Edit::ManualQuality(Choice::Auto)));
    assert_eq!(p.page(), Page::Main);
}

// ---- Moving about.

#[test]
fn closed_panel_ignores_input_and_navigation_wraps() {
    let mut p = Panel::default();
    assert_eq!(p.input(Key::Right, snap()), Action::Ignored);
    p.open();
    p.input(Key::Up, snap());
    assert_eq!(p.selected(), Row::CrashSlowMo);
    p.input(Key::Down, snap());
    for row in ORDER {
        assert_eq!(p.selected(), row, "Down visits every row in order");
        p.input(Key::Down, snap());
    }
    assert!(p.close());
    assert!(!p.close());
    p.open();
    p.input(Key::Down, snap());
    p.dismiss();
    assert!(!p.is_open());
    p.open();
    assert_eq!(p.selected(), Row::Overview, "scene replacement resets focus");
}
#[test]
fn every_page_opens_from_its_row_and_back_returns_there() {
    for (page, _) in ALL_PAGES {
        let Some((above, door)) = parent(page) else { continue };
        assert_eq!(opens(door), Some(page));
        assert!(order(above).contains(&door));
        let mut p = at(page, order(page)[0]);
        for &row in p.order() {
            assert_eq!(p.selected(), row);
            assert_ne!(row, Row::Back, "Escape and the title line lead back");
            p.input(Key::Down, full());
        }
        assert_eq!(p.selected(), order(page)[0], "wraps within the page");
        assert!(p.back());
        assert_eq!((p.page(), p.selected()), (above, door));
        // Right follows the drawn arrow, Left does nothing.
        assert_eq!(p.input(Key::Left, full()), Action::Consumed);
        assert_eq!(p.page(), above);
        assert_eq!(p.input(Key::Right, full()), Action::Consumed);
        assert_eq!(p.page(), page);
        // Closed from deep down, it opens again at the top.
        assert!(p.close());
        p.open();
        assert_eq!(p.page(), Page::Main);
        assert_eq!(p.selected(), Row::Overview);
        assert!(!p.back(), "Back from the main page closes");
        assert!(!p.is_open());
    }
}
#[test]
fn all_pages_are_readable_in_both_languages_whatever_the_host_can_do() {
    let states = [
        full(), snap(), Snapshot { supports: BROWSER, view_available: false, ..snap() },
        set(|g| g.ground_preparing = true),
        set(|g| { g.choice = Choice::Custom; g.streaming_memory = Some(4); g.population.crowd_bits = Some(10_f64.to_bits()); }),
        set(|g| { g.street_distance = None; g.street_models = None; g.samples = None; g.filtering = None; g.sharpness = None; g.probe = None; g.people_simple = None; g.textures_requested_half = None; }),
        set(|g| { g.glow_fixed = true; g.ambient_fixed = true; g.sharpness_fixed = true; g.shadows.lamp_fixed = true; g.population.crowd_fixed = true; }),
        set(|g| { g.wet = true; g.post_on = false; g.reflections = Reflections::Mirror; g.ambient = 3; g.water = false; }),
    ];
    for (page, first) in ALL_PAGES {
        for mut s in states {
            let mut p = at(page, first);
            for i in 0..ITEMS {
                s.save = [Save::Automatic, Save::Stored, Save::SessionOnly, Save::Failed][usize::from(i % 4)];
                s.graphics.refused = (i % 3 == 0).then(|| p.selected());
                check_rows(&mut p, s);
                p.input(Key::Down, s);
            }
        }
    }
}
#[test]
fn unchanged_rows_are_not_written_again() {
    let mut p = at(Page::Main, Row::Overview);
    let rows = p.rows(full()).to_vec();
    assert_eq!(rows[0], TITLE);
    assert_eq!(rows[1], "Settings save automatically");
    assert_eq!(rows[3], line(true, "Graphics options", "Auto (high)", " [>]"));
    assert_eq!(rows[4], line(false, "Camera view", "Third person", " [<] [>]"));
    assert_eq!(rows[5], line(false, "First-person view", "", " [>]"));
    assert_eq!(rows[6], line(false, "Minimap", "On", " [<] [>]"));
    assert_eq!(rows[7], line(false, "Tunnels seen from above", "Usual view", " [<] [>]"));
    assert_eq!(rows[8], line(false, "Slow motion in crashes", "Off", " [<] [>]"));
    let revision = p.revision();
    p.rows(full());
    assert_eq!(p.revision(), revision);
    p.set_language(Lang::Cs);
    let rows = p.rows(Snapshot { view: SourceView::First, ..full() }).to_vec();
    assert!(rows[3].contains("Možnosti grafiky") && rows[3].contains("Auto (vysoká)"));
    assert!(rows[4].contains("Pohled kamery") && rows[4].contains("Z první osoby"));
    assert!(rows[6].contains("Zapnuto"));
}
#[test]
fn every_shown_text_has_its_czech() {
    let pages: Vec<_> = ALL_PAGES.iter().map(|(p, _)| title(*p)).collect();
    // The same word in both languages.
    let same = ["", "Auto", "250 m", "300 m", "400 m", "500 m", "4×", "2 GiB", "3 GiB", "4 GiB", "6 GiB"];
    for en in pages.into_iter().chain(HINTS).chain(AUTO_CHOICES.map(level_note)).chain([REFUSED, TITLE]) {
        assert_ne!(text(Lang::Cs, en), en, "{en}");
    }
    for (page, _) in ALL_PAGES {
        for &row in order(page) {
            for s in [full(), snap(), set(|g| g.ground_preparing = true)] {
                let (label, value) = cell(row, s, Some(true), Some(true));
                for en in [label, value, message(row, s)] {
                    assert!(same.contains(&en) || text(Lang::Cs, en) != en, "{row:?}: {en}");
                }
            }
        }
    }
}
#[test]
fn pointer_reaches_rows_and_the_one_footer() {
    let mut p = at(Page::Effects, Row::Glow);
    assert!(p.pointer_item(FIRST_ROW).is_none(), "nothing before the rows are written");
    p.rows(full());
    let count = p.order().len();
    assert_eq!(p.pointer_item(FIRST_ROW + count - 1), Some(count - 1));
    assert_eq!(p.pointer_item(FIRST_ROW + count), None);
    assert_eq!(p.pointer_item(FIRST_ROW - 1), None);
    for row in 0..ROWS {
        assert_eq!(p.pointer_footer(row).is_some(), row == MESSAGE_ROW + 2);
    }
    assert!(p.pointer_focus(2) && !p.pointer_focus(2) && !p.pointer_focus(count));
    assert_eq!(p.selected(), Row::WetStreets);
}

// ---- Values.

#[test]
fn switches_turn_off_with_left_and_on_with_right() {
    use crate::persistence::graphics::RoofEdit;
    type Change = fn(&mut Snapshot, bool);
    type Wanted = fn(bool) -> Edit;
    let rows: [(Page, Row, Change, Wanted); 15] = [
        (Page::Main, Row::Minimap, |s, v| s.minimap = v, Edit::Minimap),
        (Page::Main, Row::CrashSlowMo, |s, v| s.crash_slow_mo = v, Edit::CrashSlowMo),
        (Page::Effects, Row::Glow, |s, v| s.graphics.glow = v, Edit::Glow),
        (Page::Effects, Row::Water, |s, v| s.graphics.water = v, Edit::Water),
        (Page::Effects, Row::MotionBlur, |s, v| s.motion_blur = v, Edit::MotionBlur),
        (Page::Materials, Row::MaterialLook, |s, v| s.graphics.materials.look = v, Edit::Look),
        (Page::Materials, Row::CloseRelief, |s, v| s.graphics.materials.close_relief = v, Edit::CloseRelief),
        (Page::Materials, Row::StreetDetail, |s, v| s.graphics.materials.street_detail = v, Edit::StreetDetail),
        (Page::Materials, Row::Above, |s, v| s.graphics.materials.above = v, Edit::Above),
        (Page::Roofs, Row::RoofDetail, |s, v| s.graphics.materials.roofs = v, |v| Edit::Roof(RoofEdit::Detail(v))),
        (Page::Roofs, Row::RoofClutter, |s, v| s.graphics.materials.clutter = v, |v| Edit::Roof(RoofEdit::Clutter(v))),
        (Page::Roofs, Row::CanopyLeaves, |s, v| s.graphics.materials.canopy = v, Edit::Canopy),
        (Page::Roofs, Row::LightBeams, |s, v| s.graphics.materials.lights = v, Edit::LightFx),
        (Page::Shadows, Row::CarProbe, |s, v| s.graphics.probe = Some(v), Edit::Probe),
        (Page::Shadows, Row::PeopleShadows, |s, v| s.graphics.people_simple = Some(v), Edit::PeopleShadows),
    ];
    for (page, row, change, wanted) in rows {
        let mut p = at(page, row);
        for now in [false, true] {
            let mut s = full();
            change(&mut s, now);
            let (same, other) = if now { (Key::Right, Key::Left) } else { (Key::Left, Key::Right) };
            assert_eq!(p.input(same, s), Action::Consumed, "{row:?} is already {now}");
            assert_eq!(p.input(other, s), Action::Edit(wanted(!now)), "{row:?}");
            assert_eq!(p.input(Key::Activate, s), Action::Edit(wanted(!now)), "{row:?}");
        }
    }
}
#[test]
fn choices_stop_at_the_ends_and_enter_goes_round() {
    use crate::persistence::graphics::ShadowEdit;
    type Change = fn(&mut Graphics, usize);
    type Wanted = fn(usize) -> Edit;
    let rows: [(Page, Row, usize, Change, Wanted); 10] = [
        (Page::Effects, Row::Ambient, 4, |g, i| g.ambient = i as u8, |i| Edit::Ambient(i as u8)),
        (Page::Effects, Row::WetStreets, 3, |g, i| g.reflections = REFLECTIONS[i], |i| Edit::Reflections(REFLECTIONS[i])),
        (Page::Image, Row::Antialiasing, 2, |g, i| g.samples = Some([0, 4][i]), |i| Edit::Samples([0, 4][i])),
        (Page::Overview, Row::Sharpness, 6, |g, i| g.sharpness = Some(i as u8), |i| Edit::Sharpness(i as u8)),
        (Page::Image, Row::TextureFiltering, 5, |g, i| g.filtering = Some(i as u8), |i| Edit::Filtering(i as u8)),
        (Page::Image, Row::TextureResolution, 2, |g, i| g.textures_requested_half = Some(i == 0), |i| Edit::Textures(i == 0)),
        (Page::Shadows, Row::SunSize, 5, |g, i| g.shadows.sun_size = SUN_SIZES[i], |i| Edit::Shadows(ShadowEdit::SunSize(SUN_SIZES[i]))),
        (Page::Shadows, Row::ShadowEdges, 3, |g, i| g.shadows.edges = i as u8, |i| Edit::Shadows(ShadowEdit::Edges { blur: if i == 0 { 1 } else { 2 }, soft: i == 2 })),
        (Page::Shadows, Row::LampLevel, 4, |g, i| g.shadows.lamp_level = i as u8, |i| Edit::Shadows(ShadowEdit::LampLevel(i as u8))),
        (Page::Shadows, Row::LampSize, 2, |g, i| g.shadows.lamp_size = [1024, 2048][i], |i| Edit::Shadows(ShadowEdit::LampSize([1024, 2048][i]))),
    ];
    for (page, row, len, change, wanted) in rows {
        let mut p = at(page, row);
        for i in 0..len {
            let s = set(|g| change(g, i));
            let step = |to: Option<usize>| to.map_or(Action::Consumed, |to| Action::Edit(wanted(to)));
            assert_eq!(p.input(Key::Left, s), step(i.checked_sub(1)), "{row:?} {i}");
            assert_eq!(p.input(Key::Right, s), step((i + 1 < len).then_some(i + 1)), "{row:?} {i}");
            assert_eq!(p.input(Key::Activate, s), step(Some((i + 1) % len)), "{row:?} {i}");
        }
    }
}
#[test]
fn camera_view_uses_source_chip_order_without_vr() {
    let mut p = at(Page::Main, Row::CameraView);
    for supports in [NATIVE, BROWSER] {
        let at = |view| Snapshot { view, supports, ..snap() };
        assert_eq!(p.input(Key::Right, at(SourceView::Third)), Action::Consumed);
        assert_eq!(p.input(Key::Left, at(SourceView::Third)), Action::Edit(Edit::View(SourceView::First)));
        assert_eq!(p.input(Key::Left, at(SourceView::First)), Action::Edit(Edit::View(SourceView::Overhead)));
        assert_eq!(p.input(Key::Left, at(SourceView::Overhead)), Action::Consumed);
        assert_eq!(p.input(Key::Activate, at(SourceView::Third)), Action::Edit(Edit::View(SourceView::Overhead)));
        assert_eq!(p.input(Key::Right, at(SourceView::Vr)), Action::Edit(Edit::View(SourceView::Third)), "an imported VR choice picks a supported view");
    }
    let held = Snapshot { view_available: false, ..snap() };
    assert_eq!(p.input(Key::Left, held), Action::Consumed);
    assert_eq!(p.rows(held)[MESSAGE_ROW], "The view can't change right now.");
    let mut p = at(Page::Main, Row::FirstPerson);
    assert_eq!(p.input(Key::Activate, snap()), Action::OpenFirstPerson);
    assert_eq!(p.input(Key::Right, snap()), Action::Consumed);
}
#[test]
fn tunnel_choices_keep_their_order_and_gate() {
    use sop_core::source_cutaway::Mode;
    let mut p = at(Page::Main, Row::Tunnels);
    assert_eq!(p.input(Key::Left, snap()), Action::Consumed);
    assert_eq!(p.input(Key::Activate, snap()), Action::Edit(Edit::Tunnels(Mode::Wide)));
    let whole = Snapshot { tunnel_view: Mode::Full, ..snap() };
    assert_eq!(p.input(Key::Right, whole), Action::Consumed);
    assert_eq!(p.input(Key::Activate, whole), Action::Edit(Edit::Tunnels(Mode::Normal)));
    assert_eq!(p.input(Key::Activate, Snapshot { supports: BROWSER, ..whole }), Action::Consumed);
}
#[test]
fn touch_and_statistics_rows_appear_without_moving_the_focus() {
    let mut p = Panel::default();
    p.open();
    assert!(!p.order().contains(&Row::TouchDrive) && !p.order().contains(&Row::Statistics));
    p.expose_statistics(false);
    select(&mut p, Row::Statistics);
    assert_eq!(p.input(Key::Activate, snap()), Action::Edit(Edit::Statistics(true)));
    p.expose_statistics(true);
    p.expose_touch_drive(false);
    assert_eq!(p.selected(), Row::Statistics, "focus follows the row");
    check_rows(&mut p, snap());
    assert_eq!(p.input(Key::Activate, snap()), Action::Edit(Edit::Statistics(false)));
    select(&mut p, Row::TouchDrive);
    assert!(shown(&mut p, snap(), Row::TouchDrive).contains("Stick and pedals"));
    assert_eq!(p.input(Key::Left, snap()), Action::Consumed);
    assert_eq!(p.input(Key::Right, snap()), Action::Edit(Edit::TouchDrive(true)));
    p.expose_touch_drive(true);
    assert!(shown(&mut p, snap(), Row::TouchDrive).contains("Stick only"));
    assert_eq!(p.input(Key::Right, snap()), Action::Consumed);
    assert_eq!(p.input(Key::Activate, snap()), Action::Edit(Edit::TouchDrive(false)));
}

// ---- Settings that rebuild streets.

#[test]
fn street_settings_wait_for_enter() {
    let cases: [(Row, usize, fn(usize) -> Edit); 2] = [
        (Row::GroundFine, GROUND_FINE_CHIPS.len(), |i| Edit::GroundFine(GROUND_FINE_CHIPS[i])),
        (Row::StreetDistance, VIEW_DISTANCE_CHIPS.len(), |i| Edit::StreetDistance(i as u8)),
    ];
    for (row, len, wanted) in cases {
        let mut p = at(Page::Materials, row);
        let s = full();
        let (now, count) = street_choice(row, s.graphics).unwrap();
        assert_eq!(count, len);
        for _ in 0..len { assert_eq!(p.input(Key::Left, s), Action::Consumed, "{row:?} only shows the value"); }
        assert_eq!(p.rows(s)[MESSAGE_ROW + 2], HINTS[2]);
        assert_eq!(p.input(Key::Activate, s), Action::Edit(wanted(0)), "one rebuild for the whole way");
        // Moving away keeps the old value.
        p.input(Key::Left, s);
        p.input(Key::Down, s);
        p.input(Key::Up, s);
        assert_eq!(p.rows(s)[MESSAGE_ROW + 2], HINTS[0]);
        // Back at the value in use there is nothing to apply.
        p.input(Key::Left, s);
        p.input(Key::Right, s);
        assert!(p.draft.is_none());
        assert_eq!(street_choice(row, s.graphics).unwrap().0, now);
        let busy = set(|g| g.ground_preparing = true);
        assert_eq!(p.input(Key::Left, busy), Action::Consumed);
        assert!(p.draft.is_none(), "no change during a rebuild");
    }
    let mut p = at(Page::Materials, Row::StreetDistance);
    for s in [set(|g| g.street_distance = None), set(|g| g.street_distance_ready = false)] {
        p.input(Key::Left, s);
        assert!(p.draft.is_none());
    }
}
#[test]
#[cfg(not(target_arch="wasm32"))]
fn detailed_models_and_memory_belong_to_the_native_game() {
    let mut p = at(Page::Materials, Row::StreetModels);
    p.input(Key::Right, full());
    assert_eq!(p.input(Key::Activate, full()), Action::Edit(Edit::StreetModels(5)));
    let mut p = at(Page::Image, Row::StreamingMemory);
    assert_eq!(p.input(Key::Activate, full()), Action::Consumed, "only Custom sets a limit");
    assert_eq!(p.rows(full())[MESSAGE_ROW], "Change an advanced quality setting first to use Custom.");
    for chip in 0..5_u8 {
        let s = set(|g| { g.choice = Choice::Custom; g.streaming_memory = Some(chip); });
        assert_eq!(p.input(Key::Activate, s), Action::Edit(Edit::StreamingMemory((chip + 1) % 5)));
    }
}

// ---- What a host cannot do.

#[test]
fn unsupported_and_busy_rows_never_invent_edits() {
    let browser = Snapshot { supports: BROWSER, ..snap() };
    let busy = set(|g| g.ground_preparing = true);
    for (page, _) in ALL_PAGES {
        for &row in order(page) {
            if row == Row::Back || opens(row).is_some() || matches!(row, Row::Level(_) | Row::Apply) { continue; }
            let mut p = at(page, row);
            for key in [Key::Left, Key::Right, Key::Activate] {
                if row != Row::CameraView {
                    assert_eq!(p.input(key, browser), Action::Consumed, "browser {row:?} {key:?}");
                }
                if page != Page::Main {
                    assert_eq!(p.input(key, busy), Action::Consumed, "busy {row:?} {key:?}");
                }
            }
        }
    }
    let mut p = at(Page::Main, Row::Minimap);
    let off = Snapshot { minimap: false, ..browser };
    assert_eq!(shown(&mut p, off, Row::Minimap), line(true, "Minimap", "Off", " [-]"), "the stored value stays visible");
}
#[test]
fn single_supported_owners_unlock_only_their_own_row() {
    let only = |change: fn(&mut Supports)| {
        let mut supports = BROWSER;
        change(&mut supports);
        Snapshot { supports, ..snap() }
    };
    for (page, row, s) in [
        (Page::Overview, Row::Sharpness, only(|s| s.sharpness = true)),
        (Page::Image, Row::TextureResolution, only(|s| s.textures = true)),
        (Page::Population, Row::CrowdDensity, only(|s| s.crowd_density = true)),
        (Page::Shadows, Row::CarProbe, only(|s| s.probe = true)),
        (Page::Materials, Row::CloseRelief, only(|s| s.materials = true)),
    ] {
        let mut p = at(page, row);
        assert!(matches!(p.input(Key::Activate, s), Action::Edit(_)), "{row:?}");
        let items = p.items(s);
        assert_eq!(items.page, page);
        for item in &items.rows[..items.row_count] {
            let same_owner = row == Row::CloseRelief && matches!(item.row, Row::Above | Row::GroundFine);
            assert_eq!(item.editable, item.row == row || same_owner || opens(item.row).is_some() && item.row != Row::Levels, "{:?}", item.row);
        }
    }
}
#[test]
fn notes_say_why_a_setting_waits() {
    let mut p = at(Page::Effects, Row::Glow);
    let g = Graphics::default();
    assert_eq!(note(&mut p, g), "Bright lamps and signs glow at night.");
    assert_eq!(note(&mut p, Graphics { glow_fixed: true, ..g }), "A launch option sets this for the current run.");
    assert_eq!(note(&mut p, Graphics { refused: Some(Row::Glow), ..g }), REFUSED);
    assert_ne!(note(&mut p, Graphics { refused: Some(Row::Ambient), ..g }), REFUSED, "another row's refusal is not this row's");
    assert!(note(&mut p, Graphics { ground_preparing: true, ..g }).starts_with("Preparing the last change."));
    select(&mut p, Row::WetStreets);
    assert!(note(&mut p, g).ends_with("when it rains."));
    assert_eq!(note(&mut p, Graphics { wet: true, ..g }), "What wet streets reflect.");
    select(&mut p, Row::Water);
    assert_eq!(note(&mut p, g), "This isn't available here yet.");
    select(&mut p, Row::MotionBlur);
    assert!(note(&mut p, Graphics { post_on: false, ..g }).starts_with("Shows only with glow"));
    let mut p = at(Page::Shadows, Row::LampLevel);
    let mut s = full();
    s.graphics.shadows.lamp_fixed = true;
    assert_eq!(p.input(Key::Activate, s), Action::Consumed);
    assert_eq!(p.rows(s)[MESSAGE_ROW], "A launch option sets this for the current run.");
    s.graphics.shadows.lamp_fixed = false;
    s.supports.shadows = false;
    assert_eq!(p.rows(s)[MESSAGE_ROW], "You can change this once the city around you has loaded.");
}
#[test]
fn car_reflections_can_be_called_off_while_they_are_prepared() {
    let mut p = at(Page::Shadows, Row::CarProbe);
    let s = set(|g| { g.probe = Some(true); g.ground_preparing = true; });
    assert_eq!(p.input(Key::Activate, s), Action::Consumed);
    let s = set(|g| { g.probe = Some(true); g.ground_preparing = true; g.probe_preparing = true; });
    assert_eq!(p.input(Key::Activate, s), Action::Edit(Edit::Probe(false)));
}

// ---- People and traffic.

#[test]
fn population_keeps_its_steps_and_a_typed_number() {
    use crate::persistence::graphics::{PopulationEdit, PopulationKind, POPULATION_CHIPS};
    let mut p = at(Page::Population, Row::CrowdDensity);
    let with = |n: f64| set(|g| g.population.crowd_bits = Some(n.to_bits()));
    let edit = |hundredths| Action::Edit(Edit::Population(PopulationEdit { kind: PopulationKind::Crowd, hundredths }));
    for (i, hundredths) in POPULATION_CHIPS.into_iter().enumerate() {
        let s = with(f64::from(hundredths) / 100.);
        if let Some(next) = POPULATION_CHIPS.get(i + 1) { assert_eq!(p.input(Key::Right, s), edit(*next)); }
    }
    let s = with(2.);
    assert_eq!(p.input(Key::Right, s), Action::Consumed);
    assert!(p.population_entry_active(), "past the last step a number can be typed");
    for (typed, hundredths) in [("0", 0), ("1.76", 180), ("100", 1000)] {
        if !p.population_entry_active() { p.input(Key::Activate, with(0.)); }
        assert!(p.population_text(typed));
        let rows = p.rows(with(0.)).to_vec();
        assert!(rows[FIRST_ROW].contains(typed) && rows[MESSAGE_ROW].contains("from 0 to 10"), "{rows:?}");
        assert_eq!(rows[MESSAGE_ROW + 2], HINTS[3]);
        assert_eq!(p.input(Key::Activate, with(0.)), edit(hundredths));
        assert!(!p.population_entry_active());
    }
    p.input(Key::Activate, with(0.));
    p.population_text("4");
    assert!(p.back(), "Escape leaves the number, not the page");
    assert!(!p.population_entry_active());
    assert_eq!(p.page(), Page::Population);
    assert_eq!(p.input(Key::Activate, Snapshot { supports: BROWSER, ..with(0.) }), Action::Consumed);
    assert!(!p.population_entry_active());
    let crowded = with(10.);
    assert!(crowded.graphics.population.restart_needed());
    assert!(p.rows(crowded)[MESSAGE_ROW].starts_with("More people need a restart."));
    check_rows(&mut p, crowded);
}
#[test]
fn accessible_items_match_the_rows() {
    for (page, first) in ALL_PAGES {
        let mut p = at(page, first);
        let items = p.items(full());
        let rows = p.rows(full()).to_vec();
        assert_eq!(items.row_count, p.order().len());
        assert_eq!(items.title, [TITLE, title(page)]);
        assert_eq!(items.message, rows[MESSAGE_ROW]);
        assert_eq!(items.hints, [rows[MESSAGE_ROW + 2].as_str(), ""]);
        for (i, item) in items.rows[..items.row_count].iter().enumerate() {
            assert!(rows[FIRST_ROW + i][3..].starts_with(item.label), "{:?}", item.row);
            assert!(rows[FIRST_ROW + i].contains(item.value));
            assert_eq!(item.selected, rows[FIRST_ROW + i].starts_with(" - "));
        }
    }
}

#[test]
fn overview_shows_real_pixels_and_only_offers_load_after_saving() {
    let mut panel = at(Page::Main, Row::Overview);
    panel.expose_graphics_mode(false, false);
    let mut state = full();
    state.graphics.fullscreen = Some(true);
    state.graphics.render_size = Some([1920,1200]);
    state.graphics.sharpness = Some(3);
    panel.input(Key::Activate, state);
    assert!(shown(&mut panel, state, Row::Sharpness).contains("75%  1920 × 1200"));
    select(&mut panel, Row::Fullscreen);
    assert_eq!(panel.input(Key::Activate, state), Action::ToggleFullscreen);
    select(&mut panel, Row::LoadPreset);
    assert_eq!(panel.input(Key::Activate, state), Action::Consumed);
    select(&mut panel, Row::SavePreset);
    assert_eq!(panel.input(Key::Activate, state), Action::SavePreset);
    state.graphics.has_preset = true;
    select(&mut panel, Row::LoadPreset);
    assert_eq!(panel.input(Key::Activate, state), Action::LoadPreset);
    assert!(!QUALITY_ORDER.contains(&Row::Level(Choice::Custom)));
    assert_eq!(next_graphics_choice(Choice::Custom),Choice::Auto);
}

#[test]
fn neural_controls_are_opt_in_and_keep_faces_strong() {
    let mut p = at(Page::Image, Row::Antialiasing);
    assert!(!p.listed().contains(&Row::Neural));
    let mut n = Neural { preset: Some(2), strengths: [100; 4] };
    p.expose_neural(n);
    select(&mut p, Row::Neural);
    assert_eq!(p.input(Key::Activate, snap()), Action::Consumed);
    assert_eq!(p.page(), Page::Neural);
    for mode in [Some(1), None, Some(2)] {
        n.preset = mode;
        assert_eq!(p.input(Key::Activate, snap()), Action::Neural(n));
        p.expose_neural(n);
    }
    select(&mut p, Row::NrProfile);
    for _ in 0..4 {
        let Action::Neural(next) = p.input(Key::Activate, snap()) else { panic!() };
        assert_eq!(next.strengths[3], 100);
        assert!(next.valid());
        p.expose_neural(next);
    }
    select(&mut p, Row::NrTone);
    n.strengths[2] = 95;
    assert_eq!(p.input(Key::Left, snap()), Action::Neural(n));
    p.expose_neural(n);
    assert_eq!(n.value(Row::NrProfile), "Custom");
    for lang in [Lang::Cs, Lang::En] {
        p.set_language(lang);
        p.rows(snap());
    }
    select(&mut p, Row::NrReset);
    n.strengths = [100; 4];
    assert_eq!(p.input(Key::Activate, snap()), Action::Neural(n));
    assert!(!Neural { strengths: [255; 4], ..n }.valid());
}
