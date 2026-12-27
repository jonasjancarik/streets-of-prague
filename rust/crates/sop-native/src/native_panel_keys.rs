use super::{KeyCode, Panel};

pub(super) fn jump(key: KeyCode) -> Option<i16> {
    use KeyCode::*;
    match key {
        Home => Some(-200),
        End => Some(200),
        PageUp => Some(4),
        PageDown => Some(-4),
        _ => None,
    }
}

pub(super) fn translate(
    panel: Panel,
    key: KeyCode,
    shift: bool,
    range: bool,
    repeat: bool,
) -> (KeyCode, bool) {
    use KeyCode::*;
    if !matches!(
        panel,
        Panel::Pause
            | Panel::Start
            | Panel::Audio
            | Panel::Camera
            | Panel::Settings
            | Panel::Help
            | Panel::Weather
            | Panel::Saves
    ) {
        return (key, repeat);
    }
    match key {
        Tab => (if shift { ArrowUp } else { ArrowDown }, repeat),
        Space | NumpadEnter => (Enter, repeat),
        ArrowLeft | ArrowRight if range => (key, false),
        _ => (key, repeat),
    }
}

#[test]
fn modal_focus_does_not_redirect_gameplay_or_repeat_buttons() {
    use KeyCode::*;
    assert_eq!(
        translate(Panel::None, Space, false, false, false),
        (Space, false)
    );
    assert_eq!(
        translate(Panel::Start, Tab, true, false, false),
        (ArrowUp, false)
    );
    assert_eq!(
        translate(Panel::Settings, Tab, false, false, false),
        (ArrowDown, false)
    );
    assert_eq!(
        translate(Panel::Audio, ArrowRight, false, true, true),
        (ArrowRight, false)
    );
    assert_eq!(
        translate(Panel::Audio, Space, false, false, true),
        (Enter, true)
    );
    assert_eq!(jump(Home), Some(-200));
    assert_eq!(jump(PageDown), Some(-4));
}
