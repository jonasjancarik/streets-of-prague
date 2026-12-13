//! Source uses held Space to wait, independently of vehicle brakes and jump edges.
use winit::keyboard::KeyCode;

pub fn wait_held(brake: bool, space: bool, flight: bool) -> bool {
    brake || (space && !flight)
}

pub fn stop_step(key: KeyCode) -> Option<i32> {
    match key {
        KeyCode::KeyW | KeyCode::ArrowUp => Some(-1),
        KeyCode::KeyS | KeyCode::ArrowDown => Some(1),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::native_gamepad::{Context,Raw,State};

    #[test]
    fn standard_pad_uses_the_same_stop_steps_and_wait_release() {
        let mut pad=State::default();
        for (button,key) in [(12,KeyCode::ArrowUp),(13,KeyCode::ArrowDown),(0,KeyCode::Space),
            (2,KeyCode::KeyE),(5,KeyCode::KeyF),(3,KeyCode::KeyQ),(11,KeyCode::KeyX),
            (4,KeyCode::ShiftLeft),(15,KeyCode::KeyJ),(1,KeyCode::KeyB)] {
            let frame=pad.poll(Some(Raw{buttons:1<<button,..Default::default()}),true,Context::Gameplay,true,1./60.);
            let down=frame.changes().find(|c|c.down).unwrap().key;
            assert_eq!(down,key);
            assert_eq!(stop_step(down),match button {12=>Some(-1),13=>Some(1),_=>None});
            if button==0 {
                assert!(wait_held(false,down==KeyCode::Space,false));
                assert!(!wait_held(false,true,true));
                let lost=pad.poll(None,false,Context::Gameplay,true,1./60.);
                assert!(lost.changes().any(|c|!c.down && c.key==KeyCode::Space));
            }
            pad.poll(Some(Raw::default()),true,Context::Gameplay,true,1./60.);
        }
        assert_eq!(stop_step(KeyCode::KeyW),Some(-1));
        assert_eq!(stop_step(KeyCode::KeyS),Some(1));
        assert!(wait_held(true,false,false));
        assert!(!wait_held(false,false,false));
    }
}
