//! Retained hint adaptation; never rewrite names, story text or saved data.
#[derive(Default)]
pub struct Hints {
    source: Vec<String>,
    mapped: Vec<String>,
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
        if !using || source.len() > 32 || source.iter().any(|s| s.len() > 512) {
            return source;
        }
        if self.source != source {
            self.source.resize_with(source.len(), String::new);
            self.mapped.resize_with(source.len(), String::new);
            for ((stored, mapped), source) in
                self.source.iter_mut().zip(&mut self.mapped).zip(source)
            {
                stored.clear();
                stored.push_str(source);
                adapt(source, mapped);
            }
        }
        &self.mapped
    }
}
#[cfg(test)]
mod tests {
    use super::*;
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
