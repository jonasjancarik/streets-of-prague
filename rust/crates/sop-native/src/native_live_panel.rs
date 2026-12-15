//! Changes in the localized, published picture. Only inspect marker columns
//! in authored control rows. Free text (queries, imports, names) is content.
use crate::native_pointer::Panel;

#[derive(Default)]
pub(super) struct Reader {
    owner: Option<(Panel, bool)>,
    previous: Vec<String>,
    message: String,
}

impl Reader {
    pub fn reset(&mut self) {
        self.owner = None;
    }
    pub fn update(&mut self, panel: Panel, dialog: bool, rows: &[String]) -> Option<&str> {
        let owner = (panel, dialog);
        let fresh = self.owner != Some(owner);
        self.owner = Some(owner);
        self.message.clear();
        let mut slot = 0;
        let mut add = |value: &str| {
            let value = value.trim();
            if slot >= self.previous.len() {
                self.previous.push(String::new());
            }
            let old = &mut self.previous[slot];
            slot += 1;
            if fresh || old != value {
                value.clone_into(old);
                if !value.is_empty() {
                    if !self.message.is_empty() {
                        self.message.push_str(". ");
                    }
                    self.message.push_str(value);
                }
            }
        };
        let row = |i: usize| rows.get(i).map_or("", String::as_str);
        let focused = |mut range: std::ops::Range<usize>| {
            range.find_map(|i| row(i).strip_prefix(" - ")).unwrap_or("")
        };
        if dialog || matches!(panel, Panel::Help | Panel::Transfer) {
            // A new speaker or page can have some lines identical to the last.
            // Read the complete message once, including any closing actions.
            if !fresh
                && self.previous.len() == rows.len()
                && self.previous.iter().zip(rows).all(|(a, b)| a == b.trim())
            {
                return None;
            }
            self.previous.clear();
            self.previous
                .extend(rows.iter().map(|r| r.trim().to_owned()));
            for line in &self.previous {
                if !line.is_empty() {
                    self.message.push_str(line);
                    self.message.push(' ');
                }
            }
        } else {
            match panel {
                Panel::Start if rows.len() == 6 => {
                    add(row(0));
                    add(row(1));
                    add(focused(3..4));
                    add(row(4));
                    add(row(5));
                }
                Panel::Start => {
                    add(row(0));
                    add(focused(6..17));
                    for i in [3, 4, 17, 18, 19, 20, 21] {
                        add(row(i));
                    }
                }
                Panel::Pause => {
                    add(row(0));
                    add(focused(4..13));
                    for i in [2, 1, 13, 14, 15] {
                        add(row(i));
                    }
                }
                Panel::Camera => {
                    add(row(0));
                    add(focused(3..6));
                    for i in [6, 7, 8, 9] {
                        add(row(i));
                    }
                }
                Panel::Audio => {
                    add(row(0));
                    add(focused(3..11));
                    for i in [1, 2, 11, 12, 13] {
                        add(row(i));
                    }
                }
                Panel::Settings => {
                    add(row(1));
                    add(focused(3..12));
                    for i in [12, 13, 14] {
                        add(row(i));
                    }
                }
                Panel::Weather => {
                    add(row(0));
                    add(focused(2..10));
                    add(row(1));
                    add(row(10));
                    add(row(11));
                }
                Panel::Saves => {
                    add(row(0));
                    let current = (2..12).step_by(2).find(|&i| row(i).starts_with("- "));
                    add(current
                        .and_then(|i| row(i).strip_prefix("- "))
                        .unwrap_or_else(|| row(2)));
                    add(current.map_or("", |i| row(i + 1)));
                    add(row(1));
                    let button = row(13)
                        .split_once('(')
                        .and_then(|(_, s)| s.split_once(')'))
                        .map_or(row(13), |(s, _)| s);
                    add(button);
                    add(row(12));
                }
                Panel::MapSearch => {
                    add(row(0));
                    add(row(1));
                    add((3..11)
                        .find_map(|i| row(i).strip_prefix("> "))
                        .unwrap_or(""));
                    add(row(2));
                    let key = row(11)
                        .split_once('[')
                        .and_then(|(_, s)| s.split_once(']'))
                        .map_or(row(11), |(s, _)| s);
                    add(key);
                }
                Panel::Taxi if rows.len() == 4 => {
                    add(row(0));
                    if let Some(selected) = (1..4).find_map(|i| row(i).strip_prefix("> ")) {
                        add(selected);
                    } else {
                        for i in 1..4 {
                            add(row(i));
                        }
                    }
                }
                Panel::Taxi => {
                    // Do not read the running meter or the fast-forward multiplier.
                    add(row(1).split("   ").next().unwrap_or(""));
                    let mut focus = "";
                    for line in rows.iter().skip(2) {
                        let split = line
                            .char_indices()
                            .nth(crate::native_taxi::PLACE_COLUMN)
                            .map_or(line.len(), |(i, _)| i);
                        let (a, b) = line.split_at(split);
                        if let Some(s) = a.strip_prefix("> ").or_else(|| b.strip_prefix("> ")) {
                            focus = s;
                            break;
                        }
                    }
                    add(focus);
                }
                _ => {
                    self.reset();
                    return None;
                }
            }
        }
        (!self.message.is_empty()).then_some(self.message.trim())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn menu_changes_confirmation_and_controller_focus() {
        let mut reader = Reader::default();
        let mut rows = vec![String::new(); 16];
        rows[0] = "GAME PAUSED".into();
        rows[4] = " - RESUME".into();
        assert_eq!(
            reader.update(Panel::Pause, false, &rows),
            Some("GAME PAUSED. RESUME")
        );
        rows[4] = "   RESUME".into();
        rows[11] = " - NEW GAME".into();
        assert_eq!(reader.update(Panel::Pause, false, &rows), Some("NEW GAME"));
        rows[2] = "NEW GAME - PRESS AGAIN WITHIN 3 S".into();
        assert_eq!(
            reader.update(Panel::Pause, false, &rows),
            Some(rows[2].as_str())
        );
        rows[0] = "ULOŽENÉ HRY".into();
        rows[2] = "- 1 Smíchov".into();
        rows[3] = "  90 Kč".into();
        rows[13] = "(NAČÍST) SMAZAT".into();
        assert_eq!(
            reader.update(Panel::Saves, false, &rows),
            Some("ULOŽENÉ HRY. 1 Smíchov. 90 Kč. NAČÍST")
        );
        rows[13] = "NAČÍST (SMAZAT)".into();
        assert_eq!(reader.update(Panel::Saves, false, &rows), Some("SMAZAT"));
        reader.reset();
        assert!(
            reader
                .update(Panel::Saves, false, &rows)
                .unwrap()
                .contains("Smíchov")
        );
    }
    #[test]
    fn content_markers_never_take_focus_and_dialog_lines_stay_together() {
        let mut reader = Reader::default();
        let mut rows = vec![String::new(); 12];
        rows[1] = "> Prague".into();
        rows[3] = "> Řepy".into();
        rows[11] = "< X [Ž] K >".into();
        assert_eq!(
            reader.update(Panel::MapSearch, false, &rows),
            Some("> Prague. Řepy. Ž")
        );
        rows[3] = "> Malá Strana".into();
        assert_eq!(
            reader.update(Panel::MapSearch, false, &rows),
            Some("Malá Strana")
        );
        let mut dialog = ["Jarka".to_string(), "Ahoj".into(), "Enter".into()];
        assert_eq!(
            reader.update(Panel::None, true, &dialog),
            Some("Jarka Ahoj Enter")
        );
        assert_eq!(reader.update(Panel::None, true, &dialog), None);
        dialog[1] = "Díky".into();
        assert_eq!(
            reader.update(Panel::None, true, &dialog),
            Some("Jarka Díky Enter")
        );
    }
    #[test]
    fn taxi_second_column_after_unicode_and_no_meter_spam() {
        let mut reader = Reader::default();
        let mut rows = vec![String::new(); 7];
        rows[0] = "TAXI   150 Kč".into();
        rows[1] = "Kam?   1-0".into();
        rows[3] = format!("{:25}> 7  Smíchov", "  2  Malá Strana");
        assert_eq!(
            reader.update(Panel::Taxi, false, &rows),
            Some("Kam?. 7  Smíchov")
        );
        rows[0] = "TAXI   190 Kč".into();
        assert_eq!(reader.update(Panel::Taxi, false, &rows), None);
    }
}
