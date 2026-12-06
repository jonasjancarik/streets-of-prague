//! Source blinkers.ts + satnav.ts signal(): automatic amber indicators before a
//! turn of the visible driving directions. Pure rule and blink clock; this owns
//! no actor, pose, route, RNG, save field or GPU resource.
use crate::routing::{Turn, TurnKind};

/// Flashes a second (Source RATE; the rules allow 1 to 2).
pub const RATE: f64 = 1.5;
/// Glow plane, metres across (Source GLOW).
pub const GLOW: f64 = 1.6;
/// Metres before a turn the indicator comes on at the least (Source SIGNAL).
pub const LEAD: f64 = 35.;
/// Seconds of travel ahead at speed (Source `speed * 4`).
pub const LEAD_SECONDS: f64 = 4.;
/// A turn stays the next one until the car is this far through it.
pub const THROUGH: f64 = 12.;
/// Source mounting: inset from the body's corners and lift above its roof.
pub const INSET: f64 = 0.1;
pub const LIFT: f64 = 0.05;

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Side {
    Left,
    Right,
}

/// Source Satnav.signal over an already visible driving line: from a few
/// seconds before the next turn until through it. Turning round goes to the
/// left, across the oncoming lane; everything except right/keep-right is left.
pub fn signal(turns: &[Turn], station: f64, speed: f64) -> Option<Side> {
    if !station.is_finite() || !speed.is_finite() {
        return None;
    }
    let ahead = LEAD.max(speed * LEAD_SECONDS);
    let next = turns.iter().find(|t| t.at - station > -THROUGH)?;
    if next.at - station > ahead {
        return None;
    }
    Some(match next.kind {
        TurnKind::Right | TurnKind::KeepRight => Side::Right,
        // Left, KeepLeft and Back; Stairs never occurs on a driving line.
        TurnKind::Left | TurnKind::KeepLeft | TurnKind::Back | TurnKind::Stairs => Side::Left,
    })
}

/// Source lamp centres in body space (forward +x, up +y, left is -z), in the
/// Source order: front left, back left, front right, back right.
pub fn lamps(length: f64, width: f64, height: f64) -> [[f64; 3]; 4] {
    std::array::from_fn(|i| {
        let along: f64 = if i % 2 == 1 { -1. } else { 1. };
        let across: f64 = if i < 2 { -1. } else { 1. };
        [
            along * (length / 2. - INSET),
            height + LIFT,
            across * (width / 2. - INSET),
        ]
    })
}

/// The two lamps of `side`: front then back.
pub fn side_lamps(length: f64, width: f64, height: f64, side: Side) -> [[f64; 3]; 2] {
    let all = lamps(length, width, height);
    match side {
        Side::Left => [all[0], all[1]],
        Side::Right => [all[2], all[3]],
    }
}

/// On at once, then for half of each beat.
pub fn lit(clock: f64) -> bool {
    clock.is_finite() && (clock * RATE).rem_euclid(1.) < 0.5
}

#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize)]
pub struct Lamps {
    pub side: Side,
    pub lit: bool,
}

/// Source Blinkers.clock, keyed by the actual body owner it flashes on. The
/// host advances it only with completed game steps and checks the actual
/// rendered pose once a frame; a changed owner never inherits an old phase.
#[derive(Clone, Copy, Debug)]
pub struct Blinkers<K> {
    clock: f64,
    owner: Option<K>,
}
impl<K> Default for Blinkers<K> {
    fn default() -> Self {
        Self {
            clock: 0.,
            owner: None,
        }
    }
}
impl<K: Copy + PartialEq> Blinkers<K> {
    pub fn clock(&self) -> f64 {
        self.clock
    }
    pub fn owner(&self) -> Option<K> {
        self.owner
    }
    /// Source `group.visible = false; clock = 0`.
    pub fn reset(&mut self) {
        self.clock = 0.;
        self.owner = None;
    }
    fn adopt(&mut self, owner: K) {
        if self.owner != Some(owner) {
            self.clock = 0.;
            self.owner = Some(owner);
        }
    }
    /// One completed game step. `on` is the actual eligible body and signal;
    /// None (no signal, no car, bicycle, burnt) resets like Source. A paused
    /// or held step passes dt=0 and leaves the phase where it was.
    pub fn step(&mut self, dt: f64, on: Option<(K, Side)>) {
        let Some((owner, _)) = on else {
            self.reset();
            return;
        };
        self.adopt(owner);
        if dt.is_finite() && dt > 0. {
            self.clock += dt;
        }
    }
    /// The frame's Source check, with `pose` the actual rendered body pose.
    /// Missing eligibility or pose resets; it never advances the clock.
    pub fn frame(&mut self, on: Option<(K, Side)>, pose: bool) -> Option<Lamps> {
        let Some((owner, side)) = on.filter(|_| pose) else {
            self.reset();
            return None;
        };
        self.adopt(owner);
        Some(Lamps {
            side,
            lit: lit(self.clock),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn turn(at: f64, kind: TurnKind) -> Turn {
        Turn {
            at,
            kind,
            onto: None,
        }
    }
    #[test]
    fn source_signal_window_kinds_and_turn_passing() {
        let turns = [turn(100., TurnKind::Right), turn(300., TurnKind::Back)];
        // 35m at the least; speed*4 beyond that.
        assert_eq!(signal(&turns, 64.9, 0.), None);
        assert_eq!(signal(&turns, 65., 0.), Some(Side::Right));
        assert_eq!(signal(&turns, 59.9, 10.), None);
        assert_eq!(signal(&turns, 60., 10.), Some(Side::Right));
        // Below 35/4 m/s the 35m floor still decides.
        assert_eq!(signal(&turns, 64.9, 8.75), None);
        // Through the turn until 12m past it, then the next turn decides.
        assert_eq!(signal(&turns, 111.9, 0.), Some(Side::Right));
        assert_eq!(signal(&turns, 112., 0.), None);
        assert_eq!(signal(&turns, 270., 0.), Some(Side::Left), "turning round is left");
        assert_eq!(signal(&[], 0., 0.), None);
        assert_eq!(signal(&turns, f64::NAN, 0.), None);
        for (kind, side) in [
            (TurnKind::Left, Side::Left),
            (TurnKind::KeepLeft, Side::Left),
            (TurnKind::Back, Side::Left),
            (TurnKind::Right, Side::Right),
            (TurnKind::KeepRight, Side::Right),
        ] {
            assert_eq!(signal(&[turn(10., kind)], 0., 0.), Some(side));
        }
    }
    #[test]
    fn source_lamp_corners_and_left_is_negative_z() {
        let l = lamps(4., 1.8, 1.5);
        let near = |a: [f64; 3], b: [f64; 3]| a.iter().zip(b).all(|(a, b)| (a - b).abs() < 1e-12);
        assert!(near(l[0], [1.9, 1.55, -0.8]));
        assert!(near(l[1], [-1.9, 1.55, -0.8]));
        assert!(near(l[2], [1.9, 1.55, 0.8]));
        assert!(near(l[3], [-1.9, 1.55, 0.8]));
        assert_eq!(side_lamps(4., 1.8, 1.5, Side::Left), [l[0], l[1]]);
        assert_eq!(side_lamps(4., 1.8, 1.5, Side::Right), [l[2], l[3]]);
    }
    #[test]
    fn blink_clock_beats_resets_and_never_leaks_across_owners() {
        let dt = 1. / 60.;
        let mut b = Blinkers::<u32>::default();
        // On at once, 1/3s on, 1/3s off at 1.5Hz.
        assert!(b.frame(Some((7, Side::Left)), true).unwrap().lit);
        let mut pattern = [false; 40];
        for p in &mut pattern {
            b.step(dt, Some((7, Side::Left)));
            *p = b.frame(Some((7, Side::Left)), true).unwrap().lit;
        }
        assert!(pattern[..19].iter().all(|l| *l));
        assert!(pattern[20..39].iter().all(|l| !*l));
        // Side changes keep the beat (Source resets only on no signal).
        let clock = b.clock();
        assert_eq!(b.frame(Some((7, Side::Right)), true).unwrap().side, Side::Right);
        assert_eq!(b.clock(), clock);
        // Paused/held steps pass zero time.
        b.step(0., Some((7, Side::Right)));
        b.step(f64::NAN, Some((7, Side::Right)));
        assert_eq!(b.clock(), clock);
        // Another body (seat/role/epoch change) never inherits this phase.
        b.step(dt, Some((8, Side::Right)));
        assert_eq!((b.owner(), b.clock()), (Some(8), dt));
        assert!(b.frame(Some((9, Side::Right)), true).unwrap().lit);
        assert_eq!((b.owner(), b.clock()), (Some(9), 0.));
        // Missing actual pose and no signal both reset.
        b.step(0.4, Some((9, Side::Right)));
        assert!(b.frame(Some((9, Side::Right)), false).is_none());
        assert_eq!((b.owner(), b.clock()), (None, 0.));
        b.step(0.4, Some((9, Side::Right)));
        b.step(dt, None);
        assert_eq!((b.owner(), b.clock()), (None, 0.));
        assert!(b.frame(None, true).is_none());
    }
}
