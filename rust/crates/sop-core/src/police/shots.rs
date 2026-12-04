//! Source police.ts shot choice/geometry. Caller supplies genuine current
//! muzzle/target heights and certifies LOS before touching timers or RNG.
//! This owns no actor, body, health, event callback or second movement step.
use super::sample;
use crate::network::NetworkError;
use serde::Serialize;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum GunDifficulty {
    Easy,
    #[default]
    Normal,
    Hard,
}
impl GunDifficulty {
    pub fn from_source(value: Option<&str>) -> Self {
        match value {
            Some("easy") => Self::Easy,
            Some("hard") => Self::Hard,
            _ => Self::Normal,
        }
    }
    fn aim(self) -> f64 {
        match self {
            Self::Easy => 0.45,
            Self::Normal => 1.,
            Self::Hard => 1.35,
        }
    }
}
#[derive(Clone, Copy, Debug)]
pub struct ShotFrame {
    /// Actual actor x/y before the0.6m muzzle offset; actual muzzle world z.
    pub from: [f64; 3],
    /// Actual target x/y and Source's car/foot aim-height world z.
    pub to: [f64; 3],
    pub speed: f64,
    pub stars: u8,
    pub difficulty: GunDifficulty,
}
#[derive(Clone, Copy, Debug, Serialize)]
pub struct Shot {
    pub from: [f64; 3],
    pub to: [f64; 3],
    pub hit: bool,
}
pub fn shot(frame: ShotFrame, random: &mut impl FnMut() -> f64) -> Result<Shot, NetworkError> {
    if !(3..=5).contains(&frame.stars)
        || frame
            .from
            .into_iter()
            .chain(frame.to)
            .chain([frame.speed])
            .any(|v| !v.is_finite())
        || frame.speed < 0.
        || frame.from[..2]
            .iter()
            .chain(&frame.to[..2])
            .any(|v| v.abs() > 1e7)
    {
        return Err(NetworkError::Invalid("actual police shot inputs"));
    }
    let dx = frame.to[0] - frame.from[0];
    let dy = frame.to[1] - frame.from[1];
    let distance = dx.hypot(dy);
    let distance = if distance == 0. { 1. } else { distance };
    let direction = [dx / distance, dy / distance];
    let aim = frame.difficulty.aim();
    let odds = ((0.5 + 0.07 * f64::from(frame.stars - 3) - distance / 60. - frame.speed * 0.03)
        * aim)
        .clamp(0.08 * aim, 0.9);
    let hit = sample(random)? < odds;
    let from = [
        frame.from[0] + direction[0] * 0.6,
        frame.from[1] + direction[1] * 0.6,
        frame.from[2],
    ];
    let to = if hit {
        frame.to
    } else {
        // Observable Source order: hit draw, angle, distance, height. A hit
        // must never consume any of the three miss-only draws.
        let angle = direction[1].atan2(direction[0]) + (sample(random)? - 0.5) * 0.3;
        let far = distance + 4. + sample(random)? * 8.;
        [
            frame.from[0] + angle.cos() * far,
            frame.from[1] + angle.sin() * far,
            frame.to[2] - sample(random)?,
        ]
    };
    Ok(Shot { from, to, hit })
}
pub fn shot_pace(stars: u8, random: &mut impl FnMut() -> f64) -> Result<f64, NetworkError> {
    if !(3..=5).contains(&stars) {
        return Err(NetworkError::Invalid("actual armed police tier"));
    }
    Ok((if stars >= 5 {
        0.5
    } else if stars >= 4 {
        0.7
    } else {
        0.9
    }) + sample(random)? * 0.5)
}

#[cfg(test)]
mod tests {
    use super::*;
    fn frame() -> ShotFrame {
        ShotFrame {
            from: [10., 20., 4.3],
            to: [22., 20., 4.1],
            speed: 0.,
            stars: 3,
            difficulty: GunDifficulty::Normal,
        }
    }
    #[test]
    fn hit_and_miss_consume_only_their_actual_callback_draws() {
        let mut draws = 0;
        let hit = shot(frame(), &mut || {
            draws += 1;
            0.
        })
        .unwrap();
        assert!(hit.hit);
        assert_eq!(draws, 1);
        assert_eq!(hit.to, frame().to);
        assert_eq!(hit.from, [10.6, 20., 4.3]);
        let mut values = [0.99, 0.5, 0.25, 0.75].into_iter();
        let miss = shot(frame(), &mut || {
            values.next().expect("only actual Source draws")
        })
        .unwrap();
        assert!(!miss.hit);
        assert!(values.next().is_none());
        assert_eq!(miss.to[..2], [28., 20.]);
        assert!(miss.to[2] < frame().to[2]);
    }
    #[test]
    fn invalid_or_unarmed_inputs_do_not_consume_a_choice() {
        for frame in [
            ShotFrame {
                stars: 2,
                ..frame()
            },
            ShotFrame {
                speed: f64::NAN,
                ..frame()
            },
        ] {
            assert!(shot(frame, &mut || panic!("refusal must precede RNG")).is_err());
        }
        assert_eq!(
            GunDifficulty::from_source(Some("easy")),
            GunDifficulty::Easy
        );
        assert_eq!(
            GunDifficulty::from_source(Some("foreign")),
            GunDifficulty::Normal
        );
    }
}
