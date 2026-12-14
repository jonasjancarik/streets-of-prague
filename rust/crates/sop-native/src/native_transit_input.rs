//! Source uses held Space to wait, independently of vehicle brakes and jump edges.
use winit::keyboard::KeyCode;

pub fn wait_held(brake: bool, space: bool, flight: bool) -> bool {
    brake || (space && !flight)
}

/// Source main.ts has one waiting ramp for the departure board and an
/// approaching taxi. A ride temporarily owns the scale used for world steps.
pub fn wait_frame(previous: f64, dt: f64, eta: Option<f64>, coming: bool, held: bool, movement: f64) -> (f64, bool) {
    let waiting = (coming || eta.is_some_and(|s| s > 8.)) && held && movement == 0.;
    let target = if waiting { 12. } else { 1. };
    let next = previous + (target - previous) * (dt * if waiting { 1.5 } else { 4. }).min(1.);
    let scale = if (next - target).abs() < 0.02 { target } else { next };
    (scale, waiting)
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

    fn wait_scale(previous: f64, dt: f64, eta: Option<f64>, coming: bool, held: bool, movement: f64) -> f64 {
        wait_frame(previous, dt, eta, coming, held, movement).0
    }

    #[test]
    fn wait_intent_is_immediate_even_while_the_clock_is_easing() {
        let (scale, waiting) = wait_frame(1., 1./60., Some(8.), true, true, 0.);
        assert!(waiting && scale > 1.);
        let (next, waiting) = wait_frame(scale, 1./60., Some(8.), false, true, 0.);
        assert!(!waiting && next > 1.);
    }

    #[test]
    fn platform_and_cab_share_one_ramp_and_release_without_a_board() {
        let dt = 1. / 60.;
        let first = wait_scale(1., dt, Some(9.), false, true, 0.);
        assert_eq!(first, 1.275);
        let cab = wait_scale(first, dt, Some(8.), true, true, 0.);
        let bus = wait_scale(first, dt, Some(f64::INFINITY), false, true, 0.);
        assert_eq!(cab, bus);
        assert!(cab > first);
        assert_eq!(wait_scale(cab, 0., None, false, false, 0.), cab);
        let released = wait_scale(cab, dt, None, false, true, 0.);
        assert!(released < cab && released > 1.);
        assert_eq!(released, wait_scale(cab, dt, Some(8.), false, true, 0.));
        assert_eq!(released, wait_scale(cab, dt, Some(20.), true, true, -1.));
        assert_eq!(released, wait_scale(cab, dt, None, true, false, 0.));
        assert_eq!(wait_scale(1.01, dt, None, false, false, 0.), 1.);
    }

    #[cfg(feature="rapier-physics")]
    #[test]
    fn alternating_departures_preserve_all_rapier_ticks_across_a_ride() {
        let mut clock = crate::native_physics_main::clock::TransitClock::default();
        let dt = 1. / 60.;
        let mut scale = 1.;
        let mut total = 0.;
        let mut ticks = 0;
        for i in 0..540 {
            let riding = (270..375).contains(&i);
            let board = (i < 90 || (180..270).contains(&i)).then_some(18.);
            let coming = (90..180).contains(&i);
            scale = wait_scale(scale, dt, board, coming, true, 0.);
            let chosen = if riding { 6. } else { scale };
            let source = sop_core::trams::WorldSteps::new(dt, chosen, false).unwrap();
            let step = clock.steps(source).unwrap();
            assert_eq!(step.real_dt, dt);
            assert_eq!(step.dt, dt);
            ticks += step.count;
            total += chosen * dt;
            assert!((ticks as f64 * dt + clock.remainder() - total).abs() < 1e-9);
        }
        assert_eq!(scale, 1.);
    }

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
