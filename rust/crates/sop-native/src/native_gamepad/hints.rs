//! Retained hint adaptation; never rewrite names, story text or saved data.
#[derive(Default)]
pub struct Hints {
    source: Vec<String>,
    mapped: Vec<String>,
    panel_start: Option<usize>,
}
// These panels have fixed control labels, unlike gameplay hints. In Czech,
// "S" in "VOLBA SE UKLÁDÁ S HROU" is a preposition, never the brake key.
fn panel_hint(source: &str, out: &mut String) {
    out.clear();
    let text = match source {
        "UP DOWN SELECT - LEFT RIGHT CHANGE" => "DPAD/LS UP DOWN SELECT - LEFT RIGHT CHANGE",
        "NAHORU DOLŮ VÝBĚR - VLEVO VPRAVO ZMĚNA" => {
            "DPAD/LS NAHORU DOLŮ VÝBĚR - VLEVO VPRAVO ZMĚNA"
        }
        "UP DOWN SELECT - ENTER CHOOSE" => "DPAD/LS SELECT - A CHOOSE",
        "ŠIPKY VÝBĚR - ENTER ZVOLIT" => "DPAD/LS VÝBĚR - A ZVOLIT",
        "UP DOWN SELECT - ENTER CHOOSE | F1 HELP" => "DPAD/LS SELECT - A CHOOSE | F1 HELP",
        "NAHORU DOLŮ VÝBĚR - ENTER POTVRDIT | F1 NÁPOVĚDA" => {
            "DPAD/LS VÝBĚR - A POTVRDIT | F1 NÁPOVĚDA"
        }
        "ENTER TOGGLE - F10 OR ESC CLOSE" => "A TOGGLE - B CLOSE",
        "ENTER PŘEPNOUT - F10 NEBO ESC ZAVŘÍT" => "A PŘEPNOUT - B ZAVŘÍT",
        "F11 OR ESC CLOSE" => "B CLOSE",
        "F11 NEBO ESC ZAVŘÍT" => "B ZAVŘÍT",
        "Enter importovat - Esc zrušit" => "A importovat - B zrušit",
        "Esc zrušit" => "B zrušit",
        "Enter nebo Esc zpět" => "A nebo B zpět",
        _ => source,
    };
    for (i, word) in text.split(' ').enumerate() {
        if i != 0 {
            out.push(' ');
        }
        out.push_str(match word {
            "ENTER" => "A",
            "ESC" => "B",
            "F11" if text.ends_with(" F11") => "A",
            _ => word,
        });
    }
}
fn control_row(row: &str) -> bool {
    [
        "WASD ", "W/S ", "A/D ", "E ", "J ", "Q ", "P ", "M ", "UP DOWN ", "ARROWS ", "ENTER ",
        "ESC ", "SHIFT ",
    ]
    .iter()
    .any(|prefix| row.starts_with(prefix))
        || row.contains(" - ENTER ")
}
fn label(token: &str) -> &str {
    match token {
        "WASD" => "LS",
        "W" => "RT",
        "S" => "LT",
        "E" => "X",
        "SPACE" | "Space" | "ENTER" => "A",
        "SHIFT" | "Shift" => "LB",
        "Q" => "Y",
        "F" => "RB",
        "X" => "R3",
        "T" => "VIEW",
        "J" => "DPAD>",
        "R" => "L3",
        "P" => "MENU",
        "ESC" | "Esc" => "B",
        "ARROWS" => "DPAD/LS",
        _ => token,
    }
}
fn adapt(source: &str, out: &mut String) {
    out.clear();
    if !control_row(source) {
        out.push_str(source);
        return;
    }
    // Native keyboard R resets on foot; Source pad L3 only changes radio.
    let source = source
        .strip_suffix("   R RESET")
        .or_else(|| source.strip_suffix("   R OBNOVIT"))
        .unwrap_or(source);
    let source = source.replace("A/D", "LS");
    let enter_key = source.starts_with("ENTER ")
        || source.starts_with("ARROWS ")
        || source.starts_with("UP DOWN ")
        || source.contains(" - ENTER ");
    let mut at = 0;
    for (i, c) in source.char_indices() {
        if !c.is_alphanumeric() {
            if at < i {
                let word = &source[at..i];
                out.push_str(if word == "ENTER" && !enter_key {
                    word
                } else {
                    label(word)
                });
            }
            out.push(c);
            at = i + c.len_utf8();
        }
    }
    if at < source.len() {
        let word = &source[at..];
        out.push_str(if word == "ENTER" && !enter_key {
            word
        } else {
            label(word)
        });
    }
}
impl Hints {
    pub fn rows<'a>(&'a mut self, source: &'a [String], using: bool) -> &'a [String] {
        self.render(source, using, None)
    }
    /// Only control rows may change. In particular import previews can
    /// contain arbitrary place names and must not go through the key mapper.
    pub fn panel<'a>(
        &'a mut self,
        source: &'a [String],
        using: bool,
        first: usize,
    ) -> &'a [String] {
        self.render(source, using, Some(first))
    }
    fn render<'a>(
        &'a mut self,
        source: &'a [String],
        using: bool,
        panel_start: Option<usize>,
    ) -> &'a [String] {
        if !using || source.len() > 32 || source.iter().any(|s| s.len() > 512) {
            return source;
        }
        if self.source != source || self.panel_start != panel_start {
            self.panel_start = panel_start;
            self.source.resize_with(source.len(), String::new);
            self.mapped.resize_with(source.len(), String::new);
            for (index, ((stored, mapped), source)) in self
                .source
                .iter_mut()
                .zip(&mut self.mapped)
                .zip(source)
                .enumerate()
            {
                stored.clear();
                stored.push_str(source);
                match panel_start {
                    Some(first) if index >= first => panel_hint(source, mapped),
                    Some(_) => mapped.clone_from(source),
                    None => adapt(source, mapped),
                }
            }
        }
        &self.mapped
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn localized_panel_controls_preserve_text_and_switch_cached_context() {
        let rows = vec![
            "E ENTER VEHICLE".into(),
            "ESC ZPĚT - VOLBA SE UKLÁDÁ S HROU".into(),
            "Enter importovat - Esc zrušit".into(),
            "   Ovládání z první osoby    F11".into(),
            "LEFT LEVELS - ENTER SHADOWS - RIGHT SURFACES".into(),
        ];
        let mut h = Hints::default();
        assert_eq!(h.rows(&rows, true)[0], "X ENTER VEHICLE");
        let panel = h.panel(&rows, true, 1);
        assert_eq!(panel[0], rows[0]);
        assert_eq!(panel[1], "B ZPĚT - VOLBA SE UKLÁDÁ S HROU");
        assert_eq!(panel[2], "A importovat - B zrušit");
        assert_eq!(panel[3], "   Ovládání z první osoby    A");
        assert_eq!(panel[4], "LEFT LEVELS - A SHADOWS - RIGHT SURFACES");
        let ptr = panel[1].as_ptr();
        assert_eq!(h.panel(&rows, true, 1)[1].as_ptr(), ptr);
        assert_eq!(h.panel(&rows, true, 2)[1], rows[1]);
        assert_eq!(h.panel(&rows, false, 1), rows);
        assert_eq!(h.rows(&rows, true)[0], "X ENTER VEHICLE");
    }
    #[test]
    fn hints_keep_actual_names_story_and_retain_unchanged_storage() {
        let rows = vec![
            "E  take parcel".into(),
            "MEET S AT E".into(),
            "J  give up".into(),
            "ARROWS SELECT - ENTER OPEN - ESC BACK".into(),
        ];
        let mut h = Hints::default();
        let mapped = h.rows(&rows, true);
        assert_eq!(mapped[0], "X  take parcel");
        assert_eq!(mapped[1], rows[1]);
        assert_eq!(mapped[2], "DPAD>  give up");
        assert_eq!(mapped[3], "DPAD/LS SELECT - A OPEN - B BACK");
        let pointer = mapped[0].as_ptr();
        assert_eq!(h.rows(&rows, true)[0].as_ptr(), pointer);
        assert_eq!(h.rows(&rows, false), rows);
        let mut out = String::new();
        adapt("E ENTER VEHICLE   P PAUSE   R RESET", &mut out);
        assert_eq!(out, "X ENTER VEHICLE   MENU PAUSE");
        adapt("E NASTOUPIT   P PAUZA   R OBNOVIT", &mut out);
        assert_eq!(out, "X NASTOUPIT   MENU PAUZA");
        adapt("WASD CHŮZE   SHIFT BĚH   SPACE SKOK", &mut out);
        assert_eq!(out, "LS CHŮZE   LB BĚH   A SKOK");
    }
}
