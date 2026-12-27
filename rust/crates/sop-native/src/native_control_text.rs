//! Read only authored controls. Confirmation messages and user text are not controls.
use super::Panel;

pub(crate) fn control(panel: Panel, rows: &[String]) -> Option<&str> {
    let range = match panel {
        Panel::Audio => 3..11,
        Panel::Camera => 3..6,
        Panel::Settings => 3..12,
        Panel::Pause => 4..14,
        Panel::Start if rows.len() == 22 => 6..17,
        _ => return None,
    };
    rows.get(range)?.iter().find_map(|r| r.strip_prefix(" - "))
}

pub(crate) fn describe(panel: Panel, rows: &[String], focused: &str, out: &mut String) {
    let (value, mark) = sop_render::split_menu_mark(focused);
    for word in value.split_whitespace() {
        if !out.is_empty() {
            out.push(' ');
        }
        out.push_str(word);
    }
    let cs = rows
        .first()
        .is_some_and(|s| ["Nastavení", "KAMERA Z", "Hra ", "POČASÍ"].iter().any(|p| s.starts_with(p)));
    let role = match panel {
        Panel::Audio if value.ends_with('%') => {
            ("Slider 0 to 200%, step 5%", "Posuvník 0 až 200 %, krok 5 %")
        }
        Panel::Audio
            if [" ON", " OFF", " Zapnuto", " Vypnuto"]
                .iter()
                .any(|end| value.ends_with(end)) =>
        {
            ("Switch", "Přepínač")
        }
        Panel::Camera if value.ends_with('%') => (
            "Slider 25 to 200%, step 5%",
            "Posuvník 25 až 200 %, krok 5 %",
        ),
        Panel::Camera if value.ends_with("degrees") || value.ends_with("stupňů") => {
            ("Slider 45 to 80 degrees", "Posuvník 45 až 80 stupňů")
        }
        Panel::Camera | Panel::Audio => ("Selection", "Výběr"),
        _ if mark == sop_render::MenuMark::Adjust
            && ["On", "Off", "Zapnuto", "Vypnuto"].iter().any(|v| value.ends_with(&format!("  {v}"))) => ("Switch", "Přepínač"),
        _ if mark == sop_render::MenuMark::Adjust => ("Selection", "Výběr"),
        _ if mark == sop_render::MenuMark::Disabled => ("Unavailable", "Nedostupné"),
        _ if mark == sop_render::MenuMark::Radio(true) && !value.contains("  ") => ("Selected", "Vybráno"),
        _ => return,
    };
    out.push_str(". ");
    out.push_str(if cs { role.1 } else { role.0 });
}

#[test]
fn only_controls_have_roles() {
    let mut rows = vec![String::new(); 10];
    rows[0] = "FIRST PERSON CAMERA - GAME PAUSED".into();
    rows[1] = " - Fake".into();
    assert_eq!(control(Panel::Camera, &rows), None);
    rows[3] = " - Field of view      55 degrees [<] [>]".into();
    let mut text = String::new();
    describe(
        Panel::Camera,
        &rows,
        control(Panel::Camera, &rows).unwrap(),
        &mut text,
    );
    assert_eq!(text, "Field of view 55 degrees. Slider 45 to 80 degrees");
    for (line, spoken) in [
        ("Minimap                                   On [<] [>]", "Minimap On. Switch"),
        ("Difficulty  Normal [<] [>]", "Difficulty Normal. Selection"),
        ("Save game [-]", "Save game. Unavailable"),
        ("Weather  Changing [>]", "Weather Changing"),
        ("Low  Selected [o]", "Low Selected"),
    ] {
        text.clear();
        describe(Panel::Pause, &[], line, &mut text);
        assert_eq!(text, spoken);
    }
}
